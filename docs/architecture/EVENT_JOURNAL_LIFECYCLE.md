# Event Journal Lifecycle

## Overview

Every event in the journal follows a strict lifecycle with six explicit states.
Transitions are enforced by the backend — invalid transitions return
`MBX-STORAGE-010` (Invalid State Transition). This guarantees an unambiguous
audit trail and safe concurrent access.

## State Diagram

```
                          ┌──────────────┐
                          │              │
               ┌────────▶│   PENDING     │◀───────────────┐
               │          │              │                 │
               │          └──────┬───────┘                 │
               │                 │                         │
               │                 │ claim()                 │
               │                 ▼                         │
               │          ┌──────────────┐                 │
               │          │              │                 │
               │          │   CLAIMED    │    lease        │
               │          │              │    expires      │
               │          └──┬───┬───┬───┘                 │
               │             │   │   │                     │
               │     ┌───────┘   │   └────────┐           │
               │     │           │            │           │
               │     ▼           ▼            ▼           │
               │ ┌────────┐ ┌────────┐ ┌───────────┐     │
               │ │  ACK   │ │REJECT  │ │DEAD_LETTER│     │
               │ │        │ │        │ │           │     │
               │ └────────┘ └────────┘ └───────────┘     │
               │                                         │
               │     discard() at any non-terminal state  │
               │                                          │
               │          ┌──────────────┐                │
               └─────────▶│  DISCARDED   │◀───────────────┘
                          │              │
                          └──────────────┘
```

## State Definitions

| State          | Description                                          |
|----------------|------------------------------------------------------|
| `PENDING`      | Event appended, awaiting processing. Default state.  |
| `CLAIMED`      | Leased to a worker for transport delivery.           |
| `ACKNOWLEDGED` | Successfully delivered and confirmed. Terminal.      |
| `REJECTED`     | Permanent delivery failure. Terminal.                |
| `DEAD_LETTER`  | Failed after max retries. Terminal.                  |
| `DISCARDED`    | Explicitly removed from active processing. Terminal. |

## Transition Matrix

```
FROM \ TO        PENDING  CLAIMED  ACKNOWLEDGED  REJECTED  DEAD_LETTER  DISCARDED
─────────────────────────────────────────────────────────────────────────────────────
PENDING            -       Y*         -            -          -           Y
CLAIMED            Y        -         Y            Y          Y           Y
ACKNOWLEDGED       -        -          -            -          -           -
REJECTED           -        -          -            -          -           -
DEAD_LETTER        -        -          -            -          -           -
DISCARDED          -        -          -            -          -           -

* claim() transitions PENDING → CLAIMED
  Expired claims revert CLAIMED → PENDING (automatic, not a user action)
```

## Transition Rules

### PENDING → CLAIMED

- **Trigger**: `claim(batch_size)` called by a transport worker.
- **Mechanism**: Atomic `SELECT ... FOR UPDATE` (SQLite) or CAS (memory).
- **Lease duration**: Configurable via `LeaseDuration`, default 30 seconds.
- **Atomicity**: The claim is atomic — a batch of events transitions together.
  If any event in the batch cannot be claimed, the entire batch fails and the
  worker receives `MBX-STORAGE-020` (Claim Conflict).

### CLAIMED → ACKNOWLEDGED

- **Trigger**: `acknowledge(event_id)` called after successful delivery.
- **Precondition**: Event must be in `CLAIMED` state with a valid lease.
- **Effect**: Event marked as terminal. Index entry updated.
- **Idempotency**: Acknowledging an already-acknowledged event is a no-op.

### CLAIMED → REJECTED

- **Trigger**: `reject(event_id)` called for permanent delivery failure.
- **Precondition**: Event must be in `CLAIMED` state.
- **Effect**: Event marked as terminal with rejection reason in metadata.
- **Use case**: Recipient address invalid, message format rejected.

### CLAIMED → DEAD_LETTER

- **Trigger**: `dead_letter(event_id)` called after max retry attempts.
- **Precondition**: Event must be in `CLAIMED` state.
- **Effect**: Event marked as terminal. Included in health report as failures.
- **Use case**: Network unreachable after N attempts, timeout exceeded.

### CLAIMED → DISCARDED

- **Trigger**: `discard(event_id)` called by runtime or operator.
- **Precondition**: Event must be in `CLAIMED` or `PENDING` state.
- **Effect**: Event marked as terminal. No delivery attempted.

### PENDING → DISCARDED

- **Trigger**: `discard(event_id)` called before processing.
- **Precondition**: Event must be in `PENDING` state.
- **Use case**: Orphaned events from cancelled conversations.

### CLAIMED → PENDING (Automatic)

- **Trigger**: Lease expires without acknowledge/reject/dead_letter.
- **Mechanism**: Background recovery scans for expired claims.
- **Effect**: Event reverts to `PENDING` with incremented retry counter.
- **Max retries**: After `max_retry_count` expirations, transitions to
  `DEAD_LETTER` automatically.

## Terminal States

Once an event reaches `ACKNOWLEDGED`, `REJECTED`, `DEAD_LETTER`, or
`DISCARDED`, no further transitions are possible. Terminal states are
immutable.

```
┌─────────────────────────────────────────┐
│           Terminal States               │
│                                         │
│  ┌─────────────┐  ┌──────────────┐     │
│  │ ACKNOWLEDGED │  │   REJECTED   │     │
│  └─────────────┘  └──────────────┘     │
│  ┌─────────────┐  ┌──────────────┐     │
│  │ DEAD_LETTER  │  │  DISCARDED   │     │
│  └─────────────┘  └──────────────┘     │
└─────────────────────────────────────────┘
```

## Lease Expiration Flow

```
  Worker calls claim(10)
          │
          ▼
  ┌─────────────────┐
  │ Events 42-51     │
  │ state: CLAIMED   │
  │ lease_expires: T │
  └────────┬────────┘
           │
           │ ... worker crashes ...
           │
           ▼
  ┌─────────────────┐
  │ Recovery scan    │
  │ (on startup or   │
  │  background)     │
  └────────┬────────┘
           │
           │ WHERE state = CLAIMED
           │   AND lease_expires < NOW()
           │
           ▼
  ┌─────────────────┐
  │ Events 42-51     │
  │ state: PENDING   │
  │ retry_count += 1 │
  └─────────────────┘
```

## EventRecord Schema

```
┌──────────────────────────────────────────────────┐
│                  EventRecord                      │
├──────────────────────────────────────────────────┤
│  id:            EventId          (PRIMARY KEY)    │
│  state:         EventState       (indexed)        │
│  kind:          EventKind        (indexed)        │
│  conversation:  ConversationId   (indexed)        │
│  created_at:    Timestamp        (indexed)        │
│  updated_at:    Timestamp                         │
│  lease_expires: Option<Timestamp>                 │
│  retry_count:   u32                               │
│  fingerprint:   [u8; 32]                         │
│  envelope_len:  u32                               │
│  envelope:      Vec<u8>          (canonical)      │
│  metadata:      JsonBlob                          │
└──────────────────────────────────────────────────┘
```

## Ordering Guarantees

- Events are appended in monotonic `EventId` order.
- Within a single `EventJournal`, events for the same conversation are
  delivered in append order.
- Cross-conversation ordering is not guaranteed.
- Compaction may remove acknowledged events but never reorders remaining ones.

## Error States

| Condition              | Error Code          | Action                    |
|------------------------|---------------------|---------------------------|
| Invalid transition     | MBX-STORAGE-010     | Return error, no mutation |
| Lease expired          | Auto-recovery       | Revert to PENDING         |
| Concurrent claim       | MBX-STORAGE-020     | Return conflict error     |
| Corrupt record         | MBX-STORAGE-040     | Mark DEAD_LETTER          |
