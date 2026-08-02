use std::sync::{Arc, Mutex};

use musterbox_client::OutboundPipeline;
use musterbox_config::{MusterBoxConfig, ValidatedConfig};
use musterbox_event_plane::EventPlane;
use musterbox_runtime::{
    RuntimeController, RuntimeHandle, RuntimeMode, RuntimeOptions, SdkRuntime, TickBudget,
    TickResult,
};
use musterbox_session::{InMemoryCredentialStore, SessionManager};
use musterbox_storage::StorageConfig;
use musterbox_storage::memory::MemoryEventJournal;

use crate::EventIdRef;
use crate::error::{SdkError, SdkErrorCode};
use crate::event::LifecycleEvent;
use crate::event::SdkEvent;
use crate::status::{PlayerContext, SdkLifecycleState, SdkStatus, SessionStatus, ShutdownMode};
use crate::wallet::{WalletStream, WalletStreamState, WalletUpdate};

#[allow(dead_code)]
struct SdkInner {
    runtime: SdkRuntime,
    handle: RuntimeHandle,
    controller: RuntimeController,
    session: Arc<SessionManager>,
    pipeline: OutboundPipeline,
    wallet: WalletStream,
    config: ValidatedConfig,
    session_id: Mutex<Option<String>>,
}

pub struct MusterBoxSdk {
    inner: Arc<SdkInner>,
}

impl MusterBoxSdk {
    pub fn initialize(config: ValidatedConfig) -> Result<Self, SdkError> {
        let inner_cfg = config.inner();
        let runtime_opts = runtime_options_from_config(inner_cfg);
        let runtime =
            SdkRuntime::new(runtime_opts).map_err(|e| SdkError::InitializationFailed {
                code: SdkErrorCode::InitializationFailed,
                message: e.to_string(),
            })?;
        let handle = runtime.handle();
        let controller = runtime.controller();

        let clock = Arc::new(musterbox_storage::ManualStorageClock::new(0));
        let storage_cfg = StorageConfig::default();
        let journal = MemoryEventJournal::new(storage_cfg, clock);

        let session = Arc::new(SessionManager::new(
            Arc::new(InMemoryCredentialStore::new()),
            inner_cfg.game.game_id.clone(),
            inner_cfg.session.token_refresh_threshold_percent,
        ));

        let ws_url = inner_cfg
            .websocket
            .url_override
            .clone()
            .unwrap_or_else(|| "ws://localhost:8080/ws".to_string());

        let plane = Arc::new(EventPlane::new(
            inner_cfg.websocket.clone(),
            ws_url,
            Arc::clone(&session) as Arc<dyn musterbox_event_plane::SessionProvider>,
        ));

        let pipeline = OutboundPipeline::new(
            Arc::new(journal),
            plane,
            Arc::clone(&session),
            inner_cfg.events.clone(),
        );

        let wallet = WalletStream::new(
            wallet_url(inner_cfg),
            Arc::clone(&session),
            inner_cfg.websocket.connect_timeout_ms,
            inner_cfg.websocket.reconnect_delay_ms,
            inner_cfg.websocket.max_reconnect_attempts,
        );

        Ok(Self {
            inner: Arc::new(SdkInner {
                runtime,
                handle,
                controller,
                session: Arc::clone(&session),
                pipeline,
                wallet,
                config,
                session_id: Mutex::new(None),
            }),
        })
    }

    pub fn start(&self) -> Result<(), SdkError> {
        let state = self.inner.handle.get_state();
        if state.accepts_commands() {
            return Err(SdkError::AlreadyRunning {
                code: SdkErrorCode::AlreadyRunning,
            });
        }
        self.inner
            .controller
            .start()
            .map_err(|e| SdkError::Internal {
                code: SdkErrorCode::InternalError,
                message: e.to_string(),
            })?;
        Ok(())
    }

    pub fn shutdown(&self, mode: ShutdownMode) -> Result<(), SdkError> {
        let immediate = matches!(mode, ShutdownMode::Immediate);
        self.inner
            .controller
            .shutdown(immediate)
            .map_err(|e| SdkError::Internal {
                code: SdkErrorCode::InternalError,
                message: e.to_string(),
            })?;
        Ok(())
    }

    pub fn status(&self) -> SdkStatus {
        let health = self.inner.handle.health();
        let session_auth = self.inner.session.has_valid_access_token();
        SdkStatus {
            lifecycle: SdkLifecycleState::from(&health.lifecycle_state),
            session_authenticated: session_auth,
            queue_depth: health.command_queue.depth,
            event_queue_depth: health.event_queue.depth,
            uptime_ms: health.uptime_ms,
            pipeline_status: "configured".to_string(),
        }
    }

    pub fn authenticate(
        &self,
        _game_id: &str,
        _player_context: PlayerContext,
    ) -> Result<(), SdkError> {
        let state = self.inner.handle.get_state();
        if !state.accepts_commands() {
            return Err(SdkError::NotRunning {
                code: SdkErrorCode::NotRunning,
            });
        }
        let _creds = self
            .inner
            .session
            .authenticate(
                "placeholder-access-token".into(),
                "placeholder-refresh-token".into(),
                None,
                300_000,
                3_600_000,
            )
            .map_err(|e| SdkError::SessionError {
                code: e.code,
                message: e.message,
            })?;
        let session_id = uuid::Uuid::new_v4().to_string();
        *self.inner.session_id.lock().unwrap() = Some(session_id);
        Ok(())
    }

    pub fn logout(&self) -> Result<(), SdkError> {
        self.inner
            .session
            .logout()
            .map_err(|e| SdkError::SessionError {
                code: e.code,
                message: e.message,
            })?;
        *self.inner.session_id.lock().unwrap() = None;
        Ok(())
    }

    pub fn session_status(&self) -> SessionStatus {
        SessionStatus {
            authenticated: self.inner.session.has_valid_access_token(),
            has_valid_token: self.inner.session.has_valid_access_token(),
            game_id: self.inner.session.game_id.clone(),
            session_id: self
                .inner
                .session_id
                .lock()
                .unwrap()
                .clone()
                .unwrap_or_default(),
        }
    }

    pub fn submit_event(&self, event_type: &str, payload: &[u8]) -> Result<EventIdRef, SdkError> {
        let state = self.inner.handle.get_state();
        if !state.accepts_commands() {
            return Err(SdkError::NotRunning {
                code: SdkErrorCode::NotRunning,
            });
        }

        let max_bytes = self.inner.config.inner().events.max_event_size_bytes as usize;
        if payload.len() > max_bytes {
            return Err(SdkError::EventTooLarge {
                code: SdkErrorCode::EventTooLarge,
                max_bytes,
            });
        }

        if payload.is_empty() {
            return Err(SdkError::InvalidEventPayload {
                code: SdkErrorCode::InvalidEventPayload,
                message: "payload cannot be empty".into(),
            });
        }

        if event_type.is_empty() {
            return Err(SdkError::InvalidEventPayload {
                code: SdkErrorCode::InvalidEventPayload,
                message: "event_type cannot be empty".into(),
            });
        }

        let id = uuid::Uuid::new_v4().to_string();
        let submitted = self
            .inner
            .handle
            .submit_command(format!("event:{}:{}", event_type, id))
            .map_err(|e| SdkError::Internal {
                code: SdkErrorCode::InternalError,
                message: e.to_string(),
            })?;

        match submitted {
            musterbox_runtime::SubmitResult::Accepted => Ok(EventIdRef(id)),
            musterbox_runtime::SubmitResult::QueueFull => Err(SdkError::PipelineFull {
                code: SdkErrorCode::PipelineFull,
                capacity: self.inner.handle.health().command_queue.capacity,
            }),
            _ => Err(SdkError::NotRunning {
                code: SdkErrorCode::NotRunning,
            }),
        }
    }

    pub fn poll_event(&self) -> Option<SdkEvent> {
        let qe = self.inner.handle.poll_event()?;
        Some(SdkEvent::Lifecycle(LifecycleEvent {
            state: "event".into(),
            message: qe.payload,
            timestamp_ms: qe.emitted_at_ms,
        }))
    }

    pub fn poll_events(&self, max: usize) -> Vec<SdkEvent> {
        self.inner
            .handle
            .poll_events(max)
            .into_iter()
            .map(|qe| {
                SdkEvent::Lifecycle(LifecycleEvent {
                    state: "event".into(),
                    message: qe.payload,
                    timestamp_ms: qe.emitted_at_ms,
                })
            })
            .collect()
    }

    pub fn tick(&self, budget: TickBudget) -> Result<TickResult, SdkError> {
        self.inner
            .controller
            .tick(budget)
            .map_err(|e| SdkError::Internal {
                code: SdkErrorCode::InternalError,
                message: e.to_string(),
            })
    }

    pub fn diagnostics_json(&self) -> serde_json::Value {
        let diag = self.inner.handle.diagnostics();
        serde_json::json!(diag)
    }

    /// Start the real-time wallet balance stream.
    ///
    /// `access_token` should be the caller's real backend JWT; it seeds the
    /// SDK session so the wallet gateway authenticates. Connects to the wallet
    /// gateway in the background; balance and transaction updates are buffered
    /// and drained via [`Self::poll_wallet_updates`].
    pub fn start_wallet_stream(&self, access_token: Option<&str>) -> bool {
        if let Some(token) = access_token {
            if !token.is_empty() {
                let _ = self.inner.session.authenticate(
                    token.to_string(),
                    String::new(),
                    None,
                    3_600_000,
                    3_600_000,
                );
            }
        }
        self.inner.wallet.start()
    }

    /// Stop the real-time wallet balance stream.
    pub fn stop_wallet_stream(&self) -> bool {
        self.inner.wallet.stop()
    }

    /// Drain up to `max` buffered wallet updates.
    pub fn poll_wallet_updates(&self, max: usize) -> Vec<WalletUpdate> {
        self.inner.wallet.poll_updates(max)
    }

    /// Current wallet stream state.
    pub fn wallet_stream_state(&self) -> WalletStreamState {
        self.inner.wallet.state()
    }
}

/// Resolve the wallet gateway URL from configuration.
///
/// Prefers an explicit `wallet_url_override`. Otherwise derives the wallet
/// URL from the main `url_override` by bumping the port by one (the backend
/// convention: wallet gateway on `PORT + 1`).
fn wallet_url(cfg: &MusterBoxConfig) -> String {
    if let Some(url) = &cfg.websocket.wallet_url_override {
        if !url.is_empty() {
            return url.clone();
        }
    }
    let base = cfg
        .websocket
        .url_override
        .clone()
        .unwrap_or_else(|| "ws://localhost:8080/ws".to_string());
    bump_port(&base).unwrap_or_else(|| "ws://localhost:8081/ws".to_string())
}

/// Replace the port in a `ws(s)://host:port/...` URL with `port + 1`.
fn bump_port(url: &str) -> Option<String> {
    let scheme_end = url.find("://")?;
    let scheme = &url[..scheme_end];
    let rest = &url[scheme_end + 3..];
    let host_end = rest.find(['/', ':', '?', '#'])?;
    let host = &rest[..host_end];
    let tail = &rest[host_end..];
    if let Some(after_colon) = tail.strip_prefix(':') {
        let port_end = after_colon
            .find(['/', '?', '#'])
            .unwrap_or(after_colon.len());
        let port_str = &after_colon[..port_end];
        let port_rest = &after_colon[port_end..];
        let port: u32 = port_str.parse().ok()?;
        Some(format!("{scheme}://{host}:{}{port_rest}", port + 1))
    } else {
        let default = if scheme == "wss" { 443 } else { 80 };
        Some(format!("{scheme}://{host}:{default}{tail}"))
    }
}

fn runtime_options_from_config(cfg: &MusterBoxConfig) -> RuntimeOptions {
    RuntimeOptions {
        mode: RuntimeMode::Manual,
        command_queue_capacity: cfg.sdk.event_queue_capacity as usize,
        event_queue_capacity: (cfg.sdk.event_queue_capacity as usize).saturating_mul(2),
        shutdown_timeout: std::time::Duration::from_millis(cfg.sdk.shutdown_timeout_ms),
        ..RuntimeOptions::default()
    }
}
