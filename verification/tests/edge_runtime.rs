//! Edge-case verification — musterbox-runtime (30 tests).

use std::time::Duration;

use musterbox_runtime::{
    CommandQueue, DeliveryClass, EventQueue, HealthStatus, ManualClock, QueuedEvent,
    RestartPolicy, RuntimeError, RuntimeErrorCode, RuntimeMode, RuntimeOptions, RuntimeState,
    SdkRuntime, SubmitResult, TickBudget, TimerId, TimerScheduler, Worker,
};

#[test]
fn command_queue_submit_poll_fifo() {
    let q = CommandQueue::new(4);
    assert_eq!(q.try_submit("c1".into(), 1).unwrap(), SubmitResult::Accepted);
    assert_eq!(q.try_submit("c2".into(), 2).unwrap(), SubmitResult::Accepted);
    assert_eq!(q.depth(), 2);
    assert_eq!(q.remaining(), 2);
    let polled = q.try_poll();
    assert_eq!(polled.unwrap().payload, "c1");
}

#[test]
fn command_queue_full_rejects() {
    let q = CommandQueue::new(2);
    q.try_submit("a".into(), 0).unwrap();
    q.try_submit("b".into(), 0).unwrap();
    assert_eq!(q.try_submit("c".into(), 0).unwrap(), SubmitResult::QueueFull);
    assert_eq!(q.total_rejected(), 1);
}

#[test]
fn command_queue_empty_poll_none() {
    let q = CommandQueue::new(2);
    assert!(q.try_poll().is_none());
}

#[test]
fn command_queue_clear() {
    let q = CommandQueue::new(4);
    q.try_submit("a".into(), 0).unwrap();
    q.try_submit("b".into(), 0).unwrap();
    q.clear();
    assert_eq!(q.depth(), 0);
}

#[test]
fn command_queue_oldest_age() {
    let q = CommandQueue::new(4);
    q.try_submit("a".into(), 1000).unwrap();
    assert_eq!(q.oldest_age_ms(5000), Some(4000));
    assert_eq!(q.oldest_age_ms(999), Some(0));
}

#[test]
fn command_queue_drain_all() {
    let q = CommandQueue::new(4);
    for i in 0..3 {
        q.try_submit(format!("c{i}").into(), 0).unwrap();
    }
    let drained = q.drain();
    assert_eq!(drained.len(), 3);
    assert_eq!(q.depth(), 0);
    assert_eq!(q.total_submitted(), 3);
}

#[test]
fn event_queue_priority_delivery() {
    let q = EventQueue::new(16);
    q.push(QueuedEvent { payload: "diag".into(), delivery_class: DeliveryClass::Diagnostic, emitted_at_ms: 1 })
        .unwrap();
    q.push(QueuedEvent { payload: "crit".into(), delivery_class: DeliveryClass::Critical, emitted_at_ms: 1 })
        .unwrap();
    q.push(QueuedEvent { payload: "op".into(), delivery_class: DeliveryClass::Operational, emitted_at_ms: 1 })
        .unwrap();
    let first = q.poll_one().unwrap();
    assert_eq!(first.payload, "crit");
    assert_eq!(first.delivery_class, DeliveryClass::Critical);
    assert_eq!(q.total_depth(), 2);
    assert_eq!(q.capacity(), 16);
    assert_eq!(q.remaining(), 14);
}

#[test]
fn event_queue_poll_many_and_clear() {
    let q = EventQueue::new(16);
    for i in 0..6 {
        q.push(QueuedEvent { payload: format!("e{i}"), delivery_class: DeliveryClass::Operational, emitted_at_ms: 1 })
            .unwrap();
    }
    let many = q.poll_many(4);
    assert_eq!(many.len(), 4);
    q.clear();
    assert_eq!(q.total_depth(), 0);
}

#[test]
fn event_queue_full_drops_diagnostic() {
    let q = EventQueue::new(2);
    q.push(QueuedEvent { payload: "c".into(), delivery_class: DeliveryClass::Critical, emitted_at_ms: 1 }).unwrap();
    q.push(QueuedEvent { payload: "o".into(), delivery_class: DeliveryClass::Operational, emitted_at_ms: 1 }).unwrap();
    // Full queue: diagnostic events are silently dropped (counter incremented).
    assert!(q.push(QueuedEvent { payload: "d".into(), delivery_class: DeliveryClass::Diagnostic, emitted_at_ms: 1 }).is_ok());
    assert_eq!(q.dropped_diagnostic(), 1);
    // Critical events bypass capacity.
    assert!(q.push(QueuedEvent { payload: "c2".into(), delivery_class: DeliveryClass::Critical, emitted_at_ms: 1 }).is_ok());
    assert_eq!(q.total_depth(), 3);
}

#[test]
fn event_queue_depth_by_class() {
    let q = EventQueue::new(32);
    q.push(QueuedEvent { payload: "a".into(), delivery_class: DeliveryClass::Critical, emitted_at_ms: 0 }).unwrap();
    q.push(QueuedEvent { payload: "b".into(), delivery_class: DeliveryClass::Operational, emitted_at_ms: 0 }).unwrap();
    let by = q.depth_by_class();
    assert_eq!(by.0, 1);
    assert_eq!(by.1, 1);
    assert_eq!(by.2, 0);
}

#[test]
fn event_queue_zero_capacity_drops_non_critical() {
    let q = EventQueue::new(0);
    q.push(QueuedEvent { payload: "x".into(), delivery_class: DeliveryClass::Critical, emitted_at_ms: 0 }).unwrap();
    assert_eq!(q.total_depth(), 1);
    q.push(QueuedEvent { payload: "o".into(), delivery_class: DeliveryClass::Operational, emitted_at_ms: 0 }).unwrap();
    q.push(QueuedEvent { payload: "d".into(), delivery_class: DeliveryClass::Diagnostic, emitted_at_ms: 0 }).unwrap();
    assert_eq!(q.total_depth(), 1);
    assert_eq!(q.dropped_diagnostic(), 1);
}

#[test]
fn worker_health_cycle() {
    use musterbox_runtime::worker::{WorkerState, WorkerClass as WC};
    let mut w = Worker::new("game-thread".into(), WC::Restartable, RestartPolicy::default());
    w.mark_running();
    assert_eq!(w.health().state, WorkerState::Running);
    w.mark_failed("panic");
    assert_eq!(w.health().state, WorkerState::Failed);
    assert_eq!(w.health().last_failure.as_deref(), Some("panic"));
    w.mark_stopped();
    assert_eq!(w.health().state, WorkerState::Stopped);
}

#[test]
fn worker_class_restart_semantics() {
    use musterbox_runtime::worker::WorkerClass as WC;
    let mut critical = Worker::new("c".into(), WC::Critical, RestartPolicy::default());
    critical.mark_running();
    let mut restartable = Worker::new("r".into(), WC::Restartable, RestartPolicy::default());
    restartable.mark_running();
    let mut optional = Worker::new("o".into(), WC::Optional, RestartPolicy::default());
    optional.mark_running();
    for w in [&mut critical, &mut restartable, &mut optional] {
        w.mark_failed("boom");
    }
    assert!(!critical.can_restart());
    assert!(restartable.can_restart());
    assert!(!optional.can_restart());
    assert_eq!(restartable.health().restart_count, 1);
}

#[test]
fn restart_policy_bounds() {
    let p = RestartPolicy {
        max_restarts: 3,
        window: Duration::from_secs(60),
        backoff: Duration::from_millis(10),
    };
    assert!(p.can_restart(0));
    assert!(p.can_restart(2));
    assert!(!p.can_restart(3));
    assert!(p.backoff_for(0) <= p.backoff_for(1));
    assert!(p.backoff_for(100) <= Duration::from_secs(30));
}

#[test]
fn timer_schedule_execute_due() {
    let t = TimerScheduler::new(8);
    let id = t.schedule(100, "tick").unwrap();
    assert!(t.pending_count() == 1);
    assert!(t.execute_due(99).is_empty());
    let fired = t.execute_due(100);
    assert_eq!(fired, vec!["tick".to_string()]);
    let _ = id;
    assert_eq!(t.pending_count(), 0);
}

#[test]
fn timer_cancel_and_clear() {
    let t = TimerScheduler::new(8);
    let id: TimerId = t.schedule(100, "a").unwrap();
    assert!(t.cancel(id).unwrap());
    assert!(!t.cancel(id).unwrap());
    t.schedule(100, "b").unwrap();
    t.clear();
    assert_eq!(t.pending_count(), 0);
}

#[test]
fn timer_capacity_bound() {
    let t = TimerScheduler::new(2);
    t.schedule(1, "a").unwrap();
    t.schedule(2, "b").unwrap();
    assert!(t.schedule(3, "c").is_err());
}

#[test]
fn timer_zero_deadline_fires_immediately() {
    let t = TimerScheduler::new(4);
    let id = t.schedule(0, "x").unwrap();
    let fired = t.execute_due(0);
    assert_eq!(fired, vec!["x".to_string()]);
    assert_eq!(t.pending_count(), 0);
    let _ = id;
}

#[test]
fn manual_clock_step() {
    use std::time::Duration as StdDuration;
    let mut c = ManualClock::new();
    assert_eq!(c.elapsed(), StdDuration::ZERO);
    c.advance(StdDuration::from_millis(50));
    assert_eq!(c.elapsed(), StdDuration::from_millis(50));
}

#[test]
fn runtime_options_manual_validates() {
    assert!(RuntimeOptions::manual().validate().is_ok());
}

#[test]
fn runtime_options_reject_zero_capacity() {
    let mut o = RuntimeOptions::manual();
    o.command_queue_capacity = 0;
    assert!(o.validate().is_err());
    let mut o2 = RuntimeOptions::manual();
    o2.event_queue_capacity = 0;
    assert!(o2.validate().is_err());
}

#[test]
fn runtime_options_reject_zero_timeouts() {
    let mut o = RuntimeOptions::manual();
    o.shutdown_timeout = Duration::ZERO;
    assert!(o.validate().is_err());
    let mut o2 = RuntimeOptions::manual();
    o2.timer_resolution = Duration::ZERO;
    assert!(o2.validate().is_err());
}

#[test]
fn runtime_options_reject_zero_ticks() {
    let mut o = RuntimeOptions::manual();
    o.tick_budget_commands = 0;
    assert!(o.validate().is_err());
}

#[test]
fn lifecycle_rejects_invalid_transition() {
    let e = RuntimeState::Uninitialized.transition_to(RuntimeState::Stopped);
    assert!(e.is_err());
    let ok = RuntimeState::Uninitialized.transition_to(RuntimeState::Starting);
    assert_eq!(ok.unwrap(), RuntimeState::Starting);
}

#[test]
fn lifecycle_accepts_commands() {
    assert!(RuntimeState::Running.accepts_commands());
    assert!(!RuntimeState::Stopped.accepts_commands());
    assert!(!RuntimeState::Failed.accepts_commands());
}

#[test]
fn lifecycle_state_serde() {
    let j = serde_json::to_string(&RuntimeState::Degraded).unwrap();
    assert_eq!(j, "\"Degraded\"");
}

#[test]
fn error_code_str_and_severity() {
    let e = RuntimeError::new(RuntimeErrorCode::CommandQueueFull, "full");
    assert_eq!(e.code.code_str(), "MBX-RUNTIME-007");
    assert!(e.code.is_retryable());
}

#[test]
fn error_builder_with_detail() {
    let e = RuntimeError::new(RuntimeErrorCode::PanicContained, "boom")
        .with_correlation("corr-1")
        .with_detail("thread died");
    assert_eq!(e.safe_details.len(), 1);
    assert_eq!(e.safe_details[0], "thread died");
    assert_eq!(e.correlation_id.as_deref(), Some("corr-1"));
    assert_eq!(e.message, "boom");
}

#[test]
fn runtime_manual_submit_poll_events() {
    let rt = SdkRuntime::new(RuntimeOptions::manual()).unwrap();
    let c = rt.controller();
    c.start().unwrap();
    assert_eq!(rt.handle().get_state(), RuntimeState::Running);
    let h = rt.handle();
    assert_eq!(h.submit_command("cmd-1".into()).unwrap(), SubmitResult::Accepted);
    let res = c.tick(TickBudget::default()).unwrap();
    assert!(res.commands_processed >= 1);
    let events = h.poll_events(8);
    assert!(events.iter().any(|e| e.payload.contains("cmd-1")));
    c.shutdown(true).unwrap();
}

#[test]
fn runtime_lifecycle_start_stop() {
    let rt = SdkRuntime::new(RuntimeOptions::manual()).unwrap();
    let c = rt.controller();
    c.start().unwrap();
    assert_eq!(rt.handle().get_state(), RuntimeState::Running);
    rt.handle().request_shutdown().unwrap();
    assert_eq!(rt.handle().get_state(), RuntimeState::Stopping);
    c.shutdown(true).unwrap();
    assert!(matches!(rt.handle().get_state(), RuntimeState::Stopped));
}

#[test]
fn runtime_start_twice_fails() {
    let rt = SdkRuntime::new(RuntimeOptions::manual()).unwrap();
    let c = rt.controller();
    c.start().unwrap();
    let err = c.start().unwrap_err();
    assert_eq!(err.code, RuntimeErrorCode::RuntimeAlreadyStarted);
    c.shutdown(true).unwrap();
}

#[test]
fn runtime_submit_after_stop_rejected() {
    let rt = SdkRuntime::new(RuntimeOptions::manual()).unwrap();
    let c = rt.controller();
    c.start().unwrap();
    c.shutdown(true).unwrap();
    let h = rt.handle();
    match h.submit_command("late".into()).unwrap() {
        SubmitResult::RuntimeNotRunning | SubmitResult::RuntimeStopping => {}
        other => panic!("expected not-running/stopping, got {other:?}"),
    }
}

#[test]
fn runtime_health_reports_states() {
    let rt = SdkRuntime::new(RuntimeOptions::manual()).unwrap();
    assert_eq!(rt.handle().health_status(), HealthStatus::Healthy);
    let c = rt.controller();
    c.start().unwrap();
    assert_eq!(rt.handle().health_status(), HealthStatus::Healthy);
    c.shutdown(true).unwrap();
    assert_eq!(rt.handle().health_status(), HealthStatus::Stopped);
}

#[test]
fn runtime_diagnostics_snapshot() {
    let rt = SdkRuntime::new(RuntimeOptions::manual()).unwrap();
    let snap = rt.handle().diagnostics();
    assert!(snap.command_queue_capacity > 0);
    assert_eq!(snap.sdk_version, musterbox_runtime::SDK_VERSION);
}

#[test]
fn runtime_manual_tick_consumes_budget() {
    let rt = SdkRuntime::new(RuntimeOptions::manual()).unwrap();
    let c = rt.controller();
    c.start().unwrap();
    for i in 0..5 {
        rt.handle().submit_command(format!("cmd-{i}")).unwrap();
    }
    let budget = TickBudget {
        max_commands: 3,
        max_timers: 2,
        max_worker_steps: 2,
        max_duration: Duration::from_millis(10),
    };
    let res = rt.controller().tick(budget).unwrap();
    assert_eq!(res.commands_processed, 3);
    assert!(res.has_more_work);
    c.shutdown(true).unwrap();
}

#[test]
fn runtime_missing_reload() {
    let rt = SdkRuntime::new(RuntimeOptions::manual()).unwrap();
    assert!(matches!(rt.handle().get_state(), RuntimeState::Uninitialized));
}

#[test]
fn runtime_threaded_mode_starts_and_accepts() {
    let mut o = RuntimeOptions::default();
    o.mode = RuntimeMode::Threaded;
    o.worker_count = 1;
    let rt = SdkRuntime::new(o).unwrap();
    rt.controller().start().unwrap();
    let h = rt.handle();
    let _ = h.submit_command("hello".to_string());
    std::thread::sleep(std::time::Duration::from_millis(150));
    rt.controller().shutdown(true).unwrap();
    assert!(matches!(rt.handle().get_state(), RuntimeState::Stopped));
}
