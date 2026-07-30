# ADR-029: Atomic Leases for Transport

## Status

Accepted

## Date

2026-07-28

## Context

The MusterBox SDK will eventually support transport workers that deliver events
to backends (MQTT, HTTP, etc.). These workers need to:

1. Pick up unprocessed events from the journal.
2. Prevent multiple workers from processing the same event.
3. Handle worker crashes without losing events.
4. Limit the number of retry attempts per event.
5. Bound the time a worker can hold an event without acknowledging.

Without a lease mechanism:

- Multiple workers could claim the same event (duplicate delivery).
- A crashed worker's events would be stuck in CLAIMED state forever.
- There is no timeout for unacknowledged events.
- Retry limits are not enforced.

## Decision

We implement an atomic lease (claim) system for the transport layer:

### Lease Semantics

1. **Atomic batch claim**: `claim(N)` atomically selects up to N PENDING
   events and transitions them to CLAIMED in a single transaction.
2. **Time-bounded lease**: Each claim records a `lease_expires` timestamp.
   If the worker does not acknowledge before expiry, the lease is forfeit.
3. **Automatic expiry recovery**: On startup or periodically, the recovery
   procedure scans for expired claims and reverts them to PENDING.
4. **Bounded retries**: Each time a claim expires and is reverted, the
   event's `retry_count` increments. After `max_retry_count` expirations,
   the event is dead-lettered.

### Lease Lifecycle

```
  claim(batch_size)
       │
       ▼
  ┌──────────────────────┐
  │ Atomic batch select   │
  │ SELECT ... WHERE      │
  │   state = 'PENDING'   │
  │ LIMIT :batch_size     │
  │ FOR UPDATE            │
  │                       │
  │ UPDATE events         │
  │ SET state = 'CLAIMED',│
  │   lease_expires = NOW │
  │   + :lease_duration   │
  │ WHERE id IN (...)     │
  └──────────┬───────────┘
             │
             ▼
  ┌──────────────────────┐
  │ Return Vec<Lease>     │
  │ with event_ids and    │
  │ expiry timestamps     │
  └──────────┬───────────┘
             │
     ┌───────┴───────┐
     │               │
     ▼               ▼
  ┌────────┐  ┌────────────────┐
  │ Worker │  │ Worker crashes  │
  │ ack()  │  │ (no ack)       │
  └────┬───┘  └───────┬────────┘
       │              │
       ▼              ▼
  ┌────────┐  ┌────────────────┐
  │ DONE   │  │ Lease expires  │
  │        │  │ auto-recover   │
  └────────┘  │ CLAIMED→PENDING│
              │ retry_count++  │
              └────────────────┘
```

### Lease Configuration

```rust
pub struct LeaseDuration(pub Duration);

impl LeaseDuration {
    pub const SHORT: Self = Self(Duration::from_secs(15));
    pub const DEFAULT: Self = Self(Duration::from_secs(30));
    pub const LONG: Self = Self(Duration::from_secs(120));
}

pub struct ClaimRequest {
    pub batch_size: usize,
    pub lease_duration: LeaseDuration,
}

pub struct Lease {
    pub event_id: EventId,
    pub expires_at: Timestamp,
}
```

## Consequences

### Positive

- **No duplicate delivery**: Atomic claim ensures exactly one worker holds
  each event at any time.
- **Crash recovery**: Expired claims are automatically detected and reverted.
  No events are permanently lost due to worker crashes.
- **Bounded retries**: The retry counter prevents infinite retry loops.
  Events that repeatedly fail are dead-lettered for investigation.
- **Configurable timeouts**: Lease duration can be tuned per use case.
  Short leases for fast processing, long leases for slow backends.
- **Simple mental model**: Claim → process → acknowledge is a clear
  request-response pattern.

### Negative

- **Lease granularity**: Events are claimed in batches, not individually.
  This is a deliberate tradeoff — batch claims are more efficient but
  mean a crashed worker holds up its entire batch until lease expiry.
- **Expiry window**: There is a window between worker crash and lease expiry
  during which events are unavailable. This is bounded by lease duration.
- **No preemption**: A worker holding a lease cannot be forced to release it.
  The only mechanism is lease expiry.

### Risks

- **Clock skew**: Lease expiry relies on the system clock. If the clock
  jumps forward, leases may appear expired prematurely. Mitigation: use
  monotonic clocks where possible, and allow configurable clock tolerance.
- **Recovery storms**: If many claims expire simultaneously (e.g., after a
  power outage), recovery may process thousands of events at once.
  Mitigation: batch recovery with configurable batch sizes.
