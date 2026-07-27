//! # musterbox-protocol
//!
//! The protocol crate of the `MusterBox` cross-engine SDK.
//!
//! ## Responsibility
//!
//! This crate defines:
//!
//! - Versioned request and response envelopes
//! - Event envelopes
//! - Protocol negotiation types
//! - Serialization contracts
//! - Stable error payloads
//!
//! ## Critical rule
//!
//! Backend DTOs must **never** be imported directly.
//! Protocol models are independently designed and versioned.
//! See `docs/architecture/PROTOCOL_INDEPENDENCE_RULES.md`.

use serde::{Deserialize, Serialize};

/// Protocol version identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ProtocolVersion {
    pub major: u16,
    pub minor: u16,
    pub patch: u16,
}

impl ProtocolVersion {
    /// Current protocol version.
    pub const CURRENT: Self = Self {
        major: 1,
        minor: 0,
        patch: 0,
    };

    /// Create a new protocol version.
    #[must_use]
    pub const fn new(major: u16, minor: u16, patch: u16) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }
}

/// Schema version for payload validation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SchemaVersion(pub u32);

impl SchemaVersion {
    /// Initial schema version.
    pub const INITIAL: Self = Self(1);
}

/// Metadata for protocol envelopes.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnvelopeMeta {
    /// Protocol version used to encode this envelope.
    pub protocol_version: ProtocolVersion,
    /// Schema version for payload validation.
    pub schema_version: SchemaVersion,
    /// Unique message identifier for correlation.
    pub message_id: String,
    /// Timestamp (milliseconds since epoch).
    pub timestamp_ms: u64,
}

/// Error severity levels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ErrorSeverity {
    /// Informational — no action required.
    Info,
    /// Warning — degraded operation possible.
    Warning,
    /// Error — operation failed but SDK can continue.
    Error,
    /// Critical — SDK must shut down.
    Critical,
}

/// Stable error payload returned to engines.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ErrorPayload {
    /// Machine-readable error code.
    pub code: String,
    /// Human-readable description.
    pub message: String,
    /// Error severity.
    pub severity: ErrorSeverity,
    /// Whether the operation is retryable.
    pub retryable: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protocol_version_current_is_set() {
        let v = ProtocolVersion::CURRENT;
        assert_eq!(v.major, 1);
    }

    #[test]
    fn schema_version_initial() {
        let sv = SchemaVersion::INITIAL;
        assert_eq!(sv.0, 1);
    }

    #[test]
    #[allow(clippy::panic)]
    fn error_payload_serializes() {
        let ep = ErrorPayload {
            code: "TEST_ERROR".into(),
            message: "test".into(),
            severity: ErrorSeverity::Error,
            retryable: false,
        };
        let Ok(json) = serde_json::to_string(&ep) else {
            panic!("serialization should succeed");
        };
        assert!(json.contains("TEST_ERROR"));
    }
}
