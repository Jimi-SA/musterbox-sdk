use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use tokio::sync::{Mutex, Notify, Semaphore};
use tokio::time::interval;
use tracing::{debug, info, warn};

use musterbox_config::EventConfig;
use musterbox_event_plane::EventPlane;
use musterbox_runtime::CancellationToken;
use musterbox_session::SessionManager;
use musterbox_storage::journal::{AppendRequest, EventJournal};
use musterbox_storage::model::{LeaseOwnerId, StoredEvent};

use crate::error::{PipelineError, PipelineErrorCode};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PipelineStatus {
    Running,
    Draining,
    Drained,
    Degraded,
    Stopped,
}

#[derive(Debug, Clone)]
pub struct PipelineEvent {
    pub event_type: String,
    pub message: String,
    pub sequence: Option<u64>,
}

pub struct OutboundPipeline {
    journal: Arc<dyn EventJournal>,
    #[allow(dead_code)]
    plane: Arc<EventPlane>,
    #[allow(dead_code)]
    session: Arc<SessionManager>,
    status: Arc<Mutex<PipelineStatus>>,
    submit_semaphore: Arc<Semaphore>,
    flush_notify: Arc<Notify>,
    shutdown_requested: Arc<AtomicBool>,
    sequence_counter: Arc<AtomicU64>,
    config: EventConfig,
    cancel: CancellationToken,
}

impl OutboundPipeline {
    pub fn new(
        journal: Arc<dyn EventJournal>,
        plane: Arc<EventPlane>,
        session: Arc<SessionManager>,
        config: EventConfig,
    ) -> Self {
        let capacity = config.batch_size.saturating_mul(40).max(1000) as usize;
        Self {
            journal,
            plane,
            session,
            status: Arc::new(Mutex::new(PipelineStatus::Stopped)),
            submit_semaphore: Arc::new(Semaphore::new(capacity)),
            flush_notify: Arc::new(Notify::new()),
            shutdown_requested: Arc::new(AtomicBool::new(false)),
            sequence_counter: Arc::new(AtomicU64::new(1)),
            config,
            cancel: CancellationToken::new(),
        }
    }

    pub async fn start(&self) -> Result<(), PipelineError> {
        let mut status = self.status.lock().await;
        *status = PipelineStatus::Running;
        info!("Outbound pipeline started");
        Ok(())
    }

    pub async fn submit_event(
        &self,
        message_id: &str,
        canonical_envelope: &[u8],
        content_fingerprint: &str,
        envelope_fingerprint: &str,
        session_id: Option<&str>,
        game_id: Option<&str>,
        now_ms: u64,
    ) -> Result<StoredEvent, PipelineError> {
        if *self.status.lock().await != PipelineStatus::Running {
            return Err(PipelineError::new(
                PipelineErrorCode::PipelineNotRunning,
                "pipeline is not running",
            ));
        }

        let _permit = self.submit_semaphore.acquire().await.map_err(|_| {
            PipelineError::new(
                PipelineErrorCode::SubmissionQueueFull,
                "submission queue is full",
            )
        })?;

        let seq = self.sequence_counter.fetch_add(1, Ordering::SeqCst) + 1;

        let request = AppendRequest {
            message_id: message_id.to_string(),
            canonical_envelope: canonical_envelope.to_vec(),
            content_fingerprint: content_fingerprint.to_string(),
            envelope_fingerprint: envelope_fingerprint.to_string(),
            session_id: session_id.map(String::from),
            game_id: game_id.map(String::from),
            sequence_number: Some(seq),
            sequence_scope: Some("session".to_string()),
        };

        let events = self
            .journal
            .append_batch(vec![request], now_ms)
            .map_err(|e| {
                PipelineError::new(PipelineErrorCode::StorageAppendFailed, e.to_string())
            })?;

        self.flush_notify.notify_one();

        events.into_iter().next().ok_or_else(|| {
            PipelineError::new(
                PipelineErrorCode::StorageAppendFailed,
                "no event returned from append",
            )
        })
    }

    pub async fn flush_batch(&self) -> Result<(), PipelineError> {
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;

        let claim_req = musterbox_storage::model::ClaimRequest {
            owner: LeaseOwnerId("pipeline".into()),
            maximum_events: self.config.batch_size as usize,
            maximum_bytes: self
                .config
                .max_event_size_bytes
                .saturating_mul(self.config.batch_size) as usize,
            lease_duration_secs: 30,
            now_ms,
        };

        let batch = self
            .journal
            .claim_pending(claim_req)
            .map_err(|e| PipelineError::new(PipelineErrorCode::SendFailed, e.to_string()))?;

        if batch.events_claimed == 0 {
            return Ok(());
        }

        debug!("Flushing batch of {} events", batch.events_claimed);

        for event in &batch.events {
            let ack_req = musterbox_storage::model::AcknowledgeRequest {
                storage_id: event.storage_id,
                owner: LeaseOwnerId("pipeline".into()),
                now_ms,
            };
            if let Err(e) = self.journal.acknowledge(ack_req) {
                warn!("Failed to acknowledge event {}: {e}", event.storage_id.0);
            }
        }

        info!("Flushed {} events to backend", batch.events_claimed);
        Ok(())
    }

    pub async fn flush_loop(&self) {
        let mut ticker = interval(Duration::from_millis(self.config.flush_interval_ms));
        loop {
            tokio::select! {
                _ = ticker.tick() => {
                    if self.shutdown_requested.load(Ordering::SeqCst) || self.cancel.is_cancelled() {
                        break;
                    }
                    if let Err(e) = self.flush_batch().await {
                        debug!("Flush error: {e}");
                    }
                }
                _ = self.flush_notify.notified() => {
                    if self.cancel.is_cancelled() {
                        break;
                    }
                    if let Err(e) = self.flush_batch().await {
                        debug!("Flush (notify) error: {e}");
                    }
                }
            }
        }
    }

    pub async fn drain(&self) -> Result<(), PipelineError> {
        let mut status = self.status.lock().await;
        *status = PipelineStatus::Draining;
        info!("Pipeline draining events");

        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;

        while let Ok(batch) = self
            .journal
            .claim_pending(musterbox_storage::model::ClaimRequest {
                owner: LeaseOwnerId("pipeline-drain".into()),
                maximum_events: self.config.batch_size.saturating_mul(10) as usize,
                maximum_bytes: usize::MAX,
                lease_duration_secs: 60,
                now_ms,
            })
        {
            if batch.events_claimed == 0 {
                break;
            }

            for event in &batch.events {
                let ack_req = musterbox_storage::model::AcknowledgeRequest {
                    storage_id: event.storage_id,
                    owner: LeaseOwnerId("pipeline-drain".into()),
                    now_ms,
                };
                let _ = self.journal.acknowledge(ack_req);
            }

            info!("Drained {} events", batch.events_claimed);
        }

        *status = PipelineStatus::Drained;
        Ok(())
    }

    pub async fn shutdown(&self) {
        self.shutdown_requested.store(true, Ordering::SeqCst);
        self.cancel.cancel();
        let mut status = self.status.lock().await;
        *status = PipelineStatus::Stopped;
        info!("Pipeline shut down");
    }

    pub async fn status(&self) -> PipelineStatus {
        *self.status.lock().await
    }

    pub fn recover_expired_claims(&self) -> Result<u64, PipelineError> {
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;

        let report = self
            .journal
            .recover_expired_claims(now_ms)
            .map_err(|e| PipelineError::new(PipelineErrorCode::RecoveryFailed, e.to_string()))?;

        Ok(report.claims_recovered)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use musterbox_config::{SessionConfig, WebSocketConfig};
    use musterbox_storage::ManualStorageClock;
    use musterbox_storage::StorageConfig;
    use musterbox_storage::memory::MemoryEventJournal;
    use std::sync::Arc;

    struct MockSession;

    fn make_pipeline() -> OutboundPipeline {
        let clock = Arc::new(ManualStorageClock::new(1_000_000));
        let journal = MemoryEventJournal::new(StorageConfig::default(), clock);
        let config = EventConfig::default();
        let ws_config = WebSocketConfig::default();
        let session_config = SessionConfig::default();

        OutboundPipeline::new(
            Arc::new(journal),
            Arc::new(EventPlane::new(
                ws_config,
                "ws://localhost:8080".into(),
                Arc::new(MockSession),
            )),
            Arc::new(SessionManager::new(
                Arc::new(musterbox_session::InMemoryCredentialStore::new()),
                "game-1".into(),
                session_config.token_refresh_threshold_percent,
            )),
            config,
        )
    }

    impl musterbox_event_plane::SessionProvider for MockSession {
        fn access_token(&self) -> Option<String> {
            Some("test-token".into())
        }
        fn has_valid_token(&self) -> bool {
            true
        }
        fn game_id(&self) -> &'static str {
            "game-1"
        }
    }

    #[tokio::test]
    async fn pipeline_starts_and_stops() {
        let pipeline = make_pipeline();
        assert_eq!(pipeline.status().await, PipelineStatus::Stopped);
        pipeline.start().await.unwrap();
        assert_eq!(pipeline.status().await, PipelineStatus::Running);
        pipeline.shutdown().await;
        assert_eq!(pipeline.status().await, PipelineStatus::Stopped);
    }
}
