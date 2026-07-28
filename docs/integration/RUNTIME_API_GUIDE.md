# MusterBox SDK Runtime API Guide

## Overview

This guide covers the public API for integrating the MusterBox SDK runtime into a game engine. The runtime is designed to be called from the engine's main thread, with adapter methods invoked synchronously during `poll()`.

## Quick Start

### 1. Implement the Adapter

```rust
use musterbox_sdk::adapter::Adapter;
use musterbox_sdk::types::*;

struct GameAdapter {
    // Engine-specific state
}

impl Adapter for GameAdapter {
    fn on_player_joined(&mut self, player: &PlayerInfo) {
        // Create player entity in engine
    }

    fn on_player_left(&mut self, player_id: PlayerId) {
        // Remove player entity from engine
    }

    fn on_state_update(&mut self, update: &StateUpdate) {
        // Apply state update to engine objects
    }

    fn on_error(&mut self, error: RuntimeError) {
        // Handle runtime error
    }

    fn on_shutdown_initiated(&mut self) {
        // Prepare engine for shutdown
    }
}
```

### 2. Create the Runtime

```rust
use musterbox_sdk::runtime::Runtime;
use musterbox_sdk::config::RuntimeConfig;

// Threaded mode (production)
let config = RuntimeConfig {
    max_command_queue: 4096,
    max_event_queue: 4096,
    worker_threads: 4,
    poll_budget_ms: 2,
    ..Default::default()
};

let adapter = GameAdapter::new();
let runtime = Runtime::new_threaded(config, adapter)?;
runtime.start()?;
```

### 3. Poll Each Frame

```rust
// In your engine's Update() or _process() method
fn update(&mut self) {
    match self.runtime.poll() {
        Ok(()) => { /* Events processed, adapter called */ }
        Err(MbxRuntimeError::NotRunning) => { /* Runtime not started */ }
        Err(MbxRuntimeError::Overloaded) => { /* Queue full, retry next frame */ }
        Err(e) => { /* Handle error */ }
    }
}
```

### 4. Send Commands

```rust
// Send a chat message
self.runtime.send_command(Command::SendChatMessage {
    content: "Hello, world!".to_string(),
})?;

// Update player state
self.runtime.send_command(Command::UpdatePlayerState {
    player_id: my_player_id,
    position: Vector3::new(1.0, 2.0, 3.0),
})?;
```

### 5. Shutdown

```rust
// Graceful shutdown
self.runtime.shutdown()?;
// Wait for stopped
while self.runtime.status() != RuntimeStatus::Stopped {
    self.runtime.poll();
}
```

## Runtime Construction

### Threaded Mode

```rust
let runtime = Runtime::new_threaded(config, adapter)?;
```

Spawns a background thread pool. The background thread drives command processing at the configured interval. The engine calls `poll()` from the main thread to drain events.

### Manual Mode

```rust
let runtime = Runtime::new_manual(config, adapter)?;
```

No threads are spawned. The engine calls `update()` and `poll()` explicitly each tick. Used for deterministic testing and custom engine threading models.

## Configuration

```rust
struct RuntimeConfig {
    /// Maximum number of commands that can be queued.
    max_command_queue: usize,        // default: 4096

    /// Maximum number of events that can be queued.
    max_event_queue: usize,          // default: 4096

    /// Number of worker threads (threaded mode only).
    worker_threads: usize,           // default: 4

    /// Maximum time (ms) that poll() can run per call.
    poll_budget_ms: u64,             // default: 2

    /// Graceful shutdown: drain in-flight commands before stopping.
    graceful_shutdown: bool,         // default: true

    /// Timeout (ms) to wait for workers during shutdown.
    shutdown_timeout_ms: u64,        // default: 5000

    /// Enable stack trace capture on worker panic.
    capture_stack_traces: bool,      // default: false

    /// Background thread tick interval (ms), threaded mode only.
    tick_interval_ms: u64,           // default: 1
}
```

## Public API Reference

### Lifecycle

| Method | Signature | Description |
|---|---|---|
| `start()` | `fn start(&self) -> Result<(), MbxRuntimeError>` | Start the runtime. Transitions Constructed → Running. |
| `shutdown()` | `fn shutdown(&self) -> Result<(), MbxRuntimeError>` | Initiate graceful shutdown. Transitions Running → Stopping. |
| `reset()` | `fn reset(&mut self) -> Result<(), MbxRuntimeError>` | Reset the runtime. Transitions Stopped → Constructed. |
| `restart()` | `fn restart(&mut self) -> Result<(), MbxRuntimeError>` | Reset and start. Transitions Stopped → Constructed → Running. |
| `status()` | `fn status(&self) -> RuntimeStatus` | Returns current lifecycle state. |

### Command Processing

| Method | Signature | Description |
|---|---|---|
| `send_command()` | `fn send_command(&self, cmd: Command) -> Result<(), MbxRuntimeError>` | Enqueue a command for worker processing. |
| `poll()` | `fn poll(&mut self) -> Result<(), MbxRuntimeError>` | Drain events and invoke adapter. Call from main thread. |
| `update()` | `fn update(&mut self) -> Result<(), MbxRuntimeError>` | Process commands (manual mode only). |

### Diagnostics

| Method | Signature | Description |
|---|---|---|
| `worker_diagnostics()` | `fn worker_diagnostics(&self) -> Vec<WorkerDiagnostic>` | Get diagnostics for all workers. |
| `worker_diagnostic()` | `fn worker_diagnostic(&self, id: WorkerId) -> Option<WorkerDiagnostic>` | Get diagnostics for a specific worker. |
| `queue_metrics()` | `fn queue_metrics(&self) -> QueueMetrics` | Get queue fill levels and overload counts. |
| `supervision_metrics()` | `fn supervision_metrics(&self) -> SupervisionMetrics` | Get supervision statistics. |

## Error Handling

All fallible operations return `Result<T, MbxRuntimeError>`. The error type includes:

- `code: MbxRuntimeErrorCode` — machine-readable error code (MBX-RUNTIME-NNN).
- `message: String` — human-readable error description.
- `context: Option<ErrorContext>` — additional diagnostic information.

See [RUNTIME_ERROR_CODES.md](RUNTIME_ERROR_CODES.md) for the complete list of error codes.

## Thread Safety

- `Runtime` is `Send + Sync` — it can be shared across threads via `Arc<Runtime>`.
- `poll()` must be called from a single thread (typically the main thread).
- `send_command()` can be called from any thread.
- `update()` (manual mode) must be called from a single thread.

See [RUNTIME_THREAD_SAFETY.md](../security/RUNTIME_THREAD_SAFETY.md) for details.

## Engine-Specific Integration Notes

### Unity

- Call `poll()` from `MonoBehaviour.Update()`.
- The adapter is called on the main thread — safe to access Unity APIs.
- Use `DontDestroyOnLoad` on the runtime GameObject to persist across scene loads.
- Call `shutdown()` from `OnApplicationQuit()`.

### Godot

- Call `poll()` from `_process(delta)`.
- The adapter is called on the main thread — safe to access the scene tree.
- Use `get_tree().get_root().add_child()` for runtime-owned nodes.
- Call `shutdown()` from `_exit_tree()`.

### Custom Engines

- Call `poll()` from your main loop after rendering.
- Call `update()` from your main loop before `poll()` (manual mode).
- The adapter is called on the thread that calls `poll()`.
- Ensure `poll()` is called at least once every 100ms to avoid stale event warnings.
