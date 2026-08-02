//! High-volume stress verification — musterbox SDK.
//!
//! A.5 stress tests. Large counts, tight invariants, and one real
//! multi-threaded producer/consumer soak over the thread-safe event queue.
//! Standalone-crate boundary respected: SDK crates are never modified.

use std::sync::Arc;
use std::time::Duration;

use musterbox_event_plane::{ConnectionState, HeartbeatMonitor, SequenceTracker, StateMachine};
use musterbox_event_plane::heartbeat::HeartbeatConfig;
use musterbox_runtime::{DeliveryClass, EventQueue, QueuedEvent, TimerScheduler};
use musterbox_session::{RedactedToken, redact::redact_token};
use musterbox_storage::{
    AcknowledgeRequest, ClaimRequest, EventJournal, ExponentialBackoff, LeaseOwnerId,
    ManualStorageClock, MemoryEventJournal, RejectRequest, RetrySchedule, SqliteEventJournal,
    StorageClock, StorageConfig, StoredEventState,
};
use musterbox_transport::{RetryDecision, RetryPolicy, RetryState, TransportError, TransportErrorCode};

fn owner(name: &str) -> LeaseOwnerId {
    LeaseOwnerId(name.to_string())
}

fn claim_req(owner_name: &str, now: u64) -> ClaimRequest {
    ClaimRequest {
        owner: owner(owner_name),
        maximum_events: 64,
        maximum_bytes: 1 << 20,
        lease_duration_secs: 60,
        now_ms: now,
    }
}

// ── event plane: queue ─────────────────────────────────────────────────

#[test]
fn stress_event_queue_high_volume_priority_order() {
    let q = EventQueue::new(32);
    let mut pushed = (0u64, 0u64, 0u64);
    for i in 0..100_000u64 {
        let class = match i % 3 {
            0 => DeliveryClass::Critical,
            1 => DeliveryClass::Operational,
            _ => DeliveryClass::Diagnostic,
        };
        q.push(QueuedEvent {
            payload: format!("e{i}"),
            delivery_class: class,
            emitted_at_ms: i,
        })
        .unwrap();
        match class {
            DeliveryClass::Critical => pushed.0 += 1,
            DeliveryClass::Operational => pushed.1 += 1,
            DeliveryClass::Diagnostic => pushed.2 += 1,
        }
        if i % 7 == 0 {
            let drained = q.poll_many(16);
            for e in drained {
                match e.delivery_class {
                    DeliveryClass::Critical => pushed.0 -= 1,
                    DeliveryClass::Operational => pushed.1 -= 1,
                    DeliveryClass::Diagnostic => pushed.2 -= 1,
                }
            }
        }
    }
    let mut order_ok = true;
    let mut last_rank = 0u8;
    loop {
        let batch = q.poll_many(128);
        if batch.is_empty() {
            break;
        }
        for e in batch {
            let rank = match e.delivery_class {
                DeliveryClass::Critical => 0,
                DeliveryClass::Operational => 1,
                DeliveryClass::Diagnostic => 2,
            };
            order_ok &= rank >= last_rank;
            last_rank = rank;
            match e.delivery_class {
                DeliveryClass::Critical => pushed.0 -= 1,
                DeliveryClass::Operational => pushed.1 -= 1,
                DeliveryClass::Diagnostic => pushed.2 -= 1,
            }
        }
    }
    assert!(order_ok, "poll order must respect priority: critical > operational > diagnostic");
    assert_eq!(q.total_depth(), 0);
    assert_eq!(pushed, (0, 0, 0), "every accepted event must eventually be drained exactly once");
}

#[test]
fn stress_event_queue_concurrent_producers_consumer() {
    const PRODUCERS: usize = 4;
    const PER_PRODUCER: u64 = 25_000;
    let q = Arc::new(EventQueue::new(64));
    let mut handles = Vec::new();
    for p in 0..PRODUCERS {
        let q = Arc::clone(&q);
        handles.push(std::thread::spawn(move || {
            let mut counts = (0u64, 0u64, 0u64);
            for i in 0..PER_PRODUCER {
                let class = match i % 3 {
                    0 => DeliveryClass::Critical,
                    1 => DeliveryClass::Operational,
                    _ => DeliveryClass::Diagnostic,
                };
                q.push(QueuedEvent {
                    payload: format!("p{p}-{i}"),
                    delivery_class: class,
                    emitted_at_ms: i,
                })
                .unwrap();
                match class {
                    DeliveryClass::Critical => counts.0 += 1,
                    DeliveryClass::Operational => counts.1 += 1,
                    DeliveryClass::Diagnostic => counts.2 += 1,
                }
            }
            counts
        }));
    }
    let mut critical_pushed = 0u64;
    let mut operational_pushed = 0u64;
    let mut diagnostic_pushed = 0u64;
    for h in handles {
        let (c, o, d) = h.join().expect("producer must not panic");
        critical_pushed += c;
        operational_pushed += o;
        diagnostic_pushed += d;
    }
    let mut critical_drained = 0u64;
    let mut operational_drained = 0u64;
    let mut diagnostic_drained = 0u64;
    loop {
        let batch = q.poll_many(1024);
        if batch.is_empty() {
            break;
        }
        for e in batch {
            match e.delivery_class {
                DeliveryClass::Critical => critical_drained += 1,
                DeliveryClass::Operational => operational_drained += 1,
                DeliveryClass::Diagnostic => diagnostic_drained += 1,
            }
        }
    }
    assert_eq!(critical_drained, critical_pushed, "critical events must never be dropped, even under concurrency");
    assert!(operational_drained <= operational_pushed, "operational events may be dropped under load, never invented");
    assert_eq!(
        q.dropped_diagnostic() + diagnostic_drained,
        diagnostic_pushed,
        "diagnostic accounting must reconcile"
    );
    assert_eq!(q.total_depth(), 0);
}

// ── event plane: timers ────────────────────────────────────────────────

#[test]
fn stress_timer_50k_sweep_exactly_once_in_deadline_order() {
    const N: u64 = 50_000;
    let t = TimerScheduler::new(N as usize);
    let mut rng = SplitMix(0x51E_5);
    let mut scheduled = 0u64;
    let mut deadline_of = std::collections::HashMap::new();
    for _ in 0..N {
        let deadline = rng.below(1_000_000);
        if t.schedule(deadline, format!("t{deadline}-{scheduled}")).is_ok() {
            deadline_of.insert(scheduled, deadline);
            scheduled += 1;
        }
    }
    assert_eq!(scheduled, N);
    let mut fired = 0u64;
    let mut prev_deadline: Option<u64> = None;
    let mut now = 0u64;
    while t.pending_count() > 0 {
        now += 97;
        for payload in t.execute_due(now) {
            let (deadline, _) = payload.split_once('-').expect("tag format t<deadline>-<n>");
            let deadline: u64 = deadline[1..].parse().unwrap();
            if let Some(p) = prev_deadline {
                assert!(deadline >= p, "timers must fire in non-decreasing deadline order");
            }
            prev_deadline = Some(deadline);
            fired += 1;
        }
    }
    assert_eq!(fired, scheduled, "each timer must fire exactly once");
    assert_eq!(t.pending_count(), 0);
}

// ── event plane: sequence ──────────────────────────────────────────────

#[test]
fn stress_sequence_tracker_1m_outbound_monotonic() {
    const N: u64 = 1_000_000;
    let mut t = SequenceTracker::new();
    let mut prev = 0u64;
    for _ in 0..N {
        let next = t.allocate_outbound();
        assert!(next > prev);
        prev = next;
    }
    assert_eq!(t.outbound_sent(), N);
    assert_eq!(t.next_outbound(), N + 1);
    assert_eq!(t.outbound_acknowledged(), 0);
}

// ── storage: memory journal ────────────────────────────────────────────

#[test]
fn stress_memory_journal_10k_lifecycle() {
    const N: u64 = 10_000;
    let clock = Arc::new(ManualStorageClock::new(1_000_000));
    let j = MemoryEventJournal::new(StorageConfig::default(), Arc::clone(&clock) as Arc<dyn StorageClock>);
    for i in 0..N {
        j.append(&format!("m{i}"), b"{}", "cfp", "efp", None, None, None, None, clock.now_ms()).unwrap();
    }
    assert_eq!(j.quota_status().unwrap().pending_events, N);
    let mut claimed = 0u64;
    let mut acked = 0u64;
    while claimed < N {
        let batch = j.claim_pending(claim_req("worker-1", clock.now_ms())).unwrap();
        assert!(batch.events_claimed as u64 <= N - claimed);
        for (idx, e) in batch.events.iter().enumerate() {
            assert_eq!(e.state, StoredEventState::Claimed);
            let id = e.storage_id;
            if (claimed + idx as u64) % 2 == 0 {
                j.acknowledge(AcknowledgeRequest { storage_id: id, owner: owner("worker-1"), now_ms: clock.now_ms() }).unwrap();
                acked += 1;
            } else {
                j.reject(RejectRequest {
                    storage_id: id,
                    owner: Some(owner("worker-1")),
                    error_code: "E_TEMP".into(),
                    error_message: "stress reject".into(),
                    now_ms: clock.now_ms(),
                }).unwrap();
            }
        }
        claimed += batch.events_claimed as u64;
    }
    assert_eq!(claimed, N);
    assert_eq!(j.quota_status().unwrap().pending_events, 0);
    assert_eq!(j.quota_status().unwrap().claimed_events, 0);
    let a = j.get_event_by_message_id("m0").unwrap().unwrap();
    assert_eq!(a.state, StoredEventState::Acknowledged);
    assert_eq!(a.acknowledged_at, Some(1_000_000));
    let r = j.get_event_by_message_id("m1").unwrap().unwrap();
    assert_eq!(r.state, StoredEventState::Rejected);
    assert_eq!(r.last_error_code.as_deref(), Some("E_TEMP"));
    assert_eq!(acked, N / 2);
}

// ── storage: sqlite journal ────────────────────────────────────────────

#[test]
fn stress_sqlite_journal_roundtrip_and_retention() {
    const N: u64 = 10_000;
    let clock = Arc::new(ManualStorageClock::new(1_000_000));
    let j = SqliteEventJournal::open_memory(StorageConfig::default(), Arc::clone(&clock) as Arc<dyn StorageClock>).unwrap();
    for i in 0..N {
        j.append(&format!("m{i}"), format!("{{\"i\":{i}}}").as_bytes(), "cfp", "efp", None, None, None, None, clock.now_ms()).unwrap();
    }
    let q = j.quota_status().unwrap();
    assert_eq!(q.pending_events, N);
    let mut last_id = 0u64;
    let mut claimed = 0u64;
    let mut claimed_events = Vec::new();
    while claimed < N {
        let batch = j.claim_pending(claim_req("sqlite-worker", clock.now_ms())).unwrap();
        assert!(batch.events_claimed as u64 <= N - claimed);
        claimed += batch.events_claimed as u64;
        for e in batch.events {
            assert!(e.storage_id.0 > last_id, "sqlite storage ids must be strictly increasing");
            last_id = e.storage_id.0;
            assert_eq!(e.content_fingerprint, "cfp");
            claimed_events.push(e);
        }
    }
    assert_eq!(claimed, N);
    assert_eq!(claimed_events.len() as u64, N);
    let mut acked = 0u64;
    for e in claimed_events.iter() {
        j.acknowledge(AcknowledgeRequest { storage_id: e.storage_id, owner: owner("sqlite-worker"), now_ms: clock.now_ms() }).unwrap();
        acked += 1;
    }
    assert_eq!(acked, N);
    assert_eq!(claimed_events.len() as u64, N);
    assert_eq!(j.get_event_by_message_id("m500").unwrap().unwrap().state, StoredEventState::Acknowledged);
    j.append("m-discard", b"{}", "cfp", "efp", None, None, None, None, clock.now_ms()).unwrap();
    let discard_id = j.get_event_by_message_id("m-discard").unwrap().unwrap().storage_id;
    j.discard(discard_id, clock.now_ms()).unwrap();
    assert_eq!(j.get_event(discard_id).unwrap().unwrap().state, StoredEventState::Discarded);
    clock.advance(200_000);
    let report = j.run_retention(clock.now_ms(), Some(10_000), None).unwrap();
    assert!(report.discarded_removed >= 1, "discarded events must be retention-eligible");
    assert_eq!(report.acknowledged_removed, 0, "acknowledged events are the audit trail and are never retention-removed");
}

// ── transport: retry exhaustion ────────────────────────────────────────

#[test]
fn stress_retry_exhaustion_many_policies() {
    for max_attempts in 1..=8u32 {
        for _ in 0..500 {
            let policy = RetryPolicy::new(
                max_attempts,
                Duration::from_millis(1),
                Duration::from_millis(10),
            );
            let mut s = RetryState::new(policy);
            let mut attempts = 0u32;
            loop {
                let err = TransportError::new(TransportErrorCode::RequestTimeout, "down");
                match s.evaluate(err) {
                    RetryDecision::RetryAfterDelay(_) => {
                        attempts += 1;
                        assert!(attempts < max_attempts);
                    }
                    RetryDecision::DoNotRetry(_) => {
                        attempts += 1;
                        assert_eq!(attempts, max_attempts, "DoNotRetry must arrive exactly at max_attempts");
                        break;
                    }
                }
            }
            assert!(!s.should_retry());
        }
    }
}

// ── storage: retry schedules ───────────────────────────────────────────

#[test]
fn stress_backoff_monotonic_and_bounded() {
    let s = ExponentialBackoff {
        base_delay_ms: 100,
        max_delay_ms: 10_000,
        max_attempts: 100,
        jitter_fraction: 0.0,
    };
    let mut prev: Option<u64> = None;
    let mut attempts = 0u32;
    let mut last = 0u64;
    while let Some(next) = s.next_attempt(attempts, 0) {
        assert!(next <= 10_000, "backoff must never exceed max_delay_ms");
        assert!(next >= last, "backoff must be non-decreasing");
        assert!(prev.map_or(true, |p| next >= p));
        prev = Some(next);
        last = next;
        attempts += 1;
        assert!(attempts < 10_000);
    }
    assert_eq!(attempts, 100, "exhaustion must occur exactly at max_attempts");
}

// ── event plane: heartbeat ─────────────────────────────────────────────

#[test]
fn stress_heartbeat_tick_pong_window() {
    let m = HeartbeatMonitor::new(HeartbeatConfig {
        interval: Duration::from_millis(100),
        timeout: Duration::from_millis(500),
        max_missed: 4,
    });
    let mut rng = SplitMix(0xBEAD);
    let mut errors = 0u64;
    let mut window_ticks = 0u64;
    for _ in 0..50_000 {
        match m.check_timeout() {
            Ok(()) => {}
            Err(_) => errors += 1,
        }
        window_ticks += 1;
        assert!(m.is_healthy() == (m.missed_count() < 4));
        if rng.below(50) == 0 {
            assert_eq!(errors, window_ticks.saturating_sub(4), "errors within a window = ticks beyond max_missed");
            m.record_pong();
            assert_eq!(m.missed_count(), 0);
            assert!(m.is_healthy());
            errors = 0;
            window_ticks = 0;
        }
    }
}

// ── event plane: state machine walk ────────────────────────────────────

#[test]
fn stress_state_machine_100k_walk() {
    let mut rng = SplitMix(0x5EED);
    let mut sm = StateMachine::new();
    let mut reachable = std::collections::HashSet::new();
    reachable.insert(sm.current());
    for _ in 0..100_000 {
        let target = match rng.below(8) {
            0 => ConnectionState::Disconnected,
            1 => ConnectionState::Connecting,
            2 => ConnectionState::Authenticating,
            3 => ConnectionState::Connected,
            4 => ConnectionState::Degraded,
            5 => ConnectionState::Reconnecting,
            6 => ConnectionState::Closing,
            _ => ConnectionState::Closed,
        };
        let before = sm.current();
        if sm.transition_to(target).is_ok() {
            assert_eq!(sm.current(), target);
            reachable.insert(target);
        } else {
            assert_eq!(sm.current(), before);
        }
    }
    assert!(reachable.len() >= 4, "the walk must reach a reasonable portion of the state space");
}

// ── session: redaction volume ──────────────────────────────────────────

#[test]
fn stress_redact_100k_tokens() {
    let mut rng = SplitMix(0xACCE55);
    for _ in 0..100_000 {
        let len = (rng.below(80) as usize) + 1;
        let token: String = (0..len)
            .map(|_| b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_.~"[rng.below(66) as usize] as char)
            .collect();
        let redacted = redact_token(&token);
        if token.len() <= 8 {
            assert_eq!(redacted, "[REDACTED]");
        } else {
            let prefix: String = token.chars().take(4).collect();
            assert_eq!(redacted, format!("{prefix}...[REDACTED]"));
        }
        let rt = RedactedToken::new(&token);
        assert!(!rt.is_empty());
    }
}

// ── helpers ────────────────────────────────────────────────────────────

struct SplitMix(u64);

impl SplitMix {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (z ^ (z >> 31)) % n
    }
}
