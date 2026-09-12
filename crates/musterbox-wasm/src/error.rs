//! WebAssembly runtime error type.
//!
//! Errors are serializable so they can cross the JS boundary as
//! `{ "code": "...", "message": "..." }` objects. Codes mirror the native SDK
//! error taxonomy so engine adapters can treat browser and native failures
//! uniformly.

use serde::Serialize;

/// Stable, serializable error codes exposed to JavaScript.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum WasmErrorCode {
    /// Initialization was called twice or failed validation.
    InitializationFailed,
    /// The runtime is not running (started).
    NotRunning,
    /// The runtime is already running.
    AlreadyRunning,
    /// Configuration failed to parse or validate.
    InvalidConfig,
    /// The event pipeline is at capacity.
    PipelineFull,
    /// Shutdown did not complete within the configured timeout.
    ShutdownTimeout,
    /// No authenticated session is available for the operation.
    SessionNotAuthenticated,
    /// The submitted event exceeds the maximum payload size.
    EventTooLarge,
    /// The submitted event payload is invalid.
    InvalidEventPayload,
    /// The browser transport failed (fetch / websocket / network).
    TransportFailed,
    /// The backend rejected the request (auth, validation, rate limit).
    BackendRejected,
    /// Token refresh could not complete.
    RefreshFailed,
    /// The runtime hit an internal invariant violation.
    Internal,
}

impl WasmErrorCode {
    /// Stable string code for the JS surface.
    #[must_use]
    pub fn code_str(&self) -> &'static str {
        match self {
            Self::InitializationFailed => "initialization-failed",
            Self::NotRunning => "not-running",
            Self::AlreadyRunning => "already-running",
            Self::InvalidConfig => "invalid-config",
            Self::PipelineFull => "pipeline-full",
            Self::ShutdownTimeout => "shutdown-timeout",
            Self::SessionNotAuthenticated => "session-not-authenticated",
            Self::EventTooLarge => "event-too-large",
            Self::InvalidEventPayload => "invalid-event-payload",
            Self::TransportFailed => "transport-failed",
            Self::BackendRejected => "backend-rejected",
            Self::RefreshFailed => "refresh-failed",
            Self::Internal => "internal",
        }
    }
}

/// A serializable SDK error that can be returned to JavaScript.
#[derive(Debug, Clone, Serialize)]
pub struct WasmError {
    /// Stable machine-readable code.
    pub code: WasmErrorCode,
    /// Human-readable message (may be redacted).
    pub message: String,
}

impl WasmError {
    /// Create a new error.
    #[must_use]
    pub fn new(code: WasmErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    /// Render as a `{ code, message }` JSON object for JS callers.
    #[must_use]
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "code": self.code.code_str(),
            "message": self.message,
        })
    }
}

impl std::fmt::Display for WasmError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code.code_str(), self.message)
    }
}

impl std::error::Error for WasmError {}

impl From<WasmError> for serde_json::Value {
    fn from(value: WasmError) -> Self {
        value.to_json()
    }
}

/// Map a session error onto the wasm error taxonomy.
#[must_use]
pub fn from_session_error(error: &musterbox_session::SessionError) -> WasmError {
    use musterbox_session::SessionErrorCode as Code;
    let code = match error.code {
        Code::AuthenticationFailed
        | Code::CredentialsNotFound
        | Code::TokenExpired
        | Code::InvalidCredentialFormat
        | Code::ScopeMismatch => WasmErrorCode::BackendRejected,
        Code::RefreshFailed | Code::RefreshFailedTransient | Code::RefreshInProgress => {
            WasmErrorCode::RefreshFailed
        }
        Code::CredentialStoreFailed
        | Code::ConcurrentAuthentication
        | Code::SessionRevoked
        | Code::LogoutFailed => WasmErrorCode::Internal,
    };
    WasmError::new(code, error.message.clone())
}

/// Map a transport/platform error onto the wasm error taxonomy.
#[must_use]
pub fn from_transport_error(message: &str, retryable: bool) -> WasmError {
    let code = if retryable {
        WasmErrorCode::TransportFailed
    } else {
        WasmErrorCode::BackendRejected
    };
    WasmError::new(code, message.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_stable() {
        assert_eq!(
            WasmErrorCode::InitializationFailed.code_str(),
            "initialization-failed"
        );
        assert_eq!(WasmErrorCode::NotRunning.code_str(), "not-running");
        assert_eq!(
            WasmErrorCode::SessionNotAuthenticated.code_str(),
            "session-not-authenticated"
        );
        assert_eq!(WasmErrorCode::EventTooLarge.code_str(), "event-too-large");
    }

    #[test]
    fn error_serializes_to_object() {
        let error = WasmError::new(WasmErrorCode::NotRunning, "start me first");
        let json = error.to_json();
        assert_eq!(json["code"], "not-running");
        assert_eq!(json["message"], "start me first");
    }

    #[test]
    fn codes_are_distinct() {
        let codes = [
            WasmErrorCode::InitializationFailed,
            WasmErrorCode::NotRunning,
            WasmErrorCode::AlreadyRunning,
            WasmErrorCode::InvalidConfig,
            WasmErrorCode::PipelineFull,
            WasmErrorCode::ShutdownTimeout,
            WasmErrorCode::SessionNotAuthenticated,
            WasmErrorCode::EventTooLarge,
            WasmErrorCode::InvalidEventPayload,
            WasmErrorCode::TransportFailed,
            WasmErrorCode::BackendRejected,
            WasmErrorCode::RefreshFailed,
            WasmErrorCode::Internal,
        ];
        let mut seen = std::collections::HashSet::new();
        for code in codes {
            assert!(
                seen.insert(code.code_str()),
                "duplicate code {}",
                code.code_str()
            );
        }
    }

    #[test]
    fn session_errors_map_to_codes() {
        let auth_err = musterbox_session::SessionError::new(
            musterbox_session::SessionErrorCode::AuthenticationFailed,
            "bad credentials",
        );
        let mapped = from_session_error(&auth_err);
        assert_eq!(mapped.code, WasmErrorCode::BackendRejected);

        let refresh_err = musterbox_session::SessionError::new(
            musterbox_session::SessionErrorCode::RefreshFailedTransient,
            "network",
        );
        let mapped = from_session_error(&refresh_err);
        assert_eq!(mapped.code, WasmErrorCode::RefreshFailed);
    }
}
