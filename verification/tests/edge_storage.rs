//! Edge-case verification — musterbox-storage (20 tests).

use std::sync::Arc;

use musterbox_storage::{
    AppendRequest, ClaimRequest, EventJournal, ExponentialBackoff, FixedInterval, LeaseOwnerId,
    ManualStorageClock, MemoryEventJournal, NoRetry, RetrySchedule, StorageClock, StorageConfig,
    StorageError, StoredEventState, is_valid_transition, validate_transition,
};

fn make_journal() -> (MemoryEventJournal, Arc<ManualStorageClock>) {
    let clock = Arc::new(ManualStorageClock::new(1_000_000));
    let journal = MemoryEventJournal::new(
        StorageConfig::default(),
        Arc::clone(&clock) as Arc<dyn StorageClock>,
    );
    (journal, clock)
}

fn append_sample(j: &MemoryEventJournal, id: &str, ts: u64) {
    j.append(id, b"{}", "cfp", "efp", None, None, None, None, ts).unwrap();
}

fn owner(name: &str) -> LeaseOwnerId {
    LeaseOwnerId(name.to_string())
}

#[test]
fn memory_append_returns_pending() {
    let (j, _) = make_journal();
    let e = j.append("m1", b"{}", "cfp", "efp", Some("s1"), Some("g1"), Some(1), Some("session"), 100).unwrap();
    assert_eq!(e.state, StoredEventState::Pending);
    assert_eq!(e.message_id, "m1");
    assert_eq!(e.session_id.as_deref(), Some("s1"));
    assert_eq!(e.attempt_count, 0);
}

#[test]
fn memory_duplicate_message_id_rejected() {
    let (j, _) = make_journal();
    append_sample(&j, "dup", 1);
    let err = j.append("dup", b"{}", "cfp", "efp", None, None, None, None, 2).unwrap_err();
    assert_eq!(err.code(), "MBX-STORAGE-008");
}

#[test]
fn memory_claim_returns_events() {
    let (j, _) = make_journal();
    append_sample(&j, "a", 1);
    append_sample(&j, "b", 2);
    let batch = j.claim_pending(ClaimRequest {
        owner: owner("w1"),
        maximum_events: 10,
        maximum_bytes: 1_000_000,
        lease_duration_secs: 60,
        now_ms: 100,
    }).unwrap();
    assert_eq!(batch.events_claimed, 2);
    assert!(batch.events.iter().all(|e| e.state == StoredEventState::Claimed));
}

#[test]
fn memory_claim_respects_maximum() {
    let (j, _) = make_journal();
    for i in 0..5 {
        append_sample(&j, &format!("m{i}"), i);
    }
    let batch = j.claim_pending(ClaimRequest {
        owner: owner("w1"),
        maximum_events: 2,
        maximum_bytes: 1_000_000,
        lease_duration_secs: 60,
        now_ms: 100,
    }).unwrap();
    assert_eq!(batch.events_claimed, 2);
}

#[test]
fn memory_acknowledge_sets_terminal() {
    let (j, _) = make_journal();
    append_sample(&j, "a", 1);
    let batch = j.claim_pending(ClaimRequest {
        owner: owner("w1"),
        maximum_events: 10,
        maximum_bytes: 1_000_000,
        lease_duration_secs: 60,
        now_ms: 100,
    }).unwrap();
    let id = batch.events[0].storage_id;
    j.acknowledge(musterbox_storage::AcknowledgeRequest { storage_id: id, owner: owner("w1"), now_ms: 200 }).unwrap();
    let e = j.get_event(id).unwrap().unwrap();
    assert_eq!(e.state, StoredEventState::Acknowledged);
    assert_eq!(e.acknowledged_at, Some(200));
}

#[test]
fn memory_acknowledge_wrong_owner_fails() {
    let (j, _) = make_journal();
    append_sample(&j, "a", 1);
    let batch = j.claim_pending(ClaimRequest {
        owner: owner("w1"),
        maximum_events: 10,
        maximum_bytes: 1_000_000,
        lease_duration_secs: 60,
        now_ms: 100,
    }).unwrap();
    let id = batch.events[0].storage_id;
    let err = j.acknowledge(musterbox_storage::AcknowledgeRequest { storage_id: id, owner: owner("intruder"), now_ms: 200 }).unwrap_err();
    assert_eq!(err.code(), "MBX-STORAGE-014");
}

#[test]
fn memory_reject_after_claim() {
    let (j, _) = make_journal();
    append_sample(&j, "bad", 1);
    let batch = j.claim_pending(ClaimRequest {
        owner: owner("w1"),
        maximum_events: 10,
        maximum_bytes: 1_000_000,
        lease_duration_secs: 60,
        now_ms: 100,
    }).unwrap();
    j.reject(musterbox_storage::RejectRequest {
        storage_id: batch.events[0].storage_id,
        owner: Some(owner("w1")),
        error_code: "E_BAD".into(),
        error_message: "nope".into(),
        now_ms: 200,
    }).unwrap();
    let e = j.get_event(batch.events[0].storage_id).unwrap().unwrap();
    assert_eq!(e.state, StoredEventState::Rejected);
    assert_eq!(e.last_error_code.as_deref(), Some("E_BAD"));
}

#[test]
fn memory_release_claim_back_to_pending() {
    let (j, _) = make_journal();
    append_sample(&j, "a", 1);
    let batch = j.claim_pending(ClaimRequest {
        owner: owner("w1"),
        maximum_events: 10,
        maximum_bytes: 1_000_000,
        lease_duration_secs: 60,
        now_ms: 100,
    }).unwrap();
    j.release_claim(musterbox_storage::ReleaseClaimRequest {
        storage_id: batch.events[0].storage_id,
        owner: owner("w1"),
        reschedule: true,
        now_ms: 200,
    }).unwrap();
    let e = j.get_event(batch.events[0].storage_id).unwrap().unwrap();
    assert_eq!(e.state, StoredEventState::Pending);
}

#[test]
fn memory_recover_expired_claims() {
    let (j, clock) = make_journal();
    append_sample(&j, "a", 1);
    j.claim_pending(ClaimRequest {
        owner: owner("w1"),
        maximum_events: 10,
        maximum_bytes: 1_000_000,
        lease_duration_secs: 60,
        now_ms: 100,
    }).unwrap();
    clock.advance(61_000);
    let report = j.recover_expired_claims(clock.now_ms()).unwrap();
    assert_eq!(report.claims_recovered, 1);
}

#[test]
fn memory_dead_letter_requeue_cycle() {
    let (j, _) = make_journal();
    append_sample(&j, "a", 1);
    let id = j.get_event_by_message_id("a").unwrap().unwrap().storage_id;
    j.dead_letter(id, "E_HARD", "give up", 200).unwrap();
    assert_eq!(j.get_event(id).unwrap().unwrap().state, StoredEventState::DeadLetter);
    j.requeue_dead_letter(id, "operator retry", "ops", 300).unwrap();
    assert_eq!(j.get_event(id).unwrap().unwrap().state, StoredEventState::Pending);
}

#[test]
fn memory_discard_pending() {
    let (j, _) = make_journal();
    append_sample(&j, "a", 1);
    let id = j.get_event_by_message_id("a").unwrap().unwrap().storage_id;
    j.discard(id, 200).unwrap();
    assert_eq!(j.get_event(id).unwrap().unwrap().state, StoredEventState::Discarded);
}

#[test]
fn memory_retention_removes_expired_terminal() {
    let (j, clock) = make_journal();
    append_sample(&j, "a", 1);
    let id = j.get_event_by_message_id("a").unwrap().unwrap().storage_id;
    j.discard(id, 100).unwrap();
    clock.advance(100_000);
    let report = j.run_retention(clock.now_ms(), Some(1_000), None).unwrap();
    assert!(report.discarded_removed >= 1);
    assert!(j.get_event(id).unwrap().is_none());
}

#[test]
fn memory_get_by_message_id_missing() {
    let (j, _) = make_journal();
    assert!(j.get_event_by_message_id("nope").unwrap().is_none());
}

#[test]
fn memory_batch_append_atomic() {
    let (j, _) = make_journal();
    let mut batch = Vec::new();
    for i in 0..3 {
        batch.push(AppendRequest {
            message_id: format!("b{i}"),
            canonical_envelope: b"{}".to_vec(),
            content_fingerprint: "cfp".into(),
            envelope_fingerprint: "efp".into(),
            session_id: None,
            game_id: None,
            sequence_number: None,
            sequence_scope: None,
        });
    }
    let stored = j.append_batch(batch, 100).unwrap();
    assert_eq!(stored.len(), 3);
    assert_eq!(j.quota_status().unwrap().pending_events, 3);
}

#[test]
fn memory_quota_status_reports() {
    let (j, _) = make_journal();
    append_sample(&j, "a", 1);
    let q = j.quota_status().unwrap();
    assert_eq!(q.pending_events, 1);
    assert_eq!(q.claimed_events, 0);
}

#[test]
fn memory_diagnostics_and_health() {
    let (j, _) = make_journal();
    let h = j.health().unwrap();
    assert!(h.writable);
    assert_eq!(h.status, musterbox_storage::StorageHealthStatus::Healthy);
    let d = j.diagnostics().unwrap();
    assert!(d.schema_version >= 1);
}

#[test]
fn transition_pending_claim_valid() {
    assert!(is_valid_transition(StoredEventState::Pending, StoredEventState::Claimed));
    assert!(validate_transition(StoredEventState::Claimed, StoredEventState::Acknowledged).is_ok());
}

#[test]
fn transition_terminal_is_frozen() {
    assert!(!is_valid_transition(StoredEventState::Acknowledged, StoredEventState::Pending));
    assert!(validate_transition(StoredEventState::Acknowledged, StoredEventState::Pending).is_err());
    assert!(StoredEventState::Acknowledged.is_terminal());
    assert!(StoredEventState::Pending.is_active());
}

#[test]
fn transition_helpers_agree() {
    use musterbox_storage::transition::{accepts_new_events, is_claimable, is_retention_eligible, valid_targets};
    assert!(accepts_new_events(StoredEventState::Pending));
    assert!(!accepts_new_events(StoredEventState::DeadLetter));
    assert!(is_claimable(StoredEventState::Pending));
    assert!(!is_claimable(StoredEventState::Rejected));
    assert!(is_retention_eligible(StoredEventState::DeadLetter));
    assert!(is_retention_eligible(StoredEventState::Discarded));
    assert!(!is_retention_eligible(StoredEventState::Acknowledged));
    assert!(valid_targets(StoredEventState::Claimed).contains(&StoredEventState::Acknowledged));
}

#[test]
fn error_is_retryable_mapping() {
    assert!(StorageError::backend_unavailable("down").is_retryable());
    assert!(StorageError::lease_expired("expired").is_retryable());
    assert!(!StorageError::invalid_config("bad").is_retryable());
    assert!(!StorageError::duplicate_message("dup").is_retryable());
    assert_eq!(StorageError::quota_exceeded("full").code(), "MBX-STORAGE-010");
}

#[test]
fn exponential_backoff_deterministic_and_bounded() {
    let s = ExponentialBackoff { base_delay_ms: 100, max_delay_ms: 10_000, max_attempts: 5, jitter_fraction: 0.0 };
    let a1 = s.next_attempt(0, 0).unwrap();
    let a2 = s.next_attempt(0, 0).unwrap();
    assert_eq!(a1, a2);
    assert!(a1 > 0);
    assert_eq!(s.max_attempts(), 5);
    assert!(s.next_attempt(5, 0).is_none());
}

#[test]
fn retry_policies_bounds() {
    let f = FixedInterval { delay_ms: 50, max_attempts: 3 };
    assert_eq!(f.next_attempt(1, 1000), Some(1050));
    assert!(f.next_attempt(3, 1000).is_none());
    let n = NoRetry;
    assert!(n.next_attempt(0, 0).is_none());
    assert_eq!(n.max_attempts(), 1);
}
