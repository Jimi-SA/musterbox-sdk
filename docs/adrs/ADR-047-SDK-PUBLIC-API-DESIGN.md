# ADR-047: Rust SDK Public API Design

## Status

Accepted

## Context

Game client developers need a stable, idiomatic Rust interface to interact with the MusterBox platform. The SDK must abstract over internal complexity (config, runtime, storage, transport, protocol) while providing a clear lifecycle, error handling, and observability.

## Decision

The public API is designed as a single entry-point struct `MusterBoxSdk` with a linear lifecycle:

```rust
// Initialize → Start → (submit_event | poll_events | tick) → Shutdown
```

- **`MusterBoxSdk`** wraps the validated config, runtime, storage, and transport layers.
- Methods return `Result<_, SdkError>` throughout — never panic (except documented preconditions).
- The SDK can be constructed from a `ValidatedConfig` only (forcing validation at the boundary).
- Owned types are used for all parameters; references are never held across await points.
- `SdkStatus` provides a snapshot of lifecycle state, session state, player context, and diagnostics.
- `ShutdownMode` supports graceful and forced shutdown.
- The SDK crate re-exports key types (`ValidatedConfig`, `UnvalidatedConfig`, `TickBudget`, `RuntimeMode`, etc.) so users depend only on `musterbox-sdk`.

**Lifecycle states:**

```text
Uninitialized → Initialized → Running → ShuttingDown → ShutDown
```

### Exported surface

- `MusterBoxSdk` — primary handle
- `SdkStatus`, `SdkLifecycleState` — status introspection
- `SessionStatus`, `PlayerContext` — session/player state
- `SdkError`, `SdkErrorCode` — typed errors (13 codes)
- `SdkEvent`, `PipelineEvent`, `LifecycleEvent`, `SessionEvent` — event types
- `ShutdownMode` — graceful/forced
- `TickBudget`, `TickResult` — tick control

## Consequences

- Single-responsibility struct is easy to document and test.
- Clear linear lifecycle prevents invalid state transitions.
- Users cannot construct invalid SDK instances (config must be validated).
- Re-exports minimize the public dependency graph.
- Adding new capabilities (e.g., `submit_events` batch) is a backward-compatible extension.

## Alternatives Considered

- **Trait-based API**: More flexible but harder to document and use; premature abstraction.
- **Builder pattern**: Adds complexity without clear benefit for a linear lifecycle.
- **async API throughout**: The SDK intentionally avoids async to simplify integration; async is handled internally.
