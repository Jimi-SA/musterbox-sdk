# ADR-021: Manual and Threaded Runtime Modes

## Status

Accepted

## Context

The MusterBox SDK runtime must serve two distinct usage patterns:

1. **Threaded mode:** The runtime manages its own background thread pool and automatically drives the polling loop. This is the common case for production deployments where the runtime runs alongside a game engine and the integration only needs to call `poll()` each frame.

2. **Manual mode:** The runtime does not spawn or manage any threads. The caller is responsible for driving the update loop by calling `update()` at their own pace. This is essential for deterministic testing, where test harnesses must control the exact sequence and timing of operations.

Additionally, some game engines have their own threading models and prefer to manage worker threads themselves, or have strict lifecycle requirements around thread creation and destruction. Manual mode lets these engines integrate without fighting the runtime's thread management.

## Decision

The runtime supports two construction modes with shared lifecycle semantics:

### Threaded Mode (`Runtime::new_threaded(config)`)

1. The runtime spawns a background thread pool on construction.
2. A background polling thread calls `update()` at a configurable interval (default: 1ms tick).
3. The main-thread `poll()` method drains completed results and invokes adapter callbacks.
4. Shutdown stops the background thread and joins it before completing.
5. `poll()` must be called from the engine's main thread each frame.

### Manual Mode (`Runtime::new_manual(config)`)

1. No threads are spawned by the runtime.
2. The caller must call `update()` explicitly to drive command processing and worker execution.
3. The caller must call `poll()` explicitly to drain results and invoke adapter callbacks.
4. Order matters: `update()` then `poll()`, each frame or tick.
5. Shutdown simply marks the runtime as stopped; no thread join is needed.

### Shared Lifecycle Semantics

Both modes share the same:

- **State machine** (Constructed → Running → Stopping → Stopped).
- **Supervision model** (ADR-023).
- **Queue semantics** (ADR-020).
- **Cancellation behavior** (ADR-022).
- **Error code system** (MBX-RUNTIME-NNN).
- **Adapter contract** (adapter methods are always called from the thread that calls `poll()`).

The only differences are who drives the thread and when `update()` is called.

### Mode Selection

```rust
// Threaded
let runtime = Runtime::new_threaded(config, adapter);

// Manual
let runtime = Runtime::new_manual(config, adapter);
```

The mode is fixed at construction and cannot be changed at runtime.

## Consequences

**Positive:**

- Deterministic testing is fully supported: manual mode lets tests call `update()` / `poll()` in a controlled sequence, advance virtual time, and assert state without thread timing variability.
- Engine integrations that manage their own threads (e.g., custom engine architectures) can use manual mode without the runtime spawning threads they don't want.
- Shared lifecycle semantics mean the same state machine, supervision, and error handling logic is exercised in both modes, reducing the surface area for bugs.

**Negative:**

- Two modes double the testing surface: both threaded and manual paths must be tested.
- Manual mode shifts responsibility for threading to the caller, who must ensure `update()` and `poll()` are called regularly and from the correct thread.
- The shared state machine must handle the absence of a background thread gracefully (no join attempts in manual mode).

**Mitigations:**

- Manual mode is the primary test target, since it is deterministic. Threaded mode tests focus on thread lifecycle and timing sensitivity.
- The SDK provides a `ManualRuntime` helper that wraps the update/poll cycle with assertions for common test patterns.
- Documentation clearly states the caller's responsibilities in manual mode, including thread-safety requirements for `update()` and `poll()`.
