//! # musterbox-runtime
//!
//! The runtime crate of the MusterBox cross-engine SDK.
//!
//! ## Responsibility
//!
//! This crate will manage:
//!
//! - Async runtime management
//! - Background workers
//! - Cancellation tokens
//! - Internal task supervision
//! - Timers
//! - Engine-safe event dispatch
//!
//! ## Current status
//!
//! No runtime is started in Step 1. Background threads are not launched.
//! This crate provides only documentation and placeholder types.

/// Runtime state indicator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RuntimeState {
    /// No runtime active.
    Dormant,
    /// Runtime is initializing.
    Initializing,
    /// Runtime is active and processing tasks.
    Active,
    /// Runtime is shutting down.
    ShuttingDown,
}

impl RuntimeState {
    /// Returns true if the runtime can accept work.
    pub const fn can_accept_work(self) -> bool {
        matches!(self, Self::Active)
    }
}

impl Default for RuntimeState {
    fn default() -> Self {
        Self::Dormant
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runtime_default_is_dormant() {
        assert_eq!(RuntimeState::default(), RuntimeState::Dormant);
    }

    #[test]
    fn runtime_accepts_work_only_when_active() {
        assert!(RuntimeState::Active.can_accept_work());
        assert!(!RuntimeState::Dormant.can_accept_work());
        assert!(!RuntimeState::Initializing.can_accept_work());
        assert!(!RuntimeState::ShuttingDown.can_accept_work());
    }
}
