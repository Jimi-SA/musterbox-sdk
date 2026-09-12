//! # musterbox-config
//!
//! Versioned configuration manifest and validation engine for the `MusterBox` SDK.
//!
//! ## Responsibility
//!
//! This crate provides:
//!
//! - Strongly typed configuration models
//! - TOML and JSON parsing
//! - Multi-stage validation (syntax, semantic, security, compatibility)
//! - Deterministic normalization
//! - Secret redaction
//! - Configuration fingerprinting
//! - JSON Schema generation
//! - Stable error codes
//!
//! ## Design rules
//!
//! - No networking or backend coupling
//! - No permanent secrets supported
//! - Validated configuration is a separate type from parsed configuration
//! - All validation is local and deterministic

pub mod defaults;
pub mod error;
pub mod fingerprint;
pub mod normalize;
pub mod parse;
pub mod redact;
pub mod schema;
pub mod validate;

use serde::{Deserialize, Serialize};

/// Supported configuration file formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ConfigFormat {
    Toml,
    Json,
}

/// Validation strictness mode.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ValidationMode {
    /// Unknown fields produce warnings.
    Permissive,
    /// Unknown fields produce warnings, invalid values produce errors.
    #[default]
    Standard,
    /// Unknown fields produce errors.
    Strict,
}

/// Supported deployment environments.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Environment {
    /// Local testkit or mock-server use.
    Local,
    /// Developer testing.
    Sandbox,
    /// Controlled pre-production verification.
    Staging,
    /// Live integration.
    Production,
}

impl std::fmt::Display for Environment {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Local => write!(f, "local"),
            Self::Sandbox => write!(f, "sandbox"),
            Self::Staging => write!(f, "staging"),
            Self::Production => write!(f, "production"),
        }
    }
}

/// Configuration schema version.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ConfigSchemaVersion(pub u32);

impl ConfigSchemaVersion {
    /// Current supported schema version.
    pub const CURRENT: Self = Self(1);
}

/// Log level for SDK diagnostics.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LogLevel {
    Off,
    Error,
    Warn,
    #[default]
    Info,
    Debug,
    Trace,
}

impl std::fmt::Display for LogLevel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Off => write!(f, "off"),
            Self::Error => write!(f, "error"),
            Self::Warn => write!(f, "warn"),
            Self::Info => write!(f, "info"),
            Self::Debug => write!(f, "debug"),
            Self::Trace => write!(f, "trace"),
        }
    }
}

// ─── Configuration sections ──────────────────────────────────────────

/// Game configuration section.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameConfig {
    /// Public game identifier (not a secret).
    pub game_id: String,
    /// Human-readable display name.
    #[serde(default)]
    pub display_name: String,
    /// Deployment environment.
    #[serde(default = "defaults::environment")]
    pub environment: Environment,
}

impl Default for GameConfig {
    fn default() -> Self {
        Self {
            game_id: String::new(),
            display_name: String::new(),
            environment: defaults::environment(),
        }
    }
}

/// SDK runtime configuration section.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SdkConfig {
    /// Log level for SDK output.
    #[serde(default = "defaults::log_level")]
    pub log_level: LogLevel,
    /// Whether to buffer events when offline.
    #[serde(default = "defaults::offline_buffering")]
    pub offline_buffering: bool,
    /// Maximum events in the in-memory queue.
    #[serde(default = "defaults::event_queue_capacity")]
    pub event_queue_capacity: u32,
    /// Graceful shutdown timeout in milliseconds.
    #[serde(default = "defaults::shutdown_timeout_ms")]
    pub shutdown_timeout_ms: u64,
}

impl Default for SdkConfig {
    fn default() -> Self {
        Self {
            log_level: defaults::log_level(),
            offline_buffering: defaults::offline_buffering(),
            event_queue_capacity: defaults::event_queue_capacity(),
            shutdown_timeout_ms: defaults::shutdown_timeout_ms(),
        }
    }
}

/// Transport policy configuration section.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransportConfig {
    /// Per-request timeout in milliseconds.
    #[serde(default = "defaults::request_timeout_ms")]
    pub request_timeout_ms: u64,
    /// Connection establishment timeout in milliseconds.
    #[serde(default = "defaults::connect_timeout_ms")]
    pub connect_timeout_ms: u64,
    /// Maximum retry attempts per operation.
    #[serde(default = "defaults::max_retry_attempts")]
    pub max_retry_attempts: u32,
    /// Base delay between retries in milliseconds.
    #[serde(default = "defaults::retry_base_delay_ms")]
    pub retry_base_delay_ms: u64,
    /// Maximum delay between retries in milliseconds.
    #[serde(default = "defaults::retry_max_delay_ms")]
    pub retry_max_delay_ms: u64,
}

impl Default for TransportConfig {
    fn default() -> Self {
        Self {
            request_timeout_ms: defaults::request_timeout_ms(),
            connect_timeout_ms: defaults::connect_timeout_ms(),
            max_retry_attempts: defaults::max_retry_attempts(),
            retry_base_delay_ms: defaults::retry_base_delay_ms(),
            retry_max_delay_ms: defaults::retry_max_delay_ms(),
        }
    }
}

/// Event pipeline configuration section.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventConfig {
    /// Number of events to batch before flushing.
    #[serde(default = "defaults::batch_size")]
    pub batch_size: u32,
    /// Interval between flushes in milliseconds.
    #[serde(default = "defaults::flush_interval_ms")]
    pub flush_interval_ms: u64,
    /// Maximum size of a single event in bytes.
    #[serde(default = "defaults::max_event_size_bytes")]
    pub max_event_size_bytes: u32,
}

impl Default for EventConfig {
    fn default() -> Self {
        Self {
            batch_size: defaults::batch_size(),
            flush_interval_ms: defaults::flush_interval_ms(),
            max_event_size_bytes: defaults::max_event_size_bytes(),
        }
    }
}

/// Diagnostic configuration section.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiagnosticsConfig {
    /// Whether diagnostics are enabled.
    #[serde(default = "defaults::diagnostics_enabled")]
    pub enabled: bool,
    /// Include platform information in diagnostics.
    #[serde(default = "defaults::diagnostics_include_platform")]
    pub include_platform_info: bool,
    /// Include engine information in diagnostics.
    #[serde(default = "defaults::diagnostics_include_engine")]
    pub include_engine_info: bool,
}

impl Default for DiagnosticsConfig {
    fn default() -> Self {
        Self {
            enabled: defaults::diagnostics_enabled(),
            include_platform_info: defaults::diagnostics_include_platform(),
            include_engine_info: defaults::diagnostics_include_engine(),
        }
    }
}

/// WebSocket connection configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebSocketConfig {
    /// Override the default WebSocket URL.
    #[serde(default)]
    pub url_override: Option<String>,
    /// Override the wallet real-time balance WebSocket URL. When unset the
    /// SDK derives it from `url_override` (same host, wallet port = backend
    /// port + 1); when that cannot be derived the wallet stream is disabled.
    #[serde(default)]
    pub wallet_url_override: Option<String>,
    /// Connection establishment timeout.
    #[serde(default = "defaults::ws_connect_timeout_ms")]
    pub connect_timeout_ms: u64,
    /// Interval between heartbeat pings.
    #[serde(default = "defaults::ws_heartbeat_interval_ms")]
    pub heartbeat_interval_ms: u64,
    /// Timeout for heartbeat response.
    #[serde(default = "defaults::ws_heartbeat_timeout_ms")]
    pub heartbeat_timeout_ms: u64,
    /// Maximum missed heartbeats before disconnect.
    #[serde(default = "defaults::ws_max_missed_heartbeats")]
    pub max_missed_heartbeats: u32,
    /// Delay between reconnection attempts.
    #[serde(default = "defaults::ws_reconnect_delay_ms")]
    pub reconnect_delay_ms: u64,
    /// Maximum reconnection attempts before giving up.
    #[serde(default = "defaults::ws_max_reconnect_attempts")]
    pub max_reconnect_attempts: u32,
    /// Duration after which a resume token expires.
    #[serde(default = "defaults::ws_resume_lifetime_secs")]
    pub resume_lifetime_secs: u64,
}

impl Default for WebSocketConfig {
    fn default() -> Self {
        Self {
            url_override: None,
            wallet_url_override: None,
            connect_timeout_ms: defaults::ws_connect_timeout_ms(),
            heartbeat_interval_ms: defaults::ws_heartbeat_interval_ms(),
            heartbeat_timeout_ms: defaults::ws_heartbeat_timeout_ms(),
            max_missed_heartbeats: defaults::ws_max_missed_heartbeats(),
            reconnect_delay_ms: defaults::ws_reconnect_delay_ms(),
            max_reconnect_attempts: defaults::ws_max_reconnect_attempts(),
            resume_lifetime_secs: defaults::ws_resume_lifetime_secs(),
        }
    }
}

/// Session security configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionConfig {
    /// Percentage of token lifetime before refresh is triggered.
    #[serde(default = "defaults::token_refresh_threshold_percent")]
    pub token_refresh_threshold_percent: u8,
    /// Type of credential store to use.
    #[serde(default = "defaults::credential_store_type")]
    pub credential_store_type: String,
}

impl Default for SessionConfig {
    fn default() -> Self {
        Self {
            token_refresh_threshold_percent: defaults::token_refresh_threshold_percent(),
            credential_store_type: defaults::credential_store_type(),
        }
    }
}

/// Authentication configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthConfig {
    /// Override the backend authentication API base URL
    /// (e.g. `https://api.musterbox.com/api/v1`). When unset the SDK derives
    /// the auth base URL from the environment's control-plane base URL plus
    /// the `/api/v1` backend prefix.
    #[serde(default)]
    pub base_url_override: Option<String>,
    /// Default device identifier sent with login/refresh/logout requests.
    #[serde(default)]
    pub device_id: Option<String>,
    /// Default human-readable device name.
    #[serde(default)]
    pub device_name: Option<String>,
    /// Default device OS description.
    #[serde(default)]
    pub device_os: Option<String>,
    /// Default location sent with login requests.
    #[serde(default)]
    pub location: Option<String>,
    /// Request a persistent (offline) refresh token so the session can be
    /// restored after a restart on trusted devices.
    #[serde(default = "defaults::auth_one_click")]
    pub one_click: bool,
    /// Clock-skew grace applied when deriving token expiry from JWT `exp`
    /// claims, in milliseconds. Tokens are treated as expiring this much
    /// earlier than their signed `exp` to tolerate client/server clock drift.
    #[serde(default = "defaults::auth_clock_skew_grace_ms")]
    pub clock_skew_grace_ms: u64,
}

impl Default for AuthConfig {
    fn default() -> Self {
        Self {
            base_url_override: None,
            device_id: None,
            device_name: None,
            device_os: None,
            location: None,
            one_click: defaults::auth_one_click(),
            clock_skew_grace_ms: defaults::auth_clock_skew_grace_ms(),
        }
    }
}

/// Root SDK configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MusterBoxConfig {
    /// WebSocket connection configuration.
    #[serde(default)]
    pub websocket: WebSocketConfig,
    /// Session security configuration.
    #[serde(default)]
    pub session: SessionConfig,
    /// Authentication configuration.
    #[serde(default)]
    pub auth: AuthConfig,
    /// Configuration schema version.
    pub schema_version: u32,
    /// Game configuration.
    pub game: GameConfig,
    /// SDK runtime configuration.
    #[serde(default)]
    pub sdk: SdkConfig,
    /// Transport policy configuration.
    #[serde(default)]
    pub transport: TransportConfig,
    /// Event pipeline configuration.
    #[serde(default)]
    pub events: EventConfig,
    /// Diagnostic configuration.
    #[serde(default)]
    pub diagnostics: DiagnosticsConfig,
}

impl MusterBoxConfig {
    /// Parse configuration from a TOML string.
    ///
    /// # Errors
    ///
    /// Returns [`error::ConfigLoadError`] if parsing fails.
    pub fn from_toml_str(contents: &str) -> Result<Self, error::ConfigLoadError> {
        parse::parse_toml(contents)
    }

    /// Parse configuration from a JSON string.
    ///
    /// # Errors
    ///
    /// Returns [`error::ConfigLoadError`] if parsing fails.
    pub fn from_json_str(contents: &str) -> Result<Self, error::ConfigLoadError> {
        parse::parse_json(contents)
    }

    /// Validate this configuration.
    #[must_use]
    pub fn validate(&self, mode: ValidationMode) -> validate::ValidationResult {
        validate::validate_config(self, mode)
    }

    /// Normalize this configuration into canonical form.
    #[must_use]
    pub fn normalize(&self) -> Self {
        normalize::normalize_config(self)
    }
}

/// An unvalidated, parsed configuration.
#[derive(Debug, Clone)]
pub struct UnvalidatedConfig(pub(crate) MusterBoxConfig);

impl UnvalidatedConfig {
    /// Create from raw parsed config.
    #[must_use]
    pub const fn new(config: MusterBoxConfig) -> Self {
        Self(config)
    }

    /// Validate and convert to a validated config.
    ///
    /// # Errors
    ///
    /// Returns validation errors if the configuration is invalid.
    pub fn validate(
        self,
        mode: ValidationMode,
    ) -> Result<ValidatedConfig, validate::ValidationResult> {
        let result = self.0.validate(mode);
        if result.has_errors() {
            Err(result)
        } else {
            Ok(ValidatedConfig(self.0.normalize()))
        }
    }

    /// Access the underlying configuration.
    #[must_use]
    pub const fn inner(&self) -> &MusterBoxConfig {
        &self.0
    }
}

/// A validated, normalized configuration.
///
/// Only this type should be passed to SDK runtime components.
#[derive(Debug, Clone)]
pub struct ValidatedConfig(MusterBoxConfig);

impl ValidatedConfig {
    /// Access the underlying configuration.
    #[must_use]
    pub const fn inner(&self) -> &MusterBoxConfig {
        &self.0
    }

    /// Generate a deterministic fingerprint.
    #[must_use]
    pub fn fingerprint(&self) -> String {
        fingerprint::compute_fingerprint(&self.0)
    }

    /// Produce a redacted debug representation.
    #[must_use]
    pub fn redacted_display(&self) -> String {
        redact::redact_config(&self.0)
    }
}

impl std::fmt::Display for ValidatedConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.redacted_display())
    }
}
