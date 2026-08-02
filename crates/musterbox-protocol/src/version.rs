//! Protocol version model.
//!
//! The protocol version is independent of the SDK crate version,
//! configuration schema version, and FFI ABI version.

use serde::{Deserialize, Serialize};
use std::fmt;

/// Strongly typed protocol version.
///
/// The protocol version is independent of:
/// - SDK semantic version
/// - Configuration schema version
/// - FFI ABI version
/// - Unity adapter version
/// - Godot adapter version
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ProtocolVersion {
    /// Major version — incremented for breaking changes.
    pub major: u16,
    /// Minor version — incremented for backward-compatible additions.
    pub minor: u16,
}

impl ProtocolVersion {
    /// Current protocol version.
    pub const CURRENT: Self = Self { major: 1, minor: 0 };

    /// Create a new protocol version.
    #[must_use]
    pub const fn new(major: u16, minor: u16) -> Self {
        Self { major, minor }
    }

    /// Returns true if this version is compatible with `other`.
    ///
    /// Same major version required. Minor version must be >= required.
    #[must_use]
    pub const fn is_compatible_with(self, required: Self) -> bool {
        self.major == required.major && self.minor >= required.minor
    }

    /// Returns true if this version is the exact same as `other`.
    #[must_use]
    pub const fn is_exact(self, other: Self) -> bool {
        self.major == other.major && self.minor == other.minor
    }
}

impl fmt::Display for ProtocolVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.major, self.minor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn current_version_is_1_0() {
        assert_eq!(ProtocolVersion::CURRENT.major, 1);
        assert_eq!(ProtocolVersion::CURRENT.minor, 0);
    }

    #[test]
    fn exact_match() {
        let v = ProtocolVersion::new(1, 0);
        assert!(v.is_exact(ProtocolVersion::CURRENT));
    }

    #[test]
    fn compatible_same_major_higher_minor() {
        let v = ProtocolVersion::new(1, 2);
        assert!(v.is_compatible_with(ProtocolVersion::new(1, 0)));
    }

    #[test]
    fn incompatible_different_major() {
        let v = ProtocolVersion::new(2, 0);
        assert!(!v.is_compatible_with(ProtocolVersion::new(1, 0)));
    }

    #[test]
    fn incompatible_lower_minor() {
        let v = ProtocolVersion::new(1, 0);
        assert!(!v.is_compatible_with(ProtocolVersion::new(1, 2)));
    }

    #[test]
    fn display_format() {
        let v = ProtocolVersion::new(1, 5);
        assert_eq!(format!("{v}"), "1.5");
    }

    #[test]
    fn ordering() {
        let v1 = ProtocolVersion::new(1, 0);
        let v2 = ProtocolVersion::new(1, 1);
        let v3 = ProtocolVersion::new(2, 0);
        assert!(v1 < v2);
        assert!(v2 < v3);
    }

    #[test]
    fn serialization_roundtrip() {
        let v = ProtocolVersion::new(1, 3);
        let json = serde_json::to_string(&v).unwrap();
        let parsed: ProtocolVersion = serde_json::from_str(&json).unwrap();
        assert_eq!(v, parsed);
    }
}
