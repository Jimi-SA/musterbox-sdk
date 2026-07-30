# Storage CLI Guide

## Overview

The MusterBox SDK CLI provides storage inspection, maintenance, and recovery
commands. All commands operate on a local SQLite journal database.

## Global Options

```bash
musterbox storage [OPTIONS] <COMMAND>

Options:
  --db <PATH>           Path to SQLite database (default: ./musterbox.db)
  --format <FORMAT>     Output format: text, json, jsonl (default: text)
  --verbose             Enable verbose output
  --dry-run             Show what would be done without making changes
```

## inspect — Database Inspection

Display journal statistics and metadata.

### Usage

```bash
musterbox storage inspect
musterbox storage inspect --db /var/lib/musterbox/events.db
musterbox storage inspect --format json
```

### Output

```
MusterBox Event Journal
═══════════════════════════════════════════
  Database:     ./musterbox.db
  Schema:       v3
  Journal Mode: WAL
  Page Size:    4096 bytes
  Total Pages:  128
  Disk Size:    512.0 KB

Event Counts:
  PENDING:       42
  CLAIMED:        3
  ACKNOWLEDGED: 1,247
  REJECTED:       8
  DEAD_LETTER:    2
  DISCARDED:     15
  ──────────────
  Total:       1,317

By Kind:
  OutboundMessage:   980
  InboundMessage:    290
  SystemEvent:        47

Oldest Event:    14d 6h 32m ago
Newest Event:    2m 14s ago

Health: OK
```

### JSON Output

```json
{
  "schema_version": 3,
  "journal_mode": "WAL",
  "disk_bytes": 524288,
  "counts": {
    "PENDING": 42,
    "CLAIMED": 3,
    "ACKNOWLEDGED": 1247,
    "REJECTED": 8,
    "DEAD_LETTER": 2,
    "DISCARDED": 15
  },
  "oldest_event_age_secs": 1234567,
  "health_status": "Healthy"
}
```

## verify — Integrity Verification

Run integrity checks on the journal database.

### Usage

```bash
musterbox storage verify
musterbox storage verify --check-fingerprints
musterbox storage verify --check-all
```

### Options

```
--check-fingerprints    Verify all event fingerprints (slow for large DBs)
--check-transitions     Verify state transition validity
--check-leases          Verify lease consistency
--check-all             Run all verification checks
```

### Output

```
Verification Report
═══════════════════════════════════════════
  Schema integrity:     PASS
  Index integrity:      PASS
  Foreign key checks:   PASS
  Fingerprint scan:     PASS (1,317 events checked)
  State transitions:    PASS
  Lease consistency:    PASS
  ─────────────────────────────────────────
  Result: ALL CHECKS PASSED
```

### Failure Output

```
Verification Report
═══════════════════════════════════════════
  Schema integrity:     PASS
  Fingerprint scan:     FAIL

  Corrupt Records (3):
    ID: 452  Kind: OutboundMessage  Error: fingerprint mismatch
    ID: 891  Kind: InboundMessage   Error: truncated envelope
    ID: 1204 Kind: SystemEvent      Error: invalid metadata JSON

  Run 'musterbox storage recover' to handle corrupt records.
```

## smoke — Quick Health Check

Fast health check without deep scanning.

### Usage

```bash
musterbox storage smoke
musterbox storage smoke --quiet
```

### Output

```
Smoke Test: PASS
  Backend: SQLite
  Events: 1,317
  Disk: 512 KB
  Health: OK
```

### Exit Codes

| Code | Meaning              |
|------|----------------------|
| 0    | Healthy              |
| 1    | Degraded             |
| 2    | Corrupted            |
| 3    | Backend unavailable  |

## recover — Crash Recovery

Recover from crashes, expired claims, and corruption.

### Usage

```bash
musterbox storage recover
musterbox storage recover --dry-run
musterbox storage recover --force
musterbox storage recover --dead-letter-corrupt
```

### Options

```
--dry-run               Show recovery actions without applying them
--force                 Skip confirmation prompt
--dead-letter-corrupt   Move corrupt records to DEAD_LETTER instead of
                        attempting repair
--max-retries <N>       Override max retry count for expired claims
```

### Output

```
Recovery Procedure
═══════════════════════════════════════════

Phase 1: Expired Claims
  Found 3 claimed events with expired leases
  Reverting to PENDING: 3 events

Phase 2: Retry Limits
  Event 201: retry_count=5 >= max(5), dead-lettering
  Event 334: retry_count=5 >= max(5), dead-lettering
  Dead-lettered: 2 events

Phase 3: Integrity
  Fingerprint check: 0 corrupt records
  State consistency: OK

Phase 4: Cleanup
  Vacuum database: reclaimed 24 KB

Recovery Complete
  Reverted:   3 events
  Dead-lettered: 2 events
  Reclaimed:  24 KB
```

### Dry-Run Output

```
Recovery Procedure (DRY RUN)
═══════════════════════════════════════════

Would revert 3 expired claims to PENDING
Would dead-letter 2 events exceeding retry limit
Would vacuum database (reclaim ~24 KB)

No changes applied.
```

## compact — Database Compaction

Reclaim space by removing terminal events and vacuuming.

### Usage

```bash
musterbox storage compact
musterbox storage compact --dry-run
musterbox storage compact --retention-days 30
musterbox storage compact --keep-terminal false
musterbox storage compact --vacuum-only
```

### Options

```
--dry-run               Show compaction plan without executing
--retention-days <N>    Remove events older than N days (default: 90)
--keep-terminal <BOOL>  Whether to keep terminal events (default: true)
--vacuum-only           Only run VACUUM, skip event pruning
--min-free-bytes <N>    Minimum free space to reclaim before compacting
```

### Output

```
Compaction Report
═══════════════════════════════════════════

Before:
  Total events:     1,317
  Terminal events:  1,272
  Disk usage:       512 KB

Pruning (retention: 90 days):
  ACKNOWLEDGED:    removed 847 events
  REJECTED:         removed 8 events
  DEAD_LETTER:      removed 2 events
  DISCARDED:        removed 15 events
  ──────────────────────────────
  Total removed:    872 events

After pruning:
  Remaining events: 445
  Terminal events:  400

Vacuum:
  Pages freed:     48
  Space reclaimed: 192 KB

After:
  Total events:     445
  Disk usage:       320 KB

Compaction complete. Reclaimed 192 KB.
```

## fixtures — Test Data Management

Generate or remove test data for development.

### Usage

```bash
musterbox storage fixtures generate --count 100
musterbox storage fixtures generate --count 10 --state PENDING
musterbox storage fixtures clear
musterbox storage fixtures summary
```

### Options

```
--count <N>         Number of fixtures to generate (default: 10)
--state <STATE>     Initial state for generated events
--conversation <ID> Target conversation ID
--kind <KIND>       Event kind (default: OutboundMessage)
--clear             Remove all fixture events
```

### Generate Output

```
Generated 100 fixture events
  State distribution:
    PENDING:     80
    CLAIMED:     10
    ACKNOWLEDGED: 10
  Conversation IDs: 5 unique
  Total size: ~40 KB
```

## Common Workflows

### Daily Health Check

```bash
#!/bin/bash
musterbox storage smoke --quiet
if [ $? -ne 0 ]; then
    echo "Storage unhealthy, running verify..."
    musterbox storage verify --check-all
    echo "Running recovery..."
    musterbox storage recover --force
fi
```

### Scheduled Compaction

```bash
#!/bin/bash
# Run weekly via cron
musterbox storage compact --retention-days 90 --dry-run
read -p "Proceed with compaction? " confirm
if [ "$confirm" = "y" ]; then
    musterbox storage compact --retention-days 90
fi
```

### Migration Verification

```bash
# After SDK upgrade
musterbox storage inspect --format json | jq '.schema_version'
musterbox storage verify --check-all
musterbox storage smoke
```

### Debug Mode

```bash
RUST_LOG=musterbox_sdk::storage=debug musterbox storage inspect --verbose
```
