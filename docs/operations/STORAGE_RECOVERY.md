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
  │ SELECT storage_id FROM sdk_event_journal          │
  │ WHERE state = 'claimed'                           │
  │   AND lease_expires_at IS NOT NULL                │
  │   AND lease_expires_at < :now_ms;                 │
  │                                                   │
  │ For each expired claim:                           │
  │   - Set state = 'pending'                         │
  │   - Clear lease_owner and lease_expires_at        │
  │ All updates happen in a single transaction.       │
  └──────────────────────┬──────────────────────────┘
                         │
                         ▼
  ┌─────────────────────────────────────────────────┐
  │ Phase 3: Ready                                   │
  │                                                   │
  │ Recovery complete. Resume normal operations.      │
  └─────────────────────────────────────────────────┘
```

## Expired Claim Recovery

### Underlying Operation

The storage layer exposes `EventJournal::recover_expired_claims(now_ms)`, which
finds every row in `claimed` state whose lease has expired and reverts it to
`pending` in a single transaction. Claims whose lease has not yet expired are
left untouched. Expired claims are always reverted to `pending`; retry budget
enforcement is a separate dead-letter concern handled by the event pipeline.

### Recovery Report

`recover_expired_claims` returns a `RecoveryReport`:

| Field              | Description                                    |
|--------------------|------------------------------------------------|
| `claims_inspected` | Rows scanned while in `claimed` state          |
| `claims_recovered` | Rows reverted from `claimed` to `pending`      |
| `claims_unchanged` | Rows left as-is (lease not expired, etc.)      |
| `failures`         | Rows that could not be processed               |
```

### Recovery Metrics

```
  ┌─────────────────────────────────────────────────┐
  │ RecoveryReport (returned by recover_expired_claims) │
  ├─────────────────────────────────────────────────┤
  │                                                   │
  │  claims_inspected:    7                           │
  │  claims_recovered:    7                           │
  │  claims_unchanged:    0                           │
  │  failures:            0                           │
  │                                                   │
  └─────────────────────────────────────────────────┘
```

## Manual Recovery

### Via CLI

```bash
# Recovery with verbose logging
RUST_LOG=musterbox_sdk::storage=debug musterbox storage recover --db ./data/musterbox.db

# Recovery on the live database path
musterbox storage recover --db ./data/musterbox.db
```

### Via API

```rust
use std::sync::Arc;
use musterbox_storage::journal::{EventJournal, SystemClock, StorageClock};
use musterbox_storage::sqlite::SqliteEventJournal;
use musterbox_storage::model::StorageConfig;

// Open (or create) the SQLite journal. Recovery runs automatically for
// expired claims whenever the SDK starts in threaded mode.
let journal = SqliteEventJournal::open(
    "./data/musterbox.db",
    StorageConfig::default(),
    Arc::new(SystemClock) as Arc<dyn StorageClock>,
)?;

// Manual recovery (e.g. after a worker crash in manual mode)
let report = journal.recover_expired_claims(now_ms)?;
println!("Recovered: {}", report.claims_recovered);
println!("Inspected: {}", report.claims_inspected);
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
use std::sync::Arc;
use musterbox_storage::journal::{EventJournal, ManualStorageClock, StorageClock};
use musterbox_storage::sqlite::SqliteEventJournal;
use musterbox_storage::model::{
    ClaimRequest, LeaseOwnerId, StorageConfig,
};

#[test]
fn test_claim_recovery_after_crash() {
    let clock: Arc<dyn StorageClock> = Arc::new(ManualStorageClock::new(1_000_000));
    let journal = SqliteEventJournal::open_memory(StorageConfig::default(), clock.clone()).unwrap();

    // Append events
    for i in 0..10 {
        let envelope = format!("{{\"seq\":{i}}}").into_bytes();
        journal
            .append(&format!("msg-{i}"), &envelope, "fingerprint", "fingerprint",
                    None, None, Some(i), Some("scope"), clock.now_ms())
            .unwrap();
    }

    // Claim half with a short lease
    let batch = journal
        .claim_pending(ClaimRequest {
            owner: LeaseOwnerId("worker-1".into()),
            maximum_events: 5,
            maximum_bytes: 1024 * 1024,
            lease_duration_secs: 1,
            now_ms: clock.now_ms(),
        })
        .unwrap();
    assert_eq!(batch.events_claimed, 5);

    // Advance time past the lease expiry
    clock.advance(2_000);

    // Simulate restart: recovery reverts the expired claims to pending
    let report = journal.recover_expired_claims(clock.now_ms()).unwrap();
    assert_eq!(report.claims_recovered, 5);

    // Verify events are PENDING again
    let batch2 = journal
        .claim_pending(ClaimRequest {
            owner: LeaseOwnerId("worker-2".into()),
            maximum_events: 10,
            maximum_bytes: 1024 * 1024,
            lease_duration_secs: 30,
            now_ms: clock.now_ms(),
        })
        .unwrap();
    assert_eq!(batch2.events_claimed, 10);
}
```

### Recovery Benchmark

```bash
# Load 10,000 deterministic test fixture events
musterbox storage fixtures --db ./bench.db --test-data
time musterbox storage recover --db ./bench.db

# Expected: < 1 second for 10K claims on modern hardware
```

## Recovery Failure Modes

| Failure                       | Detection                    | Response                  |
|-------------------------------|------------------------------|---------------------------|
| WAL recovery fails            | SQLite error on open         | MBX-STORAGE-003 (DatabaseOpenFailure) |
| Recovery transaction fails    | SQL error during scan/update | MBX-STORAGE-024 (TransactionFailure)  |
| Database locked during recovery | SQLITE_BUSY                | Retry with backoff        |

## Configuration

Recovery of expired claims is automatic and requires no configuration. Claim
lease durations are set per claim request (`ClaimRequest.lease_duration_secs`).
Retention and dead-letter policy are controlled by the event pipeline; see
`docs/integration/STORAGE_API_GUIDE.md` and
`docs/architecture/EVENT_JOURNAL_LIFECYCLE.md`.

## Operator Checklist

After recovery completes:

- [ ] Check recovery metrics in logs
- [ ] Verify `musterbox storage smoke` passes
- [ ] Run `musterbox storage verify` if corruption was detected
- [ ] Monitor for recurring expired claims (may indicate worker stability issues)
- [ ] Check disk space if compaction was triggered
- [ ] Review dead-lettered events for patterns
