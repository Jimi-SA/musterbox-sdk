# Storage Compaction

## Overview

Compaction reclaims disk space by removing terminal events that exceed the
retention policy and running SQLite VACUUM to defragment the database file.
The journal is append-only by design — compaction is the only mechanism for
space reclamation.

## When to Compact

```
  ┌─────────────────────────────────────────────────┐
  │           Compaction Triggers                     │
  ├─────────────────────────────────────────────────┤
  │                                                   │
  │  Automatic (threaded mode):                       │
  │    ✓ Periodic timer (default: daily)              │
  │    ✓ Disk usage exceeds threshold                 │
  │    ✓ After recovery completes                     │
  │                                                   │
  │  Manual:                                          │
  │    ✓ CLI: musterbox storage compact               │
  │    ✓ API: journal.compact()                       │
  │    ✓ Scheduled: cron / systemd timer              │
  │                                                   │
  │  Recommended: Run compaction weekly during        │
  │  low-traffic periods.                             │
  │                                                   │
  └─────────────────────────────────────────────────┘
```

## Compaction Procedure

```
  ┌─────────────────────────────────────────────────┐
  │ Phase 1: Analysis                                │
  │                                                   │
  │ 1. Count events by state                          │
  │ 2. Calculate disk usage per state                  │
  │ 3. Identify events exceeding retention age         │
  │ 4. Estimate space reclaimable                      │
  └──────────────────────┬──────────────────────────┘
                         │
                         ▼
  ┌─────────────────────────────────────────────────┐
  │ Phase 2: Pruning                                 │
  │                                                   │
  │ 1. Begin transaction                              │
  │ 2. Delete terminal events exceeding retention:     │
  │    DELETE FROM event_transitions                   │
  │    WHERE event_id IN (                             │
  │      SELECT id FROM events                         │
  │      WHERE state IN ('ACKNOWLEDGED','REJECTED',    │
  │                       'DEAD_LETTER','DISCARDED')   │
  │        AND updated_at < :cutoff                    │
  │    );                                              │
  │ 3. Delete matching event records:                  │
  │    DELETE FROM events WHERE id IN (...);           │
  │ 4. Commit transaction                              │
  └──────────────────────┬──────────────────────────┘
                         │
                         ▼
  ┌─────────────────────────────────────────────────┐
  │ Phase 3: VACUUM                                   │
  │                                                   │
  │ 1. Run PRAGMA wal_checkpoint(TRUNCATE)             │
  │ 2. Run VACUUM                                      │
  │ 3. Rebuild indexes                                 │
  └──────────────────────┬──────────────────────────┘
                         │
                         ▼
  ┌─────────────────────────────────────────────────┐
  │ Phase 4: Report                                   │
  │                                                   │
  │ 1. Record compaction in log                        │
  │ 2. Return CompactionReport                         │
  └─────────────────────────────────────────────────┘
```

## Retention Policies

### Default Policies

```rust
pub struct RetentionPolicy {
    /// Maximum age for terminal events before deletion
    pub max_age: Duration,

    /// Maximum number of terminal events (0 = unlimited)
    pub max_events: Option<u64>,

    /// Only prune terminal states (PENDING/CLAIMED never pruned)
    pub terminal_only: bool,
}

impl Default for RetentionPolicy {
    fn default() -> Self {
        Self {
            max_age: Duration::from_secs(90 * 24 * 3600), // 90 days
            max_events: Some(100_000),
            terminal_only: true,
        }
    }
}
```

### Retention by State

| State          | Default Retention | Rationale                          |
|----------------|-------------------|------------------------------------|
| PENDING        | Unlimited         | Awaiting processing                |
| CLAIMED        | 7 days            | In transit, may retry              |
| ACKNOWLEDGED   | 90 days           | Audit trail, may need reference    |
| REJECTED       | 90 days           | Audit trail, debugging             |
| DEAD_LETTER    | 30 days           | Needs investigation, shorter trail |
| DISCARDED      | 7 days            | Intentionally removed              |

### Custom Retention

```rust
let policy = RetentionPolicy {
    max_age: Duration::from_secs(30 * 24 * 3600), // 30 days
    max_events: Some(50_000),
    terminal_only: true,
};

let report = journal.retention(policy)?;
```

## Dry-Run Mode

Preview compaction without making changes:

```bash
musterbox storage compact --dry-run
```

### Dry-Run Output

```
Compaction Plan (DRY RUN)
═══════════════════════════════════════════

Current State:
  Total events:     15,432
  Terminal events:  14,980
  Disk usage:       12.3 MB

Retention Policy:
  Max age:          90 days
  Max events:       100,000
  Terminal only:    true

Events to Remove:
  ACKNOWLEDGED (>90d):    12,340 events  (9.8 MB)
  REJECTED (>90d):           45 events  (36 KB)
  DEAD_LETTER (>30d):        22 events  (18 KB)
  DISCARDED (>7d):          120 events  (96 KB)
  ─────────────────────────────────────
  Total:                  12,527 events  (10.0 MB)

Space Reclaimable:
  After delete:   2.3 MB remaining
  After VACUUM:   1.8 MB remaining
  Total freed:   10.5 MB

No changes applied.
```

### API Dry-Run

```rust
let plan = journal.compact_dry_run()?;
println!("Would remove {} events", plan.events_removable);
println!("Would reclaim {} bytes", plan.bytes_reclaimable);
```

## Space Reclamation

### How SQLite VACUUM Works

```
  Before VACUUM:                    After VACUUM:
  ┌──────────────────┐              ┌──────────────┐
  │ Page 1 [used]    │              │ Page 1 [used]│
  │ Page 2 [free]    │              │ Page 2 [used]│
  │ Page 3 [used]    │              │ Page 3 [used]│
  │ Page 4 [free]    │              └──────────────┘
  │ Page 5 [used]    │              Size: 3 pages
  │ Page 6 [free]    │              (was 6 pages)
  │ Page 7 [used]    │
  └──────────────────┘
  Size: 7 pages (4 free)
```

### VACUUM Considerations

- VACUUM requires 2x disk space temporarily (copy + original)
- VACUUM is blocking — no reads or writes during operation
- For large databases, consider VACUUM during maintenance windows
- WAL checkpoint (TRUNCATE) is run before VACUUM

### Incremental Compaction

For very large databases, compaction can be done in batches:

```rust
let config = CompactionConfig {
    batch_size: 1000,     // delete 1000 events per batch
    pause_between: Duration::from_millis(100),  // allow reads
    vacuum: false,        // skip VACUUM, do it manually later
};

let report = journal.compact_with_config(config)?;
```

## Compaction Configuration

```rust
pub struct CompactionConfig {
    /// Maximum events to delete per batch (0 = all at once)
    pub batch_size: usize,

    /// Pause between batches to allow concurrent reads
    pub pause_between: Duration,

    /// Whether to run VACUUM after pruning
    pub vacuum: bool,

    /// Whether to rebuild indexes after pruning
    pub reindex: bool,

    /// Retention policy to apply
    pub retention: RetentionPolicy,
}

impl Default for CompactionConfig {
    fn default() -> Self {
        Self {
            batch_size: 0,
            pause_between: Duration::from_millis(0),
            vacuum: true,
            reindex: true,
            retention: RetentionPolicy::default(),
        }
    }
}
```

## Compaction Report

```rust
pub struct CompactionReport {
    /// Events before compaction
    pub events_before: u64,

    /// Events after compaction
    pub events_after: u64,

    /// Events removed during pruning
    pub events_removed: u64,

    /// Disk usage before (bytes)
    pub disk_before: u64,

    /// Disk usage after (bytes)
    pub disk_after: u64,

    /// Total bytes reclaimed
    pub bytes_freed: u64,

    /// Duration of compaction
    pub duration: Duration,

    /// Whether VACUUM was run
    pub vacuum_performed: bool,
}
```

### Example Output

```
Compaction Report
═══════════════════════════════════════════
  Events before:      15,432
  Events after:        2,905
  Events removed:     12,527
  Disk before:        12.3 MB
  Disk after:          1.8 MB
  Space freed:        10.5 MB
  Duration:            2.4s
  VACUUM:              yes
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
HEALTH=$(musterbox storage inspect --format json)
DISK=$(echo "$HEALTH" | jq '.disk_bytes')
TERMINAL=$(echo "$HEALTH" | jq '.counts.ACKNOWLEDGED + .counts.REJECTED + .counts.DEAD_LETTER + .counts.DISCARDED')
TOTAL=$(echo "$HEALTH" | jq '.counts | add')

RATIO=$((TERMINAL * 100 / TOTAL))

if [ "$RATIO" -gt 80 ]; then
    echo "Warning: $ratio% terminal events, consider compaction"
fi

if [ "$DISK" -gt 52428800 ]; then  # 50 MB
    echo "Critical: disk usage exceeds 50 MB"
    musterbox storage compact --retention-days 30
fi
```

## Troubleshooting

### Compaction Takes Too Long

1. Reduce batch size to allow concurrent reads
2. Skip VACUUM, do it during maintenance window
3. Check disk I/O: `iostat -x 1`
4. Consider incremental compaction

### Disk Space Not Reclaimed After Compaction

1. Verify VACUUM was run
2. Check WAL file: `ls -la *.db-wal`
3. Run `PRAGMA wal_checkpoint(TRUNCATE)`
4. Check for other files consuming space

### Compaction Fails with MBX-STORAGE-053

1. Check disk space (need 2x for VACUUM)
2. Check for locks: `lsof *.db`
3. Retry with `--vacuum-only`
4. If persistent, check database integrity first
