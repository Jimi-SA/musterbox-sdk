use std::sync::{Arc, Mutex};
use std::time::Duration;

use musterbox_runtime::{
    DeliveryClass, ManualClock, QueuedEvent, RuntimeController, RuntimeHandle,
    RuntimeError, RuntimeOptions, RuntimeState, SdkRuntime, TickBudget, TickResult,
};

pub struct RuntimeTestHarness {
    runtime: Option<SdkRuntime>,
    controller: Option<RuntimeController>,
    handle: Option<RuntimeHandle>,
    options: RuntimeOptions,
}

impl RuntimeTestHarness {
    pub fn new() -> Self {
        Self {
            runtime: None,
            controller: None,
            handle: None,
            options: RuntimeOptions::manual(),
        }
    }

    pub fn with_queue_capacity(mut self, cap: usize) -> Self {
        self.options.command_queue_capacity = cap;
        self
    }

    pub fn start(&mut self) -> Result<(), RuntimeError> {
        let rt = SdkRuntime::new(self.options.clone())?;
        let ctrl = rt.controller();
        let handle = rt.handle();
        ctrl.start()?;
        self.runtime = Some(rt);
        self.controller = Some(ctrl);
        self.handle = Some(handle);
        Ok(())
    }

    pub fn submit_and_tick(&self, cmd: &str) -> TickResult {
        let handle = self.handle.as_ref().expect("runtime not started");
        let controller = self.controller.as_ref().expect("runtime not started");
        handle
            .submit_command(cmd.to_string())
            .expect("submit failed");
        controller.tick(TickBudget::default()).expect("tick failed")
    }

    pub fn drain_events(&self) -> Vec<QueuedEvent> {
        let handle = self.handle.as_ref().expect("runtime not started");
        handle.poll_events(1024)
    }

    pub fn assert_state(&self, expected: RuntimeState) {
        let handle = self.handle.as_ref().expect("runtime not started");
        let actual = handle.get_state();
        assert_eq!(
            actual, expected,
            "expected state {expected:?}, got {actual:?}"
        );
    }

    pub fn assert_healthy(&self) {
        let handle = self.handle.as_ref().expect("runtime not started");
        let status = handle.health_status();
        assert_eq!(
            status,
            musterbox_runtime::HealthStatus::Healthy,
            "expected healthy, got {status:?}"
        );
    }

    pub fn shutdown(&mut self) {
        if let Some(ctrl) = self.controller.take() {
            let _ = ctrl.shutdown(false);
        }
        self.handle.take();
        self.runtime.take();
    }
}

pub struct ManualClockControl {
    clock: Arc<Mutex<ManualClock>>,
}

impl ManualClockControl {
    pub fn new() -> Self {
        Self {
            clock: Arc::new(Mutex::new(ManualClock::new())),
        }
    }

    pub fn advance_secs(&self, secs: u64) {
        if let Ok(mut clock) = self.clock.lock() {
            clock.advance(Duration::from_secs(secs));
        }
    }

    pub fn elapsed(&self) -> Duration {
        self.clock
            .lock()
            .map(|c| c.elapsed())
            .unwrap_or(Duration::ZERO)
    }

    pub fn clock(&self) -> Arc<Mutex<ManualClock>> {
        Arc::clone(&self.clock)
    }
}

impl Default for ManualClockControl {
    fn default() -> Self {
        Self::new()
    }
}

pub struct EventSequenceAssert;

impl EventSequenceAssert {
    pub fn assert_contains(events: &[QueuedEvent], expected: &str) {
        assert!(
            events.iter().any(|e| e.payload == expected),
            "expected event containing payload '{expected}', not found in {:?}",
            events.iter().map(|e| &e.payload).collect::<Vec<_>>()
        );
    }

    pub fn assert_sequence(events: &[QueuedEvent], expected: &[&str]) {
        let payloads: Vec<&str> = events.iter().map(|e| e.payload.as_str()).collect();
        assert_eq!(
            payloads.len(),
            expected.len(),
            "expected {} events, got {}: {:?}",
            expected.len(),
            payloads.len(),
            payloads
        );
        for (i, (actual, exp)) in payloads.iter().zip(expected.iter()).enumerate() {
            assert_eq!(
                actual, exp,
                "event mismatch at index {i}: expected '{exp}', got '{actual}'"
            );
        }
    }

    pub fn assert_class(events: &[QueuedEvent], class: DeliveryClass, min_count: usize) {
        let count = events
            .iter()
            .filter(|e| e.delivery_class == class)
            .count();
        assert!(
            count >= min_count,
            "expected at least {min_count} events with class {class:?}, found {count}"
        );
    }
}

pub struct QueueSaturationHelper;

impl QueueSaturationHelper {
    pub fn fill_command_queue(handle: &RuntimeHandle, capacity: usize) -> usize {
        let mut filled = 0;
        for i in 0..capacity {
            match handle.submit_command(format!("saturation-cmd-{i}")) {
                Ok(_) => filled += 1,
                Err(_) => break,
            }
        }
        filled
    }

    pub fn fill_event_queue(handle: &RuntimeHandle, capacity: usize) -> usize {
        let mut filled = 0;
        for i in 0..capacity {
            let _event = QueuedEvent {
                payload: format!("saturation-event-{i}"),
                delivery_class: DeliveryClass::Operational,
                emitted_at_ms: 0,
            };
            // Events are pushed through the runtime's tick, so we simulate
            // by submitting commands that generate events when ticked
            if handle.submit_command(format!("gen-event-{i}")).is_ok() {
                filled += 1;
            } else {
                break;
            }
        }
        filled
    }
}
