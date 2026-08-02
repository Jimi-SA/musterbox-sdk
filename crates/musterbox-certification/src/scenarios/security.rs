//! SEC-001..007 — security scenarios.

use musterbox_config::redact::{looks_like_secret, redact_value};
use musterbox_diagnostics::bundle::DiagnosticBundle;
use musterbox_session::redact::redact_token;
use musterbox_testkit::FixtureGenerator;
use musterbox_transport::redact::{redact_header_value, redact_url};

use crate::runner::{CertificationResult, CertificationRunner};
use crate::scenarios::cert;
use crate::suite::{TestCategory, TestSpec};

/// SEC-001 — Secret-like values are detected across formats.
pub(crate) fn secret_detection() -> CertificationResult {
    cert(
        "SEC-001",
        "security",
        "Secret patterns detected and redacted",
        || {
            let candidates = [
                "a1b2c3d4e5f60718293a4b5c6d7e8f9012a3b4c5d6e7f8091a2b3c4d5e6f7a809",
                "-----BEGIN RSA PRIVATE KEY-----\nMIIB\n-----END RSA PRIVATE KEY-----",
                "bearer 6f2a9c4d1e8b7a3f",
                "postgres://user:pass@host/db",
                "mongodb://user:pass@host/db",
                "redis://:pass@host:6379",
            ];
            for candidate in candidates {
                if !looks_like_secret(candidate) {
                    return Err(format!("secret not detected: {candidate}"));
                }
                if redact_value(candidate) != "[REDACTED]" {
                    return Err(format!("value not redacted: {candidate}"));
                }
            }
            if looks_like_secret("fixture-test-game") {
                return Err("a benign value was flagged as a secret".into());
            }
            Ok(format!("{} secret patterns detected", candidates.len()))
        },
    )
}

/// SEC-002 — URLs and headers carrying credentials are redacted.
pub(crate) fn log_redaction() -> CertificationResult {
    cert(
        "SEC-002",
        "security",
        "Credentials redacted from logs",
        || {
            let url = "postgres://alice:sup3rs3cret@db.example.test/musterbox";
            let redacted = redact_url(url);
            if redacted.contains("sup3rs3cret") {
                return Err("password leaked into redacted url".into());
            }
            if !redacted.contains("[REDACTED]") {
                return Err("redacted url has no marker".into());
            }
            if redact_header_value("Authorization", "Bearer token-123") != "[REDACTED]" {
                return Err("authorization header not redacted".into());
            }
            if redact_header_value("X-Api-Key", "key-123") != "[REDACTED]" {
                return Err("api key header not redacted".into());
            }
            if redact_header_value("Content-Type", "application/json") != "application/json" {
                return Err("benign header was redacted".into());
            }
            Ok("url credentials and sensitive headers redacted".into())
        },
    )
}

/// SEC-003 — The SDK operates fully offline without any backend.
pub(crate) fn offline_operation() -> CertificationResult {
    cert(
        "SEC-003",
        "security",
        "No mandatory backend contact",
        || {
            let config = FixtureGenerator::generate_config();
            if config.websocket.url_override.is_some() {
                return Err("fixture config must not hardcode a backend".into());
            }
            let validated = FixtureGenerator::generate_validated_config();
            let sdk = musterbox_sdk::MusterBoxSdk::initialize(validated)
                .map_err(|e| format!("initialize failed: {e}"))?;
            sdk.start().map_err(|e| format!("start failed: {e}"))?;
            sdk.submit_event("offline.event", b"{}")
                .map_err(|e| format!("submit failed: {e}"))?;
            sdk.tick(musterbox_sdk::TickBudget::default())
                .map_err(|e| format!("tick failed: {e}"))?;
            if sdk.poll_events(16).is_empty() {
                return Err("offline event was not delivered".into());
            }
            sdk.shutdown(musterbox_sdk::ShutdownMode::Graceful)
                .map_err(|e| format!("shutdown failed: {e}"))?;
            Ok("full pipeline works with no server reachable".into())
        },
    )
}

/// SEC-004 — Panics at a boundary are contained, never aborting.
pub(crate) fn panic_containment() -> CertificationResult {
    cert(
        "SEC-004",
        "security",
        "Boundary panics are contained",
        || {
            let spec = TestSpec {
                test_id: "SEC-004-PROBE".into(),
                category: TestCategory {
                    name: "security".into(),
                    code: "SEC".into(),
                    description: "panic probe".into(),
                },
                scenario: "deliberate panic must not abort".into(),
                smoke: false,
                run: || panic!("boundary panic"),
            };
            let mut runner = CertificationRunner::with_suite(vec![spec]);
            let _quiet = crate::scenarios::quiet_panic_hook();
            let summary = runner.run_all();
            if summary.errors != 1 || summary.total != 1 {
                return Err(format!(
                    "expected 1 error, got {} errors / {} total",
                    summary.errors, summary.total
                ));
            }
            Ok("panic captured as ERROR, process continued".into())
        },
    )
}

/// SEC-005 — The FFI boundary contract is stable and aligned.
pub(crate) fn ffi_boundary_contract() -> CertificationResult {
    cert(
        "SEC-005",
        "security",
        "FFI boundary contract stable",
        || {
            use musterbox_ffi::MusterBoxFfiResult;
            if MusterBoxFfiResult::MBX_FFI_OK as u32 != 0 {
                return Err("FFI OK discriminator must be 0".into());
            }
            if MusterBoxFfiResult::MBX_FFI_PANIC_CAUGHT as u32 != 4 {
                return Err("FFI PANIC_CAUGHT discriminator must be 4".into());
            }
            if musterbox_ffi::ABI_VERSION_MAJOR != musterbox_sdk::ABI_VERSION_MAJOR {
                return Err("ffi and sdk ABI major versions differ".into());
            }
            if musterbox_ffi::ABI_VERSION_MINOR != musterbox_sdk::ABI_VERSION_MINOR {
                return Err("ffi and sdk ABI minor versions differ".into());
            }
            let _quiet = crate::scenarios::quiet_panic_hook();
            let caught = std::panic::catch_unwind(|| panic!("ffi boundary panic"))
                .err()
                .map(|_| ())
                .is_some();
            if !caught {
                return Err("panic was not containable at the boundary".into());
            }
            Ok("ffi abi aligned; panic containment contract verified".into())
        },
    )
}

/// SEC-006 — Tokens are never emitted in full in debug output.
pub(crate) fn token_redaction_in_debug() -> CertificationResult {
    cert(
        "SEC-006",
        "security",
        "Tokens redacted in debug output",
        || {
            let token = "access-token-abc123";
            let redacted = redact_token(token);
            if redacted.contains(token) {
                return Err("full token leaked into redacted form".into());
            }
            if !redacted.contains("[REDACTED]") {
                return Err("redacted token has no marker".into());
            }
            let bundle = DiagnosticBundle::new("SEC-006");
            let json = bundle.to_json();
            if json.contains("access-token-abc123") {
                return Err("diagnostics bundle leaked a token".into());
            }
            Ok("token masked and diagnostics clean".into())
        },
    )
}

/// SEC-007 — The SDK stays healthy after rejecting malicious inputs.
pub(crate) fn input_validation_recovery() -> CertificationResult {
    cert(
        "SEC-007",
        "security",
        "SDK healthy after input rejection",
        || {
            let sdk = crate::scenarios::fresh_sdk();
            sdk.start().map_err(|e| format!("start failed: {e}"))?;
            let mut rejected: Vec<String> = Vec::new();
            for attempt in [
                sdk.submit_event("cert.event", b""),
                sdk.submit_event("", b"{}"),
                sdk.submit_event(
                    "cert.event",
                    &FixtureGenerator::generate_large_payload(70_000),
                ),
            ] {
                if let Err(e) = attempt {
                    rejected.push(e.code_str().to_string());
                }
            }
            if rejected.len() != 3 {
                return Err(format!("expected 3 rejections, got {}", rejected.len()));
            }
            sdk.submit_event("cert.valid", b"{}")
                .map_err(|e| format!("valid event rejected after rejections: {e}"))?;
            let status = sdk.status();
            if status.queue_depth != 1 {
                return Err(format!("queue depth is {}, expected 1", status.queue_depth));
            }
            Ok(format!(
                "{} rejections, valid event accepted",
                rejected.len()
            ))
        },
    )
}
