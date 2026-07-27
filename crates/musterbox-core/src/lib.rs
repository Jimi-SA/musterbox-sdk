//! # musterbox-core
//!
//! The foundation crate of the `MusterBox` cross-engine SDK.
//!
//! ## Responsibility
//!
//! This crate defines the public SDK concepts:
//!
//! - SDK lifecycle states
//! - Version information
//! - Session abstractions (future)
//! - Command and event abstractions (future)
//! - Shared state transitions
//! - Engine-independent behaviour
//!
//! ## Design principles
//!
//! - No networking code
//! - No authentication code
//! - No backend coupling
//! - No engine-specific imports
//! - No business logic that belongs server-side
//!
//! The SDK is a **bridge**, not the intelligence or authority of `MusterBox`.
//! Any local result is provisional until accepted by the backend.

/// SDK version information.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SdkVersion {
    /// Semantic version of the SDK crate.
    pub semver: &'static str,
    /// Protocol version this SDK targets.
    pub protocol_version: ProtocolVersion,
    /// Rust edition used to build.
    pub rust_edition: &'static str,
}

impl SdkVersion {
    /// Returns the current SDK version.
    #[must_use]
    pub const fn current() -> Self {
        Self {
            semver: env!("CARGO_PKG_VERSION"),
            protocol_version: ProtocolVersion::new(1, 0, 0),
            rust_edition: "2024",
        }
    }
}

/// Protocol version following semantic versioning.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProtocolVersion {
    pub major: u16,
    pub minor: u16,
    pub patch: u16,
}

impl ProtocolVersion {
    /// Create a new protocol version.
    #[must_use]
    pub const fn new(major: u16, minor: u16, patch: u16) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }

    /// Check if this version is compatible with another (same major).
    #[must_use]
    pub const fn is_compatible_with(&self, other: &Self) -> bool {
        self.major == other.major
    }
}

impl std::fmt::Display for ProtocolVersion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// SDK lifecycle states.
///
/// The SDK transitions through these states as it initializes, operates,
/// and shuts down. The backend is the authority on session validity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SdkLifecycle {
    /// SDK instance created but not initialized.
    #[default]
    Uninitialized,
    /// SDK is initializing (loading config, preparing transport).
    Initialized,
    /// SDK is establishing connection and authenticating.
    Starting,
    /// SDK is fully operational and ready for commands.
    Ready,
    /// SDK is operating with reduced capability (e.g., offline mode).
    Degraded,
    /// SDK is shutting down gracefully.
    Stopping,
    /// SDK has stopped.
    Stopped,
    /// SDK encountered an unrecoverable error.
    Failed,
}

impl SdkLifecycle {
    /// Returns true if the SDK can accept commands in this state.
    #[must_use]
    pub const fn accepts_commands(self) -> bool {
        matches!(self, Self::Ready | Self::Degraded)
    }

    /// Returns true if the SDK is in a terminal state.
    #[must_use]
    pub const fn is_terminal(self) -> bool {
        matches!(self, Self::Stopped | Self::Failed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sdk_version_is_deterministic() {
        let v1 = SdkVersion::current();
        let v2 = SdkVersion::current();
        assert_eq!(v1, v2);
    }

    #[test]
    fn sdk_version_has_nonempty_semver() {
        let v = SdkVersion::current();
        assert!(!v.semver.is_empty());
    }

    #[test]
    fn protocol_version_display() {
        let pv = ProtocolVersion::new(1, 2, 3);
        assert_eq!(format!("{pv}"), "1.2.3");
    }

    #[test]
    fn protocol_version_compatibility() {
        let v1 = ProtocolVersion::new(1, 0, 0);
        let v2 = ProtocolVersion::new(1, 2, 3);
        let v3 = ProtocolVersion::new(2, 0, 0);
        assert!(v1.is_compatible_with(&v2));
        assert!(!v1.is_compatible_with(&v3));
    }

    #[test]
    fn lifecycle_default_is_uninitialized() {
        assert_eq!(SdkLifecycle::default(), SdkLifecycle::Uninitialized);
    }

    #[test]
    fn lifecycle_accepts_commands_only_when_ready_or_degraded() {
        assert!(SdkLifecycle::Ready.accepts_commands());
        assert!(SdkLifecycle::Degraded.accepts_commands());
        assert!(!SdkLifecycle::Uninitialized.accepts_commands());
        assert!(!SdkLifecycle::Initialized.accepts_commands());
        assert!(!SdkLifecycle::Starting.accepts_commands());
        assert!(!SdkLifecycle::Stopping.accepts_commands());
        assert!(!SdkLifecycle::Stopped.accepts_commands());
        assert!(!SdkLifecycle::Failed.accepts_commands());
    }

    #[test]
    fn lifecycle_terminal_states() {
        assert!(SdkLifecycle::Stopped.is_terminal());
        assert!(SdkLifecycle::Failed.is_terminal());
        assert!(!SdkLifecycle::Ready.is_terminal());
        assert!(!SdkLifecycle::Uninitialized.is_terminal());
    }

    #[test]
    fn lifecycle_all_variants_exist() {
        let all = [
            SdkLifecycle::Uninitialized,
            SdkLifecycle::Initialized,
            SdkLifecycle::Starting,
            SdkLifecycle::Ready,
            SdkLifecycle::Degraded,
            SdkLifecycle::Stopping,
            SdkLifecycle::Stopped,
            SdkLifecycle::Failed,
        ];
        assert_eq!(all.len(), 8);
    }
}
