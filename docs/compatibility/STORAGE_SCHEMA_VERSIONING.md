# Storage Schema Versioning

## Overview

The storage layer tracks its SQLite database schema with a single monotonically
increasing integer stored in the database itself. The current schema version is
`STORAGE_SCHEMA_VERSION = 1` (see `crates/musterbox-storage/src/lib.rs`). Schema
versioning is independent of the SDK semantic version: a database is migrated
forward automatically when a newer schema is available, and the schema version
is recorded so future releases can evolve the layout safely.

## Schema Version Tracking

Each database records its schema version in the `sdk_storage_metadata` table:

```sql
CREATE TABLE sdk_storage_metadata (
    key TEXT PRIMARY KEY NOT NULL,
    value TEXT NOT NULL,
    updated_at INTEGER NOT NULL DEFAULT 0
);

-- current version
INSERT OR REPLACE INTO sdk_storage_metadata (key, value, updated_at)
VALUES ('schema_version', '1', 0);
```

### Version Format

Schema versions are **monotonically increasing integers** starting from 1:

```
SchemaVersion(1)  — initial schema
```

### Applied Migrations

Each applied migration is recorded in the `sdk_storage_migrations` table so
startup can verify the exact set of migrations a database has been through:

```sql
CREATE TABLE sdk_storage_migrations (
    version INTEGER PRIMARY KEY NOT NULL,
    name TEXT NOT NULL,
    checksum TEXT NOT NULL,
    applied_at INTEGER NOT NULL
);
```

The initial release applies a single migration named `initial_schema` with a
FNV-1a checksum of its SQL.

### Compatibility Matrix

```
SDK Version   Supported Schema Versions   Default
────────────────────────────────────────────────────
1.0.x         >= 1                        1
```

## Migration Strategy

### Forward Migrations (Upgrade)

Migrations run automatically and transactionally when a newer SDK opens an
older (or fresh) database:

```
  SDK 1.0.0 opens database with schema v0 (unversioned or fresh)
       │
       ▼
  ┌──────────────────────────┐
  │ Read current version      │
  │ (0 if never versioned)    │
  └────────────┬─────────────┘
               │
               ▼
  ┌──────────────────────────┐
  │ version >= SDK target?    │
  │   yes → ready             │
  │   no  → migrate forward   │
  └────────────┬─────────────┘
               │
               ▼
  ┌──────────────────────────┐
  │ Apply migration 0→1       │
  │ (initial_schema, tx)      │
  │ Record in migrations log  │
  │ Set schema_version = 1    │
  └────────────┬─────────────┘
               │
               ▼
            ready
```

### Migration Rules

1. **Migrations are sequential**: 0→1, then 1→2, never skip.
2. **Migrations are transactional**: each migration runs inside a single
   transaction; a failure rolls the database back to its previous schema.
3. **Migrations are recorded**: each completed migration is inserted into
   `sdk_storage_migrations` with its version, name, and checksum.
4. **Migrations are checksummed**: the migration SQL's FNV-1a hash is stored so
   a tampered or divergent migration is detectable.

### Migration Execution Flow (v0 → v1)

```
  BEGIN TRANSACTION;
       │
       ├─▶ CREATE TABLE IF NOT EXISTS sdk_storage_metadata (...)
       ├─▶ CREATE TABLE IF NOT EXISTS sdk_storage_migrations (...)
       ├─▶ CREATE TABLE IF NOT EXISTS sdk_event_journal (...)
       ├─▶ CREATE INDEX IF NOT EXISTS ...  -- journal indexes
       │
       ├─▶ INSERT INTO sdk_storage_migrations
       │   VALUES (1, 'initial_schema', <checksum>, <now_ms>)
       │
       ├─▶ INSERT OR REPLACE INTO sdk_storage_metadata
       │   VALUES ('schema_version', '1', <now_ms>)
       │
  COMMIT;
```

### Adding a New Schema Version

When a future SDK release needs to change the database layout:

1. Bump `SCHEMA_VERSION` in `crates/musterbox-storage/src/sqlite.rs`.
2. Add the next migration SQL and run it inside the transaction when
   `current < SCHEMA_VERSION`.
3. Record the migration in `sdk_storage_migrations`.
4. Add integration tests: open a v1 database, verify migration to the new
   version; verify data survives the migration.
5. Keep migrations forward-only; never remove an applied migration.

### Migration Naming Convention

Migrations are named for the schema they install:

```
initial_schema        — v0 → v1 (initial release)
```

## Version Detection at Startup

```
  ┌─────────────────────────────────────────────────┐
  │ Startup Version Check                            │
  ├─────────────────────────────────────────────────┤
  │                                                   │
  │ 1. Open (or create) database file                 │
  │ 2. Read sdk_storage_metadata.schema_version       │
  │    (0 if the table/key is absent)                 │
  │ 3. If current < SCHEMA_VERSION → migrate forward  │
  │    transactionally and record the migration       │
  │ 4. If current >= SCHEMA_VERSION → ready           │
  │                                                   │
  └─────────────────────────────────────────────────┘
```

## Error Handling

| Condition                      | Behavior                                        |
|--------------------------------|-------------------------------------------------|
| Migration SQL fails            | `MBX-STORAGE-004` (`MigrationFailure`); open aborts |
| Database opens read-only       | `MBX-STORAGE-022` (`ReadOnlyStorage`)           |
| Metadata table unusable        | `MBX-STORAGE-004` (`MigrationFailure`)          |

## Testing Strategy

### Migration Tests

Tests verify:
1. A fresh database is migrated to the current `SCHEMA_VERSION` on open.
2. A database already at the current version opens without re-running
   migrations.
3. Sample data inserted before a migration survives the migration.
4. The migrations table accurately reflects applied migrations.
5. A failed migration rolls back and leaves the database usable.

### Cross-Version Tests

Integration tests verify:
1. SDK N can open a database from SDK N-1 and migrate it forward.
2. Re-opening a migrated database is a no-op (version check short-circuits).

## Relationship to Other Documents

- See `docs/compatibility/COMPATIBILITY_MATRIX.md` for the SDK/ABI/protocol
  compatibility contract.
- See `docs/integration/STORAGE_API_GUIDE.md` for the storage API surface.
- See `docs/integration/STORAGE_ERROR_CODES.md` for storage error codes.
