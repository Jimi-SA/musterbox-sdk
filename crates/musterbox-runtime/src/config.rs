//! Runtime configuration options.

use std::time::Duration;

/// Runtime execution mode.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum RuntimeMode {
    /// Background threads owned by the runtime.
    #[default]
    Threaded,
    /// No background threads; host advances via tick().
    Manual,
}

/// Panic handling policy for runtime workers.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "kebab-case")]
pub enum PanicPolicy {
    /// Contain panic and report as error; worker may be restarted.
    #[default]
    Contain,
    /// Fail the entire runtime on any worker panic.
    FailRuntime,
}

/// Diagnostic verbosity level.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum DiagnosticLevel {
    Off,
    Minimal,
    #[default]
    Normal,
    Verbose,
}

/// Runtime-specific configuration not covered by ValidatedConfig.
#[derive(Debug, Clone)]
pub struct RuntimeOptions {
    pub mode: RuntimeMode,
    pub command_queue_capacity: usize,
    pub event_queue_capacity: usize,
    pub shutdown_timeout: Duration,
    pub worker_count: usize,
    pub event_poll_limit: usize,
    pub panic_policy: PanicPolicy,
    pub timer_resolution: Duration,
    pub diagnostic_level: DiagnosticLevel,
    pub tick_budget_commands: usize,
    pub tick_budget_timers: usize,
    pub tick_budget_worker_steps: usize,
    pub tick_budget_duration: Duration,
}

impl Default for RuntimeOptions {
    fn default() -> Self {
        Self {
            mode: RuntimeMode::Threaded,
            command_queue_capacity: 256,
            event_queue_capacity: 1024,
            shutdown_timeout: Duration::from_secs(5),
            worker_count: 2,
            event_poll_limit: 64,
            panic_policy: PanicPolicy::Contain,
            timer_resolution: Duration::from_millis(10),
            diagnostic_level: DiagnosticLevel::Normal,
            tick_budget_commands: 32,
            tick_budget_timers: 16,
            tick_budget_worker_steps: 32,
            tick_budget_duration: Duration::from_millis(16),
        }
    }
}

impl RuntimeOptions {
    /// Create manual-mode options suitable for deterministic testing.
    #[must_use]
    pub fn manual() -> Self {
        Self {
            mode: RuntimeMode::Manual,
            command_queue_capacity: 64,
            event_queue_capacity: 256,
            shutdown_timeout: Duration::from_secs(1),
            worker_count: 0,
            event_poll_limit: 32,
            panic_policy: PanicPolicy::Contain,
            timer_resolution: Duration::from_millis(1),
            diagnostic_level: DiagnosticLevel::Minimal,
            tick_budget_commands: 16,
            tick_budget_timers: 8,
            tick_budget_worker_steps: 16,
            tick_budget_duration: Duration::from_millis(100),
        }
    }

    /// Validate runtime options. Returns error description if invalid.
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.command_queue_capacity == 0 {
            return Err("command_queue_capacity must be > 0");
        }
        if self.event_queue_capacity == 0 {
            return Err("event_queue_capacity must be > 0");
        }
        if self.shutdown_timeout.is_zero() {
            return Err("shutdown_timeout must be > 0");
        }
        if self.timer_resolution.is_zero() {
            return Err("timer_resolution must be > 0");
        }
        if self.tick_budget_commands == 0 {
            return Err("tick_budget_commands must be > 0");
        }
        if self.tick_budget_timers == 0 {
            return Err("tick_budget_timers must be > 0");
        }
        if self.tick_budget_worker_steps == 0 {
            return Err("tick_budget_worker_steps must be > 0");
        }
        if self.tick_budget_duration.is_zero() {
            return Err("tick_budget_duration must be > 0");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_options_are_valid() {
        let opts = RuntimeOptions::default();
        assert!(opts.validate().is_ok());
    }

    #[test]
    fn manual_options_are_valid() {
        let opts = RuntimeOptions::manual();
        assert!(opts.validate().is_ok());
        assert_eq!(opts.mode, RuntimeMode::Manual);
        assert_eq!(opts.worker_count, 0);
    }

    #[test]
    fn zero_capacity_fails() {
        let mut opts = RuntimeOptions::default();
        opts.command_queue_capacity = 0;
        assert!(opts.validate().is_err());
    }

    #[test]
    fn zero_event_capacity_fails() {
        let mut opts = RuntimeOptions::default();
        opts.event_queue_capacity = 0;
        assert!(opts.validate().is_err());
    }

    #[test]
    fn zero_shutdown_timeout_fails() {
        let mut opts = RuntimeOptions::default();
        opts.shutdown_timeout = Duration::ZERO;
        assert!(opts.validate().is_err());
    }
}
