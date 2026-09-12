//! Secret redaction utilities.
//!
//! Redacts sensitive values before displaying configuration in CLI output,
//! debug formatting, diagnostics, or validation reports.

use crate::MusterBoxConfig;

/// The redaction placeholder.
const REDACTED: &str = "[REDACTED]";

/// Redact a configuration for safe display.
///
/// Replaces fields that could contain secrets with `[REDACTED]`.
#[must_use]
pub fn redact_config(config: &MusterBoxConfig) -> String {
    let mut lines = Vec::new();
    lines.push(format!("schema_version = {}", config.schema_version));
    lines.push(String::new());
    lines.push("[game]".into());
    lines.push(format!(
        "game_id = \"{}\"",
        redact_value(&config.game.game_id)
    ));
    lines.push(format!(
        "display_name = \"{}\"",
        redact_value(&config.game.display_name)
    ));
    lines.push(format!("environment = \"{}\"", config.game.environment));
    lines.push(String::new());
    lines.push("[sdk]".into());
    lines.push(format!("log_level = \"{}\"", config.sdk.log_level));
    lines.push(format!(
        "offline_buffering = {}",
        config.sdk.offline_buffering
    ));
    lines.push(format!(
        "event_queue_capacity = {}",
        config.sdk.event_queue_capacity
    ));
    lines.push(format!(
        "shutdown_timeout_ms = {}",
        config.sdk.shutdown_timeout_ms
    ));
    lines.push(String::new());
    lines.push("[transport]".into());
    lines.push(format!(
        "request_timeout_ms = {}",
        config.transport.request_timeout_ms
    ));
    lines.push(format!(
        "connect_timeout_ms = {}",
        config.transport.connect_timeout_ms
    ));
    lines.push(format!(
        "max_retry_attempts = {}",
        config.transport.max_retry_attempts
    ));
    lines.push(format!(
        "retry_base_delay_ms = {}",
        config.transport.retry_base_delay_ms
    ));
    lines.push(format!(
        "retry_max_delay_ms = {}",
        config.transport.retry_max_delay_ms
    ));
    lines.push(String::new());
    lines.push("[events]".into());
    lines.push(format!("batch_size = {}", config.events.batch_size));
    lines.push(format!(
        "flush_interval_ms = {}",
        config.events.flush_interval_ms
    ));
    lines.push(format!(
        "max_event_size_bytes = {}",
        config.events.max_event_size_bytes
    ));
    lines.push(String::new());
    lines.push("[diagnostics]".into());
    lines.push(format!("enabled = {}", config.diagnostics.enabled));
    lines.push(format!(
        "include_platform_info = {}",
        config.diagnostics.include_platform_info
    ));
    lines.push(format!(
        "include_engine_info = {}",
        config.diagnostics.include_engine_info
    ));

    lines.join("\n")
}

/// Check if a value looks like a secret.
#[must_use]
pub fn looks_like_secret(value: &str) -> bool {
    let lower = value.to_lowercase();
    let secret_indicators = [
        "private_key",
        "seed_phrase",
        "mnemonic",
        "database_url",
        "admin_password",
        "client_secret",
        "wallet_secret",
        "wallet_key",
        "keycloak_admin",
        "bearer ",
        "authorization",
        "admin@musterbox",
        "password",
    ];
    for indicator in &secret_indicators {
        if lower.contains(indicator) {
            return true;
        }
    }

    // Detect connection string URL schemes
    let url_schemes = [
        "postgres://",
        "mysql://",
        "mongodb://",
        "redis://",
        "amqp://",
        "sqlite://",
    ];
    for scheme in &url_schemes {
        if lower.starts_with(scheme) {
            return true;
        }
    }

    // Check for PEM blocks
    if value.contains("-----BEGIN") && value.contains("PRIVATE KEY") {
        return true;
    }

    // Long hex strings (potential keys)
    if value.len() >= 64 && value.chars().all(|c| c.is_ascii_hexdigit()) {
        return true;
    }

    false
}

/// Redact a single value if it looks like a secret.
#[must_use]
pub fn redact_value(value: &str) -> String {
    if looks_like_secret(value) {
        REDACTED.to_string()
    } else {
        value.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redact_config_produces_output() {
        let config = MusterBoxConfig {
            session: crate::SessionConfig::default(),
            auth: crate::AuthConfig::default(),
            websocket: crate::WebSocketConfig::default(),
            schema_version: 1,
            game: crate::GameConfig {
                game_id: "test-game".into(),
                display_name: "Test".into(),
                environment: crate::Environment::Sandbox,
            },
            sdk: crate::SdkConfig::default(),
            transport: crate::TransportConfig::default(),
            events: crate::EventConfig::default(),
            diagnostics: crate::DiagnosticsConfig::default(),
        };
        let redacted = redact_config(&config);
        assert!(redacted.contains("test-game"));
        assert!(redacted.contains("schema_version"));
    }

    #[test]
    fn looks_like_secret_detects_private_key() {
        assert!(looks_like_secret("my_private_key_abc"));
    }

    #[test]
    fn looks_like_secret_detects_database_url() {
        assert!(looks_like_secret("postgres://user:pass@host/db"));
    }

    #[test]
    fn looks_like_secret_detects_pem() {
        let pem = "-----BEGIN PRIVATE KEY-----\nMIIEvgIBADANBg...";
        assert!(looks_like_secret(pem));
    }

    #[test]
    fn looks_like_secret_detects_long_hex() {
        let hex = "a".repeat(64);
        assert!(looks_like_secret(&hex));
    }

    #[test]
    fn normal_values_not_flagged() {
        assert!(!looks_like_secret("test-game"));
        assert!(!looks_like_secret("My Game"));
        assert!(!looks_like_secret("sandbox"));
    }

    #[test]
    fn redact_value_redacts_secrets() {
        assert_eq!(redact_value("my_private_key_abc"), REDACTED);
        assert_eq!(redact_value("test-game"), "test-game");
    }

    #[test]
    fn redacted_output_does_not_contain_secrets() {
        let config = MusterBoxConfig {
            session: crate::SessionConfig::default(),
            auth: crate::AuthConfig::default(),
            websocket: crate::WebSocketConfig::default(),
            schema_version: 1,
            game: crate::GameConfig {
                game_id: "my_wallet_secret_key".into(),
                display_name: "Test".into(),
                environment: crate::Environment::Sandbox,
            },
            sdk: crate::SdkConfig::default(),
            transport: crate::TransportConfig::default(),
            events: crate::EventConfig::default(),
            diagnostics: crate::DiagnosticsConfig::default(),
        };
        let redacted = redact_config(&config);
        assert!(!redacted.contains("my_wallet_secret_key"));
        assert!(redacted.contains(REDACTED));
    }
}
