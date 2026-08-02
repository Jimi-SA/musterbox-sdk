//! CONF-001..006 — configuration contract scenarios.

use musterbox_config::error::ConfigErrorCode;
use musterbox_config::redact::{looks_like_secret, redact_config, redact_value};
use musterbox_config::{Environment, LogLevel, MusterBoxConfig, UnvalidatedConfig, ValidationMode};
use musterbox_testkit::FixtureGenerator;

use crate::scenarios::cert;

/// CONF-001 — The default configuration validates cleanly.
pub(crate) fn default_config_valid() -> crate::runner::CertificationResult {
    cert(
        "CONF-001",
        "config",
        "Default configuration is valid",
        || {
            let config = FixtureGenerator::generate_config();
            let result = config.validate(ValidationMode::Standard);
            if result.has_errors() {
                return Err(format!(
                    "default config has {} errors",
                    result.errors().len()
                ));
            }
            if result.has_warnings() {
                return Err(format!(
                    "default config produced {} warnings",
                    result.warnings().len()
                ));
            }
            if config.schema_version != 1 {
                return Err("schema_version is not 1".into());
            }
            Ok("no errors, no warnings, schema 1".into())
        },
    )
}

/// CONF-002 — Dangerous combinations surface as warnings, not errors.
pub(crate) fn warning_detection() -> crate::runner::CertificationResult {
    cert(
        "CONF-002",
        "config",
        "Warnings surface for risky settings",
        || {
            let mut config = FixtureGenerator::generate_config();
            config.game.environment = Environment::Production;
            config.sdk.log_level = LogLevel::Debug;
            config.transport.max_retry_attempts = 0;
            let result = config.validate(ValidationMode::Standard);
            if !result.has_warnings() {
                return Err("production debug logging must warn".into());
            }
            if result.has_errors() {
                return Err("warning-only configuration must not error".into());
            }
            let warned_paths: Vec<&str> =
                result.warnings().iter().map(|d| d.path.as_str()).collect();
            if !warned_paths.contains(&"sdk.log_level") {
                return Err("log_level warning missing".into());
            }
            if !warned_paths.contains(&"transport.max_retry_attempts") {
                return Err("retry policy warning missing".into());
            }
            Ok(format!("{} warnings raised", warned_paths.len()))
        },
    )
}

/// CONF-003 — Invalid configurations are rejected with stable codes.
pub(crate) fn invalid_config_rejected() -> crate::runner::CertificationResult {
    cert(
        "CONF-003",
        "config",
        "Invalid configurations rejected",
        || {
            let mut empty_id = FixtureGenerator::generate_config();
            empty_id.game.game_id.clear();
            let result = empty_id.validate(ValidationMode::Standard);
            if !result.has_errors() {
                return Err("empty game_id must fail validation".into());
            }

            let mut bad_schema = FixtureGenerator::generate_config();
            bad_schema.schema_version = 999;
            let result = bad_schema.validate(ValidationMode::Standard);
            if !result
                .errors()
                .iter()
                .any(|d| d.code == ConfigErrorCode::UnsupportedSchemaVersion)
            {
                return Err("unsupported schema version must error".into());
            }

            let mut bad_batch = FixtureGenerator::generate_config();
            bad_batch.events.batch_size = 0;
            let result = bad_batch.validate(ValidationMode::Standard);
            if !result.has_errors() {
                return Err("zero batch size must fail validation".into());
            }

            match UnvalidatedConfig::new(bad_schema).validate(ValidationMode::Standard) {
                Err(_) => {}
                Ok(_) => return Err("unvalidated invalid config must not validate".into()),
            }
            Ok("empty id, schema 999, and zero batch all rejected".into())
        },
    )
}

/// CONF-004 — Every validation mode accepts a valid configuration.
pub(crate) fn mode_strictness() -> crate::runner::CertificationResult {
    cert(
        "CONF-004",
        "config",
        "All validation modes accept valid config",
        || {
            let config = FixtureGenerator::generate_config();
            for mode in [
                ValidationMode::Permissive,
                ValidationMode::Standard,
                ValidationMode::Strict,
            ] {
                if config.validate(mode).has_errors() {
                    return Err(format!("valid config rejected under {mode:?}"));
                }
            }
            let strict = UnvalidatedConfig::new(config)
                .validate(ValidationMode::Strict)
                .map_err(|r| format!("strict validation failed: {} errors", r.errors().len()))?;
            if strict.inner().game.game_id != "fixture-test-game" {
                return Err("validated config content changed".into());
            }
            Ok("permissive, standard, and strict all accept the fixture".into())
        },
    )
}

/// CONF-005 — Secret-like values are detected and redacted everywhere.
pub(crate) fn secret_redaction() -> crate::runner::CertificationResult {
    cert(
        "CONF-005",
        "config",
        "Secret values redacted in all outputs",
        || {
            let secret = "a1b2c3d4e5f60718293a4b5c6d7e8f9012a3b4c5d6e7f8091a2b3c4d5e6f7a809";
            if !looks_like_secret(secret) {
                return Err("long hex value must be detected as a secret".into());
            }
            if redact_value(secret) != "[REDACTED]" {
                return Err("redact_value did not mask the secret".into());
            }
            let mut config = FixtureGenerator::generate_config();
            config.game.game_id = secret.to_string();
            let redacted = redact_config(&config);
            if redacted.contains(secret) {
                return Err("raw secret leaked into redact_config output".into());
            }
            if !redacted.contains("[REDACTED]") {
                return Err("redact_config output has no redaction marker".into());
            }
            let validated = UnvalidatedConfig::new(config)
                .validate(ValidationMode::Standard)
                .map_err(|r| format!("validation failed: {} errors", r.errors().len()))?;
            let display = validated.redacted_display();
            if display.contains(secret) {
                return Err("raw secret leaked into redacted_display".into());
            }
            Ok("secret detected and masked in config and display output".into())
        },
    )
}

/// CONF-006 — TOML and JSON parsing produce equivalent configurations.
pub(crate) fn parse_from_formats() -> crate::runner::CertificationResult {
    cert(
        "CONF-006",
        "config",
        "TOML and JSON parsing equivalence",
        || {
            let toml = r#"
schema_version = 1

[game]
game_id = "cert-game"
display_name = "Certification Game"
environment = "sandbox"
"#;
            let from_toml = MusterBoxConfig::from_toml_str(toml)
                .map_err(|e| format!("toml parse failed: {e}"))?;
            if from_toml.game.game_id != "cert-game" {
                return Err("toml game_id mismatch".into());
            }
            if from_toml.schema_version != 1 {
                return Err("toml schema_version mismatch".into());
            }
            let json = r#"{
            "schema_version": 1,
            "game": {
                "game_id": "cert-game",
                "display_name": "Certification Game",
                "environment": "sandbox"
            }
        }"#;
            let from_json = MusterBoxConfig::from_json_str(json)
                .map_err(|e| format!("json parse failed: {e}"))?;
            if from_json.game.game_id != "cert-game" {
                return Err("json game_id mismatch".into());
            }
            if from_json.validate(ValidationMode::Standard).has_errors() {
                return Err("parsed json config fails validation".into());
            }
            let bad = "schema_version = not-a-number";
            if MusterBoxConfig::from_toml_str(bad).is_ok() {
                return Err("malformed toml must fail parsing".into());
            }
            Ok("toml and json round-trip and validate".into())
        },
    )
}
