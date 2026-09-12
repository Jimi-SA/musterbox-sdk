# Storage API Guide

## Overview

The `musterbox-storage` crate provides the durable local event journal used by
the outbound pipeline. Events are persisted with pre-serialized canonical
envelopes, then claimed for delivery, acknowledged or rejected by the
transport, and retained/compacted per policy.

Two backends implement the same `EventJournal` trait:

- `MemoryEventJournal` — deterministic in-memory journal (tests, headless)
- `SqliteEventJournal` — durable SQLite-backed journal (production)

> The storage types are **not** re-exported from `musterbox_sdk`. Import them
> from `musterbox_storage`. There is no `musterbox_sdk::storage` module and no
> `MemoryJournal`/`SqliteJournal`/`EventKind`/`RetentionPolicy` type.

## Core Types

```rust
use std::sync::Arc;
use musterbox_storage::{
    EventJournal, MemoryEventJournal, SqliteEventJournal,
    StorageConfig, StorageBackendKind, StorageError,
    StorageEventId, StoredEvent, StorageHealth,
    AppendRequest, ClaimRequest, AcknowledgeRequest, RejectRequest,
    ReleaseClaimRequest, ClaimedBatch, RetentionReport, CompactionReport,
    RecoveryReport, QuotaStatus, StorageDiagnostics,
    StorageClock, SystemClock, ManualStorageClock, ExplicitPathProvider,
};
```

## The `EventJournal` Trait

```rust
pub trait EventJournal: Send + Sync {
    fn append(
        &self, message_id: &str, canonical_envelope: &[u8],
        content_fingerprint: &str, envelope_fingerprint: &str,
        session_id: Option<&str>, game_id: Option<&str>,
        sequence_number: Option<u64>, sequence_scope: Option<&str>,
        now_ms: u64,
    ) -> Result<StoredEvent, StorageError>;

    fn append_batch(&self, batch: Vec<AppendRequest>, now_ms: u64)
        -> Result<Vec<StoredEvent>, StorageError>;

    fn claim_pending(&self, request: ClaimRequest) -> Result<ClaimedBatch, StorageError>;
    fn acknowledge(&self, request: AcknowledgeRequest) -> Result<(), StorageError>;
    fn reject(&self, request: RejectRequest) -> Result<(), StorageError>;
    fn release_claim(&self, request: ReleaseClaimRequest) -> Result<(), StorageError>;
    fn recover_expired_claims(&self, now_ms: u64) -> Result<RecoveryReport, StorageError>;
    fn dead_letter(&self, storage_id: StorageEventId, error_code: &str,
                    error_message: &str, now_ms: u64) -> Result<(), StorageError>;
    fn discard(&self, storage_id: StorageEventId, now_ms: u64) -> Result<(), StorageError>;
    fn requeue_dead_letter(&self, storage_id: StorageEventId, reason: &str,
                           operator: &str, now_ms: u64) -> Result<(), StorageError>;

    fn get_event(&self, storage_id: StorageEventId) -> Result<Option<StoredEvent>, StorageError>;
    fn get_event_by_message_id(&self, message_id: &str) -> Result<Option<StoredEvent>, StorageError>;

    fn run_retention(&self, now_ms: u64, max_age_ms: Option<u64>, max_count: Option<u64>)
        -> Result<RetentionReport, StorageError>;
    fn compact(&self, now_ms: u64, dry_run: bool) -> Result<CompactionReport, StorageError>;
    fn health(&self) -> Result<StorageHealth, StorageError>;
    fn diagnostics(&self) -> Result<StorageDiagnostics, StorageError>;
    fn quota_status(&self) -> Result<QuotaStatus, StorageError>;
    fn close(&self) -> Result<(), StorageError>;
}
```

### Request / Response Types

```rust
pub struct ClaimRequest {
    pub owner: LeaseOwnerId,
    pub maximum_events: usize,
    pub maximum_bytes: usize,
    pub lease_duration_secs: u64,
    pub now_ms: u64,
}

pub struct ClaimedBatch {
    pub events: Vec<StoredEvent>,
    pub total_bytes: usize,
    pub events_claimed: usize,
}

pub struct AcknowledgeRequest { pub storage_id: StorageEventId, pub owner: LeaseOwnerId, pub now_ms: u64 }
pub struct RejectRequest { pub storage_id: StorageEventId, pub owner: LeaseOwnerId, pub reason: String, pub now_ms: u64 }
pub struct ReleaseClaimRequest { pub storage_id: StorageEventId, pub owner: LeaseOwnerId, pub reschedule: bool, pub now_ms: u64 }
```

A claimed event carries a lease (`lease_owner`, `lease_expires_at`). Expired
leases are returned to pending by `recover_expired_claims`. Each claim
increments `attempt_count`. Failed deliveries are decided by the caller:
`release_claim(reschedule: true)` returns the event to `pending` for retry,
while `release_claim(reschedule: false)` or the explicit `dead_letter()`
moves it to `dead_letter` with the last error code and message.

## Backends

```rust
use std::sync::Arc;

// In-memory (deterministic; ManualStorageClock lets tests advance time)
let clock: Arc<dyn StorageClock> = Arc::new(ManualStorageClock::new(now_ms));
let journal = MemoryEventJournal::new(StorageConfig::default(), clock);

// SQLite (durable)
let journal = SqliteEventJournal::open(
    path, StorageConfig::default(),
    Arc::new(SystemClock) as Arc<dyn StorageClock>,
)?;
// In-memory SQLite (tests)
let journal = SqliteEventJournal::open_memory(
    StorageConfig::default(),
    Arc::new(ManualStorageClock::new(now_ms)) as Arc<dyn StorageClock>,
)?;
```

`schema_version`, integrity verification, and WAL checkpointing are internal
to the SQLite backend; they are not exposed on the `EventJournal` trait. Use
`journal.health()`/`journal.diagnostics()` for schema version and integrity
visibility, and the CLI (`musterbox storage verify --db <path>`) for
verification.

## Configuration

`StorageConfig` bounds every journal: `backend` (`Memory` | `Sqlite`),
`database_path`, quota limits (`max_database_bytes`, `max_pending_events`,
`max_claimed_events`, `max_event_bytes`, `max_batch_bytes`), retention
(`max_*_retained` counts and `*_retention_days`), `default_lease_duration_secs`,
and `max_attempts_before_dead_letter`.

## Lifecycle Example

```rust
use std::sync::Arc;

let journal = Arc::new(SqliteEventJournal::open(
    path, config, Arc::new(SystemClock) as Arc<dyn StorageClock>,
)?);

// 1. Append a validated event
journal.append("evt-1", &envelope_bytes, &content_fp, &env_fp,
              Some(&session_id), Some(&game_id), Some(1), Some("game"), now_ms)?;

// 2. Claim for delivery
let batch = journal.claim_pending(ClaimRequest {
    owner: LeaseOwnerId("transport-1".into()), maximum_events: 64,
    maximum_bytes: 1 << 20, lease_duration_secs: 300, now_ms,
})?;

// 3. Acknowledge or reject each event
for event in &batch.events {
    journal.acknowledge(AcknowledgeRequest { storage_id: event.storage_id, owner: LeaseOwnerId("transport-1".into()), now_ms })?;
}

// 4. Health + retention
let health = journal.health()?;
let report = journal.run_retention(now_ms, Some(30 * 86_400_000), Some(10_000))?;
```

## Error Handling

`StorageError` covers quota pressure, database errors, corruption, and
lease/ownership violations. See `STORAGE_ERROR_CODES.md` for the full list.

## Related Documents

- `docs/integration/STORAGE_ERROR_CODES.md`
- `docs/integration/STORAGE_CLI_GUIDE.md` — storage operations from the CLI
- `docs/integration/OUTBOUND_PIPELINE_GUIDE.md` — how the pipeline drives the journal
- ADR-026 through ADR-032 (storage design, leases, retention, revalidation)
