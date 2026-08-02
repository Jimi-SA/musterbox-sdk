//! Runtime lifecycle state machine.

use crate::error::{RuntimeError, RuntimeErrorCode};
use serde::{Deserialize, Serialize};

/// Runtime lifecycle states.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum RuntimeState {
    #[default]
    Uninitialized,
    Starting,
    Running,
    Degraded,
    Stopping,
    Stopped,
    Failed,
}

impl RuntimeState {
    /// Can the runtime accept commands in this state?
    #[must_use]
    pub const fn accepts_commands(self) -> bool {
        matches!(self, Self::Running | Self::Degraded)
    }

    /// Is this a terminal state?
    #[must_use]
    pub const fn is_terminal(self) -> bool {
        matches!(self, Self::Stopped | Self::Failed)
    }

    /// Can the runtime be restarted from this state?
    #[must_use]
    pub const fn can_restart(self) -> bool {
        matches!(self, Self::Stopped)
    }

    /// Get valid transitions from this state.
    #[must_use]
    pub fn valid_targets(self) -> &'static [RuntimeState] {
        match self {
            Self::Uninitialized => &[RuntimeState::Starting],
            Self::Starting => &[RuntimeState::Running, RuntimeState::Failed],
            Self::Running => &[RuntimeState::Degraded, RuntimeState::Stopping],
            Self::Degraded => &[RuntimeState::Running, RuntimeState::Stopping],
            Self::Stopping => &[RuntimeState::Stopped],
            Self::Stopped => &[],
            Self::Failed => &[RuntimeState::Stopping],
        }
    }

    /// Attempt a transition. Returns Ok(target) or Err with stable code.
    pub fn transition_to(self, target: RuntimeState) -> Result<RuntimeState, RuntimeError> {
        if self.valid_targets().contains(&target) {
            Ok(target)
        } else {
            Err(RuntimeError::new(
                RuntimeErrorCode::InvalidLifecycleTransition,
                format!("cannot transition from {self:?} to {target:?}"),
            )
            .with_detail(format!("valid_targets: {:?}", self.valid_targets())))
        }
    }
}

impl std::fmt::Display for RuntimeState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Uninitialized => write!(f, "uninitialized"),
            Self::Starting => write!(f, "starting"),
            Self::Running => write!(f, "running"),
            Self::Degraded => write!(f, "degraded"),
            Self::Stopping => write!(f, "stopping"),
            Self::Stopped => write!(f, "stopped"),
            Self::Failed => write!(f, "failed"),
        }
    }
}

/// State transition record.
#[derive(Debug, Clone)]
pub struct StateTransition {
    pub from: RuntimeState,
    pub to: RuntimeState,
    pub timestamp_ms: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_uninitialized() {
        assert_eq!(RuntimeState::default(), RuntimeState::Uninitialized);
    }

    #[test]
    fn valid_transitions() {
        assert!(
            RuntimeState::Uninitialized
                .transition_to(RuntimeState::Starting)
                .is_ok()
        );
        assert!(
            RuntimeState::Starting
                .transition_to(RuntimeState::Running)
                .is_ok()
        );
        assert!(
            RuntimeState::Starting
                .transition_to(RuntimeState::Failed)
                .is_ok()
        );
        assert!(
            RuntimeState::Running
                .transition_to(RuntimeState::Degraded)
                .is_ok()
        );
        assert!(
            RuntimeState::Running
                .transition_to(RuntimeState::Stopping)
                .is_ok()
        );
        assert!(
            RuntimeState::Degraded
                .transition_to(RuntimeState::Running)
                .is_ok()
        );
        assert!(
            RuntimeState::Degraded
                .transition_to(RuntimeState::Stopping)
                .is_ok()
        );
        assert!(
            RuntimeState::Stopping
                .transition_to(RuntimeState::Stopped)
                .is_ok()
        );
        assert!(
            RuntimeState::Failed
                .transition_to(RuntimeState::Stopping)
                .is_ok()
        );
    }

    #[test]
    fn invalid_transitions() {
        assert!(
            RuntimeState::Uninitialized
                .transition_to(RuntimeState::Running)
                .is_err()
        );
        assert!(
            RuntimeState::Uninitialized
                .transition_to(RuntimeState::Stopped)
                .is_err()
        );
        assert!(
            RuntimeState::Running
                .transition_to(RuntimeState::Starting)
                .is_err()
        );
        assert!(
            RuntimeState::Running
                .transition_to(RuntimeState::Uninitialized)
                .is_err()
        );
        assert!(
            RuntimeState::Stopped
                .transition_to(RuntimeState::Running)
                .is_err()
        );
        assert!(
            RuntimeState::Failed
                .transition_to(RuntimeState::Running)
                .is_err()
        );
    }

    #[test]
    fn accepts_commands_only_running_degraded() {
        assert!(RuntimeState::Running.accepts_commands());
        assert!(RuntimeState::Degraded.accepts_commands());
        assert!(!RuntimeState::Uninitialized.accepts_commands());
        assert!(!RuntimeState::Starting.accepts_commands());
        assert!(!RuntimeState::Stopping.accepts_commands());
        assert!(!RuntimeState::Stopped.accepts_commands());
        assert!(!RuntimeState::Failed.accepts_commands());
    }

    #[test]
    fn terminal_states() {
        assert!(RuntimeState::Stopped.is_terminal());
        assert!(RuntimeState::Failed.is_terminal());
        assert!(!RuntimeState::Running.is_terminal());
        assert!(!RuntimeState::Degraded.is_terminal());
    }

    #[test]
    fn can_restart_from_stopped() {
        assert!(RuntimeState::Stopped.can_restart());
        assert!(!RuntimeState::Failed.can_restart());
        assert!(!RuntimeState::Running.can_restart());
    }

    #[test]
    fn display() {
        assert_eq!(format!("{}", RuntimeState::Running), "running");
        assert_eq!(format!("{}", RuntimeState::Degraded), "degraded");
    }

    #[test]
    fn all_states_have_transitions() {
        let states = [
            RuntimeState::Uninitialized,
            RuntimeState::Starting,
            RuntimeState::Running,
            RuntimeState::Degraded,
            RuntimeState::Stopping,
            RuntimeState::Stopped,
            RuntimeState::Failed,
        ];
        for state in &states {
            let targets = state.valid_targets();
            if *state != RuntimeState::Stopped {
                assert!(!targets.is_empty(), "{state:?} has no valid targets");
            }
        }
    }
}
