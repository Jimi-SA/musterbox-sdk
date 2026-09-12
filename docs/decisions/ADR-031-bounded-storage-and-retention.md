# ADR-031: Bounded Storage and Retention

## Status

Accepted

## Date

2026-07-28

## Context

The event journal is append-only by design. Events are written on every
outbound and inbound message. Without bounds:

- Disk usage grows unbounded on long-running devices.
- A device processing thousands of messages per day could exhaust storage.
- Terminal events accumulate indefinitely, serving no operational purpose.
- The SQLite database file grows, increasing backup size.

Without explicit retention:

- Operators have no visibility into storage growth.
- No automated cleanup occurs.
- The journal becomes a de facto permanent log, contrary to its design.

## Decision

We implement three complementary mechanisms for bounded storage:

### 1. Retention

`StorageConfig` exposes per-state retention knobs. The journal's
`run_retention(now_ms, max_age_ms, max_count)` removes terminal events
(`dead_letter` and `discarded`) older than the age limit, capped by count:

```rust
// StorageConfig fields governing retention
max_acknowledged_retained: Option<u64>,
max_rejected_retained: Option<u64>,
max_dead_letter_retained: Option<u64>,
max_discarded_retained: Option<u64>,
acknowledged_retention_days: Option<u32>,
rejected_retention_days: Option<u32>,
dead_letter_retention_days: Option<u32>,
```

`run_retention` selects rows in `dead_letter`/`discarded` state older than
`max_age_ms` (ordered oldest-first, limited by `max_count`) and deletes them
transactionally. The `acknowledged`/`rejected` retention knobs are reserved
config fields; the current implementation only prunes the two cleanup states
and never removes `pending`/`claimed`/`acknowledged`/`rejected` rows.
`compact(now_ms, dry_run)` runs retention and reports the envelope byte count
before/after so operators can measure space reclaimed.

### 2. Compaction

Compaction is retention plus byte accounting. It is **not** automatic — the
caller schedules it (CLI `musterbox storage compact`, cron, or a direct
`journal.compact()` call). The SQLite backend removes rows but SQLite may
retain free pages in the file; call `SqliteEventJournal::checkpoint_wal()`
(`PRAGMA wal_checkpoint(TRUNCATE)`) if file size matters.

### 3. Quotas

`StorageConfig` enforces hard limits:

```rust
max_database_bytes: Option<u64>,
max_pending_events: Option<u64>,
max_claimed_events: Option<u64>,
max_event_bytes: Option<u64>,
max_batch_bytes: Option<u64>,
```

When a quota is exceeded, appends return an error (e.g.
`MBX-STORAGE-010` StorageQuotaExceeded, `MBX-STORAGE-011` EventTooLarge) and
`quota_status()` reports the pressure so operators can react.

### Storage Budget Visualization

```
  +--------------------------------------------------+
  |              Storage Budget (100 MB)              |
  +--------------------------------------------------+
  |                                                    |
  |  +----------------------------------------------+ |
  |  | Active Events (PENDING + CLAIMED)            | |
  |  | Budget: 20 MB   Current: 8 MB (40%)          | |
  |  +----------------------------------------------+ |
  |                                                    |
  |  +----------------------------------------------+ |
  |  | Terminal Events (for audit/retry)            | |
  |  | Budget: 60 MB   Current: 45 MB (75%)         | |
  |  +----------------------------------------------+ |
  |                                                    |
  |  +----------------------------------------------+ |
  |  | Overhead (indexes, WAL, free pages)          | |
  |  | Budget: 20 MB   Current: 12 MB (60%)         | |
  |  +----------------------------------------------+ |
  |                                                    |
  |  Total Used: 65 MB / 100 MB (65%)                 |
  +--------------------------------------------------+
```

## Consequences

### Positive

- **Disk safety**: Hard quotas prevent the journal from consuming all disk
  space, which could crash the device or operating system.
- **Bounded growth**: With retention and quotas, the journal has a well-defined
  maximum size. Operators can plan storage requirements.
- **Explicit deletion**: Unlike garbage-collected or TTL-based systems, the
  journal only deletes events through explicit retention or compaction actions.
  This provides auditability and control.
- **Operational visibility**: Compaction reports show exactly how many events
  were removed and how much space was reclaimed.
- **Safe defaults**: Retention defaults keep a configurable window of terminal
  events, providing an audit trail without unbounded growth.

### Negative

- **Tuning burden**: Operators must choose appropriate retention and quota
  values. Too aggressive retention loses audit data; too lenient wastes disk.
- **Manual compaction**: Because compaction is not automatic, operators must
  schedule it. Skipping it lets the database file grow with terminal events
  and free pages.
- **No quota enforcement in memory mode**: `MemoryEventJournal` has no disk to
  fill, so quotas only meaningfully apply to the SQLite backend. This is
  acceptable since memory mode is for testing.

### Risks

- **Retention too aggressive**: If retention is set too low, crash recovery
  may not have enough historical data to retry. Mitigation: minimum retention
  floors in the configuration.
- **Compaction under load**: Running compaction during high traffic could
  degrade performance. Mitigation: schedule compaction during low-traffic
  windows; use `--dry-run` to preview before applying.
