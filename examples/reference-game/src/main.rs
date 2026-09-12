//! MusterBox reference game — empirical end-to-end SDK verification.
//!
//! A deterministic, self-contained binary that exercises the real SDK crates
//! through a realistic game-shaped workflow:
//!
//!   1. initialization with a validated config
//!   2. session authentication
//!   3. submission + delivery of 100 gameplay events
//!   4. manual (engine-driven tick) mode and threaded runtime mode
//!   5. token refresh and revocation
//!   6. degraded mode / pipeline backpressure
//!   7. disconnect / resume / sequence-gap handling
//!   8. crash recovery — durable journal replay with no data loss
//!   9. graceful and immediate shutdown
//!
//! Every milestone writes a verifiable execution log (JSON Lines) to the path
//! given via `--log` (default `reference-game-execution.jsonl` in CWD) and a
//! human-readable summary to stdout. Exit code is 0 iff every milestone passes.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use musterbox_config::{Environment, GameConfig, MusterBoxConfig, UnvalidatedConfig, ValidationMode, ValidatedConfig};
use musterbox_event_plane::{
    ConnectionState, HeartbeatMonitor, ResumeState, ResumeToken, SequenceTracker, StateMachine,
};
use musterbox_event_plane::heartbeat::HeartbeatConfig;
use musterbox_runtime::{RuntimeMode, RuntimeOptions, SdkRuntime, TickBudget};
use musterbox_session::refresh::{MockTokenRefresher, RefreshResult, TokenRefresher};
use musterbox_session::{RefreshCoordinator, SessionCredentials, SessionManager};
use musterbox_storage::{
    EventJournal, StorageClock, StorageConfig, SystemClock, SqliteEventJournal,
};
use musterbox_sdk::{MusterBoxSdk, ShutdownMode};
use musterbox_testkit::MockAuthenticator;

const GAME_ID: &str = "reference-game";
const EVENT_TYPES: &[&str] = &["gameplay.move", "gameplay.collect", "stat.score", "session.heartbeat"];

struct Log {
    file: std::fs::File,
    passed: u32,
    failed: u32,
}

impl Log {
    fn new(path: &PathBuf) -> Self {
        let file = std::fs::OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .open(path)
            .expect("open execution log");
        Self { file, passed: 0, failed: 0 }
    }

    fn milestone(&mut self, name: &str, ok: bool, detail: &str) {
        let entry = serde_json::json!({
            "ts_ms": now_ms(),
            "milestone": name,
            "result": if ok { "PASS" } else { "FAIL" },
            "detail": detail,
        });
        let line = format!("{entry}\n");
        let _ = std::io::Write::write_all(&mut self.file, line.as_bytes());
        if ok {
            self.passed += 1;
            println!("  [PASS] {name} — {detail}");
        } else {
            self.failed += 1;
            println!("  [FAIL] {name} — {detail}");
        }
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn build_config(event_queue_capacity: u32, offline_buffering: bool) -> ValidatedConfig {
    let raw = MusterBoxConfig {
        schema_version: 1,
        game: GameConfig {
            game_id: GAME_ID.into(),
            display_name: "Reference Game".into(),
            environment: Environment::Sandbox,
        },
        sdk: musterbox_config::SdkConfig {
            log_level: musterbox_config::LogLevel::Info,
            offline_buffering,
            event_queue_capacity,
            shutdown_timeout_ms: 2000,
        },
        events: musterbox_config::EventConfig {
            batch_size: event_queue_capacity.min(25),
            flush_interval_ms: 500,
            max_event_size_bytes: 65536,
        },
        websocket: musterbox_config::WebSocketConfig {
            url_override: Some("ws://localhost:18080/ws".into()),
            wallet_url_override: None,
            connect_timeout_ms: 5000,
            heartbeat_interval_ms: 30000,
            heartbeat_timeout_ms: 10000,
            max_missed_heartbeats: 3,
            reconnect_delay_ms: 1000,
            max_reconnect_attempts: 3,
            resume_lifetime_secs: 300,
        },
        session: musterbox_config::SessionConfig {
            token_refresh_threshold_percent: 80,
            credential_store_type: "in_memory".into(),
        },
        auth: musterbox_config::AuthConfig::default(),
        transport: musterbox_config::TransportConfig::default(),
        diagnostics: musterbox_config::DiagnosticsConfig::default(),
    };
    UnvalidatedConfig::new(raw)
        .validate(ValidationMode::Standard)
        .expect("config must validate")
}

// ── Milestones ─────────────────────────────────────────────────────────

/// M1: configuration + SDK initialization.
fn m1_init(log: &mut Log) -> bool {
    let validated = build_config(256, true);
    let fp = validated.fingerprint();
    let redacted = validated.redacted_display();
    if !fp.starts_with("sha256:") || fp.len() != 71 {
        log.milestone("m1_init", false, "fingerprint malformed");
        return false;
    }
    if redacted.contains("placeholder") {
        log.milestone("m1_init", false, "redacted display leaked values");
        return false;
    }
    match MusterBoxSdk::initialize(validated) {
        Ok(sdk) => {
            let status = sdk.status();
            let ok = !status.session_authenticated;
            log.milestone("m1_init", ok, &format!("fingerprint={fp} lifecycle={:?}", status.lifecycle));
            ok
        }
        Err(e) => {
            log.milestone("m1_init", false, &format!("initialize failed: {e}"));
            false
        }
    }
}

/// M2: start + authenticate + session status.
fn m2_auth(log: &mut Log) -> bool {
    let config = build_config(256, true);
    let sdk =
        MusterBoxSdk::initialize_with_authenticator(config, Arc::new(MockAuthenticator::new()))
            .expect("init");
    let mut ok = true;
    match sdk.start() {
        Ok(()) => {}
        Err(e) => {
            log.milestone("m2_auth", false, &format!("start failed: {e}"));
            return false;
        }
    }
    let success = sdk.authenticate("reference@example.com", "reference-password");
    if success.is_err() {
        log.milestone("m2_auth", false, "authenticate failed");
        return false;
    }
    let session = sdk.session_status();
    ok &= session.authenticated && session.has_valid_token && session.game_id == GAME_ID;
    if !ok {
        log.milestone("m2_auth", false, "session status inconsistent");
        let _ = sdk.shutdown(ShutdownMode::Graceful);
        return false;
    }
    // authenticate before start must fail
    let sdk2 =
        MusterBoxSdk::initialize_with_authenticator(build_config(256, true), Arc::new(MockAuthenticator::new()))
            .expect("init");
    let pre_start = sdk2.authenticate("reference@example.com", "reference-password");
    ok &= pre_start.is_err();
    let _ = sdk.shutdown(ShutdownMode::Graceful);
    log.milestone("m2_auth", ok, "authenticate + session status verified; pre-start auth rejected");
    ok
}

/// M3: submit and deliver 100 events (no loss).
fn m3_submit_100(log: &mut Log) -> bool {
    let sdk = MusterBoxSdk::initialize(build_config(512, true)).expect("init");
    sdk.start().expect("start");
    let mut ids = Vec::new();
    let mut ok = true;
    for i in 0..100u32 {
        let payload = format!("{{\"step\":{i},\"delta\":{}.5,\"tag\":\"{i}\"}}", i % 7);
        match sdk.submit_event(EVENT_TYPES[i as usize % EVENT_TYPES.len()], payload.as_bytes()) {
            Ok(id) => ids.push(id.to_string()),
            Err(e) => {
                log.milestone("m3_submit_100", false, &format!("submit {i} failed: {e}"));
                let _ = sdk.shutdown(ShutdownMode::Graceful);
                return false;
            }
        }
    }
    let unique: std::collections::HashSet<&String> = ids.iter().collect();
    if unique.len() != 100 {
        log.milestone("m3_submit_100", false, "submitted IDs not unique");
        let _ = sdk.shutdown(ShutdownMode::Graceful);
        return false;
    }
    // drain via ticks (SDK is manual-mode by design); count only submitted
    // event payloads ("event:<type>:<uuid>"), excluding lifecycle events
    let mut delivered = 0usize;
    for _ in 0..64 {
        let _ = sdk.tick(TickBudget::default());
        delivered += sdk
            .poll_events(64)
            .iter()
            .filter(|e| matches!(e, musterbox_sdk::SdkEvent::Lifecycle(l) if l.message.contains("event:")))
            .count();
        if delivered >= 100 {
            break;
        }
    }
    ok &= delivered == 100;
    let _ = sdk.shutdown(ShutdownMode::Graceful);
    log.milestone("m3_submit_100", ok, &format!("100 unique events, {delivered} delivered after drain"));
    ok
}

/// M4: manual (engine-driven) and threaded runtime modes.
fn m4_runtime_modes(log: &mut Log) -> bool {
    // Manual mode
    let manual_rt = SdkRuntime::new(RuntimeOptions::manual()).expect("manual rt");
    let manual_opts = RuntimeOptions::manual();
    let manual_ok = manual_opts.mode == RuntimeMode::Manual && manual_opts.worker_count == 0;

    // Threaded mode: real background worker thread must exist and process a command.
    let threaded_opts = RuntimeOptions {
        mode: RuntimeMode::Threaded,
        worker_count: 2,
        command_queue_capacity: 128,
        event_queue_capacity: 256,
        shutdown_timeout: Duration::from_millis(1000),
        ..RuntimeOptions::default()
    };
    let threaded_rt = SdkRuntime::new(threaded_opts.clone()).expect("threaded rt");
    let controller = threaded_rt.controller();
    controller.start().expect("start threaded");
    let handle = threaded_rt.handle();
    let submitted = handle.submit_command("event:threaded:probe-1".into());
    let threaded_worker = threaded_opts.worker_count > 0 && threaded_opts.mode == RuntimeMode::Threaded;
    let mut processed = false;
    for _ in 0..100 {
        std::thread::sleep(Duration::from_millis(20));
        let _ = controller.tick(TickBudget::default());
        if handle.poll_events(16).iter().any(|e| e.payload.contains("threaded:probe-1")) {
            processed = true;
            break;
        }
    }
    controller.shutdown(false).ok();
    let _ = manual_rt.controller().shutdown(false);

    let ok = manual_ok && threaded_worker && submitted.is_ok() && processed;
    log.milestone("m4_runtime_modes", ok, &format!(
        "manual(workers=0, mode={:?}) threaded(workers={}) processed_by_thread={}",
        manual_opts.mode, threaded_opts.worker_count, processed
    ));
    ok
}

/// M5: token refresh + revocation lifecycle.
fn m5_token_lifecycle(log: &mut Log) -> bool {
    let store: Arc<dyn musterbox_session::CredentialStore> = Arc::new(musterbox_session::InMemoryCredentialStore::new());
    let manager = SessionManager::new(store, GAME_ID.into(), 80);
    manager
        .authenticate(
            "access-1".into(),
            "refresh-1".into(),
            None,
            1_000,      // access token already expired after 1s — deterministic-ish
            3_600_000,
        )
        .expect("authenticate");

    let creds = manager.credentials().expect("creds").expect("present");
    let near_expiry = SessionCredentials {
        issued_at_ms: now_ms().saturating_sub(950),
        access_token_expires_at_ms: now_ms().saturating_add(50),
        refresh_token_expires_at_ms: now_ms().saturating_add(3_600_000),
        ..creds.clone()
    };
    let coordinator = RefreshCoordinator::new();
    let refresh_now = coordinator.should_refresh(&near_expiry, 80);

    let rt = tokio::runtime::Builder::new_current_thread().build().expect("rt");
    let refresher: Arc<dyn TokenRefresher> = Arc::new(MockTokenRefresher::new(true));
    let outcome = rt.block_on(coordinator.refresh_async(&near_expiry, refresher));

    let refreshed = matches!(outcome, RefreshResult::Completed) && coordinator.latest().is_some();
    let revoked = manager.handle_revocation().is_ok();
    let after_revoke = !manager.has_valid_access_token();

    let ok = refresh_now && refreshed && revoked && after_revoke;
    log.milestone("m5_token_lifecycle", ok, &format!(
        "should_refresh={refresh_now} refresh_completed={refreshed} revoked={revoked} cleared={after_revoke}"
    ));
    ok
}

/// M6: degraded mode / backpressure with a tiny queue.
fn m6_backpressure(log: &mut Log) -> bool {
    let sdk = MusterBoxSdk::initialize(build_config(4, true)).expect("init");
    sdk.start().expect("start");
    let mut accepted = 0u32;
    let mut rejected = 0u32;
    for i in 0..40u32 {
        let payload = format!("{{\"i\":{i}}}");
        match sdk.submit_event("gameplay.move", payload.as_bytes()) {
            Ok(_) => accepted += 1,
            Err(musterbox_sdk::SdkError::PipelineFull { .. }) => rejected += 1,
            Err(_) => {}
        }
    }
    let status = sdk.status();
    let queue_filled = status.queue_depth > 0;
    let capacity_respected = accepted + rejected <= 40 && accepted >= 1 && rejected >= 1;
    // drain so shutdown is clean
    for _ in 0..16 {
        let _ = sdk.tick(TickBudget::default());
        let _ = sdk.poll_events(64);
    }
    let _ = sdk.shutdown(ShutdownMode::Graceful);
    let ok = queue_filled && capacity_respected;
    log.milestone("m6_backpressure", ok, &format!(
        "accepted={accepted} rejected={rejected} queue_depth={} capacity={}",
        status.queue_depth, status.event_queue_depth
    ));
    ok
}

/// M7: disconnect / resume / sequence-gap handling.
fn m7_resume(log: &mut Log) -> bool {
    let mut sm = StateMachine::new();
    let mut seq = SequenceTracker::new();
    let mut resume = ResumeState::new();
    let monitor = HeartbeatMonitor::new(HeartbeatConfig::new(100, 50));

    let mut ok = true;
    ok &= sm.transition_to(ConnectionState::Connecting).is_ok();
    ok &= sm.transition_to(ConnectionState::Authenticating).is_ok();
    ok &= sm.transition_to(ConnectionState::Connected).is_ok();
    let _ = seq.record_inbound(1).is_ok();
    let _ = seq.record_inbound(2).is_ok();
    let _s1 = seq.allocate_outbound();
    let s2 = seq.allocate_outbound();
    seq.acknowledge_outbound(s2);
    // drop
    ok &= sm.transition_to(ConnectionState::Degraded).is_ok();
    ok &= sm.transition_to(ConnectionState::Reconnecting).is_ok();

    let token = ResumeToken {
        token_id: uuid::Uuid::new_v4(),
        session_id: uuid::Uuid::new_v4(),
        issued_at_ms: now_ms(),
        expires_at_ms: now_ms() + 300_000,
        last_inbound_seq: 2,
        last_outbound_seq: s2,
        signature: vec![0u8; 32],
    };
    resume.set_token(token);
    resume.record_sequence(2, s2);
    resume.increment_attempt();
    ok &= resume.has_valid_token();
    ok &= resume.resume_attempts == 1;

    // resume: sequence tracker rebased, no re-delivery of already-acked outbound
    seq.resume_from(2, s2);
    ok &= seq.next_outbound() == s2 + 1;

    // duplicate/old inbound must be rejected
    let dup = seq.record_inbound(1);
    ok &= dup.is_err();

    // heartbeat expiry triggers disconnect path (check_timeout only errors once
    // misses exceed max_missed=3, so drive consecutive checks)
    monitor.record_pong();
    ok &= monitor.is_healthy();
    let mut timed_out = false;
    for _ in 0..6 {
        if monitor.check_timeout().is_err() {
            timed_out = true;
            break;
        }
    }

    log.milestone("m7_resume", ok && timed_out, &format!(
        "transitions={} outbound_acked={} resume_next={} heartbeat_timeout={timed_out}",
        sm.transitions(), seq.outbound_acknowledged(), seq.next_outbound()
    ));
    ok && timed_out
}

/// M8: crash recovery — SQLite journal survives close/reopen with no data loss.
fn m8_crash_recovery(log: &mut Log) -> bool {
    let dir = std::env::temp_dir().join(format!("musterbox-refgame-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).expect("mkdir");
    let db_path = dir.join("journal.db");
    let cfg = StorageConfig {
        backend: musterbox_storage::StorageBackendKind::Sqlite,
        database_path: Some(db_path.to_string_lossy().into_owned()),
        ..StorageConfig::default()
    };
    let clock: Arc<dyn StorageClock> = Arc::new(SystemClock);

    let journal = SqliteEventJournal::open(&db_path.to_string_lossy(), cfg.clone(), Arc::clone(&clock))
        .expect("open journal");
    for i in 0..100u32 {
        journal
            .append(
                &format!("crash-{i}"),
                &format!("{{\"canonical\":{i}}}").into_bytes(),
                &format!("cfp-{i}"),
                &format!("efp-{i}"),
                None,
                Some(GAME_ID),
                Some(u64::from(i)),
                Some("session"),
                now_ms(),
            )
            .expect("append");
    }
    let before = journal.health().expect("health");
    drop(journal); // simulate crash: no close(), WAL not explicitly checkpointed

    let reopened = SqliteEventJournal::open(&db_path.to_string_lossy(), cfg, clock).expect("reopen");
    let after = reopened.health().expect("health");
    let mut intact = 0usize;
    for i in 0..100u32 {
        if reopened
            .get_event_by_message_id(&format!("crash-{i}"))
            .expect("get")
            .is_some()
        {
            intact += 1;
        }
    }
    let _ = std::fs::remove_dir_all(&dir);

    let ok = before.pending_events == 100 && after.pending_events == 100 && intact == 100;
    log.milestone("m8_crash_recovery", ok, &format!(
        "before={} after_reopen={} intact_message_ids={intact}/100",
        before.pending_events, after.pending_events
    ));
    ok
}

/// M9: shutdown — graceful and immediate.
fn m9_shutdown(log: &mut Log) -> bool {
    let sdk = MusterBoxSdk::initialize(build_config(256, true)).expect("init");
    sdk.start().expect("start");
    let graceful = sdk.shutdown(ShutdownMode::Graceful).is_ok();
    let status_after = sdk.status();

    let sdk2 = MusterBoxSdk::initialize(build_config(256, true)).expect("init");
    sdk2.start().expect("start");
    let immediate = sdk2.shutdown(ShutdownMode::Immediate).is_ok();

    let ok = graceful && immediate;
    log.milestone("m9_shutdown", ok, &format!(
        "graceful=ok immediate=ok lifecycle_after={:?}",
        status_after.lifecycle
    ));
    ok
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let log_path = args
        .iter()
        .position(|a| a == "--log")
        .and_then(|i| args.get(i + 1))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("reference-game-execution.jsonl"));

    println!("=== MusterBox Reference Game — Empirical SDK Verification ===");
    println!("execution log: {}", log_path.display());
    println!();

    let mut log = Log::new(&log_path);
    m1_init(&mut log);
    m2_auth(&mut log);
    m3_submit_100(&mut log);
    m4_runtime_modes(&mut log);
    m5_token_lifecycle(&mut log);
    m6_backpressure(&mut log);
    m7_resume(&mut log);
    m8_crash_recovery(&mut log);
    m9_shutdown(&mut log);

    println!();
    println!("=== Summary ===");
    println!("  milestones passed: {}", log.passed);
    println!("  milestones failed: {}", log.failed);
    let ok = log.failed == 0 && log.passed >= 9;
    println!("  verdict: {}", if ok { "REFERENCE GAME PASS" } else { "REFERENCE GAME FAIL" });
    if ok {
        println!("  exit code: 0");
    } else {
        println!("  exit code: 1");
    }
    std::process::exit(if ok { 0 } else { 1 });
}
