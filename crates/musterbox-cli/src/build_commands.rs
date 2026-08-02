#![allow(
    clippy::too_many_lines,
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::unwrap_used,
    clippy::exit,
    clippy::print_stdout,
    clippy::uninlined_format_args,
    clippy::items_after_statements,
    clippy::match_same_arms,
    clippy::map_unwrap_or,
    clippy::cast_possible_wrap,
    clippy::cast_lossless,
    clippy::if_same_then_else,
    clippy::let_unit_value,
    clippy::redundant_pattern_matching,
    clippy::wildcard_in_or_patterns,
    clippy::single_match_else
)]

use std::path::Path;
use std::path::PathBuf;
use std::time::Instant;

use clap::{Args, Subcommand};

#[derive(Subcommand)]
pub enum BuildAction {
    /// Build native libraries
    #[command(name = "build")]
    Build(BuildArgs),
    /// Package Unity SDK
    #[command(name = "unity")]
    Unity(PackageUnityArgs),
    /// Package Godot adapter (placeholder)
    #[command(name = "godot")]
    Godot,
}

#[derive(Args)]
pub struct BuildArgs {
    /// Target platform (all, windows, macos, linux, android, ios)
    #[arg(short, long, default_value = "all")]
    pub target: String,
    /// Build in release mode
    #[arg(short, long)]
    pub release: bool,
}

#[derive(Args)]
pub struct PackageUnityArgs {
    /// Output path for the .tgz archive
    #[arg(short, long, default_value = "./dist/musterbox-unity-1.0.0.tgz")]
    pub output: PathBuf,
}

pub fn cmd_build(args: &BuildArgs) {
    let profile = if args.release { "release" } else { "debug" };

    println!("Building native libraries...");
    println!();

    let targets = match args.target.as_str() {
        "all" => vec![
            (
                "x86_64-apple-darwin",
                "macOS x86_64",
                "libmusterbox_ffi.dylib",
            ),
            (
                "aarch64-apple-darwin",
                "macOS arm64",
                "libmusterbox_ffi.dylib",
            ),
            (
                "x86_64-unknown-linux-gnu",
                "Linux x86_64",
                "libmusterbox_ffi.so",
            ),
            (
                "x86_64-pc-windows-gnu",
                "Windows x86_64",
                "musterbox_ffi.dll",
            ),
            (
                "aarch64-linux-android",
                "Android arm64-v8a",
                "libmusterbox_ffi.so",
            ),
            ("aarch64-apple-ios", "iOS arm64", "libmusterbox_ffi.a"),
        ],
        "windows" => vec![(
            "x86_64-pc-windows-gnu",
            "Windows x86_64",
            "musterbox_ffi.dll",
        )],
        "macos" => vec![
            (
                "x86_64-apple-darwin",
                "macOS x86_64",
                "libmusterbox_ffi.dylib",
            ),
            (
                "aarch64-apple-darwin",
                "macOS arm64",
                "libmusterbox_ffi.dylib",
            ),
        ],
        "linux" => vec![(
            "x86_64-unknown-linux-gnu",
            "Linux x86_64",
            "libmusterbox_ffi.so",
        )],
        "android" => vec![(
            "aarch64-linux-android",
            "Android arm64-v8a",
            "libmusterbox_ffi.so",
        )],
        "ios" => vec![("aarch64-apple-ios", "iOS arm64", "libmusterbox_ffi.a")],
        _ => {
            println!(
                "Unknown target: {}. Supported: all, windows, macos, linux, android, ios",
                args.target
            );
            std::process::exit(1);
        }
    };

    let mut results: Vec<(&str, String, u64)> = Vec::new();
    let start = Instant::now();

    for (target, label, _lib_name) in &targets {
        print!("  Building for {label}... ");
        std::io::Write::flush(&mut std::io::stdout()).unwrap();

        let mut cmd = std::process::Command::new("cargo");
        cmd.args(["build", "-p", "musterbox-ffi"])
            .arg(format!("--target={target}"))
            .arg("--lib");

        if args.release {
            cmd.arg("--release");
        }

        let build_start = Instant::now();
        let result = cmd.output();
        let elapsed = build_start.elapsed();

        match result {
            Ok(output) if output.status.success() => {
                let elapsed_ms = elapsed.as_millis() as u64;
                println!("done ({}.{}s)", elapsed_ms / 1000, elapsed_ms % 1000);

                // Locate the built library
                let target_dir = PathBuf::from("target").join(target).join(profile);
                if let Ok(entries) = std::fs::read_dir(&target_dir) {
                    for entry in entries.flatten() {
                        let name = entry.file_name().to_string_lossy().to_string();
                        if name.contains("musterbox_ffi") {
                            let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
                            results.push((label, name, size));
                        }
                    }
                }
            }
            Ok(output) => {
                let stderr = String::from_utf8_lossy(&output.stderr);
                let brief: Vec<&str> = stderr.lines().filter(|l| l.contains("error")).collect();
                if brief.is_empty() {
                    println!("FAILED (see cargo output)");
                } else {
                    for line in brief.iter().take(3) {
                        println!("FAILED: {line}");
                    }
                }
            }
            Err(e) => {
                println!("FAILED: {e}");
            }
        }
    }

    let total_elapsed = start.elapsed();

    println!();
    if results.is_empty() {
        println!("Build complete — no libraries produced.");
        println!();
        println!("Note: Cross-compilation targets require additional toolchains.");
        println!("  Install targets: rustup target add <target>");
        println!("  Android: Install Android NDK and set ANDROID_NDK_HOME");
        println!("  iOS: Requires macOS with Xcode installed");
        println!("  Windows: Install mingw-w64 for GNU targets");
    } else {
        println!("Build complete:");
        for (label, lib_name, size) in &results {
            let size_str = if *size > 1024 * 1024 {
                format!("{:.1} MB", *size as f64 / (1024.0 * 1024.0))
            } else if *size > 1024 {
                format!("{:.1} KB", *size as f64 / 1024.0)
            } else {
                format!("{size} B")
            };
            let target_dir = PathBuf::from("target").join(profile);
            println!(
                "  {label}: {}/{lib_name} ({size_str})",
                target_dir.display()
            );
        }
    }

    let total_ms = total_elapsed.as_millis() as u64;
    println!("Total time: {}.{}s", total_ms / 1000, total_ms % 1000);
}

pub fn cmd_package_unity(args: &PackageUnityArgs) {
    let output_path = &args.output;
    let staging_dir = PathBuf::from("target/unity-package-staging");

    println!("Packaging Unity SDK...");
    println!();

    // Clean and create staging
    if staging_dir.exists() {
        std::fs::remove_dir_all(&staging_dir).unwrap_or_default();
    }

    // Source dir
    let unity_src = PathBuf::from("adapters/unity");

    // Copy runtime scripts
    let runtime_dst = staging_dir.join("Runtime");
    let editor_dst = staging_dir.join("Editor");
    let tests_dst = staging_dir.join("Tests");
    let samples_dst = staging_dir.join("Samples~");
    let docs_dst = staging_dir.join("Documentation~");

    copy_dir(&unity_src.join("Runtime"), &runtime_dst);
    println!("  Copying runtime scripts...");

    copy_dir(&unity_src.join("Editor"), &editor_dst);
    println!("  Copying editor scripts...");

    copy_dir(&unity_src.join("Plugins"), &staging_dir.join("Plugins"));
    println!("  Copying native libraries...");

    copy_dir(&unity_src.join("Tests"), &tests_dst);
    println!("  Copying tests...");

    copy_dir(&unity_src.join("Samples~"), &samples_dst);
    println!("  Copying samples...");

    copy_dir(&unity_src.join("Documentation~"), &docs_dst);
    println!("  Copying documentation...");

    // Copy package.json
    let pkg_json_src = unity_src.join("package.json");
    if pkg_json_src.exists() {
        let content = std::fs::read_to_string(&pkg_json_src).unwrap_or_default();
        std::fs::write(staging_dir.join("package.json"), &content).unwrap_or_default();
    } else {
        // Generate minimal package.json
        let pkg_json = serde_json::json!({
            "name": "com.musterbox.sdk",
            "version": "1.0.0",
            "displayName": "MusterBox SDK",
            "description": "Official MusterBox SDK for Unity",
            "unity": "2020.3",
            "unityRelease": "0f1",
            "dependencies": {},
            "keywords": ["musterbox", "sdk", "game", "backend"],
            "author": {
                "name": "MusterBox",
                "email": "support@musterbox.dev",
                "url": "https://musterbox.dev"
            },
            "samples": [
                {
                    "displayName": "Basic Integration",
                    "description": "Basic SDK integration example",
                    "path": "Samples~/BasicIntegration"
                },
                {
                    "displayName": "Advanced Integration",
                    "description": "Advanced SDK integration with event logging",
                    "path": "Samples~/AdvancedIntegration"
                }
            ]
        });
        std::fs::write(
            staging_dir.join("package.json"),
            serde_json::to_string_pretty(&pkg_json).unwrap(),
        )
        .unwrap_or_default();
    }
    println!("  Generating package.json...");

    // Copy CHANGELOG and README
    for f in &["CHANGELOG.md", "README.md"] {
        let src = unity_src.join(f);
        if src.exists() {
            let content = std::fs::read_to_string(&src).unwrap_or_default();
            std::fs::write(staging_dir.join(f), &content).unwrap_or_default();
        }
    }

    // Create archive
    if let Some(parent) = output_path.parent() {
        std::fs::create_dir_all(parent).unwrap_or_default();
    }

    let file = match std::fs::File::create(output_path) {
        Ok(f) => f,
        Err(e) => {
            println!("Error creating archive: {e}");
            std::process::exit(1);
        }
    };
    let encoder = flate2::write::GzEncoder::new(file, flate2::Compression::default());
    let mut archive = tar::Builder::new(encoder);

    if staging_dir.exists() {
        if let Ok(entries) = std::fs::read_dir(&staging_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_file() {
                    let relative = path
                        .strip_prefix(&staging_dir)
                        .unwrap_or(&path)
                        .to_string_lossy()
                        .to_string();
                    if let Ok(content) = std::fs::read(&path) {
                        let mut header = tar::Header::new_gnu();
                        header.set_path(&relative).unwrap_or_default();
                        header.set_size(content.len() as u64);
                        header.set_mode(0o644);
                        archive
                            .append_data(&mut header, &relative, &content[..])
                            .unwrap_or_default();
                    }
                }
            }
        }
    }

    match archive.finish() {
        Ok(()) => {
            let size = std::fs::metadata(output_path).map(|m| m.len()).unwrap_or(0);
            let size_str = if size > 1024 * 1024 {
                format!("{:.1} MB", size as f64 / (1024.0 * 1024.0))
            } else if size > 1024 {
                format!("{:.1} KB", size as f64 / 1024.0)
            } else {
                format!("{size} B")
            };
            println!();
            println!("Package created: {} ({size_str})", output_path.display());
        }
        Err(e) => {
            println!("Error finalizing archive: {e}");
            std::process::exit(1);
        }
    }

    // Clean up staging
    std::fs::remove_dir_all(&staging_dir).unwrap_or_default();
}

fn copy_dir(src: &Path, dst: &PathBuf) {
    if !src.exists() {
        std::fs::create_dir_all(dst).unwrap_or_default();
        return;
    }
    fn copy_recursive(src: &std::path::Path, dst: &std::path::Path) {
        if let Ok(entries) = std::fs::read_dir(src) {
            for entry in entries.flatten() {
                let path = entry.path();
                let relative = path.strip_prefix(src).unwrap_or(&path);
                let target = dst.join(relative);
                if path.is_dir() {
                    std::fs::create_dir_all(&target).unwrap_or_default();
                    copy_recursive(&path, &target);
                } else {
                    std::fs::create_dir_all(target.parent().unwrap()).unwrap_or_default();
                    std::fs::copy(&path, &target).unwrap_or_default();
                }
            }
        }
    }
    copy_recursive(src, dst);
}

pub fn cmd_package_godot() {
    println!("Packaging Godot adapter...");
    println!();

    let godot_dir = std::path::Path::new("adapters/godot");
    if !godot_dir.exists() {
        println!("Error: Godot adapter directory not found at adapters/godot/");
        println!("  Has the Godot adapter been created?");
        std::process::exit(1);
    }

    // Verify Rust crate exists
    let rust_dir = godot_dir.join("rust");
    if !rust_dir.exists() {
        println!("Error: Rust crate not found at adapters/godot/rust/");
        println!("  Run `cargo build -p musterbox-godot` first");
        std::process::exit(1);
    }

    println!("  Godot adapter found at: adapters/godot/");
    println!("  Rust crate:             adapters/godot/rust/");
    println!("  Addon:                  adapters/godot/addons/musterbox/");
    println!();
    println!("To build the GDExtension library:");
    println!("  cargo build -p musterbox-godot");
    println!();
    println!("To use in your Godot project:");
    println!("  1. Copy adapters/godot/addons/musterbox/ to your project's addons/ folder");
    println!("  2. Build the Rust crate and copy the library to addons/musterbox/bin/");
    println!("  3. Enable the plugin in Project Settings > Plugins");
    println!();
    println!("Package structure verified: OK");
}
