use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SdkErrorCode {
    #[serde(rename = "MBX-SDK-001")]
    InitializationFailed,
    #[serde(rename = "MBX-SDK-002")]
    NotRunning,
    #[serde(rename = "MBX-SDK-003")]
    AlreadyRunning,
    #[serde(rename = "MBX-SDK-004")]
    InvalidConfig,
    #[serde(rename = "MBX-SDK-005")]
    PipelineFull,
    #[serde(rename = "MBX-SDK-006")]
    ShutdownTimeout,
    #[serde(rename = "MBX-SDK-007")]
    InvalidStateTransition,
    #[serde(rename = "MBX-SDK-008")]
    SessionNotAuthenticated,
    #[serde(rename = "MBX-SDK-009")]
    EventTooLarge,
    #[serde(rename = "MBX-SDK-010")]
    InvalidEventPayload,
    #[serde(rename = "MBX-SDK-011")]
    ManualTickRequired,
    #[serde(rename = "MBX-SDK-012")]
    ThreadedModeRequired,
    #[serde(rename = "MBX-SDK-013")]
    InternalError,
}

impl SdkErrorCode {
    pub const fn code_str(&self) -> &'static str {
        match self {
            Self::InitializationFailed => "MBX-SDK-001",
            Self::NotRunning => "MBX-SDK-002",
            Self::AlreadyRunning => "MBX-SDK-003",
            Self::InvalidConfig => "MBX-SDK-004",
            Self::PipelineFull => "MBX-SDK-005",
            Self::ShutdownTimeout => "MBX-SDK-006",
            Self::InvalidStateTransition => "MBX-SDK-007",
            Self::SessionNotAuthenticated => "MBX-SDK-008",
            Self::EventTooLarge => "MBX-SDK-009",
            Self::InvalidEventPayload => "MBX-SDK-010",
            Self::ManualTickRequired => "MBX-SDK-011",
            Self::ThreadedModeRequired => "MBX-SDK-012",
            Self::InternalError => "MBX-SDK-013",
        }
    }

    pub const fn description(&self) -> &'static str {
        match self {
            Self::InitializationFailed => "SDK initialization failed",
            Self::NotRunning => "SDK is not running",
            Self::AlreadyRunning => "SDK is already running",
            Self::InvalidConfig => "invalid configuration",
            Self::PipelineFull => "pipeline submission queue is full",
            Self::ShutdownTimeout => "shutdown timed out",
            Self::InvalidStateTransition => "invalid state transition",
            Self::SessionNotAuthenticated => "session is not authenticated",
            Self::EventTooLarge => "event payload exceeds maximum size",
            Self::InvalidEventPayload => "invalid event payload",
            Self::ManualTickRequired => "SDK is in manual mode; tick() must be called",
            Self::ThreadedModeRequired => "SDK is in threaded mode; tick() is not available",
            Self::InternalError => "internal SDK error",
        }
    }
}

impl std::fmt::Display for SdkErrorCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.code_str())
    }
}

#[derive(Debug, Clone)]
pub enum SdkError {
    InitializationFailed {
        code: SdkErrorCode,
        message: String,
    },
    NotRunning {
        code: SdkErrorCode,
    },
    AlreadyRunning {
        code: SdkErrorCode,
    },
    InvalidConfig {
        code: SdkErrorCode,
        message: String,
    },
    PipelineFull {
        code: SdkErrorCode,
        capacity: usize,
    },
    SessionError {
        code: musterbox_session::SessionErrorCode,
        message: String,
    },
    ProtocolError {
        code: musterbox_protocol::ProtocolErrorCode,
        message: String,
    },
    ShutdownTimeout {
        code: SdkErrorCode,
    },
    Internal {
        code: SdkErrorCode,
        message: String,
    },
    SessionNotAuthenticated {
        code: SdkErrorCode,
    },
    EventTooLarge {
        code: SdkErrorCode,
        max_bytes: usize,
    },
    ManualTickRequired {
        code: SdkErrorCode,
    },
    InvalidEventPayload {
        code: SdkErrorCode,
        message: String,
    },
}

impl SdkError {
    pub fn code_str(&self) -> &'static str {
        match self {
            Self::InitializationFailed { code, .. }
            | Self::NotRunning { code }
            | Self::AlreadyRunning { code }
            | Self::InvalidConfig { code, .. }
            | Self::PipelineFull { code, .. }
            | Self::ShutdownTimeout { code }
            | Self::SessionNotAuthenticated { code }
            | Self::EventTooLarge { code, .. }
            | Self::ManualTickRequired { code }
            | Self::InvalidEventPayload { code, .. }
            | Self::Internal { code, .. } => code.code_str(),
            Self::SessionError { code, .. } => code.code_str(),
            Self::ProtocolError { code, .. } => code.code_str(),
        }
    }
}

impl std::fmt::Display for SdkError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InitializationFailed { message, .. }
            | Self::InvalidConfig { message, .. }
            | Self::InvalidEventPayload { message, .. }
            | Self::SessionError { message, .. }
            | Self::ProtocolError { message, .. } => {
                write!(f, "{}: {message}", self.code_str())
            }
            Self::NotRunning { .. } => write!(f, "{}: SDK not running", self.code_str()),
            Self::AlreadyRunning { .. } => write!(f, "{}: SDK already running", self.code_str()),
            Self::PipelineFull { capacity, .. } => {
                write!(
                    f,
                    "{}: pipeline full (capacity: {capacity})",
                    self.code_str()
                )
            }
            Self::ShutdownTimeout { .. } => write!(f, "{}: shutdown timed out", self.code_str()),
            Self::SessionNotAuthenticated { .. } => {
                write!(f, "{}: session not authenticated", self.code_str())
            }
            Self::EventTooLarge { max_bytes, .. } => {
                write!(f, "{}: event exceeds {max_bytes} bytes", self.code_str())
            }
            Self::ManualTickRequired { .. } => {
                write!(f, "{}: manual tick required", self.code_str())
            }
            Self::Internal { message, .. } => write!(f, "{}: {message}", self.code_str()),
        }
    }
}

impl std::error::Error for SdkError {}
