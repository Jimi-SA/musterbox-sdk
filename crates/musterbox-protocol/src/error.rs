//! Protocol error envelope.

use serde::{Deserialize, Serialize};

use crate::error_types::{
    ErrorCategory, ErrorSeverity, ProtocolErrorCode, RetryDirective, SafeDetails,
};
use crate::id::*;

/// A protocol error with stable codes and safe diagnostic details.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProtocolError {
    /// Stable error code.
    pub code: ProtocolErrorCode,
    /// Error category.
    pub category: ErrorCategory,
    /// Human-readable message.
    pub message: String,
    /// Whether the operation is retryable.
    pub retryable: bool,
    /// Retry directive.
    pub retry_directive: RetryDirective,
    /// Error severity.
    pub severity: ErrorSeverity,
    /// Optional field path related to the error.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// Correlation ID from the original message.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub correlation_id: Option<CorrelationId>,
    /// Causation ID from the original message.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub causation_id: Option<CausationId>,
    /// Safe diagnostic details (no secrets).
    #[serde(default, skip_serializing_if = "SafeDetails::is_empty")]
    pub safe_details: SafeDetails,
}

impl ProtocolError {
    /// Create a new protocol error.
    #[must_use]
    pub fn new(code: ProtocolErrorCode, message: impl Into<String>) -> Self {
        let retry_directive = code.default_retry();
        Self {
            code,
            category: Self::category_for_code(code),
            message: message.into(),
            retryable: !matches!(retry_directive, RetryDirective::DoNotRetry),
            retry_directive,
            severity: code.severity(),
            path: None,
            correlation_id: None,
            causation_id: None,
            safe_details: SafeDetails::new(),
        }
    }

    /// Create with a specific category.
    #[must_use]
    pub fn with_category(
        code: ProtocolErrorCode,
        category: ErrorCategory,
        message: impl Into<String>,
    ) -> Self {
        let retry_directive = code.default_retry();
        Self {
            code,
            category,
            message: message.into(),
            retryable: !matches!(retry_directive, RetryDirective::DoNotRetry),
            retry_directive,
            severity: code.severity(),
            path: None,
            correlation_id: None,
            causation_id: None,
            safe_details: SafeDetails::new(),
        }
    }

    /// Set the field path.
    #[must_use]
    pub fn with_path(mut self, path: impl Into<String>) -> Self {
        self.path = Some(path.into());
        self
    }

    /// Set correlation ID.
    #[must_use]
    pub fn with_correlation(mut self, id: CorrelationId) -> Self {
        self.correlation_id = Some(id);
        self
    }

    /// Set causation ID.
    #[must_use]
    pub fn with_causation(mut self, id: CausationId) -> Self {
        self.causation_id = Some(id);
        self
    }

    /// Add a safe detail.
    #[must_use]
    pub fn with_detail(mut self, detail: impl Into<String>) -> Self {
        self.safe_details.push(detail);
        self
    }

    /// Map a protocol error code to its default category.
    fn category_for_code(code: ProtocolErrorCode) -> ErrorCategory {
        match code {
            ProtocolErrorCode::UnsupportedProtocolVersion
            | ProtocolErrorCode::IncompatibleCapabilities => ErrorCategory::Compatibility,
            ProtocolErrorCode::InvalidMessageCategory
            | ProtocolErrorCode::MissingRequiredMetadata
            | ProtocolErrorCode::InvalidCorrelationChain
            | ProtocolErrorCode::MalformedSerializedMessage
            | ProtocolErrorCode::UnknownRequiredField
            | ProtocolErrorCode::InvalidResponseOutcome
            | ProtocolErrorCode::InconsistentEnvelopeMetadata => ErrorCategory::Protocol,
            ProtocolErrorCode::InvalidIdentifier
            | ProtocolErrorCode::InvalidTimestamp
            | ProtocolErrorCode::InvalidSequenceNumber
            | ProtocolErrorCode::NonFiniteNumericValue => ErrorCategory::Validation,
            ProtocolErrorCode::PayloadTooLarge | ProtocolErrorCode::PayloadNestingTooDeep => {
                ErrorCategory::Payload
            }
            ProtocolErrorCode::UnsupportedMessageKind => ErrorCategory::Unsupported,
            ProtocolErrorCode::DuplicateMessageIdentifier => ErrorCategory::Conflict,
            ProtocolErrorCode::InvalidBatch => ErrorCategory::Validation,
            ProtocolErrorCode::ExpiredCommand => ErrorCategory::Protocol,
            ProtocolErrorCode::InvalidIdempotencyKey => ErrorCategory::Protocol,
            ProtocolErrorCode::InvalidExtensionNamespace
            | ProtocolErrorCode::ForbiddenReservedNamespace => ErrorCategory::Protocol,
            ProtocolErrorCode::InvalidAcknowledgement => ErrorCategory::Protocol,
            ProtocolErrorCode::UnsafeProtocolDetail => ErrorCategory::Protocol,
            ProtocolErrorCode::CanonicalizationFailure => ErrorCategory::Internal,
        }
    }
}

impl std::fmt::Display for ProtocolError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "[{}] {} ({})",
            self.code.code_str(),
            self.message,
            self.category
        )
    }
}

impl std::error::Error for ProtocolError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_creation() {
        let err = ProtocolError::new(ProtocolErrorCode::InvalidIdentifier, "bad identifier");
        assert_eq!(err.code.code_str(), "MBX-PROTOCOL-004");
        assert_eq!(err.message, "bad identifier");
        assert!(!err.retryable);
    }

    #[test]
    fn error_with_details() {
        let corr = CorrelationId::new("corr-1").unwrap();
        let err = ProtocolError::new(ProtocolErrorCode::PayloadTooLarge, "too big")
            .with_path("payload.size")
            .with_correlation(corr)
            .with_detail("size: 100000")
            .with_detail("limit: 65536");
        assert_eq!(err.path.as_deref(), Some("payload.size"));
        assert!(err.correlation_id.is_some());
        assert_eq!(err.safe_details.entries().len(), 2);
    }

    #[test]
    fn error_display() {
        let err = ProtocolError::new(ProtocolErrorCode::ExpiredCommand, "cmd expired");
        let s = format!("{err}");
        assert!(s.contains("MBX-PROTOCOL-013"));
        assert!(s.contains("cmd expired"));
    }

    #[test]
    fn error_is_retryable() {
        let err = ProtocolError::new(ProtocolErrorCode::IncompatibleCapabilities, "nope");
        assert!(err.retryable);
        assert!(matches!(
            err.retry_directive,
            RetryDirective::RetryAfterReconfiguration
        ));
    }

    #[test]
    fn serialization_roundtrip() {
        let err = ProtocolError::new(ProtocolErrorCode::InvalidTimestamp, "bad ts");
        let json = serde_json::to_string(&err).unwrap();
        let parsed: ProtocolError = serde_json::from_str(&json).unwrap();
        assert_eq!(err.code, parsed.code);
        assert_eq!(err.message, parsed.message);
    }
}
