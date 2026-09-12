//! Edge-case verification — musterbox-config (20 tests).
//!
//! All tests are black-box: they exercise the crate's public API only.

use musterbox_config::{
    ConfigFormat, Environment, GameConfig, LogLevel, MusterBoxConfig, SdkConfig,
    UnvalidatedConfig, ValidationMode, ValidatedConfig,
};

fn raw(env: Environment) -> MusterBoxConfig {
    MusterBoxConfig {
        schema_version: 1,
        game: GameConfig {
            game_id: "edge-game".into(),
            display_name: "Edge Game".into(),
            environment: env,
        },
        sdk: SdkConfig {
            log_level: LogLevel::Info,
            offline_buffering: true,
            event_queue_capacity: 64,
            shutdown_timeout_ms: 2000,
        },
        events: musterbox_config::EventConfig {
            batch_size: 25,
            flush_interval_ms: 500,
            max_event_size_bytes: 65536,
        },
        websocket: musterbox_config::WebSocketConfig::default(),
        session: musterbox_config::SessionConfig::default(),
        auth: musterbox_config::AuthConfig::default(),
        transport: musterbox_config::TransportConfig::default(),
        diagnostics: musterbox_config::DiagnosticsConfig::default(),
    }
}

fn validated() -> ValidatedConfig {
    UnvalidatedConfig::new(raw(Environment::Sandbox))
        .validate(ValidationMode::Standard)
        .expect("baseline config must validate")
}

#[test]
fn valid_config_is_ok() {
    let v = raw(Environment::Sandbox);
    assert!(!v.validate(ValidationMode::Standard).has_errors());
}

#[test]
fn empty_game_id_is_invalid() {
    let mut v = raw(Environment::Sandbox);
    v.game.game_id = String::new();
    let r = v.validate(ValidationMode::Standard);
    assert!(r.has_errors());
    assert_eq!(r.errors()[0].code.code_str(), "MBX-CONFIG-007");
}

#[test]
fn game_id_with_whitespace_is_invalid() {
    let mut v = raw(Environment::Sandbox);
    v.game.game_id = "two words".into();
    assert!(v.validate(ValidationMode::Standard).has_errors());
}

#[test]
fn game_id_with_path_separator_is_invalid() {
    let mut v = raw(Environment::Sandbox);
    v.game.game_id = "a/b".into();
    assert!(v.validate(ValidationMode::Standard).has_errors());
}

#[test]
fn game_id_with_null_byte_is_invalid() {
    let mut v = raw(Environment::Sandbox);
    v.game.game_id = "a\0b".into();
    assert!(v.validate(ValidationMode::Standard).has_errors());
}

#[test]
fn game_id_over_128_chars_is_invalid() {
    let mut v = raw(Environment::Sandbox);
    v.game.game_id = "g".repeat(129);
    assert!(v.validate(ValidationMode::Standard).has_errors());
}

#[test]
fn zero_event_queue_capacity_is_invalid() {
    let mut v = raw(Environment::Sandbox);
    v.sdk.event_queue_capacity = 0;
    assert!(v.validate(ValidationMode::Standard).has_errors());
}

#[test]
fn zero_batch_size_is_invalid() {
    let mut v = raw(Environment::Sandbox);
    v.events.batch_size = 0;
    assert!(v.validate(ValidationMode::Standard).has_errors());
}

#[test]
fn batch_larger_than_queue_is_contradictory() {
    let mut v = raw(Environment::Sandbox);
    v.sdk.event_queue_capacity = 8;
    v.events.batch_size = 32;
    let r = v.validate(ValidationMode::Standard);
    assert!(r.has_errors());
    assert!(r
        .errors()
        .iter()
        .any(|d| d.code.code_str() == "MBX-CONFIG-015"));
}

#[test]
fn zero_request_timeout_is_invalid() {
    let mut v = raw(Environment::Sandbox);
    v.transport.request_timeout_ms = 0;
    assert!(v.validate(ValidationMode::Standard).has_errors());
}

#[test]
fn zero_connect_timeout_is_invalid() {
    let mut v = raw(Environment::Sandbox);
    v.transport.connect_timeout_ms = 0;
    assert!(v.validate(ValidationMode::Standard).has_errors());
}

#[test]
fn zero_shutdown_timeout_is_invalid() {
    let mut v = raw(Environment::Sandbox);
    v.sdk.shutdown_timeout_ms = 0;
    assert!(v.validate(ValidationMode::Standard).has_errors());
}

#[test]
fn retry_base_greater_than_max_is_invalid() {
    let mut v = raw(Environment::Sandbox);
    v.transport.retry_base_delay_ms = 60_000;
    v.transport.retry_max_delay_ms = 30_000;
    assert!(v.validate(ValidationMode::Standard).has_errors());
}

#[test]
fn zero_event_size_is_invalid() {
    let mut v = raw(Environment::Sandbox);
    v.events.max_event_size_bytes = 0;
    assert!(v.validate(ValidationMode::Standard).has_errors());
}

#[test]
fn unsupported_schema_version_is_invalid() {
    let mut v = raw(Environment::Sandbox);
    v.schema_version = 99;
    assert!(v.validate(ValidationMode::Standard).has_errors());
}

#[test]
fn secret_like_game_id_warns() {
    let mut v = raw(Environment::Sandbox);
    v.game.game_id = "my-secret-key".into();
    let r = v.validate(ValidationMode::Standard);
    assert!(!r.has_errors());
    assert!(r.has_warnings());
    assert!(r
        .warnings()
        .iter()
        .any(|d| d.code.code_str() == "MBX-CONFIG-016"));
}

#[test]
fn production_debug_logging_warns() {
    let mut v = raw(Environment::Production);
    v.sdk.log_level = LogLevel::Debug;
    let r = v.validate(ValidationMode::Standard);
    assert!(!r.has_errors());
    assert!(r
        .warnings()
        .iter()
        .any(|d| d.code.code_str() == "MBX-CONFIG-018"));
}

#[test]
fn strict_mode_preserves_security_diagnostics() {
    let mut v = raw(Environment::Sandbox);
    v.game.game_id = "my-secret-key".into();
    let strict = v.validate(ValidationMode::Strict);
    // Strict mode must still surface the SuspiciousSecret diagnostic.
    assert!(!strict.has_errors());
    assert!(strict.has_warnings());
    assert!(strict
        .warnings()
        .iter()
        .any(|d| d.code.code_str() == "MBX-CONFIG-016"));
}

#[test]
fn toml_parse_and_roundtrip() {
    let toml = r#"
schema_version = 1
[game]
game_id = "toml-game"
environment = "sandbox"
"#;
    let parsed = MusterBoxConfig::from_toml_str(toml).expect("parse toml");
    assert_eq!(parsed.game.game_id, "toml-game");
    let s = toml::to_string(&parsed).expect("serialize");
    let reparsed = MusterBoxConfig::from_toml_str(&s).expect("reparse");
    assert_eq!(reparsed.game.game_id, "toml-game");
}

#[test]
fn json_parse_and_roundtrip() {
    let json = serde_json::json!({
        "schema_version": 1,
        "game": { "game_id": "json-game", "display_name": "", "environment": "sandbox" }
    })
    .to_string();
    let parsed = MusterBoxConfig::from_json_str(&json).expect("parse json");
    assert_eq!(parsed.game.game_id, "json-game");
    let back = serde_json::to_value(&parsed).expect("serialize");
    assert_eq!(back["game"]["game_id"], "json-game");
}

#[test]
fn missing_schema_version_parse_fails() {
    let toml = "[game]\ngame_id = \"x\"\n";
    assert!(MusterBoxConfig::from_toml_str(toml).is_err());
}

#[test]
fn missing_game_section_parse_fails() {
    let toml = "schema_version = 1\n";
    assert!(MusterBoxConfig::from_toml_str(toml).is_err());
}

#[test]
fn invalid_json_parse_fails() {
    assert!(MusterBoxConfig::from_json_str("{not json").is_err());
}

#[test]
fn invalid_toml_parse_fails() {
    assert!(MusterBoxConfig::from_toml_str("schema_version = [unclosed").is_err());
}

#[test]
fn invalid_environment_serde_fails() {
    let json = serde_json::json!({
        "schema_version": 1,
        "game": { "game_id": "x", "environment": "prod-9" }
    })
    .to_string();
    assert!(MusterBoxConfig::from_json_str(&json).is_err());
}

#[test]
fn normalize_forces_current_schema_version() {
    let mut v = raw(Environment::Sandbox);
    v.schema_version = 0;
    let n = v.normalize();
    assert_eq!(n.schema_version, 1);
}

#[test]
fn normalize_trims_game_id_whitespace() {
    let mut v = raw(Environment::Sandbox);
    v.game.game_id = "  padded-game  ".into();
    let n = v.normalize();
    assert_eq!(n.game.game_id, "padded-game");
}

#[test]
fn fingerprint_is_sha256() {
    let fp = validated().fingerprint();
    assert!(fp.starts_with("sha256:"));
    assert_eq!(fp.len(), 7 + 64);
    assert!(fp[7..].chars().all(|c| c.is_ascii_hexdigit()));
}

#[test]
fn fingerprint_deterministic_across_parses() {
    let a = validated().fingerprint();
    let b = validated().fingerprint();
    assert_eq!(a, b);
}

#[test]
fn fingerprint_changes_when_config_changes() {
    let a = validated().fingerprint();
    let mut v = raw(Environment::Sandbox);
    v.game.display_name = "Different".into();
    let b = UnvalidatedConfig::new(v)
        .validate(ValidationMode::Standard)
        .expect("valid")
        .fingerprint();
    assert_ne!(a, b);
}

#[test]
fn redacted_display_hides_secret_values() {
    let mut v = raw(Environment::Sandbox);
    v.game.display_name = "super-secret-db-password".into();
    let c = UnvalidatedConfig::new(v)
        .validate(ValidationMode::Standard)
        .expect("valid");
    let redacted = c.redacted_display();
    assert!(!redacted.contains("super-secret-db-password"));
    assert!(redacted.contains("[REDACTED]"));
}

#[test]
fn unvalidated_validate_returns_err_on_invalid() {
    let mut v = raw(Environment::Sandbox);
    v.game.game_id = String::new();
    assert!(UnvalidatedConfig::new(v).validate(ValidationMode::Standard).is_err());
}

#[test]
fn unvalidated_validate_returns_ok_on_valid() {
    let ok = UnvalidatedConfig::new(raw(Environment::Sandbox))
        .validate(ValidationMode::Standard);
    assert!(ok.is_ok());
}

#[test]
fn validated_inner_keeps_values() {
    let binding = validated();
    let inner = binding.inner();
    assert_eq!(inner.game.game_id, "edge-game");
}

#[test]
fn config_format_serde_lowercase() {
    assert_eq!(
        serde_json::to_string(&ConfigFormat::Toml).unwrap(),
        "\"toml\""
    );
    assert_eq!(
        serde_json::to_string(&ConfigFormat::Json).unwrap(),
        "\"json\""
    );
}

#[test]
fn environment_display_lowercase() {
    assert_eq!(Environment::Production.to_string(), "production");
    assert_eq!(Environment::Sandbox.to_string(), "sandbox");
}

#[test]
fn log_level_default_is_info() {
    assert_eq!(LogLevel::default(), LogLevel::Info);
}

#[test]
fn defaults_match_documented_values() {
    assert_eq!(musterbox_config::defaults::batch_size(), 25);
    assert_eq!(musterbox_config::defaults::event_queue_capacity(), 1000);
    assert_eq!(musterbox_config::defaults::max_retry_attempts(), 5);
    assert_eq!(musterbox_config::defaults::ws_resume_lifetime_secs(), 300);
    assert_eq!(musterbox_config::defaults::token_refresh_threshold_percent(), 75);
}

#[test]
fn schema_output_is_valid_json() {
    let v: serde_json::Value =
        serde_json::from_str(&musterbox_config::schema::schema_json()).expect("valid json");
    assert_eq!(v["$schema"], "https://json-schema.org/draft/2020-12/schema");
}
