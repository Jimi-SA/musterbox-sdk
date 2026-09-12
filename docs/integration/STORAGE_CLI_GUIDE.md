# Storage CLI Guide

## Overview

The MusterBox SDK CLI exposes storage inspection, verification, recovery,
compaction, and fixture commands through the `musterbox storage` command group.
All commands operate on a SQLite journal database or the in-memory journal.

```bash
musterbox storage <COMMAND>

Commands:
  inspect   Display storage diagnostics and event counts
  verify    Verify database integrity and schema version
  smoke     Run a full journal lifecycle smoke test
  recover   Recover expired claims back to pending
  compact   Run retention and compaction
  fixtures  Load deterministic test fixture events
```

Each command that touches a database takes `--db <PATH>`. Omitting `--db`
operates on the in-memory journal (except `verify`, `recover`, `compact`, and
`fixtures`, which require a real database path).

## inspect — Storage Diagnostics

Display health and event counts from the journal.

```bash
musterbox storage inspect
musterbox storage inspect --db /var/lib/musterbox/events.db
musterbox storage inspect --db ./events.db --json
```

### Output (text)

```
MusterBox Storage — Diagnostics

  Status:          Healthy
  Backend:         Sqlite
  Schema version:  1 (latest: 1)
  Migration:       applied
  Writable:        true

Event counts:
  Pending:         7
  Claimed:         0
  Acknowledged:    0
  Rejected:        0
  Dead letter:     0
  Discarded:       0

  Database size:   375 B
```

### Output (JSON)

`--json` emits a machine-readable report with `health` and `diagnostics`
objects containing `schema_version`, per-state event counts, `database_bytes`,
`oldest_pending_age_ms`, `expired_claims`, and `corruption_count`.

## verify — Integrity Verification

Check the database schema version and run `PRAGMA integrity_check`.

```bash
musterbox storage verify --db ./events.db
```

Output confirms the schema version matches the expected `STORAGE_SCHEMA_VERSION`
and the integrity check passed. Exit code is non-zero on failure.

## smoke — Journal Lifecycle Smoke Test

Runs a full append → claim → release → re-claim → acknowledge → reopen →
verify lifecycle against a temporary database (or the in-memory journal when
SQLite is disabled). Use it to validate that the storage stack works on the
current machine.

```bash
musterbox storage smoke
```

## recover — Expired Claim Recovery

Return expired leases to `PENDING` so their events can be delivered again.

```bash
musterbox storage recover --db ./events.db
```

Output reports `claims inspected`, `claims recovered`, and `claims unchanged`.

## compact — Retention and Compaction

Run retention pruning (terminal events past their retention window) and
SQLite compaction.

```bash
musterbox storage compact --db ./events.db
musterbox storage compact --db ./events.db --dry-run
```

`--dry-run` reports what would be removed and reclaimed without changing the
database. Output shows per-state removal counts and database size before/after.

## fixtures — Test Fixture Events

Load deterministic fixture events for development and testing. Requires the
explicit `--test-data` flag as a guard against accidental pollution of real
databases.

```bash
musterbox storage fixtures --db ./events.db --test-data
```

The command appends a fixed set of fixture events (player move/join, session
start, item pickup, chat, quest, achievement) to the journal.

## Exit Codes

Most commands print a human-readable report and exit `0` on success or `1` on
failure. `--json` output is available on `inspect` for programmatic use.

## Related Documents

- `docs/integration/STORAGE_API_GUIDE.md` — the `musterbox-storage` Rust API
- `docs/integration/STORAGE_ERROR_CODES.md` — storage error codes
- `docs/integration/OUTBOUND_PIPELINE_GUIDE.md` — how the pipeline uses the journal
