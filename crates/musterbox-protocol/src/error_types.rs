//! Protocol error types — categories, codes, severity, and retry directives.

use serde::{Deserialize, Serialize};
use std::fmt;

/// Error categories for protocol errors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ErrorCategory {
    Configuration,
    Validation,
    Authentication,
    Authorization,
    Session,
    Protocol,
    Compatibility,
    RateLimit,
    Timeout,
    Network,
    Storage,
    Queue,
    Payload,
    Unsupported,
    Conflict,
    Unavailable,
    Internal,
}

impl fmt::Display for ErrorCategory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Configuration => write!(f, "configuration"),
            Self::Validation => write!(f, "validation"),
            Self::Authentication => write!(f, "authentication"),
            Self::Authorization => write!(f, "authorization"),
            Self::Session => write!(f, "session"),
            Self::Protocol => write!(f, "protocol"),
            Self::Compatibility => write!(f, "compatibility"),
            Self::RateLimit => write!(f, "rate-limit"),
            Self::Timeout => write!(f, "timeout"),
            Self::Network => write!(f, "network"),
            Self::Storage => write!(f, "storage"),
            Self::Queue => write!(f, "queue"),
            Self::Payload => write!(f, "payload"),
            Self::Unsupported => write!(f, "unsupported"),
            Self::Conflict => write!(f, "conflict"),
            Self::Unavailable => write!(f, "unavailable"),
            Self::Internal => write!(f, "internal"),
        }
    }
}

/// Error severity levels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ErrorSeverity {
    Info,
    Warning,
    Error,
    Critical,
}

impl fmt::Display for ErrorSeverity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Info => write!(f, "info"),
            Self::Warning => write!(f, "warning"),
            Self::Error => write!(f, "error"),
            Self::Critical => write!(f, "critical"),
        }
    }
}

/// Retry directive for protocol errors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RetryDirective {
    DoNotRetry,
    RetryImmediately,
    RetryAfterMs(u64),
    RetryWithNewSession,
    RetryAfterReconfiguration,
}

/// Stable protocol error codes (MBX-PROTOCOL-NNN).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[allow(clippy::enum_variant_names)]
pub enum ProtocolErrorCode {
    #[serde(rename = "MBX-PROTOCOL-001")]
    UnsupportedProtocolVersion,
    #[serde(rename = "MBX-PROTOCOL-002")]
    InvalidMessageCategory,
    #[serde(rename = "MBX-PROTOCOL-003")]
    MissingRequiredMetadata,
    #[serde(rename = "MBX-PROTOCOL-004")]
    InvalidIdentifier,
    #[serde(rename = "MBX-PROTOCOL-005")]
    InvalidTimestamp,
    #[serde(rename = "MBX-PROTOCOL-006")]
    InvalidSequenceNumber,
    #[serde(rename = "MBX-PROTOCOL-007")]
    InvalidCorrelationChain,
    #[serde(rename = "MBX-PROTOCOL-008")]
    PayloadTooLarge,
    #[serde(rename = "MBX-PROTOCOL-009")]
    PayloadNestingTooDeep,
    #[serde(rename = "MBX-PROTOCOL-010")]
    UnsupportedMessageKind,
    #[serde(rename = "MBX-PROTOCOL-011")]
    DuplicateMessageIdentifier,
    #[serde(rename = "MBX-PROTOCOL-012")]
    InvalidBatch,
    #[serde(rename = "MBX-PROTOCOL-013")]
    ExpiredCommand,
    #[serde(rename = "MBX-PROTOCOL-014")]
    InvalidIdempotencyKey,
    #[serde(rename = "MBX-PROTOCOL-015")]
    InvalidExtensionNamespace,
    #[serde(rename = "MBX-PROTOCOL-016")]
    ForbiddenReservedNamespace,
    #[serde(rename = "MBX-PROTOCOL-017")]
    NonFiniteNumericValue,
    #[serde(rename = "MBX-PROTOCOL-018")]
    InvalidAcknowledgement,
    #[serde(rename = "MBX-PROTOCOL-019")]
    IncompatibleCapabilities,
    #[serde(rename = "MBX-PROTOCOL-020")]
    MalformedSerializedMessage,
    #[serde(rename = "MBX-PROTOCOL-021")]
    UnknownRequiredField,
    #[serde(rename = "MBX-PROTOCOL-022")]
    InvalidResponseOutcome,
    #[serde(rename = "MBX-PROTOCOL-023")]
    InconsistentEnvelopeMetadata,
    #[serde(rename = "MBX-PROTOCOL-024")]
    UnsafeProtocolDetail,
    #[serde(rename = "MBX-PROTOCOL-025")]
    CanonicalizationFailure,
}

impl ProtocolErrorCode {
    /// Return the stable code string.
    #[must_use]
    pub const fn code_str(&self) -> &'static str {
        match self {
            Self::UnsupportedProtocolVersion => "MBX-PROTOCOL-001",
            Self::InvalidMessageCategory => "MBX-PROTOCOL-002",
            Self::MissingRequiredMetadata => "MBX-PROTOCOL-003",
            Self::InvalidIdentifier => "MBX-PROTOCOL-004",
            Self::InvalidTimestamp => "MBX-PROTOCOL-005",
            Self::InvalidSequenceNumber => "MBX-PROTOCOL-006",
            Self::InvalidCorrelationChain => "MBX-PROTOCOL-007",
            Self::PayloadTooLarge => "MBX-PROTOCOL-008",
            Self::PayloadNestingTooDeep => "MBX-PROTOCOL-009",
            Self::UnsupportedMessageKind => "MBX-PROTOCOL-010",
            Self::DuplicateMessageIdentifier => "MBX-PROTOCOL-011",
            Self::InvalidBatch => "MBX-PROTOCOL-012",
            Self::ExpiredCommand => "MBX-PROTOCOL-013",
            Self::InvalidIdempotencyKey => "MBX-PROTOCOL-014",
            Self::InvalidExtensionNamespace => "MBX-PROTOCOL-015",
            Self::ForbiddenReservedNamespace => "MBX-PROTOCOL-016",
            Self::NonFiniteNumericValue => "MBX-PROTOCOL-017",
            Self::InvalidAcknowledgement => "MBX-PROTOCOL-018",
            Self::IncompatibleCapabilities => "MBX-PROTOCOL-019",
            Self::MalformedSerializedMessage => "MBX-PROTOCOL-020",
            Self::UnknownRequiredField => "MBX-PROTOCOL-021",
            Self::InvalidResponseOutcome => "MBX-PROTOCOL-022",
            Self::InconsistentEnvelopeMetadata => "MBX-PROTOCOL-023",
            Self::UnsafeProtocolDetail => "MBX-PROTOCOL-024",
            Self::CanonicalizationFailure => "MBX-PROTOCOL-025",
        }
    }

    /// Human-readable description.
    #[must_use]
    pub const fn description(&self) -> &'static str {
        match self {
            Self::UnsupportedProtocolVersion => "unsupported protocol version",
            Self::InvalidMessageCategory => "invalid message category",
            Self::MissingRequiredMetadata => "missing required metadata",
            Self::InvalidIdentifier => "invalid identifier",
            Self::InvalidTimestamp => "invalid timestamp",
            Self::InvalidSequenceNumber => "invalid sequence number",
            Self::InvalidCorrelationChain => "invalid correlation chain",
            Self::PayloadTooLarge => "payload too large",
            Self::PayloadNestingTooDeep => "payload nesting too deep",
            Self::UnsupportedMessageKind => "unsupported message kind",
            Self::DuplicateMessageIdentifier => "duplicate message identifier",
            Self::InvalidBatch => "invalid batch",
            Self::ExpiredCommand => "expired command",
            Self::InvalidIdempotencyKey => "invalid idempotency key",
            Self::InvalidExtensionNamespace => "invalid extension namespace",
            Self::ForbiddenReservedNamespace => "forbidden reserved namespace",
            Self::NonFiniteNumericValue => "non-finite numeric value",
            Self::InvalidAcknowledgement => "invalid acknowledgement",
            Self::IncompatibleCapabilities => "incompatible capabilities",
            Self::MalformedSerializedMessage => "malformed serialized message",
            Self::UnknownRequiredField => "unknown required field",
            Self::InvalidResponseOutcome => "invalid response outcome",
            Self::InconsistentEnvelopeMetadata => "inconsistent envelope metadata",
            Self::UnsafeProtocolDetail => "unsafe protocol detail",
            Self::CanonicalizationFailure => "canonicalization failure",
        }
    }

    /// Default retry directive for this error code.
    #[must_use]
    pub const fn default_retry(&self) -> RetryDirective {
        match self {
            Self::UnsupportedProtocolVersion
            | Self::InvalidMessageCategory
            | Self::InvalidIdentifier
            | Self::InvalidTimestamp
            | Self::InvalidSequenceNumber
            | Self::InvalidCorrelationChain
            | Self::PayloadTooLarge
            | Self::PayloadNestingTooDeep
            | Self::UnsupportedMessageKind
            | Self::ExpiredCommand
            | Self::InvalidIdempotencyKey
            | Self::ForbiddenReservedNamespace
            | Self::NonFiniteNumericValue
            | Self::UnknownRequiredField
            | Self::InvalidResponseOutcome
            | Self::UnsafeProtocolDetail => RetryDirective::DoNotRetry,

            Self::DuplicateMessageIdentifier => RetryDirective::DoNotRetry,
            Self::InvalidBatch => RetryDirective::DoNotRetry,
            Self::MissingRequiredMetadata => RetryDirective::DoNotRetry,
            Self::InvalidExtensionNamespace => RetryDirective::DoNotRetry,

            Self::InvalidAcknowledgement => RetryDirective::RetryWithNewSession,
            Self::IncompatibleCapabilities => RetryDirective::RetryAfterReconfiguration,
            Self::MalformedSerializedMessage => RetryDirective::DoNotRetry,
            Self::InconsistentEnvelopeMetadata => RetryDirective::DoNotRetry,
            Self::CanonicalizationFailure => RetryDirective::DoNotRetry,
        }
    }

    /// Error severity for this code.
    #[must_use]
    pub const fn severity(&self) -> ErrorSeverity {
        match self {
            Self::IncompatibleCapabilities | Self::UnsupportedProtocolVersion => {
                ErrorSeverity::Critical
            }
            Self::ForbiddenReservedNamespace
            | Self::UnsafeProtocolDetail
            | Self::MalformedSerializedMessage => ErrorSeverity::Error,
            Self::DuplicateMessageIdentifier
            | Self::ExpiredCommand
            | Self::InconsistentEnvelopeMetadata => ErrorSeverity::Warning,
            _ => ErrorSeverity::Error,
        }
    }
}

impl fmt::Display for ProtocolErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.code_str())
    }
}

/// Safe diagnostic details that can be logged without leaking secrets.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SafeDetails {
    entries: Vec<String>,
}

impl SafeDetails {
    /// Create empty safe details.
    #[must_use]
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    /// Add a safe detail entry.
    pub fn push(&mut self, detail: impl Into<String>) {
        self.entries.push(detail.into());
    }

    /// Get all entries.
    #[must_use]
    pub fn entries(&self) -> &[String] {
        &self.entries
    }

    /// Returns true if empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_error_codes_have_prefix() {
        let codes = [
            ProtocolErrorCode::UnsupportedProtocolVersion,
            ProtocolErrorCode::InvalidMessageCategory,
            ProtocolErrorCode::MissingRequiredMetadata,
            ProtocolErrorCode::InvalidIdentifier,
            ProtocolErrorCode::InvalidTimestamp,
            ProtocolErrorCode::InvalidSequenceNumber,
            ProtocolErrorCode::InvalidCorrelationChain,
            ProtocolErrorCode::PayloadTooLarge,
            ProtocolErrorCode::PayloadNestingTooDeep,
            ProtocolErrorCode::UnsupportedMessageKind,
            ProtocolErrorCode::DuplicateMessageIdentifier,
            ProtocolErrorCode::InvalidBatch,
            ProtocolErrorCode::ExpiredCommand,
            ProtocolErrorCode::InvalidIdempotencyKey,
            ProtocolErrorCode::InvalidExtensionNamespace,
            ProtocolErrorCode::ForbiddenReservedNamespace,
            ProtocolErrorCode::NonFiniteNumericValue,
            ProtocolErrorCode::InvalidAcknowledgement,
            ProtocolErrorCode::IncompatibleCapabilities,
            ProtocolErrorCode::MalformedSerializedMessage,
            ProtocolErrorCode::UnknownRequiredField,
            ProtocolErrorCode::InvalidResponseOutcome,
            ProtocolErrorCode::InconsistentEnvelopeMetadata,
            ProtocolErrorCode::UnsafeProtocolDetail,
            ProtocolErrorCode::CanonicalizationFailure,
        ];
        for code in &codes {
            assert!(code.code_str().starts_with("MBX-PROTOCOL-"));
            assert!(!code.description().is_empty());
        }
    }

    #[test]
    fn error_codes_are_unique() {
        use std::collections::HashSet;
        let codes = [
            ProtocolErrorCode::UnsupportedProtocolVersion,
            ProtocolErrorCode::InvalidMessageCategory,
            ProtocolErrorCode::MissingRequiredMetadata,
            ProtocolErrorCode::InvalidIdentifier,
            ProtocolErrorCode::InvalidTimestamp,
            ProtocolErrorCode::InvalidSequenceNumber,
            ProtocolErrorCode::InvalidCorrelationChain,
            ProtocolErrorCode::PayloadTooLarge,
            ProtocolErrorCode::PayloadNestingTooDeep,
            ProtocolErrorCode::UnsupportedMessageKind,
            ProtocolErrorCode::DuplicateMessageIdentifier,
            ProtocolErrorCode::InvalidBatch,
            ProtocolErrorCode::ExpiredCommand,
            ProtocolErrorCode::InvalidIdempotencyKey,
            ProtocolErrorCode::InvalidExtensionNamespace,
            ProtocolErrorCode::ForbiddenReservedNamespace,
            ProtocolErrorCode::NonFiniteNumericValue,
            ProtocolErrorCode::InvalidAcknowledgement,
            ProtocolErrorCode::IncompatibleCapabilities,
            ProtocolErrorCode::MalformedSerializedMessage,
            ProtocolErrorCode::UnknownRequiredField,
            ProtocolErrorCode::InvalidResponseOutcome,
            ProtocolErrorCode::InconsistentEnvelopeMetadata,
            ProtocolErrorCode::UnsafeProtocolDetail,
            ProtocolErrorCode::CanonicalizationFailure,
        ];
        let strs: Vec<&str> = codes.iter().map(|c| c.code_str()).collect();
        let unique: HashSet<&str> = strs.iter().copied().collect();
        assert_eq!(strs.len(), unique.len());
    }

    #[test]
    fn all_codes_have_retry_directives() {
        let codes = [
            ProtocolErrorCode::UnsupportedProtocolVersion,
            ProtocolErrorCode::InvalidMessageCategory,
            ProtocolErrorCode::MissingRequiredMetadata,
            ProtocolErrorCode::InvalidIdentifier,
            ProtocolErrorCode::InvalidTimestamp,
            ProtocolErrorCode::InvalidSequenceNumber,
            ProtocolErrorCode::InvalidCorrelationChain,
            ProtocolErrorCode::PayloadTooLarge,
            ProtocolErrorCode::PayloadNestingTooDeep,
            ProtocolErrorCode::UnsupportedMessageKind,
            ProtocolErrorCode::DuplicateMessageIdentifier,
            ProtocolErrorCode::InvalidBatch,
            ProtocolErrorCode::ExpiredCommand,
            ProtocolErrorCode::InvalidIdempotencyKey,
            ProtocolErrorCode::InvalidExtensionNamespace,
            ProtocolErrorCode::ForbiddenReservedNamespace,
            ProtocolErrorCode::NonFiniteNumericValue,
            ProtocolErrorCode::InvalidAcknowledgement,
            ProtocolErrorCode::IncompatibleCapabilities,
            ProtocolErrorCode::MalformedSerializedMessage,
            ProtocolErrorCode::UnknownRequiredField,
            ProtocolErrorCode::InvalidResponseOutcome,
            ProtocolErrorCode::InconsistentEnvelopeMetadata,
            ProtocolErrorCode::UnsafeProtocolDetail,
            ProtocolErrorCode::CanonicalizationFailure,
        ];
        // Just verify they all return something
        for code in &codes {
            let _ = code.default_retry();
            let _ = code.severity();
        }
    }
}
