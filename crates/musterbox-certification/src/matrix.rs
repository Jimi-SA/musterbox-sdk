//! Compatibility matrix generation.
//!
//! The matrix records every compatibility contract certified by the
//! certification suite: engine versions, host platforms, backend
//! requirements, and the certification outcome itself.

use std::collections::BTreeMap;

use chrono::Utc;
use serde::{Deserialize, Serialize};

use crate::scenarios::platform::{
    BACKEND_MINIMUM_VERSION, BACKEND_PROTOCOL_VERSIONS, BEVY_CRATE, BEVY_MINIMUM, BEVY_VERSIONS,
    COCOS_MINIMUM, COCOS_PACKAGE, COCOS_VERSIONS, DEFOLD_MINIMUM, DEFOLD_PACKAGE, DEFOLD_VERSIONS,
    GODOT_ADDON, GODOT_MINIMUM, GODOT_VERSIONS, JS_ENGINE_VERSIONS, JS_MINIMUM, JS_PACKAGE,
    PLATFORMS, UNITY_MINIMUM, UNITY_PACKAGE, UNITY_VERSIONS, UNREAL_MINIMUM, UNREAL_PACKAGE,
    UNREAL_VERSIONS,
};
use crate::verdict::CertificationVerdict;
use crate::{CERTIFICATION_TEST_COUNT, MATRIX_VERSION};

/// Certified engine version ranges.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineEntry {
    /// Certified version strings.
    pub versions: Vec<String>,
    /// Minimum supported version.
    pub minimum: String,
    /// Package / addon identifier when applicable.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub package: Option<String>,
    /// Addon identifier when applicable.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub addon: Option<String>,
}

/// Certified host platform.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlatformEntry {
    /// Supported architectures for the platform.
    pub architectures: Vec<String>,
}

/// Certification totals snapshot.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CertificationTotals {
    /// Declared suite size.
    pub total: usize,
    /// Tests that passed.
    pub passed: usize,
    /// Tests that failed.
    pub failed: usize,
    /// Tests that errored.
    pub errors: usize,
    /// Tests skipped.
    pub skipped: usize,
    /// Derived verdict.
    pub verdict: CertificationVerdict,
}

/// The full compatibility matrix document.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CertificationMatrix {
    /// Matrix schema version.
    pub matrix_version: String,
    /// Generation timestamp (RFC 3339).
    pub generated_at: String,
    /// SDK version under certification.
    pub sdk_version: String,
    /// Protocol version negotiated.
    pub protocol_version: String,
    /// Configuration schema version.
    pub config_schema_version: u32,
    /// FFI ABI version.
    pub ffi_abi_version: String,
    /// Certified engines.
    pub engines: BTreeMap<String, EngineEntry>,
    /// Certified host platforms.
    pub platforms: BTreeMap<String, PlatformEntry>,
    /// Backend requirements.
    pub backend: BackendRequirements,
    /// Certification outcome.
    pub certification: CertificationTotals,
    /// Known limitations that do not block certification.
    pub known_limitations: Vec<String>,
}

/// Backend compatibility requirements.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackendRequirements {
    /// Minimum backend version.
    pub minimum_version: String,
    /// Protocol versions the backend must speak.
    pub protocol_versions: Vec<String>,
}

/// Generates the compatibility matrix for a certification run.
///
/// The `sdk_version` is supplied by the caller (the release pipeline pins
/// the version under certification).
#[must_use]
pub fn generate_compatibility_matrix(
    summary: &crate::runner::CertificationSummary,
    sdk_version: &str,
) -> CertificationMatrix {
    let mut engines = BTreeMap::new();
    engines.insert(
        "unity".to_string(),
        EngineEntry {
            versions: UNITY_VERSIONS.iter().map(|v| (*v).to_string()).collect(),
            minimum: UNITY_MINIMUM.to_string(),
            package: Some(UNITY_PACKAGE.to_string()),
            addon: None,
        },
    );
    engines.insert(
        "godot".to_string(),
        EngineEntry {
            versions: GODOT_VERSIONS.iter().map(|v| (*v).to_string()).collect(),
            minimum: GODOT_MINIMUM.to_string(),
            package: None,
            addon: Some(GODOT_ADDON.to_string()),
        },
    );
    engines.insert(
        "js".to_string(),
        EngineEntry {
            versions: JS_ENGINE_VERSIONS
                .iter()
                .map(|v| (*v).to_string())
                .collect(),
            minimum: JS_MINIMUM.to_string(),
            package: Some(JS_PACKAGE.to_string()),
            addon: None,
        },
    );
    engines.insert(
        "cocos".to_string(),
        EngineEntry {
            versions: COCOS_VERSIONS.iter().map(|v| (*v).to_string()).collect(),
            minimum: COCOS_MINIMUM.to_string(),
            package: Some(COCOS_PACKAGE.to_string()),
            addon: None,
        },
    );
    engines.insert(
        "unreal".to_string(),
        EngineEntry {
            versions: UNREAL_VERSIONS.iter().map(|v| (*v).to_string()).collect(),
            minimum: UNREAL_MINIMUM.to_string(),
            package: Some(UNREAL_PACKAGE.to_string()),
            addon: None,
        },
    );
    engines.insert(
        "defold".to_string(),
        EngineEntry {
            versions: DEFOLD_VERSIONS.iter().map(|v| (*v).to_string()).collect(),
            minimum: DEFOLD_MINIMUM.to_string(),
            package: Some(DEFOLD_PACKAGE.to_string()),
            addon: None,
        },
    );
    engines.insert(
        "bevy".to_string(),
        EngineEntry {
            versions: BEVY_VERSIONS.iter().map(|v| (*v).to_string()).collect(),
            minimum: BEVY_MINIMUM.to_string(),
            package: Some(BEVY_CRATE.to_string()),
            addon: None,
        },
    );

    let mut platforms = BTreeMap::new();
    for (name, architectures) in PLATFORMS {
        platforms.insert(
            (*name).to_string(),
            PlatformEntry {
                architectures: architectures.iter().map(|a| (*a).to_string()).collect(),
            },
        );
    }

    let backend = BackendRequirements {
        minimum_version: BACKEND_MINIMUM_VERSION.to_string(),
        protocol_versions: BACKEND_PROTOCOL_VERSIONS
            .iter()
            .map(|v| (*v).to_string())
            .collect(),
    };

    CertificationMatrix {
        matrix_version: MATRIX_VERSION.to_string(),
        generated_at: Utc::now().to_rfc3339(),
        sdk_version: sdk_version.to_string(),
        protocol_version: "1.0".to_string(),
        config_schema_version: 1,
        ffi_abi_version: format!(
            "{}.{}.{}",
            musterbox_sdk::ABI_VERSION_MAJOR,
            musterbox_sdk::ABI_VERSION_MINOR,
            musterbox_sdk::ABI_VERSION_PATCH
        ),
        engines,
        platforms,
        backend,
        certification: CertificationTotals {
            total: CERTIFICATION_TEST_COUNT,
            passed: summary.passed,
            failed: summary.failed,
            errors: summary.errors,
            skipped: summary.skipped,
            verdict: summary.verdict,
        },
        known_limitations: vec![
            "WebSocket connectivity requires a network connection and is not exercised by the offline certification suite".to_string(),
            "Unity and Godot adapter packages are verified by contract; interactive engine runs require on-device validation".to_string(),
            "Web adapters (browser JS/TS/React/Vue, Godot HTML5, Cocos Creator web) are smoke-tested in Chromium via Playwright headless shell; Firefox/Safari import-map behavior is untested".to_string(),
            "Unreal adapter (24A) is verified by structural/boundary gates and contract; full UBT compilation and interactive runs require an Unreal Engine install".to_string(),
            "Defold adapter (27A/27D) is verified by structural/boundary gates, the Lua harness, and contract; full compilation requires the Defold build server (ADR-094/095)".to_string(),
            "Backend-side behaviors are validated against the protocol contract rather than a live server".to_string(),
        ],
    }
}

/// Generates the declared compatibility matrix without executing the suite.
///
/// Used by the standalone matrix script; the declared totals reflect the
/// certified contract (a full run that must pass every test). The release
/// pipeline regenerates the matrix from a live run via
/// [`generate_compatibility_matrix`].
#[must_use]
pub fn generate_declared_matrix(sdk_version: &str) -> CertificationMatrix {
    let summary = crate::runner::CertificationSummary {
        total: CERTIFICATION_TEST_COUNT,
        passed: CERTIFICATION_TEST_COUNT,
        failed: 0,
        skipped: 0,
        errors: 0,
        duration_ms: 0,
        results: Vec::new(),
        verdict: CertificationVerdict::ProductionReady,
    };
    generate_compatibility_matrix(&summary, sdk_version)
}
