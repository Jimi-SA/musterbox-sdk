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

1. **`MemoryJournal`** — In-memory storage for testing and development.
2. **`SqliteJournal`** — SQLite-backed durable storage for production.

Both implementations satisfy the same trait interface. The runtime selects the
backend based on feature flags and configuration, not compile-time coupling.

```rust
#[async_trait]
pub trait EventJournal: Send + Sync {
    async fn append(&self, request: AppendRequest) -> Result<EventId, StorageError>;
    async fn claim(&self, request: ClaimRequest) -> Result<Vec<Lease>, StorageError>;
    async fn acknowledge(&self, event_id: EventId) -> Result<(), StorageError>;
    async fn reject(&self, event_id: EventId, reason: RejectionReason) -> Result<(), StorageError>;
    async fn dead_letter(&self, event_id: EventId, reason: DeadLetterReason) -> Result<(), StorageError>;
    async fn discard(&self, event_id: EventId) -> Result<(), StorageError>;
    async fn retention(&self, policy: RetentionPolicy) -> Result<RetentionReport, StorageError>;
    async fn compact(&self) -> Result<CompactionReport, StorageError>;
    async fn health(&self) -> Result<JournalHealth, StorageError>;
    fn schema_version(&self) -> SchemaVersion;
}
```

Backend selection is controlled by Cargo features:

```toml
[features]
default = ["storage-sqlite"]
storage-memory = []
storage-sqlite = ["dep:rusqlite", "dep:tokio"]
```

## Consequences

### Positive

- **Testability**: `MemoryJournal` enables fast, deterministic tests without
  disk I/O, file cleanup, or flaky filesystem behavior.
- **Platform flexibility**: Different backends can target different platforms
  (embedded, desktop, cloud) without changing application code.
- **Future extensibility**: Third-party backends (RocksDB, PostgreSQL, S3)
  can implement `EventJournal` without modifying the SDK.
- **Feature flag control**: Backends are opt-in via Cargo features, keeping
  binary size small when only one backend is needed.
- **Uniform interface**: The runtime and transport workers interact with a
  single trait, unaware of the underlying storage mechanism.

### Negative

- **Trait abstraction overhead**: The trait must be object-safe and async,
  requiring `#[async_trait]` or equivalent boxing.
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
