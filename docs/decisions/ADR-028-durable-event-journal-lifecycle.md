# ADR-028: Durable Event Journal Lifecycle

## Status

Accepted

## Date

2026-07-28

## Context

Events in the journal move through a lifecycle as they are appended, claimed,
processed, and finalized. Without explicit lifecycle management:

- Events can be claimed multiple times (duplicate delivery).
- Events can be lost if a worker crashes mid-processing.
- There is no audit trail of what happened to each event.
- Recovery procedures have no well-defined states to recover from.
- Concurrent workers may interfere with each other's claims.

We need an explicit, enforced lifecycle with well-defined states and
transitions to ensure correctness, safety, and recoverability.

## Decision

We define six explicit event states with an enforced transition matrix:

```
┌─────────────────────────────────────────────────────┐
│                  Event States                        │
├─────────────────────────────────────────────────────┤
│                                                       │
│  PENDING ──claim()──▶ CLAIMED                        │
│                         │                             │
│         ┌───────────────┼───────────────┐            │
│         │               │               │             │
│         ▼               ▼               ▼             │
│    ACKNOWLEDGED     REJECTED      DEAD_LETTER         │
│                                                       │
│  PENDING ──discard()──▶ DISCARDED                    │
│  CLAIMED ──discard()──▶ DISCARDED                    │
│                                                       │
│  CLAIMED ──(expired)──▶ PENDING (explicit recovery)  │
│                                                       │
└─────────────────────────────────────────────────────┘
```

### State Definitions

| State          | Description                                    |
|----------------|------------------------------------------------|
| PENDING        | Event appended, awaiting worker pickup         |
| CLAIMED        | Leased to a worker, actively being processed   |
| ACKNOWLEDGED   | Successfully processed. Terminal.              |
| REJECTED       | Permanently failed. Terminal.                  |
| DEAD_LETTER    | Permanently failed via explicit `dead_letter()`. Terminal. |
| DISCARDED      | Explicitly removed from processing. Terminal.  |

### Transition Rules

1. **PENDING → CLAIMED**: Only via `claim()` with atomic batch lease.
2. **CLAIMED → ACKNOWLEDGED**: Only via `acknowledge()` after success.
3. **CLAIMED → REJECTED**: Only via `reject()` for permanent failure.
4. **CLAIMED → DEAD_LETTER**: Only via `dead_letter()` (caller-initiated, e.g.
   `release_claim(false)` or explicit `dead_letter(...)`).
5. **PENDING → DISCARDED**: Only via `discard()` before processing.
6. **CLAIMED → DISCARDED**: Only via `discard()` to cancel processing.
7. **CLAIMED → PENDING**: Automatic on lease expiry (recovery).

All other transitions return `MBX-STORAGE-009` (Invalid State Transition).

### Enforcement

Transitions are enforced at the database level using conditional updates:

```sql
UPDATE events
SET state = :new_state,
    updated_at = datetime('now'),
    lease_expires = NULL
WHERE id = :event_id
  AND state = :expected_state;
```

If the `WHERE` clause matches zero rows (wrong current state), the update
returns no error but the caller receives `MBX-STORAGE-009`.

## Consequences

### Positive

- **Unambiguous lifecycle**: Every event has a clear, documented path from
  creation to terminal state. No implicit or magic transitions.
- **Audit trail**: State transitions are logged in the transition log table,
  providing a complete history for debugging and compliance.
- **Safe concurrency**: Atomic claim operations prevent duplicate delivery.
  Conditional updates prevent race conditions.
- **Recovery clarity**: Recovery procedures operate on well-defined states.
  Expired claims are CLAIMED → PENDING, not an ad-hoc fixup.
- **Terminal state immutability**: Once an event reaches a terminal state,
  it cannot be modified. This simplifies reasoning about data consistency.

### Negative

- **Six states vs. simpler models**: A simpler model (e.g., pending/done)
  would be easier to implement but would not support retry, dead-lettering,
  or audit trails. The complexity is justified by operational needs.
- **Transition matrix documentation**: The valid transitions must be
  documented and tested exhaustively. Six states with seven transitions
  requires 36 transition tests (6×6 matrix).
- **State encoding in database**: States are stored as strings for readability.
  This costs slightly more space than integers but improves debugging.

### Risks

- **Invalid transitions in production**: If a bug allows an invalid transition,
  the event could become stuck. Mitigation: comprehensive test coverage of
  all invalid transitions, and `musterbox storage verify` checks state
  consistency.
- **Recovery complexity**: The recovery procedure must handle all terminal
  states correctly. Mitigation: recovery operates only on CLAIMED events,
  which is a single well-understood case.
