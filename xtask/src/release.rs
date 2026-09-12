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
/// `ABI_VERSION_MAJOR.MINOR.PATCH` ("1.2.0").
const FFI_ABI_VERSION: &str = "1.2.0";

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

    println!("\n[5/8] Package Unity, Godot, CLI, and documentation");
    package_unity(&version, options.dry_run)?;
    package_godot(&version, options.dry_run)?;
    package_cli(&version, options.dry_run)?;
    package_docs(&version, options.dry_run)?;

    println!("\n[6/8] Generate SBOM, compatibility manifest, and checksums");
    generate_sbom(options.dry_run)?;
    generate_manifest(&version, options.dry_run)?;
    // Checksums run last so they cover the finalized manifest and SBOM.
    generate_checksums(options.dry_run)?;

    println!("\n[7/8] Verify release artifacts");
    verify_artifacts(&version, options.dry_run)?;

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
///
/// Cross targets use the sanctioned tooling: `cargo zigbuild` for Linux,
/// `cargo xwin` for Windows (MSVC), `cargo ndk` for Android. Apple targets
/// build with the host toolchain.
fn build_artifacts(dry_run: bool) -> Result<(), String> {
    let targets = installed_targets();
    if targets.is_empty() {
        println!("      (no supported release targets installed — skip local builds)");
        return Ok(());
    }

    println!("      Targets available locally: {}", targets.join(", "));
    for target in &targets {
        let command = build_command(target);
        if dry_run {
            println!("[DRY-RUN] Would build {target}: {command}");
            continue;
        }
        run_command(&command)?;
        copy_native_artifact(target)?;
    }
    Ok(())
}

/// Returns the build command for `target`, selecting the cross toolchain the
/// target requires.
fn build_command(target: &str) -> String {
    let pkg = "-p musterbox-ffi";
    if target.contains("android") {
        format!("cargo ndk -t arm64-v8a build --release {pkg}")
    } else if target == "x86_64-pc-windows-msvc" {
        format!("cargo xwin build --release --target {target} {pkg}")
    } else if target == "x86_64-unknown-linux-gnu" {
        format!("cargo zigbuild --release --target {target} {pkg}")
    } else {
        format!("cargo build --release --target {target} {pkg}")
    }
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
        // Ship only distributable library artifacts; drop build byproducts
        // (.rlib, .d dep-info, .pdb, import .lib files).
        let ext = path
            .extension()
            .map(|e| e.to_string_lossy().into_owned())
            .unwrap_or_default();
        if !matches!(ext.as_str(), "dylib" | "so" | "dll" | "a") {
            continue;
        }
        fs::copy(&path, out_dir.join(&name))
            .map_err(|err| format!("failed to copy {}: {err}", path.display()))?;
        if ext == "a" {
            strip_staticlib_debug(&out_dir.join(&name))?;
        }
        println!("      Copied {target}/{name}");
        copied += 1;
    }

    if copied == 0 {
        println!("      (no native artifact produced for {target})");
    }
    Ok(())
}

/// Strips debug info from a static library archive so release artifacts do not
/// embed build-machine paths (DWARF inside member objects, e.g. from the `ring`
/// assembly sources, is not covered by `--remap-path-prefix`).
fn strip_staticlib_debug(path: &std::path::Path) -> Result<(), String> {
    // Resolve llvm-strip from PATH first, then common Homebrew prefixes, so the
    // pipeline works outside the shell that exports llvm@21.
    let llvm_strip = std::env::var_os("PATH")
        .and_then(|paths| {
            std::env::split_paths(&paths)
                .map(|dir| dir.join("llvm-strip"))
                .find(|candidate| candidate.is_file())
        })
        .or_else(|| {
            [
                "/opt/homebrew/opt/llvm@21/bin",
                "/opt/homebrew/opt/llvm@20/bin",
                "/opt/homebrew/opt/llvm/bin",
            ]
            .iter()
            .map(std::path::PathBuf::from)
            .map(|dir| dir.join("llvm-strip"))
            .find(|candidate| candidate.is_file())
        });
    let mut command =
        Command::new(llvm_strip.unwrap_or_else(|| std::path::PathBuf::from("llvm-strip")));
    command.args(["--strip-debug"]).arg(path);
    let status = command
        .status()
        .map_err(|err| format!("failed to run llvm-strip on {}: {err}", path.display()))?;
    if status.success() {
        return Ok(());
    }
    // Fall back to Apple's strip (Mach-O archives) when llvm-strip is absent.
    let status = Command::new("strip")
        .args(["-S"])
        .arg(path)
        .status()
        .map_err(|err| format!("failed to run strip on {}: {err}", path.display()))?;
    if !status.success() {
        return Err(format!(
            "no usable strip tool to strip debug info from {}",
            path.display()
        ));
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

/// Packages the `musterbox` CLI for the host target via `package-cli.sh`.
fn package_cli(version: &Version, dry_run: bool) -> Result<(), String> {
    let script = repo_root().join("scripts").join("package-cli.sh");
    let command = format!("{} {version}", script.display());
    if dry_run {
        println!("[DRY-RUN] Would package the CLI: {command}");
        return Ok(());
    }
    run_command(&command)
}

/// Packages the documentation bundle via `package-docs.sh`.
fn package_docs(version: &Version, dry_run: bool) -> Result<(), String> {
    let script = repo_root().join("scripts").join("package-docs.sh");
    let command = format!("{} {version}", script.display());
    if dry_run {
        println!("[DRY-RUN] Would package documentation: {command}");
        return Ok(());
    }
    run_command(&command)
}

/// Verifies the assembled `dist/` tree: layout, checksum file, manifest and
/// native library presence per supported target.
fn verify_artifacts(version: &Version, dry_run: bool) -> Result<(), String> {
    let dist = repo_root().join("dist");
    let mut failures: Vec<String> = Vec::new();

    if dry_run {
        println!("[DRY-RUN] Would verify the assembled dist/ tree");
        return Ok(());
    }

    for dir in [
        "native",
        "unity",
        "godot",
        "cli",
        "docs",
        "manifests",
        "checksums",
    ] {
        if !dist.join(dir).is_dir() {
            failures.push(format!("missing dist/{dir}/"));
        }
    }

    if !dist.join("checksums").join("SHA256SUMS").is_file() {
        failures.push("missing dist/checksums/SHA256SUMS".into());
    }
    if !dist
        .join("manifests")
        .join("compatibility-manifest.json")
        .is_file()
    {
        failures.push("missing dist/manifests/compatibility-manifest.json".into());
    }

    let native = dist.join("native");
    for target in SUPPORTED_TARGETS {
        if !native.join(target).is_dir() {
            failures.push(format!(
                "missing dist/native/{target}/ (produced by CI matrix)"
            ));
        }
    }

    // Every file referenced by SHA256SUMS must exist and match its digest.
    let verify_cmd = format!(
        "cd {} && shasum -a 256 -c checksums/SHA256SUMS",
        dist.display()
    );
    if let Err(err) = run_command(&verify_cmd) {
        failures.push(format!("checksum verification failed: {err}"));
    }

    if failures.is_empty() {
        println!("      dist/ layout OK for v{version}");
        Ok(())
    } else {
        Err(format!(
            "release verification failed:\n      {}",
            failures.join("\n      ")
        ))
    }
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
        let out_file = repo_root()
            .join("dist")
            .join("manifests")
            .join("sbom.spdx.json");
        if let Some(parent) = out_file.parent() {
            fs::create_dir_all(parent)
                .map_err(|err| format!("failed to create {}: {err}", parent.display()))?;
        }
        fs::copy(&sbom, &out_file).map_err(|err| format!("failed to copy SBOM to dist: {err}"))?;
        println!("      Copied SBOM to {}", out_file.display());
    }
    Ok(())
}

/// Writes the compatibility manifest to
/// `dist/manifests/compatibility-manifest.json`.
fn generate_manifest(version: &Version, dry_run: bool) -> Result<(), String> {
    let git_revision = git_revision();

    // Collect SHA-256 hashes of the finished release artifacts so the manifest
    // is independently verifiable against the files it describes. The manifest
    // itself and SHA256SUMS are excluded (self-referential / covered by
    // SHA256SUMS).
    let artifact_hashes = if dry_run {
        std::collections::BTreeMap::new()
    } else {
        let dist = repo_root().join("dist");
        let mut hashes = std::collections::BTreeMap::new();
        let files = collect_files(&dist).map_err(|err| format!("failed to list dist: {err}"))?;
        for file in files {
            let rel = file
                .strip_prefix(&dist)
                .map_err(|err| format!("failed to relativize {}: {err}", file.display()))?;
            let rel = rel.display().to_string();
            // Exclude self-referential and checksum artifacts: the manifest cannot
            // hash its own bytes, and SHA256SUMS already pins every file.
            if rel == "checksums/SHA256SUMS" || rel == "manifests/compatibility-manifest.json" {
                continue;
            }
            let digest = sha256_hex(&file)?;
            hashes.insert(rel, digest);
        }
        hashes
    };

    let manifest = CompatibilityManifest {
        sdk_version: version.to_string(),
        protocol_version: PROTOCOL_VERSION,
        config_schema_version: CONFIG_SCHEMA_VERSION,
        ffi_abi_version: FFI_ABI_VERSION,
        supported_engines: certified_engines(),
        cli: CliSpec {
            binary: "musterbox",
            package: "crates/musterbox-cli",
            version: version.to_string(),
        },
        supported_platforms: SUPPORTED_TARGETS.to_vec(),
        git_revision,
        generated_at: Utc::now().to_rfc3339(),
        artifact_hashes,
    };

    let json = serde_json::to_string_pretty(&manifest)
        .map_err(|err| format!("failed to serialize compatibility manifest: {err}"))?;

    let out_file = repo_root()
        .join("dist")
        .join("manifests")
        .join("compatibility-manifest.json");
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

/// Returns the short HEAD revision, or "unknown" when git is unavailable.
fn git_revision() -> String {
    let output = Command::new("git")
        .args(["rev-parse", "--short", "HEAD"])
        .output();
    match output {
        Ok(output) if output.status.success() => {
            String::from_utf8_lossy(&output.stdout).trim().to_string()
        }
        _ => "unknown".to_string(),
    }
}

/// Recursively collects the regular files under `dir` (excluding the checksum
/// file itself).
fn collect_files(dir: &Path) -> Result<Vec<PathBuf>, std::io::Error> {
    let mut files = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            files.extend(collect_files(&path)?);
        } else if path.is_file() && path.file_name().and_then(|n| n.to_str()) != Some("SHA256SUMS")
        {
            files.push(path);
        }
    }
    files.sort();
    Ok(files)
}

/// Returns the lowercase SHA-256 hex digest of `path`.
fn sha256_hex(path: &Path) -> Result<String, String> {
    use sha2::Digest as _;
    use std::io::Read;
    let mut file =
        fs::File::open(path).map_err(|err| format!("failed to open {}: {err}", path.display()))?;
    let mut ctx = sha2::Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|err| format!("failed to read {}: {err}", path.display()))?;
        if n == 0 {
            break;
        }
        ctx.update(&buf[..n]);
    }
    let digest = ctx.finalize();
    Ok(digest.iter().map(|b| format!("{b:02x}")).collect())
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
    cli: CliSpec,
    supported_platforms: Vec<&'static str>,
    git_revision: String,
    generated_at: String,
    artifact_hashes: std::collections::BTreeMap<String, String>,
}

#[derive(Debug, Serialize)]
struct CliSpec {
    binary: &'static str,
    package: &'static str,
    version: String,
}

/// The seven certified engines recorded in the compatibility manifest. Field
/// order is preserved in serialization and matches the committed manifest.
#[derive(Debug, Serialize)]
struct Engines {
    unity: EngineSpec,
    godot: EngineSpec,
    js: EngineSpec,
    cocos: EngineSpec,
    bevy: EngineSpec,
    unreal: EngineSpec,
    defold: DefoldSpec,
}

/// The seven certified engines recorded in the compatibility manifest. Field
/// order is preserved in serialization and matches the committed manifest.
/// Values mirror `crates/musterbox-certification` PLAT-001..008 constants.
fn certified_engines() -> Engines {
    Engines {
        unity: engine_spec("2020.3", Some("com.musterbox.sdk"), None, None, None),
        godot: engine_spec("4.2", None, Some("musterbox"), None, None),
        js: engine_spec("ES2020", Some("@musterbox/sdk-js"), None, None, None),
        cocos: engine_spec("3.8", Some("@musterbox/cocos"), None, None, None),
        bevy: engine_spec("0.19", None, None, Some("musterbox-bevy"), None),
        unreal: engine_spec("5.3", None, None, None, Some("MusterBox")),
        defold: DefoldSpec {
            min_version: "1.6.5",
            extension_name: "musterbox",
            ffi_abi_version: FFI_ABI_VERSION,
        },
    }
}

/// An engine entry whose identifying field varies per engine; only the
/// present identifier is serialized.
#[derive(Debug, Serialize)]
struct EngineSpec {
    min_version: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    package_name: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    addon_name: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    crate_name: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    plugin_name: Option<&'static str>,
}

/// The Defold extension entry: an extension name plus the FFI ABI version the
/// extension is built against.
#[derive(Debug, Serialize)]
struct DefoldSpec {
    min_version: &'static str,
    extension_name: &'static str,
    ffi_abi_version: &'static str,
}

fn engine_spec(
    min_version: &'static str,
    package_name: Option<&'static str>,
    addon_name: Option<&'static str>,
    crate_name: Option<&'static str>,
    plugin_name: Option<&'static str>,
) -> EngineSpec {
    EngineSpec {
        min_version,
        package_name,
        addon_name,
        crate_name,
        plugin_name,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn certified_engines_covers_all_seven_engines() {
        let engines = certified_engines();
        let json = serde_json::to_value(&engines).expect("engines must serialize");
        let map = json.as_object().expect("engines must be an object");
        assert_eq!(map.len(), 7);
        for name in ["unity", "godot", "js", "cocos", "bevy", "unreal", "defold"] {
            assert!(map.contains_key(name), "missing engine '{name}'");
        }
        let defold = &map["defold"];
        assert_eq!(defold["min_version"], "1.6.5");
        assert_eq!(defold["extension_name"], "musterbox");
        assert_eq!(defold["ffi_abi_version"], "1.2.0");
        assert!(
            defold.get("package_name").is_none(),
            "defold must not serialize package_name"
        );
        let bevy = &map["bevy"];
        assert_eq!(bevy["crate_name"], "musterbox-bevy");
        assert!(bevy.get("addon_name").is_none());
    }
}
