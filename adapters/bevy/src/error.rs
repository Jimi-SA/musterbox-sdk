//! Adapter error surface — a thin wrapper over the certified SDK errors.

use musterbox_sdk::SdkError;

/// Errors surfaced by the Bevy adapter.
///
/// The adapter adds no error vocabulary of its own: every variant delegates to
/// the certified `musterbox-sdk` / `musterbox-config` error types. Codes are
/// the canonical `MBX-SDK-###` / `MBX-CONFIG-###` strings from the core.
#[derive(Debug, thiserror::Error)]
pub enum MusterBoxAdapterError {
    /// Configuration validation failed (core-owned `musterbox-config`).
    #[error("invalid MusterBox configuration: {message}")]
    InvalidConfig {
        /// Joined validation diagnostics.
        message: String,
    },
    /// An SDK operation failed (initialize/start/tick/shutdown/command).
    #[error(transparent)]
    Sdk(#[from] SdkError),
}

/// Stable `MBX-SDK-###` code for a command failure, surfaced to game code via
/// [`MusterBoxCommandOutcome`](crate::MusterBoxCommandOutcome).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MusterBoxErrorCode(pub &'static str);

impl MusterBoxErrorCode {
    /// Extract the canonical code string from an SDK error.
    #[must_use]
    pub fn from_sdk_error(error: &SdkError) -> Self {
        Self(error.code_str())
    }
}

impl std::fmt::Display for MusterBoxErrorCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl From<&SdkError> for MusterBoxErrorCode {
    fn from(error: &SdkError) -> Self {
        Self::from_sdk_error(error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use musterbox_sdk::SdkErrorCode;

    #[test]
    fn maps_core_error_to_canonical_code() {
        let error = SdkError::ManualTickRequired {
            code: SdkErrorCode::ManualTickRequired,
        };
        assert_eq!(MusterBoxErrorCode::from_sdk_error(&error).0, "MBX-SDK-011");
        assert_eq!(MusterBoxErrorCode::from(&error).to_string(), "MBX-SDK-011");
    }

    #[test]
    fn invalid_config_displays_diagnostics() {
        let error = MusterBoxAdapterError::InvalidConfig {
            message: "game_id cannot be empty".into(),
        };
        assert!(error.to_string().contains("game_id"));
    }
}
