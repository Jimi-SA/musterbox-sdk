#![allow(
    clippy::too_many_lines,
    clippy::items_after_statements,
    clippy::unwrap_used,
    clippy::exit,
    clippy::print_stdout,
    clippy::uninlined_format_args,
    clippy::if_same_then_else,
    clippy::map_unwrap_or,
    clippy::cast_lossless,
    clippy::let_unit_value
)]

use std::path::PathBuf;

use clap::Args;

#[derive(Args)]
pub struct DoctorArgs {
    /// Path to configuration file (default: musterbox.toml)
    #[arg(short, long, default_value = "musterbox.toml")]
    pub config: PathBuf,
    /// Verbose mode — include detailed diagnostics and engine checks
    #[arg(long)]
    pub verbose: bool,
}

pub fn cmd_doctor(args: &DoctorArgs) {
    println!("Checking environment...");
    println!();

    let mut all_ok = true;

    if args.verbose {
        println!("Verbose diagnostics mode enabled");
        println!();
    }

    // Rust toolchain
    let rustc = std::process::Command::new("rustc")
        .arg("--version")
        .output();
    match rustc {
        Ok(output) if output.status.success() => {
            let ver = String::from_utf8_lossy(&output.stdout).trim().to_string();
            println!("  Rust toolchain: {ver}");
        }
        _ => {
            println!("  Rust toolchain: NOT FOUND");
            println!("    Install from https://rustup.rs");
            all_ok = false;
        }
    }

    // Cargo workspace
    let workspace_valid = PathBuf::from("Cargo.toml").exists();
    if workspace_valid {
        println!("  Cargo workspace: valid");
    } else {
        println!("  Cargo workspace: not found (not in workspace root)");
        all_ok = false;
    }

    // Configuration
    let config_path = &args.config;
    if config_path.exists() {
        match std::fs::read_to_string(config_path) {
            Ok(contents) => {
                let raw: Result<musterbox_config::MusterBoxConfig, _> = toml::from_str(&contents);
                match raw {
                    Ok(cfg) => {
                        let unvalidated = musterbox_config::UnvalidatedConfig::new(cfg);
                        match unvalidated.validate(musterbox_config::ValidationMode::Standard) {
                            Ok(_) => {
                                println!("  Configuration: valid ({})", config_path.display());
                            }
                            Err(e) => {
                                println!("  Configuration: INVALID ({})", config_path.display());
                                for d in &e.diagnostics {
                                    println!("    {d}");
                                }
                                all_ok = false;
                            }
                        }
                    }
                    Err(e) => {
                        println!("  Configuration: PARSING ERROR ({e})");
                        all_ok = false;
                    }
                }
            }
            Err(e) => {
                println!("  Configuration: CANNOT READ ({e})");
                all_ok = false;
            }
        }
    } else {
        println!("  Configuration: not found ({})", config_path.display());
        all_ok = false;
    }

    // Native libraries (check target/debug for cdylib)
    let native_libs = [
        "libmusterbox_ffi.dylib",
        "libmusterbox_ffi.so",
        "musterbox_ffi.dll",
        "libmusterbox_ffi.a",
    ];
    let mut found_lib = false;
    for lib in &native_libs {
        let lib_path = PathBuf::from("target/debug").join(lib);
        if lib_path.exists() {
            let size = std::fs::metadata(&lib_path).map(|m| m.len()).unwrap_or(0);
            println!("  Native library: {lib} ({size} bytes)");
            found_lib = true;
        }
    }
    if !found_lib {
        // Check target/release too
        for lib in &native_libs {
            let lib_path = PathBuf::from("target/release").join(lib);
            if lib_path.exists() {
                let size = std::fs::metadata(&lib_path).map(|m| m.len()).unwrap_or(0);
                println!("  Native library: {lib} ({size} bytes) [release]");
                found_lib = true;
            }
        }
    }
    if !found_lib {
        println!("  Native libraries: not built");
        println!("    Run `musterbox build` to build native libraries");
    }

    // Unity detection
    let unity_paths = [
        "/Applications/Unity/Hub/Editor",
        "C:\\Program Files\\Unity\\Hub\\Editor",
        "/opt/unity",
    ];
    let mut unity_found = false;
    for path in &unity_paths {
        let p = PathBuf::from(path);
        if p.exists() {
            if let Ok(entries) = std::fs::read_dir(&p) {
                for entry in entries.flatten() {
                    if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                        let name = entry.file_name().to_string_lossy().to_string();
                        if name.starts_with(|c: char| c.is_ascii_digit()) {
                            println!("  Unity: {name} (detected)");
                            unity_found = true;
                            break;
                        }
                    }
                }
            }
        }
    }
    if !unity_found {
        // Check via hub command
        let hub = std::process::Command::new("unityhub")
            .arg("--version")
            .output();
        if let Ok(output) = hub {
            if output.status.success() {
                let ver = String::from_utf8_lossy(&output.stdout).trim().to_string();
                if !ver.is_empty() {
                    println!("  Unity Hub: {ver}");
                    unity_found = true;
                }
            }
        }
    }
    if !unity_found {
        println!("  Unity: not installed (optional)");
    }

    // Unity project check
    let unity_project = PathBuf::from("Assets")
        .join("ProjectSettings")
        .join("ProjectVersion.txt");
    if unity_project.exists() {
        println!("  Unity project: valid");
    }

    // Godot detection (optional)
    let godot = std::process::Command::new("godot")
        .arg("--version")
        .output();
    match godot {
        Ok(output) if output.status.success() => {
            let ver = String::from_utf8_lossy(&output.stdout).trim().to_string();
            println!("  Godot: {ver}");
        }
        _ => {
            println!("  Godot: not installed (optional)");
        }
    }

    // Verbose: FFI boundary check
    if args.verbose {
        let ffi_lib = PathBuf::from("target/debug")
            .join("libmusterbox_ffi.dylib")
            .exists()
            || PathBuf::from("target/debug")
                .join("libmusterbox_ffi.so")
                .exists()
            || PathBuf::from("target/debug")
                .join("musterbox_ffi.dll")
                .exists();
        if ffi_lib {
            println!("  FFI boundary:     native library present");
        } else {
            println!("  FFI boundary:     native library not built");
        }

        // Verbose: diagnostics crate
        println!(
            "  Diagnostics:      {}",
            musterbox_diagnostics::LogLevel::Info
        );
        let mut checker = musterbox_diagnostics::health::HealthChecker::new();
        checker.register(Box::new(
            musterbox_diagnostics::health::SdkHealthCheck::new("sdk"),
        ));
        let report = checker.run_all();
        for check in &report.checks {
            let status = format!("{:?}", check.status);
            println!("  Health:           {} ({status})", check.name);
        }
    }

    println!();
    println!("Diagnostics:");
    println!("  SDK version:     {}", musterbox_sdk::SDK_VERSION);
    println!(
        "  ABI version:     {}.{}.{}",
        musterbox_sdk::ABI_VERSION_MAJOR,
        musterbox_sdk::ABI_VERSION_MINOR,
        musterbox_sdk::ABI_VERSION_PATCH,
    );
    println!(
        "  Protocol:        {}",
        musterbox_protocol::ProtocolVersion::CURRENT
    );

    if config_path.exists() {
        if let Ok(contents) = std::fs::read_to_string(config_path) {
            if let Ok(raw) = toml::from_str::<musterbox_config::MusterBoxConfig>(&contents) {
                let fp = musterbox_config::fingerprint::compute_fingerprint(&raw);
                println!("  Config fingerprint: {fp}");
            }
        }
    }

    println!();
    if all_ok {
        println!("All checks passed.");
    } else {
        println!("Recommendations:");
        if !workspace_valid {
            println!("  • Run this command from the workspace root");
        }
        if !found_lib {
            println!("  • Run `musterbox build` to rebuild native libraries");
        }
        if !unity_found {
            println!("  • Install Unity 2020.3 LTS or later for Unity integration");
        }
        if PathBuf::from("Cargo.toml").exists() {
            println!("  • Run `musterbox init` to create a new project");
        }
    }
}
