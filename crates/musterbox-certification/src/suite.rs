//! Certification suite definition and default registration.

/// A certification category and the scenarios it contains.
#[derive(Debug, Clone)]
pub struct TestCategory {
    /// Machine-readable name, e.g. `network`.
    pub name: String,
    /// Category code used in test ids, e.g. `NET`.
    pub code: String,
    /// Human-readable description.
    pub description: String,
}

/// A single registered certification scenario.
#[derive(Debug, Clone)]
pub struct TestSpec {
    /// Stable test identifier, e.g. `NET-001`.
    pub test_id: String,
    /// The category this test belongs to.
    pub category: TestCategory,
    /// Human-readable scenario description.
    pub scenario: String,
    /// Whether this test is part of the fast smoke subset.
    pub smoke: bool,
    /// The deterministic test body.
    pub run: fn() -> crate::runner::CertificationResult,
}

fn spec(
    test_id: &str,
    category: TestCategory,
    scenario: &str,
    smoke: bool,
    run: fn() -> crate::runner::CertificationResult,
) -> TestSpec {
    TestSpec {
        test_id: test_id.to_string(),
        category,
        scenario: scenario.to_string(),
        smoke,
        run,
    }
}

fn category(name: &str, code: &str, description: &str) -> TestCategory {
    TestCategory {
        name: name.to_string(),
        code: code.to_string(),
        description: description.to_string(),
    }
}

/// Registers the complete certification suite (54 tests, 9 categories).
#[must_use]
pub fn default_suite() -> Vec<TestSpec> {
    let installation = category(
        "installation",
        "INST",
        "SDK installation and identity verification",
    );
    let lifecycle = category("lifecycle", "LIFE", "SDK lifecycle correctness");
    let network = category("network", "NET", "Network resilience");
    let session = category("session", "SESS", "Session and authentication");
    let events = category("events", "EVT", "Event pipeline integrity");
    let protocol = category("protocol", "PROT", "Protocol and compatibility");
    let platform = category("platform", "PLAT", "Platform and packaging");
    let config = category("config", "CONF", "Configuration contract");
    let security = category("security", "SEC", "Security and containment");

    vec![
        spec(
            "INST-001",
            installation.clone(),
            "SDK identity constants and clean initialization",
            true,
            crate::scenarios::installation::sdk_identity_and_initialization,
        ),
        spec(
            "INST-002",
            installation.clone(),
            "All required internal crates present",
            false,
            crate::scenarios::installation::required_internal_crates,
        ),
        spec(
            "INST-003",
            installation.clone(),
            "Version constants are aligned",
            false,
            crate::scenarios::installation::version_alignment,
        ),
        spec(
            "INST-004",
            installation,
            "Configuration contract completeness",
            false,
            crate::scenarios::installation::configuration_contract,
        ),
        spec(
            "LIFE-001",
            lifecycle.clone(),
            "Full lifecycle transition sequence",
            true,
            crate::scenarios::lifecycle::full_lifecycle,
        ),
        spec(
            "LIFE-002",
            lifecycle.clone(),
            "Duplicate start rejected",
            false,
            crate::scenarios::lifecycle::duplicate_start_rejected,
        ),
        spec(
            "LIFE-003",
            lifecycle.clone(),
            "Commands rejected before start",
            false,
            crate::scenarios::lifecycle::command_rejected_before_start,
        ),
        spec(
            "LIFE-004",
            lifecycle.clone(),
            "Graceful shutdown drains queued work",
            false,
            crate::scenarios::lifecycle::graceful_shutdown_drains,
        ),
        spec(
            "LIFE-005",
            lifecycle,
            "Immediate shutdown stops promptly",
            false,
            crate::scenarios::lifecycle::immediate_shutdown_stops,
        ),
        spec(
            "NET-001",
            network.clone(),
            "Retryable vs non-retryable classification",
            true,
            crate::scenarios::network::retry_classification,
        ),
        spec(
            "NET-002",
            network.clone(),
            "Retry attempts bounded by policy",
            false,
            crate::scenarios::network::retry_exhaustion_limits,
        ),
        spec(
            "NET-003",
            network.clone(),
            "Idempotency key stability and uniqueness",
            false,
            crate::scenarios::network::idempotency_keys,
        ),
        spec(
            "NET-004",
            network.clone(),
            "Rate-limit backoff applied",
            false,
            crate::scenarios::network::rate_limit_backoff,
        ),
        spec(
            "NET-005",
            network,
            "Endpoint resolution with safe overrides",
            false,
            crate::scenarios::network::endpoint_resolution_safety,
        ),
        spec(
            "SESS-001",
            session.clone(),
            "Session establishment and retrieval",
            true,
            crate::scenarios::session::session_lifecycle,
        ),
        spec(
            "SESS-002",
            session.clone(),
            "Refresh replaces expired credentials",
            false,
            crate::scenarios::session::refresh_updates_credentials,
        ),
        spec(
            "SESS-003",
            session.clone(),
            "Refresh coordinator is single-flight",
            false,
            crate::scenarios::session::refresh_single_flight,
        ),
        spec(
            "SESS-004",
            session.clone(),
            "Logout and revocation clear session",
            false,
            crate::scenarios::session::logout_revokes,
        ),
        spec(
            "SESS-005",
            session.clone(),
            "Expired tokens detected and rejected",
            false,
            crate::scenarios::session::token_expiry_detection,
        ),
        spec(
            "SESS-006",
            session,
            "Credential material redacted in debug output",
            false,
            crate::scenarios::session::credential_redaction,
        ),
        spec(
            "EVT-001",
            events.clone(),
            "Event submission accepted with stable id",
            true,
            crate::scenarios::events::event_submission_acceptance,
        ),
        spec(
            "EVT-002",
            events.clone(),
            "Queued events delivered on tick",
            false,
            crate::scenarios::events::queued_event_delivery,
        ),
        spec(
            "EVT-003",
            events.clone(),
            "Event ordering preserved end-to-end",
            false,
            crate::scenarios::events::event_ordering_preserved,
        ),
        spec(
            "EVT-004",
            events.clone(),
            "Invalid payloads rejected",
            false,
            crate::scenarios::events::payload_validation,
        ),
        spec(
            "EVT-005",
            events.clone(),
            "Pipeline backpressure enforced",
            false,
            crate::scenarios::events::pipeline_backpressure,
        ),
        spec(
            "EVT-006",
            events.clone(),
            "Storage journal integrity and claiming",
            false,
            crate::scenarios::events::storage_journal_integrity,
        ),
        spec(
            "EVT-007",
            events,
            "Diagnostic bundle serialization and save",
            false,
            crate::scenarios::events::diagnostics_bundle_capture,
        ),
        spec(
            "PROT-001",
            protocol.clone(),
            "Capability negotiation yields compatibility",
            true,
            crate::scenarios::protocol::capability_negotiation,
        ),
        spec(
            "PROT-002",
            protocol.clone(),
            "Protocol version compatibility rules",
            false,
            crate::scenarios::protocol::version_compatibility,
        ),
        spec(
            "PROT-003",
            protocol.clone(),
            "Partial compatibility detected",
            false,
            crate::scenarios::protocol::partial_compatibility,
        ),
        spec(
            "PROT-004",
            protocol.clone(),
            "Incompatible versions rejected",
            false,
            crate::scenarios::protocol::incompatible_versions,
        ),
        spec(
            "PROT-005",
            protocol.clone(),
            "Message ids and envelope metadata",
            false,
            crate::scenarios::protocol::message_id_and_envelope,
        ),
        spec(
            "PROT-006",
            protocol,
            "Inbound message validation",
            false,
            crate::scenarios::protocol::protocol_message_validation,
        ),
        spec(
            "PLAT-001",
            platform.clone(),
            "Unity minimum version and package",
            true,
            crate::scenarios::platform::unity_minimum_version,
        ),
        spec(
            "PLAT-002",
            platform.clone(),
            "Godot minimum version and addon",
            false,
            crate::scenarios::platform::godot_minimum_version,
        ),
        spec(
            "PLAT-003",
            platform.clone(),
            "SDK build metadata consistency",
            false,
            crate::scenarios::platform::sdk_build_metadata,
        ),
        spec(
            "PLAT-004",
            platform.clone(),
            "All five host platforms certified",
            false,
            crate::scenarios::platform::supported_platforms,
        ),
        spec(
            "PLAT-005",
            platform.clone(),
            "Backend minimum requirements",
            false,
            crate::scenarios::platform::backend_requirements,
        ),
        spec(
            "PLAT-006",
            platform.clone(),
            "Artifact checksum integrity",
            false,
            crate::scenarios::platform::artifact_checksum_integrity,
        ),
        spec(
            "PLAT-007",
            platform.clone(),
            "Defold minimum version and package",
            false,
            crate::scenarios::platform::defold_minimum_version,
        ),
        spec(
            "PLAT-008",
            platform,
            "Bevy minimum version and crate",
            false,
            crate::scenarios::platform::bevy_minimum_version,
        ),
        spec(
            "CONF-001",
            config.clone(),
            "Default configuration is valid",
            true,
            crate::scenarios::config::default_config_valid,
        ),
        spec(
            "CONF-002",
            config.clone(),
            "Warnings surface for risky settings",
            false,
            crate::scenarios::config::warning_detection,
        ),
        spec(
            "CONF-003",
            config.clone(),
            "Invalid configurations rejected",
            false,
            crate::scenarios::config::invalid_config_rejected,
        ),
        spec(
            "CONF-004",
            config.clone(),
            "All validation modes accept valid config",
            false,
            crate::scenarios::config::mode_strictness,
        ),
        spec(
            "CONF-005",
            config.clone(),
            "Secret values redacted in all outputs",
            false,
            crate::scenarios::config::secret_redaction,
        ),
        spec(
            "CONF-006",
            config,
            "TOML and JSON parsing equivalence",
            false,
            crate::scenarios::config::parse_from_formats,
        ),
        spec(
            "SEC-001",
            security.clone(),
            "Secret patterns detected and redacted",
            true,
            crate::scenarios::security::secret_detection,
        ),
        spec(
            "SEC-002",
            security.clone(),
            "Credentials redacted from logs",
            false,
            crate::scenarios::security::log_redaction,
        ),
        spec(
            "SEC-003",
            security.clone(),
            "No mandatory backend contact",
            false,
            crate::scenarios::security::offline_operation,
        ),
        spec(
            "SEC-004",
            security.clone(),
            "Boundary panics are contained",
            false,
            crate::scenarios::security::panic_containment,
        ),
        spec(
            "SEC-005",
            security.clone(),
            "FFI boundary contract stable",
            false,
            crate::scenarios::security::ffi_boundary_contract,
        ),
        spec(
            "SEC-006",
            security.clone(),
            "Tokens redacted in debug output",
            false,
            crate::scenarios::security::token_redaction_in_debug,
        ),
        spec(
            "SEC-007",
            security,
            "SDK healthy after input rejection",
            false,
            crate::scenarios::security::input_validation_recovery,
        ),
    ]
}
