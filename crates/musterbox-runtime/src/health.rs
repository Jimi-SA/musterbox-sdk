//! Runtime health reporting.

use crate::lifecycle::RuntimeState;
use crate::worker::WorkerHealth;
use serde::{Deserialize, Serialize};

/// Overall health status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HealthStatus {
    Healthy,
    Degraded,
    Unhealthy,
    Stopping,
    Stopped,
}

/// Queue health snapshot.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueueHealth {
    pub capacity: usize,
    pub depth: usize,
    pub remaining: usize,
    pub utilization_percent: f64,
}

/// Safe runtime failure information.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SafeRuntimeFailure {
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub correlation_id: Option<String>,
}

/// Complete runtime health snapshot.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeHealth {
    pub lifecycle_state: RuntimeState,
    pub overall_status: HealthStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub started_at_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub uptime_ms: Option<u64>,
    pub command_queue: QueueHealth,
    pub event_queue: QueueHealth,
    pub workers: Vec<WorkerHealth>,
    pub cancellation_requested: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_failure: Option<SafeRuntimeFailure>,
    pub restart_count: u64,
    pub panic_count: u64,
}

impl RuntimeHealth {
    #[must_use]
    pub fn compute_status(&self) -> HealthStatus {
        if self.lifecycle_state == RuntimeState::Stopped {
            return HealthStatus::Stopped;
        }
        if self.lifecycle_state == RuntimeState::Stopping {
            return HealthStatus::Stopping;
        }
        if self.lifecycle_state == RuntimeState::Failed || self.last_failure.is_some() {
            return HealthStatus::Unhealthy;
        }
        if self.lifecycle_state == RuntimeState::Degraded {
            return HealthStatus::Degraded;
        }
        let queue_pressure = self.command_queue.utilization_percent > 80.0
            || self.event_queue.utilization_percent > 80.0;
        let worker_degraded = self
            .workers
            .iter()
            .any(|w| w.state == crate::worker::WorkerState::Failed);
        if queue_pressure || worker_degraded {
            return HealthStatus::Degraded;
        }
        HealthStatus::Healthy
    }
}

/// Safe diagnostics snapshot.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiagnosticsSnapshot {
    pub sdk_version: String,
    pub protocol_version: String,
    pub runtime_mode: String,
    pub lifecycle_state: RuntimeState,
    pub health_status: HealthStatus,
    pub command_queue_capacity: usize,
    pub command_queue_depth: usize,
    pub event_queue_capacity: usize,
    pub event_queue_depth: usize,
    pub worker_count: usize,
    pub workers_running: usize,
    pub workers_failed: usize,
    pub restart_count: u64,
    pub panic_count: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_failure_code: Option<String>,
    pub started_at_ms: Option<u64>,
    pub uptime_ms: Option<u64>,
    pub cancellation_requested: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lifecycle::RuntimeState;

    fn healthy_health() -> RuntimeHealth {
        RuntimeHealth {
            lifecycle_state: RuntimeState::Running,
            overall_status: HealthStatus::Healthy,
            started_at_ms: Some(0),
            uptime_ms: Some(1000),
            command_queue: QueueHealth {
                capacity: 256,
                depth: 10,
                remaining: 246,
                utilization_percent: 3.9,
            },
            event_queue: QueueHealth {
                capacity: 1024,
                depth: 5,
                remaining: 1019,
                utilization_percent: 0.5,
            },
            workers: vec![],
            cancellation_requested: false,
            last_failure: None,
            restart_count: 0,
            panic_count: 0,
        }
    }

    #[test]
    fn healthy_status() {
        let h = healthy_health();
        assert_eq!(h.compute_status(), HealthStatus::Healthy);
    }

    #[test]
    fn degraded_on_queue_pressure() {
        let mut h = healthy_health();
        h.command_queue.utilization_percent = 90.0;
        assert_eq!(h.compute_status(), HealthStatus::Degraded);
    }

    #[test]
    fn unhealthy_on_failure() {
        let mut h = healthy_health();
        h.last_failure = Some(SafeRuntimeFailure {
            code: "MBX-RUNTIME-011".into(),
            message: "worker failed".into(),
            correlation_id: None,
        });
        assert_eq!(h.compute_status(), HealthStatus::Unhealthy);
    }

    #[test]
    fn stopped_when_stopped() {
        let mut h = healthy_health();
        h.lifecycle_state = RuntimeState::Stopped;
        assert_eq!(h.compute_status(), HealthStatus::Stopped);
    }

    #[test]
    fn stopping_when_stopping() {
        let mut h = healthy_health();
        h.lifecycle_state = RuntimeState::Stopping;
        assert_eq!(h.compute_status(), HealthStatus::Stopping);
    }
}
