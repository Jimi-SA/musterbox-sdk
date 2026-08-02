//! Deterministic fuzz targets — musterbox SDK.
//!
//! A.4 fuzz verification. Standalone-crate boundary respected: the SDK
//! crates are never modified. These are seeded, deterministic "no-crash"
//! harnesses (SplitMix64 PRNG) that throw malformed / adversarial inputs
//! at parsers, validators, queues, and state machines. Fixed seeds make
//! every run reproducible.

use std::sync::Arc;
use std::time::Duration;

use musterbox_config::{MusterBoxConfig, UnvalidatedConfig, ValidationMode};
use musterbox_event_plane::{ConnectionState, HeartbeatMonitor, SequenceTracker, StateMachine};
use musterbox_event_plane::heartbeat::HeartbeatConfig;
use musterbox_protocol::ProtocolValue;
use musterbox_runtime::{DeliveryClass, EventQueue, QueuedEvent, TimerScheduler};
use musterbox_session::{RedactedToken, redact::redact_token};
use musterbox_storage::{
    EventJournal, ExponentialBackoff, FixedInterval, ManualStorageClock, MemoryEventJournal,
    NoRetry, RetrySchedule, StorageClock, StorageConfig,
};
use musterbox_transport::{
    RetryDecision, RetryPolicy, RetryState, TransportError, TransportErrorCode,
};

/// SplitMix64 — deterministic, seedable, tiny.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: u64) -> u64 {
        debug_assert!(n > 0);
        self.next_u64() % n
    }

    fn fill(&mut self, buf: &mut [u8]) {
        for chunk in buf.chunks_mut(8) {
            let w = self.next_u64().to_le_bytes();
            chunk.copy_from_slice(&w[..chunk.len()]);
        }
    }

    fn random_bytes(&mut self, len: usize) -> Vec<u8> {
        let mut v = vec![0u8; len];
        self.fill(&mut v);
        v
    }
}

const ITERATIONS: u64 = 20_000;

fn lossy(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

// ── musterbox-config ───────────────────────────────────────────────────

#[test]
fn fuzz_config_toml_bytes_never_panic() {
    let mut rng = Rng::new(0xC0FF_EE01);
    for i in 0..ITERATIONS {
        let len = (rng.below(512) as usize).max(1);
        let text = lossy(&rng.random_bytes(len));
        let _ = MusterBoxConfig::from_toml_str(&text);
        let _ = MusterBoxConfig::from_json_str(&text);
        let _ = (i, text); // keep loop alive for determinism checks
    }
}

#[test]
fn fuzz_config_struct_toml_with_random_values_never_panic() {
    let mut rng = Rng::new(0xBADC0DE2);
    for _ in 0..ITERATIONS / 2 {
        let ints = [
            rng.next_u64().to_string(),
            rng.below(1_000_000).to_string(),
            "99999999999999999999".into(),
            "-1".into(),
            "0".into(),
        ];
        let strs = [
            { let l = rng.below(40) as usize + 1; lossy(&rng.random_bytes(l)) },
            format!("g{}", rng.next_u64()),
            " ".into(),
            "---".into(),
        ];
        let gi = rng.below(4) as usize;
        let di = rng.below(4) as usize;
        let iv = rng.below(5) as usize;
        let iw = rng.below(5) as usize;
        let ie = rng.below(5) as usize;
        let env_i = rng.below(6) as usize;
        let log_i = rng.below(7) as usize;
        let bool_i = rng.below(2) as usize;
        let env = [
            "Local", "Sandbox", "Staging", "Production", "not-a-real-env", "",
        ][env_i];
        let log = [
            "Off", "Error", "Warn", "Info", "Debug", "Trace", "Verbose9",
        ][log_i];
        let flag = ["true", "false"][bool_i];
        let toml = format!(
            "[game]\ngame_id = \"{}\"\ndisplay_name = \"{}\"\nenvironment = \"{env}\"\n\
             schema_version = {}\n\
             [sdk]\nlog_level = \"{log}\"\noffline_buffering = {flag}\nevent_queue_capacity = {}\n\
             [transport]\nrequest_timeout_ms = {}\nmax_retry_attempts = {}\n\
             [events]\nbatch_size = {}\n",
            strs[gi],
            strs[di],
            ints[iv],
            ints[iw],
            ints[ie],
            ints[iv],
            ints[iw],
        );
        if let Ok(cfg) = MusterBoxConfig::from_toml_str(&toml) {
            let _ = UnvalidatedConfig::new(cfg).validate(ValidationMode::Standard);
        }
    }
}

// ── musterbox-protocol ─────────────────────────────────────────────────

#[test]
fn fuzz_protocol_json_bytes_never_panic() {
    let mut rng = Rng::new(0xFEE1_DEAD3);
    for _ in 0..ITERATIONS {
        let len = (rng.below(2048) as usize).max(1);
        let text = lossy(&rng.random_bytes(len));
        if let Ok(v) = serde_json::from_str::<ProtocolValue>(&text) {
            let _ = v.validate();
        }
    }
}

fn random_value(rng: &mut Rng, depth: u32) -> serde_json::Value {
    if depth == 0 || rng.below(4) == 0 {
        return match rng.below(7) {
            0 => serde_json::Value::Null,
            1 => serde_json::Value::Bool(rng.below(2) == 0),
            2 => serde_json::Value::from(rng.next_u64() as i64),
            3 => serde_json::Value::from(rng.next_u64()),
            4 => serde_json::Value::from((rng.next_u64() % 10_000) as f64 / 3.0),
            5 => {
                let l = rng.below(40) as usize + 1;
                serde_json::Value::String(lossy(&rng.random_bytes(l)))
            }
            _ => serde_json::Value::from(rng.next_u64() as i64),
        };
    }
    if rng.below(2) == 0 {
        let n = rng.below(4) as usize;
        let items: Vec<serde_json::Value> =
            (0..n).map(|_| random_value(rng, depth - 1)).collect();
        serde_json::Value::Array(items)
    } else {
        let n = rng.below(4) as usize;
        let mut map = serde_json::Map::new();
        for _ in 0..n {
            let l = rng.below(12) as usize + 1;
            let key = lossy(&rng.random_bytes(l));
            map.insert(key, random_value(rng, depth - 1));
        }
        serde_json::Value::Object(map)
    }
}

#[test]
fn fuzz_protocol_structured_json_validate_never_panic() {
    let mut rng = Rng::new(0x600D_CAFE4);
    for _ in 0..ITERATIONS / 4 {
        let tree = random_value(&mut rng, 6);
        let text = tree.to_string();
        if let Ok(v) = serde_json::from_str::<ProtocolValue>(&text) {
            let result = v.validate();
            if let Err(e) = result {
                let msg = &e.0;
                assert!(
                    msg.contains("depth") || msg.contains("string") || msg.contains("array") || msg.contains("key"),
                    "unexpected validation error for bounded value: {e:?}"
                );
            }
        }
    }
}

// ── musterbox-session ──────────────────────────────────────────────────

#[test]
fn fuzz_session_redact_bytes_never_panic() {
    let mut rng = Rng::new(0xA11CE_5EE5);
    for _ in 0..ITERATIONS {
        let len = (rng.below(256) as usize).max(1);
        let text = lossy(&rng.random_bytes(len));
        let out = redact_token(&text);
        if text.is_empty() {
            assert!(out.is_empty());
        } else {
            assert!(!out.is_empty());
        }
        let rt = RedactedToken::new(&text);
        assert_eq!(rt.is_empty(), text.is_empty());
    }
}

// ── musterbox-runtime (event queue + timers) ───────────────────────────

#[test]
fn fuzz_event_queue_priority_and_accounting() {
    let mut rng = Rng::new(0x51F1_51E_6);
    let q = EventQueue::new(4);
    let mut pushed_critical = 0u64;
    let mut pushed_diag = 0u64;
    let mut drained_critical = 0u64;
    let mut drained_diag = 0u64;
    for _ in 0..ITERATIONS {
        match rng.below(4) {
            0 => {
                let class = match rng.below(3) {
                    0 => DeliveryClass::Critical,
                    1 => DeliveryClass::Operational,
                    _ => DeliveryClass::Diagnostic,
                };
                if q.push(QueuedEvent {
                    payload: format!("p{}", rng.next_u64()),
                    delivery_class: class,
                    emitted_at_ms: rng.below(1 << 32),
                })
                .is_ok()
                {
                    match class {
                        DeliveryClass::Critical => pushed_critical += 1,
                        DeliveryClass::Diagnostic => pushed_diag += 1,
                        _ => {}
                    }
                }
            }
            1 => {
                let max = rng.below(32) as usize + 1;
                let drained = q.poll_many(max);
                assert!(drained.len() <= max);
                for e in drained {
                    match e.delivery_class {
                        DeliveryClass::Critical => drained_critical += 1,
                        DeliveryClass::Diagnostic => drained_diag += 1,
                        _ => {}
                    }
                }
                let (c, o, d) = q.depth_by_class();
                assert_eq!(c + o + d, q.total_depth());
            }
            _ => {
                let (c, o, d) = q.depth_by_class();
                assert!(c + o + d >= c);
            }
        }
    }
    loop {
        let batch = q.poll_many(64);
        if batch.is_empty() {
            break;
        }
        for e in batch {
            match e.delivery_class {
                DeliveryClass::Critical => drained_critical += 1,
                DeliveryClass::Diagnostic => drained_diag += 1,
                _ => {}
            }
        }
    }
    assert_eq!(drained_critical, pushed_critical, "critical events must never be dropped");
    assert_eq!(q.total_depth(), 0, "fully draining must empty the queue");
    assert_eq!(
        q.dropped_diagnostic(),
        pushed_diag - drained_diag,
        "diagnostic accounting must match"
    );
}

#[test]
fn fuzz_timer_random_deadlines_never_panic() {
    let mut rng = Rng::new(0x71E7_7E_7);
    let t = TimerScheduler::new(512);
    let mut scheduled = 0u64;
    let mut fired = std::collections::HashSet::new();
    for i in 0..ITERATIONS {
        let deadline = rng.below(1 << 40);
        if t.schedule(deadline, format!("t{i}")).is_ok() {
            scheduled += 1;
        }
        let now = rng.below(1 << 40);
        for payload in t.execute_due(now) {
            assert!(fired.insert(payload), "a timer must fire exactly once");
        }
    }
    for payload in t.execute_due(u64::MAX - 1) {
        assert!(fired.insert(payload), "a timer must fire exactly once");
    }
    assert_eq!(fired.len() as u64, scheduled, "every scheduled timer must eventually fire exactly once");
    assert_eq!(t.pending_count(), 0);
}

// ── musterbox-storage ──────────────────────────────────────────────────

#[test]
fn fuzz_storage_random_access_never_panic() {
    let mut rng = Rng::new(0xC0FFEE_8);
    let clock = Arc::new(ManualStorageClock::new(1_000_000));
    let j = MemoryEventJournal::new(StorageConfig::default(), Arc::clone(&clock) as Arc<dyn StorageClock>);
    for _ in 0..ITERATIONS / 4 {
        let id = format!("id-{}", rng.next_u64());
        let body = { let l = rng.below(128) as usize + 1; rng.random_bytes(l) };
        if let Ok(stored) = j.append(&id, &body, "cfp", "efp", None, None, None, None, clock.now_ms()) {
            let _ = j.get_event(stored.storage_id);
        }
        let _ = j.get_event_by_message_id(&id);
        let _ = j.quota_status();
    }
}

#[test]
fn fuzz_storage_retry_schedules_never_panic() {
    let mut rng = Rng::new(0xF00DBABE9);
    for _ in 0..ITERATIONS {
        let base = rng.below(1 << 20) + 1;
        let max = base.saturating_add(rng.below(1 << 20));
        let attempts = rng.below(64) as u32;
        let now = rng.below(1 << 50);
        let e = ExponentialBackoff {
            base_delay_ms: base,
            max_delay_ms: max.max(base),
            max_attempts: attempts,
            jitter_fraction: 0.5,
        };
        let _ = e.next_attempt(rng.below(128) as u32, now);
        let f = FixedInterval {
            delay_ms: base,
            max_attempts: attempts,
        };
        let _ = f.next_attempt(rng.below(128) as u32, now);
        let _ = NoRetry.next_attempt(0, now);
    }
}

// ── musterbox-transport ────────────────────────────────────────────────

const TRANSPORT_ERRORS: [TransportErrorCode; 14] = [
    TransportErrorCode::RequestTimeout,
    TransportErrorCode::ConnectionFailed,
    TransportErrorCode::TlsHandshakeFailed,
    TransportErrorCode::InvalidResponseFormat,
    TransportErrorCode::ProtocolVersionMismatch,
    TransportErrorCode::RateLimitExceeded,
    TransportErrorCode::IdempotencyCollision,
    TransportErrorCode::AuthenticationRequired,
    TransportErrorCode::AuthorizationForbidden,
    TransportErrorCode::PayloadTooLarge,
    TransportErrorCode::RetryExhausted,
    TransportErrorCode::RequestCancelled,
    TransportErrorCode::EndpointResolutionFailed,
    TransportErrorCode::InvalidIdempotencyKey,
];

#[test]
fn fuzz_retry_state_random_errors_never_panic() {
    let mut rng = Rng::new(0xDEAD_BEEF10);
    for _ in 0..ITERATIONS {
        let policy = RetryPolicy::new(
            (rng.below(16)) as u32,
            Duration::from_millis(rng.below(10_000) + 1),
            Duration::from_millis(rng.below(100_000) + 1),
        );
        let mut s = RetryState::new(policy);
        for _ in 0..rng.below(64) {
            let err = TransportError::new(
                TRANSPORT_ERRORS[(rng.below(TRANSPORT_ERRORS.len() as u64)) as usize],
                { let l = rng.below(32) as usize + 1; lossy(&rng.random_bytes(l)) },
            );
            match s.evaluate(err) {
                RetryDecision::RetryAfterDelay(d) => {
                    assert!(d <= Duration::from_secs(1), "evaluate delay comes from the error's retryability (max 1s for RateLimitExceeded), got {d:?}");
                }
                RetryDecision::DoNotRetry(_) => {
                    assert!(s.attempt() >= 1, "evaluate must record at least one attempt");
                }
            }
        }
    }
}

// ── musterbox-event-plane ──────────────────────────────────────────────

#[test]
fn fuzz_state_machine_random_walk_never_panic() {
    let mut rng = Rng::new(0x51DE_C05A11);
    let mut sm = StateMachine::new();
    for _ in 0..ITERATIONS {
        let target = state_for(rng.below(8) as u8);
        let before = sm.current();
        match sm.transition_to(target) {
            Ok(()) => assert_eq!(sm.current(), target),
            Err(_) => assert_eq!(sm.current(), before, "rejected transitions must not move state"),
        }
    }
}

#[test]
fn fuzz_sequence_tracker_random_ops_never_panic() {
    let mut rng = Rng::new(0x5EED_1122);
    let mut t = SequenceTracker::new();
    let mut last_out = 0u64;
    for _ in 0..ITERATIONS {
        if rng.below(2) == 0 {
            let n = t.allocate_outbound();
            assert!(n > last_out);
            last_out = n;
            let _ = t.record_inbound(rng.below(1 << 32));
        } else {
            let _ = t.record_sent(rng.below(1 << 32));
            let _ = t.record_inbound(rng.below(1 << 32));
        }
    }
}

#[test]
fn fuzz_heartbeat_random_tick_pong_never_panic() {
    let mut rng = Rng::new(0xBEEF_1337);
    for _ in 0..ITERATIONS {
        let cfg = HeartbeatConfig {
            interval: Duration::from_millis(rng.below(1000) + 1),
            timeout: Duration::from_millis(rng.below(1000) + 1),
            max_missed: (rng.below(16) as u32) + 1,
        };
        let m = HeartbeatMonitor::new(cfg);
        let limit = u64::from(m.config().max_missed);
        for _ in 0..rng.below(64) {
            match m.check_timeout() {
                Ok(()) => assert!(m.missed_count() <= limit),
                Err(_) => assert!(m.missed_count() > limit),
            }
            if rng.below(4) == 0 {
                m.record_pong();
                assert!(m.is_healthy());
            }
        }
    }
}

fn state_for(i: u8) -> ConnectionState {
    match i % 8 {
        0 => ConnectionState::Disconnected,
        1 => ConnectionState::Connecting,
        2 => ConnectionState::Authenticating,
        3 => ConnectionState::Connected,
        4 => ConnectionState::Degraded,
        5 => ConnectionState::Reconnecting,
        6 => ConnectionState::Closing,
        _ => ConnectionState::Closed,
    }
}
