use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use rusqlite::{Connection, params};

use crate::error::StorageError;
use crate::journal::{AppendRequest, EventJournal, StorageClock};
use crate::model::{
    AcknowledgeRequest, ClaimRequest, ClaimedBatch, CompactionReport, EventStateCounts,
    QuotaStatus, RecoveryReport, RejectRequest, ReleaseClaimRequest, RetentionReport,
    StorageBackendKind, StorageConfig, StorageDiagnostics, StorageEventId, StorageHealth,
    StorageHealthStatus, StoredEvent, StoredEventState,
};

#[cfg(test)]
use crate::model::LeaseOwnerId;
use crate::transition;

const SCHEMA_VERSION: u32 = 1;

const MIGRATION_V1_NAME: &str = "initial_schema";
const MIGRATION_V1_SQL: &str = r"
CREATE TABLE IF NOT EXISTS sdk_storage_metadata (
    key TEXT PRIMARY KEY NOT NULL,
    value TEXT NOT NULL,
    updated_at INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS sdk_storage_migrations (
    version INTEGER PRIMARY KEY NOT NULL,
    name TEXT NOT NULL,
    checksum TEXT NOT NULL,
    applied_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS sdk_event_journal (
    storage_id INTEGER PRIMARY KEY AUTOINCREMENT,
    message_id TEXT NOT NULL UNIQUE,
    content_fingerprint TEXT NOT NULL,
    envelope_fingerprint TEXT NOT NULL,
    session_id TEXT,
    game_id TEXT,
    sequence_number INTEGER,
    sequence_scope TEXT,
    state TEXT NOT NULL DEFAULT 'pending'
        CHECK(state IN ('pending','claimed','acknowledged','rejected','dead_letter','discarded')),
    attempt_count INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL,
    persisted_at INTEGER NOT NULL,
    last_attempt_at INTEGER,
    acknowledged_at INTEGER,
    rejected_at INTEGER,
    dead_lettered_at INTEGER,
    discarded_at INTEGER,
    next_attempt_at INTEGER,
    lease_owner TEXT,
    lease_expires_at INTEGER,
    last_error_code TEXT,
    last_error_message TEXT,
    canonical_envelope BLOB NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_event_state ON sdk_event_journal(state);
CREATE INDEX IF NOT EXISTS idx_event_next_attempt ON sdk_event_journal(next_attempt_at);
CREATE INDEX IF NOT EXISTS idx_event_lease_expires ON sdk_event_journal(lease_expires_at);
CREATE INDEX IF NOT EXISTS idx_event_session ON sdk_event_journal(session_id);
CREATE INDEX IF NOT EXISTS idx_event_game ON sdk_event_journal(game_id);
CREATE INDEX IF NOT EXISTS idx_event_sequence ON sdk_event_journal(sequence_scope, sequence_number);
CREATE INDEX IF NOT EXISTS idx_event_persisted ON sdk_event_journal(persisted_at);
";

/// Integrity report returned by [`SqliteEventJournal::verify_integrity`].
pub struct StorageIntegrityReport {
    pub schema_version: u32,
    pub total_events: u64,
    pub pending_events: u64,
    pub claimed_events: u64,
    pub acknowledged_events: u64,
    pub rejected_events: u64,
    pub dead_letter_events: u64,
    pub discarded_events: u64,
    pub integrity_ok: bool,
    pub corruption_count: u64,
    pub wal_checkpoint_ok: bool,
}

// ── helpers ────────────────────────────────────────────────────────────────

/// FNV-1a 64-bit hash formatted as lowercase hex.
fn fnv1a_hash(s: &str) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in s.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}")
}

fn parse_event_state(s: &str) -> Result<StoredEventState, String> {
    match s {
        "pending" => Ok(StoredEventState::Pending),
        "claimed" => Ok(StoredEventState::Claimed),
        "acknowledged" => Ok(StoredEventState::Acknowledged),
        "rejected" => Ok(StoredEventState::Rejected),
        "dead_letter" => Ok(StoredEventState::DeadLetter),
        "discarded" => Ok(StoredEventState::Discarded),
        other => Err(format!("invalid event state: '{other}'")),
    }
}

const SELECT_COLS: &str = concat!(
    " ",
    "storage_id, message_id, content_fingerprint, envelope_fingerprint, ",
    "session_id, game_id, sequence_number, sequence_scope, ",
    "state, attempt_count, created_at, persisted_at, ",
    "last_attempt_at, acknowledged_at, rejected_at, ",
    "dead_lettered_at, discarded_at, next_attempt_at, ",
    "lease_owner, lease_expires_at, last_error_code, ",
    "last_error_message, canonical_envelope",
);

fn read_event(row: &rusqlite::Row<'_>) -> rusqlite::Result<StoredEvent> {
    let storage_id_raw: i64 = row.get("storage_id")?;
    let state_str: String = row.get("state")?;
    let state = parse_event_state(&state_str).map_err(rusqlite::Error::InvalidParameterName)?;

    Ok(StoredEvent {
        storage_id: StorageEventId(storage_id_raw as u64),
        message_id: row.get("message_id")?,
        content_fingerprint: row.get("content_fingerprint")?,
        envelope_fingerprint: row.get("envelope_fingerprint")?,
        session_id: row.get("session_id")?,
        game_id: row.get("game_id")?,
        sequence_number: row
            .get::<_, Option<i64>>("sequence_number")?
            .map(|v| v as u64),
        sequence_scope: row.get("sequence_scope")?,
        state,
        attempt_count: row.get::<_, i64>("attempt_count")? as u32,
        created_at: row.get::<_, i64>("created_at")? as u64,
        persisted_at: row.get::<_, i64>("persisted_at")? as u64,
        last_attempt_at: row
            .get::<_, Option<i64>>("last_attempt_at")?
            .map(|v| v as u64),
        acknowledged_at: row
            .get::<_, Option<i64>>("acknowledged_at")?
            .map(|v| v as u64),
        rejected_at: row.get::<_, Option<i64>>("rejected_at")?.map(|v| v as u64),
        dead_lettered_at: row
            .get::<_, Option<i64>>("dead_lettered_at")?
            .map(|v| v as u64),
        discarded_at: row.get::<_, Option<i64>>("discarded_at")?.map(|v| v as u64),
        next_attempt_at: row
            .get::<_, Option<i64>>("next_attempt_at")?
            .map(|v| v as u64),
        lease_owner: row.get("lease_owner")?,
        lease_expires_at: row
            .get::<_, Option<i64>>("lease_expires_at")?
            .map(|v| v as u64),
        last_error_code: row.get("last_error_code")?,
        last_error_message: row.get("last_error_message")?,
        canonical_envelope: row.get("canonical_envelope")?,
    })
}

#[allow(clippy::needless_pass_by_value)]
fn map_sqlite_err(e: rusqlite::Error) -> StorageError {
    StorageError::transaction_failure(format!("SQLite: {e}"))
}

// ── SQLite-backed event journal ────────────────────────────────────────────

/// SQLite-backed durable event journal.
///
/// Wraps a `rusqlite::Connection` behind a [`Mutex`] for safe shared access.
/// All public trait methods acquire the lock and execute within transactions.
pub struct SqliteEventJournal {
    conn: Mutex<Connection>,
    config: StorageConfig,
    clock: Arc<dyn StorageClock>,
    corruption_count: AtomicU64,
}

impl SqliteEventJournal {
    /// Open (or create) a SQLite-backed journal at the given filesystem path.
    pub fn open(
        path: &str,
        config: StorageConfig,
        clock: Arc<dyn StorageClock>,
    ) -> Result<Self, StorageError> {
        let conn = Connection::open(path)
            .map_err(|e| StorageError::db_open_failure(format!("path={path}: {e}")))?;
        Self::initialize(conn, config, clock)
    }

    /// Open a temporary in-memory SQLite journal (useful for tests).
    pub fn open_memory(
        config: StorageConfig,
        clock: Arc<dyn StorageClock>,
    ) -> Result<Self, StorageError> {
        let conn = Connection::open_in_memory()
            .map_err(|e| StorageError::db_open_failure(format!("in-memory: {e}")))?;
        Self::initialize(conn, config, clock)
    }

    fn initialize(
        conn: Connection,
        config: StorageConfig,
        clock: Arc<dyn StorageClock>,
    ) -> Result<Self, StorageError> {
        conn.execute_batch(concat!(
            "PRAGMA journal_mode=WAL; ",
            "PRAGMA busy_timeout=5000; ",
            "PRAGMA foreign_keys=ON;",
        ))
        .map_err(|e| StorageError::db_open_failure(format!("pragma setup: {e}")))?;

        let journal = Self {
            conn: Mutex::new(conn),
            config,
            clock,
            corruption_count: AtomicU64::new(0),
        };

        {
            let conn = journal.lock()?;
            journal.run_migrations(&conn)?;
        }

        Ok(journal)
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, Connection>, StorageError> {
        self.conn
            .lock()
            .map_err(|_| StorageError::invariant_violation("database mutex poisoned"))
    }

    // ── migrations ──────────────────────────────────────────────────────

    fn run_migrations(&self, conn: &Connection) -> Result<(), StorageError> {
        conn.execute_batch(concat!(
            "CREATE TABLE IF NOT EXISTS sdk_storage_metadata (",
            "key TEXT PRIMARY KEY NOT NULL, ",
            "value TEXT NOT NULL, ",
            "updated_at INTEGER NOT NULL DEFAULT 0 ",
            ");",
        ))
        .map_err(|e| StorageError::migration_failure(format!("metadata table: {e}")))?;

        let current = self.check_schema_version(conn)?;

        if current >= SCHEMA_VERSION {
            return Ok(());
        }

        let tx = conn
            .unchecked_transaction()
            .map_err(|e| StorageError::migration_failure(format!("begin tx: {e}")))?;

        if current < 1 {
            let checksum = fnv1a_hash(MIGRATION_V1_SQL);
            let now = self.clock.now_ms();

            tx.execute_batch(MIGRATION_V1_SQL)
                .map_err(|e| StorageError::migration_failure(format!("v1: {e}")))?;

            tx.execute(
                concat!(
                    "INSERT INTO sdk_storage_migrations (version, name, checksum, applied_at) ",
                    "VALUES (?1, ?2, ?3, ?4)",
                ),
                params![1_i32, MIGRATION_V1_NAME, checksum, now as i64],
            )
            .map_err(|e| StorageError::migration_failure(format!("record v1: {e}")))?;
        }

        tx.execute(
            concat!(
                "INSERT OR REPLACE INTO sdk_storage_metadata (key, value, updated_at) ",
                "VALUES ('schema_version', ?1, ?2)",
            ),
            params![SCHEMA_VERSION.to_string(), self.clock.now_ms() as i64],
        )
        .map_err(|e| StorageError::migration_failure(format!("set version: {e}")))?;

        tx.commit()
            .map_err(|e| StorageError::migration_failure(format!("commit: {e}")))?;

        Ok(())
    }

    fn check_schema_version(&self, conn: &Connection) -> Result<u32, StorageError> {
        let version: i64 = conn
            .query_row(
                concat!(
                    "SELECT CAST(value AS INTEGER) FROM sdk_storage_metadata ",
                    "WHERE key = 'schema_version'",
                ),
                [],
                |row| row.get(0),
            )
            .unwrap_or(0);
        Ok(version as u32)
    }

    // ── quota helpers ───────────────────────────────────────────────────

    fn enforce_event_size(&self, envelope_len: usize) -> Result<(), StorageError> {
        if let Some(max) = self.config.max_event_bytes {
            if (envelope_len as u64) > max {
                return Err(StorageError::event_too_large(format!(
                    "envelope size {envelope_len} exceeds limit {max}"
                )));
            }
        }
        Ok(())
    }

    fn enforce_pending_quota(&self, conn: &Connection) -> Result<(), StorageError> {
        if let Some(max) = self.config.max_pending_events {
            let count: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM sdk_event_journal WHERE state = 'pending'",
                    [],
                    |row| row.get(0),
                )
                .map_err(map_sqlite_err)?;
            if count as u64 >= max {
                return Err(StorageError::quota_exceeded(format!(
                    "pending event count {count} >= limit {max}"
                )));
            }
        }
        Ok(())
    }

    fn enforce_database_bytes(
        &self,
        conn: &Connection,
        additional_bytes: u64,
    ) -> Result<(), StorageError> {
        if let Some(max) = self.config.max_database_bytes {
            let current: i64 = conn
                .query_row(
                    concat!(
                        "SELECT COALESCE(SUM(LENGTH(canonical_envelope)), 0) ",
                        "FROM sdk_event_journal",
                    ),
                    [],
                    |row| row.get(0),
                )
                .map_err(map_sqlite_err)?;
            let total = (current as u64).saturating_add(additional_bytes);
            if total > max {
                return Err(StorageError::quota_exceeded(format!(
                    "total bytes {total} would exceed limit {max}"
                )));
            }
        }
        Ok(())
    }

    fn insert_event_inner(
        &self,
        conn: &Connection,
        message_id: &str,
        canonical_envelope: &[u8],
        content_fingerprint: &str,
        envelope_fingerprint: &str,
        session_id: Option<&str>,
        game_id: Option<&str>,
        sequence_number: Option<u64>,
        sequence_scope: Option<&str>,
        now_ms: u64,
    ) -> Result<StoredEvent, StorageError> {
        let seq_i64: Option<i64> = sequence_number.map(|v| v as i64);
        let ts = now_ms as i64;

        conn.execute(
            concat!(
                "INSERT INTO sdk_event_journal (",
                "message_id, content_fingerprint, envelope_fingerprint, ",
                "session_id, game_id, sequence_number, sequence_scope, ",
                "state, attempt_count, created_at, persisted_at, ",
                "canonical_envelope ",
                ") VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'pending', 0, ?8, ?8, ?9)",
            ),
            params![
                message_id,
                content_fingerprint,
                envelope_fingerprint,
                session_id,
                game_id,
                seq_i64,
                sequence_scope,
                ts,
                canonical_envelope,
            ],
        )
        .map_err(|e| {
            let msg = e.to_string();
            if msg.contains("UNIQUE constraint failed") {
                StorageError::duplicate_message(format!("message_id '{message_id}' already exists"))
            } else {
                map_sqlite_err(e)
            }
        })?;

        let raw_id = conn.last_insert_rowid();
        let storage_id = StorageEventId(raw_id as u64);

        Ok(StoredEvent {
            storage_id,
            message_id: message_id.to_owned(),
            content_fingerprint: content_fingerprint.to_owned(),
            envelope_fingerprint: envelope_fingerprint.to_owned(),
            session_id: session_id.map(str::to_owned),
            game_id: game_id.map(str::to_owned),
            sequence_number,
            sequence_scope: sequence_scope.map(str::to_owned),
            state: StoredEventState::Pending,
            attempt_count: 0,
            created_at: now_ms,
            persisted_at: now_ms,
            last_attempt_at: None,
            acknowledged_at: None,
            rejected_at: None,
            dead_lettered_at: None,
            discarded_at: None,
            next_attempt_at: None,
            lease_owner: None,
            lease_expires_at: None,
            last_error_code: None,
            last_error_message: None,
            canonical_envelope: canonical_envelope.to_vec(),
        })
    }

    fn count_by_state_inner(conn: &Connection) -> Result<EventStateCounts, StorageError> {
        let mut counts = EventStateCounts {
            pending: 0,
            claimed: 0,
            acknowledged: 0,
            rejected: 0,
            dead_letter: 0,
            discarded: 0,
        };

        let mut stmt = conn
            .prepare("SELECT state, COUNT(*) FROM sdk_event_journal GROUP BY state")
            .map_err(map_sqlite_err)?;

        let rows = stmt
            .query_map([], |row| {
                let state_str: String = row.get(0)?;
                let count: i64 = row.get(1)?;
                Ok((state_str, count as u64))
            })
            .map_err(map_sqlite_err)?;

        for row in rows {
            let (state_str, count) = row.map_err(map_sqlite_err)?;
            match state_str.as_str() {
                "pending" => counts.pending = count,
                "claimed" => counts.claimed = count,
                "acknowledged" => counts.acknowledged = count,
                "rejected" => counts.rejected = count,
                "dead_letter" => counts.dead_letter = count,
                "discarded" => counts.discarded = count,
                _ => {}
            }
        }

        Ok(counts)
    }

    fn total_envelope_bytes(conn: &Connection) -> Result<u64, StorageError> {
        let total: i64 = conn
            .query_row(
                concat!(
                    "SELECT COALESCE(SUM(LENGTH(canonical_envelope)), 0) ",
                    "FROM sdk_event_journal",
                ),
                [],
                |row| row.get(0),
            )
            .map_err(map_sqlite_err)?;
        Ok(total as u64)
    }

    fn oldest_pending_age_ms(
        &self,
        conn: &Connection,
        now_ms: u64,
    ) -> Result<Option<u64>, StorageError> {
        let result: Option<i64> = conn
            .query_row(
                concat!(
                    "SELECT MIN(persisted_at) FROM sdk_event_journal ",
                    "WHERE state = 'pending'",
                ),
                [],
                |row| row.get(0),
            )
            .map_err(map_sqlite_err)?;
        Ok(result.map(|oldest| now_ms.saturating_sub(oldest as u64)))
    }

    fn expired_claims_count(&self, conn: &Connection, now_ms: u64) -> Result<u64, StorageError> {
        let count: i64 = conn
            .query_row(
                concat!(
                    "SELECT COUNT(*) FROM sdk_event_journal ",
                    "WHERE state = 'claimed' ",
                    "AND lease_expires_at IS NOT NULL ",
                    "AND lease_expires_at < ?1",
                ),
                params![now_ms as i64],
                |row| row.get(0),
            )
            .map_err(map_sqlite_err)?;
        Ok(count as u64)
    }

    fn quota_status_inner(&self, conn: &Connection) -> Result<QuotaStatus, StorageError> {
        let counts = Self::count_by_state_inner(conn)?;
        let total = Self::total_envelope_bytes(conn)?;

        let quota_bytes = self.config.max_database_bytes;
        let quota_pressure = self.config.max_database_bytes.is_some_and(|q| total >= q)
            || self
                .config
                .max_pending_events
                .is_some_and(|q| counts.pending >= q);

        Ok(QuotaStatus {
            pending_events: counts.pending,
            claimed_events: counts.claimed,
            acknowledged_events: counts.acknowledged,
            rejected_events: counts.rejected,
            dead_letter_events: counts.dead_letter,
            discarded_events: counts.discarded,
            total_bytes: Some(total),
            quota_bytes,
            quota_pressure,
        })
    }

    /// Return the current schema version stored in the database.
    pub fn schema_version(&self) -> Result<u32, StorageError> {
        let conn = self.lock()?;
        self.check_schema_version(&conn)
    }

    /// Run `PRAGMA integrity_check` and return a full [`StorageIntegrityReport`].
    pub fn verify_integrity(&self) -> Result<StorageIntegrityReport, StorageError> {
        let conn = self.lock()?;

        let integrity_ok: String = conn
            .query_row("PRAGMA integrity_check", [], |row| row.get(0))
            .map_err(map_sqlite_err)?;

        let ok = integrity_ok == "ok";
        if !ok {
            self.corruption_count.fetch_add(1, Ordering::Relaxed);
        }

        let total: i64 = conn
            .query_row("SELECT COUNT(*) FROM sdk_event_journal", [], |row| {
                row.get(0)
            })
            .map_err(map_sqlite_err)?;

        let counts = Self::count_by_state_inner(&conn)?;

        Ok(StorageIntegrityReport {
            schema_version: self.check_schema_version(&conn)?,
            total_events: total as u64,
            pending_events: counts.pending,
            claimed_events: counts.claimed,
            acknowledged_events: counts.acknowledged,
            rejected_events: counts.rejected,
            dead_letter_events: counts.dead_letter,
            discarded_events: counts.discarded,
            integrity_ok: ok,
            corruption_count: self.corruption_count.load(Ordering::Relaxed),
            wal_checkpoint_ok: true,
        })
    }

    /// Force a WAL checkpoint to flush the write-ahead log to disk.
    pub fn checkpoint_wal(&self) -> Result<(), StorageError> {
        let conn = self.lock()?;
        conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE)")
            .map_err(|e| StorageError::transaction_failure(format!("WAL checkpoint: {e}")))?;
        Ok(())
    }
}

// ── EventJournal trait implementation ──────────────────────────────────────

impl EventJournal for SqliteEventJournal {
    fn append(
        &self,
        message_id: &str,
        canonical_envelope: &[u8],
        content_fingerprint: &str,
        envelope_fingerprint: &str,
        session_id: Option<&str>,
        game_id: Option<&str>,
        sequence_number: Option<u64>,
        sequence_scope: Option<&str>,
        now_ms: u64,
    ) -> Result<StoredEvent, StorageError> {
        self.enforce_event_size(canonical_envelope.len())?;

        let conn = self.lock()?;
        self.enforce_pending_quota(&conn)?;
        self.enforce_database_bytes(&conn, canonical_envelope.len() as u64)?;

        let tx = conn
            .unchecked_transaction()
            .map_err(|e| StorageError::transaction_failure(format!("begin: {e}")))?;

        let result = self.insert_event_inner(
            &tx,
            message_id,
            canonical_envelope,
            content_fingerprint,
            envelope_fingerprint,
            session_id,
            game_id,
            sequence_number,
            sequence_scope,
            now_ms,
        );

        match result {
            Ok(event) => {
                tx.commit()
                    .map_err(|e| StorageError::transaction_failure(format!("commit: {e}")))?;
                Ok(event)
            }
            Err(e) => {
                drop(tx);
                Err(e)
            }
        }
    }

    fn append_batch(
        &self,
        batch: Vec<AppendRequest>,
        now_ms: u64,
    ) -> Result<Vec<StoredEvent>, StorageError> {
        if let Some(max) = self.config.max_batch_bytes {
            let total: u64 = batch
                .iter()
                .map(|r| r.canonical_envelope.len() as u64)
                .sum();
            if total > max {
                return Err(StorageError::batch_too_large(format!(
                    "batch envelope bytes {total} exceeds limit {max}"
                )));
            }
        }

        for req in &batch {
            self.enforce_event_size(req.canonical_envelope.len())?;
        }

        let conn = self.lock()?;

        // Pre-check: no duplicates against existing events.
        {
            let mut stmt = conn
                .prepare("SELECT 1 FROM sdk_event_journal WHERE message_id = ?1 LIMIT 1")
                .map_err(map_sqlite_err)?;
            for req in &batch {
                let exists: bool = stmt
                    .exists(params![req.message_id])
                    .map_err(map_sqlite_err)?;
                if exists {
                    return Err(StorageError::duplicate_message(format!(
                        "message_id '{}' already exists",
                        req.message_id
                    )));
                }
            }
        }

        self.enforce_pending_quota(&conn)?;

        let batch_bytes: u64 = batch
            .iter()
            .map(|r| r.canonical_envelope.len() as u64)
            .sum();
        self.enforce_database_bytes(&conn, batch_bytes)?;

        let tx = conn
            .unchecked_transaction()
            .map_err(|e| StorageError::transaction_failure(format!("begin: {e}")))?;

        let mut results = Vec::with_capacity(batch.len());
        let mut insert_err: Option<StorageError> = None;

        for req in &batch {
            match self.insert_event_inner(
                &tx,
                &req.message_id,
                &req.canonical_envelope,
                &req.content_fingerprint,
                &req.envelope_fingerprint,
                req.session_id.as_deref(),
                req.game_id.as_deref(),
                req.sequence_number,
                req.sequence_scope.as_deref(),
                now_ms,
            ) {
                Ok(ev) => results.push(ev),
                Err(e) => {
                    insert_err = Some(e);
                    break;
                }
            }
        }

        if let Some(e) = insert_err {
            drop(tx);
            return Err(e);
        }

        tx.commit()
            .map_err(|e| StorageError::transaction_failure(format!("commit batch: {e}")))?;

        Ok(results)
    }

    fn claim_pending(&self, request: ClaimRequest) -> Result<ClaimedBatch, StorageError> {
        if request.maximum_events == 0 {
            return Ok(ClaimedBatch {
                events: Vec::new(),
                total_bytes: 0,
                events_claimed: 0,
            });
        }

        let now = request.now_ms;
        let lease_expires = now.saturating_add(request.lease_duration_secs.saturating_mul(1000));

        let conn = self.lock()?;

        // Step 1: Find eligible pending event IDs.
        let select_sql = concat!(
            " ",
            "SELECT storage_id, LENGTH(canonical_envelope) as env_len ",
            "FROM sdk_event_journal ",
            "WHERE state = 'pending' ",
            "AND (next_attempt_at IS NULL OR next_attempt_at <= ?1) ",
            "ORDER BY sequence_number ASC NULLS LAST, persisted_at ASC, storage_id ASC ",
            "LIMIT ?2",
        );

        let candidates: Vec<(i64, u64)> = {
            let mut stmt = conn.prepare(select_sql).map_err(map_sqlite_err)?;
            let rows = stmt
                .query_map(params![now as i64, request.maximum_events as i64], |row| {
                    Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)? as u64))
                })
                .map_err(map_sqlite_err)?;
            rows.filter_map(Result::ok).collect()
        };

        if candidates.is_empty() {
            return Ok(ClaimedBatch {
                events: Vec::new(),
                total_bytes: 0,
                events_claimed: 0,
            });
        }

        // Step 2: Apply byte limit.
        let mut selected_ids: Vec<i64> = Vec::new();
        let mut total_bytes: usize = 0;
        for (id, env_len) in &candidates {
            if total_bytes + (*env_len as usize) > request.maximum_bytes {
                break;
            }
            total_bytes += *env_len as usize;
            selected_ids.push(*id);
        }

        if selected_ids.is_empty() {
            return Ok(ClaimedBatch {
                events: Vec::new(),
                total_bytes: 0,
                events_claimed: 0,
            });
        }

        // Step 3: Batch update to claimed state.
        let placeholders: String = selected_ids
            .iter()
            .enumerate()
            .map(|(i, _)| format!("?{}", i + 1))
            .collect::<Vec<_>>()
            .join(",");

        let update_sql = format!(
            concat!(
                "UPDATE sdk_event_journal ",
                "SET state = 'claimed', ",
                "attempt_count = attempt_count + 1, ",
                "last_attempt_at = ?{na}, ",
                "lease_owner = ?{no}, ",
                "lease_expires_at = ?{ne} ",
                "WHERE storage_id IN ({ph})",
            ),
            na = selected_ids.len() + 1,
            no = selected_ids.len() + 2,
            ne = selected_ids.len() + 3,
            ph = &placeholders,
        );

        let mut update_params: Vec<Box<dyn rusqlite::types::ToSql>> = selected_ids
            .iter()
            .map(|id| Box::new(*id) as Box<dyn rusqlite::types::ToSql>)
            .collect();
        update_params.push(Box::new(now as i64));
        update_params.push(Box::new(request.owner.0.clone()));
        update_params.push(Box::new(lease_expires as i64));

        let param_refs: Vec<&dyn rusqlite::types::ToSql> =
            update_params.iter().map(|p| p.as_ref()).collect();

        conn.execute(&update_sql, param_refs.as_slice())
            .map_err(map_sqlite_err)?;

        // Step 4: Retrieve the claimed events.
        let select_event_sql = format!(
            "SELECT {SELECT_COLS} FROM sdk_event_journal WHERE storage_id IN ({ph})",
            ph = &placeholders,
        );

        let select_params: Vec<Box<dyn rusqlite::types::ToSql>> = selected_ids
            .iter()
            .map(|id| Box::new(*id) as Box<dyn rusqlite::types::ToSql>)
            .collect();
        let select_refs: Vec<&dyn rusqlite::types::ToSql> =
            select_params.iter().map(|p| p.as_ref()).collect();

        let mut stmt = conn.prepare(&select_event_sql).map_err(map_sqlite_err)?;

        let events: Vec<StoredEvent> = stmt
            .query_map(select_refs.as_slice(), read_event)
            .map_err(map_sqlite_err)?
            .filter_map(Result::ok)
            .collect();

        let events_claimed = events.len();

        Ok(ClaimedBatch {
            events,
            total_bytes,
            events_claimed,
        })
    }

    fn acknowledge(&self, request: AcknowledgeRequest) -> Result<(), StorageError> {
        let conn = self.lock()?;
        let tx = conn
            .unchecked_transaction()
            .map_err(|e| StorageError::transaction_failure(format!("begin: {e}")))?;

        let ev: StoredEvent = {
            let sql = format!("SELECT {SELECT_COLS} FROM sdk_event_journal WHERE storage_id = ?1");
            let mut stmt = tx.prepare(&sql).map_err(map_sqlite_err)?;
            let mut rows = stmt
                .query_map(params![request.storage_id.0 as i64], read_event)
                .map_err(map_sqlite_err)?;
            match rows.next() {
                Some(Ok(ev)) => ev,
                Some(Err(e)) => return Err(map_sqlite_err(e)),
                None => return Err(StorageError::event_not_found(request.storage_id)),
            }
        };

        if ev.lease_owner.as_deref() != Some(&request.owner.0) {
            return Err(StorageError::lease_mismatch(format!(
                "owner mismatch for {}: expected {:?}, got {:?}",
                request.storage_id, ev.lease_owner, request.owner
            )));
        }

        transition::validate_transition(ev.state, StoredEventState::Acknowledged)?;

        tx.execute(
            concat!(
                "UPDATE sdk_event_journal ",
                "SET state = 'acknowledged', ",
                "acknowledged_at = ?1, ",
                "lease_owner = NULL, ",
                "lease_expires_at = NULL ",
                "WHERE storage_id = ?2",
            ),
            params![request.now_ms as i64, request.storage_id.0 as i64],
        )
        .map_err(map_sqlite_err)?;

        tx.commit()
            .map_err(|e| StorageError::transaction_failure(format!("commit ack: {e}")))?;

        Ok(())
    }

    fn reject(&self, request: RejectRequest) -> Result<(), StorageError> {
        let conn = self.lock()?;
        let tx = conn
            .unchecked_transaction()
            .map_err(|e| StorageError::transaction_failure(format!("begin: {e}")))?;

        let ev: StoredEvent = {
            let sql = format!("SELECT {SELECT_COLS} FROM sdk_event_journal WHERE storage_id = ?1");
            let mut stmt = tx.prepare(&sql).map_err(map_sqlite_err)?;
            let mut rows = stmt
                .query_map(params![request.storage_id.0 as i64], read_event)
                .map_err(map_sqlite_err)?;
            match rows.next() {
                Some(Ok(ev)) => ev,
                Some(Err(e)) => return Err(map_sqlite_err(e)),
                None => return Err(StorageError::event_not_found(request.storage_id)),
            }
        };

        if let Some(ref owner) = request.owner {
            if ev.lease_owner.as_deref() != Some(&owner.0) {
                return Err(StorageError::lease_mismatch(format!(
                    "owner mismatch for {}: expected {:?}, got {:?}",
                    request.storage_id, ev.lease_owner, owner
                )));
            }
        }

        transition::validate_transition(ev.state, StoredEventState::Rejected)?;

        tx.execute(
            concat!(
                "UPDATE sdk_event_journal ",
                "SET state = 'rejected', ",
                "rejected_at = ?1, ",
                "last_error_code = ?2, ",
                "last_error_message = ?3, ",
                "lease_owner = NULL, ",
                "lease_expires_at = NULL ",
                "WHERE storage_id = ?4",
            ),
            params![
                request.now_ms as i64,
                request.error_code,
                request.error_message,
                request.storage_id.0 as i64,
            ],
        )
        .map_err(map_sqlite_err)?;

        tx.commit()
            .map_err(|e| StorageError::transaction_failure(format!("commit reject: {e}")))?;

        Ok(())
    }

    fn release_claim(&self, request: ReleaseClaimRequest) -> Result<(), StorageError> {
        let conn = self.lock()?;
        let tx = conn
            .unchecked_transaction()
            .map_err(|e| StorageError::transaction_failure(format!("begin: {e}")))?;

        let ev: StoredEvent = {
            let sql = format!("SELECT {SELECT_COLS} FROM sdk_event_journal WHERE storage_id = ?1");
            let mut stmt = tx.prepare(&sql).map_err(map_sqlite_err)?;
            let mut rows = stmt
                .query_map(params![request.storage_id.0 as i64], read_event)
                .map_err(map_sqlite_err)?;
            match rows.next() {
                Some(Ok(ev)) => ev,
                Some(Err(e)) => return Err(map_sqlite_err(e)),
                None => return Err(StorageError::event_not_found(request.storage_id)),
            }
        };

        if ev.lease_owner.as_deref() != Some(&request.owner.0) {
            return Err(StorageError::lease_mismatch(format!(
                "owner mismatch for {}: expected {:?}, got {:?}",
                request.storage_id, ev.lease_owner, request.owner
            )));
        }

        if request.reschedule {
            transition::validate_transition(ev.state, StoredEventState::Pending)?;
            tx.execute(
                concat!(
                    "UPDATE sdk_event_journal ",
                    "SET state = 'pending', ",
                    "lease_owner = NULL, ",
                    "lease_expires_at = NULL ",
                    "WHERE storage_id = ?1",
                ),
                params![request.storage_id.0 as i64],
            )
            .map_err(map_sqlite_err)?;
        } else {
            transition::validate_transition(ev.state, StoredEventState::DeadLetter)?;
            tx.execute(
                concat!(
                    "UPDATE sdk_event_journal ",
                    "SET state = 'dead_letter', ",
                    "dead_lettered_at = ?1, ",
                    "lease_owner = NULL, ",
                    "lease_expires_at = NULL ",
                    "WHERE storage_id = ?2",
                ),
                params![request.now_ms as i64, request.storage_id.0 as i64],
            )
            .map_err(map_sqlite_err)?;
        }

        tx.commit()
            .map_err(|e| StorageError::transaction_failure(format!("commit release: {e}")))?;

        Ok(())
    }

    fn recover_expired_claims(&self, now_ms: u64) -> Result<RecoveryReport, StorageError> {
        let conn = self.lock()?;
        let tx = conn
            .unchecked_transaction()
            .map_err(|e| StorageError::transaction_failure(format!("begin: {e}")))?;

        let claims_inspected: u64 = tx
            .query_row(
                "SELECT COUNT(*) FROM sdk_event_journal WHERE state = 'claimed'",
                [],
                |row| row.get(0),
            )
            .map_err(map_sqlite_err)?;

        let expired_ids: Vec<i64> = {
            let mut stmt = tx
                .prepare(concat!(
                    "SELECT storage_id FROM sdk_event_journal ",
                    "WHERE state = 'claimed' ",
                    "AND lease_expires_at IS NOT NULL ",
                    "AND lease_expires_at < ?1",
                ))
                .map_err(map_sqlite_err)?;
            let rows = stmt
                .query_map(params![now_ms as i64], |row| row.get::<_, i64>(0))
                .map_err(map_sqlite_err)?;
            rows.filter_map(Result::ok).collect()
        };

        let claims_recovered = expired_ids.len() as u64;

        if !expired_ids.is_empty() {
            let placeholders: String = expired_ids
                .iter()
                .enumerate()
                .map(|(i, _)| format!("?{}", i + 1))
                .collect::<Vec<_>>()
                .join(",");

            let sql = format!(
                concat!(
                    "UPDATE sdk_event_journal ",
                    "SET state = 'pending', ",
                    "lease_owner = NULL, ",
                    "lease_expires_at = NULL ",
                    "WHERE storage_id IN ({ph})",
                ),
                ph = &placeholders,
            );

            let param_values: Vec<Box<dyn rusqlite::types::ToSql>> = expired_ids
                .iter()
                .map(|id| Box::new(*id) as Box<dyn rusqlite::types::ToSql>)
                .collect();
            let param_refs: Vec<&dyn rusqlite::types::ToSql> =
                param_values.iter().map(|p| p.as_ref()).collect();

            tx.execute(&sql, param_refs.as_slice())
                .map_err(map_sqlite_err)?;
        }

        tx.commit()
            .map_err(|e| StorageError::transaction_failure(format!("commit recover: {e}")))?;

        Ok(RecoveryReport {
            claims_inspected,
            claims_recovered,
            claims_unchanged: claims_inspected.saturating_sub(claims_recovered),
            failures: 0,
        })
    }

    fn dead_letter(
        &self,
        storage_id: StorageEventId,
        error_code: &str,
        error_message: &str,
        now_ms: u64,
    ) -> Result<(), StorageError> {
        let conn = self.lock()?;
        let tx = conn
            .unchecked_transaction()
            .map_err(|e| StorageError::transaction_failure(format!("begin: {e}")))?;

        let ev: StoredEvent = {
            let sql = format!("SELECT {SELECT_COLS} FROM sdk_event_journal WHERE storage_id = ?1");
            let mut stmt = tx.prepare(&sql).map_err(map_sqlite_err)?;
            let mut rows = stmt
                .query_map(params![storage_id.0 as i64], read_event)
                .map_err(map_sqlite_err)?;
            match rows.next() {
                Some(Ok(ev)) => ev,
                Some(Err(e)) => return Err(map_sqlite_err(e)),
                None => return Err(StorageError::event_not_found(storage_id)),
            }
        };

        let from = ev.state;
        transition::validate_transition(from, StoredEventState::DeadLetter)?;

        tx.execute(
            concat!(
                "UPDATE sdk_event_journal ",
                "SET state = 'dead_letter', ",
                "dead_lettered_at = ?1, ",
                "last_error_code = ?2, ",
                "last_error_message = ?3, ",
                "lease_owner = NULL, ",
                "lease_expires_at = NULL ",
                "WHERE storage_id = ?4",
            ),
            params![
                now_ms as i64,
                error_code,
                error_message,
                storage_id.0 as i64,
            ],
        )
        .map_err(map_sqlite_err)?;

        tx.commit()
            .map_err(|e| StorageError::transaction_failure(format!("commit dead_letter: {e}")))?;

        Ok(())
    }

    fn discard(&self, storage_id: StorageEventId, now_ms: u64) -> Result<(), StorageError> {
        let conn = self.lock()?;
        let tx = conn
            .unchecked_transaction()
            .map_err(|e| StorageError::transaction_failure(format!("begin: {e}")))?;

        let ev: StoredEvent = {
            let sql = format!("SELECT {SELECT_COLS} FROM sdk_event_journal WHERE storage_id = ?1");
            let mut stmt = tx.prepare(&sql).map_err(map_sqlite_err)?;
            let mut rows = stmt
                .query_map(params![storage_id.0 as i64], read_event)
                .map_err(map_sqlite_err)?;
            match rows.next() {
                Some(Ok(ev)) => ev,
                Some(Err(e)) => return Err(map_sqlite_err(e)),
                None => return Err(StorageError::event_not_found(storage_id)),
            }
        };

        let from = ev.state;
        transition::validate_transition(from, StoredEventState::Discarded)?;

        tx.execute(
            concat!(
                "UPDATE sdk_event_journal ",
                "SET state = 'discarded', ",
                "discarded_at = ?1 ",
                "WHERE storage_id = ?2",
            ),
            params![now_ms as i64, storage_id.0 as i64],
        )
        .map_err(map_sqlite_err)?;

        tx.commit()
            .map_err(|e| StorageError::transaction_failure(format!("commit discard: {e}")))?;

        Ok(())
    }

    fn requeue_dead_letter(
        &self,
        storage_id: StorageEventId,
        reason: &str,
        _operator: &str,
        now_ms: u64,
    ) -> Result<(), StorageError> {
        if reason.is_empty() {
            return Err(StorageError::invalid_transition(
                "requeue reason must be non-empty",
            ));
        }

        let conn = self.lock()?;
        let tx = conn
            .unchecked_transaction()
            .map_err(|e| StorageError::transaction_failure(format!("begin: {e}")))?;

        let ev: StoredEvent = {
            let sql = format!("SELECT {SELECT_COLS} FROM sdk_event_journal WHERE storage_id = ?1");
            let mut stmt = tx.prepare(&sql).map_err(map_sqlite_err)?;
            let mut rows = stmt
                .query_map(params![storage_id.0 as i64], read_event)
                .map_err(map_sqlite_err)?;
            match rows.next() {
                Some(Ok(ev)) => ev,
                Some(Err(e)) => return Err(map_sqlite_err(e)),
                None => return Err(StorageError::event_not_found(storage_id)),
            }
        };

        transition::validate_transition(ev.state, StoredEventState::Pending)?;

        tx.execute(
            concat!(
                "UPDATE sdk_event_journal ",
                "SET state = 'pending', ",
                "persisted_at = ?1, ",
                "dead_lettered_at = NULL, ",
                "lease_owner = NULL, ",
                "lease_expires_at = NULL ",
                "WHERE storage_id = ?2",
            ),
            params![now_ms as i64, storage_id.0 as i64],
        )
        .map_err(map_sqlite_err)?;

        tx.commit()
            .map_err(|e| StorageError::transaction_failure(format!("commit requeue: {e}")))?;

        Ok(())
    }

    fn get_event(&self, storage_id: StorageEventId) -> Result<Option<StoredEvent>, StorageError> {
        let conn = self.lock()?;
        let sql = format!("SELECT {SELECT_COLS} FROM sdk_event_journal WHERE storage_id = ?1");
        let mut stmt = conn.prepare(&sql).map_err(map_sqlite_err)?;
        let mut rows = stmt
            .query_map(params![storage_id.0 as i64], read_event)
            .map_err(map_sqlite_err)?;

        match rows.next() {
            Some(Ok(ev)) => Ok(Some(ev)),
            Some(Err(e)) => Err(map_sqlite_err(e)),
            None => Ok(None),
        }
    }

    fn get_event_by_message_id(
        &self,
        message_id: &str,
    ) -> Result<Option<StoredEvent>, StorageError> {
        let conn = self.lock()?;
        let sql = format!("SELECT {SELECT_COLS} FROM sdk_event_journal WHERE message_id = ?1");
        let mut stmt = conn.prepare(&sql).map_err(map_sqlite_err)?;
        let mut rows = stmt
            .query_map(params![message_id], read_event)
            .map_err(map_sqlite_err)?;

        match rows.next() {
            Some(Ok(ev)) => Ok(Some(ev)),
            Some(Err(e)) => Err(map_sqlite_err(e)),
            None => Ok(None),
        }
    }

    fn run_retention(
        &self,
        now_ms: u64,
        max_age_ms: Option<u64>,
        max_count: Option<u64>,
    ) -> Result<RetentionReport, StorageError> {
        let conn = self.lock()?;
        let tx = conn
            .unchecked_transaction()
            .map_err(|e| StorageError::transaction_failure(format!("begin: {e}")))?;

        let mut sql = String::from(concat!(
            "SELECT storage_id, state FROM sdk_event_journal ",
            "WHERE state IN ('discarded', 'dead_letter')",
        ));
        let mut bind_values: Vec<Box<dyn rusqlite::types::ToSql>> = Vec::new();

        if let Some(max_age) = max_age_ms {
            let cutoff = now_ms.saturating_sub(max_age);
            bind_values.push(Box::new(cutoff as i64));
            sql.push_str(&format!(" AND persisted_at <= ?{}", bind_values.len()));
        }

        sql.push_str(" ORDER BY persisted_at ASC");

        if let Some(max) = max_count {
            bind_values.push(Box::new(max as i64));
            sql.push_str(&format!(" LIMIT ?{}", bind_values.len()));
        }

        let param_refs: Vec<&dyn rusqlite::types::ToSql> =
            bind_values.iter().map(|p| p.as_ref()).collect();

        let ids: Vec<(i64, String)> = {
            let mut stmt = tx.prepare(&sql).map_err(map_sqlite_err)?;
            let rows = stmt
                .query_map(param_refs.as_slice(), |row| {
                    Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
                })
                .map_err(map_sqlite_err)?;
            rows.filter_map(Result::ok).collect()
        };

        if ids.is_empty() {
            drop(tx);
            return Ok(RetentionReport {
                acknowledged_removed: 0,
                rejected_removed: 0,
                dead_letter_removed: 0,
                discarded_removed: 0,
                total_removed: 0,
            });
        }

        let del_placeholders: String = ids
            .iter()
            .enumerate()
            .map(|(i, _)| format!("?{}", i + 1))
            .collect::<Vec<_>>()
            .join(",");

        let del_sql = format!(
            "DELETE FROM sdk_event_journal WHERE storage_id IN ({ph})",
            ph = &del_placeholders,
        );

        let del_params: Vec<Box<dyn rusqlite::types::ToSql>> = ids
            .iter()
            .map(|(id, _)| Box::new(*id) as Box<dyn rusqlite::types::ToSql>)
            .collect();
        let del_refs: Vec<&dyn rusqlite::types::ToSql> =
            del_params.iter().map(|p| p.as_ref()).collect();

        tx.execute(&del_sql, del_refs.as_slice())
            .map_err(map_sqlite_err)?;

        tx.commit()
            .map_err(|e| StorageError::transaction_failure(format!("commit retention: {e}")))?;

        let mut report = RetentionReport {
            acknowledged_removed: 0,
            rejected_removed: 0,
            dead_letter_removed: 0,
            discarded_removed: 0,
            total_removed: 0,
        };
        for (_, state_str) in &ids {
            match state_str.as_str() {
                "acknowledged" => report.acknowledged_removed += 1,
                "rejected" => report.rejected_removed += 1,
                "dead_letter" => report.dead_letter_removed += 1,
                "discarded" => report.discarded_removed += 1,
                _ => {}
            }
        }
        report.total_removed = ids.len() as u64;

        Ok(report)
    }

    fn compact(&self, now_ms: u64, dry_run: bool) -> Result<CompactionReport, StorageError> {
        let conn = self.lock()?;
        let bytes_before = Self::total_envelope_bytes(&conn)?;

        let retention = if dry_run {
            let mut eligible_sql = String::from(concat!(
                "SELECT state, COUNT(*) FROM sdk_event_journal ",
                "WHERE state IN ('discarded', 'dead_letter')",
            ));
            let mut bind_values: Vec<Box<dyn rusqlite::types::ToSql>> = Vec::new();

            if let Some(days) = self.config.dead_letter_retention_days {
                let max_age_ms = u64::from(days) * 86_400_000;
                let cutoff = now_ms.saturating_sub(max_age_ms);
                bind_values.push(Box::new(cutoff as i64));
                eligible_sql.push_str(&format!(" AND persisted_at <= ?{}", bind_values.len()));
            }

            eligible_sql.push_str(" GROUP BY state");

            let param_refs: Vec<&dyn rusqlite::types::ToSql> =
                bind_values.iter().map(|p| p.as_ref()).collect();

            let mut stmt = conn.prepare(&eligible_sql).map_err(map_sqlite_err)?;

            let mut ack = 0u64;
            let mut rej = 0u64;
            let mut dl = 0u64;
            let mut disc = 0u64;

            let rows = stmt
                .query_map(param_refs.as_slice(), |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)? as u64))
                })
                .map_err(map_sqlite_err)?;

            for row in rows {
                let (state_str, count) = row.map_err(map_sqlite_err)?;
                match state_str.as_str() {
                    "acknowledged" => ack = count,
                    "rejected" => rej = count,
                    "dead_letter" => dl = count,
                    "discarded" => disc = count,
                    _ => {}
                }
            }

            RetentionReport {
                acknowledged_removed: ack,
                rejected_removed: rej,
                dead_letter_removed: dl,
                discarded_removed: disc,
                total_removed: ack + rej + dl + disc,
            }
        } else {
            drop(conn);
            self.run_retention(now_ms, None, None)?
        };

        let bytes_after = if dry_run {
            bytes_before
        } else {
            let conn = self.lock()?;
            Self::total_envelope_bytes(&conn)?
        };

        Ok(CompactionReport {
            retention,
            database_bytes_before: Some(bytes_before),
            database_bytes_after: Some(bytes_after),
        })
    }

    fn health(&self) -> Result<StorageHealth, StorageError> {
        let conn = self.lock()?;
        let now = self.clock.now_ms();
        let counts = Self::count_by_state_inner(&conn)?;
        let oldest = self.oldest_pending_age_ms(&conn, now)?;
        let expired = self.expired_claims_count(&conn, now)?;
        let corruption = self.corruption_count.load(Ordering::Relaxed);
        let total_bytes = Self::total_envelope_bytes(&conn)?;
        let schema_version = self.check_schema_version(&conn)?;

        let quota = self.quota_status_inner(&conn)?;

        let status = if corruption > 0 {
            StorageHealthStatus::Corrupted
        } else if quota.quota_pressure {
            StorageHealthStatus::QuotaPressure
        } else {
            StorageHealthStatus::Healthy
        };

        Ok(StorageHealth {
            status,
            backend: StorageBackendKind::Sqlite,
            schema_version,
            writable: true,
            pending_events: counts.pending,
            claimed_events: counts.claimed,
            acknowledged_events: counts.acknowledged,
            rejected_events: counts.rejected,
            dead_letter_events: counts.dead_letter,
            discarded_events: counts.discarded,
            database_bytes: Some(total_bytes),
            quota_bytes: self.config.max_database_bytes,
            oldest_pending_age_ms: oldest,
            expired_claims: expired,
            corruption_count: corruption,
        })
    }

    fn diagnostics(&self) -> Result<StorageDiagnostics, StorageError> {
        let conn = self.lock()?;
        let now = self.clock.now_ms();
        let counts = Self::count_by_state_inner(&conn)?;
        let oldest = self.oldest_pending_age_ms(&conn, now)?;
        let expired = self.expired_claims_count(&conn, now)?;
        let corruption = self.corruption_count.load(Ordering::Relaxed);
        let total_bytes = Self::total_envelope_bytes(&conn)?;
        let schema_version = self.check_schema_version(&conn)?;

        let quota = self.quota_status_inner(&conn)?;

        Ok(StorageDiagnostics {
            backend: StorageBackendKind::Sqlite,
            schema_version,
            migration_status: "applied".into(),
            event_state_counts: counts,
            quota,
            oldest_pending_age_ms: oldest,
            expired_claims: expired,
            corruption_count: corruption,
            database_bytes: Some(total_bytes),
        })
    }

    fn quota_status(&self) -> Result<QuotaStatus, StorageError> {
        let conn = self.lock()?;
        self.quota_status_inner(&conn)
    }

    fn close(&self) -> Result<(), StorageError> {
        self.checkpoint_wal()
    }
}

// ── tests ──────────────────────────────────────────────────────────────────

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;
    use crate::journal::ManualStorageClock;
    use tempfile::NamedTempFile;

    fn make_config() -> StorageConfig {
        StorageConfig::default()
    }

    fn make_journal(clock: Arc<dyn StorageClock>) -> SqliteEventJournal {
        SqliteEventJournal::open_memory(make_config(), clock)
            .expect("failed to open in-memory journal")
    }

    fn sample_envelope() -> Vec<u8> {
        br#"{"type":"test","data":"hello"}"#.to_vec()
    }

    fn append_sample(journal: &SqliteEventJournal, msg_id: &str, ts: u64) -> StoredEvent {
        journal
            .append(
                msg_id,
                &sample_envelope(),
                "cfp",
                "efp",
                None,
                None,
                None,
                None,
                ts,
            )
            .unwrap()
    }

    // ── open / migrate ─────────────────────────────────────────────────

    #[test]
    fn open_and_migrate_empty_database() {
        let tmp = NamedTempFile::new().unwrap();
        let path = tmp.path().to_str().unwrap();
        let clock: Arc<dyn StorageClock> = Arc::new(ManualStorageClock::new(1_000_000));
        let journal = SqliteEventJournal::open(path, make_config(), clock).unwrap();
        let version = journal.schema_version().unwrap();
        assert_eq!(version, SCHEMA_VERSION);
    }

    #[test]
    fn open_in_memory() {
        let clock: Arc<dyn StorageClock> = Arc::new(ManualStorageClock::new(1_000_000));
        let journal = make_journal(clock);
        let version = journal.schema_version().unwrap();
        assert_eq!(version, SCHEMA_VERSION);
    }

    // ── append / retrieve ──────────────────────────────────────────────

    #[test]
    fn append_and_retrieve() {
        let clock: Arc<dyn StorageClock> = Arc::new(ManualStorageClock::new(1_000_000));
        let journal = make_journal(clock);

        let ev = append_sample(&journal, "msg-1", 1_000_000);
        assert_eq!(ev.storage_id, StorageEventId(1));
        assert_eq!(ev.message_id, "msg-1");
        assert_eq!(ev.state, StoredEventState::Pending);
        assert_eq!(ev.canonical_envelope, sample_envelope());
        assert_eq!(ev.created_at, 1_000_000);

        let retrieved = journal.get_event(ev.storage_id).unwrap().unwrap();
        assert_eq!(retrieved.message_id, "msg-1");

        let by_msg = journal.get_event_by_message_id("msg-1").unwrap().unwrap();
        assert_eq!(by_msg.storage_id, ev.storage_id);
    }

    // ── duplicates ─────────────────────────────────────────────────────

    #[test]
    fn duplicate_message_id_detection() {
        let clock: Arc<dyn StorageClock> = Arc::new(ManualStorageClock::new(1_000_000));
        let journal = make_journal(clock);

        append_sample(&journal, "dup", 1_000_000);
        let err = journal
            .append(
                "dup",
                &sample_envelope(),
                "cfp",
                "efp",
                None,
                None,
                None,
                None,
                1_000_001,
            )
            .unwrap_err();
        assert_eq!(err.code(), "MBX-STORAGE-008");
    }

    // ── state transitions ──────────────────────────────────────────────

    #[test]
    fn state_transition_enforcement() {
        let clock: Arc<dyn StorageClock> = Arc::new(ManualStorageClock::new(1_000_000));
        let journal = make_journal(clock);

        let ev = append_sample(&journal, "inv", 1_000_000);

        // Pending -> Acknowledged is invalid
        let err = journal
            .acknowledge(AcknowledgeRequest {
                storage_id: ev.storage_id,
                owner: LeaseOwnerId("w".into()),
                now_ms: 1_000_000,
            })
            .unwrap_err();
        // Pending event is unclaimed — acknowledge returns lease mismatch first
        assert_eq!(err.code(), "MBX-STORAGE-014");
    }

    #[test]
    fn discard_terminal_state_rejected() {
        let clock: Arc<dyn StorageClock> = Arc::new(ManualStorageClock::new(1_000_000));
        let journal = make_journal(clock);

        let ev = append_sample(&journal, "disc-term", 1_000_000);
        journal.discard(ev.storage_id, 1_000_010).unwrap();

        let err = journal.discard(ev.storage_id, 1_000_020).unwrap_err();
        assert_eq!(err.code(), "MBX-STORAGE-009");
    }

    #[test]
    fn event_not_found() {
        let clock: Arc<dyn StorageClock> = Arc::new(ManualStorageClock::new(1_000_000));
        let journal = make_journal(clock);

        let err = journal
            .acknowledge(AcknowledgeRequest {
                storage_id: StorageEventId(999),
                owner: LeaseOwnerId("w".into()),
                now_ms: 1_000_000,
            })
            .unwrap_err();
        assert_eq!(err.code(), "MBX-STORAGE-016");
    }

    // ── claim ──────────────────────────────────────────────────────────

    #[test]
    fn claim_with_lease() {
        let clock: Arc<dyn StorageClock> = Arc::new(ManualStorageClock::new(1_000_000));
        let journal = make_journal(clock);

        append_sample(&journal, "c1", 1_000_000);
        append_sample(&journal, "c2", 1_000_001);

        let claim = journal
            .claim_pending(ClaimRequest {
                owner: LeaseOwnerId("worker-1".into()),
                maximum_events: 10,
                maximum_bytes: 1024 * 1024,
                lease_duration_secs: 300,
                now_ms: 1_000_000,
            })
            .unwrap();
        assert_eq!(claim.events_claimed, 2);
        assert_eq!(claim.events[0].state, StoredEventState::Claimed);
        assert_eq!(claim.events[0].lease_owner.as_deref(), Some("worker-1"));
        assert_eq!(claim.events[0].attempt_count, 1);
        assert_eq!(claim.events[0].lease_expires_at, Some(1_300_000));

        // No more pending events.
        let claim2 = journal
            .claim_pending(ClaimRequest {
                owner: LeaseOwnerId("worker-2".into()),
                maximum_events: 10,
                maximum_bytes: 1024 * 1024,
                lease_duration_secs: 300,
                now_ms: 1_000_000,
            })
            .unwrap();
        assert_eq!(claim2.events_claimed, 0);
    }

    #[test]
    fn claim_respects_next_attempt_at() {
        let clock: Arc<dyn StorageClock> = Arc::new(ManualStorageClock::new(1_000_000));
        let journal = make_journal(clock);

        let ev = append_sample(&journal, "delayed", 1_000_000);

        // Manually set next_attempt_at in the future.
        {
            let conn = journal.lock().unwrap();
            conn.execute(
                "UPDATE sdk_event_journal SET next_attempt_at = ?1 WHERE storage_id = ?2",
                params![2_000_000_i64, ev.storage_id.0 as i64],
            )
            .unwrap();
        }

        // Claim at now should not pick it up.
        let claim = journal
            .claim_pending(ClaimRequest {
                owner: LeaseOwnerId("w".into()),
                maximum_events: 10,
                maximum_bytes: 1024 * 1024,
                lease_duration_secs: 300,
                now_ms: 1_500_000,
            })
            .unwrap();
        assert_eq!(claim.events_claimed, 0);

        // Claim at next_attempt_at should pick it up.
        let claim = journal
            .claim_pending(ClaimRequest {
                owner: LeaseOwnerId("w".into()),
                maximum_events: 10,
                maximum_bytes: 1024 * 1024,
                lease_duration_secs: 300,
                now_ms: 2_000_000,
            })
            .unwrap();
        assert_eq!(claim.events_claimed, 1);
    }

    #[test]
    fn claim_event_and_byte_limits() {
        let clock: Arc<dyn StorageClock> = Arc::new(ManualStorageClock::new(1_000_000));
        let journal = make_journal(clock);

        append_sample(&journal, "e1", 1_000_000);
        append_sample(&journal, "e2", 1_000_000);
        append_sample(&journal, "e3", 1_000_000);

        let claim = journal
            .claim_pending(ClaimRequest {
                owner: LeaseOwnerId("w".into()),
                maximum_events: 2,
                maximum_bytes: 1024 * 1024,
                lease_duration_secs: 300,
                now_ms: 1_000_000,
            })
            .unwrap();
        assert_eq!(claim.events_claimed, 2);
    }

    #[test]
    fn acknowledge_and_reject_lifecycle() {
        let clock: Arc<dyn StorageClock> = Arc::new(ManualStorageClock::new(1_000_000));
        let journal = make_journal(clock);

        let ev = append_sample(&journal, "lifecycle", 1_000_000);

        journal
            .claim_pending(ClaimRequest {
                owner: LeaseOwnerId("w".into()),
                maximum_events: 10,
                maximum_bytes: 1024 * 1024,
                lease_duration_secs: 300,
                now_ms: 1_000_000,
            })
            .unwrap();

        journal
            .acknowledge(AcknowledgeRequest {
                storage_id: ev.storage_id,
                owner: LeaseOwnerId("w".into()),
                now_ms: 1_000_100,
            })
            .unwrap();

        let ev = journal.get_event(ev.storage_id).unwrap().unwrap();
        assert_eq!(ev.state, StoredEventState::Acknowledged);
        assert_eq!(ev.acknowledged_at, Some(1_000_100));
        assert!(ev.lease_owner.is_none());
    }

    #[test]
    fn reject_with_error() {
        let clock: Arc<dyn StorageClock> = Arc::new(ManualStorageClock::new(1_000_000));
        let journal = make_journal(clock);

        let ev = append_sample(&journal, "rej", 1_000_000);

        journal
            .claim_pending(ClaimRequest {
                owner: LeaseOwnerId("w".into()),
                maximum_events: 10,
                maximum_bytes: 1024 * 1024,
                lease_duration_secs: 300,
                now_ms: 1_000_000,
            })
            .unwrap();

        journal
            .reject(RejectRequest {
                storage_id: ev.storage_id,
                owner: Some(LeaseOwnerId("w".into())),
                error_code: "ERR-1".into(),
                error_message: "bad data".into(),
                now_ms: 1_000_100,
            })
            .unwrap();

        let ev = journal.get_event(ev.storage_id).unwrap().unwrap();
        assert_eq!(ev.state, StoredEventState::Rejected);
        assert_eq!(ev.last_error_code.as_deref(), Some("ERR-1"));
        assert_eq!(ev.last_error_message.as_deref(), Some("bad data"));
        assert!(ev.lease_owner.is_none());
    }

    #[test]
    fn lease_ownership_mismatch() {
        let clock: Arc<dyn StorageClock> = Arc::new(ManualStorageClock::new(1_000_000));
        let journal = make_journal(clock);

        let ev = append_sample(&journal, "own", 1_000_000);

        journal
            .claim_pending(ClaimRequest {
                owner: LeaseOwnerId("w1".into()),
                maximum_events: 10,
                maximum_bytes: 1024 * 1024,
                lease_duration_secs: 300,
                now_ms: 1_000_000,
            })
            .unwrap();

        let err = journal
            .acknowledge(AcknowledgeRequest {
                storage_id: ev.storage_id,
                owner: LeaseOwnerId("w2".into()),
                now_ms: 1_000_100,
            })
            .unwrap_err();
        assert_eq!(err.code(), "MBX-STORAGE-014");
    }

    #[test]
    fn release_claim_reschedule() {
        let clock: Arc<dyn StorageClock> = Arc::new(ManualStorageClock::new(1_000_000));
        let journal = make_journal(clock);

        let ev = append_sample(&journal, "rel", 1_000_000);

        journal
            .claim_pending(ClaimRequest {
                owner: LeaseOwnerId("w".into()),
                maximum_events: 10,
                maximum_bytes: 1024 * 1024,
                lease_duration_secs: 300,
                now_ms: 1_000_000,
            })
            .unwrap();

        journal
            .release_claim(ReleaseClaimRequest {
                storage_id: ev.storage_id,
                owner: LeaseOwnerId("w".into()),
                reschedule: true,
                now_ms: 1_000_000,
            })
            .unwrap();

        let ev = journal.get_event(ev.storage_id).unwrap().unwrap();
        assert_eq!(ev.state, StoredEventState::Pending);
        assert!(ev.lease_owner.is_none());
    }

    #[test]
    fn dead_letter_operations() {
        let clock: Arc<dyn StorageClock> = Arc::new(ManualStorageClock::new(1_000_000));
        let journal = make_journal(clock);

        let ev = append_sample(&journal, "dl", 1_000_000);

        journal
            .dead_letter(ev.storage_id, "CODE", "msg", 1_000_100)
            .unwrap();

        let ev = journal.get_event(ev.storage_id).unwrap().unwrap();
        assert_eq!(ev.state, StoredEventState::DeadLetter);
        assert_eq!(ev.dead_lettered_at, Some(1_000_100));
    }

    #[test]
    fn requeue_dead_letter() {
        let clock: Arc<dyn StorageClock> = Arc::new(ManualStorageClock::new(1_000_000));
        let journal = make_journal(clock);

        let ev = append_sample(&journal, "rq", 1_000_000);
        journal
            .dead_letter(ev.storage_id, "CODE", "msg", 1_000_050)
            .unwrap();

        journal
            .requeue_dead_letter(ev.storage_id, "operator decision", "admin", 1_000_100)
            .unwrap();

        let ev = journal.get_event(ev.storage_id).unwrap().unwrap();
        assert_eq!(ev.state, StoredEventState::Pending);
    }

    #[test]
    fn requeue_empty_reason_rejected() {
        let clock: Arc<dyn StorageClock> = Arc::new(ManualStorageClock::new(1_000_000));
        let journal = make_journal(clock);

        let ev = append_sample(&journal, "rq-er", 1_000_000);
        journal
            .dead_letter(ev.storage_id, "CODE", "msg", 1_000_050)
            .unwrap();

        let err = journal
            .requeue_dead_letter(ev.storage_id, "", "admin", 1_000_100)
            .unwrap_err();
        assert_eq!(err.code(), "MBX-STORAGE-009");
    }

    // ── recover expired claims ─────────────────────────────────────────

    #[test]
    fn recover_expired_claims() {
        let clock: Arc<dyn StorageClock> = Arc::new(ManualStorageClock::new(1_000_000));
        let journal = make_journal(clock);

        append_sample(&journal, "exp", 1_000_000);

        journal
            .claim_pending(ClaimRequest {
                owner: LeaseOwnerId("w".into()),
                maximum_events: 10,
                maximum_bytes: 1024 * 1024,
                lease_duration_secs: 1,
                now_ms: 1_000_000,
            })
            .unwrap();

        let report = journal.recover_expired_claims(1_002_001).unwrap();
        assert_eq!(report.claims_recovered, 1);

        let ev = journal.get_event(StorageEventId(1)).unwrap().unwrap();
        assert_eq!(ev.state, StoredEventState::Pending);
        assert!(ev.lease_owner.is_none());
    }

    #[test]
    fn recover_idempotent() {
        let clock: Arc<dyn StorageClock> = Arc::new(ManualStorageClock::new(1_000_000));
        let journal = make_journal(clock);

        let _ = append_sample(&journal, "idem", 1_000_000);

        let report = journal.recover_expired_claims(1_000_000).unwrap();
        assert_eq!(report.claims_recovered, 0);
        assert_eq!(report.claims_unchanged, 0);
    }

    // ── crash recovery ─────────────────────────────────────────────────

    #[test]
    fn crash_recovery_simulation() {
        let tmp = NamedTempFile::new().unwrap();
        let path = tmp.path().to_str().unwrap().to_owned();
        let config = make_config();

        // Phase 1: Create journal, append events, claim them.
        {
            let clock = Arc::new(ManualStorageClock::new(1_000_000));
            let journal = SqliteEventJournal::open(
                &path,
                config.clone(),
                Arc::clone(&clock) as Arc<dyn StorageClock>,
            )
            .unwrap();
            append_sample(&journal, "cr-1", 1_000_000);
            append_sample(&journal, "cr-2", 1_000_001);
            let claim = journal
                .claim_pending(ClaimRequest {
                    owner: LeaseOwnerId("w".into()),
                    maximum_events: 10,
                    maximum_bytes: 1024 * 1024,
                    lease_duration_secs: 1,
                    now_ms: 1_000_000,
                })
                .unwrap();
            assert_eq!(claim.events_claimed, 2);
            journal.checkpoint_wal().unwrap();
        }

        // Phase 2: Reopen, advance clock past lease, recover.
        {
            let clock = Arc::new(ManualStorageClock::new(1_000_000));
            let journal = SqliteEventJournal::open(
                &path,
                config.clone(),
                Arc::clone(&clock) as Arc<dyn StorageClock>,
            )
            .unwrap();

            // Events should still be claimed.
            let counts = journal.quota_status().unwrap();
            assert_eq!(counts.claimed_events, 2);

            // Advance clock past lease expiry.
            clock.advance(1_001);

            let report = journal.recover_expired_claims(1_001_001).unwrap();
            assert_eq!(report.claims_recovered, 2);

            let counts = journal.quota_status().unwrap();
            assert_eq!(counts.pending_events, 2);
            assert_eq!(counts.claimed_events, 0);
        }
    }

    // ── schema version ─────────────────────────────────────────────────

    #[test]
    fn schema_version_check() {
        let clock: Arc<dyn StorageClock> = Arc::new(ManualStorageClock::new(1_000_000));
        let journal = make_journal(clock);
        assert_eq!(journal.schema_version().unwrap(), 1);
    }

    // ── integrity check ────────────────────────────────────────────────

    #[test]
    fn integrity_check() {
        let clock: Arc<dyn StorageClock> = Arc::new(ManualStorageClock::new(1_000_000));
        let journal = make_journal(clock);

        append_sample(&journal, "ic1", 1_000_000);
        append_sample(&journal, "ic2", 1_000_001);

        let report = journal.verify_integrity().unwrap();
        assert!(report.integrity_ok);
        assert_eq!(report.total_events, 2);
        assert_eq!(report.pending_events, 2);
        assert_eq!(report.corruption_count, 0);
        assert_eq!(report.schema_version, 1);
    }

    // ── WAL checkpoint ─────────────────────────────────────────────────

    #[test]
    fn wal_checkpoint() {
        let clock: Arc<dyn StorageClock> = Arc::new(ManualStorageClock::new(1_000_000));
        let journal = make_journal(clock);

        append_sample(&journal, "wal", 1_000_000);
        journal.checkpoint_wal().unwrap();

        // Verify journal still works after checkpoint.
        let ev = journal.get_event(StorageEventId(1)).unwrap();
        assert!(ev.is_some());
    }

    // ── retention / compact ────────────────────────────────────────────

    #[test]
    fn retention_removes_eligible_events() {
        let clock: Arc<dyn StorageClock> = Arc::new(ManualStorageClock::new(1_000_000));
        let journal = make_journal(clock);

        let ev1 = append_sample(&journal, "ret1", 1_000_000);
        let ev2 = append_sample(&journal, "ret2", 1_000_000);

        journal
            .dead_letter(ev1.storage_id, "C", "M", 1_000_010)
            .unwrap();
        journal.discard(ev2.storage_id, 1_000_010).unwrap();

        let report = journal
            .run_retention(2_000_000, Some(1_000_000), None)
            .unwrap();
        assert_eq!(report.total_removed, 2);
        assert_eq!(report.dead_letter_removed, 1);
        assert_eq!(report.discarded_removed, 1);

        assert!(journal.get_event(ev1.storage_id).unwrap().is_none());
        assert!(journal.get_event(ev2.storage_id).unwrap().is_none());
    }

    #[test]
    fn compact_dry_run() {
        let config = StorageConfig {
            dead_letter_retention_days: None,
            ..StorageConfig::default()
        };
        let clock: Arc<dyn StorageClock> = Arc::new(ManualStorageClock::new(1_000_000));
        let journal = SqliteEventJournal::open_memory(config, clock).unwrap();

        let ev = append_sample(&journal, "comp", 1_000_000);
        journal.discard(ev.storage_id, 1_000_010).unwrap();

        let report = journal.compact(2_000_000, true).unwrap();
        assert!(report.retention.total_removed > 0);
        assert!(journal.get_event(ev.storage_id).unwrap().is_some());
    }

    #[test]
    fn compact_non_dry_run() {
        let config = StorageConfig {
            dead_letter_retention_days: None,
            ..StorageConfig::default()
        };
        let clock: Arc<dyn StorageClock> = Arc::new(ManualStorageClock::new(1_000_000));
        let journal = SqliteEventJournal::open_memory(config, clock).unwrap();

        let ev = append_sample(&journal, "comp2", 1_000_000);
        journal.discard(ev.storage_id, 1_000_010).unwrap();

        let report = journal.compact(2_000_000, false).unwrap();
        assert!(report.retention.total_removed > 0);
        assert!(journal.get_event(ev.storage_id).unwrap().is_none());
    }

    // ── health / diagnostics / quota ───────────────────────────────────

    #[test]
    fn health() {
        let clock: Arc<dyn StorageClock> = Arc::new(ManualStorageClock::new(1_000_000));
        let journal = make_journal(clock);

        append_sample(&journal, "h1", 1_000_000);

        let h = journal.health().unwrap();
        assert_eq!(h.status, StorageHealthStatus::Healthy);
        assert_eq!(h.pending_events, 1);
        assert_eq!(h.backend, StorageBackendKind::Sqlite);
        assert!(h.writable);
    }

    #[test]
    fn health_quota_pressure() {
        let mut config = make_config();
        config.max_pending_events = Some(1);
        let clock: Arc<dyn StorageClock> = Arc::new(ManualStorageClock::new(1_000_000));
        let journal = SqliteEventJournal::open_memory(config, clock).unwrap();

        append_sample(&journal, "qp", 1_000_000);

        let h = journal.health().unwrap();
        assert_eq!(h.status, StorageHealthStatus::QuotaPressure);
    }

    #[test]
    fn diagnostics() {
        let clock: Arc<dyn StorageClock> = Arc::new(ManualStorageClock::new(1_000_000));
        let journal = make_journal(clock);

        append_sample(&journal, "d1", 1_000_000);

        let d = journal.diagnostics().unwrap();
        assert_eq!(d.event_state_counts.pending, 1);
        assert_eq!(d.backend, StorageBackendKind::Sqlite);
        assert_eq!(d.migration_status, "applied");
    }

    #[test]
    fn quota_status() {
        let clock: Arc<dyn StorageClock> = Arc::new(ManualStorageClock::new(1_000_000));
        let journal = make_journal(clock);

        append_sample(&journal, "q1", 1_000_000);

        let q = journal.quota_status().unwrap();
        assert_eq!(q.pending_events, 1);
        assert!(!q.quota_pressure);
    }

    // ── close ──────────────────────────────────────────────────────────

    #[test]
    fn close_checkpoints_wal() {
        let clock: Arc<dyn StorageClock> = Arc::new(ManualStorageClock::new(1_000_000));
        let journal = make_journal(clock);

        append_sample(&journal, "cl", 1_000_000);
        journal.close().unwrap();
    }

    // ── batch append ───────────────────────────────────────────────────

    #[test]
    fn append_batch_atomicity() {
        let clock: Arc<dyn StorageClock> = Arc::new(ManualStorageClock::new(1_000_000));
        let journal = make_journal(clock);

        let batch = vec![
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

        let results = journal.append_batch(batch, 1_000_000).unwrap();
        assert_eq!(results.len(), 2);
        assert_eq!(results[0].message_id, "b-1");
        assert_eq!(results[1].message_id, "b-2");
    }

    #[test]
    fn batch_rejects_duplicate_in_existing() {
        let clock: Arc<dyn StorageClock> = Arc::new(ManualStorageClock::new(1_000_000));
        let journal = make_journal(clock);

        append_sample(&journal, "existing", 1_000_000);

        let batch = vec![AppendRequest {
            message_id: "existing".into(),
            canonical_envelope: sample_envelope(),
            content_fingerprint: "cfp".into(),
            envelope_fingerprint: "efp".into(),
            session_id: None,
            game_id: None,
            sequence_number: None,
            sequence_scope: None,
        }];

        let err = journal.append_batch(batch, 1_000_001).unwrap_err();
        assert_eq!(err.code(), "MBX-STORAGE-008");
    }

    #[test]
    fn batch_too_large() {
        let mut config = make_config();
        config.max_batch_bytes = Some(5);
        let clock: Arc<dyn StorageClock> = Arc::new(ManualStorageClock::new(1_000_000));
        let journal = SqliteEventJournal::open_memory(config, clock).unwrap();

        let batch = vec![AppendRequest {
            message_id: "bt-1".into(),
            canonical_envelope: sample_envelope(),
            content_fingerprint: "cfp".into(),
            envelope_fingerprint: "efp".into(),
            session_id: None,
            game_id: None,
            sequence_number: None,
            sequence_scope: None,
        }];

        let err = journal.append_batch(batch, 1_000_000).unwrap_err();
        assert_eq!(err.code(), "MBX-STORAGE-012");
    }
}
