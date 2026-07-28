# MusterBox SDK Runtime Thread Safety

## Overview

The MusterBox SDK runtime is designed for concurrent access from multiple threads. It provides clear guarantees about which operations are safe, which require exclusive access, and how cross-thread communication is achieved.

## Thread Safety Model

### Design Principles

1. **No shared mutable state.** Cross-thread communication occurs exclusively through bounded lock-free queues.
2. **Explicit synchronization points.** The main thread and worker threads synchronize at well-defined boundaries (poll, shutdown).
3. **No locks in the hot path.** The runtime avoids mutexes, RwLocks, and other locking primitives in the command/event processing path.
4. **Thread affinity is enforced.** Adapter methods are only called from the thread that calls `poll()`.

### Send + Sync

The `Runtime` type implements both `Send` and `Sync`:

```rust
// Safe to share across threads
let runtime = Arc::new(Runtime::new_threaded(config, adapter)?);

// Safe to send to another thread
let handle = thread::spawn(move || {
    runtime.send_command(cmd);
});
```

## Operation Safety Matrix

| Operation | Any Thread | Main Thread Only | Worker Thread Only |
|---|---|---|---|
| `send_command()` | ✓ | ✓ | — |
| `poll()` | — | ✓ | — |
| `update()` | — | ✓ (manual mode) | — |
| `status()` | ✓ | ✓ | ✓ |
| `worker_diagnostics()` | ✓ | ✓ | ✓ |
| `queue_metrics()` | ✓ | ✓ | ✓ |
| `shutdown()` | ✓ | ✓ | — |
| `reset()` | ✓ | ✓ | — |

**Key:**
- ✓ = Safe to call from this context
- — = Not applicable (operation not designed for this thread)
- (blank) = Unsafe or undefined behavior

## Cross-Thread Communication

### Command Queue (Main → Workers)

```
Main Thread                     Worker Threads
    │                               │
    │  send_command(cmd)            │
    │  ──────────────────┐         │
    │                    ▼         │
    │            ┌────────────┐    │
    │            │ Command    │    │
    │            │ Queue      │    │
    │            │ (lock-free)│    │
    │            └─────┬──────┘    │
    │                  │           │
    │                  └──────────▶│
    │                    dequeue   │
    │                    command   │
```

**Properties:**
- Bounded capacity (configurable, default 4096).
- Lock-free MPMC (multi-producer, multi-consumer) implementation.
- Backpressure via blocking with timeout.
- Overflow produces explicit error (MBX-RUNTIME-010).

### Event Queue (Workers → Main)

```
Worker Threads                  Main Thread
    │                               │
    │  enqueue event                │
    │  ──────────────────┐         │
    │                    ▼         │
    │            ┌────────────┐    │
    │            │ Event      │    │
    │            │ Queue      │◀───│
    │            │ (lock-free)│    │  poll()
    │            └────────────┘    │  drain events
    │                              │  invoke adapter
```

**Properties:**
- Bounded capacity (configurable, default 4096).
- Lock-free SPSC (single-producer, single-consumer) per worker, merged for polling.
- Backpressure via blocking with timeout.
- Overflow produces explicit error (MBX-RUNTIME-011).

## Adapter Thread Contract

The adapter is called only during `poll()`. The contract is:

1. **`poll()` is called from one thread.** Typically the main thread. Only one thread may call `poll()` at a time.
2. **Adapter methods are called synchronously.** All adapter calls happen on the thread that calls `poll()`.
3. **Adapter methods must not block.** Blocking in an adapter method stalls event processing.
4. **Adapter methods must not spawn threads.** The adapter should not create its own threads for event processing.
5. **Adapter methods must not call runtime methods.** Calling `send_command()` from within an adapter method causes a deadlock (the event queue may be full).

### Adapter Panic Safety

If an adapter method panics:

1. The panic is caught by the runtime's boundary.
2. The event that caused the panic is logged and dropped.
3. `poll()` continues processing remaining events.
4. The panic is reported via `on_adapter_panic()`.
5. The engine is not terminated.

## Worker Thread Safety

### Worker Isolation

Workers run on dedicated threads managed by the runtime. Each worker:

- Has its own stack and thread-local state.
- Does not share mutable state with other workers.
- Communicates exclusively through the command and event queues.
- Does not call adapter methods.
- Does not access engine objects.

### Worker Execution Model

Workers are lightweight and follow a simple loop:

```
loop {
    if cancellation_set() { break; }
    match command_queue.dequeue() {
        Some(cmd) => {
            let result = process(cmd);
            event_queue.enqueue(result);
        }
        None => {
            // No commands available, yield
            thread::yield_now();
        }
    }
}
```

**Guarantees:**
- Each command is processed by exactly one worker.
- Commands are processed in FIFO order per worker.
- Worker state is isolated (no cross-worker data sharing).

## Shutdown Thread Safety

### Cancellation Flag

The cancellation flag is an `AtomicBool` that is safe to read/write from any thread:

```rust
// Set by the main thread during shutdown
self.cancellation_flag.store(true, Ordering::Release);

// Read by workers at each loop iteration
if self.cancellation_flag.load(Ordering::Acquire) {
    break;
}
```

**Ordering:** `Release` on store, `Acquire` on load ensures visibility across threads.

### Worker Join

During shutdown, the main thread joins worker threads:

1. The cancellation flag is set (atomic store).
2. The command queue is closed (no new commands accepted).
3. Workers check the cancellation flag and exit their loops.
4. The main thread calls `join()` on each worker thread.
5. A timeout is applied; if a worker does not join, it is marked as stuck.

**No forced termination:** The runtime never calls `pthread_cancel` or equivalent. Workers exit cooperatively.

## Common Pitfalls

### Pitfall 1: Calling poll() from Multiple Threads

```rust
// WRONG: Two threads calling poll() concurrently
thread1.spawn(|| runtime.poll());
thread2.spawn(|| runtime.poll());

// CORRECT: Single poll() caller
// poll() should only be called from the main thread
```

### Pitfall 2: Calling Runtime Methods from Adapter

```rust
// WRONG: Sending a command from within an adapter callback
fn on_state_update(&mut self, update: &StateUpdate) {
    self.runtime.send_command(Command::Acknowledge(update.id)); // DEADLOCK
}

// CORRECT: Enqueue the command to be sent after poll() returns
fn on_state_update(&mut self, update: &StateUpdate) {
    self.pending_commands.push(Command::Acknowledge(update.id));
}
// After poll():
for cmd in self.pending_commands.drain(..) {
    self.runtime.send_command(cmd)?;
}
```

### Pitfall 3: Sharing Adapter State Unsafely

```rust
// WRONG: Shared mutable state between adapter and another thread
struct MyAdapter {
    shared_data: Arc<Mutex<HashMap<...>>>,
}

// CORRECT: Adapter owns its state exclusively
struct MyAdapter {
    data: HashMap<...>,  // Only accessed during poll()
}
```

## Performance Characteristics

| Operation | Latency | Throughput | Blocking |
|---|---|---|---|
| `send_command()` | < 1μs | ~10M ops/s | Only when queue full |
| `poll()` | < 2ms per call | Depends on events | Never |
| Worker dequeue | < 1μs | ~10M ops/s | Only when queue empty |
| Worker enqueue | < 1μs | ~10M ops/s | Only when queue full |

All latencies measured on modern x86_64 hardware with lock-free queue implementation.
