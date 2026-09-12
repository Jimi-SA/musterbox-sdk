//! SDK runtime — lifecycle, supervised execution, and engine-safe delivery.

use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::thread;
use std::time::Duration;

use crate::cancel::CancellationToken;
use crate::command_queue::{CommandQueue, SubmitResult};
use crate::config::{RuntimeMode, RuntimeOptions};
use crate::error::{RuntimeError, RuntimeErrorCode};
use crate::event_queue::{DeliveryClass, EventQueue, QueuedEvent};
use crate::health::{
    DiagnosticsSnapshot, HealthStatus, QueueHealth, RuntimeHealth, SafeRuntimeFailure,
};
use crate::lifecycle::{RuntimeState, StateTransition};
use crate::timer::TimerScheduler;
use crate::worker::Supervisor;

/// Tick budget for manual mode execution.
#[derive(Debug, Clone)]
pub struct TickBudget {
    pub max_commands: usize,
    pub max_timers: usize,
    pub max_worker_steps: usize,
    pub max_duration: Duration,
}

impl Default for TickBudget {
    fn default() -> Self {
        Self {
            max_commands: 32,
            max_timers: 16,
            max_worker_steps: 32,
            max_duration: Duration::from_millis(16),
        }
    }
}

/// Result of a manual tick operation.
#[derive(Debug, serde::Serialize)]
pub struct TickResult {
    pub commands_processed: usize,
    pub events_emitted: usize,
    pub timers_executed: usize,
    pub remaining_command_depth: usize,
    pub remaining_event_depth: usize,
    pub has_more_work: bool,
    pub state_changed: bool,
    pub errors: Vec<RuntimeError>,
}

/// Shared runtime state behind the handle.
struct RuntimeInner {
    state: Mutex<RuntimeState>,
    command_queue: CommandQueue,
    event_queue: EventQueue,
    timer: TimerScheduler,
    supervisor: Supervisor,
    options: RuntimeOptions,
    started_at: Mutex<Option<u64>>,
    cancellation: CancellationToken,
    failure_info: Mutex<Option<SafeRuntimeFailure>>,
    restart_count: Mutex<u64>,
    transitions: Mutex<Vec<StateTransition>>,
    thread_handle: Mutex<Option<thread::JoinHandle<()>>>,
    thread_running: AtomicBool,
    tick_count: Mutex<u64>,
}

impl RuntimeInner {
    fn now_ms(&self) -> u64 {
        musterbox_time::now_ms()
    }

    fn emit_event(&self, tag: &str, class: DeliveryClass) {
        let event = QueuedEvent {
            payload: tag.to_string(),
            delivery_class: class,
            emitted_at_ms: self.now_ms(),
        };
        let _ = self.event_queue.push(event);
    }

    fn emit_event_sdk(&self, tag: &str) {
        self.emit_event(tag, DeliveryClass::Critical);
    }
}

/// Engine-facing handle (cloneable, thread-safe).
#[derive(Clone)]
pub struct RuntimeHandle {
    inner: Arc<RuntimeInner>,
}

/// Controller for startup and shutdown operations.
pub struct RuntimeController {
    inner: Arc<RuntimeInner>,
}

/// The SDK runtime.
pub struct SdkRuntime {
    handle: RuntimeHandle,
}

impl SdkRuntime {
    /// Create a new runtime from validated configuration.
    pub fn new(options: RuntimeOptions) -> Result<Self, RuntimeError> {
        options
            .validate()
            .map_err(|msg| RuntimeError::new(RuntimeErrorCode::InvalidRuntimeConfiguration, msg))?;

        let inner = Arc::new(RuntimeInner {
            state: Mutex::new(RuntimeState::Uninitialized),
            command_queue: CommandQueue::new(options.command_queue_capacity),
            event_queue: EventQueue::new(options.event_queue_capacity),
            timer: TimerScheduler::new(options.tick_budget_timers * 16),
            supervisor: Supervisor::new(),
            options,
            started_at: Mutex::new(None),
            cancellation: CancellationToken::new(),
            failure_info: Mutex::new(None),
            restart_count: Mutex::new(0),
            transitions: Mutex::new(Vec::new()),
            thread_handle: Mutex::new(None),
            thread_running: AtomicBool::new(false),
            tick_count: Mutex::new(0),
        });

        Ok(Self {
            handle: RuntimeHandle { inner },
        })
    }

    /// Get the engine-facing handle.
    #[must_use]
    pub fn handle(&self) -> RuntimeHandle {
        self.handle.clone()
    }

    /// Get a controller for lifecycle operations.
    #[must_use]
    pub fn controller(&self) -> RuntimeController {
        RuntimeController {
            inner: Arc::clone(&self.handle.inner),
        }
    }
}

impl RuntimeHandle {
    /// Submit a validated command to the runtime.
    pub fn submit_command(&self, payload: String) -> Result<SubmitResult, RuntimeError> {
        let state = self.get_state();
        if !state.accepts_commands() {
            return match state {
                RuntimeState::Stopping => Ok(SubmitResult::RuntimeStopping),
                RuntimeState::Stopped => Ok(SubmitResult::RuntimeNotRunning),
                RuntimeState::Failed => Ok(SubmitResult::RuntimeNotRunning),
                RuntimeState::Uninitialized => Ok(SubmitResult::RuntimeNotRunning),
                RuntimeState::Starting => Ok(SubmitResult::RuntimeNotRunning),
                RuntimeState::Running | RuntimeState::Degraded => unreachable!(),
            };
        }
        let now_ms = self.now_ms();
        self.inner.command_queue.try_submit(payload, now_ms)
    }

    /// Poll one event. Non-blocking.
    #[must_use]
    pub fn poll_event(&self) -> Option<QueuedEvent> {
        self.inner.event_queue.poll_one()
    }

    /// Poll up to `maximum` events. Non-blocking.
    pub fn poll_events(&self, maximum: usize) -> Vec<QueuedEvent> {
        self.inner.event_queue.poll_many(maximum)
    }

    /// Emit an SDK-level lifecycle event that callers drain via
    /// [`RuntimeHandle::poll_event`]. Used by the session layer to surface
    /// authentication state transitions (authenticated, logged-out, expired).
    pub fn emit_sdk_event(&self, tag: &str) {
        self.inner.emit_event_sdk(tag);
    }

    /// Current runtime state.
    #[must_use]
    pub fn get_state(&self) -> RuntimeState {
        self.inner.state.lock().map_or(RuntimeState::Failed, |s| *s)
    }

    /// Runtime health snapshot.
    #[must_use]
    pub fn health(&self) -> RuntimeHealth {
        let state = self.get_state();
        let cmd_q = &self.inner.command_queue;
        let evt_q = &self.inner.event_queue;

        let started = self.inner.started_at.lock().ok().and_then(|s| *s);
        let uptime = started.map(|s| musterbox_time::monotonic_now_ms().saturating_sub(s));

        RuntimeHealth {
            lifecycle_state: state,
            overall_status: HealthStatus::Healthy, // will be computed
            started_at_ms: started.map(|_| uptime.unwrap_or(0)),
            uptime_ms: uptime,
            command_queue: QueueHealth {
                capacity: cmd_q.capacity(),
                depth: cmd_q.depth(),
                remaining: cmd_q.remaining(),
                utilization_percent: if cmd_q.capacity() > 0 {
                    (cmd_q.depth() as f64 / cmd_q.capacity() as f64) * 100.0
                } else {
                    0.0
                },
            },
            event_queue: QueueHealth {
                capacity: evt_q.capacity(),
                depth: evt_q.total_depth(),
                remaining: evt_q.remaining(),
                utilization_percent: if evt_q.capacity() > 0 {
                    (evt_q.total_depth() as f64 / evt_q.capacity() as f64) * 100.0
                } else {
                    0.0
                },
            },
            workers: self.inner.supervisor.health_snapshot(),
            cancellation_requested: self.inner.cancellation.is_cancelled(),
            last_failure: self.inner.failure_info.lock().ok().and_then(|f| f.clone()),
            restart_count: self.inner.restart_count.lock().map_or(0, |c| *c),
            panic_count: self.inner.supervisor.panic_count(),
        }
    }

    /// Compute health status from raw health.
    #[must_use]
    pub fn health_status(&self) -> HealthStatus {
        self.health().compute_status()
    }

    /// Diagnostics snapshot.
    #[must_use]
    pub fn diagnostics(&self) -> DiagnosticsSnapshot {
        let health = self.health();
        let workers = &health.workers;
        DiagnosticsSnapshot {
            sdk_version: env!("CARGO_PKG_VERSION").to_string(),
            protocol_version: "1.0".to_string(),
            runtime_mode: format!("{:?}", self.inner.options.mode).to_lowercase(),
            lifecycle_state: health.lifecycle_state,
            health_status: health.overall_status,
            command_queue_capacity: health.command_queue.capacity,
            command_queue_depth: health.command_queue.depth,
            event_queue_capacity: health.event_queue.capacity,
            event_queue_depth: health.event_queue.depth,
            worker_count: workers.len(),
            workers_running: workers
                .iter()
                .filter(|w| w.state == crate::worker::WorkerState::Running)
                .count(),
            workers_failed: workers
                .iter()
                .filter(|w| w.state == crate::worker::WorkerState::Failed)
                .count(),
            restart_count: health.restart_count,
            panic_count: health.panic_count,
            last_failure_code: health.last_failure.as_ref().map(|f| f.code.clone()),
            started_at_ms: health.started_at_ms,
            uptime_ms: health.uptime_ms,
            cancellation_requested: health.cancellation_requested,
        }
    }

    /// Request cooperative cancellation.
    pub fn request_shutdown(&self) -> Result<(), RuntimeError> {
        self.inner.cancellation.cancel();
        let mut state = self.inner.state.lock().map_err(|e| {
            RuntimeError::new(
                RuntimeErrorCode::RuntimeInvariantViolation,
                format!("state lock poisoned: {e}"),
            )
        })?;
        if *state == RuntimeState::Running || *state == RuntimeState::Degraded {
            let target = RuntimeState::Stopping;
            self.record_transition(*state, target);
            *state = target;
        }
        // Stop any background thread
        self.inner.thread_running.store(false, Ordering::Release);
        Ok(())
    }

    /// Cancel the runtime (alias for request_shutdown).
    pub fn cancel(&self) -> Result<(), RuntimeError> {
        self.request_shutdown()
    }

    fn record_transition(&self, from: RuntimeState, to: RuntimeState) {
        if let Ok(mut t) = self.inner.transitions.lock() {
            t.push(StateTransition {
                from,
                to,
                timestamp_ms: self.now_ms(),
            });
        }
    }

    fn now_ms(&self) -> u64 {
        musterbox_time::now_ms()
    }
}

impl RuntimeController {
    /// Start the runtime. Transitions from Uninitialized → Starting → Running.
    pub fn start(&self) -> Result<(), RuntimeError> {
        let mut state = self.inner.state.lock().map_err(|e| {
            RuntimeError::new(
                RuntimeErrorCode::RuntimeInvariantViolation,
                format!("state lock poisoned: {e}"),
            )
        })?;

        if *state != RuntimeState::Uninitialized {
            return Err(RuntimeError::new(
                RuntimeErrorCode::RuntimeAlreadyStarted,
                format!("cannot start from state: {state:?}"),
            ));
        }

        // Transition: Uninitialized → Starting
        let from = *state;
        *state = RuntimeState::Starting;
        self.record_transition(from, RuntimeState::Starting);

        // Emit starting event
        self.inner
            .emit_event("sdk-starting", DeliveryClass::Operational);

        // Transition: Starting → Running
        let from = *state;
        *state = RuntimeState::Running;
        self.record_transition(from, RuntimeState::Running);

        *self.inner.started_at.lock().map_err(|e| {
            RuntimeError::new(
                RuntimeErrorCode::RuntimeInvariantViolation,
                format!("started_at lock poisoned: {e}"),
            )
        })? = Some(musterbox_time::monotonic_now_ms());

        // Emit started event
        self.inner
            .emit_event("sdk-started", DeliveryClass::Operational);

        // Emit configuration accepted event
        self.inner
            .emit_event("configuration-accepted", DeliveryClass::Operational);

        // Start background thread if threaded mode
        if self.inner.options.mode == RuntimeMode::Threaded {
            let inner = Arc::clone(&self.inner);
            let handle = thread::Builder::new()
                .name("musterbox-runtime".to_string())
                .spawn(move || {
                    Self::runtime_loop(inner);
                })
                .map_err(|e| {
                    RuntimeError::new(
                        RuntimeErrorCode::WorkerStartFailure,
                        format!("failed to spawn thread: {e}"),
                    )
                })?;

            self.inner.thread_running.store(true, Ordering::Release);
            *self.inner.thread_handle.lock().map_err(|e| {
                RuntimeError::new(
                    RuntimeErrorCode::RuntimeInvariantViolation,
                    format!("handle lock poisoned: {e}"),
                )
            })? = Some(handle);
        }

        Ok(())
    }

    /// Shutdown the runtime.
    pub fn shutdown(&self, immediate: bool) -> Result<(), RuntimeError> {
        // Signal cancellation
        self.inner.cancellation.cancel();
        self.inner.thread_running.store(false, Ordering::Release);

        {
            let mut state = self.inner.state.lock().map_err(|e| {
                RuntimeError::new(
                    RuntimeErrorCode::RuntimeInvariantViolation,
                    format!("state lock poisoned: {e}"),
                )
            })?;

            if *state == RuntimeState::Stopped || *state == RuntimeState::Failed {
                return Ok(()); // Idempotent
            }

            if *state != RuntimeState::Stopping {
                let from = *state;
                *state = RuntimeState::Stopping;
                self.record_transition(from, RuntimeState::Stopping);
            }

            // Emit stopping event
            self.inner.emit_event_sdk("sdk-stopping");
        }

        if !immediate {
            // Graceful: drain commands with timeout
            let deadline = musterbox_time::monotonic_now_ms()
                .saturating_add(self.inner.options.shutdown_timeout.as_millis() as u64);
            while musterbox_time::monotonic_now_ms() < deadline {
                if let Some(cmd) = self.inner.command_queue.try_poll() {
                    // Process the command
                    self.process_command(&cmd.payload);
                } else {
                    break;
                }
                if self.inner.command_queue.depth() == 0 {
                    break;
                }
            }
        }

        // Cancel all workers
        self.inner.supervisor.cancel_all();

        // Emit stopped event
        self.inner.emit_event_sdk("sdk-stopped");

        // Join thread if any
        let join_handle = self
            .inner
            .thread_handle
            .lock()
            .map_err(|e| {
                RuntimeError::new(
                    RuntimeErrorCode::RuntimeInvariantViolation,
                    format!("handle lock poisoned: {e}"),
                )
            })?
            .take();

        if let Some(handle) = join_handle {
            let _ = handle.join();
        }

        {
            let mut state = self.inner.state.lock().map_err(|e| {
                RuntimeError::new(
                    RuntimeErrorCode::RuntimeInvariantViolation,
                    format!("state lock poisoned: {e}"),
                )
            })?;
            let from = *state;
            *state = RuntimeState::Stopped;
            self.record_transition(from, RuntimeState::Stopped);
        }

        Ok(())
    }

    /// Manual tick for manual mode.
    pub fn tick(&self, budget: TickBudget) -> Result<TickResult, RuntimeError> {
        let mut result = TickResult {
            commands_processed: 0,
            events_emitted: 0,
            timers_executed: 0,
            remaining_command_depth: 0,
            remaining_event_depth: 0,
            has_more_work: false,
            state_changed: false,
            errors: Vec::new(),
        };

        let start = musterbox_time::monotonic_now_ms();

        // Process commands
        for _ in 0..budget.max_commands {
            if musterbox_time::monotonic_now_ms().saturating_sub(start)
                >= budget.max_duration.as_millis() as u64
            {
                break;
            }
            if let Some(cmd) = self.inner.command_queue.try_poll() {
                self.process_command(&cmd.payload);
                result.commands_processed += 1;
                result.events_emitted += 1;
            } else {
                break;
            }
        }

        // Execute timers
        for _ in 0..budget.max_timers {
            if musterbox_time::monotonic_now_ms().saturating_sub(start)
                >= budget.max_duration.as_millis() as u64
            {
                break;
            }
            let now_ms = self.now_ms();
            let tags = self.inner.timer.execute_due(now_ms);
            result.timers_executed += tags.len();
            for tag in &tags {
                self.inner
                    .emit_event(&format!("timer-executed:{tag}"), DeliveryClass::Diagnostic);
                result.events_emitted += 1;
            }
        }

        // Worker steps (placeholder — no real workers yet)
        for _ in 0..budget.max_worker_steps {
            if musterbox_time::monotonic_now_ms().saturating_sub(start)
                >= budget.max_duration.as_millis() as u64
            {
                break;
            }
        }

        // Update counters
        *self.inner.tick_count.lock().map_err(|e| {
            RuntimeError::new(
                RuntimeErrorCode::RuntimeInvariantViolation,
                format!("tick_count lock poisoned: {e}"),
            )
        })? += 1;

        result.remaining_command_depth = self.inner.command_queue.depth();
        result.remaining_event_depth = self.inner.event_queue.total_depth();
        result.has_more_work =
            result.remaining_command_depth > 0 || result.remaining_event_depth > 0;

        Ok(result)
    }

    fn process_command(&self, payload: &str) {
        // Local command processing — emit acknowledged event
        self.inner.emit_event(
            &format!("command-processed:{payload}"),
            DeliveryClass::Operational,
        );
    }

    fn record_transition(&self, from: RuntimeState, to: RuntimeState) {
        if let Ok(mut t) = self.inner.transitions.lock() {
            t.push(StateTransition {
                from,
                to,
                timestamp_ms: self.now_ms(),
            });
        }
    }

    fn now_ms(&self) -> u64 {
        musterbox_time::now_ms()
    }

    fn runtime_loop(inner: Arc<RuntimeInner>) {
        while inner.thread_running.load(Ordering::Acquire) {
            if inner.cancellation.is_cancelled() {
                break;
            }

            // Process one command
            if let Some(cmd) = inner.command_queue.try_poll() {
                // Process locally
                let event = QueuedEvent {
                    payload: format!("command-processed:{}", cmd.payload),
                    delivery_class: DeliveryClass::Operational,
                    emitted_at_ms: musterbox_time::now_ms(),
                };
                let _ = inner.event_queue.push(event);
            }

            // Execute due timers
            let now_ms = musterbox_time::now_ms();
            let tags = inner.timer.execute_due(now_ms);
            for tag in &tags {
                let event = QueuedEvent {
                    payload: format!("timer-executed:{tag}"),
                    delivery_class: DeliveryClass::Diagnostic,
                    emitted_at_ms: now_ms,
                };
                let _ = inner.event_queue.push(event);
            }

            // Sleep when idle
            if inner.command_queue.depth() == 0 && inner.timer.pending_count() == 0 {
                thread::sleep(Duration::from_millis(10));
            }
        }
    }
}

impl Drop for SdkRuntime {
    fn drop(&mut self) {
        // Ensure background thread is stopped
        self.handle
            .inner
            .thread_running
            .store(false, Ordering::Release);
        self.handle.inner.cancellation.cancel();
        if let Ok(mut handle) = self.handle.inner.thread_handle.lock() {
            if let Some(h) = handle.take() {
                let _ = h.join();
            }
        }
    }
}

// Compile-time assertions for thread safety
fn _assert_send_sync() {
    fn assert_send<T: Send>() {}
    fn assert_sync<T: Sync>() {}
    assert_send::<RuntimeHandle>();
    assert_sync::<RuntimeHandle>();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_manual_runtime() {
        let rt = SdkRuntime::new(RuntimeOptions::manual()).unwrap();
        assert_eq!(rt.handle().get_state(), RuntimeState::Uninitialized);
    }

    #[test]
    fn start_and_shutdown() {
        let rt = SdkRuntime::new(RuntimeOptions::manual()).unwrap();
        let ctrl = rt.controller();
        ctrl.start().unwrap();
        assert_eq!(rt.handle().get_state(), RuntimeState::Running);
        ctrl.shutdown(false).unwrap();
        assert_eq!(rt.handle().get_state(), RuntimeState::Stopped);
    }

    #[test]
    fn submit_command() {
        let rt = SdkRuntime::new(RuntimeOptions::manual()).unwrap();
        let ctrl = rt.controller();
        ctrl.start().unwrap();
        let result = rt.handle().submit_command("test-cmd".into()).unwrap();
        assert!(matches!(result, SubmitResult::Accepted));
    }

    #[test]
    fn submit_when_not_running() {
        let rt = SdkRuntime::new(RuntimeOptions::manual()).unwrap();
        let result = rt.handle().submit_command("test".into()).unwrap();
        assert!(matches!(result, SubmitResult::RuntimeNotRunning));
    }

    #[test]
    fn manual_tick() {
        let rt = SdkRuntime::new(RuntimeOptions::manual()).unwrap();
        let ctrl = rt.controller();
        ctrl.start().unwrap();
        rt.handle().submit_command("cmd-1".into()).unwrap();
        let result = ctrl.tick(TickBudget::default()).unwrap();
        assert_eq!(result.commands_processed, 1);
        assert!(result.events_emitted > 0);
    }

    #[test]
    fn poll_events() {
        let rt = SdkRuntime::new(RuntimeOptions::manual()).unwrap();
        let ctrl = rt.controller();
        ctrl.start().unwrap();
        rt.handle().submit_command("cmd-1".into()).unwrap();
        ctrl.tick(TickBudget::default()).unwrap();
        let events = rt.handle().poll_events(10);
        assert!(!events.is_empty());
    }

    #[test]
    fn health_snapshot() {
        let rt = SdkRuntime::new(RuntimeOptions::manual()).unwrap();
        let ctrl = rt.controller();
        ctrl.start().unwrap();
        let health = rt.handle().health();
        assert_eq!(health.lifecycle_state, RuntimeState::Running);
        ctrl.shutdown(false).unwrap();
    }

    #[test]
    fn diagnostics_snapshot() {
        let rt = SdkRuntime::new(RuntimeOptions::manual()).unwrap();
        let ctrl = rt.controller();
        ctrl.start().unwrap();
        let diag = rt.handle().diagnostics();
        assert_eq!(diag.lifecycle_state, RuntimeState::Running);
        assert_eq!(diag.sdk_version, env!("CARGO_PKG_VERSION"));
        ctrl.shutdown(false).unwrap();
    }

    #[test]
    fn shutdown_idempotent() {
        let rt = SdkRuntime::new(RuntimeOptions::manual()).unwrap();
        let ctrl = rt.controller();
        ctrl.start().unwrap();
        ctrl.shutdown(false).unwrap();
        ctrl.shutdown(false).unwrap(); // Should not error
        assert_eq!(rt.handle().get_state(), RuntimeState::Stopped);
    }

    #[test]
    fn request_shutdown() {
        let rt = SdkRuntime::new(RuntimeOptions::manual()).unwrap();
        let ctrl = rt.controller();
        ctrl.start().unwrap();
        rt.handle().request_shutdown().unwrap();
        assert_eq!(rt.handle().get_state(), RuntimeState::Stopping);
        ctrl.shutdown(false).unwrap();
        assert_eq!(rt.handle().get_state(), RuntimeState::Stopped);
    }

    #[test]
    fn double_start_fails() {
        let rt = SdkRuntime::new(RuntimeOptions::manual()).unwrap();
        let ctrl = rt.controller();
        ctrl.start().unwrap();
        let result = ctrl.start();
        assert!(result.is_err());
        ctrl.shutdown(false).unwrap();
    }

    #[test]
    fn command_queue_full() {
        let mut opts = RuntimeOptions::manual();
        opts.command_queue_capacity = 2;
        let rt = SdkRuntime::new(opts).unwrap();
        let ctrl = rt.controller();
        ctrl.start().unwrap();
        rt.handle().submit_command("a".into()).unwrap();
        rt.handle().submit_command("b".into()).unwrap();
        let result = rt.handle().submit_command("c".into()).unwrap();
        assert!(matches!(result, SubmitResult::QueueFull));
        ctrl.shutdown(false).unwrap();
    }

    #[test]
    fn threaded_runtime_starts_thread() {
        let rt = SdkRuntime::new(RuntimeOptions::default()).unwrap();
        let ctrl = rt.controller();
        ctrl.start().unwrap();
        assert!(rt.handle.inner.thread_running.load(Ordering::Acquire));
        ctrl.shutdown(false).unwrap();
        std::thread::sleep(Duration::from_millis(50));
        assert!(!rt.handle.inner.thread_running.load(Ordering::Acquire));
    }
}
