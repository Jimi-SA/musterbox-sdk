//! Property-based verification — musterbox SDK (29 proptest properties).
//!
//! Exercises cross-cutting invariants across config, protocol, runtime,
//! transport, storage, session, and event-plane crates.

use std::sync::Arc;
use std::time::Duration;

use proptest::prelude::*;

use musterbox_config::{
    AuthConfig, DiagnosticsConfig, Environment, EventConfig, GameConfig, LogLevel, MusterBoxConfig,
    SdkConfig, SessionConfig, TransportConfig, UnvalidatedConfig, ValidationMode, WebSocketConfig,
    redact::{looks_like_secret, redact_value},
};
use musterbox_event_plane::{
    ConnectionState, HeartbeatMonitor, SequenceTracker, StateMachine, WsErrorCode,
    heartbeat::HeartbeatConfig,
};
use musterbox_protocol::ProtocolValue;
use musterbox_runtime::{DeliveryClass, EventQueue, QueuedEvent, TimerScheduler};
use musterbox_session::{RedactedToken, redact::redact_token};
use musterbox_storage::{
    AppendRequest, ClaimRequest, EventJournal, ExponentialBackoff, FixedInterval, LeaseOwnerId,
    ManualStorageClock, MemoryEventJournal, RetrySchedule, StorageClock, StorageConfig,
    StoredEventState, is_valid_transition,
};
use musterbox_storage::transition::valid_targets;
use musterbox_transport::{
    CorrelationId, IdempotencyTracker, RetryDecision, RetryPolicy, RetryState, TransportError,
    TransportErrorCode,
};

proptest! {
    // ── musterbox-config ────────────────────────────────────────────────

    #[test]
    fn config_normalize_is_idempotent(cfg in arb_valid_config()) {
        let once = cfg.normalize();
        let twice = once.normalize();
        assert_eq!(once.game.game_id, twice.game.game_id);
        assert_eq!(once.game.display_name, twice.game.display_name);
        assert_eq!(once.schema_version, twice.schema_version);
        assert_eq!(once.schema_version, 1);
    }

    #[test]
    fn config_normalize_trims_and_validates(cfg in arb_valid_config()) {
        let normalized = cfg.normalize();
        assert_eq!(normalized.game.game_id, normalized.game.game_id.trim());
        assert!(!normalized.validate(ValidationMode::Standard).has_errors());
    }

    #[test]
    fn config_redact_is_idempotent(s in ".*") {
        assert_eq!(redact_value(&redact_value(&s)), redact_value(&s));
        if looks_like_secret(&s) {
            assert_eq!(redact_value(&s), "[REDACTED]");
        } else {
            assert_eq!(redact_value(&s), s);
        }
    }

    #[test]
    fn config_fingerprint_deterministic_across_parses(cfg in arb_valid_config()) {
        let toml = toml::to_string(&cfg).expect("serialize toml");
        let a = MusterBoxConfig::from_toml_str(&toml).expect("parse a");
        let b = MusterBoxConfig::from_toml_str(&toml).expect("parse b");
        let fa = UnvalidatedConfig::new(a).validate(ValidationMode::Standard).expect("valid a").fingerprint();
        let fb = UnvalidatedConfig::new(b).validate(ValidationMode::Standard).expect("valid b").fingerprint();
        assert_eq!(fa, fb);
        assert_eq!(fa.len(), "sha256:".len() + 64, "fingerprint must be sha256 prefix + hex digest");
    }

    // ── musterbox-protocol ──────────────────────────────────────────────

    #[test]
    fn protocol_value_serde_roundtrip(v in arb_value(4)) {
        let j = serde_json::to_string(&v).expect("serialize");
        let back: ProtocolValue = serde_json::from_str(&j).expect("deserialize");
        assert!(value_semantic_eq(&back, &v), "JSON roundtrip must preserve the numeric value (Integer/Unsigned variant may collapse to Integer when it fits i64)\n v={v:?}\n back={back:?}");
    }

    #[test]
    fn protocol_value_bounded_depth_validates(v in arb_value(4)) {
        assert!(v.validate().is_ok());
    }

    #[test]
    fn protocol_value_depth_dominates_children(v in arb_value(3)) {
        if let ProtocolValue::Array(items) = &v {
            if let Some(child) = items.iter().map(ProtocolValue::depth).max() {
                assert!(v.depth() > child);
            }
        }
        if let ProtocolValue::Object(pairs) = &v {
            if let Some(child) = pairs.iter().map(|(_, val)| val.depth()).max() {
                assert!(v.depth() > child);
            }
        }
    }

    #[test]
    fn protocol_value_validate_detects_oversize_string(s in "[a-z]{0,64}") {
        let ok = ProtocolValue::String(s);
        assert!(ok.validate().is_ok());
        let too_long = ProtocolValue::String("x".repeat(8192 + 1));
        assert!(too_long.validate().is_err());
    }

    // ── musterbox-runtime ───────────────────────────────────────────────

    #[test]
    fn runtime_event_queue_priority_order(crit in 0..6usize, oper in 0..6usize, diag in 0..6usize) {
        let q = EventQueue::new(64);
        for i in 0..oper {
            q.push(QueuedEvent { payload: format!("o{i}"), delivery_class: DeliveryClass::Operational, emitted_at_ms: i as u64 }).unwrap();
        }
        for i in 0..diag {
            q.push(QueuedEvent { payload: format!("d{i}"), delivery_class: DeliveryClass::Diagnostic, emitted_at_ms: i as u64 }).unwrap();
        }
        for i in 0..crit {
            q.push(QueuedEvent { payload: format!("c{i}"), delivery_class: DeliveryClass::Critical, emitted_at_ms: i as u64 }).unwrap();
        }
        let mut out = Vec::new();
        while let Some(e) = q.poll_one() {
            out.push(e);
        }
        let n = out.len();
        let first_oper = out.iter().position(|e| matches!(e.delivery_class, DeliveryClass::Operational));
        let first_diag = out.iter().position(|e| matches!(e.delivery_class, DeliveryClass::Diagnostic));
        let mut seen_diag = false;
        let mut seen_oper = false;
        for e in &out {
            match e.delivery_class {
                DeliveryClass::Critical => assert!(!seen_oper && !seen_diag, "critical after lower priority"),
                DeliveryClass::Operational => { seen_oper = true; assert!(!seen_diag, "operational after diagnostic"); }
                DeliveryClass::Diagnostic => seen_diag = true,
            }
        }
        assert_eq!(n, crit + oper + diag);
        assert_eq!(first_oper.is_some(), oper > 0);
        assert_eq!(first_diag.is_some(), diag > 0);
    }

    #[test]
    fn runtime_event_queue_depth_counts_sum(crit in 0..10usize, oper in 0..10usize, diag in 0..10usize) {
        let q = EventQueue::new(64);
        for i in 0..crit {
            q.push(QueuedEvent { payload: format!("c{i}"), delivery_class: DeliveryClass::Critical, emitted_at_ms: 0 }).unwrap();
        }
        for i in 0..oper {
            q.push(QueuedEvent { payload: format!("o{i}"), delivery_class: DeliveryClass::Operational, emitted_at_ms: 0 }).unwrap();
        }
        for i in 0..diag {
            q.push(QueuedEvent { payload: format!("d{i}"), delivery_class: DeliveryClass::Diagnostic, emitted_at_ms: 0 }).unwrap();
        }
        let (a, b, c) = q.depth_by_class();
        assert_eq!(a, crit);
        assert_eq!(b, oper);
        assert_eq!(c, diag);
        assert_eq!(q.total_depth(), crit + oper + diag);
    }

    #[test]
    fn runtime_event_queue_critical_never_rejected(capacity in 0usize..32, pushes in 0..128usize) {
        let q = EventQueue::new(capacity);
        for i in 0..pushes {
            q.push(QueuedEvent { payload: format!("c{i}"), delivery_class: DeliveryClass::Critical, emitted_at_ms: 0 }).unwrap();
        }
        let drained = q.poll_many(pushes + 1);
        assert_eq!(drained.len(), pushes);
    }

    #[test]
    fn runtime_timer_fires_each_deadline_once(deadlines in prop::collection::vec(0u64..1000, 1..40)) {
        let t = TimerScheduler::new(256);
        for (i, d) in deadlines.iter().enumerate() {
            t.schedule(*d, format!("t{i}")).unwrap();
        }
        let mut fired = std::collections::HashSet::new();
        for now in (0..=1000u64).step_by(37) {
            for payload in t.execute_due(now) {
                assert!(fired.insert(payload), "timer fired more than once");
            }
        }
        assert_eq!(fired.len(), deadlines.len());
        assert_eq!(t.pending_count(), 0);
    }

    // ── musterbox-transport ─────────────────────────────────────────────

    #[test]
    fn transport_retry_policy_delay_bounded(base in 1u64..10_000, max in 10_000u64..100_000, attempt in 0u32..15) {
        let p = RetryPolicy::new(6, Duration::from_millis(base), Duration::from_millis(max));
        let d = p.delay_for_attempt(attempt);
        let upper = Duration::from_millis(max + max / 2);
        assert!(d <= upper, "delay {d:?} exceeded bound {upper:?}");
    }

    #[test]
    fn transport_retry_policy_zero_base_never_overflows(attempt in 0u32..63) {
        let p = RetryPolicy::new(10, Duration::ZERO, Duration::from_millis(100));
        assert_eq!(p.delay_for_attempt(attempt), Duration::ZERO);
    }

    #[test]
    fn transport_retry_state_stops_after_max(max_attempts in 1u32..10) {
        let mut s = RetryState::new(RetryPolicy::new(max_attempts, Duration::from_millis(1), Duration::from_millis(10)));
        let mut attempts = 0u32;
        while s.should_retry() {
            s.record_attempt();
            attempts += 1;
        }
        assert_eq!(attempts, max_attempts);
        assert!(!s.should_retry());
    }

    #[test]
    fn transport_idempotency_key_stable_per_operation(op in "[a-z0-9/_:-]{1,32}") {
        let t = IdempotencyTracker::new();
        let k1 = t.get_or_create_key(&op);
        let k2 = t.get_or_create_key(&op);
        assert_eq!(k1.as_uuid(), k2.as_uuid());
        assert_eq!(t.get_key(&op).as_ref(), Some(&k1));
        t.remove_key(&op);
        assert!(t.get_key(&op).is_none());
        let k3 = t.get_or_create_key(&op);
        assert_ne!(k1.as_uuid(), k3.as_uuid());
    }

    #[test]
    fn transport_idempotency_distinct_operations_distinct_keys(a in "[a-z]{1,16}", b in "[a-z]{1,16}") {
        prop_assume!(a != b);
        let t = IdempotencyTracker::new();
        let ka = t.get_or_create_key(&a);
        let kb = t.get_or_create_key(&b);
        assert_ne!(ka.as_uuid(), kb.as_uuid());
        assert_eq!(t.len(), 2);
    }

    #[test]
    fn transport_correlation_uuid_v4_roundtrip(_ in any::<u8>()) {
        let u = uuid::Uuid::new_v4();
        let c = CorrelationId::from(u);
        assert_eq!(c.as_uuid(), &u);
        assert_eq!(c.as_uuid().get_version(), Some(uuid::Version::Random));
        let reparsed: uuid::Uuid = c.to_string().parse().unwrap();
        assert_eq!(reparsed, u);
        assert_eq!(c.to_string().len(), 36);
    }

    #[test]
    fn transport_error_codes_retryable_exhausted(max_attempts in 1u32..6) {
        let policy = RetryPolicy::new(max_attempts, Duration::from_millis(1), Duration::from_millis(10));
        let mut s = RetryState::new(policy);
        let err = TransportError::new(TransportErrorCode::RequestTimeout, "down");
        for _ in 0..max_attempts {
            if !s.should_retry() { break; }
            s.record_attempt();
        }
        let decision = s.evaluate(err);
        assert!(matches!(decision, RetryDecision::DoNotRetry(_)));
    }

    // ── musterbox-storage ───────────────────────────────────────────────

    #[test]
    fn storage_exponential_backoff_bounds(base in 1u64..1000, max in 1000u64..100_000, jitter in (0..3u8).prop_map(|i| [0.0f64, 0.1, 0.5][i as usize]), attempt in 0u32..12) {
        let s = ExponentialBackoff { base_delay_ms: base, max_delay_ms: max, max_attempts: 10, jitter_fraction: jitter };
        if let Some(next) = s.next_attempt(attempt, 1_000_000) {
            assert!(next >= 1_000_000, "backoff never moves time backwards");
            assert!(next <= 1_000_000 + max + max / 2, "backoff may exceed max_delay_ms by up to the positive jitter component");
        }
    }

    #[test]
    fn storage_exponential_backoff_exhausts_after_max(attempts in 0u32..20) {
        let s = ExponentialBackoff { base_delay_ms: 100, max_delay_ms: 10_000, max_attempts: 4, jitter_fraction: 0.0 };
        assert!(s.next_attempt(attempts, 0).is_none() == (attempts >= 4));
    }

    #[test]
    fn storage_fixed_interval_deterministic(delay in 1u64..10_000, attempt in 0u32..8, now in 0u64..1_000_000) {
        let f = FixedInterval { delay_ms: delay, max_attempts: 8 };
        assert_eq!(f.next_attempt(attempt, now), Some(now.saturating_add(delay)));
    }

    #[test]
    fn storage_event_journal_order_preserved(msg_count in 1..30usize) {
        let clock = Arc::new(ManualStorageClock::new(1_000_000));
        let journal = MemoryEventJournal::new(
            StorageConfig::default(),
            Arc::clone(&clock) as Arc<dyn StorageClock>,
        );
        let reqs: Vec<AppendRequest> = (0..msg_count)
            .map(|i| AppendRequest {
                message_id: format!("m-{i}"),
                canonical_envelope: format!("{{\"i\":{i}}}").into_bytes(),
                content_fingerprint: format!("cfp{i}"),
                envelope_fingerprint: format!("efp{i}"),
                session_id: None,
                game_id: None,
                sequence_number: None,
                sequence_scope: None,
            })
            .collect();
        let appended = journal.append_batch(reqs, 1_000_000).unwrap();
        assert_eq!(appended.len(), msg_count);
        for w in appended.windows(2) {
            assert!(w[0].storage_id < w[1].storage_id, "storage ids must be strictly increasing");
        }
        let claimed = journal.claim_pending(ClaimRequest {
            owner: LeaseOwnerId("prop-test".into()),
            maximum_events: 64,
            maximum_bytes: 1 << 20,
            lease_duration_secs: 60,
            now_ms: 1_000_000,
        }).unwrap();
        assert_eq!(claimed.events.len(), msg_count);
        let ids: Vec<String> = claimed.events.iter().map(|e| e.message_id.clone()).collect();
        let expected: Vec<String> = (0..msg_count).map(|i| format!("m-{i}")).collect();
        assert_eq!(ids, expected, "claim must preserve append order");
    }

    #[test]
    fn storage_transition_helpers_consistent(state in any_state()) {
        for target in valid_targets(state) {
            assert!(is_valid_transition(state, *target), "valid_targets must agree with is_valid_transition");
        }
        for target in any_state_static() {
            if is_valid_transition(state, target) {
                assert!(valid_targets(state).contains(&target), "is_valid_transition must agree with valid_targets");
            }
        }
    }

    // ── musterbox-session ───────────────────────────────────────────────

    #[test]
    fn session_redact_token_hides_original(token in "[a-zA-Z0-9_-]{1,128}") {
        let redacted = redact_token(&token);
        if token.len() <= 8 {
            assert_eq!(redacted, "[REDACTED]", "short tokens must be fully redacted");
        } else {
            let prefix: String = token.chars().take(4).collect();
            assert_eq!(redacted, format!("{prefix}...[REDACTED]"), "long tokens may expose only the documented 4-char prefix");
        }
    }

    #[test]
    fn session_redacted_token_empty_semantics(s in "[a-zA-Z0-9_-]{0,128}") {
        let rt = RedactedToken::new(&s);
        assert_eq!(rt.is_empty(), s.is_empty());
        let disp = format!("{rt}");
        let dbg = format!("{rt:?}");
        if s.is_empty() {
            assert_eq!(disp, "[EMPTY]");
            assert_eq!(dbg, "RedactedToken(\"\")");
        } else if s.len() <= 8 {
            assert_eq!(disp, "[REDACTED]");
            assert_eq!(dbg, "RedactedToken(\"[REDACTED]\")", "Debug output must be constant and independent of the token");
        } else {
            let prefix: String = s.chars().take(4).collect();
            assert_eq!(disp, "[REDACTED]");
            assert_eq!(dbg, format!("RedactedToken(\"{prefix}...[REDACTED]\")"), "Debug output must expose only the documented 4-char prefix");
        }
    }

    // ── musterbox-event-plane ───────────────────────────────────────────

    #[test]
    fn event_plane_sequence_outbound_monotonic(n in 0..128u64) {
        let mut t = SequenceTracker::new();
        let mut prev: Option<u64> = None;
        for _ in 0..n {
            let next = t.allocate_outbound();
            if let Some(p) = prev {
                assert!(next > p, "outbound sequence must be strictly increasing");
            }
            prev = Some(next);
        }
        assert_eq!(t.next_outbound(), n + 1);
    }

    #[test]
    fn event_plane_heartbeat_missed_monotonic(calls in 0u64..12) {
        let m = HeartbeatMonitor::new(HeartbeatConfig::new(100, 500));
        let limit = u64::from(m.config().max_missed);
        let mut ok = 0u64;
        for _ in 0..calls {
            match m.check_timeout() {
                Ok(()) => ok += 1,
                Err(e) => {
                    assert_eq!(e.code, WsErrorCode::HeartbeatTimeout);
                    assert!(m.missed_count() > limit);
                }
            }
            assert!(m.is_healthy() == (m.missed_count() < limit));
        }
        assert!(ok <= limit);
    }

    #[test]
    fn event_plane_state_machine_transitions_consistent(targets in prop::collection::vec(0..8u8, 1..40)) {
        let mut sm = StateMachine::new();
        for t in targets {
            let state = state_for(t);
            let before = sm.current();
            match sm.transition_to(state) {
                Ok(()) => assert_eq!(sm.current(), state),
                Err(e) => {
                    assert_eq!(e.code, WsErrorCode::InvalidStateTransition);
                    assert_eq!(sm.current(), before, "rejected transition must leave state unchanged");
                }
            }
        }
    }
}

// ── Strategies ─────────────────────────────────────────────────────────

fn arb_environment() -> impl Strategy<Value = Environment> {
    (0..4u8).prop_map(|i| match i {
        0 => Environment::Local,
        1 => Environment::Sandbox,
        2 => Environment::Staging,
        _ => Environment::Production,
    })
}

fn arb_log_level() -> impl Strategy<Value = LogLevel> {
    (0..6u8).prop_map(|i| match i {
        0 => LogLevel::Off,
        1 => LogLevel::Error,
        2 => LogLevel::Warn,
        3 => LogLevel::Info,
        4 => LogLevel::Debug,
        _ => LogLevel::Trace,
    })
}

fn arb_valid_config() -> impl Strategy<Value = MusterBoxConfig> {
    (
        (
            "[a-z0-9-]{1,16}",
            "[A-Za-z0-9 ]{0,32}",
            arb_environment(),
            arb_log_level(),
            any::<bool>(),
            1u32..1024,
            1u64..60_000,
        ),
        (
            1u32..1024,
            1u64..10_000,
            1u32..1_000_000,
            1u64..60_000,
            1u64..60_000,
            0u32..10,
            0u64..60_000,
            0u64..120_000,
            any::<bool>(),
            any::<bool>(),
            any::<bool>(),
        ),
    )
    .prop_map(|((gid, dname, env, lvl, offline, cap, shutdown), (batch, flush, evsize, rt, ct, retries, base, max, d1, d2, d3))| {
        let batch = (batch % cap) + 1;
        let max_delay = base.max(max);
        MusterBoxConfig {
            schema_version: 1,
            game: GameConfig {
                game_id: gid,
                display_name: dname,
                environment: env,
            },
            sdk: SdkConfig {
                log_level: lvl,
                offline_buffering: offline,
                event_queue_capacity: cap,
                shutdown_timeout_ms: shutdown,
            },
            events: EventConfig {
                batch_size: batch,
                flush_interval_ms: flush,
                max_event_size_bytes: evsize,
            },
            websocket: WebSocketConfig::default(),
            session: SessionConfig::default(),
            auth: AuthConfig::default(),
            transport: TransportConfig {
                request_timeout_ms: rt,
                connect_timeout_ms: ct,
                max_retry_attempts: retries,
                retry_base_delay_ms: base,
                retry_max_delay_ms: max_delay,
            },
            diagnostics: DiagnosticsConfig {
                enabled: d1,
                include_platform_info: d2,
                include_engine_info: d3,
            },
        }
    })
}

fn arb_leaf() -> impl Strategy<Value = ProtocolValue> {
    prop_oneof![
        Just(ProtocolValue::Null),
        any::<bool>().prop_map(ProtocolValue::Boolean),
        any::<i64>().prop_map(ProtocolValue::Integer),
        any::<u64>().prop_map(ProtocolValue::Unsigned),
        any::<f64>().prop_filter("finite", |f| f.is_finite()).prop_map(ProtocolValue::Decimal),
        "[a-zA-Z0-9_-]{0,32}".prop_map(ProtocolValue::String),
    ]
}

fn arb_value(depth: u32) -> impl Strategy<Value = ProtocolValue> {
    if depth == 0 {
        return arb_leaf().boxed();
    }
    let leaf = arb_leaf();
    let array = prop::collection::vec(arb_value(depth - 1), 0..4)
        .prop_map(ProtocolValue::Array);
    let object = prop::collection::vec(("[a-z]{1,6}", arb_value(depth - 1)), 0..4)
        .prop_map(ProtocolValue::Object);
    prop_oneof![leaf, array, object].boxed()
}

fn any_state() -> impl Strategy<Value = StoredEventState> {
    (0..6usize).prop_map(|i| any_state_static()[i])
}

// serde_json's float parser is not always correctly rounded (documented upstream
// limitation): some f64 values come back a few ULPs off after a JSON round-trip.
// Compare decimals by ULP distance instead of exact equality.
fn f64_ulp_ord(x: f64) -> u64 {
    let b = x.to_bits();
    if b & (1u64 << 63) != 0 { !b } else { b | (1u64 << 63) }
}

fn f64_ulp_close(a: f64, b: f64) -> bool {
    if a == b {
        return true;
    }
    if a.is_nan() || b.is_nan() {
        return false;
    }
    f64_ulp_ord(a).abs_diff(f64_ulp_ord(b)) <= 8
}

fn value_semantic_eq(a: &ProtocolValue, b: &ProtocolValue) -> bool {    match (a, b) {
        (ProtocolValue::Null, ProtocolValue::Null) => true,
        (ProtocolValue::Boolean(x), ProtocolValue::Boolean(y)) => x == y,
        (ProtocolValue::Integer(x), ProtocolValue::Integer(y)) => x == y,
        (ProtocolValue::Integer(x), ProtocolValue::Unsigned(y)) => (*x as i128) == (*y as i128),
        (ProtocolValue::Unsigned(x), ProtocolValue::Integer(y)) => (*x as i128) == (*y as i128),
        (ProtocolValue::Unsigned(x), ProtocolValue::Unsigned(y)) => x == y,
        (ProtocolValue::Decimal(x), ProtocolValue::Decimal(y)) => f64_ulp_close(*x, *y),
        (ProtocolValue::String(x), ProtocolValue::String(y)) => x == y,
        (ProtocolValue::Array(x), ProtocolValue::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(l, r)| value_semantic_eq(l, r))
        }
        (ProtocolValue::Object(x), ProtocolValue::Object(y)) => {
            if x.len() != y.len() {
                return false;
            }
            let mut remaining: Vec<&(String, ProtocolValue)> = y.iter().collect();
            x.iter().all(|(xk, xv)| {
                match remaining.iter().position(|(yk, yv)| yk == xk && value_semantic_eq(xv, yv)) {
                    Some(pos) => {
                        remaining.swap_remove(pos);
                        true
                    }
                    None => false,
                }
            })
        }
        _ => false,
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

fn any_state_static() -> [StoredEventState; 6] {
    [
        StoredEventState::Pending,
        StoredEventState::Claimed,
        StoredEventState::Acknowledged,
        StoredEventState::Rejected,
        StoredEventState::DeadLetter,
        StoredEventState::Discarded,
    ]
}
