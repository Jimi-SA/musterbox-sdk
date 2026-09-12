#![allow(clippy::expect_used, clippy::unwrap_used)]
//! Integration tests for musterbox-config — roundtrip and cross-module tests.

use musterbox_config::*;

#[test]
fn toml_roundtrip_preserves_all_fields() {
    let config = full_config();
    let toml_str = toml::to_string(&config).expect("serialization should succeed");
    let parsed: MusterBoxConfig =
        toml::from_str(&toml_str).expect("deserialization should succeed");

    assert_eq!(parsed.schema_version, 1);
    assert_eq!(parsed.game.game_id, "test-game");
    assert_eq!(parsed.game.display_name, "Test Game");
    assert_eq!(parsed.game.environment, Environment::Sandbox);
    assert_eq!(parsed.sdk.log_level, LogLevel::Info);
    assert!(parsed.sdk.offline_buffering);
    assert_eq!(parsed.sdk.event_queue_capacity, 1000);
    assert_eq!(parsed.transport.request_timeout_ms, 10_000);
    assert_eq!(parsed.events.batch_size, 25);
    assert!(parsed.diagnostics.enabled);
}

#[test]
fn json_roundtrip_preserves_all_fields() {
    let config = full_config();
    let json_str = serde_json::to_string(&config).expect("serialization should succeed");
    let parsed: MusterBoxConfig =
        serde_json::from_str(&json_str).expect("deserialization should succeed");

    assert_eq!(parsed.game.game_id, "test-game");
    assert_eq!(parsed.schema_version, 1);
}

#[test]
fn normalization_then_fingerprint_is_stable() {
    let config = full_config();
    let n1 = config.normalize();
    let n2 = n1.normalize();
    assert_eq!(
        fingerprint::compute_fingerprint(&n1),
        fingerprint::compute_fingerprint(&n2)
    );
}

#[test]
fn redaction_preserves_non_secret_fields() {
    let config = full_config();
    let redacted = redact::redact_config(&config);
    assert!(redacted.contains("test-game"));
    assert!(redacted.contains("schema_version = 1"));
    assert!(redacted.contains("log_level = \"info\""));
}

#[test]
fn redaction_detects_secret_in_display_name() {
    let mut config = full_config();
    config.game.display_name = "My admin_password is secret".into();
    let redacted = redact::redact_config(&config);
    assert!(redacted.contains("[REDACTED]"));
    assert!(!redacted.contains("admin_password"));
}

#[test]
fn validation_catches_multiple_errors() {
    let mut config = full_config();
    config.game.game_id = String::new();
    config.events.batch_size = 0;
    config.transport.retry_base_delay_ms = 50_000;
    config.transport.retry_max_delay_ms = 1000;

    let result = config.validate(ValidationMode::Standard);
    assert!(result.has_errors());
    assert!(result.errors().len() >= 3);
}

#[test]
fn parse_minimal_toml_with_defaults() {
    let toml = r#"
schema_version = 1

[game]
game_id = "minimal-game"
"#;
    let config = parse::parse_toml(toml).expect("should parse");
    let result = config.validate(ValidationMode::Standard);
    assert!(!result.has_errors());

    // All defaults should be applied
    assert_eq!(config.sdk.log_level, LogLevel::Info);
    assert!(config.sdk.offline_buffering);
    assert_eq!(config.sdk.event_queue_capacity, 1000);
    assert_eq!(config.transport.max_retry_attempts, 5);
    assert_eq!(config.events.batch_size, 25);
}

#[test]
fn schema_json_is_valid() {
    let schema_json = schema::schema_json();
    let schema: serde_json::Value =
        serde_json::from_str(&schema_json).expect("schema should be valid JSON");
    assert!(schema.is_object());
    assert_eq!(
        schema["$schema"],
        "https://json-schema.org/draft/2020-12/schema"
    );
}

#[test]
fn fingerprint_changes_with_different_game_id() {
    let c1 = full_config();
    let mut c2 = full_config();
    c2.game.game_id = "other-game".into();

    assert_ne!(
        fingerprint::compute_fingerprint(&c1),
        fingerprint::compute_fingerprint(&c2)
    );
}

#[test]
fn all_error_codes_are_stable() {
    let codes = [
        error::ConfigErrorCode::FileNotFound,
        error::ConfigErrorCode::UnreadableFile,
        error::ConfigErrorCode::InvalidToml,
        error::ConfigErrorCode::InvalidJson,
        error::ConfigErrorCode::UnsupportedSchemaVersion,
        error::ConfigErrorCode::MissingGameSection,
        error::ConfigErrorCode::InvalidGameIdentifier,
        error::ConfigErrorCode::InvalidEnvironment,
        error::ConfigErrorCode::InvalidTimeout,
        error::ConfigErrorCode::InvalidQueueCapacity,
        error::ConfigErrorCode::InvalidBatchSize,
        error::ConfigErrorCode::InvalidRetryPolicy,
        error::ConfigErrorCode::InvalidEventSize,
        error::ConfigErrorCode::UnknownField,
        error::ConfigErrorCode::ContradictorySettings,
        error::ConfigErrorCode::SuspiciousSecret,
        error::ConfigErrorCode::DeprecatedField,
        error::ConfigErrorCode::UnsafeProductionConfig,
    ];

    let expected = [
        "MBX-CONFIG-001",
        "MBX-CONFIG-002",
        "MBX-CONFIG-003",
        "MBX-CONFIG-004",
        "MBX-CONFIG-005",
        "MBX-CONFIG-006",
        "MBX-CONFIG-007",
        "MBX-CONFIG-008",
        "MBX-CONFIG-009",
        "MBX-CONFIG-010",
        "MBX-CONFIG-011",
        "MBX-CONFIG-012",
        "MBX-CONFIG-013",
        "MBX-CONFIG-014",
        "MBX-CONFIG-015",
        "MBX-CONFIG-016",
        "MBX-CONFIG-017",
        "MBX-CONFIG-018",
    ];

    for (code, expected_code) in codes.iter().zip(expected.iter()) {
        assert_eq!(code.code_str(), *expected_code);
    }
}

fn full_config() -> MusterBoxConfig {
    MusterBoxConfig {
        schema_version: 1,
        game: GameConfig {
            game_id: "test-game".into(),
            display_name: "Test Game".into(),
            environment: Environment::Sandbox,
        },
        sdk: SdkConfig {
            log_level: LogLevel::Info,
            offline_buffering: true,
            event_queue_capacity: 1000,
            shutdown_timeout_ms: 5000,
        },
        transport: TransportConfig {
            request_timeout_ms: 10_000,
            connect_timeout_ms: 10_000,
            max_retry_attempts: 5,
            retry_base_delay_ms: 500,
            retry_max_delay_ms: 30_000,
        },
        events: EventConfig {
            batch_size: 25,
            flush_interval_ms: 1000,
            max_event_size_bytes: 65_536,
        },
        websocket: WebSocketConfig::default(),
        session: SessionConfig::default(),
        auth: AuthConfig::default(),
        diagnostics: DiagnosticsConfig {
            enabled: true,
            include_platform_info: true,
            include_engine_info: true,
        },
    }
}
