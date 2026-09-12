# Runtime API Guide

## Overview

The `musterbox-runtime` crate owns asynchronous execution for the SDK:
bounded command and event queues, timer scheduling, supervised background
workers, and cooperative cancellation. Two runtime modes are supported:

- **Threaded** (default) — background worker threads owned by the runtime.
- **Manual** — no background threads; the host advances the runtime by calling
  `tick()` (used by engine adapters that own their own threads, and by tests).

The SDK object wraps a runtime internally; most applications interact with it
through `MusterBoxSdk` methods (`start`, `tick`, `submit_event`, `poll_events`,
`shutdown`). Use the crate directly for embedded or test use.

> There is no `musterbox_sdk::adapter::Adapter` trait, no
> `musterbox_sdk::runtime::Runtime` type, and no `Command::SendChatMessage`
> enum. Commands are opaque string payloads; events are opaque `QueuedEvent`s
> drained by polling.

## Core Types

```rust
use musterbox_runtime::{
    SdkRuntime, RuntimeController, RuntimeHandle, RuntimeOptions, RuntimeMode,
    TickBudget, TickResult, RuntimeState, RuntimeError, RuntimeErrorCode,
    CommandQueue, SubmitResult, EventQueue, QueuedEvent, DeliveryClass,
    CancellationToken, Clock, ManualClock, SystemClock,
    DiagnosticsSnapshot, RuntimeHealth, HealthStatus,
    Worker, WorkerClass, RestartPolicy, TimerId, TimerScheduler,
};
```

### `SdkRuntime`

```rust
impl SdkRuntime {
    pub fn new(options: RuntimeOptions) -> Result<Self, RuntimeError>;
    pub fn handle(&self) -> RuntimeHandle;
    pub fn controller(&self) -> RuntimeController;
    pub fn submit_command(&self, payload: String) -> Result<SubmitResult, RuntimeError>;
    pub fn poll_event(&self) -> Option<QueuedEvent>;
    pub fn poll_events(&self, maximum: usize) -> Vec<QueuedEvent>;
    pub fn emit_sdk_event(&self, tag: &str);
    pub fn get_state(&self) -> RuntimeState;
    pub fn health(&self) -> RuntimeHealth;
    pub fn health_status(&self) -> HealthStatus;
    pub fn diagnostics(&self) -> DiagnosticsSnapshot;
    pub fn request_shutdown(&self) -> Result<(), RuntimeError>;
    pub fn cancel(&self) -> Result<(), RuntimeError>;
    pub fn start(&self) -> Result<(), RuntimeError>;
    pub fn shutdown(&self, immediate: bool) -> Result<(), RuntimeError>;
    pub fn tick(&self, budget: TickBudget) -> Result<TickResult, RuntimeError>;
}
```

`tick()` advances the runtime in **Manual** mode: it processes up to
`budget.max_commands` queued commands, fires due timers, and steps workers.
`TickResult` reports what ran, remaining queue depths, and any errors.

### `RuntimeOptions`

```rust
pub struct RuntimeOptions {
    pub mode: RuntimeMode,                  // Threaded (default) | Manual
    pub command_queue_capacity: usize,      // default 256
    pub event_queue_capacity: usize,        // default 256
    pub shutdown_timeout: Duration,         // default 5s
    pub worker_count: usize,                // default 2
    pub event_poll_limit: usize,            // default 64
    pub panic_policy: PanicPolicy,          // Contain (default) | FailRuntime
    pub timer_resolution: Duration,         // default 10ms
    pub diagnostic_level: DiagnosticLevel,  // Minimal | Normal | Verbose
    pub tick_budget_commands: usize,        // default 32
    pub tick_budget_timers: usize,          // default 16
    pub tick_budget_worker_steps: usize,    // default 32
    pub tick_budget_duration: Duration,     // default 16ms
}

impl RuntimeOptions {
    pub fn manual() -> Self;   // Mode::Manual with validated defaults
    pub fn validate(&self) -> Result<(), &'static str>;
}
```

### `TickBudget`

```rust
pub struct TickBudget {
    pub max_commands: usize,
    pub max_timers: usize,
    pub max_worker_steps: usize,
    pub max_duration: Duration,
}
```

### Lifecycle

`RuntimeState` is the runtime lifecycle:

```rust
pub enum RuntimeState {
    New,        // created, not started
    Starting,   // start() in progress
    Running,
    Draining,   // request_shutdown() accepted; draining queues
    Stopped,    // shutdown complete
    Failed,     // panic policy FailRuntime triggered
    Cancelled,
}
```

Transitions are validated (`RuntimeState::transition_to`) and recorded.

## Worker Supervision

Workers run with a `WorkerClass` (e.g. `Transport`, `Storage`, `Timer`,
`Diagnostics`, `Telemetry`) and a `RestartPolicy` (`None`, `Once`,
`WithBackoff`). Panics are contained per `PanicPolicy` and surfaced in
`RuntimeHealth` / `DiagnosticsSnapshot` rather than crashing the host.

## SDK Integration

The `MusterBoxSdk` object presents the runtime through its lifecycle methods:

```rust
let sdk = MusterBoxSdk::initialize(validated)?;
sdk.start()?;

loop {
    let result = sdk.tick(musterbox_sdk::TickBudget::default())?;
    for event in sdk.poll_events(32) {
        // handle engine events
    }
    if sdk.should_shutdown() { break; }
}

sdk.shutdown(musterbox_sdk::ShutdownMode::Graceful)?;
```

## Error Handling

See `RUNTIME_ERROR_CODES.md` for the full `RuntimeErrorCode` list (queue-full,
invalid state transitions, shutdown timeouts, panic containment, etc.).

## Related Documents

- `docs/integration/RUNTIME_ERROR_CODES.md`
- `docs/security/RUNTIME_THREAD_SAFETY.md`
- `docs/security/RUNTIME_PANIC_CONTAINMENT.md`
- `docs/compatibility/RUNTIME_MODES.md`
- ADR-019 through ADR-025 (runtime ownership, queues, modes, cancellation,
  supervision), ADR-050 (panic containment)
