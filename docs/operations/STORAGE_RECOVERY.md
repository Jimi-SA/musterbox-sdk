# Storage Recovery

## Overview

The recovery procedure handles three classes of post-crash inconsistency:

1. **Expired claims** — events left in CLAIMED state after a worker crash
2. **Partial writes** — events partially appended before crash
3. **Corrupt records** — data integrity failures detected after restart

Recovery runs automatically at startup in threaded mode, or on-demand via CLI
or manual API calls.

## Recovery Categories

```
┌──────────────────────────────────────────────────────────┐
│                    Recovery Categories                     │
├──────────────────────────────────────────────────────────┤
│                                                           │
│  ┌──────────────────┐  ┌──────────────────┐              │
│  │  Expired Claims   │  │  Partial Writes   │             │
│  │  CLAIMED → PENDING│  │  Incomplete rows   │            │
│  │  (most common)    │  │  (rare, WAL-safe)  │            │
│  └──────────────────┘  └──────────────────┘              │
│                                                           │
│  ┌──────────────────────────────────────────────────┐    │
│  │  Corrupt Records                                  │   │
│  │  Fingerprint mismatch, truncation, parse errors   │   │
│  └──────────────────────────────────────────────────┘    │
│                                                           │
└──────────────────────────────────────────────────────────┘
```

## Crash Scenarios

### Scenario 1: Worker Crash During Processing

```
  Timeline:
  ──────────────────────────────────────────────────────
  T0: Worker claims events 42-51
  T1: Worker processes event 42, acknowledges
  T2: Worker processes event 43 ──▶ CRASH
  ──────────────────────────────────────────────────────

  State at restart:
    Event 42: ACKNOWLEDGED ✓
    Event 43: CLAIMED (stale) ← needs recovery
    Events 44-51: CLAIMED (stale) ← needs recovery
```

### Scenario 2: Crash During Append

```
  Timeline:
  ──────────────────────────────────────────────────────
  T0: Begin transaction to append event 100
  T1: Write event bytes to WAL ──▶ CRASH
  T2: WAL is incomplete
  ──────────────────────────────────────────────────────

  State at restart:
    Event 100: absent (WAL rollback)
    Events 1-99: intact
    SQLite WAL recovery: automatic
```

### Scenario 3: Crash During Compaction

```
  Timeline:
  ──────────────────────────────────────────────────────
  T0: Begin compaction, delete terminal events
  T1: Delete 500 of 1000 terminal events ──▶ CRASH
  T2: Compaction incomplete
  ──────────────────────────────────────────────────────

  State at restart:
    500 terminal events deleted
    500 terminal events remain
    Database consistent (transactional deletes)
    Next compaction will complete the job
```

## Startup Recovery Sequence

```
  ┌─────────────────────────────────────────────────┐
  │ Phase 1: WAL Recovery                            │
  │                                                   │
  │ SQLite automatically recovers WAL on open.        │
  │ Partial writes are rolled back.                   │
  │ This is transparent to the application.           │
  └──────────────────────┬──────────────────────────┘
                         │
                         ▼
  ┌─────────────────────────────────────────────────┐
  │ Phase 2: Expired Claim Scan                      │
  │                                                   │
  │ SELECT id FROM events                             │
  │ WHERE state = 'CLAIMED'                           │
  │   AND lease_expires < datetime('now');            │
  │                                                   │
  │ For each expired claim:                           │
  │   - Check retry_count < max_retry_count           │
  │   - If yes: SET state = 'PENDING', retry_count++  │
  │   - If no:  SET state = 'DEAD_LETTER'             │
  └──────────────────────┬──────────────────────────┘
                         │
                         ▼
  ┌─────────────────────────────────────────────────┐
  │ Phase 3: Integrity Check (optional)              │
  │                                                   │
  │ If verify_on_startup = true:                      │
  │   - Run fingerprint check on recent events        │
  │   - Dead-letter any corrupt records               │
  │   - Report corruption statistics                  │
  └──────────────────────┬──────────────────────────┘
                         │
                         ▼
  ┌─────────────────────────────────────────────────┐
  │ Phase 4: Ready                                   │
  │                                                   │
  │ Recovery complete. Resume normal operations.      │
  └─────────────────────────────────────────────────┘
```

## Expired Claim Recovery

### SQL Query

```sql
-- Find expired claims
SELECT id, retry_count
FROM events
WHERE state = 'CLAIMED'
  AND lease_expires < datetime('now');

-- Revert to PENDING (within transaction)
UPDATE events
SET state = 'PENDING',
    retry_count = retry_count + 1,
    lease_expires = NULL,
    updated_at = datetime('now')
WHERE id = :event_id
  AND state = 'CLAIMED';

-- Dead-letter exceeded retries
UPDATE events
SET state = 'DEAD_LETTER',
    updated_at = datetime('now')
WHERE id = :event_id
  AND state = 'CLAIMED'
  AND retry_count >= :max_retry_count;
```

### Recovery Metrics

```
  ┌─────────────────────────────────────────────────┐
  │ Recovery Metrics (reported at startup)           │
  ├─────────────────────────────────────────────────┤
  │                                                   │
  │  expired_claims_found:    7                      │
  │  claims_reverted:         5                      │
  │  claims_dead_lettered:    2                      │
  │  corrupt_records_found:   0                      │
  │  corrupt_records_fixed:   0                      │
  │  recovery_duration_ms:    42                     │
  │  events_available:        342                    │
  │                                                   │
  └─────────────────────────────────────────────────┘
```

## Manual Recovery

### Via CLI

```bash
# Dry-run recovery
musterbox storage recover --dry-run

# Full recovery
musterbox storage recover

# Recovery with verbose logging
RUST_LOG=musterbox_sdk::storage=debug musterbox storage recover

# Force recovery (skip confirmation)
musterbox storage recover --force
```

### Via API

```rust
// Automatic recovery (threaded mode)
runtime.await_ready().await?;

// Manual recovery (manual mode)
let report = journal.recover()?;
println!("Reverted: {}", report.claims_reverted);
println!("Dead-lettered: {}", report.claims_dead_lettered);

// Recovery with custom max retries
let report = journal.recover_with_config(RecoveryConfig {
    max_retry_count: 10,
    verify_fingerprints: true,
    dead_letter_corrupt: true,
})?;
```

## Recovery Testing

### Test Scenarios

1. **Normal recovery**: Claim events, simulate crash, verify reversion
2. **Retry limit**: Claim events, expire N times, verify dead-lettering
3. **Partial append**: Begin append, simulate crash, verify WAL rollback
4. **Concurrent recovery**: Multiple recovery attempts, verify idempotency
5. **Corrupt recovery**: Introduce corruption, verify detection and handling

### Recovery Test Harness

```rust
#[test]
fn test_claim_recovery_after_crash() {
    let journal = SqliteJournal::open(test_db_path());

    // Append events
    for i in 0..10 {
        journal.append(test_event(i)).unwrap();
    }

    // Claim half
    let leases = journal.claim(ClaimRequest {
        batch_size: 5,
        lease_duration: LeaseDuration::from_secs(1), // short lease
    }).unwrap();
    assert_eq!(leases.len(), 5);

    // Wait for lease to expire
    thread::sleep(Duration::from_secs(2));

    // Simulate restart: open fresh connection
    let journal2 = SqliteJournal::open(test_db_path());
    let report = journal2.recover().unwrap();

    assert_eq!(report.claims_reverted, 5);
    assert_eq!(report.claims_dead_lettered, 0);

    // Verify events are PENDING again
    let pending = journal2.claim(ClaimRequest {
        batch_size: 10,
        lease_duration: LeaseDuration::from_secs(30),
    }).unwrap();
    assert_eq!(pending.len(), 10);
}
```

### Recovery Benchmark

```bash
# Benchmark recovery of 10,000 expired claims
musterbox storage fixtures generate --count 10000 --state CLAIMED
time musterbox storage recover

# Expected: < 1 second for 10K claims on modern hardware
```

## Recovery Failure Modes

| Failure                       | Detection                    | Response                  |
|-------------------------------|------------------------------|---------------------------|
| WAL recovery fails            | SQLite error on open         | MBX-STORAGE-042           |
| Recovery query fails          | SQL error during scan        | MBX-STORAGE-052           |
| Dead-letter insert fails      | Transaction failure          | Retry, then MBX-STORAGE-052 |
| Recovery timeout              | Elapsed > recovery_timeout   | Abort, MBX-STORAGE-052    |
| Database locked during recovery| SQLITE_BUSY                  | Retry with backoff        |

## Configuration

```rust
pub struct RecoveryConfig {
    /// Maximum retry count before dead-lettering expired claims
    pub max_retry_count: u32,

    /// Whether to verify fingerprints during recovery
    pub verify_fingerprints: bool,

    /// Whether to dead-letter corrupt records during recovery
    pub dead_letter_corrupt: bool,

    /// Maximum time allowed for recovery before aborting
    pub timeout: Duration,

    /// Batch size for processing expired claims
    pub batch_size: usize,
}

impl Default for RecoveryConfig {
    fn default() -> Self {
        Self {
            max_retry_count: 5,
            verify_fingerprints: false,
            dead_letter_corrupt: true,
            timeout: Duration::from_secs(30),
            batch_size: 100,
        }
    }
}
```

## Operator Checklist

After recovery completes:

- [ ] Check recovery metrics in logs
- [ ] Verify `musterbox storage smoke` passes
- [ ] Run `musterbox storage verify` if corruption was detected
- [ ] Monitor for recurring expired claims (may indicate worker stability issues)
- [ ] Check disk space if compaction was triggered
- [ ] Review dead-lettered events for patterns
