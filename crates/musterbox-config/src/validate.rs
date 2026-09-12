//! Multi-stage configuration validation.
//!
//! Validation runs in four stages:
//! 1. Structure validation — required sections, types
//! 2. Semantic validation — value ranges, consistency
//! 3. Security validation — secret detection
//! 4. Compatibility validation — schema version, unknown fields

use crate::error::{ConfigErrorCode, Diagnostic, DiagnosticSeverity};
use crate::{ConfigSchemaVersion, Environment, MusterBoxConfig, ValidationMode};

/// Result of configuration validation.
#[derive(Debug, Clone)]
pub struct ValidationResult {
    pub diagnostics: Vec<Diagnostic>,
}

impl ValidationResult {
    /// Create an empty result.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            diagnostics: Vec::new(),
        }
    }

    /// Add a diagnostic.
    pub fn push(&mut self, diag: Diagnostic) {
        self.diagnostics.push(diag);
    }

    /// Extend with diagnostics from another result.
    pub fn extend(&mut self, other: Self) {
        self.diagnostics.extend(other.diagnostics);
    }

    /// Returns true if any error-level diagnostics exist.
    #[must_use]
    pub fn has_errors(&self) -> bool {
        self.diagnostics
            .iter()
            .any(|d| d.severity == DiagnosticSeverity::Error)
    }

    /// Returns true if any warnings exist.
    #[must_use]
    pub fn has_warnings(&self) -> bool {
        self.diagnostics
            .iter()
            .any(|d| d.severity == DiagnosticSeverity::Warning)
    }

    /// Return only error diagnostics.
    #[must_use]
    pub fn errors(&self) -> Vec<&Diagnostic> {
        self.diagnostics
            .iter()
            .filter(|d| d.severity == DiagnosticSeverity::Error)
            .collect()
    }

    /// Return only warning diagnostics.
    #[must_use]
    pub fn warnings(&self) -> Vec<&Diagnostic> {
        self.diagnostics
            .iter()
            .filter(|d| d.severity == DiagnosticSeverity::Warning)
            .collect()
    }
}

impl Default for ValidationResult {
    fn default() -> Self {
        Self::new()
    }
}

fn make_diag(
    code: ConfigErrorCode,
    path: &str,
    severity: DiagnosticSeverity,
    message: String,
    suggestion: Option<String>,
) -> Diagnostic {
    Diagnostic {
        code,
        path: path.to_string(),
        severity,
        message,
        suggestion,
    }
}

/// Validate a configuration against the given mode.
#[must_use]
pub fn validate_config(config: &MusterBoxConfig, mode: ValidationMode) -> ValidationResult {
    let mut result = ValidationResult::new();
    result.extend(validate_structure(config, mode));
    result.extend(validate_semantic(config, mode));
    result.extend(validate_security(config, mode));
    result.extend(validate_compatibility(config, mode));
    result
}

fn validate_structure(config: &MusterBoxConfig, _mode: ValidationMode) -> ValidationResult {
    let mut result = ValidationResult::new();

    if config.game.game_id.is_empty() {
        result.push(make_diag(
            ConfigErrorCode::InvalidGameIdentifier,
            "game.game_id",
            DiagnosticSeverity::Error,
            "game_id cannot be empty".into(),
            Some("Provide a non-empty game identifier.".into()),
        ));
    }

    result
}

#[allow(clippy::too_many_lines)]
fn validate_semantic(config: &MusterBoxConfig, _mode: ValidationMode) -> ValidationResult {
    let mut result = ValidationResult::new();

    // Game ID validation
    validate_game_id(&config.game.game_id, &mut result);

    // Queue capacity
    if config.sdk.event_queue_capacity == 0 {
        result.push(make_diag(
            ConfigErrorCode::InvalidQueueCapacity,
            "sdk.event_queue_capacity",
            DiagnosticSeverity::Error,
            "event_queue_capacity must be greater than 0".into(),
            Some("Set sdk.event_queue_capacity to at least 1.".into()),
        ));
    }

    // Batch size
    if config.events.batch_size == 0 {
        result.push(make_diag(
            ConfigErrorCode::InvalidBatchSize,
            "events.batch_size",
            DiagnosticSeverity::Error,
            "batch_size must be greater than 0".into(),
            Some("Set events.batch_size to at least 1.".into()),
        ));
    }

    // Batch size vs queue capacity
    if config.events.batch_size > config.sdk.event_queue_capacity
        && config.sdk.event_queue_capacity > 0
    {
        result.push(make_diag(
            ConfigErrorCode::ContradictorySettings,
            "events.batch_size",
            DiagnosticSeverity::Error,
            "batch_size cannot exceed event_queue_capacity".into(),
            Some("Reduce events.batch_size or increase sdk.event_queue_capacity.".into()),
        ));
    }

    // Timeouts
    if config.transport.request_timeout_ms == 0 {
        result.push(make_diag(
            ConfigErrorCode::InvalidTimeout,
            "transport.request_timeout_ms",
            DiagnosticSeverity::Error,
            "request_timeout_ms must be greater than 0".into(),
            None,
        ));
    }
    if config.transport.connect_timeout_ms == 0 {
        result.push(make_diag(
            ConfigErrorCode::InvalidTimeout,
            "transport.connect_timeout_ms",
            DiagnosticSeverity::Error,
            "connect_timeout_ms must be greater than 0".into(),
            None,
        ));
    }
    if config.sdk.shutdown_timeout_ms == 0 {
        result.push(make_diag(
            ConfigErrorCode::InvalidTimeout,
            "sdk.shutdown_timeout_ms",
            DiagnosticSeverity::Error,
            "shutdown_timeout_ms must be greater than 0".into(),
            None,
        ));
    }

    // Retry policy
    if config.transport.retry_base_delay_ms > config.transport.retry_max_delay_ms {
        result.push(make_diag(
            ConfigErrorCode::InvalidRetryPolicy,
            "transport.retry_base_delay_ms",
            DiagnosticSeverity::Error,
            "retry_base_delay_ms cannot exceed retry_max_delay_ms".into(),
            Some("Set retry_base_delay_ms <= retry_max_delay_ms.".into()),
        ));
    }
    if config.transport.max_retry_attempts == 0 && config.transport.retry_base_delay_ms > 0 {
        result.push(make_diag(
            ConfigErrorCode::ContradictorySettings,
            "transport.max_retry_attempts",
            DiagnosticSeverity::Warning,
            "max_retry_attempts is 0 but retry delays are configured".into(),
            Some("Set max_retry_attempts > 0 or remove retry delays.".into()),
        ));
    }

    // Event size
    if config.events.max_event_size_bytes == 0 {
        result.push(make_diag(
            ConfigErrorCode::InvalidEventSize,
            "events.max_event_size_bytes",
            DiagnosticSeverity::Error,
            "max_event_size_bytes must be greater than 0".into(),
            None,
        ));
    }

    // Auth base URL
    if let Some(url) = &config.auth.base_url_override {
        if url.trim().is_empty() {
            result.push(make_diag(
                ConfigErrorCode::InvalidAuthBaseUrl,
                "auth.base_url_override",
                DiagnosticSeverity::Error,
                "base_url_override must not be empty".into(),
                Some("Remove the field to use the default auth base URL.".into()),
            ));
        } else if !url.starts_with("http://") && !url.starts_with("https://") {
            result.push(make_diag(
                ConfigErrorCode::InvalidAuthBaseUrl,
                "auth.base_url_override",
                DiagnosticSeverity::Error,
                "base_url_override must start with http:// or https://".into(),
                Some("Set auth.base_url_override to an absolute URL.".into()),
            ));
        }
    }

    // Auth clock skew
    if config.auth.clock_skew_grace_ms == 0 {
        result.push(make_diag(
            ConfigErrorCode::InvalidTimeout,
            "auth.clock_skew_grace_ms",
            DiagnosticSeverity::Warning,
            "clock_skew_grace_ms is 0 — token expiry is used verbatim with no clock-skew tolerance"
                .into(),
            Some("Set auth.clock_skew_grace_ms to at least 1000.".into()),
        ));
    }

    // Flush interval
    if config.events.flush_interval_ms == 0 {
        result.push(make_diag(
            ConfigErrorCode::InvalidBatchSize,
            "events.flush_interval_ms",
            DiagnosticSeverity::Warning,
            "flush_interval_ms is 0 — events will never be flushed by timer".into(),
            Some("Set flush_interval_ms to a positive value.".into()),
        ));
    }

    // Production safety
    if config.game.environment == Environment::Production
        && config.sdk.log_level == crate::LogLevel::Debug
    {
        result.push(make_diag(
            ConfigErrorCode::UnsafeProductionConfig,
            "sdk.log_level",
            DiagnosticSeverity::Warning,
            "debug log level in production may leak sensitive information".into(),
            Some("Use info or warn in production.".into()),
        ));
    }

    result
}

fn validate_game_id(id: &str, result: &mut ValidationResult) {
    if id.is_empty() {
        return; // Already caught in structure validation
    }

    let max_len = 128;
    if id.len() > max_len {
        result.push(make_diag(
            ConfigErrorCode::InvalidGameIdentifier,
            "game.game_id",
            DiagnosticSeverity::Error,
            format!("game_id exceeds maximum length of {max_len}"),
            Some("Shorten the game identifier.".into()),
        ));
        return;
    }

    if id.contains(char::is_whitespace) {
        result.push(make_diag(
            ConfigErrorCode::InvalidGameIdentifier,
            "game.game_id",
            DiagnosticSeverity::Error,
            "game_id must not contain whitespace".into(),
            Some("Remove whitespace from the identifier.".into()),
        ));
    }

    if id.contains('/') || id.contains('\\') || id.contains('\0') {
        result.push(make_diag(
            ConfigErrorCode::InvalidGameIdentifier,
            "game.game_id",
            DiagnosticSeverity::Error,
            "game_id must not contain path separators or control characters".into(),
            Some("Use only alphanumeric characters, hyphens, and underscores.".into()),
        ));
    }

    // Check for patterns that look like secrets
    let lower = id.to_lowercase();
    if lower.contains("secret") || lower.contains("private") || lower.contains("token") {
        result.push(make_diag(
            ConfigErrorCode::SuspiciousSecret,
            "game.game_id",
            DiagnosticSeverity::Warning,
            "game_id contains words typically associated with secrets".into(),
            Some("Use a public game identifier, not a secret.".into()),
        ));
    }
}

fn validate_security(config: &MusterBoxConfig, _mode: ValidationMode) -> ValidationResult {
    let mut result = ValidationResult::new();

    // Check game_id for secret-like patterns
    let id_lower = config.game.game_id.to_lowercase();
    let suspicious_patterns = [
        "secret",
        "private_key",
        "seed_phrase",
        "mnemonic",
        "database_url",
        "admin_password",
        "client_secret",
        "wallet_secret",
        "wallet_key",
        "keycloak_admin",
    ];
    for pattern in &suspicious_patterns {
        if id_lower.contains(pattern) {
            result.push(make_diag(
                ConfigErrorCode::SuspiciousSecret,
                "game.game_id",
                DiagnosticSeverity::Warning,
                format!("game_id contains '{pattern}' which may indicate secret material"),
                Some("Use a public identifier instead.".into()),
            ));
        }
    }

    // Check display_name for secret-like patterns
    let name_lower = config.game.display_name.to_lowercase();
    for pattern in &suspicious_patterns {
        if name_lower.contains(pattern) {
            result.push(make_diag(
                ConfigErrorCode::SuspiciousSecret,
                "game.display_name",
                DiagnosticSeverity::Warning,
                format!("display_name contains '{pattern}' which may indicate secret material"),
                None,
            ));
        }
    }

    result
}

fn validate_compatibility(config: &MusterBoxConfig, _mode: ValidationMode) -> ValidationResult {
    let mut result = ValidationResult::new();

    let version = ConfigSchemaVersion(config.schema_version);
    if version != ConfigSchemaVersion::CURRENT {
        result.push(make_diag(
            ConfigErrorCode::UnsupportedSchemaVersion,
            "schema_version",
            DiagnosticSeverity::Error,
            format!(
                "schema_version {} is not supported (current: {})",
                config.schema_version,
                ConfigSchemaVersion::CURRENT.0
            ),
            Some(format!(
                "Set schema_version to {}.",
                ConfigSchemaVersion::CURRENT.0
            )),
        ));
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MusterBoxConfig;

    fn minimal_config() -> MusterBoxConfig {
        MusterBoxConfig {
            session: crate::SessionConfig::default(),
            auth: crate::AuthConfig::default(),
            websocket: crate::WebSocketConfig::default(),
            schema_version: 1,
            game: crate::GameConfig {
                game_id: "test-game".into(),
                display_name: "Test".into(),
                environment: Environment::Sandbox,
            },
            sdk: crate::SdkConfig::default(),
            transport: crate::TransportConfig::default(),
            events: crate::EventConfig::default(),
            diagnostics: crate::DiagnosticsConfig::default(),
        }
    }

    #[test]
    fn valid_minimal_config_passes() {
        let result = minimal_config().validate(ValidationMode::Standard);
        assert!(!result.has_errors());
    }

    #[test]
    fn empty_game_id_fails() {
        let mut config = minimal_config();
        config.game.game_id = String::new();
        let result = config.validate(ValidationMode::Standard);
        assert!(result.has_errors());
    }

    #[test]
    fn zero_batch_size_fails() {
        let mut config = minimal_config();
        config.events.batch_size = 0;
        let result = config.validate(ValidationMode::Standard);
        assert!(result.has_errors());
    }

    #[test]
    fn batch_exceeding_queue_fails() {
        let mut config = minimal_config();
        config.events.batch_size = 2000;
        config.sdk.event_queue_capacity = 100;
        let result = config.validate(ValidationMode::Standard);
        assert!(result.has_errors());
    }

    #[test]
    fn retry_base_exceeding_max_fails() {
        let mut config = minimal_config();
        config.transport.retry_base_delay_ms = 50000;
        config.transport.retry_max_delay_ms = 1000;
        let result = config.validate(ValidationMode::Standard);
        assert!(result.has_errors());
    }

    #[test]
    fn unsupported_schema_version_fails() {
        let mut config = minimal_config();
        config.schema_version = 999;
        let result = config.validate(ValidationMode::Standard);
        assert!(result.has_errors());
    }

    #[test]
    fn production_debug_log_warns() {
        let mut config = minimal_config();
        config.game.environment = Environment::Production;
        config.sdk.log_level = crate::LogLevel::Debug;
        let result = config.validate(ValidationMode::Standard);
        assert!(result.has_warnings());
    }

    #[test]
    fn whitespace_in_game_id_fails() {
        let mut config = minimal_config();
        config.game.game_id = "bad id".into();
        let result = config.validate(ValidationMode::Standard);
        assert!(result.has_errors());
    }

    #[test]
    fn relative_auth_base_url_fails() {
        let mut config = minimal_config();
        config.auth.base_url_override = Some("api.musterbox.com/api/v1".into());
        let result = config.validate(ValidationMode::Standard);
        assert!(result.has_errors());
        assert!(
            result
                .errors()
                .iter()
                .any(|d| d.code == ConfigErrorCode::InvalidAuthBaseUrl)
        );
    }

    #[test]
    fn empty_auth_base_url_fails() {
        let mut config = minimal_config();
        config.auth.base_url_override = Some(String::new());
        let result = config.validate(ValidationMode::Standard);
        assert!(result.has_errors());
    }

    #[test]
    fn absolute_auth_base_url_passes() {
        let mut config = minimal_config();
        config.auth.base_url_override = Some("https://api.musterbox.com/api/v1".into());
        let result = config.validate(ValidationMode::Standard);
        assert!(!result.has_errors());
    }

    #[test]
    fn zero_clock_skew_warns() {
        let mut config = minimal_config();
        config.auth.clock_skew_grace_ms = 0;
        let result = config.validate(ValidationMode::Standard);
        assert!(result.has_warnings());
    }
}
