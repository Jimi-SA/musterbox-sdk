# MusterBox SDK Runtime Panic Containment

## Overview

Worker threads execute arbitrary user-provided logic (through the command processing pipeline). A panic in a worker thread must not crash the engine, corrupt shared state, or leave the runtime in an inconsistent condition. The runtime implements a multi-layered panic containment strategy to ensure that panics are isolated, diagnosed, and recovered from.

## Panic Containment Layers

### Layer 1: Worker-Level Catch

Every worker thread wraps its main loop in a panic catcher:

```rust
// Simplified worker loop
std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
    loop {
        if cancellation_flag.load(Ordering::Acquire) { break; }
        match command_queue.dequeue() {
            Some(cmd) => process_command(cmd),
            None => thread::yield_now(),
        }
    }
}))
```

**Properties:**
- Each worker catches its own panics.
- Panics do not propagate to other threads.
- The worker thread exits cleanly after catching a panic.
- The supervisor is notified of the exit.

### Layer 2: Supervision Response

When a worker thread exits due to panic:

1. **Classify the exit.** The supervisor determines the exit was a panic (not a clean shutdown or normal error).
2. **Collect diagnostics.** The panic payload is extracted (if available). A stack trace may be captured.
3. **Check restart budget.** The worker's restart count is incremented.
4. **Restart or escalate.** Based on the restart budget, the worker is either restarted or the failure is escalated.

### Layer 3: Adapter Panic Safety

Adapter methods are called during `poll()` on the main thread. If an adapter method panics:

1. The panic is caught by a `catch_unwind` boundary around the adapter call.
2. The event that caused the panic is logged and dropped.
3. `poll()` continues processing remaining events.
4. The panic is reported to the adapter via `on_adapter_panic()`.
5. The engine is not terminated.

**Note:** Adapter panics are more severe than worker panics because they occur on the main thread. Repeated adapter panics may indicate a bug in the engine integration.

### Layer 4: Runtime-Level Boundary

The runtime's `poll()` method itself is wrapped in a panic boundary:

```rust
pub fn poll(&mut self) -> Result<(), RuntimeError> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        self.drain_events();
    }))
    .map_err(|_| RuntimeError::new(RuntimeErrorCode::PanicContained, "poll() panicked"))
}
```

This ensures that even unexpected panics in the runtime's own code are contained.

## Panic Payload Handling

### What is a Panic Payload?

When a thread panics, it produces a payload — typically a string message or an `Any` value. The runtime captures this payload for diagnostic purposes.

### Capture Strategy

1. **String payloads** are captured directly (most common case).
2. **Any payloads** are downcast to `String` if possible. If not, they are logged as "non-string panic payload."
3. **Payloads that are dropped** before capture result in "panic payload unavailable" in diagnostics.

### Stack Trace Capture

Stack trace capture is **disabled by default** for performance reasons. When enabled:

- The panic handler captures a stack trace using platform-specific APIs.
- Stack traces are symbolized if debug symbols are available.
- Stack traces are included in worker diagnostics.

**Configuration:**

```rust
RuntimeConfig {
    capture_stack_traces: true,  // Enable stack trace capture
    ..Default::default()
}
```

### Diagnostic Structure

```rust
struct PanicDiagnostic {
    worker_id: WorkerId,
    panic_message: Option<String>,
    stack_trace: Option<String>,
    timestamp: Instant,
    criticality: Criticality,
    restart_count: u32,
}
```

## Containment Guarantees

### Guarantee 1: No Cross-Thread Panic Propagation

A panic in a worker thread **never** propagates to:
- Other worker threads.
- The main thread (engine thread).
- The adapter.
- The runtime's own management threads.

Each thread has its own `catch_unwind` boundary.

### Guarantee 2: No State Corruption

Panics are caught before they can corrupt shared state:

- Worker state is local to the worker. A panicked worker's state is discarded.
- Queue state is managed by the lock-free queue implementation, which is panic-safe.
- Adapter state is only mutated during `poll()`. If `poll()` panics, the adapter state may be partially modified, but the runtime remains functional.

### Guarantee 3: Consistent Recovery

After a panic:

1. The worker is restarted with fresh state.
2. The command that caused the panic is lost (it was dequeued before the panic).
3. The runtime continues processing other commands.
4. The adapter is notified of the failure.

### Guarantee 4: Graceful Degradation

If a worker repeatedly panics (exceeding its restart budget):

- Optional workers: feature is degraded, runtime continues.
- Restartable workers: escalated to Critical handling.
- Critical workers: runtime shuts down gracefully.

## Panic Logging

Panics are logged at `ERROR` level with the following information:

```
[ERROR] Worker panic in worker_3 (Critical):
  Message: "attempt to subtract with overflow"
  Restart count: 2/3
  Last successful operation: 1.2s ago
  Stack trace: (if enabled)
    at process_command() in worker.rs:142
    at main_loop() in worker.rs:89
```

Log output can be redirected to the engine's logging system via the `LogSink` trait.

## Testing Panic Containment

The SDK provides test utilities for verifying panic containment:

```rust
#[test]
fn worker_panic_does_not_crash_runtime() {
    let adapter = MockAdapter::new();
    let runtime = Runtime::new_manual(config, adapter);
    runtime.start();

    // Send a command that will cause a panic
    runtime.send_command(Command::TriggerPanic).unwrap();

    // Drive the runtime
    runtime.update();

    // Verify runtime is still functional
    assert_eq!(runtime.status(), RuntimeStatus::Running);

    // Verify the panicked worker was restarted
    let diagnostics = runtime.worker_diagnostics();
    assert!(diagnostics.iter().any(|d| d.restart_count > 0));

    // Verify other commands still process
    runtime.send_command(Command::NoOp).unwrap();
    runtime.update();
    assert!(runtime.adapter().last_event().is_some());
}
```

## Adapter Panic Containment Testing

```rust
#[test]
fn adapter_panic_does_not_crash_engine() {
    let mut adapter = PanicOnSecondEventAdapter::new();
    let mut runtime = Runtime::new_manual(config, adapter);
    runtime.start();

    // First poll succeeds
    runtime.poll().unwrap();

    // Trigger the second event (which panics in adapter)
    runtime.send_command(Command::TriggerEvent).unwrap();
    runtime.update();

    // poll() should catch the adapter panic and continue
    let result = runtime.poll();
    assert!(result.is_ok()); // poll() itself doesn't panic

    // Runtime is still functional
    assert_eq!(runtime.status(), RuntimeStatus::Running);
}
```

## Platform Considerations

### Stack Unwinding

- On platforms with stack unwinding (most desktop platforms), `catch_unwind` catches panics and unwinds the stack.
- On platforms with `abort` on panic (e.g., some embedded targets), `catch_unwind` may not catch panics. The SDK logs a warning on these platforms.
- The SDK can be compiled with `panic = "abort"` for smaller binary size, but this disables panic containment entirely.

### Thread Cleanup

After a panic is caught:
1. The thread's stack is unwound (if unwinding is enabled).
2. `Drop` implementations are called for local variables.
3. The thread exits normally.
4. The thread's resources (stack, TLS) are reclaimed by the OS.

This ensures no resource leaks even after a panic.
