use std::sync::Arc;

use musterbox_storage::{
    AppendRequest, ClaimRequest, ClaimedBatch, EventJournal, LeaseOwnerId, ManualStorageClock,
    MemoryEventJournal, StorageClock, StorageConfig, StorageError, StorageHealth,
    StorageHealthStatus, StoredEvent,
};

pub struct StorageTestHarness {
    journal: MemoryEventJournal,
    clock: Arc<ManualStorageClock>,
    config: StorageConfig,
}

impl StorageTestHarness {
    pub fn new() -> Self {
        let config = StorageConfig::default();
        let clock = Arc::new(ManualStorageClock::new(1_000_000));
        let journal = MemoryEventJournal::new(config.clone(), clock.clone());
        Self {
            journal,
            clock,
            config,
        }
    }

    pub fn with_config(config: StorageConfig) -> Self {
        let clock = Arc::new(ManualStorageClock::new(1_000_000));
        let journal = MemoryEventJournal::new(config.clone(), clock.clone());
        Self {
            journal,
            clock,
            config,
        }
    }

    pub fn with_initial_time(initial_ms: u64) -> Self {
        let config = StorageConfig::default();
        let clock = Arc::new(ManualStorageClock::new(initial_ms));
        let journal = MemoryEventJournal::new(config.clone(), clock.clone());
        Self {
            journal,
            clock,
            config,
        }
    }

    pub fn with_config_and_time(config: StorageConfig, initial_ms: u64) -> Self {
        let clock = Arc::new(ManualStorageClock::new(initial_ms));
        let journal = MemoryEventJournal::new(config.clone(), clock.clone());
        Self {
            journal,
            clock,
            config,
        }
    }

    pub fn advance_clock(&self, ms: u64) {
        self.clock.advance(ms);
    }

    pub fn set_clock(&self, ms: u64) {
        self.clock.set(ms);
    }

    pub fn now_ms(&self) -> u64 {
        self.clock.now_ms()
    }

    pub fn journal(&self) -> &MemoryEventJournal {
        &self.journal
    }

    pub fn clock_handle(&self) -> Arc<ManualStorageClock> {
        Arc::clone(&self.clock)
    }

    pub fn config(&self) -> &StorageConfig {
        &self.config
    }

    pub fn append_event(
        &self,
        message_id: &str,
        envelope: &[u8],
        content_fingerprint: &str,
        envelope_fingerprint: &str,
    ) -> Result<StoredEvent, StorageError> {
        self.journal.append(
            message_id,
            envelope,
            content_fingerprint,
            envelope_fingerprint,
            None,
            None,
            None,
            None,
            self.clock.now_ms(),
        )
    }

    pub fn append_event_with_meta(
        &self,
        message_id: &str,
        envelope: &[u8],
        content_fingerprint: &str,
        envelope_fingerprint: &str,
        session_id: Option<&str>,
        game_id: Option<&str>,
        sequence_number: Option<u64>,
        sequence_scope: Option<&str>,
    ) -> Result<StoredEvent, StorageError> {
        self.journal.append(
            message_id,
            envelope,
            content_fingerprint,
            envelope_fingerprint,
            session_id,
            game_id,
            sequence_number,
            sequence_scope,
            self.clock.now_ms(),
        )
    }

    pub fn append_batch(
        &self,
        requests: Vec<AppendRequest>,
    ) -> Result<Vec<StoredEvent>, StorageError> {
        self.journal.append_batch(requests, self.clock.now_ms())
    }

    pub fn claim_pending(
        &self,
        owner: &str,
        max_events: usize,
        max_bytes: usize,
        lease_secs: u64,
    ) -> Result<ClaimedBatch, StorageError> {
        self.journal.claim_pending(ClaimRequest {
            owner: LeaseOwnerId(owner.into()),
            maximum_events: max_events,
            maximum_bytes: max_bytes,
            lease_duration_secs: lease_secs,
            now_ms: self.clock.now_ms(),
        })
    }

    pub fn health(&self) -> Result<StorageHealth, StorageError> {
        self.journal.health()
    }

    pub fn assert_healthy(&self) {
        let h = self.health().expect("health check failed");
        assert_eq!(
            h.status,
            StorageHealthStatus::Healthy,
            "expected healthy, got {:?}",
            h.status
        );
    }

    pub fn assert_pending_count(&self, expected: u64) {
        let h = self.health().expect("health check failed");
        assert_eq!(
            h.pending_events, expected,
            "expected {expected} pending events, got {}",
            h.pending_events
        );
    }

    pub fn assert_claimed_count(&self, expected: u64) {
        let h = self.health().expect("health check failed");
        assert_eq!(
            h.claimed_events, expected,
            "expected {expected} claimed events, got {}",
            h.claimed_events
        );
    }

    pub fn assert_event_state(
        &self,
        event: &StoredEvent,
        expected: musterbox_storage::StoredEventState,
    ) {
        let refreshed = self
            .journal
            .get_event(event.storage_id)
            .expect("get_event failed")
            .expect("event not found");
        assert_eq!(
            refreshed.state, expected,
            "event {} state: expected {expected:?}, got {:?}",
            event.message_id, refreshed.state
        );
    }
}

impl Default for StorageTestHarness {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_envelope() -> Vec<u8> {
        br#"{"type":"test","data":"hello"}"#.to_vec()
    }

    #[test]
    fn default_harness_is_healthy() {
        let harness = StorageTestHarness::new();
        harness.assert_healthy();
        harness.assert_pending_count(0);
    }

    #[test]
    fn append_event_returns_pending() {
        let harness = StorageTestHarness::new();
        let ev = harness
            .append_event("msg-1", &sample_envelope(), "cfp", "efp")
            .unwrap();
        assert_eq!(ev.message_id, "msg-1");
        assert_eq!(ev.state, musterbox_storage::StoredEventState::Pending);
        harness.assert_pending_count(1);
    }

    #[test]
    fn append_event_with_meta() {
        let harness = StorageTestHarness::new();
        let ev = harness
            .append_event_with_meta(
                "msg-meta",
                &sample_envelope(),
                "cfp",
                "efp",
                Some("session-1"),
                Some("game-1"),
                Some(42),
                Some("scope-1"),
            )
            .unwrap();
        assert_eq!(ev.session_id.as_deref(), Some("session-1"));
        assert_eq!(ev.game_id.as_deref(), Some("game-1"));
        assert_eq!(ev.sequence_number, Some(42));
        assert_eq!(ev.sequence_scope.as_deref(), Some("scope-1"));
    }

    #[test]
    fn advance_clock_affects_new_events() {
        let harness = StorageTestHarness::with_initial_time(1000);
        let ev1 = harness
            .append_event("early", &sample_envelope(), "cfp", "efp")
            .unwrap();
        assert_eq!(ev1.persisted_at, 1000);

        harness.advance_clock(500);
        assert_eq!(harness.now_ms(), 1500);

        let ev2 = harness
            .append_event("late", &sample_envelope(), "cfp", "efp")
            .unwrap();
        assert_eq!(ev2.persisted_at, 1500);
    }

    #[test]
    fn set_clock() {
        let harness = StorageTestHarness::with_initial_time(1000);
        harness.set_clock(9999);
        assert_eq!(harness.now_ms(), 9999);
    }

    #[test]
    fn append_batch_through_harness() {
        let harness = StorageTestHarness::new();
        let requests = vec![
            AppendRequest {
                message_id: "b-1".into(),
                canonical_envelope: sample_envelope(),
                content_fingerprint: "cfp".into(),
                envelope_fingerprint: "efp".into(),
                session_id: None,
                game_id: None,
                sequence_number: None,
                sequence_scope: None,
            },
            AppendRequest {
                message_id: "b-2".into(),
                canonical_envelope: sample_envelope(),
                content_fingerprint: "cfp".into(),
                envelope_fingerprint: "efp".into(),
                session_id: None,
                game_id: None,
                sequence_number: None,
                sequence_scope: None,
            },
        ];
        let results = harness.append_batch(requests).unwrap();
        assert_eq!(results.len(), 2);
        harness.assert_pending_count(2);
    }

    #[test]
    fn claim_pending_through_harness() {
        let harness = StorageTestHarness::new();
        harness
            .append_event("c1", &sample_envelope(), "cfp", "efp")
            .unwrap();
        harness
            .append_event("c2", &sample_envelope(), "cfp", "efp")
            .unwrap();

        let batch = harness
            .claim_pending("worker-1", 10, 1024 * 1024, 300)
            .unwrap();
        assert_eq!(batch.events_claimed, 2);
        assert_eq!(batch.events[0].lease_owner.as_deref(), Some("worker-1"));
        harness.assert_pending_count(0);
        harness.assert_claimed_count(2);
    }

    #[test]
    fn claim_respects_event_limit() {
        let harness = StorageTestHarness::new();
        harness
            .append_event("e1", &sample_envelope(), "cfp", "efp")
            .unwrap();
        harness
            .append_event("e2", &sample_envelope(), "cfp", "efp")
            .unwrap();
        harness
            .append_event("e3", &sample_envelope(), "cfp", "efp")
            .unwrap();

        let batch = harness.claim_pending("w", 2, 1024 * 1024, 300).unwrap();
        assert_eq!(batch.events_claimed, 2);
        harness.assert_claimed_count(2);
    }

    #[test]
    fn assert_event_state_pending() {
        let harness = StorageTestHarness::new();
        let ev = harness
            .append_event("state-check", &sample_envelope(), "cfp", "efp")
            .unwrap();
        harness.assert_event_state(&ev, musterbox_storage::StoredEventState::Pending);
    }

    #[test]
    fn assert_event_state_claimed() {
        let harness = StorageTestHarness::new();
        let ev = harness
            .append_event("state-claim", &sample_envelope(), "cfp", "efp")
            .unwrap();
        harness.claim_pending("w", 10, 1024 * 1024, 300).unwrap();
        harness.assert_event_state(&ev, musterbox_storage::StoredEventState::Claimed);
    }

    #[test]
    fn full_lifecycle_append_claim_ack() {
        let harness = StorageTestHarness::new();
        let ev = harness
            .append_event("lifecycle", &sample_envelope(), "cfp", "efp")
            .unwrap();

        let batch = harness.claim_pending("w", 10, 1024 * 1024, 300).unwrap();
        assert_eq!(batch.events.len(), 1);

        harness
            .journal()
            .acknowledge(musterbox_storage::AcknowledgeRequest {
                storage_id: batch.events[0].storage_id,
                owner: LeaseOwnerId("w".into()),
                now_ms: harness.now_ms(),
            })
            .unwrap();

        harness.assert_event_state(&ev, musterbox_storage::StoredEventState::Acknowledged);
    }

    #[test]
    fn with_config_respects_limits() {
        let config = StorageConfig {
            max_pending_events: Some(1),
            ..StorageConfig::default()
        };
        let harness = StorageTestHarness::with_config(config);
        harness
            .append_event("q1", &sample_envelope(), "cfp", "efp")
            .unwrap();
        let err = harness
            .append_event("q2", &sample_envelope(), "cfp", "efp")
            .unwrap_err();
        assert_eq!(err.code(), "MBX-STORAGE-010");
    }

    #[test]
    fn duplicate_message_id_rejected() {
        let harness = StorageTestHarness::new();
        harness
            .append_event("dup", &sample_envelope(), "cfp", "efp")
            .unwrap();
        let err = harness
            .append_event("dup", &sample_envelope(), "cfp", "efp")
            .unwrap_err();
        assert_eq!(err.code(), "MBX-STORAGE-008");
    }

    #[test]
    fn health_after_append() {
        let harness = StorageTestHarness::new();
        let h = harness.health().unwrap();
        assert_eq!(h.status, StorageHealthStatus::Healthy);
        assert_eq!(h.pending_events, 0);
        assert_eq!(h.claimed_events, 0);

        harness
            .append_event("h1", &sample_envelope(), "cfp", "efp")
            .unwrap();
        let h = harness.health().unwrap();
        assert_eq!(h.pending_events, 1);
    }

    #[test]
    fn journal_reference_works() {
        let harness = StorageTestHarness::new();
        let journal = harness.journal();
        let h = journal.health().unwrap();
        assert_eq!(h.pending_events, 0);
    }

    #[test]
    fn clock_handle_is_independent() {
        let harness = StorageTestHarness::with_initial_time(500);
        let clock = harness.clock_handle();
        assert_eq!(clock.now_ms(), 500);
        clock.advance(100);
        assert_eq!(harness.now_ms(), 600);
    }
}
