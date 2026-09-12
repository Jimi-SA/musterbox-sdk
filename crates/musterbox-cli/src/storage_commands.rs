//! Storage CLI commands for inspecting, verifying, and managing event journals.

use std::path::PathBuf;
use std::sync::Arc;

use clap::Subcommand;
use musterbox_storage::journal::EventJournal;
use musterbox_storage::{
    AcknowledgeRequest, ClaimRequest, LeaseOwnerId, MemoryEventJournal, ReleaseClaimRequest,
    STORAGE_SCHEMA_VERSION, StorageBackendKind, StorageConfig,
};

#[cfg(feature = "sqlite")]
use musterbox_storage::SqliteEventJournal;

#[derive(Debug, Subcommand)]
pub enum StorageAction {
    /// Display storage diagnostics and event counts
    Inspect {
        /// Path to SQLite database (default: in-memory journal)
        #[arg(short, long)]
        db: Option<PathBuf>,
        /// JSON output for programmatic use
        #[arg(long)]
        json: bool,
    },
    /// Verify database integrity and schema version
    Verify {
        /// Path to SQLite database
        #[arg(short, long)]
        db: PathBuf,
    },
    /// Run a full journal lifecycle smoke test
    Smoke,
    /// Recover expired claims back to pending
    Recover {
        /// Path to SQLite database
        #[arg(short, long)]
        db: PathBuf,
    },
    /// Run retention and compaction
    Compact {
        /// Path to SQLite database
        #[arg(short, long)]
        db: PathBuf,
        /// Show what would be done without making changes
        #[arg(long)]
        dry_run: bool,
    },
    /// Load deterministic test fixture events
    Fixtures {
        /// Path to SQLite database
        #[arg(short, long)]
        db: PathBuf,
        /// Required acknowledgement that test data should be loaded
        #[arg(long)]
        test_data: bool,
    },
}

// ── helpers ────────────────────────────────────────────────────────────────

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("system clock is before UNIX epoch")
        .as_millis()
        .try_into()
        .unwrap_or(u64::MAX)
}

fn format_age(ms: u64) -> String {
    let secs = ms / 1000;
    let mins = secs / 60;
    let hours = mins / 60;
    let days = hours / 24;
    if days > 0 {
        let h = hours % 24;
        format!("{days}d {h}h")
    } else if hours > 0 {
        let m = mins % 60;
        format!("{hours}h {m}m")
    } else if mins > 0 {
        let s = secs % 60;
        format!("{mins}m {s}s")
    } else {
        format!("{secs}s")
    }
}

fn format_bytes(bytes: u64) -> String {
    let kb = bytes as f64 / 1024.0;
    let mb = kb / 1024.0;
    if mb >= 1.0 {
        format!("{mb:.2} MB")
    } else if kb >= 1.0 {
        format!("{kb:.1} KB")
    } else {
        format!("{bytes} B")
    }
}

#[cfg(feature = "sqlite")]
fn open_sqlite(path: &std::path::Path) -> Result<SqliteEventJournal, String> {
    let config = StorageConfig {
        backend: StorageBackendKind::Sqlite,
        database_path: Some(path.to_string_lossy().into_owned()),
        ..StorageConfig::default()
    };
    let clock = Arc::new(musterbox_storage::SystemClock);
    SqliteEventJournal::open(&path.to_string_lossy(), config, clock)
        .map_err(|e| format!("Failed to open database: {e}"))
}

#[cfg(not(feature = "sqlite"))]
fn require_sqlite_feature() -> Result<(), String> {
    Err("SQLite support is not enabled. Rebuild with the 'sqlite' feature.".into())
}

// ── storage inspect ────────────────────────────────────────────────────────

/// Storage inspection — display safe storage diagnostics.
pub fn cmd_storage_inspect(database: Option<&PathBuf>, json_output: bool) {
    #[cfg(feature = "sqlite")]
    {
        let result = if let Some(path) = database {
            open_sqlite(path).map(|j| -> Box<dyn EventJournal> { Box::new(j) })
        } else {
            let journal = MemoryEventJournal::default();
            Ok(Box::new(journal) as Box<dyn EventJournal>)
        };

        match result {
            Ok(journal) => {
                let health = journal.health();
                let diagnostics = journal.diagnostics();

                match (health, diagnostics) {
                    (Ok(h), Ok(d)) if json_output => {
                        let output = serde_json::json!({
                            "health": {
                                "status": format!("{:?}", h.status).to_lowercase(),
                                "backend": format!("{:?}", h.backend).to_lowercase(),
                                "schema_version": h.schema_version,
                                "writable": h.writable,
                                "pending_events": h.pending_events,
                                "claimed_events": h.claimed_events,
                                "acknowledged_events": h.acknowledged_events,
                                "rejected_events": h.rejected_events,
                                "dead_letter_events": h.dead_letter_events,
                                "discarded_events": h.discarded_events,
                                "database_bytes": h.database_bytes,
                                "quota_bytes": h.quota_bytes,
                                "oldest_pending_age_ms": h.oldest_pending_age_ms,
                                "expired_claims": h.expired_claims,
                                "corruption_count": h.corruption_count,
                            },
                            "diagnostics": {
                                "schema_version": d.schema_version,
                                "migration_status": d.migration_status,
                                "event_state_counts": {
                                    "pending": d.event_state_counts.pending,
                                    "claimed": d.event_state_counts.claimed,
                                    "acknowledged": d.event_state_counts.acknowledged,
                                    "rejected": d.event_state_counts.rejected,
                                    "dead_letter": d.event_state_counts.dead_letter,
                                    "discarded": d.event_state_counts.discarded,
                                },
                                "oldest_pending_age_ms": d.oldest_pending_age_ms,
                                "expired_claims": d.expired_claims,
                                "corruption_count": d.corruption_count,
                                "database_bytes": d.database_bytes,
                            },
                        });
                        println!(
                            "{}",
                            serde_json::to_string_pretty(&output)
                                .expect("JSON serialization should not fail")
                        );
                    }
                    (Ok(h), Ok(d)) => {
                        println!("MusterBox Storage — Diagnostics");
                        println!();
                        println!("  Status:          {:?}", h.status);
                        println!("  Backend:         {:?}", h.backend);
                        println!(
                            "  Schema version:  {} (latest: {})",
                            d.schema_version, STORAGE_SCHEMA_VERSION
                        );
                        println!("  Migration:       {}", d.migration_status);
                        println!("  Writable:        {}", h.writable);
                        println!();
                        println!("Event counts:");
                        println!("  Pending:         {}", d.event_state_counts.pending);
                        println!("  Claimed:         {}", d.event_state_counts.claimed);
                        println!("  Acknowledged:    {}", d.event_state_counts.acknowledged);
                        println!("  Rejected:        {}", d.event_state_counts.rejected);
                        println!("  Dead letter:     {}", d.event_state_counts.dead_letter);
                        println!("  Discarded:       {}", d.event_state_counts.discarded);
                        println!();
                        if let Some(bytes) = d.database_bytes {
                            println!("  Database size:   {}", format_bytes(bytes));
                        }
                        if let Some(age) = d.oldest_pending_age_ms {
                            println!("  Oldest pending:  {}", format_age(age));
                        }
                        if d.expired_claims > 0 {
                            println!("  Expired claims:  {}", d.expired_claims);
                        }
                        if d.corruption_count > 0 {
                            println!("  Corruption:      {} (CRITICAL)", d.corruption_count);
                        }
                    }
                    (Err(e), _) | (_, Err(e)) => {
                        println!("Error reading storage: {e}");
                        std::process::exit(1);
                    }
                }
            }
            Err(e) => {
                println!("Error: {e}");
                std::process::exit(1);
            }
        }
    }

    #[cfg(not(feature = "sqlite"))]
    {
        let _ = (database, json_output);
        let journal = MemoryEventJournal::default();
        match (journal.health(), journal.diagnostics()) {
            (Ok(h), Ok(d)) if json_output => {
                let output = serde_json::json!({
                    "health": {
                        "status": format!("{:?}", h.status).to_lowercase(),
                        "backend": "memory",
                        "schema_version": h.schema_version,
                        "writable": h.writable,
                        "pending_events": h.pending_events,
                        "claimed_events": h.claimed_events,
                        "acknowledged_events": h.acknowledged_events,
                        "rejected_events": h.rejected_events,
                        "dead_letter_events": h.dead_letter_events,
                        "discarded_events": h.discarded_events,
                        "database_bytes": h.database_bytes,
                        "oldest_pending_age_ms": h.oldest_pending_age_ms,
                        "expired_claims": h.expired_claims,
                        "corruption_count": h.corruption_count,
                    },
                    "diagnostics": {
                        "schema_version": d.schema_version,
                        "migration_status": d.migration_status,
                        "event_state_counts": {
                            "pending": d.event_state_counts.pending,
                            "claimed": d.event_state_counts.claimed,
                            "acknowledged": d.event_state_counts.acknowledged,
                            "rejected": d.event_state_counts.rejected,
                            "dead_letter": d.event_state_counts.dead_letter,
                            "discarded": d.event_state_counts.discarded,
                        },
                    },
                });
                println!(
                    "{}",
                    serde_json::to_string_pretty(&output)
                        .expect("JSON serialization should not fail")
                );
            }
            (Ok(h), Ok(d)) => {
                println!("MusterBox Storage — Diagnostics (in-memory)");
                println!();
                println!("  Status:          {:?}", h.status);
                println!("  Backend:         memory");
                println!(
                    "  Schema version:  {} (latest: {})",
                    d.schema_version, STORAGE_SCHEMA_VERSION
                );
                println!("  Writable:        {}", h.writable);
                println!();
                println!("Event counts:");
                println!("  Pending:         {}", d.event_state_counts.pending);
                println!("  Claimed:         {}", d.event_state_counts.claimed);
                println!("  Acknowledged:    {}", d.event_state_counts.acknowledged);
                println!("  Rejected:        {}", d.event_state_counts.rejected);
                println!("  Dead letter:     {}", d.event_state_counts.dead_letter);
                println!("  Discarded:       {}", d.event_state_counts.discarded);
            }
            (Err(e), _) | (_, Err(e)) => {
                println!("Error reading storage: {e}");
                std::process::exit(1);
            }
        }
    }
}

// ── storage verify ─────────────────────────────────────────────────────────

/// Storage verification — schema, migration, integrity sampling.
pub fn cmd_storage_verify(database: &std::path::Path) -> Result<(), String> {
    #[cfg(feature = "sqlite")]
    {
        let journal = open_sqlite(database)?;
        let report = journal
            .verify_integrity()
            .map_err(|e| format!("Integrity check failed: {e}"))?;
        let version = journal
            .schema_version()
            .map_err(|e| format!("Schema version check failed: {e}"))?;

        println!("MusterBox Storage — Verification");
        println!();
        println!(
            "  Schema version:   {} (expected: {})",
            version, STORAGE_SCHEMA_VERSION
        );
        println!(
            "  Integrity check:  {}",
            if report.integrity_ok { "OK" } else { "FAILED" }
        );
        println!(
            "  WAL checkpoint:   {}",
            if report.wal_checkpoint_ok {
                "OK"
            } else {
                "FAILED"
            }
        );
        println!("  Total events:     {}", report.total_events);
        println!("  Pending:          {}", report.pending_events);
        println!("  Claimed:          {}", report.claimed_events);
        println!("  Acknowledged:     {}", report.acknowledged_events);
        println!("  Rejected:         {}", report.rejected_events);
        println!("  Dead letter:      {}", report.dead_letter_events);
        println!("  Discarded:        {}", report.discarded_events);
        if report.corruption_count > 0 {
            println!("  Corruption count: {} (CRITICAL)", report.corruption_count);
        }

        println!();

        let mut errors = Vec::new();

        if !report.integrity_ok {
            errors.push("PRAGMA integrity_check did not return 'ok'".into());
        }
        if version != STORAGE_SCHEMA_VERSION {
            errors.push(format!(
                "Schema version mismatch: got {version}, expected {STORAGE_SCHEMA_VERSION}"
            ));
        }

        if errors.is_empty() {
            println!("Verification PASSED — database is healthy.");
            Ok(())
        } else {
            println!("Verification FAILED — {} error(s):", errors.len());
            for err in &errors {
                println!("  - {err}");
            }
            Err("storage verification failed".into())
        }
    }

    #[cfg(not(feature = "sqlite"))]
    {
        let _ = database;
        require_sqlite_feature()
    }
}

// ── storage smoke ──────────────────────────────────────────────────────────

/// Storage smoke test — full lifecycle in temporary database.
pub fn cmd_storage_smoke() -> Result<(), String> {
    #[cfg(feature = "sqlite")]
    {
        let tmp = tempfile::NamedTempFile::new()
            .map_err(|e| format!("Failed to create temp file: {e}"))?;
        let path = tmp.path().to_str().ok_or("temp path is not valid UTF-8")?;

        println!("MusterBox Storage — Smoke Test");
        println!();
        println!("  Database: {path}");
        println!();

        // Phase 1: Open, append, claim, release, claim again, acknowledge.
        let ts = now_ms();
        let event_id;
        {
            let journal = open_sqlite(tmp.path())?;
            println!("  [1] Opened database and ran migrations.");

            let ev = journal
                .append(
                    "smoke.test.event",
                    br#"{"smoke":true,"ts":1}"#,
                    "cfp-smoke",
                    "efp-smoke",
                    Some("session-smoke"),
                    Some("game-smoke"),
                    Some(1),
                    Some("smoke-scope"),
                    ts,
                )
                .map_err(|e| format!("Append failed: {e}"))?;
            event_id = ev.storage_id;
            println!(
                "  [2] Appended event {} (id={}).",
                ev.message_id, ev.storage_id
            );

            let claimed = journal
                .claim_pending(ClaimRequest {
                    owner: LeaseOwnerId("smoke-worker-1".into()),
                    maximum_events: 10,
                    maximum_bytes: 1024 * 1024,
                    lease_duration_secs: 300,
                    now_ms: ts,
                })
                .map_err(|e| format!("Claim failed: {e}"))?;
            assert_eq!(claimed.events_claimed, 1);
            println!(
                "  [3] Claimed event (owner={}, attempts={}).",
                claimed.events[0].lease_owner.as_deref().unwrap_or("?"),
                claimed.events[0].attempt_count,
            );

            journal
                .release_claim(ReleaseClaimRequest {
                    storage_id: event_id,
                    owner: LeaseOwnerId("smoke-worker-1".into()),
                    reschedule: true,
                    now_ms: ts + 1,
                })
                .map_err(|e| format!("Release failed: {e}"))?;
            println!("  [4] Released claim (reschedule=true).");

            let claimed = journal
                .claim_pending(ClaimRequest {
                    owner: LeaseOwnerId("smoke-worker-2".into()),
                    maximum_events: 10,
                    maximum_bytes: 1024 * 1024,
                    lease_duration_secs: 300,
                    now_ms: ts + 2,
                })
                .map_err(|e| format!("Second claim failed: {e}"))?;
            assert_eq!(claimed.events_claimed, 1);
            assert_eq!(claimed.events[0].attempt_count, 2);
            println!(
                "  [5] Re-claimed event (owner={}, attempts={}).",
                claimed.events[0].lease_owner.as_deref().unwrap_or("?"),
                claimed.events[0].attempt_count,
            );

            journal
                .acknowledge(AcknowledgeRequest {
                    storage_id: event_id,
                    owner: LeaseOwnerId("smoke-worker-2".into()),
                    now_ms: ts + 3,
                })
                .map_err(|e| format!("Acknowledge failed: {e}"))?;
            println!("  [6] Acknowledged event.");

            let health = journal
                .health()
                .map_err(|e| format!("Health check failed: {e}"))?;
            println!(
                "  [7] Health: status={:?}, pending={}, acknowledged={}.",
                health.status, health.pending_events, health.acknowledged_events,
            );

            journal.close().map_err(|e| format!("Close failed: {e}"))?;
            println!("  [8] Closed database (WAL checkpoint).");
        }

        // Phase 2: Reopen and verify.
        {
            let journal = open_sqlite(tmp.path())?;
            println!();
            println!("  [9] Reopened database.");

            let ev = journal
                .get_event(event_id)
                .map_err(|e| format!("Get event failed: {e}"))?;
            match ev {
                Some(e) if e.state.is_terminal() => {
                    println!(
                        "  [10] Event {} found in terminal state: {}.",
                        e.storage_id, e.state,
                    );
                }
                Some(e) => {
                    return Err(format!(
                        "Event {} is in non-terminal state: {}",
                        e.storage_id, e.state,
                    ));
                }
                None => {
                    return Err(format!("Event {event_id} not found after reopen"));
                }
            }

            let integrity = journal
                .verify_integrity()
                .map_err(|e| format!("Integrity check failed: {e}"))?;
            if !integrity.integrity_ok {
                return Err("Integrity check failed after reopen".into());
            }
            println!("  [11] Integrity check passed.");

            let version = journal
                .schema_version()
                .map_err(|e| format!("Schema version check failed: {e}"))?;
            if version != STORAGE_SCHEMA_VERSION {
                return Err(format!(
                    "Schema version mismatch: got {version}, expected {STORAGE_SCHEMA_VERSION}"
                ));
            }
            println!(
                "  [12] Schema version: {version} (matches expected {STORAGE_SCHEMA_VERSION})."
            );
        }

        println!();
        println!("Smoke test PASSED — all lifecycle operations succeeded.");
        Ok(())
    }

    #[cfg(not(feature = "sqlite"))]
    {
        println!("MusterBox Storage — Smoke Test (in-memory)");
        println!();

        let ts = now_ms();
        let journal = MemoryEventJournal::default();

        println!("  [1] Created in-memory journal.");

        let ev = journal
            .append(
                "smoke.test.event",
                br#"{"smoke":true,"ts":1}"#,
                "cfp-smoke",
                "efp-smoke",
                Some("session-smoke"),
                Some("game-smoke"),
                Some(1),
                Some("smoke-scope"),
                ts,
            )
            .map_err(|e| format!("Append failed: {e}"))?;
        println!(
            "  [2] Appended event {} (id={}).",
            ev.message_id, ev.storage_id
        );

        let claimed = journal
            .claim_pending(ClaimRequest {
                owner: LeaseOwnerId("smoke-worker-1".into()),
                maximum_events: 10,
                maximum_bytes: 1024 * 1024,
                lease_duration_secs: 300,
                now_ms: ts,
            })
            .map_err(|e| format!("Claim failed: {e}"))?;
        assert_eq!(claimed.events_claimed, 1);
        println!(
            "  [3] Claimed event (owner={}, attempts={}).",
            claimed.events[0].lease_owner.as_deref().unwrap_or("?"),
            claimed.events[0].attempt_count,
        );

        journal
            .release_claim(ReleaseClaimRequest {
                storage_id: ev.storage_id,
                owner: LeaseOwnerId("smoke-worker-1".into()),
                reschedule: true,
                now_ms: ts + 1,
            })
            .map_err(|e| format!("Release failed: {e}"))?;
        println!("  [4] Released claim (reschedule=true).");

        let claimed = journal
            .claim_pending(ClaimRequest {
                owner: LeaseOwnerId("smoke-worker-2".into()),
                maximum_events: 10,
                maximum_bytes: 1024 * 1024,
                lease_duration_secs: 300,
                now_ms: ts + 2,
            })
            .map_err(|e| format!("Second claim failed: {e}"))?;
        assert_eq!(claimed.events_claimed, 1);
        assert_eq!(claimed.events[0].attempt_count, 2);
        println!(
            "  [5] Re-claimed event (owner={}, attempts={}).",
            claimed.events[0].lease_owner.as_deref().unwrap_or("?"),
            claimed.events[0].attempt_count,
        );

        journal
            .acknowledge(AcknowledgeRequest {
                storage_id: ev.storage_id,
                owner: LeaseOwnerId("smoke-worker-2".into()),
                now_ms: ts + 3,
            })
            .map_err(|e| format!("Acknowledge failed: {e}"))?;
        println!("  [6] Acknowledged event.");

        let health = journal
            .health()
            .map_err(|e| format!("Health check failed: {e}"))?;
        println!(
            "  [7] Health: status={:?}, pending={}, acknowledged={}.",
            health.status, health.pending_events, health.acknowledged_events,
        );

        journal.close().map_err(|e| format!("Close failed: {e}"))?;
        println!("  [8] Closed journal.");

        println!();
        println!("Smoke test PASSED — all lifecycle operations succeeded.");
        Ok(())
    }
}

// ── storage recover ────────────────────────────────────────────────────────

/// Storage recovery — recover expired claims.
pub fn cmd_storage_recover(database: &std::path::Path) -> Result<(), String> {
    #[cfg(feature = "sqlite")]
    {
        let journal = open_sqlite(database)?;
        let ts = now_ms();
        let report = journal
            .recover_expired_claims(ts)
            .map_err(|e| format!("Recovery failed: {e}"))?;

        println!("MusterBox Storage — Claim Recovery");
        println!();
        println!("  Claims inspected:  {}", report.claims_inspected);
        println!("  Claims recovered:   {}", report.claims_recovered);
        println!("  Claims unchanged:   {}", report.claims_unchanged);
        if report.failures > 0 {
            println!("  Failures:           {} (CRITICAL)", report.failures);
        }
        println!();

        if report.claims_recovered > 0 {
            println!(
                "Recovery complete — {} expired claim(s) returned to pending.",
                report.claims_recovered,
            );
        } else if report.claims_inspected == 0 {
            println!("No active claims found. Nothing to recover.");
        } else {
            println!(
                "No expired claims found. All {} claim(s) are within their lease window.",
                report.claims_inspected
            );
        }

        Ok(())
    }

    #[cfg(not(feature = "sqlite"))]
    {
        let _ = database;
        require_sqlite_feature()
    }
}

// ── storage compact ────────────────────────────────────────────────────────

/// Storage compaction — run retention and compaction.
pub fn cmd_storage_compact(database: &std::path::Path, dry_run: bool) -> Result<(), String> {
    #[cfg(feature = "sqlite")]
    {
        let journal = open_sqlite(database)?;
        let ts = now_ms();
        let report = journal
            .compact(ts, dry_run)
            .map_err(|e| format!("Compaction failed: {e}"))?;

        println!(
            "MusterBox Storage — Compaction{}",
            if dry_run { " (dry run)" } else { "" }
        );
        println!();
        println!("Retention results:");
        println!(
            "  Acknowledged removed: {}",
            report.retention.acknowledged_removed
        );
        println!(
            "  Rejected removed:     {}",
            report.retention.rejected_removed
        );
        println!(
            "  Dead letter removed:  {}",
            report.retention.dead_letter_removed
        );
        println!(
            "  Discarded removed:    {}",
            report.retention.discarded_removed
        );
        println!("  Total removed:        {}", report.retention.total_removed);
        println!();

        if let (Some(before), Some(after)) =
            (report.database_bytes_before, report.database_bytes_after)
        {
            let reclaimed = before.saturating_sub(after);
            println!("  Database before:    {}", format_bytes(before));
            println!("  Database after:     {}", format_bytes(after));
            println!("  Space reclaimed:    {}", format_bytes(reclaimed));
        }

        println!();
        if dry_run {
            println!("This was a dry run. No changes were made.");
        } else {
            println!(
                "Compaction complete — {} event(s) removed.",
                report.retention.total_removed,
            );
        }

        Ok(())
    }

    #[cfg(not(feature = "sqlite"))]
    {
        let _ = (database, dry_run);
        require_sqlite_feature()
    }
}

// ── storage fixtures ───────────────────────────────────────────────────────

/// Storage fixtures — load test fixtures.
pub fn cmd_storage_fixtures(
    database: &std::path::Path,
    explicit_test_data: bool,
) -> Result<(), String> {
    if !explicit_test_data {
        return Err("Refusing to load test data without --test-data flag. \
             This prevents accidental pollution of production databases."
            .into());
    }

    #[cfg(feature = "sqlite")]
    {
        let journal = open_sqlite(database)?;
        let ts = now_ms();

        type Fixture = (
            &'static str,
            Vec<u8>,
            Option<&'static str>,
            Option<&'static str>,
            Option<u64>,
            Option<&'static str>,
        );
        let fixtures: Vec<Fixture> = vec![
            (
                "test.player.move",
                br#"{"player_id":"test-001","x":10,"y":20,"z":0}"#.to_vec(),
                Some("test-session"),
                Some("test-game"),
                Some(1),
                Some("test-scope"),
            ),
            (
                "test.player.join",
                br#"{"player_id":"test-001","display_name":"Test Player"}"#.to_vec(),
                Some("test-session"),
                Some("test-game"),
                Some(2),
                Some("test-scope"),
            ),
            (
                "test.session.start",
                br#"{"session_id":"test-session","platform":"test"}"#.to_vec(),
                Some("test-session"),
                Some("test-game"),
                Some(3),
                Some("test-scope"),
            ),
            (
                "test.item.pickup",
                br#"{"player_id":"test-001","item_id":"sword-01","quantity":1}"#.to_vec(),
                Some("test-session"),
                Some("test-game"),
                Some(4),
                Some("test-scope"),
            ),
            (
                "test.chat.send",
                br#"{"player_id":"test-001","channel":"global","message":"hello"}"#.to_vec(),
                Some("test-session"),
                Some("test-game"),
                Some(5),
                Some("test-scope"),
            ),
            (
                "test.quest.complete",
                br#"{"player_id":"test-001","quest_id":"tutorial-01","xp":100}"#.to_vec(),
                Some("test-session"),
                Some("test-game"),
                Some(6),
                Some("test-scope"),
            ),
            (
                "test.achievement.unlock",
                br#"{"player_id":"test-001","achievement_id":"first-kill"}"#.to_vec(),
                Some("test-session"),
                Some("test-game"),
                Some(7),
                Some("test-scope"),
            ),
        ];

        println!("MusterBox Storage — Loading Test Fixtures");
        println!();
        println!("  Database: {}", database.display());
        println!("  Events:   {}", fixtures.len());
        println!();

        for (i, (msg_id, envelope, session, game, seq, scope)) in fixtures.iter().enumerate() {
            let ev = journal
                .append(
                    msg_id,
                    envelope,
                    "test-content-fp",
                    "test-envelope-fp",
                    *session,
                    *game,
                    *seq,
                    *scope,
                    ts,
                )
                .map_err(|e| format!("Failed to append fixture '{}': {e}", msg_id))?;
            println!(
                "  [{}] {} (id={}, state={})",
                i + 1,
                ev.message_id,
                ev.storage_id,
                ev.state,
            );
        }

        println!();
        println!("Loaded {} fixture event(s).", fixtures.len());
        Ok(())
    }

    #[cfg(not(feature = "sqlite"))]
    {
        let _ = (database, explicit_test_data);
        require_sqlite_feature()
    }
}
