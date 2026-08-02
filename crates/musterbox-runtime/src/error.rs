//! Stable runtime error codes (MBX-RUNTIME-NNN).

use serde::{Deserialize, Serialize};
use std::fmt;

/// Stable runtime error codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[allow(clippy::enum_variant_names)]
pub enum RuntimeErrorCode {
    #[serde(rename = "MBX-RUNTIME-001")]
    InvalidLifecycleTransition,
    #[serde(rename = "MBX-RUNTIME-002")]
    RuntimeAlreadyStarted,
    #[serde(rename = "MBX-RUNTIME-003")]
    RuntimeNotRunning,
    #[serde(rename = "MBX-RUNTIME-004")]
    RuntimeStopping,
    #[serde(rename = "MBX-RUNTIME-005")]
    RuntimeStopped,
    #[serde(rename = "MBX-RUNTIME-006")]
    RuntimeFailed,
    #[serde(rename = "MBX-RUNTIME-007")]
    CommandQueueFull,
    #[serde(rename = "MBX-RUNTIME-008")]
    EventQueueFull,
    #[serde(rename = "MBX-RUNTIME-009")]
    InvalidRuntimeConfiguration,
    #[serde(rename = "MBX-RUNTIME-010")]
    WorkerStartFailure,
    #[serde(rename = "MBX-RUNTIME-011")]
    CriticalWorkerFailure,
    #[serde(rename = "MBX-RUNTIME-012")]
    WorkerRestartExhausted,
    #[serde(rename = "MBX-RUNTIME-013")]
    ShutdownTimeout,
    #[serde(rename = "MBX-RUNTIME-014")]
    CancellationRequested,
    #[serde(rename = "MBX-RUNTIME-015")]
    CommandRejected,
    #[serde(rename = "MBX-RUNTIME-016")]
    InvalidMessageCategory,
    #[serde(rename = "MBX-RUNTIME-017")]
    EventDeliveryFailure,
    #[serde(rename = "MBX-RUNTIME-018")]
    PanicContained,
    #[serde(rename = "MBX-RUNTIME-019")]
    ManualTickBudgetExhausted,
    #[serde(rename = "MBX-RUNTIME-020")]
    RuntimeInvariantViolation,
}

impl RuntimeErrorCode {
    #[must_use]
    pub const fn code_str(&self) -> &'static str {
        match self {
            Self::InvalidLifecycleTransition => "MBX-RUNTIME-001",
            Self::RuntimeAlreadyStarted => "MBX-RUNTIME-002",
            Self::RuntimeNotRunning => "MBX-RUNTIME-003",
            Self::RuntimeStopping => "MBX-RUNTIME-004",
            Self::RuntimeStopped => "MBX-RUNTIME-005",
            Self::RuntimeFailed => "MBX-RUNTIME-006",
            Self::CommandQueueFull => "MBX-RUNTIME-007",
            Self::EventQueueFull => "MBX-RUNTIME-008",
            Self::InvalidRuntimeConfiguration => "MBX-RUNTIME-009",
            Self::WorkerStartFailure => "MBX-RUNTIME-010",
            Self::CriticalWorkerFailure => "MBX-RUNTIME-011",
            Self::WorkerRestartExhausted => "MBX-RUNTIME-012",
            Self::ShutdownTimeout => "MBX-RUNTIME-013",
            Self::CancellationRequested => "MBX-RUNTIME-014",
            Self::CommandRejected => "MBX-RUNTIME-015",
            Self::InvalidMessageCategory => "MBX-RUNTIME-016",
            Self::EventDeliveryFailure => "MBX-RUNTIME-017",
            Self::PanicContained => "MBX-RUNTIME-018",
            Self::ManualTickBudgetExhausted => "MBX-RUNTIME-019",
            Self::RuntimeInvariantViolation => "MBX-RUNTIME-020",
        }
    }

    #[must_use]
    pub const fn description(&self) -> &'static str {
        match self {
            Self::InvalidLifecycleTransition => "invalid lifecycle transition",
            Self::RuntimeAlreadyStarted => "runtime already started",
            Self::RuntimeNotRunning => "runtime not running",
            Self::RuntimeStopping => "runtime is stopping",
            Self::RuntimeStopped => "runtime is stopped",
            Self::RuntimeFailed => "runtime has failed",
            Self::CommandQueueFull => "command queue full",
            Self::EventQueueFull => "event queue full",
            Self::InvalidRuntimeConfiguration => "invalid runtime configuration",
            Self::WorkerStartFailure => "worker start failure",
            Self::CriticalWorkerFailure => "critical worker failure",
            Self::WorkerRestartExhausted => "worker restart exhausted",
            Self::ShutdownTimeout => "shutdown timeout",
            Self::CancellationRequested => "cancellation requested",
            Self::CommandRejected => "command rejected",
            Self::InvalidMessageCategory => "invalid message category",
            Self::EventDeliveryFailure => "event delivery failure",
            Self::PanicContained => "panic contained",
            Self::ManualTickBudgetExhausted => "manual tick budget exhausted",
            Self::RuntimeInvariantViolation => "runtime invariant violation",
        }
    }

    #[must_use]
    pub const fn is_retryable(&self) -> bool {
        matches!(
            self,
            Self::CommandQueueFull
                | Self::EventQueueFull
                | Self::RuntimeStopping
                | Self::RuntimeNotRunning
        )
    }

    #[must_use]
    pub const fn severity(&self) -> ErrorSeverity {
        match self {
            Self::RuntimeFailed | Self::CriticalWorkerFailure | Self::RuntimeInvariantViolation => {
                ErrorSeverity::Critical
            }
            Self::WorkerStartFailure
            | Self::WorkerRestartExhausted
            | Self::PanicContained
            | Self::EventDeliveryFailure
            | Self::ShutdownTimeout => ErrorSeverity::Error,
            Self::InvalidLifecycleTransition
            | Self::RuntimeAlreadyStarted
            | Self::RuntimeStopping
            | Self::RuntimeStopped
            | Self::CommandQueueFull
            | Self::EventQueueFull
            | Self::CommandRejected
            | Self::InvalidMessageCategory
            | Self::CancellationRequested
            | Self::ManualTickBudgetExhausted
            | Self::RuntimeNotRunning => ErrorSeverity::Warning,
            Self::InvalidRuntimeConfiguration => ErrorSeverity::Warning,
        }
    }
}

impl fmt::Display for RuntimeErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.code_str())
    }
}

/// Error severity for runtime errors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ErrorSeverity {
    Warning,
    Error,
    Critical,
}

/// A runtime error with stable code and safe details.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeError {
    pub code: RuntimeErrorCode,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub correlation_id: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub safe_details: Vec<String>,
}

impl RuntimeError {
    #[must_use]
    pub fn new(code: RuntimeErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            correlation_id: None,
            safe_details: Vec::new(),
        }
    }

    #[must_use]
    pub fn with_correlation(mut self, id: impl Into<String>) -> Self {
        self.correlation_id = Some(id.into());
        self
    }

    #[must_use]
    pub fn with_detail(mut self, detail: impl Into<String>) -> Self {
        self.safe_details.push(detail.into());
        self
    }
}

impl fmt::Display for RuntimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}] {}", self.code, self.message)
    }
}

impl std::error::Error for RuntimeError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_codes_have_prefix() {
        let codes = [
            RuntimeErrorCode::InvalidLifecycleTransition,
            RuntimeErrorCode::RuntimeAlreadyStarted,
            RuntimeErrorCode::RuntimeNotRunning,
            RuntimeErrorCode::RuntimeStopping,
            RuntimeErrorCode::RuntimeStopped,
            RuntimeErrorCode::RuntimeFailed,
            RuntimeErrorCode::CommandQueueFull,
            RuntimeErrorCode::EventQueueFull,
            RuntimeErrorCode::InvalidRuntimeConfiguration,
            RuntimeErrorCode::WorkerStartFailure,
            RuntimeErrorCode::CriticalWorkerFailure,
            RuntimeErrorCode::WorkerRestartExhausted,
            RuntimeErrorCode::ShutdownTimeout,
            RuntimeErrorCode::CancellationRequested,
            RuntimeErrorCode::CommandRejected,
            RuntimeErrorCode::InvalidMessageCategory,
            RuntimeErrorCode::EventDeliveryFailure,
            RuntimeErrorCode::PanicContained,
            RuntimeErrorCode::ManualTickBudgetExhausted,
            RuntimeErrorCode::RuntimeInvariantViolation,
        ];
        assert_eq!(codes.len(), 20);
        for code in &codes {
            assert!(code.code_str().starts_with("MBX-RUNTIME-"));
            assert!(!code.description().is_empty());
        }
    }

    #[test]
    fn error_display() {
        let err = RuntimeError::new(RuntimeErrorCode::CommandQueueFull, "queue is full");
        let s = format!("{err}");
        assert!(s.contains("MBX-RUNTIME-007"));
        assert!(s.contains("queue is full"));
    }

    #[test]
    fn error_with_details() {
        let err = RuntimeError::new(RuntimeErrorCode::RuntimeFailed, "boom")
            .with_correlation("corr-1")
            .with_detail("worker panicked")
            .with_detail("count: 3");
        assert_eq!(err.correlation_id.as_deref(), Some("corr-1"));
        assert_eq!(err.safe_details.len(), 2);
    }

    #[test]
    fn error_serialization_roundtrip() {
        let err = RuntimeError::new(RuntimeErrorCode::PanicContained, "contained");
        let json = serde_json::to_string(&err).unwrap();
        let parsed: RuntimeError = serde_json::from_str(&json).unwrap();
        assert_eq!(err.code, parsed.code);
        assert_eq!(err.message, parsed.message);
    }
}
