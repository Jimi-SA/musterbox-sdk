//! INST-001..004 — SDK installation and identity scenarios.

use musterbox_config::{UnvalidatedConfig, ValidationMode};
use musterbox_diagnostics::bundle::DiagnosticBundle;
use musterbox_event_plane::StateMachine;
use musterbox_protocol::ProtocolVersion;
use musterbox_sdk::MusterBoxSdk;
use musterbox_testkit::FixtureGenerator;
use musterbox_transport::RetryPolicy;

use crate::scenarios::cert;

/// INST-001 — The SDK exposes a stable identity and initializes from a
/// validated configuration.
pub(crate) fn sdk_identity_and_initialization() -> crate::runner::CertificationResult {
    cert(
        "INST-001",
        "installation",
        "SDK identity constants and clean initialization",
        || {
            if musterbox_sdk::SDK_VERSION.is_empty() {
                return Err("SDK_VERSION constant is empty".into());
            }
            if musterbox_sdk::ABI_VERSION_MAJOR != 1 {
                return Err("ABI major version is not 1".into());
            }
            let current = ProtocolVersion::CURRENT;
            if current.major != 1 || current.minor != 0 {
                return Err("current protocol version is not 1.0".into());
            }
            let sdk = MusterBoxSdk::initialize(FixtureGenerator::generate_validated_config())
                .map_err(|e| format!("initialization failed: {e}"))?;
            if !matches!(
                sdk.status().lifecycle,
                musterbox_sdk::SdkLifecycleState::Uninitialized
            ) {
                return Err("fresh SDK is not in the uninitialized lifecycle state".into());
            }
            Ok(format!(
                "sdk {} abi {}.{}.{} protocol {}.{}",
                musterbox_sdk::SDK_VERSION,
                musterbox_sdk::ABI_VERSION_MAJOR,
                musterbox_sdk::ABI_VERSION_MINOR,
                musterbox_sdk::ABI_VERSION_PATCH,
                current.major,
                current.minor
            ))
        },
    )
}

/// INST-002 — Every required internal crate is present and operational.
pub(crate) fn required_internal_crates() -> crate::runner::CertificationResult {
    cert(
        "INST-002",
        "installation",
        "All required internal crates present",
        || {
            let _config = FixtureGenerator::generate_config();
            let validated = UnvalidatedConfig::new(FixtureGenerator::generate_config())
                .validate(ValidationMode::Standard)
                .map_err(|r| {
                    format!(
                        "config validation produced {} diagnostics",
                        r.diagnostics.len()
                    )
                })?;
            let _ = ProtocolVersion::CURRENT;
            let _ = RetryPolicy::default();
            let _ = StateMachine::new();
            let _bundle = DiagnosticBundle::new("INST-002");
            let _sdk = MusterBoxSdk::initialize(validated)
                .map_err(|e| format!("sdk initialization failed: {e}"))?;
            if musterbox_sdk::ABI_VERSION_MAJOR != 1 {
                return Err("ffi ABI major version mismatch".into());
            }
            Ok(
                "sdk, config, testkit, diagnostics, event-plane, session, transport, protocol, ffi"
                    .into(),
            )
        },
    )
}

/// INST-003 — Version constants are self-consistent and semver-parseable.
pub(crate) fn version_alignment() -> crate::runner::CertificationResult {
    cert(
        "INST-003",
        "installation",
        "Version constants are aligned",
        || {
            let sdk_version = musterbox_sdk::SDK_VERSION;
            let parts: Vec<&str> = sdk_version.split('.').collect();
            if parts.len() != 3
                || parts
                    .iter()
                    .any(|p| p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()))
            {
                return Err(format!("sdk version '{sdk_version}' is not valid semver"));
            }
            if musterbox_config::ConfigSchemaVersion::CURRENT.0 != 1 {
                return Err("config schema version is not 1".into());
            }
            if ProtocolVersion::CURRENT.to_string() != "1.0" {
                return Err("protocol version string is not '1.0'".into());
            }
            let abi = format!(
                "{}.{}.{}",
                musterbox_sdk::ABI_VERSION_MAJOR,
                musterbox_sdk::ABI_VERSION_MINOR,
                musterbox_sdk::ABI_VERSION_PATCH
            );
            if abi != "1.2.0" {
                return Err(format!("ffi ABI version is '{abi}', expected 1.2.0"));
            }
            Ok(format!("sdk {sdk_version} protocol 1.0 schema 1 abi 1.2.0"))
        },
    )
}

/// INST-004 — The configuration contract contains every required section.
pub(crate) fn configuration_contract() -> crate::runner::CertificationResult {
    cert(
        "INST-004",
        "installation",
        "Configuration contract completeness",
        || {
            let config = FixtureGenerator::generate_config();
            if config.schema_version != 1 {
                return Err("schema_version is not 1".into());
            }
            if config.game.game_id.is_empty() {
                return Err("game.game_id is empty".into());
            }
            if config.sdk.event_queue_capacity == 0 {
                return Err("sdk.event_queue_capacity is zero".into());
            }
            if config.events.batch_size == 0 || config.events.flush_interval_ms == 0 {
                return Err("events section is incomplete".into());
            }
            if config.websocket.connect_timeout_ms == 0
                || config.websocket.heartbeat_interval_ms == 0
            {
                return Err("websocket section is incomplete".into());
            }
            if config.session.token_refresh_threshold_percent == 0 {
                return Err("session section is incomplete".into());
            }
            if config.transport.request_timeout_ms == 0 {
                return Err("transport section is incomplete".into());
            }
            if !config.diagnostics.enabled && config.diagnostics.include_engine_info {
                return Err("diagnostics section is inconsistent".into());
            }
            let result = config.validate(ValidationMode::Standard);
            if result.has_errors() {
                return Err(format!(
                    "fixture config fails validation: {} errors",
                    result.errors().len()
                ));
            }
            Ok("game, sdk, events, websocket, session, transport, diagnostics present".into())
        },
    )
}
