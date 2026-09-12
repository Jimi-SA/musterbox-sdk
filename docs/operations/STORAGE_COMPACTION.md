# Storage Compaction

## Overview

Compaction reclaims space by removing terminal events (`dead_letter` and
`discarded`) that exceed the retention policy. It is the only mechanism for
space reclamation; the journal never rewrites active rows. The storage layer
tracks the total envelope byte count before and after so operators can measure
space reclaimed.

## When to Compact

```
  ┌─────────────────────────────────────────────────┐
  │            Compaction Triggers                    │
  ├─────────────────────────────────────────────────┤
  │                                                   │
  │  Manual (on demand):                             │
  │    ✓ CLI: musterbox storage compact [--dry-run]  │
  │    ✓ API: journal.compact(now_ms, dry_run)       │
  │    ✓ Scheduled: cron / systemd timer             │
  │                                                   │
  │  There is no automatic periodic compaction.      │
  │  Schedule it (e.g. weekly cron) during            │
  │  low-traffic periods.                             │
  │                                                   │
  └─────────────────────────────────────────────────┘
```

## Compaction Procedure

```
  ┌─────────────────────────────────────────────────┐
  │ Phase 1: Analysis                                │
  │                                                   │
  │ 1. Count terminal events by state                 │
  │    (dead_letter, discarded)                       │
  │ 2. Apply configured retention age if set          │
  │    (dead_letter_retention_days)                   │
  │ 3. Estimate space reclaimable                     │
  └──────────────────────┬──────────────────────────┘
                         │
                         ▼
  ┌─────────────────────────────────────────────────┐
  │ Phase 2: Pruning                                 │
  │                                                   │
  │ 1. Begin transaction                              │
  │ 2. Delete eligible terminal events:               │
  │    DELETE FROM sdk_event_journal                  │
  │    WHERE state IN ('dead_letter', 'discarded')    │
  │      [AND persisted_at <= :cutoff]                │
  │ 3. Commit transaction                             │
  └──────────────────────┬──────────────────────────┘
                         │
                         ▼
  ┌─────────────────────────────────────────────────┐
  │ Phase 3: Report                                  │
  │                                                   │
  │ 1. Measure envelope bytes after                   │
  │ 2. Return CompactionReport                        │
  └─────────────────────────────────────────────────┘
```

## Retention Policy

### Configuration

Retention is configured through `StorageConfig`:

| Field                        | Meaning                                   |
|------------------------------|-------------------------------------------|
| `dead_letter_retention_days` | Age at which `dead_letter` events are eligible for removal |
| `max_dead_letter_retained`   | Cap on retained dead-letter events        |
| `max_discarded_retained`     | Cap on retained discarded events          |

Compaction prunes only terminal states — `dead_letter` and `discarded`.
`pending` and `claimed` rows are never pruned by compaction.

### API

```rust
use std::sync::Arc;
use musterbox_storage::journal::{EventJournal, SystemClock, StorageClock};
use musterbox_storage::sqlite::SqliteEventJournal;
use musterbox_storage::model::StorageConfig;

let journal = SqliteEventJournal::open(
    "./data/musterbox.db",
    StorageConfig::default(),
    Arc::new(SystemClock) as Arc<dyn StorageClock>,
)?;

// Dry run: estimate what compaction would remove
let dry = journal.compact(now_ms, true)?;
println!("Would remove {} events", dry.retention.total_removed);

// Run compaction
let report = journal.compact(now_ms, false)?;
println!(
    "Removed {} events, freed {} bytes",
    report.retention.total_removed,
    report
        .database_bytes_before
        .zip(report.database_bytes_after)
        .map(|(b, a)| b.saturating_sub(a))
        .unwrap_or(0),
);

// Lower-level retention with explicit age/count limits
let r = journal.run_retention(now_ms, Some(30 * 86_400_000), Some(10_000))?;
```

### Pruned States

Compaction only ever removes rows in the two terminal states below. All other
states are preserved:

| State          | Pruned by Compaction | Rationale                          |
|----------------|----------------------|------------------------------------|
| PENDING        | No                   | Awaiting processing                |
| CLAIMED        | No                   | In transit, may retry              |
| ACKNOWLEDGED   | No                   | Audit trail, may need reference    |
| REJECTED       | No                   | Audit trail, debugging             |
| DEAD_LETTER    | Yes                  | Requires investigation, then removal |
| DISCARDED      | Yes                  | Intentionally removed              |

## Dry-Run Mode

Preview compaction without making changes:

```bash
musterbox storage compact --db ./data/musterbox.db --dry-run
```

### Dry-Run Output

Dry-run computes the retention plan without deleting anything:

```
MusterBox Storage — Compaction (dry run)

Retention results:
  Acknowledged removed: 0
  Rejected removed:     0
  Dead letter removed:  1,204
  Discarded removed:      120
  Total removed:        1,324

  Database before:    12.3 MB
  Database after:     12.3 MB
  Space reclaimed:    0 B

This was a dry run. No changes were made.
```

The dry run counts the rows that would be pruned (only `dead_letter` and
`discarded` states, filtered by `dead_letter_retention_days` when configured)
and reports the envelope byte accounting. No rows are deleted.

### API Dry-Run

```rust
let dry = journal.compact(now_ms, true)?;
println!("Would remove {} events", dry.retention.total_removed);
```

## Compaction Report

The real `CompactionReport` (from `crates/musterbox-storage/src/model.rs`):

```rust
pub struct CompactionReport {
    pub retention: RetentionReport,
    pub database_bytes_before: Option<u64>,
    pub database_bytes_after: Option<u64>,
}
```

`RetentionReport` counts removed rows by state:

```rust
pub struct RetentionReport {
    pub acknowledged_removed: u64,
    pub rejected_removed: u64,
    pub dead_letter_removed: u64,
    pub discarded_removed: u64,
    pub total_removed: u64,
}
```

### Example Output

```
MusterBox Storage — Compaction

Retention results:
  Acknowledged removed: 0
  Rejected removed:     0
  Dead letter removed:  1,204
  Discarded removed:      120
  Total removed:        1,324

  Database before:    12.3 MB
  Database after:     10.1 MB
  Space reclaimed:    2.2 MB

Compaction complete — 1324 event(s) removed.
```

## Compaction Monitoring

### Metrics to Watch

| Metric                      | Warning Threshold | Critical Threshold |
|-----------------------------|-------------------|--------------------|
| Disk usage                  | > 50 MB           | > 200 MB           |
| Terminal events ratio       | > 80%             | > 95%              |
| Time since last compaction  | > 7 days          | > 30 days          |
| Pending events count        | > 10,000          | > 100,000          |
| Dead-letter events count    | > 100             | > 1,000            |

### Automated Monitoring Script

```bash
#!/bin/bash
HEALTH=$(musterbox storage inspect --db ./data/musterbox.db --json)
DISK=$(echo "$HEALTH" | jq '.health.database_bytes')
TERMINAL=$(echo "$HEALTH" | jq '.health.dead_letter_events + .health.discarded_events')
TOTAL=$(echo "$HEALTH" | jq '.health.pending_events + .health.claimed_events + .health.acknowledged_events + .health.rejected_events + .health.dead_letter_events + .health.discarded_events')

RATIO=$((TERMINAL * 100 / TOTAL))

if [ "$RATIO" -gt 80 ]; then
    echo "Warning: ${RATIO}% terminal events, consider compaction"
fi

if [ "$DISK" -gt 52428800 ]; then  # 50 MB
    echo "Critical: disk usage exceeds 50 MB"
    musterbox storage compact --db ./data/musterbox.db --dry-run
fi
```

`musterbox storage inspect --json` returns the health and diagnostics under
`health` and `diagnostics` keys with lowercase field names; see
`musterbox storage inspect --json` output for the exact schema.

## Troubleshooting

### Compaction Removes Too Few Events

1. Only `dead_letter` and `discarded` states are ever pruned
2. Check `dead_letter_retention_days` in `StorageConfig`
3. Acknowledged/rejected events are never pruned by compaction

### Disk Space Not Reclaimed After Compaction

1. Compaction removes rows but SQLite may not shrink the file on disk
   (SQLite retains free pages)
2. Run `PRAGMA wal_checkpoint(TRUNCATE)` manually if the WAL has grown
3. Check for other files consuming space (`ls -la *.db*`)

### Compaction Fails with MBX-STORAGE-021 (CompactionFailure)

1. Check the database is not locked: `lsof *.db`
2. Verify the database is writable
3. Check disk space
4. If persistent, check database integrity first: `musterbox storage verify --db ./data/musterbox.db`
