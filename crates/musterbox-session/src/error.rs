use std::fmt;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SessionErrorCode {
    #[serde(rename = "MBX-SESSION-001")]
    AuthenticationFailed,
    #[serde(rename = "MBX-SESSION-002")]
    TokenExpired,
    #[serde(rename = "MBX-SESSION-003")]
    RefreshFailed,
    #[serde(rename = "MBX-SESSION-004")]
    RefreshInProgress,
    #[serde(rename = "MBX-SESSION-005")]
    CredentialsNotFound,
    #[serde(rename = "MBX-SESSION-006")]
    RefreshFailedTransient,
    #[serde(rename = "MBX-SESSION-007")]
    SessionRevoked,
    #[serde(rename = "MBX-SESSION-008")]
    CredentialStoreFailed,
    #[serde(rename = "MBX-SESSION-009")]
    InvalidCredentialFormat,
    #[serde(rename = "MBX-SESSION-010")]
    ConcurrentAuthentication,
    #[serde(rename = "MBX-SESSION-011")]
    LogoutFailed,
    #[serde(rename = "MBX-SESSION-012")]
    ScopeMismatch,
}

impl SessionErrorCode {
    pub const fn code_str(&self) -> &'static str {
        match self {
            Self::AuthenticationFailed => "MBX-SESSION-001",
            Self::TokenExpired => "MBX-SESSION-002",
            Self::RefreshFailed => "MBX-SESSION-003",
            Self::RefreshInProgress => "MBX-SESSION-004",
            Self::CredentialsNotFound => "MBX-SESSION-005",
            Self::RefreshFailedTransient => "MBX-SESSION-006",
            Self::SessionRevoked => "MBX-SESSION-007",
            Self::CredentialStoreFailed => "MBX-SESSION-008",
            Self::InvalidCredentialFormat => "MBX-SESSION-009",
            Self::ConcurrentAuthentication => "MBX-SESSION-010",
            Self::LogoutFailed => "MBX-SESSION-011",
            Self::ScopeMismatch => "MBX-SESSION-012",
        }
    }

    pub const fn description(&self) -> &'static str {
        match self {
            Self::AuthenticationFailed => "authentication failed",
            Self::TokenExpired => "token has expired",
            Self::RefreshFailed => "token refresh failed",
            Self::RefreshInProgress => "refresh already in progress",
            Self::CredentialsNotFound => "no stored credentials found",
            Self::RefreshFailedTransient => "transient refresh failure",
            Self::SessionRevoked => "session has been revoked",
            Self::CredentialStoreFailed => "credential store operation failed",
            Self::InvalidCredentialFormat => "invalid credential format",
            Self::ConcurrentAuthentication => "concurrent authentication attempt",
            Self::LogoutFailed => "logout operation failed",
            Self::ScopeMismatch => "credential scope mismatch",
        }
    }
}

impl fmt::Display for SessionErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.code_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionError {
    pub code: SessionErrorCode,
    pub message: String,
    pub source: Option<String>,
}

impl SessionError {
    pub fn new(code: SessionErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            source: None,
        }
    }

    #[must_use]
    pub fn with_source(mut self, source: impl Into<String>) -> Self {
        self.source = Some(source.into());
        self
    }
}

impl fmt::Display for SessionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for SessionError {}
