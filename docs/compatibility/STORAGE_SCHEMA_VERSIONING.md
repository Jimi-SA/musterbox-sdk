# Storage Schema Versioning

## Overview

The storage layer uses schema versioning to manage database evolution across SDK
versions. Schema versions are independent of the SDK semantic version — a single
SDK version may support multiple schema versions, and a schema version may be
supported across multiple SDK versions.

## Schema Version Tracking

Each database stores its current schema version in a dedicated metadata table:

```sql
CREATE TABLE _schema_meta (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

INSERT INTO _schema_meta (key, value) VALUES ('schema_version', '3');
```

### Version Format

Schema versions are **monotonically increasing integers** starting from 1:

```
SchemaVersion(1)  — initial schema
SchemaVersion(2)  — added fingerprint column
SchemaVersion(3)  — added retry_count, lease_expires
SchemaVersion(4)  — added transition log table
...
```

### Compatibility Matrix

```
SDK Version   Supported Schema Versions   Default
────────────────────────────────────────────────────
0.5.x         1, 2, 3                     3
0.6.x         2, 3, 4                     4
0.7.x         3, 4, 5                     5
1.0.x         4, 5, 6                     6
```

## Version Independence

Schema versions are independent of SDK versions for several reasons:

1. **Migration testing**: Schema migrations can be tested independently.
2. **Rollback safety**: Downgrading the SDK may still work with newer schemas.
3. **Multi-version support**: Running mixed SDK versions in a cluster is safer.
4. **Audit trail**: Schema changes are tracked separately from code changes.

```
  ┌─────────────────────────────────────────────────┐
  │           Version Independence                   │
  │                                                   │
  │  SDK v0.5.0  ──supports──▶  Schema v1, v2, v3   │
  │  SDK v0.6.0  ──supports──▶  Schema v2, v3, v4   │
  │  SDK v0.7.0  ──supports──▶  Schema v3, v4, v5   │
  │                                                   │
  │  Schema v3 is supported by SDK v0.5, v0.6, v0.7  │
  └─────────────────────────────────────────────────┘
```

## Migration Strategy

### Forward Migrations (Upgrade)

Migrations run automatically when a newer SDK opens an older database:

```
  SDK v0.7 opens database with schema v2
       │
       ▼
  ┌──────────────────────┐
  │ Read current version  │
  │ schema_version = 2    │
  └──────────┬───────────┘
             │
             ▼
  ┌──────────────────────┐
  │ Determine target      │
  │ target = 5 (SDK max)  │
  └──────────┬───────────┘
             │
             ▼
  ┌──────────────────────┐
  │ Run migration 2→3     │
  │ Run migration 3→4     │
  │ Run migration 4→5     │
  └──────────┬───────────┘
             │
             ▼
  ┌──────────────────────┐
  │ Update schema_version │
  │ to 5                  │
  └──────────────────────┘
```

### Migration Rules

1. **Migrations are sequential**: 2→3, then 3→4, never skip.
2. **Migrations are idempotent**: Running the same migration twice is safe.
3. **Migrations are transactional**: Each migration runs in a single transaction.
4. **Migrations are logged**: Each completed migration is recorded in
   `_migration_log`.
5. **Migrations are tested**: Every migration path is covered by integration
   tests.

### Migration Table

```sql
CREATE TABLE _migration_log (
    id            INTEGER PRIMARY KEY,
    from_version  INTEGER NOT NULL,
    to_version    INTEGER NOT NULL,
    started_at    TEXT NOT NULL,
    completed_at  TEXT,
    status        TEXT NOT NULL  -- 'running', 'completed', 'failed'
);
```

### Migration Execution Flow

```
  BEGIN TRANSACTION;
       │
       ├─▶ INSERT INTO _migration_log (from_version, to_version, status)
       │   VALUES (2, 3, 'running');
       │
       ├─▶ ALTER TABLE events ADD COLUMN retry_count INTEGER DEFAULT 0;
       │
       ├─▶ ALTER TABLE events ADD COLUMN lease_expires TEXT;
       │
       ├─▶ UPDATE _schema_meta SET value = '3' WHERE key = 'schema_version';
       │
       ├─▶ UPDATE _migration_log SET status = 'completed', completed_at = NOW()
       │   WHERE status = 'running';
       │
  COMMIT;
```

## Downgrade Handling

### Safe Downgrades

If a newer SDK opens a database with a newer schema, it may operate in
read-only mode:

```
  SDK v0.6 opens database with schema v5
       │
       ▼
  ┌──────────────────────┐
  │ Schema v5 > SDK max   │
  │ (v4)                  │
  └──────────┬───────────┘
             │
             ▼
  ┌──────────────────────┐
  │ Open in read-only     │
  │ mode                   │
  │                        │
  │ Operations available:  │
  │  ✓ read events        │
  │  ✓ verify integrity   │
  │  ✓ inspect health     │
  │                        │
  │ Operations blocked:    │
  │  ✗ append             │
  │  ✗ claim              │
  │  ✗ compact            │
  │  ✗ migrate            │
  └──────────────────────┘
```

### Unsafe Downgrades

If an older SDK opens a database with a newer schema, and the schema has
breaking changes:

```
  SDK v0.5 opens database with schema v5
       │
       ▼
  ┌──────────────────────┐
  │ MBX-STORAGE-035       │
  │ SchemaIncompatible     │
  │                        │
  │ "Database schema v5    │
  │  requires SDK >= v0.7" │
  └──────────────────────┘
```

## Version Detection at Startup

```
  ┌─────────────────────────────────────────────────┐
  │ Startup Version Check                            │
  ├─────────────────────────────────────────────────┤
  │                                                   │
  │ 1. Open database file                             │
  │ 2. Read _schema_meta.schema_version               │
  │ 3. Compare to SDK supported range                 │
  │                                                   │
  │ ┌───────────────────────────────────────────┐    │
  │ │ version < SDK min    → migrate forward    │    │
  │ │ version = SDK max    → ready              │    │
  │ │ SDK min ≤ v ≤ SDK max → ready            │    │
  │ │ version > SDK max    → read-only or error │    │
  │ └───────────────────────────────────────────┘    │
  │                                                   │
  └─────────────────────────────────────────────────┘
```

## Migration Naming Convention

Migrations follow the pattern:

```
migrate_v{FROM}_to_v{TO}
```

Examples:
- `migrate_v1_to_v2` — adds fingerprint column
- `migrate_v2_to_v3` — adds retry_count, lease_expires
- `migrate_v3_to_v4` — adds transition log table

## Schema Documentation

Each schema version has a companion documentation file:

```
src/storage/sqlite/schema/
├── v1.rs    # Initial schema
├── v2.rs    # Added fingerprint
├── v3.rs    # Added retry/lease
├── v4.rs    # Added transition log
└── mod.rs   # Migration dispatcher
```

## Adding a New Schema Version

### Checklist

1. Define the new schema in `v{N}.rs`
2. Write migration from v{N-1} to v{N} in `migrate_v{N-1}_to_v{N}`
3. Update `schema_version()` return value
4. Add integration test: open v{N-1} database, verify migration to v{N}
5. Add integration test: open v{N} database with SDK that supports v{N}
6. Update compatibility matrix in documentation
7. Ensure backward compatibility with N-1 where possible

### Example Migration

```rust
pub fn migrate_v3_to_v4(conn: &Connection) -> Result<()> {
    conn.execute_batch("
        BEGIN TRANSACTION;

        CREATE TABLE IF NOT EXISTS event_transitions (
            id            INTEGER PRIMARY KEY AUTOINCREMENT,
            event_id      INTEGER NOT NULL REFERENCES events(id),
            from_state    TEXT NOT NULL,
            to_state      TEXT NOT NULL,
            timestamp     TEXT NOT NULL,
            reason        TEXT
        );

        CREATE INDEX idx_transitions_event
            ON event_transitions(event_id);

        INSERT INTO _schema_meta (key, value)
            VALUES ('schema_version', '4')
            ON CONFLICT(key) DO UPDATE SET value = '4';

        INSERT INTO _migration_log (from_version, to_version, status, started_at, completed_at)
            VALUES (3, 4, 'completed', datetime('now'), datetime('now'));

        COMMIT;
    ")?;

    Ok(())
}
```

## Testing Strategy

### Per-Migration Tests

Each migration has a test that:
1. Creates a database at the source schema version
2. Inserts sample data
3. Runs the migration
4. Verifies data integrity after migration
5. Verifies schema version updated correctly

### Cross-Version Tests

Integration tests verify:
1. SDK N can open database from SDK N-1
2. SDK N can open database from SDK N-2 (if supported)
3. Downgrading SDK N to N-1 with schema N database
4. Read-only mode for schema ahead of SDK version

### Migration Reversal Tests

While migrations are forward-only, tests verify:
1. Each migration is idempotent
2. Partial migration recovery (transaction rollback)
3. Migration log accurately reflects completed migrations
