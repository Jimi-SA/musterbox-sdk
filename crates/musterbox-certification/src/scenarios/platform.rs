//! PLAT-001..008 — platform and packaging compatibility scenarios.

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

/// Certified JS/TS web SDK baseline: import-map + ES2020 web platform floor.
/// Smoke-tested on Chromium (Playwright headless shell 151) and Node 20+.
pub(crate) const JS_ENGINE_VERSIONS: &[&str] = &["Chromium 89+", "Firefox 108+", "Safari 16.4+"];
pub(crate) const JS_MINIMUM: &str = "ES2020";
pub(crate) const JS_PACKAGE: &str = "@musterbox/sdk-js";

/// Certified Cocos Creator web versions (3.8.8 verified) and minimum.
pub(crate) const COCOS_VERSIONS: &[&str] = &["3.8"];
pub(crate) const COCOS_MINIMUM: &str = "3.8";
pub(crate) const COCOS_PACKAGE: &str = "@musterbox/cocos";

/// Certified Unreal Engine versions and minimum supported version. The
/// Unreal adapter (24A) targets UE 5.3 minimum / 5.4 reference; it is
/// verified by structural/boundary gates and contract, with full UBT
/// compilation and interactive runs requiring an Unreal Engine install.
pub(crate) const UNREAL_VERSIONS: &[&str] = &["5.3", "5.4"];
pub(crate) const UNREAL_MINIMUM: &str = "5.3";
pub(crate) const UNREAL_PACKAGE: &str = "MusterBox";

/// Certified Defold versions and minimum supported version. The Defold
/// adapter (27A/27B) targets Defold 1.6.5 minimum (LuaJIT 2.1 native /
/// vanilla Lua 5.1 HTML5); it is verified by structural/boundary gates,
/// the Lua harness, and contract — full compilation requires the Defold
/// build server (ADR-094/095). The `1.7.x`/`1.8.x` entries are version
/// lines, not tuples, so only `DEFOLD_MINIMUM` participates in ordering
/// checks.
pub(crate) const DEFOLD_VERSIONS: &[&str] = &["1.6.5", "1.7.x", "1.8.x"];
pub(crate) const DEFOLD_MINIMUM: &str = "1.6.5";
pub(crate) const DEFOLD_PACKAGE: &str = "musterbox-defold-1.0.0";

/// Certified Bevy versions and minimum supported version. The Bevy adapter
/// links the certified Rust crates directly (no FFI boundary), so the
/// engine floor is the `bevy_app`/`bevy_ecs` dependency line.
pub(crate) const BEVY_VERSIONS: &[&str] = &["0.19"];
pub(crate) const BEVY_MINIMUM: &str = "0.19";
pub(crate) const BEVY_CRATE: &str = "musterbox-bevy";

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
            if abi != "1.2.0" {
                return Err(format!("abi '{abi}' must be 1.2.0"));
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

/// PLAT-007 — Defold versions satisfy the minimum and package contract.
pub(crate) fn defold_minimum_version() -> crate::runner::CertificationResult {
    cert(
        "PLAT-007",
        "platform",
        "Defold minimum version and package",
        || {
            if DEFOLD_VERSIONS.is_empty() {
                return Err("no certified defold versions declared".into());
            }
            if !version_at_least(DEFOLD_MINIMUM, "1.6.5")? {
                return Err("defold minimum must be at least 1.6.5".into());
            }
            if DEFOLD_PACKAGE != "musterbox-defold-1.0.0" {
                return Err("defold package identifier mismatch".into());
            }
            Ok(format!(
                "defold min {DEFOLD_MINIMUM}, {} version lines certified",
                DEFOLD_VERSIONS.len()
            ))
        },
    )
}

/// PLAT-008 — Bevy versions satisfy the minimum and crate contract.
pub(crate) fn bevy_minimum_version() -> crate::runner::CertificationResult {
    cert(
        "PLAT-008",
        "platform",
        "Bevy minimum version and crate",
        || {
            if BEVY_VERSIONS.is_empty() {
                return Err("no certified bevy versions declared".into());
            }
            if BEVY_MINIMUM != "0.19" {
                return Err("bevy minimum must be 0.19".into());
            }
            if BEVY_CRATE != "musterbox-bevy" {
                return Err("bevy crate identifier mismatch".into());
            }
            Ok(format!(
                "bevy min {BEVY_MINIMUM}, {} versions certified",
                BEVY_VERSIONS.len()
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
