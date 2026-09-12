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

1. **Atomic batch claim**: `claim_pending(ClaimRequest)` atomically selects up
   to N PENDING events and transitions them to CLAIMED in a single transaction.
2. **Time-bounded lease**: Each claim records a `lease_expires` timestamp.
   If the worker does not acknowledge before expiry, the lease is forfeit.
3. **Automatic expiry recovery**: `recover_expired_claims(now_ms)` scans for
   expired claims and reverts them to PENDING, clearing the lease.
4. **Attempt tracking**: The `attempt_count` field increments on each claim.
   Dead-lettering is **caller-driven**: the storage layer never dead-letters
   automatically. A worker that exhausts its own delivery budget calls
   `release_claim(reschedule: false)` or `dead_letter(...)` explicitly.

### Lease Lifecycle

```
  claim_pending(maximum_events)
       │
       ▼
  ┌──────────────────────┐
  │ Atomic batch select   │
  │ SELECT ... WHERE      │
  │   state = 'pending'   │
  │ LIMIT :maximum_events │
  │ FOR UPDATE            │
  │                       │
  │ UPDATE events         │
  │ SET state = 'claimed',│
  │   lease_expires_at =  │
  │   NOW + :lease_secs   │
  │ WHERE id IN (...)     │
  └──────────┬───────────┘
             │
             ▼
  ┌──────────────────────┐
  │ Return ClaimedBatch   │
  │ with claimed events   │
  │ and byte totals       │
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
   │        │  │ recover        │
   └────────┘  │ CLAIMED→PENDING│
               └────────────────┘
```

### Lease Configuration

Lease duration is set per claim request via `ClaimRequest.lease_duration_secs`:

```rust
pub struct ClaimRequest {
    pub owner: LeaseOwnerId,
    pub maximum_events: usize,
    pub maximum_bytes: usize,
    pub lease_duration_secs: u64,
    pub now_ms: u64,
}

pub struct ClaimedBatch {
    pub events: Vec<StoredEvent>,
    pub total_bytes: usize,
    pub events_claimed: usize,
}
```

A claimed event carries the lease fields `lease_owner` and
`lease_expires_at`; expiry is detected and reverted by
`recover_expired_claims(now_ms)`.

## Consequences

### Positive

- **No duplicate delivery**: Atomic claim ensures exactly one worker holds
  each event at any time.
- **Crash recovery**: Expired claims are detected and reverted by
  `recover_expired_claims`. No events are permanently lost due to worker
  crashes.
- **Bounded retries**: The attempt budget prevents infinite retry loops.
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
