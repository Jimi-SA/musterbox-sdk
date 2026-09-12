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
// pragmas applied on open
PRAGMA journal_mode=WAL;
PRAGMA busy_timeout=5000;
PRAGMA foreign_keys=ON;
```

### WAL Mode Benefits

- **Concurrent reads**: Multiple threads can read while one thread writes.
- **Crash safety**: WAL provides atomic transaction commits.
- **Performance**: WAL reduces lock contention compared to rollback journal.
- **Checkpointing**: WAL can be truncated periodically to bound file growth.

### Schema Design

Events are stored in a single `sdk_event_journal` table. State transitions
are tracked via per-state timestamps:

```sql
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
```

Migration tracking and metadata live in `sdk_storage_migrations` and
`sdk_storage_metadata`. See STORAGE_SCHEMA_VERSIONING.md for the canonical
schema.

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
- **VACUUM blocking**: SQLite does not expose incremental compaction in the
  rusqlite bindings we use; a full `VACUUM` would require exclusive access and
  block all operations. We therefore do not run VACUUM; compaction removes
  rows transactionally, and `checkpoint_wal()` bounds WAL growth.
- **No network access**: SQLite is file-based. Cannot be shared across
  devices. This is acceptable for Prompt 5's local-journal architecture.
- **File locking**: On NFS or network filesystems, SQLite locking may not
  work correctly. Mitigation: document requirement for local filesystem.

### Risks

- **WAL file growth**: If checkpointing is not performed, the WAL file can
  grow unbounded. Mitigation: `SqliteEventJournal::close()` performs a TRUNCATE
  checkpoint, and operators can invoke `checkpoint_wal()` on a schedule.
- **Database corruption**: Filesystem corruption can damage the database.
  Mitigation: integrity checks, corruption policy (ADR-029), and backup
  recommendations.
- **Performance at scale**: For millions of events, query performance may
  degrade. Mitigation: compaction keeps the active dataset small, and indexes
  support efficient queries.
