# MusterBox SDK Runtime Modes

## Overview

The MusterBox SDK runtime supports two operating modes: **Threaded** and **Manual**. Both modes share the same lifecycle state machine, supervision model, queue semantics, and error handling. The only differences are thread management and update pacing.

## Threaded Mode

### When to Use

- **Production deployments** where the runtime runs alongside a game engine.
- The engine has a simple main loop (Update/render) and wants the runtime to handle its own threading.
- The integration wants minimal code: just call `poll()` each frame.

### Behavior

1. **Thread pool management.** The runtime spawns a background thread pool on `start()`. Worker threads are created and managed by the runtime.
2. **Automatic update pacing.** A background thread calls `update()` at the configured tick interval (default: 1ms). This drives command processing without engine intervention.
3. **Engine calls poll().** The engine calls `poll()` from its main thread each frame. This drains events and invokes adapter methods.
4. **Shutdown joins threads.** On `shutdown()`, the runtime stops the background thread, cancels workers, and joins all threads.

### Construction

```rust
let config = RuntimeConfig {
    worker_threads: 4,
    tick_interval_ms: 1,
    ..Default::default()
};

let runtime = Runtime::new_threaded(config, adapter)?;
runtime.start()?;
```

### Engine Integration

```rust
// Unity: MonoBehaviour.Update()
fn update(&mut self) {
    self.runtime.poll()?;
}

// Godot: Node._process()
func _process(delta: float) -> void:
    _runtime.poll()

// Custom engine: main loop
fn main_loop(&mut self) {
    // ... render ...
    self.runtime.poll()?;
    // ... input ...
}
```

### Threading Diagram

```
┌──────────────┐     ┌──────────────┐     ┌──────────────┐
│  Main Thread │     │  Background  │     │  Worker      │
│  (Engine)    │     │  Thread      │     │  Threads     │
├──────────────┤     ├──────────────┤     ├──────────────┤
│              │     │              │     │              │
│  poll() ─────│────▶│  update() ───│────▶│  process()   │
│  (per frame) │     │  (per tick)  │     │  (as needed) │
│              │     │              │     │              │
│  drain ◀─────│─────│──────────────│◀────│  enqueue ◀───│
│  events      │     │              │     │  results     │
│              │     │              │     │              │
│  invoke ─────│────▶│──────────────│────▶│──────────────│
│  adapter     │     │              │     │              │
└──────────────┘     └──────────────┘     └──────────────┘
```

### Configuration Options

| Option | Default | Description |
|---|---|---|
| `worker_threads` | 4 | Number of worker threads in the pool. |
| `tick_interval_ms` | 1 | Interval between automatic `update()` calls. |
| `poll_budget_ms` | 2 | Maximum time `poll()` can run per call. |
| `shutdown_timeout_ms` | 5000 | Timeout for worker join during shutdown. |

## Manual Mode

### When to Use

- **Deterministic testing** where test harnesses must control exact execution order.
- **Custom engine threading** where the engine manages its own thread pool.
- **Embedded integrations** where thread spawning is restricted.
- **Debugging** where thread timing variability obscures issues.

### Behavior

1. **No threads spawned.** The runtime creates no threads on `start()`.
2. **Engine drives updates.** The engine must call `update()` explicitly to drive command processing.
3. **Engine drives polling.** The engine must call `poll()` explicitly to drain events.
4. **Deterministic execution.** No thread scheduling variability; operations execute in the exact order the engine calls them.

### Construction

```rust
let config = RuntimeConfig::default();
let runtime = Runtime::new_manual(config, adapter)?;
runtime.start()?;
```

### Engine Integration

```rust
// Test harness
fn test_player_join() {
    let adapter = MockAdapter::new();
    let mut runtime = Runtime::new_manual(config, adapter);
    runtime.start();

    // Simulate a server event
    runtime.enqueue_event(Event::PlayerJoined(PlayerInfo::new(1, "Alice")));

    // Drive processing
    runtime.update();  // Process the event
    runtime.poll();    // Invoke adapter

    // Assert adapter was called
    assert!(runtime.adapter().player_joined_called());
}

// Custom engine loop
fn engine_tick(&mut self) {
    self.runtime.update()?;  // Process commands
    self.runtime.poll()?;    // Drain events
    // ... render ...
}
```

### Update/Poll Order

In manual mode, the engine must follow this order each tick:

1. **`update()`** — Drains the command queue and processes commands on the calling thread. Workers are simulated (no actual threads).
2. **`poll()`** — Drains the event queue and invokes adapter methods.

**Why this order?** Commands produce events. If you `poll()` before `update()`, you see stale events from the previous tick. If you `update()` after `poll()`, new events are not available until the next tick.

### Threading Diagram

```
┌─────────────────────────────────────────────┐
│              Single Thread (Engine)          │
├─────────────────────────────────────────────┤
│                                             │
│  update() ──▶ Process commands              │
│              ──▶ Produce events             │
│                                             │
│  poll() ────▶ Drain events                  │
│              ──▶ Invoke adapter             │
│                                             │
└─────────────────────────────────────────────┘
```

### Configuration Options

| Option | Default | Description |
|---|---|---|
| `poll_budget_ms` | 2 | Maximum time `poll()` can run per call. |
| `graceful_shutdown` | true | Whether to drain commands during shutdown. |

**Note:** `worker_threads` and `tick_interval_ms` are ignored in manual mode.

## Mode Comparison

| Feature | Threaded | Manual |
|---|---|---|
| Thread management | Runtime-managed | Engine-managed |
| Update pacing | Automatic (background thread) | Manual (engine calls `update()`) |
| Polling | Engine calls `poll()` per frame | Engine calls `poll()` per tick |
| Determinism | Non-deterministic (thread scheduling) | Deterministic (single thread) |
| Performance | Multi-threaded throughput | Single-threaded throughput |
| Testing suitability | Less suitable (timing variance) | Ideal (no timing variance) |
| Engine integration | Simpler (less code) | More control (more code) |
| Shutdown | Thread join with timeout | Simple state transition |

## Shared Behavior

### Lifecycle State Machine

Both modes follow the same state machine:

```
Constructed → Running → Stopping → Stopped
```

Transitions are identical; only the internal mechanics differ (thread join vs. state flag).

### Supervision Model

Both modes use the same supervision model:

- Worker criticality levels (Critical, Restartable, Optional).
- Restart budgets with exponential backoff.
- Failure escalation hierarchy.

In threaded mode, supervision runs on the background thread. In manual mode, supervision is checked during `update()`.

### Queue Semantics

Both modes use bounded queues with the same capacity, backpressure, and overflow behavior.

### Error Codes

Both modes produce the same error codes for the same conditions.

## Mode Selection Guide

### Choose Threaded Mode if:

- You want the simplest integration.
- Your engine has a standard main loop with `Update()` or `_process()`.
- You don't need deterministic testing.
- You want the runtime to handle its own threading.

### Choose Manual Mode if:

- You need deterministic tests.
- Your engine manages its own thread pool.
- You need to control exactly when `update()` and `poll()` are called.
- You're debugging an issue and want to eliminate threading as a variable.
- You're integrating with a non-game application (CLI tool, server, etc.).

### Use Both if:

- You use Manual mode for testing and Threaded mode for production.
- The SDK is designed so that the same code works in both modes. Only the construction call changes:

```rust
// Production
let runtime = Runtime::new_threaded(config, adapter)?;

// Tests
let runtime = Runtime::new_manual(config, adapter)?;
```

All other code (`send_command`, `poll`, `status`, etc.) is identical.
