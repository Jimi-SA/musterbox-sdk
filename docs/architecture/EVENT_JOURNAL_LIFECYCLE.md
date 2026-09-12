# Event Journal Lifecycle

## Overview

Every event in the journal follows a strict lifecycle with six explicit states.
Transitions are enforced by the backend — invalid transitions return
`MBX-STORAGE-009` (InvalidStateTransition). This guarantees an unambiguous
audit trail and safe concurrent access.

## State Diagram

```
                          ┌──────────────┐
                          │              │
               ┌────────▶│   PENDING     │◀───────────────┐
               │          │              │                 │
               │          └──────┬───────┘                 │
               │                 │                         │
               │                 │ claim_pending() │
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
| `DEAD_LETTER`  | Permanently failed via explicit `dead_letter()`. Terminal. |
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

* `claim_pending(ClaimRequest)` transitions PENDING → CLAIMED
  Expired claims revert CLAIMED → PENDING (recovery, not a user action)
```

## Transition Rules

### PENDING → CLAIMED

- **Trigger**: `claim_pending(ClaimRequest)` called by a transport worker.
- **Mechanism**: Atomic `SELECT ... FOR UPDATE` (SQLite) or CAS (memory).
- **Lease duration**: Configurable via `ClaimRequest.lease_duration_secs`,
  default 30 seconds.
- **Atomicity**: The claim is atomic — a batch of events transitions together.
  If any event in the batch cannot be claimed, the entire batch fails and the
  worker receives `MBX-STORAGE-013` (ClaimConflict).

### CLAIMED → ACKNOWLEDGED

- **Trigger**: `acknowledge(event_id)` called after successful delivery.
- **Precondition**: Event must be in `CLAIMED` state with a valid lease.
- **Effect**: Event marked as terminal. Index entry updated.
- **Idempotency**: Acknowledging an already-acknowledged event is a no-op.

### CLAIMED → REJECTED

- **Trigger**: `reject(RejectRequest)` called for permanent delivery failure.
- **Precondition**: Event must be in `CLAIMED` state.
- **Effect**: Event marked as terminal with rejection reason in metadata.
- **Use case**: Recipient address invalid, message format rejected.

### CLAIMED → DEAD_LETTER

- **Trigger**: `dead_letter(storage_id, error_code, error_message, now_ms)`
  called by the owning worker (caller-initiated — the storage layer never
  dead-letters automatically).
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

### CLAIMED → PENDING (Recovery)

- **Trigger**: Lease expires without acknowledge/reject/dead_letter.
- **Mechanism**: `recover_expired_claims(now_ms)` reverts every row whose
  `lease_expires_at` has passed back to `PENDING`, clearing the lease owner
  and expiry. Recovery is **not automatic** in any runtime mode — the caller
  invokes it (via the pipeline `recover_expired_claims()` or CLI).
- **Effect**: Event reverts to `PENDING`; the claim is made available for the
  next worker. Retry-budget enforcement is a separate dead-letter concern
  handled by the event pipeline, not by recovery.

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
  Worker calls claim_pending(10)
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
  │ Recovery         │
  │ (explicit call:  │
  │  recover_expired │
  │  _claims)        │
  └────────┬────────┘
           │
           │ WHERE state = 'claimed'
           │   AND lease_expires_at < :now_ms
           │
           ▼
  ┌─────────────────┐
  │ Events 42-51     │
  │ state: PENDING   │
  │ lease cleared    │
  └─────────────────┘
```

## EventRecord Schema

The SQLite journal stores each event in `sdk_event_journal` (see
`crates/musterbox-storage/src/sqlite.rs`):

```
┌──────────────────────────────────────────────────┐
│  sdk_event_journal                                │
├──────────────────────────────────────────────────┤
│  storage_id:          INTEGER (PK, AUTOINCREMENT) │
│  message_id:          TEXT (UNIQUE)               │
│  content_fingerprint: TEXT                        │
│  envelope_fingerprint:TEXT                        │
│  session_id:          TEXT                        │
│  game_id:             TEXT                        │
│  sequence_number:     INTEGER                     │
│  sequence_scope:      TEXT                        │
│  state:               TEXT (pending/claimed/…)    │
│  attempt_count:       INTEGER                     │
│  created_at:          INTEGER (ms)                │
│  persisted_at:        INTEGER (ms)                │
│  lease_owner:         TEXT                        │
│  lease_expires_at:    INTEGER (ms)                │
│  last_error_code:     TEXT                        │
│  last_error_message:  TEXT                        │
│  canonical_envelope:  BLOB                        │
└──────────────────────────────────────────────────┘
```

## Ordering Guarantees

- Events are appended in monotonic `storage_id` order.
- Within a single `EventJournal`, events for the same scope are delivered in
  append order.
- Cross-scope ordering is not guaranteed.
- Compaction may remove terminal events but never reorders remaining ones.

## Error States

| Condition              | Error Code          | Action                    |
|------------------------|---------------------|---------------------------|
| Invalid transition     | MBX-STORAGE-009     | Return error, no mutation |
| Concurrent claim       | MBX-STORAGE-013     | Return conflict error     |
| Lease expired          | Explicit recovery   | `recover_expired_claims` reverts to PENDING |
| Corrupt record         | MBX-STORAGE-018     | Increment `corruption_count`; surface via `health()` |
