# ADR-038: Explicit WebSocket Connection State Machine

## Status

Accepted

## Date

2026-07-29

## Context

The MusterBox SDK's WebSocket connection moves through several distinct phases
over its lifetime: connecting, connected, reconnecting, backoff, and permanent
failure. Without an explicit state machine, connection management logic tends to
scatter ad-hoc boolean flags and mutable counters across the codebase, leading
to:

- **Race conditions**: Multiple tasks may attempt to connect or disconnect
  simultaneously, producing inconsistent states.
- **Unreachable states**: Certain combinations of flags (e.g., `is_connected =
  false` but `has_reconnect_failed = true` while `backoff_in_progress = false`)
  may represent logical impossibilities that are not enforced.
- **Missing transitions**: Edge cases (e.g., disconnect during backoff) may
  not be handled because they are not explicitly modeled.
- **Testing difficulty**: Without an explicit state representation, tests
  cannot assert "the connection is in state X" — they can only probe
  heuristics.

## Decision

The WebSocket connection is governed by an explicit state machine with the
following states and transitions:

### States

```
                    ┌──────────────┐
                    │   Disconnected│
                    └──────┬───────┘
                           │ connect()
                           v
                    ┌──────────────┐
           ┌───────│  Connecting   │
           │       └──────┬───────┘
           │              │ success
           │              v
           │       ┌──────────────┐
           │       │  Connected   │
           │       └──────┬───────┘
           │              │ disconnect / error
           │              v
           │       ┌──────────────┐
           │       │ Disconnecting │
           │       └──────┬───────┘
           │              │ done
           │              v
           │       ┌──────────────┐
           │       │  Disconnected │
           │       └──────┬───────┘
           │              │ should_reconnect()
           │              v
           │       ┌──────────────┐
           │       │   Backoff     │
           │       └──────┬───────┘
           │              │ timer expires
           │              v
           └─────── Connecting
```

### Rust Representation

```rust
#[derive(Debug, Clone, PartialEq)]
pub enum ConnectionState {
    Disconnected,
    Connecting { attempt: u32 },
    Connected { since: Instant },
    Disconnecting { reason: DisconnectReason },
    Backoff { until: Instant, attempt: u32 },
    PermanentlyFailed { reason: String },
}

#[derive(Debug, Clone, PartialEq)]
pub enum DisconnectReason {
    RemoteClose { code: u16, reason: String },
    Error { source: Box<dyn std::error::Error + Send> },
    Manual,
    CredentialExpired,
}
```

### Transition Rules

1. **Disconnected → Connecting**: Called by the connection supervisor when a
   connection attempt should begin.
2. **Connecting → Connected**: WebSocket handshake succeeds.
3. **Connecting → Backoff**: Handshake fails. Increments attempt counter.
4. **Connected → Disconnecting**: Any disconnect trigger (remote close, local
   close, protocol error, credential expiry).
5. **Disconnecting → Disconnected**: Cleanup of resources completes.
6. **Disconnected → Backoff**: Connection supervisor decides to retry based on
   retry policy.
7. **Backoff → Connecting**: Backoff timer expires.
8. **Any → PermanentlyFailed**: Retry budget exhausted (max attempts or max
   elapsed time exceeded). Terminal state.

### Illegal Transitions (Compiler-Enforced Where Possible)

- `Connected → Connecting`: Must go through Disconnecting first.
- `Backoff → Connected`: Must go through Connecting first.
- Disconnecting while already Disconnecting is a no-op.
- Any operation in PermanentlyFailed is rejected.

### Enforcement via Typestate (Future Work)

If the state machine proves performance-critical, consider enforcing transitions
at the type level:

```rust
pub struct Disconnected;
pub struct Connecting { attempt: u32 }
pub struct Connected { since: Instant }
pub struct Backoff { until: Instant, attempt: u32 }
pub struct PermanentlyFailed;

pub struct Connection<S> {
    inner: WebSocketStream,
    state: PhantomData<S>,
}
```

For now, runtime enforcement via a single `ConnectionState` enum suffices.

## Consequences

### Positive

- **All states are explicit**: There is no implicit "half-connected" or
  "sort-of-disconnected" state. Every condition the system can be in is
  represented.
- **Legal transitions are documented**: The state diagram serves as both
  documentation and the implementation guide.
- **Race condition elimination**: The state machine itself serializes
  transitions. State changes are atomic and guarded by a single lock.
- **Testability**: Tests can assert the exact state of the connection:
  `assert_eq!(conn.state(), ConnectionState::Connected { .. })`.
- **Observability**: Metrics and logging can export the state machine state
  directly, making debugging connection issues straightforward.
- **Graceful degradation**: Backoff and PermanentFailure states let the
  system degrade predictably rather than spinning or crashing.

### Negative

- **Single state lock**: All state transitions go through one lock (e.g.,
  `RwLock<ConnectionState>`). Under contention this could become a bottleneck.
  Mitigation: lock hold times are measured in nanoseconds (enum swap).
- **State explosion**: If too many substates are added (e.g., per-channel
  connection state), the state machine becomes unwieldy. Mitigation: keep the
  state machine scoped to connection lifecycle only.
- **Learning curve**: New contributors must understand the state machine before
  working on connection code.

### Risks

- **Stale state**: If the state machine is updated from multiple tasks without
  proper synchronization, transitions could be lost. Mitigation: all state
  transitions go through a single `transition()` method that acquires a write
  lock and validates the transition.
- **Unhandled transitions**: Adding new states in the future may leave some
  transition paths unhandled. Mitigation: transition validation uses a
  `match` with exhaustive arms, and the compiler flags missing cases.
