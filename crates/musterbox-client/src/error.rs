use std::fmt;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PipelineErrorCode {
    #[serde(rename = "MBX-PIPELINE-001")]
    InvalidEventPayload,
    #[serde(rename = "MBX-PIPELINE-002")]
    SequenceOverflow,
    #[serde(rename = "MBX-PIPELINE-003")]
    EventIdGenerationFailed,
    #[serde(rename = "MBX-PIPELINE-004")]
    StorageAppendFailed,
    #[serde(rename = "MBX-PIPELINE-005")]
    BatchFormationFailed,
    #[serde(rename = "MBX-PIPELINE-006")]
    SendFailed,
    #[serde(rename = "MBX-PIPELINE-007")]
    SubmissionQueueFull,
    #[serde(rename = "MBX-PIPELINE-008")]
    AcknowledgementTimeout,
    #[serde(rename = "MBX-PIPELINE-009")]
    ExplicitRejection,
    #[serde(rename = "MBX-PIPELINE-010")]
    RetryExhausted,
    #[serde(rename = "MBX-PIPELINE-011")]
    DeadLetterTransition,
    #[serde(rename = "MBX-PIPELINE-012")]
    RecoveryFailed,
    #[serde(rename = "MBX-PIPELINE-013")]
    ShutdownWithPendingEvents,
    #[serde(rename = "MBX-PIPELINE-014")]
    DuplicateEventDetected,
    #[serde(rename = "MBX-PIPELINE-015")]
    PipelineNotRunning,
}

impl PipelineErrorCode {
    pub const fn code_str(&self) -> &'static str {
        match self {
            Self::InvalidEventPayload => "MBX-PIPELINE-001",
            Self::SequenceOverflow => "MBX-PIPELINE-002",
            Self::EventIdGenerationFailed => "MBX-PIPELINE-003",
            Self::StorageAppendFailed => "MBX-PIPELINE-004",
            Self::BatchFormationFailed => "MBX-PIPELINE-005",
            Self::SendFailed => "MBX-PIPELINE-006",
            Self::SubmissionQueueFull => "MBX-PIPELINE-007",
            Self::AcknowledgementTimeout => "MBX-PIPELINE-008",
            Self::ExplicitRejection => "MBX-PIPELINE-009",
            Self::RetryExhausted => "MBX-PIPELINE-010",
            Self::DeadLetterTransition => "MBX-PIPELINE-011",
            Self::RecoveryFailed => "MBX-PIPELINE-012",
            Self::ShutdownWithPendingEvents => "MBX-PIPELINE-013",
            Self::DuplicateEventDetected => "MBX-PIPELINE-014",
            Self::PipelineNotRunning => "MBX-PIPELINE-015",
        }
    }

    pub const fn description(&self) -> &'static str {
        match self {
            Self::InvalidEventPayload => "invalid event payload",
            Self::SequenceOverflow => "sequence number overflow",
            Self::EventIdGenerationFailed => "event ID generation failed",
            Self::StorageAppendFailed => "storage append failed",
            Self::BatchFormationFailed => "batch formation failed",
            Self::SendFailed => "send failed",
            Self::SubmissionQueueFull => "submission queue is full",
            Self::AcknowledgementTimeout => "acknowledgement timeout",
            Self::ExplicitRejection => "explicit rejection from backend",
            Self::RetryExhausted => "retry budget exhausted",
            Self::DeadLetterTransition => "dead letter transition",
            Self::RecoveryFailed => "recovery failed",
            Self::ShutdownWithPendingEvents => "shutdown with pending events",
            Self::DuplicateEventDetected => "duplicate event detected",
            Self::PipelineNotRunning => "pipeline is not running",
        }
    }
}

impl fmt::Display for PipelineErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.code_str())
    }
}

#[derive(Debug, Clone)]
pub struct PipelineError {
    pub code: PipelineErrorCode,
    pub message: String,
}

impl PipelineError {
    pub fn new(code: PipelineErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

impl fmt::Display for PipelineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for PipelineError {}
