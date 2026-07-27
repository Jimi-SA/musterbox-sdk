//! # musterbox-client
//!
//! The client crate of the `MusterBox` cross-engine SDK.
//!
//! ## Responsibility
//!
//! This crate coordinates between protocol, transport, storage, and runtime
//! to provide a high-level SDK client API.
//!
//! ## Design rules
//!
//! - No network client implementation in Step 1
//! - No URLs or endpoint paths
//! - No authentication logic
//! - No backend coupling
//!
//! All transport and authentication will be implemented through trait
//! abstractions in later steps.

use serde::{Deserialize, Serialize};

/// Client configuration.
///
/// This type holds the configuration needed to create an SDK client instance.
/// No network URLs or credentials are included.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClientConfig {
    /// Application identifier assigned by `MusterBox`.
    pub app_id: String,
    /// Whether to operate in offline/sandbox mode.
    pub offline_mode: bool,
}

impl ClientConfig {
    /// Create a new client configuration.
    #[must_use]
    pub fn new(app_id: &str) -> Self {
        Self {
            app_id: app_id.to_string(),
            offline_mode: true,
        }
    }
}

/// Placeholder for the future SDK client.
///
/// The client will coordinate protocol, transport, storage, and runtime.
/// No networking or authentication is implemented in Step 1.
pub struct SdkClient {
    config: ClientConfig,
}

impl SdkClient {
    /// Create a new SDK client (placeholder).
    #[must_use]
    pub const fn new(config: ClientConfig) -> Self {
        Self { config }
    }

    /// Return the current configuration.
    #[must_use]
    pub const fn config(&self) -> &ClientConfig {
        &self.config
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn client_config_creation() {
        let config = ClientConfig::new("test-app");
        assert_eq!(config.app_id, "test-app");
        assert!(config.offline_mode);
    }

    #[test]
    fn sdk_client_creation() {
        let config = ClientConfig::new("test-app");
        let client = SdkClient::new(config);
        assert_eq!(client.config().app_id, "test-app");
    }
}
