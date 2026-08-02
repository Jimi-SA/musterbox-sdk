//! Worker model and supervision.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::cancel::CancellationToken;
use crate::error::{RuntimeError, RuntimeErrorCode};

/// Worker classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WorkerClass {
    /// Failure causes runtime failure.
    Critical,
    /// May restart with bounded policy.
    Restartable,
    /// Failure degrades but doesn't stop runtime.
    Optional,
}

/// Worker state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WorkerState {
    Idle,
    Running,
    Restarting,
    Failed,
    Stopped,
}

/// Health status of a worker.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct WorkerHealth {
    pub id: String,
    pub class: WorkerClass,
    pub state: WorkerState,
    pub restart_count: u64,
    pub last_failure: Option<String>,
}

/// Bounded restart policy.
#[derive(Debug, Clone)]
pub struct RestartPolicy {
    pub max_restarts: u64,
    pub window: Duration,
    pub backoff: Duration,
}

impl Default for RestartPolicy {
    fn default() -> Self {
        Self {
            max_restarts: 3,
            window: Duration::from_secs(60),
            backoff: Duration::from_secs(1),
        }
    }
}

impl RestartPolicy {
    /// Check if restart is allowed given the count.
    #[must_use]
    pub fn can_restart(&self, restart_count: u64) -> bool {
        restart_count < self.max_restarts
    }

    /// Compute backoff duration for the given attempt.
    #[must_use]
    pub fn backoff_for(&self, attempt: u64) -> Duration {
        let multiplier = 1u64 << attempt.min(10);
        self.backoff
            .saturating_mul(multiplier as u32)
            .min(Duration::from_secs(30))
    }
}

/// A supervised worker slot.
pub struct Worker {
    pub id: String,
    pub class: WorkerClass,
    pub state: WorkerState,
    pub restart_count: u64,
    pub restart_policy: RestartPolicy,
    pub last_failure: Option<String>,
    pub cancel_token: CancellationToken,
}

impl Worker {
    #[must_use]
    pub fn new(id: String, class: WorkerClass, policy: RestartPolicy) -> Self {
        Self {
            id,
            class,
            state: WorkerState::Idle,
            restart_count: 0,
            restart_policy: policy,
            last_failure: None,
            cancel_token: CancellationToken::new(),
        }
    }

    pub fn mark_running(&mut self) {
        self.state = WorkerState::Running;
    }

    pub fn mark_failed(&mut self, reason: &str) {
        self.state = WorkerState::Failed;
        self.restart_count += 1;
        self.last_failure = Some(reason.to_string());
    }

    pub fn mark_stopped(&mut self) {
        self.state = WorkerState::Stopped;
    }

    pub fn can_restart(&self) -> bool {
        self.class == WorkerClass::Restartable
            && self.restart_policy.can_restart(self.restart_count)
    }

    pub fn health(&self) -> WorkerHealth {
        WorkerHealth {
            id: self.id.clone(),
            class: self.class,
            state: self.state,
            restart_count: self.restart_count,
            last_failure: self.last_failure.clone(),
        }
    }
}

/// Worker supervisor manages workers and their lifecycle.
#[derive(Default)]
pub struct Supervisor {
    workers: Arc<Mutex<Vec<Worker>>>,
    panic_count: Arc<Mutex<u64>>,
}

impl Supervisor {
    #[must_use]
    pub fn new() -> Self {
        Self {
            workers: Arc::new(Mutex::new(Vec::new())),
            panic_count: Arc::new(Mutex::new(0)),
        }
    }

    pub fn register_worker(&self, worker: Worker) -> Result<(), RuntimeError> {
        let mut workers = self.inner_workers()?;
        workers.push(worker);
        Ok(())
    }

    pub fn mark_worker_running(&self, id: &str) -> Result<(), RuntimeError> {
        let mut workers = self.inner_workers()?;
        if let Some(w) = workers.iter_mut().find(|w| w.id == id) {
            w.mark_running();
            Ok(())
        } else {
            Err(RuntimeError::new(
                RuntimeErrorCode::RuntimeInvariantViolation,
                format!("worker not found: {id}"),
            ))
        }
    }

    pub fn mark_worker_failed(&self, id: &str, reason: &str) -> Result<WorkerAction, RuntimeError> {
        let mut workers = self.inner_workers()?;
        if let Some(w) = workers.iter_mut().find(|w| w.id == id) {
            w.cancel_token.cancel();
            w.mark_failed(reason);
            let action = if w.can_restart() {
                WorkerAction::Restart
            } else if w.class == WorkerClass::Critical {
                WorkerAction::FailRuntime
            } else {
                WorkerAction::Degraded
            };
            Ok(action)
        } else {
            Err(RuntimeError::new(
                RuntimeErrorCode::RuntimeInvariantViolation,
                format!("worker not found: {id}"),
            ))
        }
    }

    pub fn mark_worker_stopped(&self, id: &str) -> Result<(), RuntimeError> {
        let mut workers = self.inner_workers()?;
        if let Some(w) = workers.iter_mut().find(|w| w.id == id) {
            w.mark_stopped();
            Ok(())
        } else {
            Err(RuntimeError::new(
                RuntimeErrorCode::RuntimeInvariantViolation,
                format!("worker not found: {id}"),
            ))
        }
    }

    pub fn record_panic(&self) {
        if let Ok(mut c) = self.panic_count.lock() {
            *c += 1;
        }
    }

    #[must_use]
    pub fn panic_count(&self) -> u64 {
        self.panic_count.lock().map_or(0, |c| *c)
    }

    pub fn health_snapshot(&self) -> Vec<WorkerHealth> {
        self.inner_workers()
            .map(|w| w.iter().map(Worker::health).collect())
            .unwrap_or_default()
    }

    pub fn cancel_all(&self) {
        if let Ok(workers) = self.workers.lock() {
            for w in workers.iter() {
                w.cancel_token.cancel();
            }
        }
    }

    fn inner_workers(&self) -> Result<std::sync::MutexGuard<'_, Vec<Worker>>, RuntimeError> {
        self.workers.lock().map_err(|e| {
            RuntimeError::new(
                RuntimeErrorCode::RuntimeInvariantViolation,
                format!("workers lock poisoned: {e}"),
            )
        })
    }
}

/// Action to take when a worker fails.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkerAction {
    Restart,
    FailRuntime,
    Degraded,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worker_lifecycle() {
        let mut w = Worker::new("w1".into(), WorkerClass::Critical, RestartPolicy::default());
        assert_eq!(w.state, WorkerState::Idle);
        w.mark_running();
        assert_eq!(w.state, WorkerState::Running);
        w.mark_failed("oops");
        assert_eq!(w.state, WorkerState::Failed);
        assert_eq!(w.restart_count, 1);
    }

    #[test]
    fn critical_worker_cannot_restart() {
        let mut w = Worker::new("w1".into(), WorkerClass::Critical, RestartPolicy::default());
        w.mark_failed("fail");
        assert!(!w.can_restart());
    }

    #[test]
    fn restartable_worker_can_restart_within_policy() {
        let policy = RestartPolicy {
            max_restarts: 3,
            ..RestartPolicy::default()
        };
        let mut w = Worker::new("w1".into(), WorkerClass::Restartable, policy);
        w.mark_failed("fail1");
        assert!(w.can_restart());
        w.mark_failed("fail2");
        assert!(w.can_restart());
        w.mark_failed("fail3");
        assert!(!w.can_restart());
    }

    #[test]
    fn optional_worker_degrades() {
        let mut w = Worker::new("w1".into(), WorkerClass::Optional, RestartPolicy::default());
        w.mark_failed("oops");
        assert!(!w.can_restart());
        assert_eq!(w.class, WorkerClass::Optional);
    }

    #[test]
    fn restart_backoff() {
        let policy = RestartPolicy {
            backoff: Duration::from_secs(1),
            ..RestartPolicy::default()
        };
        assert_eq!(policy.backoff_for(0), Duration::from_secs(1));
        assert_eq!(policy.backoff_for(1), Duration::from_secs(2));
        assert_eq!(policy.backoff_for(2), Duration::from_secs(4));
        assert_eq!(policy.backoff_for(10), Duration::from_secs(30));
    }

    #[test]
    fn supervisor_register_and_health() {
        let s = Supervisor::new();
        let w = Worker::new("w1".into(), WorkerClass::Critical, RestartPolicy::default());
        s.register_worker(w).unwrap();
        let health = s.health_snapshot();
        assert_eq!(health.len(), 1);
        assert_eq!(health[0].id, "w1");
    }

    #[test]
    fn supervisor_worker_actions() {
        let s = Supervisor::new();
        let w = Worker::new("w1".into(), WorkerClass::Critical, RestartPolicy::default());
        s.register_worker(w).unwrap();
        let action = s.mark_worker_failed("w1", "oops").unwrap();
        assert_eq!(action, WorkerAction::FailRuntime);
    }

    #[test]
    fn supervisor_restartable_action() {
        let s = Supervisor::new();
        let w = Worker::new(
            "w1".into(),
            WorkerClass::Restartable,
            RestartPolicy::default(),
        );
        s.register_worker(w).unwrap();
        let action = s.mark_worker_failed("w1", "oops").unwrap();
        assert_eq!(action, WorkerAction::Restart);
    }

    #[test]
    fn supervisor_optional_action() {
        let s = Supervisor::new();
        let w = Worker::new("w1".into(), WorkerClass::Optional, RestartPolicy::default());
        s.register_worker(w).unwrap();
        let action = s.mark_worker_failed("w1", "oops").unwrap();
        assert_eq!(action, WorkerAction::Degraded);
    }

    #[test]
    fn supervisor_panic_count() {
        let s = Supervisor::new();
        assert_eq!(s.panic_count(), 0);
        s.record_panic();
        s.record_panic();
        assert_eq!(s.panic_count(), 2);
    }
}
