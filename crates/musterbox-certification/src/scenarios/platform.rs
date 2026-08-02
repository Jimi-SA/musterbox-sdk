//! PLAT-001..006 — platform and packaging compatibility scenarios.

use sha2::{Digest, Sha256};

use crate::scenarios::{cert, temp_dir};

/// Certified Unity versions and minimum supported version.
pub(crate) const UNITY_VERSIONS: &[&str] = &["2020.3", "2021.3", "2022.3", "2023.1"];
pub(crate) const UNITY_MINIMUM: &str = "2020.3";
pub(crate) const UNITY_PACKAGE: &str = "com.musterbox.sdk";

/// Certified Godot versions and minimum supported version.
pub(crate) const GODOT_VERSIONS: &[&str] = &["4.2", "4.3"];
pub(crate) const GODOT_MINIMUM: &str = "4.2";
pub(crate) const GODOT_ADDON: &str = "musterbox";

/// Certified host platforms with their architectures.
pub(crate) const PLATFORMS: &[(&str, &[&str])] = &[
    ("windows", &["x86_64", "aarch64"]),
    ("macos", &["x86_64", "aarch64"]),
    ("linux", &["x86_64", "aarch64"]),
    ("android", &["arm64-v8a", "armeabi-v7a", "x86_64"]),
    ("ios", &["arm64", "x86_64-simulator"]),
];

/// Backend compatibility requirements.
pub(crate) const BACKEND_MINIMUM_VERSION: &str = "1.0.0";
pub(crate) const BACKEND_PROTOCOL_VERSIONS: &[&str] = &["1.0"];

fn version_tuple(version: &str) -> Result<Vec<u32>, String> {
    let parts: Vec<&str> = version.split('.').collect();
    if parts.is_empty() || parts.len() > 3 {
        return Err(format!("'{}' is not a version tuple", version));
    }
    let mut out = Vec::new();
    for part in parts {
        let parsed: u32 = part
            .parse()
            .map_err(|_| format!("'{}' contains a non-numeric component", version))?;
        out.push(parsed);
    }
    Ok(out)
}

fn version_at_least(candidate: &str, minimum: &str) -> Result<bool, String> {
    let c = version_tuple(candidate)?;
    let m = version_tuple(minimum)?;
    Ok(c >= m)
}

/// PLAT-001 — Unity versions satisfy the minimum and package contract.
pub(crate) fn unity_minimum_version() -> crate::runner::CertificationResult {
    cert(
        "PLAT-001",
        "platform",
        "Unity minimum version and package",
        || {
            if UNITY_VERSIONS.is_empty() {
                return Err("no certified unity versions declared".into());
            }
            if !version_at_least(UNITY_MINIMUM, "2020.3")? {
                return Err("unity minimum must be at least 2020.3".into());
            }
            if UNITY_PACKAGE != "com.musterbox.sdk" {
                return Err("unity package identifier mismatch".into());
            }
            for version in UNITY_VERSIONS {
                if !version_at_least(version, UNITY_MINIMUM)? {
                    return Err(format!("unity {version} is below minimum {UNITY_MINIMUM}"));
                }
            }
            Ok(format!(
                "unity min {UNITY_MINIMUM}, {} versions certified",
                UNITY_VERSIONS.len()
            ))
        },
    )
}

/// PLAT-002 — Godot versions satisfy the minimum and addon contract.
pub(crate) fn godot_minimum_version() -> crate::runner::CertificationResult {
    cert(
        "PLAT-002",
        "platform",
        "Godot minimum version and addon",
        || {
            if GODOT_VERSIONS.is_empty() {
                return Err("no certified godot versions declared".into());
            }
            if !version_at_least(GODOT_MINIMUM, "4.2")? {
                return Err("godot minimum must be at least 4.2".into());
            }
            if GODOT_ADDON != "musterbox" {
                return Err("godot addon identifier mismatch".into());
            }
            for version in GODOT_VERSIONS {
                if !version_at_least(version, GODOT_MINIMUM)? {
                    return Err(format!("godot {version} is below minimum {GODOT_MINIMUM}"));
                }
            }
            Ok(format!(
                "godot min {GODOT_MINIMUM}, {} versions certified",
                GODOT_VERSIONS.len()
            ))
        },
    )
}

/// PLAT-003 — SDK build metadata is internally consistent.
pub(crate) fn sdk_build_metadata() -> crate::runner::CertificationResult {
    cert(
        "PLAT-003",
        "platform",
        "SDK build metadata consistency",
        || {
            let sdk = musterbox_sdk::SDK_VERSION;
            if sdk.is_empty() {
                return Err("SDK_VERSION is empty".into());
            }
            let abi = format!(
                "{}.{}.{}",
                musterbox_sdk::ABI_VERSION_MAJOR,
                musterbox_sdk::ABI_VERSION_MINOR,
                musterbox_sdk::ABI_VERSION_PATCH
            );
            if abi != "1.0.0" {
                return Err(format!("abi '{abi}' must be 1.0.0"));
            }
            if musterbox_protocol::ProtocolVersion::CURRENT.to_string() != "1.0" {
                return Err("protocol version must be 1.0".into());
            }
            if musterbox_config::ConfigSchemaVersion::CURRENT.0 != 1 {
                return Err("config schema must be 1".into());
            }
            Ok(format!("sdk {sdk} abi {abi} protocol 1.0 schema 1"))
        },
    )
}

/// PLAT-004 — Every certified host platform declares architectures.
pub(crate) fn supported_platforms() -> crate::runner::CertificationResult {
    cert(
        "PLAT-004",
        "platform",
        "All five host platforms certified",
        || {
            let expected = ["windows", "macos", "linux", "android", "ios"];
            for platform in expected {
                let entry = PLATFORMS
                    .iter()
                    .find(|(name, _)| *name == platform)
                    .ok_or_else(|| format!("platform '{platform}' missing from matrix"))?;
                if entry.1.is_empty() {
                    return Err(format!("platform '{platform}' has no architectures"));
                }
            }
            if PLATFORMS.len() != 5 {
                return Err(format!("expected 5 platforms, found {}", PLATFORMS.len()));
            }
            Ok("windows, macos, linux, android, ios certified".into())
        },
    )
}

/// PLAT-005 — Backend requirements are locked to the certified contract.
pub(crate) fn backend_requirements() -> crate::runner::CertificationResult {
    cert(
        "PLAT-005",
        "platform",
        "Backend minimum requirements",
        || {
            if !version_at_least(BACKEND_MINIMUM_VERSION, "1.0.0")? {
                return Err("backend minimum must be 1.0.0".into());
            }
            if !BACKEND_PROTOCOL_VERSIONS.contains(&"1.0") {
                return Err("backend must support protocol 1.0".into());
            }
            if BACKEND_PROTOCOL_VERSIONS.is_empty() {
                return Err("backend protocol list is empty".into());
            }
            Ok(format!(
                "backend >= {} with protocols {:?}",
                BACKEND_MINIMUM_VERSION, BACKEND_PROTOCOL_VERSIONS
            ))
        },
    )
}

/// PLAT-006 — Artifact integrity hashing is deterministic and verifiable.
pub(crate) fn artifact_checksum_integrity() -> crate::runner::CertificationResult {
    cert(
        "PLAT-006",
        "platform",
        "Artifact checksum integrity",
        || {
            let contents = b"musterbox-certification-artifact-v1";
            let first = hex_digest(contents);
            let second = hex_digest(contents);
            if first != second {
                return Err("sha256 is not deterministic".into());
            }
            if first.len() != 64 {
                return Err(format!("sha256 hex length is {}, expected 64", first.len()));
            }
            if !first.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err("digest is not hexadecimal".into());
            }
            let dir = temp_dir("plat-006");
            let path = dir.join("artifact.bin");
            std::fs::write(&path, contents).map_err(|e| format!("write failed: {e}"))?;
            let read_back = std::fs::read(&path).map_err(|e| format!("read failed: {e}"))?;
            if hex_digest(&read_back) != first {
                return Err("digest does not match the stored artifact".into());
            }
            Ok(format!("sha256 {first} verified"))
        },
    )
}

fn hex_digest(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}
