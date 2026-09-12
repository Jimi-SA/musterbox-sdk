# ADR-026: Pluggable Storage Backends

## Status

Accepted

## Date

2026-07-28

## Context

The MusterBox SDK Prompt 5 requires local event persistence for crash recovery,
audit logging, and future transport retries. Different deployment environments
have different storage requirements:

- **Testing and sandboxing** need fast, zero-dependency storage with no disk I/O.
- **Development** needs simple local storage without external services.
- **Production** needs durable, crash-safe storage with transactional guarantees.
- **Embedded/IoT** needs lightweight storage with no server process.

A single hardcoded storage implementation cannot serve all these needs. The SDK
needs a way to support multiple storage backends while presenting a uniform
interface to the runtime and application code.

## Decision

We define an `EventJournal` trait as the core storage abstraction. Two
implementations ship with the SDK:

1. **`MemoryEventJournal`** — In-memory storage for testing and development.
2. **`SqliteEventJournal`** — SQLite-backed durable storage for production.

Both implementations satisfy the same trait interface. The caller selects the
backend at construction time; there is no compile-time coupling to a single
backend.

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

Backend selection is controlled by Cargo features:

```toml
[features]
default = ["sqlite"]
sqlite = ["dep:rusqlite"]   # Enables SqliteEventJournal
memory = []                 # Enables MemoryEventJournal
storage-test-hooks = []
```

## Consequences

### Positive

- **Testability**: `MemoryEventJournal` enables fast, deterministic tests
  without disk I/O, file cleanup, or flaky filesystem behavior.
- **Platform flexibility**: Different backends can target different platforms
  (embedded, desktop, cloud) without changing application code.
- **Future extensibility**: Third-party backends (RocksDB, PostgreSQL, S3)
  can implement `EventJournal` without modifying the SDK.
- **Feature flag control**: Backends are opt-in via Cargo features, keeping
  binary size small when only one backend is needed.
- **Uniform interface**: The runtime and transport workers interact with a
  single trait, unaware of the underlying storage mechanism.

### Negative

- **Trait abstraction overhead**: The trait must be object-safe, keeping
  operations synchronous and bounded — no async/`#[async_trait]` indirection
  in the journal hot path.
- **Feature flag complexity**: Multiple feature combinations need testing.
  At minimum, each backend must be tested independently.
- **Interface constraints**: The trait must be general enough to accommodate
  backends with different capabilities (e.g., SQLite supports transactions,
  memory does not). This may lead to "least common denominator" constraints.
- **Documentation burden**: Each backend may have unique configuration,
  limitations, and operational characteristics that need documentation.

### Risks

- The trait interface may grow too large as new backends expose different
  capabilities. Mitigation: keep the trait minimal; move backend-specific
  operations to extension traits.
- Third-party backends may not implement the full trait correctly. Mitigation:
  provide a test suite (`EventJournalTestSuite`) that validates compliance.
