# ADR-027: SQLite as Initial Durable Journal

## Status

Accepted

## Date

2026-07-28

## Context

The MusterBox SDK requires a durable event journal for production use cases.
The journal must:

- Survive crashes and power loss without data loss
- Support concurrent reads from multiple threads
- Handle writes from a single writer (or serialized writers)
- Work on Linux, macOS, Windows, and potentially embedded platforms
- Require no external server process or runtime dependency
- Be embeddable within the application process
- Provide transactional guarantees for batch operations

Alternatives considered:

| Candidate    | Transactional | Embedded | Cross-platform | Concurrent Read | Complexity |
|--------------|---------------|----------|----------------|-----------------|------------|
| SQLite       | Yes (ACID)    | Yes      | Yes            | Yes (WAL)       | Low        |
| PostgreSQL   | Yes           | No       | Yes            | Yes             | High       |
| RocksDB      | No (limited)  | Yes      | Yes            | Yes             | Medium     |
| File-based   | No            | Yes      | Yes            | No              | Medium     |
| sled         | Yes           | Yes      | Yes            | Yes             | Low        |

## Decision

We use SQLite as the initial durable journal backend, accessed through the
`rusqlite` crate with WAL (Write-Ahead Logging) mode enabled.

### Configuration

```rust
// SQLite journal configuration
journal_mode: JournalMode::Wal,
synchronous: Synchronous::Normal,
busy_timeout: Duration::from_secs(5),
journal_size_limit: 64 * 1024 * 1024, // 64 MB
foreign_keys: true,
```

### WAL Mode Benefits

- **Concurrent reads**: Multiple threads can read while one thread writes.
- **Crash safety**: WAL provides atomic transaction commits.
- **Performance**: WAL reduces lock contention compared to rollback journal.
- **Checkpointing**: WAL can be truncated periodically to bound file growth.

### Schema Design

Events are stored in a single `events` table with a normalized transition log:

```sql
CREATE TABLE events (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    state         TEXT NOT NULL DEFAULT 'PENDING',
    kind          TEXT NOT NULL,
    conversation  TEXT NOT NULL,
    created_at    TEXT NOT NULL,
    updated_at    TEXT NOT NULL,
    lease_expires TEXT,
    retry_count   INTEGER NOT NULL DEFAULT 0,
    fingerprint   BLOB NOT NULL,
    envelope_len  INTEGER NOT NULL,
    envelope      BLOB NOT NULL,
    metadata      TEXT
);

CREATE INDEX idx_events_state ON events(state);
CREATE INDEX idx_events_conversation ON events(conversation);
CREATE INDEX idx_events_created ON events(created_at);
```

## Consequences

### Positive

- **Zero configuration**: SQLite requires no server, no connection strings,
  no configuration files. Just open a file path.
- **ACID transactions**: Batch claim operations are atomic. No partial claims.
- **Crash safety**: WAL mode ensures committed data survives power loss.
- **Cross-platform**: SQLite runs on every platform the SDK targets.
- **Embedded**: No separate process. The database is a file managed by the
  application.
- **Proven reliability**: SQLite is the most widely deployed database engine
  in the world. Its reliability is battle-tested across billions of devices.
- **Small footprint**: The compiled SQLite library is approximately 500 KB.
- **Mature ecosystem**: `rusqlite` provides safe, ergonomic Rust bindings.

### Negative

- **Single writer**: WAL mode allows concurrent readers but serialized writes.
  For Prompt 5 this is acceptable — event appends are the bottleneck, not
  concurrent writes.
- **VACUUM blocking**: `VACUUM` requires exclusive access and blocks all
  operations. Mitigated by running compaction during low-traffic periods and
  using incremental compaction.
- **No network access**: SQLite is file-based. Cannot be shared across
  devices. This is acceptable for Prompt 5's local-journal architecture.
- **File locking**: On NFS or network filesystems, SQLite locking may not
  work correctly. Mitigation: document requirement for local filesystem.

### Risks

- **WAL file growth**: If checkpointing is not performed, the WAL file can
  grow unbounded. Mitigation: automatic TRUNCATE checkpointing after
  compaction and on shutdown.
- **Database corruption**: Filesystem corruption can damage the database.
  Mitigation: integrity checks, corruption policy (ADR-029), and backup
  recommendations.
- **Performance at scale**: For millions of events, query performance may
  degrade. Mitigation: compaction keeps the active dataset small, and indexes
  support efficient queries.
