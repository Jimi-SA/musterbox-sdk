use gdext::prelude::*;

use musterbox_config::{
    DiagnosticsConfig, Environment, EventConfig, GameConfig, LogLevel, MusterBoxConfig, SdkConfig,
    SessionConfig, TransportConfig, UnvalidatedConfig, ValidationMode, WebSocketConfig,
};
use musterbox_sdk::ValidatedConfig;

#[derive(GodotClass)]
#[class(init, base=Resource)]
pub struct MusterBoxConfigResource {
    base: Base<Resource>,

    #[var]
    pub game_id: GString,

    #[var]
    pub display_name: GString,

    #[var]
    pub environment: GString,

    #[var]
    pub log_level: GString,

    #[var]
    pub offline_buffering: bool,

    #[var]
    pub event_queue_capacity: i32,

    #[var]
    pub shutdown_timeout_ms: i32,

    #[var]
    pub batch_size: i32,

    #[var]
    pub flush_interval_ms: i32,

    #[var]
    pub max_event_size_bytes: i32,

    #[var]
    pub websocket_url_override: GString,

    #[var]
    pub wallet_websocket_url: GString,

    #[var]
    pub connect_timeout_ms: i32,

    #[var]
    pub heartbeat_interval_ms: i32,

    #[var]
    pub heartbeat_timeout_ms: i32,

    #[var]
    pub max_missed_heartbeats: i32,

    #[var]
    pub reconnect_delay_ms: i32,

    #[var]
    pub max_reconnect_attempts: i32,

    #[var]
    pub token_refresh_threshold: i32,

    #[var]
    pub diagnostics_enabled: bool,
}

#[godot_api]
impl MusterBoxConfigResource {
    #[func]
    pub fn to_validated_config(&self) -> VarDictionary {
        let mut dict = VarDictionary::new();
        match self.try_validate() {
            Ok(_) => {
                dict.set("success", true);
            }
            Err(msg) => {
                dict.set("success", false);
                dict.set("error", &msg);
            }
        }
        dict
    }

    pub fn try_validate(&self) -> Result<ValidatedConfig, GString> {
        let environment = match self.environment.to_string().to_lowercase().as_str() {
            "local" => Environment::Local,
            "sandbox" => Environment::Sandbox,
            "staging" => Environment::Staging,
            "production" => Environment::Production,
            other => return Err(GString::from(&format!("Invalid environment: {other}"))),
        };

        let log_level = match self.log_level.to_string().to_lowercase().as_str() {
            "off" => LogLevel::Off,
            "error" => LogLevel::Error,
            "warn" => LogLevel::Warn,
            "info" => LogLevel::Info,
            "debug" => LogLevel::Debug,
            "trace" => LogLevel::Trace,
            other => return Err(GString::from(&format!("Invalid log_level: {other}"))),
        };

        if self.event_queue_capacity <= 0 {
            return Err(GString::from("event_queue_capacity must be positive"));
        }
        if self.shutdown_timeout_ms <= 0 {
            return Err(GString::from("shutdown_timeout_ms must be positive"));
        }
        if self.batch_size <= 0 {
            return Err(GString::from("batch_size must be positive"));
        }
        if self.flush_interval_ms <= 0 {
            return Err(GString::from("flush_interval_ms must be positive"));
        }
        if self.max_event_size_bytes <= 0 {
            return Err(GString::from("max_event_size_bytes must be positive"));
        }
        if self.connect_timeout_ms <= 0 {
            return Err(GString::from("connect_timeout_ms must be positive"));
        }
        if self.heartbeat_interval_ms <= 0 {
            return Err(GString::from("heartbeat_interval_ms must be positive"));
        }
        if self.heartbeat_timeout_ms <= 0 {
            return Err(GString::from("heartbeat_timeout_ms must be positive"));
        }
        if self.max_missed_heartbeats <= 0 {
            return Err(GString::from("max_missed_heartbeats must be positive"));
        }
        if self.reconnect_delay_ms <= 0 {
            return Err(GString::from("reconnect_delay_ms must be positive"));
        }
        if self.max_reconnect_attempts <= 0 {
            return Err(GString::from("max_reconnect_attempts must be positive"));
        }
        if self.token_refresh_threshold <= 0 || self.token_refresh_threshold > 100 {
            return Err(GString::from(
                "token_refresh_threshold must be between 1 and 100",
            ));
        }

        let url_override = {
            let s = self.websocket_url_override.to_string();
            if s.is_empty() { None } else { Some(s) }
        };

        let wallet_url_override = {
            let s = self.wallet_websocket_url.to_string();
            if s.is_empty() { None } else { Some(s) }
        };

        let raw = MusterBoxConfig {
            schema_version: 1,
            game: GameConfig {
                game_id: self.game_id.to_string(),
                display_name: self.display_name.to_string(),
                environment,
            },
            sdk: SdkConfig {
                log_level,
                offline_buffering: self.offline_buffering,
                event_queue_capacity: self.event_queue_capacity as u32,
                shutdown_timeout_ms: self.shutdown_timeout_ms as u64,
            },
            events: EventConfig {
                batch_size: self.batch_size as u32,
                flush_interval_ms: self.flush_interval_ms as u64,
                max_event_size_bytes: self.max_event_size_bytes as u32,
            },
            websocket: WebSocketConfig {
                url_override,
                wallet_url_override,
                connect_timeout_ms: self.connect_timeout_ms as u64,
                heartbeat_interval_ms: self.heartbeat_interval_ms as u64,
                heartbeat_timeout_ms: self.heartbeat_timeout_ms as u64,
                max_missed_heartbeats: self.max_missed_heartbeats as u32,
                reconnect_delay_ms: self.reconnect_delay_ms as u64,
                max_reconnect_attempts: self.max_reconnect_attempts as u32,
                resume_lifetime_secs: 300,
            },
            session: SessionConfig {
                token_refresh_threshold_percent: self.token_refresh_threshold as u8,
                credential_store_type: "in_memory".to_string(),
            },
            auth: musterbox_config::AuthConfig::default(),
            transport: TransportConfig::default(),
            diagnostics: DiagnosticsConfig {
                enabled: self.diagnostics_enabled,
                ..DiagnosticsConfig::default()
            },
        };

        let unvalidated = UnvalidatedConfig::new(raw);
        match unvalidated.validate(ValidationMode::Standard) {
            Ok(validated) => Ok(validated),
            Err(result) => {
                let errors: Vec<String> = result
                    .errors()
                    .iter()
                    .map(|d| format!("[{}] {}: {}", d.code, d.path, d.message))
                    .collect();
                Err(GString::from(&errors.join("\n")))
            }
        }
    }
}
