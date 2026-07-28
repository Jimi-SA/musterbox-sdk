# ADR-020: Bounded Command and Event Queues

## Status

Accepted

## Context

The runtime communicates between the main thread and worker threads through two primary channels: a command queue (main thread enqueues commands for workers to process) and an event queue (workers enqueue results/events for the main thread to consume). The design of these queues has direct implications for memory safety, backpressure behavior, and failure modes.

Unbounded queues are the default choice in many producer-consumer implementations, but they introduce unbounded memory growth under load. If a worker produces events faster than the main thread consumes them (e.g., the engine is lagging or `poll()` is not being called), an unbounded queue will consume memory indefinitely until the process is killed by the OS. Conversely, if the main thread enqueues commands faster than workers process them, command memory grows without bound.

Silent data loss (dropping messages when the queue is full) is another failure mode to avoid. In a networked game runtime, a dropped command might mean a missed state transition, a lost player action, or an inconsistent view of the world.

## Decision

Both command and event queues are **bounded with explicit overload semantics**.

1. **Fixed capacity at construction.** Each queue is created with a maximum capacity specified at runtime construction time. Reasonable defaults are provided (e.g., 4096 entries), but the value is configurable.

2. **Blocking with timeout on enqueue.** When a queue is full, the producing thread blocks for a configurable timeout period waiting for space. If the timeout expires, the enqueue call returns an `Overloaded` error. This is never silent — the caller always knows.

3. **Overflow is an error, not a silent drop.** The runtime distinguishes between "queue full, try again" (backpressure) and "queue full, this is a system overload" (error). Both are surfaced to the caller:
   - `Err(QueueOverloaded)` for the command queue — the engine should retry or present an overload state.
   - `Err(QueueOverloaded)` for the event queue — the runtime logs a warning and the adapter must handle it during `poll()`.

4. **No silent command loss.** Commands that cannot be enqueued are never silently discarded. The caller receives an error and may decide to retry, buffer locally, or report the overload. This is critical for correctness: game state mutations must not disappear.

5. **Metrics are exposed.** Each queue tracks and exposes current fill level, peak fill level, and total overload count. These are accessible for monitoring and diagnostics.

6. **Poison-pill messages are not used.** The runtime does not use sentinel values to signal shutdown through the queue. Shutdown is handled through the cancellation mechanism (ADR-022).

## Consequences

**Positive:**

- Memory usage is bounded and predictable. The runtime cannot grow memory usage unboundedly regardless of load.
- Overload is explicit and observable. Operators and developers can monitor queue fill levels and react before they hit capacity.
- No silent data loss: correctness is preserved under overload conditions.
- Timeout-based backpressure prevents deadlocks while still providing responsiveness.

**Negative:**

- Bounded queues require tuning. The default capacity may not be appropriate for all workloads. Too small: frequent overload errors. Too large: wasted memory.
- Blocking with timeout introduces latency spikes for producers when the queue is near capacity.
- The overload error handling adds complexity to both the runtime and integration code.

**Mitigations:**

- Default queue sizes are chosen based on typical game workloads and validated with benchmarks.
- Queue capacity is exposed as a configuration parameter with documentation on sizing guidance.
- Overload metrics and logging provide early warning before hard limits are hit.
- The runtime logs a warning when queue fill level exceeds 80% capacity, giving operators time to react.
