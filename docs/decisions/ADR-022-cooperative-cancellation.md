# ADR-022: Cooperative Cancellation

## Status

Accepted

## Context

The runtime manages multiple worker threads that process commands, handle I/O, and maintain internal state. When the runtime is shutting down — whether due to explicit user request, unrecoverable error, or engine lifecycle end — these workers must be stopped.

Forced thread termination (e.g., `pthread_cancel`, `thread::Thread::exit`) is dangerous and undefined behavior in most threading models. Workers may hold locks, be in the middle of mutating state, or have cleanup handlers that must run. Forced termination leads to resource leaks, corrupted state, and platform-specific undefined behavior.

The runtime must therefore use cooperative cancellation: workers check a cancellation flag at well-defined points and exit voluntarily when it is set.

## Decision

The runtime uses a **cooperative cancellation model** with a hierarchy of cancellation scopes:

### Cancellation Flag

1. A shared `AtomicBool` (or equivalent) is set when shutdown is initiated.
2. Workers check this flag at each iteration of their processing loop and at designated cancellation points.
3. Once the flag is set, no new commands are accepted by the command queue.

### Cancellation Points

Workers must check for cancellation at the following points:

- **Before processing each command.** If cancellation is set before a command begins, the command is not executed.
- **After each command completes.** The worker returns to the pool or exits.
- **During long-running operations.** Workers performing multi-step operations (e.g., batch processing) check cancellation between steps.
- **Before any blocking I/O.** If a worker is about to block on a network socket or file, it checks cancellation first (using non-blocking I/O with timeout, or explicit flag checks before `select`/`poll`).

Workers never check cancellation in the middle of a single atomic state mutation. All state changes are designed to be complete before the next cancellation check point.

### Shutdown Sequence

1. **Initiate:** `Runtime::shutdown()` sets the cancellation flag and closes the command queue to new entries.
2. **Drain (optional):** If configured with `graceful: true`, the runtime waits for in-flight commands to complete before stopping workers. If `graceful: false`, workers exit at their next cancellation point regardless of in-flight work.
3. **Join:** The runtime joins all worker threads with a configurable timeout.
4. **Timeout:** If a worker does not exit within the timeout, the runtime logs a warning and marks the worker as "stuck." The runtime does **not** forcibly kill the thread. The stuck worker is reported as an error (MBX-RUNTIME-012).
5. **Complete:** Once all workers have joined (or timed out), the runtime transitions to `Stopped`.

### Worker Cancellation Hierarchy

Cancellation propagates in a defined order:

1. **Optional workers** are cancelled first. These handle non-critical tasks (telemetry, analytics) and can be stopped immediately.
2. **Restartable workers** are cancelled next. These handle gameplay logic that can tolerate partial completion.
3. **Critical workers** are cancelled last and given the longest drain timeout. These handle session state and must complete their current operation.

The cancellation hierarchy ensures that non-critical work stops before critical work, allowing critical workers to finish their current operations with minimal interference.

### Adapter Notification

Before cancellation begins, the runtime calls `adapter.on_shutdown_initiated()`. This gives the engine a chance to prepare (e.g., stop sending new input, begin its own cleanup).

## Consequences

**Positive:**

- No forced thread termination means no undefined behavior, no resource leaks, and no corrupted state.
- Graceful shutdown with drain allows in-flight work to complete, preventing data loss.
- Cancellation hierarchy ensures critical work finishes before non-critical work.
- Timeout-based fallback prevents indefinite hangs if a worker is stuck.

**Negative:**

- Workers must be written to be cancellable. This requires discipline in the worker implementation: no long unbroken loops without cancellation checks.
- Long-running operations (e.g., large batch processing) may delay shutdown by up to the drain timeout.
- Stuck workers are detected but not forcibly killed, which means the process may hang if the drain timeout is too long or if a worker is stuck in an uninterruptible system call.

**Mitigations:**

- The SDK provides a `CancellationGuard` utility that workers can use to check cancellation at loop boundaries with minimal boilerplate.
- The drain timeout defaults to 5 seconds, which is long enough for normal operations but short enough to not hang the process.
- The stuck worker warning includes diagnostic information (worker ID, last known state) to aid debugging.
- Documentation emphasizes that workers must be written to be cancellable and provides patterns for common cases.
