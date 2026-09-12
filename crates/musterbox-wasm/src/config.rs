//! Browser configuration for the WebAssembly runtime.
//!
//! `WasmConfig` is the JSON shape accepted by [`crate::api::init`]. It maps
//! onto the same validated `MusterBoxConfig` manifest used by the native SDK,
//! so validation, normalization, and fingerprinting rules are identical
//! between platforms — the browser just receives it as JSON instead of TOML.

use std::time::Duration;

use musterbox_config::{
    AuthConfig, ConfigSchemaVersion, DiagnosticsConfig, Environment, EventConfig, GameConfig,
    LogLevel, MusterBoxConfig, SdkConfig, SessionConfig, TransportConfig, UnvalidatedConfig,
    ValidatedConfig, ValidationMode, WebSocketConfig, defaults,
};
use musterbox_runtime::{RuntimeMode, RuntimeOptions};
use serde::{Deserialize, Serialize};

/// Maximum accepted event payload size (bytes) when a limit is not configured.
pub const DEFAULT_MAX_EVENT_SIZE_BYTES: u64 = 65_536;

/// Credential store backends available in the browser.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum CredentialStoreKind {
    /// In-memory only; credentials vanish on page reload.
    #[default]
    Memory,
    /// Persisted in `window.localStorage`.
    LocalStorage,
    /// Persisted for the tab session in `window.sessionStorage`.
    SessionStorage,
}

impl CredentialStoreKind {
    /// Parse from a config string, defaulting to `memory`.
    #[must_use]
    pub fn parse(value: &str) -> Self {
        match value.to_ascii_lowercase().replace('-', "").as_str() {
            "localstorage" | "local" => Self::LocalStorage,
            "sessionstorage" | "session" => Self::SessionStorage,
            _ => Self::Memory,
        }
    }
}

/// Configuration for the browser runtime, mirroring the relevant sections of
/// the native `MusterBoxConfig` manifest.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct WasmConfig {
    /// Public game identifier (not a secret).
    pub game_id: String,
    /// Deployment environment. One of `local`, `sandbox`, `staging`,
    /// `production`.
    pub environment: Environment,
    /// Control-plane base URL override. When unset the SDK derives it from
    /// `environment`.
    pub base_url: Option<String>,
    /// Backend authentication API base URL (e.g. `https://api.musterbox.com/api/v1`).
    /// When unset the SDK derives it from `environment` + `/api/v1`.
    pub auth_base_url: Option<String>,
    /// Credential store backend.
    pub credential_store: CredentialStoreKind,
    /// In-memory event queue capacity.
    pub event_queue_capacity: u32,
    /// Maximum accepted event payload size in bytes.
    pub max_event_size_bytes: u64,
    /// Per-request timeout in milliseconds.
    pub request_timeout_ms: u64,
    /// Graceful shutdown timeout in milliseconds.
    pub shutdown_timeout_ms: u64,
    /// Percentage of token lifetime before refresh is triggered (10–95).
    pub refresh_threshold_percent: u8,
    /// Clock-skew grace (ms) subtracted from JWT-derived expiries.
    pub clock_skew_grace_ms: u64,
    /// Request a persistent (offline) refresh token.
    pub one_click: bool,
    /// Default device identifier sent with auth requests.
    pub device_id: Option<String>,
    /// Default human-readable device name.
    pub device_name: Option<String>,
    /// Default device OS description.
    pub device_os: Option<String>,
    /// Default location sent with login requests.
    pub location: Option<String>,
    /// WebSocket URL override for real-time streams.
    pub ws_url: Option<String>,
    /// WebSocket heartbeat interval in milliseconds.
    pub ws_heartbeat_interval_ms: u64,
    /// Maximum WebSocket reconnection attempts before giving up.
    pub ws_max_reconnect_attempts: u32,
}

impl Default for WasmConfig {
    fn default() -> Self {
        Self {
            game_id: String::new(),
            environment: defaults::environment(),
            base_url: None,
            auth_base_url: None,
            credential_store: CredentialStoreKind::default(),
            event_queue_capacity: defaults::event_queue_capacity(),
            max_event_size_bytes: DEFAULT_MAX_EVENT_SIZE_BYTES,
            request_timeout_ms: defaults::request_timeout_ms(),
            shutdown_timeout_ms: defaults::shutdown_timeout_ms(),
            refresh_threshold_percent: defaults::token_refresh_threshold_percent(),
            clock_skew_grace_ms: defaults::auth_clock_skew_grace_ms(),
            one_click: defaults::auth_one_click(),
            device_id: None,
            device_name: None,
            device_os: None,
            location: None,
            ws_url: None,
            ws_heartbeat_interval_ms: defaults::ws_heartbeat_interval_ms(),
            ws_max_reconnect_attempts: defaults::ws_max_reconnect_attempts(),
        }
    }
}

impl WasmConfig {
    /// Parse from a JSON string.
    ///
    /// # Errors
    ///
    /// Returns a descriptive error when the JSON does not match the schema.
    pub fn from_json(json: &str) -> Result<Self, String> {
        serde_json::from_str(json).map_err(|e| format!("invalid wasm config JSON: {e}"))
    }

    /// Validate the configuration through the shared manifest validator.
    ///
    /// # Errors
    ///
    /// Returns the first validation error when the configuration is invalid.
    pub fn validate(&self) -> Result<ValidatedConfig, String> {
        if self.game_id.trim().is_empty() {
            return Err("config.gameId must be a non-empty public game identifier".into());
        }
        if self.event_queue_capacity == 0 {
            return Err("config.eventQueueCapacity must be > 0".into());
        }
        if !(10..=95).contains(&self.refresh_threshold_percent) {
            return Err("config.refreshThresholdPercent must be within 10..=95".into());
        }
        let manifest = self.to_manifest();
        let validated = UnvalidatedConfig::new(manifest)
            .validate(ValidationMode::Standard)
            .map_err(|result| {
                result
                    .errors()
                    .first()
                    .map_or_else(|| "config validation failed".to_string(), |e| e.to_string())
            })?;
        Ok(validated)
    }

    /// Build the shared `MusterBoxConfig` manifest from this wasm config.
    #[must_use]
    pub fn to_manifest(&self) -> MusterBoxConfig {
        let env = self.environment;
        MusterBoxConfig {
            schema_version: ConfigSchemaVersion::CURRENT.0,
            game: GameConfig {
                game_id: self.game_id.clone(),
                display_name: String::new(),
                environment: env,
            },
            sdk: SdkConfig {
                log_level: LogLevel::Info,
                offline_buffering: true,
                event_queue_capacity: self.event_queue_capacity,
                shutdown_timeout_ms: self.shutdown_timeout_ms,
            },
            transport: TransportConfig {
                request_timeout_ms: self.request_timeout_ms,
                ..TransportConfig::default()
            },
            events: EventConfig {
                max_event_size_bytes: self.max_event_size_bytes as u32,
                batch_size: self.event_queue_capacity.min(defaults::batch_size()),
                ..EventConfig::default()
            },
            diagnostics: DiagnosticsConfig::default(),
            websocket: WebSocketConfig {
                url_override: self.ws_url.clone(),
                heartbeat_interval_ms: self.ws_heartbeat_interval_ms,
                max_reconnect_attempts: self.ws_max_reconnect_attempts,
                ..WebSocketConfig::default()
            },
            session: SessionConfig {
                token_refresh_threshold_percent: self.refresh_threshold_percent,
                ..SessionConfig::default()
            },
            auth: AuthConfig {
                base_url_override: self.auth_base_url.clone(),
                device_id: self.device_id.clone(),
                device_name: self.device_name.clone(),
                device_os: self.device_os.clone(),
                location: self.location.clone(),
                one_click: self.one_click,
                clock_skew_grace_ms: self.clock_skew_grace_ms,
            },
        }
    }

    /// Build manual-mode runtime options sized from this config.
    #[must_use]
    pub fn runtime_options(&self) -> RuntimeOptions {
        RuntimeOptions {
            mode: RuntimeMode::Manual,
            command_queue_capacity: self.event_queue_capacity as usize,
            event_queue_capacity: (self.event_queue_capacity as usize).saturating_mul(2),
            shutdown_timeout: Duration::from_millis(self.shutdown_timeout_ms),
            ..RuntimeOptions::default()
        }
    }

    /// The resolved backend authentication base URL, matching the native
    /// `resolve_auth_base_url` semantics: explicit override, otherwise the
    /// environment control-plane base URL plus `/api/v1`.
    #[must_use]
    pub fn resolved_auth_base_url(&self) -> String {
        if let Some(url) = &self.auth_base_url {
            return url.trim_end_matches('/').to_string();
        }
        let control_plane = if let Some(url) = &self.base_url {
            url.trim_end_matches('/').to_string()
        } else {
            musterbox_transport_base_url(self.environment)
        };
        format!("{control_plane}/api/v1")
    }
}

/// Environment control-plane base URLs, mirroring
/// `musterbox-transport`'s `default_base_url`.
#[must_use]
pub fn musterbox_transport_base_url(environment: Environment) -> String {
    match environment {
        Environment::Local => "http://localhost:8081".to_string(),
        Environment::Sandbox => "https://sandbox-api.musterbox.dev".to_string(),
        Environment::Staging => "https://staging-api.musterbox.dev".to_string(),
        Environment::Production => "https://api.musterbox.com".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> WasmConfig {
        WasmConfig {
            game_id: "game-1".into(),
            environment: Environment::Sandbox,
            ..WasmConfig::default()
        }
    }

    #[test]
    fn defaults_are_valid() {
        let config = sample();
        assert!(config.validate().is_ok());
    }

    #[test]
    fn empty_game_id_fails() {
        let config = WasmConfig::default();
        assert!(config.validate().is_err());
    }

    #[test]
    fn parses_from_json() {
        let json =
            r#"{"gameId":"game-1","environment":"sandbox","credentialStore":"localStorage"}"#;
        let config = WasmConfig::from_json(json).unwrap();
        assert_eq!(config.game_id, "game-1");
        assert_eq!(config.environment, Environment::Sandbox);
        assert_eq!(config.credential_store, CredentialStoreKind::LocalStorage);
    }

    #[test]
    fn invalid_json_errors() {
        assert!(WasmConfig::from_json("not json").is_err());
    }

    #[test]
    fn credential_store_kind_parsing() {
        assert_eq!(
            CredentialStoreKind::parse("localStorage"),
            CredentialStoreKind::LocalStorage
        );
        assert_eq!(
            CredentialStoreKind::parse("session"),
            CredentialStoreKind::SessionStorage
        );
        assert_eq!(
            CredentialStoreKind::parse("memory"),
            CredentialStoreKind::Memory
        );
        assert_eq!(
            CredentialStoreKind::parse("garbage"),
            CredentialStoreKind::Memory
        );
    }

    #[test]
    fn runtime_options_are_manual() {
        let options = sample().runtime_options();
        assert_eq!(options.mode, RuntimeMode::Manual);
        assert_eq!(options.command_queue_capacity, 1000);
        assert!(options.validate().is_ok());
    }

    #[test]
    fn auth_base_url_resolution() {
        let explicit = WasmConfig {
            auth_base_url: Some("https://api.example.com/api/v1/".into()),
            ..sample()
        };
        assert_eq!(
            explicit.resolved_auth_base_url(),
            "https://api.example.com/api/v1"
        );

        let derived = sample();
        assert_eq!(
            derived.resolved_auth_base_url(),
            "https://sandbox-api.musterbox.dev/api/v1"
        );

        let local = WasmConfig {
            environment: Environment::Local,
            base_url: Some("http://localhost:8081".into()),
            ..WasmConfig::default()
        };
        assert_eq!(
            local.resolved_auth_base_url(),
            "http://localhost:8081/api/v1"
        );
    }

    #[test]
    fn manifest_roundtrip_validates() {
        let config = sample();
        let manifest = config.to_manifest();
        let validated = UnvalidatedConfig::new(manifest)
            .validate(ValidationMode::Standard)
            .expect("sample manifest must validate");
        assert_eq!(validated.inner().game.game_id, "game-1");
    }

    #[test]
    fn refresh_threshold_out_of_range_fails() {
        let config = WasmConfig {
            refresh_threshold_percent: 5,
            ..sample()
        };
        assert!(config.validate().is_err());
        let config = WasmConfig {
            refresh_threshold_percent: 96,
            ..sample()
        };
        assert!(config.validate().is_err());
    }
}
