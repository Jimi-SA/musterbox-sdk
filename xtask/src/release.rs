//! Release orchestration for the MusterBox SDK workspace.
//!
//! This module implements the `xtask release` subcommand: a single entry point
//! for cutting a cross-platform SDK release. It validates the requested SemVer
//! version, unifies the workspace version across every crate, updates the
//! changelog, triggers release builds for the installed targets, packages the
//! Unity and Godot adapters, generates SHA-256 checksums, produces the SPDX
//! SBOM via the existing script, and writes the compatibility manifest.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use chrono::Utc;
use semver::Version;
use serde::Serialize;
use toml_edit::{value, DocumentMut, InlineTable, Item, Value};

/// Canonical protocol version. Must match `musterbox-runtime` `PROTOCOL_VERSION`
/// and `musterbox-protocol` `CURRENT_PROTOCOL_VERSION` ("1.0").
const PROTOCOL_VERSION: &str = "1.0";

/// Canonical configuration schema version. Must match `musterbox-config`
/// `ConfigSchemaVersion::CURRENT` (1).
const CONFIG_SCHEMA_VERSION: u32 = 1;

/// Canonical C ABI version. Must match `musterbox-sdk` / `musterbox-ffi`
/// `ABI_VERSION_MAJOR.MINOR.PATCH` ("1.0.0").
const FFI_ABI_VERSION: &str = "1.0.0";

/// The seven release targets produced by the pipeline. Mirrors the build matrix
/// in `.github/workflows/release.yml`.
const SUPPORTED_TARGETS: &[&str] = &[
    "x86_64-unknown-linux-gnu",
    "x86_64-apple-darwin",
    "aarch64-apple-darwin",
    "x86_64-pc-windows-msvc",
    "aarch64-linux-android",
    "aarch64-apple-ios",
    "x86_64-apple-ios",
];

/// Options for a single `xtask release` invocation.
#[derive(Debug, Clone)]
pub struct ReleaseOptions {
    /// Target SemVer version, e.g. "1.0.0".
    pub version: String,
    /// When true, print every operation without modifying files or building.
    pub dry_run: bool,
    /// When true, only (re)generate the compatibility manifest.
    pub manifest_only: bool,
}

/// Runs the release orchestration for the given options.
pub fn run(options: &ReleaseOptions) -> Result<(), String> {
    let version = parse_version(&options.version)?;

    if options.manifest_only {
        println!("=== MusterBox SDK Compatibility Manifest ===");
        println!("Version: {version}");
        return generate_manifest(&version, options.dry_run);
    }

    println!("=== MusterBox SDK Release Orchestration ===");
    println!("Version: {version}");
    println!(
        "Mode:    {}",
        if options.dry_run {
            "DRY-RUN (no files modified, no builds executed)"
        } else {
            "LIVE"
        }
    );

    println!("\n[1/8] Validate version");
    println!("      {version} is a valid SemVer 2.0 version.");

    println!("\n[2/8] Bump workspace version");
    bump_workspace_version(&version, options.dry_run)?;

    println!("\n[3/8] Update CHANGELOG.md");
    update_changelog(&version, options.dry_run)?;

    println!("\n[4/8] Build native artifacts");
    build_artifacts(options.dry_run)?;

    println!("\n[5/8] Package Unity SDK");
    package_unity(&version, options.dry_run)?;

    println!("\n[6/8] Package Godot SDK");
    package_godot(&version, options.dry_run)?;

    println!("\n[7/8] Generate checksums, SBOM, and compatibility manifest");
    generate_checksums(options.dry_run)?;
    generate_sbom(options.dry_run)?;
    generate_manifest(&version, options.dry_run)?;

    println!("\n[8/8] Finalize");
    let prefix = if options.dry_run { "[DRY-RUN] " } else { "" };
    println!("{prefix}Release orchestration complete for v{version}. ");
    println!(
        "{prefix}Publishing is a manual step: review artifacts, then publish the draft release."
    );
    Ok(())
}

/// Validates that `input` is a well-formed SemVer 2.0 version string.
fn parse_version(input: &str) -> Result<Version, String> {
    Version::parse(input).map_err(|err| format!("invalid SemVer version '{input}': {err}"))
}

/// Returns the repository root (the parent of the `xtask` crate directory).
fn repo_root() -> PathBuf {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    match manifest_dir.parent() {
        Some(parent) => parent.to_path_buf(),
        None => manifest_dir.to_path_buf(),
    }
}

/// Collects the `Cargo.toml` paths of every workspace member crate.
fn workspace_member_manifests(root: &Path) -> Result<Vec<PathBuf>, String> {
    let root_toml = root.join("Cargo.toml");
    let content = fs::read_to_string(&root_toml)
        .map_err(|err| format!("failed to read {}: {err}", root_toml.display()))?;
    let doc = content
        .parse::<DocumentMut>()
        .map_err(|err| format!("failed to parse {}: {err}", root_toml.display()))?;

    let mut manifests = Vec::new();
    if let Some(members) = doc["workspace"]["members"].as_array() {
        for member in members {
            if let Some(dir) = member.as_str() {
                let manifest = root.join(dir).join("Cargo.toml");
                if manifest.is_file() {
                    manifests.push(manifest);
                }
            }
        }
    }
    Ok(manifests)
}

/// Updates the unified workspace version. Under the unified versioning strategy
/// (ADR-071) the root `[workspace.package] version` is the single source of
/// truth; member crates inherit it via `version.workspace = true`.
fn bump_workspace_version(version: &Version, dry_run: bool) -> Result<(), String> {
    let root = repo_root();
    let root_toml = root.join("Cargo.toml");
    let manifests = workspace_member_manifests(&root)?;

    if dry_run {
        println!("[DRY-RUN] Would bump the unified workspace version to {version}:");
        println!(
            "          {root_toml} (workspace.package.version)",
            root_toml = root_toml.display()
        );
        for manifest in &manifests {
            println!("          {}", manifest.display());
        }
        return Ok(());
    }

    set_workspace_package_version(&root_toml, version)?;
    for manifest in &manifests {
        unify_member_version(manifest)?;
    }
    println!(
        "Bumped workspace version to {version} across {} manifests.",
        manifests.len() + 1
    );
    Ok(())
}

/// Writes `version` into `[workspace.package] version` of the root manifest.
fn set_workspace_package_version(root_toml: &Path, version: &Version) -> Result<(), String> {
    let content = fs::read_to_string(root_toml)
        .map_err(|err| format!("failed to read {}: {err}", root_toml.display()))?;
    let mut doc = content
        .parse::<DocumentMut>()
        .map_err(|err| format!("failed to parse {}: {err}", root_toml.display()))?;

    doc["workspace"]["package"]["version"] = value(version.to_string());

    fs::write(root_toml, doc.to_string())
        .map_err(|err| format!("failed to write {}: {err}", root_toml.display()))?;
    Ok(())
}

/// Converts an explicit `version = "x.y.z"` on a member crate to
/// `version.workspace = true` so every crate follows the unified version.
fn unify_member_version(manifest: &Path) -> Result<(), String> {
    let content = fs::read_to_string(manifest)
        .map_err(|err| format!("failed to read {}: {err}", manifest.display()))?;
    let mut doc = content
        .parse::<DocumentMut>()
        .map_err(|err| format!("failed to parse {}: {err}", manifest.display()))?;

    if doc["package"]["version"].as_str().is_none() {
        return Ok(());
    }

    let mut inherited = InlineTable::new();
    inherited.insert("workspace", Value::from(true));
    doc["package"]["version"] = Item::Value(Value::InlineTable(inherited));

    fs::write(manifest, doc.to_string())
        .map_err(|err| format!("failed to write {}: {err}", manifest.display()))?;
    println!(
        "      Unified {} to workspace version inheritance",
        manifest.display()
    );
    Ok(())
}

/// Updates `CHANGELOG.md` with a release entry via `generate-changelog.sh`.
fn update_changelog(version: &Version, dry_run: bool) -> Result<(), String> {
    let script = repo_root().join("scripts").join("generate-changelog.sh");
    let command = format!("{} {} --template", script.display(), version);
    if dry_run {
        println!("[DRY-RUN] Would update CHANGELOG.md: {command}");
        return Ok(());
    }
    run_command(&command)
}

/// Lists the installed Rust targets that are part of the release set.
fn installed_targets() -> Vec<String> {
    let mut targets = Vec::new();

    if let Ok(output) = Command::new("rustup")
        .args(["target", "list", "--installed"])
        .output()
    {
        if output.status.success() {
            let text = String::from_utf8_lossy(&output.stdout);
            for line in text.lines() {
                let name = line.split_whitespace().next().unwrap_or_default();
                if !name.is_empty() {
                    targets.push(name.to_string());
                }
            }
        }
    }

    if targets.is_empty() {
        if let Ok(output) = Command::new("rustc").arg("-vV").output() {
            let text = String::from_utf8_lossy(&output.stdout);
            for line in text.lines() {
                if let Some(host) = line.strip_prefix("host:") {
                    targets.push(host.trim().to_string());
                }
            }
        }
    }

    targets
        .into_iter()
        .filter(|target| SUPPORTED_TARGETS.contains(&target.as_str()))
        .collect()
}

/// Triggers a clean release build for every installed release target and copies
/// the produced native libraries into `dist/native/<target>/`.
fn build_artifacts(dry_run: bool) -> Result<(), String> {
    let targets = installed_targets();
    if targets.is_empty() {
        println!("      (no supported release targets installed — skip local builds)");
        return Ok(());
    }

    println!("      Targets available locally: {}", targets.join(", "));
    for target in &targets {
        let command = format!("cargo build --release --target {target} -p musterbox-ffi");
        if dry_run {
            println!("[DRY-RUN] Would build {target}: {command}");
            continue;
        }
        run_command(&command)?;
        copy_native_artifact(target)?;
    }
    Ok(())
}

/// Copies the `musterbox_ffi` native libraries produced for `target` into the
/// distribution directory so packaging scripts can pick them up.
fn copy_native_artifact(target: &str) -> Result<(), String> {
    let root = repo_root();
    let release_dir = root.join("target").join(target).join("release");
    if !release_dir.is_dir() {
        return Ok(());
    }

    let out_dir = root.join("dist").join("native").join(target);
    fs::create_dir_all(&out_dir)
        .map_err(|err| format!("failed to create {}: {err}", out_dir.display()))?;

    let entries = fs::read_dir(&release_dir)
        .map_err(|err| format!("failed to read {}: {err}", release_dir.display()))?;

    let mut copied = 0;
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if !(name.starts_with("libmusterbox_ffi") || name.starts_with("musterbox_ffi")) {
            continue;
        }
        fs::copy(&path, out_dir.join(&name))
            .map_err(|err| format!("failed to copy {}: {err}", path.display()))?;
        println!("      Copied {target}/{name}");
        copied += 1;
    }

    if copied == 0 {
        println!("      (no native artifact produced for {target})");
    }
    Ok(())
}

/// Packages the Unity UPM archive via `package-unity.sh`.
fn package_unity(version: &Version, dry_run: bool) -> Result<(), String> {
    let script = repo_root().join("scripts").join("package-unity.sh");
    let command = format!("{} {version}", script.display());
    if dry_run {
        println!("[DRY-RUN] Would package Unity SDK: {command}");
        return Ok(());
    }
    run_command(&command)
}

/// Packages the Godot addon archive via `package-godot.sh`.
fn package_godot(version: &Version, dry_run: bool) -> Result<(), String> {
    let script = repo_root().join("scripts").join("package-godot.sh");
    let command = format!("{} {version}", script.display());
    if dry_run {
        println!("[DRY-RUN] Would package Godot SDK: {command}");
        return Ok(());
    }
    run_command(&command)
}

/// Generates `dist/SHA256SUMS` via `generate-checksums.sh`.
fn generate_checksums(dry_run: bool) -> Result<(), String> {
    let script = repo_root().join("scripts").join("generate-checksums.sh");
    let command = script.display().to_string();
    if dry_run {
        println!("[DRY-RUN] Would generate SHA-256 checksums: {command}");
        return Ok(());
    }
    run_command(&command)
}

/// Generates the SPDX SBOM via `generate-sbom.sh` and copies it to `dist/`.
fn generate_sbom(dry_run: bool) -> Result<(), String> {
    let script = repo_root().join("scripts").join("generate-sbom.sh");
    let command = script.display().to_string();
    if dry_run {
        println!("[DRY-RUN] Would generate SBOM: {command}");
        return Ok(());
    }
    run_command(&command)?;

    let sbom = repo_root()
        .join("target")
        .join("musterbox-sdk-sbom.spdx.json");
    if sbom.is_file() {
        let out_file = repo_root().join("dist").join("sbom.spdx.json");
        fs::copy(&sbom, &out_file).map_err(|err| format!("failed to copy SBOM to dist: {err}"))?;
        println!("      Copied SBOM to {}", out_file.display());
    }
    Ok(())
}

/// Writes the compatibility manifest to `dist/compatibility-manifest.json`.
fn generate_manifest(version: &Version, dry_run: bool) -> Result<(), String> {
    let manifest = CompatibilityManifest {
        sdk_version: version.to_string(),
        protocol_version: PROTOCOL_VERSION,
        config_schema_version: CONFIG_SCHEMA_VERSION,
        ffi_abi_version: FFI_ABI_VERSION,
        supported_engines: Engines {
            unity: UnitySpec {
                min_version: "2020.3",
                package_name: "com.musterbox.sdk",
            },
            godot: GodotSpec {
                min_version: "4.2",
                addon_name: "musterbox",
            },
        },
        supported_platforms: SUPPORTED_TARGETS.to_vec(),
        generated_at: Utc::now().to_rfc3339(),
    };

    let json = serde_json::to_string_pretty(&manifest)
        .map_err(|err| format!("failed to serialize compatibility manifest: {err}"))?;

    let out_file = repo_root().join("dist").join("compatibility-manifest.json");
    if dry_run {
        println!(
            "[DRY-RUN] Would write compatibility manifest to {}",
            out_file.display()
        );
        return Ok(());
    }

    if let Some(parent) = out_file.parent() {
        fs::create_dir_all(parent)
            .map_err(|err| format!("failed to create {}: {err}", parent.display()))?;
    }
    fs::write(&out_file, format!("{json}\n"))
        .map_err(|err| format!("failed to write {}: {err}", out_file.display()))?;
    println!("      Wrote compatibility manifest: {}", out_file.display());
    Ok(())
}

/// Executes a shell command and returns an error on failure.
fn run_command(command: &str) -> Result<(), String> {
    println!("  Running: {command}");
    let status = Command::new("sh")
        .arg("-c")
        .arg(command)
        .status()
        .map_err(|err| format!("failed to execute '{command}': {err}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("command failed with {status}: {command}"))
    }
}

#[derive(Debug, Serialize)]
struct CompatibilityManifest {
    sdk_version: String,
    protocol_version: &'static str,
    config_schema_version: u32,
    ffi_abi_version: &'static str,
    supported_engines: Engines,
    supported_platforms: Vec<&'static str>,
    generated_at: String,
}

#[derive(Debug, Serialize)]
struct Engines {
    unity: UnitySpec,
    godot: GodotSpec,
}

#[derive(Debug, Serialize)]
struct UnitySpec {
    min_version: &'static str,
    package_name: &'static str,
}

#[derive(Debug, Serialize)]
struct GodotSpec {
    min_version: &'static str,
    addon_name: &'static str,
}
