use std::fmt;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum WsErrorCode {
    #[serde(rename = "MBX-WS-001")]
    InvalidStateTransition,
    #[serde(rename = "MBX-WS-002")]
    ConnectionFailed,
    #[serde(rename = "MBX-WS-003")]
    TlsHandshakeFailed,
    #[serde(rename = "MBX-WS-004")]
    AuthenticationRejected,
    #[serde(rename = "MBX-WS-005")]
    AuthenticationTimeout,
    #[serde(rename = "MBX-WS-006")]
    HeartbeatTimeout,
    #[serde(rename = "MBX-WS-007")]
    ResumeTokenInvalid,
    #[serde(rename = "MBX-WS-008")]
    ResumeRejected,
    #[serde(rename = "MBX-WS-009")]
    ResumeTimeout,
    #[serde(rename = "MBX-WS-010")]
    MessageTooLarge,
    #[serde(rename = "MBX-WS-011")]
    MalformedMessage,
    #[serde(rename = "MBX-WS-012")]
    SequenceGapUnresolved,
    #[serde(rename = "MBX-WS-013")]
    ProtocolVersionIncompatible,
    #[serde(rename = "MBX-WS-014")]
    ShutdownTimeout,
    #[serde(rename = "MBX-WS-015")]
    SendQueueFull,
    #[serde(rename = "MBX-WS-016")]
    ConnectionClosedByPeer,
    #[serde(rename = "MBX-WS-017")]
    CancellationRequested,
}

impl WsErrorCode {
    pub const fn code_str(&self) -> &'static str {
        match self {
            Self::InvalidStateTransition => "MBX-WS-001",
            Self::ConnectionFailed => "MBX-WS-002",
            Self::TlsHandshakeFailed => "MBX-WS-003",
            Self::AuthenticationRejected => "MBX-WS-004",
            Self::AuthenticationTimeout => "MBX-WS-005",
            Self::HeartbeatTimeout => "MBX-WS-006",
            Self::ResumeTokenInvalid => "MBX-WS-007",
            Self::ResumeRejected => "MBX-WS-008",
            Self::ResumeTimeout => "MBX-WS-009",
            Self::MessageTooLarge => "MBX-WS-010",
            Self::MalformedMessage => "MBX-WS-011",
            Self::SequenceGapUnresolved => "MBX-WS-012",
            Self::ProtocolVersionIncompatible => "MBX-WS-013",
            Self::ShutdownTimeout => "MBX-WS-014",
            Self::SendQueueFull => "MBX-WS-015",
            Self::ConnectionClosedByPeer => "MBX-WS-016",
            Self::CancellationRequested => "MBX-WS-017",
        }
    }

    pub const fn description(&self) -> &'static str {
        match self {
            Self::InvalidStateTransition => "invalid state transition",
            Self::ConnectionFailed => "connection failed",
            Self::TlsHandshakeFailed => "TLS handshake failed",
            Self::AuthenticationRejected => "authentication rejected",
            Self::AuthenticationTimeout => "authentication timed out",
            Self::HeartbeatTimeout => "heartbeat timeout",
            Self::ResumeTokenInvalid => "resume token is invalid",
            Self::ResumeRejected => "resume request was rejected",
            Self::ResumeTimeout => "resume request timed out",
            Self::MessageTooLarge => "message exceeds maximum size",
            Self::MalformedMessage => "malformed message received",
            Self::SequenceGapUnresolved => "sequence gap could not be resolved",
            Self::ProtocolVersionIncompatible => "protocol version incompatible",
            Self::ShutdownTimeout => "shutdown timed out",
            Self::SendQueueFull => "send queue is full",
            Self::ConnectionClosedByPeer => "connection closed by peer",
            Self::CancellationRequested => "operation was cancelled",
        }
    }
}

impl fmt::Display for WsErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.code_str())
    }
}

#[derive(Debug, Clone)]
pub struct WsError {
    pub code: WsErrorCode,
    pub message: String,
}

impl WsError {
    pub fn new(code: WsErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

impl fmt::Display for WsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for WsError {}

impl From<tokio_tungstenite::tungstenite::Error> for WsError {
    fn from(e: tokio_tungstenite::tungstenite::Error) -> Self {
        match e {
            tokio_tungstenite::tungstenite::Error::ConnectionClosed => {
                Self::new(WsErrorCode::ConnectionClosedByPeer, e.to_string())
            }
            tokio_tungstenite::tungstenite::Error::AlreadyClosed => {
                Self::new(WsErrorCode::ConnectionClosedByPeer, e.to_string())
            }
            tokio_tungstenite::tungstenite::Error::Io(ref io_err) => {
                if io_err.kind() == std::io::ErrorKind::TimedOut {
                    Self::new(WsErrorCode::HeartbeatTimeout, e.to_string())
                } else {
                    Self::new(WsErrorCode::ConnectionFailed, e.to_string())
                }
            }
            tokio_tungstenite::tungstenite::Error::Tls(ref _tls_err) => {
                Self::new(WsErrorCode::TlsHandshakeFailed, e.to_string())
            }
            tokio_tungstenite::tungstenite::Error::Protocol(ref _p) => {
                Self::new(WsErrorCode::MalformedMessage, e.to_string())
            }
            tokio_tungstenite::tungstenite::Error::Capacity(_) => {
                Self::new(WsErrorCode::MessageTooLarge, e.to_string())
            }
            tokio_tungstenite::tungstenite::Error::Utf8 => {
                Self::new(WsErrorCode::MalformedMessage, e.to_string())
            }
            _ => Self::new(WsErrorCode::ConnectionFailed, e.to_string()),
        }
    }
}
