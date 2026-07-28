# ADR-025: Polling Instead of Callbacks

## Status

Accepted

## Context

Game engines have strict thread-affinity requirements. In Unity, all MonoBehaviour methods, scene access, and most API calls must happen on the main thread. In Godot, the scene tree is only accessible from the main thread. Similar constraints exist in Unreal Engine (game thread), Defold, and other engines.

A callback-based design — where the runtime invokes user-provided functions from worker threads — would violate these thread-affinity requirements. If a worker thread tries to call into the engine (e.g., to update a transform, spawn an entity, or play a sound), the engine may crash, corrupt state, or exhibit undefined behavior.

The runtime must never call engine code from worker threads. The only safe point to call engine code is from the main thread, at a time the engine controls.

## Decision

The runtime uses a **polling model** instead of callbacks. The engine calls into the runtime on its own schedule, and the runtime responds synchronously.

### Polling Contract

1. **Engine calls `poll()` each frame.** The engine's main loop calls `runtime.poll()` once per frame (or at whatever frequency the engine prefers). This is the only point where the runtime invokes adapter methods.

2. **`poll()` is synchronous and bounded.** When `poll()` is called, it:
   - Drains the event queue (completed worker results, server events).
   - Invokes adapter methods for each event.
   - Returns within a configurable time budget (default: 2ms per frame).
   - If the time budget is exceeded, remaining events are deferred to the next frame.

3. **No callbacks from worker threads.** Workers never call adapter methods. They enqueue results into the event queue. Results are dequeued and processed only during `poll()` on the main thread.

4. **No arbitrary code execution.** The runtime never spawns tasks on the main thread, never posts to the main-thread dispatcher, and never hooks into the engine's update loop. The engine drives the runtime, not the other way around.

### Adapter Pattern

The adapter is the bridge between protocol-level events and engine operations. It is called only during `poll()`:

```rust
trait Adapter {
    fn on_player_joined(&mut self, player: &PlayerInfo);
    fn on_state_update(&mut self, update: &StateUpdate);
    fn on_error(&mut self, error: RuntimeError);
    fn on_shutdown_initiated(&mut self);
    // ... etc.
}
```

All adapter methods are called from the thread that calls `poll()`. If the engine calls `poll()` from the main thread, all adapter calls happen on the main thread. This is the engine integration's contract.

### Future Adapter Event Dispatch

The polling model supports future extension:

- **Deferred events.** If an event arrives when the adapter is not ready to handle it (e.g., during a scene transition), the adapter can return `EventStatus::Deferred` and the runtime will re-deliver it on the next `poll()`.
- **Event batching.** The runtime can batch multiple events into a single adapter call (e.g., `on_batch_state_updates(&mut self, updates: &[StateUpdate])`) to reduce per-event overhead.
- **Priority levels.** Events can be tagged with priority (critical, normal, low), and `poll()` processes critical events first within the time budget.

### Error Handling in Poll

If an adapter method panics:

1. The panic is caught by the runtime's panic boundary (ADR-026).
2. The event that caused the panic is logged and dropped.
3. `poll()` continues processing remaining events.
4. The panic is reported to the adapter via `on_adapter_panic()` if possible.

Adapter panics never crash the engine. The runtime contains them.

## Consequences

**Positive:**

- Thread-affinity requirements are satisfied: all engine interaction happens on the main thread.
- The engine controls when and how often the runtime is polled, fitting naturally into any game loop architecture.
- No callback registration, no lifetime management for callbacks, no concerns about callback execution context.
- Polling is deterministic: calling `poll()` twice with the same input produces the same output.
- Time-budgeted `poll()` prevents the runtime from stalling the engine.

**Negative:**

- There is at least one frame of latency between a worker completing an event and the engine seeing it. In most games (running at 30-60+ FPS), this is negligible.
- The engine must remember to call `poll()` each frame. If the engine skips frames (e.g., during a loading screen), events queue up and must be processed later.
- Time-budgeted processing means events may be deferred across multiple frames under heavy load.

**Mitigations:**

- The SDK provides engine-specific integration examples that show the correct `poll()` call site (e.g., Unity `Update()`, Godot `_process()`).
- The SDK logs a warning if `poll()` has not been called for more than a configurable interval (default: 100ms), detecting cases where the engine forgot to poll.
- Event deferral across frames is bounded: events older than a configurable staleness threshold (default: 5 seconds) are discarded with a warning.
