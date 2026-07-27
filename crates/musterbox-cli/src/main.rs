//! `MusterBox` SDK command-line interface.
//!
//! ## Current commands
//!
//! - `musterbox version` — Display SDK version information.
//! - `musterbox workspace-info` — Display workspace crate inventory and status.
//! - `musterbox config validate` — Validate a configuration file.
//! - `musterbox config inspect` — Display redacted configuration contents.
//! - `musterbox config generate` — Generate a default configuration file.
//! - `musterbox config schema` — Output the JSON Schema for configuration.
//!
//! ## Design
//!
//! The CLI does not connect to any backend. It operates entirely locally.

#![allow(clippy::print_stdout, clippy::exit)]

use std::path::PathBuf;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "musterbox",
    about = "`MusterBox` cross-engine SDK CLI",
    version,
    propagate_version = true
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Display SDK version information
    Version,
    /// Display workspace crate inventory and status
    WorkspaceInfo,
    /// Configuration management commands
    Config {
        #[command(subcommand)]
        action: ConfigAction,
    },
}

#[derive(Subcommand)]
enum ConfigAction {
    /// Validate a configuration file
    Validate {
        /// Path to configuration file (default: musterbox.toml)
        #[arg(short, long, default_value = "musterbox.toml")]
        file: PathBuf,
    },
    /// Display redacted configuration contents
    Inspect {
        /// Path to configuration file (default: musterbox.toml)
        #[arg(short, long, default_value = "musterbox.toml")]
        file: PathBuf,
    },
    /// Generate a default configuration file
    Generate {
        /// Schema version to use
        #[arg(short, long, default_value = "1")]
        schema_version: u32,
    },
    /// Output the JSON Schema for configuration
    Schema,
}

fn main() {
    let cli = Cli::parse();

    match cli.command {
        Commands::Version => cmd_version(),
        Commands::WorkspaceInfo => cmd_workspace_info(),
        Commands::Config { action } => match action {
            ConfigAction::Validate { file } => cmd_config_validate(&file),
            ConfigAction::Inspect { file } => cmd_config_inspect(&file),
            ConfigAction::Generate { schema_version } => cmd_config_generate(schema_version),
            ConfigAction::Schema => cmd_config_schema(),
        },
    }
}

fn cmd_version() {
    let version = musterbox_core::SdkVersion::current();
    println!("MusterBox SDK");
    println!("  SDK version:     {}", version.semver);
    println!("  Protocol:        {}", version.protocol_version);
    println!("  Rust edition:    {}", version.rust_edition);
    println!(
        "  Build profile:   {}",
        option_env!("PROFILE").unwrap_or("unknown")
    );
}

fn cmd_workspace_info() {
    println!("MusterBox SDK — Workspace Information");
    println!();
    println!("Crates:");
    println!("  musterbox-core       SDK core — public concepts, lifecycle, sessions");
    println!("  musterbox-protocol   Protocol — versioned envelopes, serialization");
    println!("  musterbox-runtime    Runtime — async management, background workers");
    println!("  musterbox-client     Client — high-level coordination");
    println!("  musterbox-storage    Storage — local buffering, session persistence");
    println!("  musterbox-ffi        FFI — stable C ABI, opaque handles");
    println!("  musterbox-testkit    TestKit — mock transport, deterministic helpers");
    println!("  musterbox-config     Config — versioned manifest, validation, normalization");
    println!("  musterbox-cli        CLI — this tool");
    println!();
    println!("Architecture phase:   Step 2 of 20 — Configuration");
    println!("Backend integration:  DISCONNECTED_BY_DESIGN");
    println!("Unity adapter:        NOT_IMPLEMENTED");
    println!("Godot adapter:        NOT_IMPLEMENTED");
}

fn cmd_config_validate(file: &std::path::Path) {
    if !file.exists() {
        println!("Error: Configuration file not found: {}", file.display());
        println!();
        println!("Create a minimal configuration:");
        println!("  musterbox config generate > musterbox.toml");
        std::process::exit(1);
    }

    match musterbox_config::parse::load_from_path(file) {
        Ok(config) => {
            let result = config.validate(musterbox_config::ValidationMode::default());

            if result.has_errors() {
                println!(
                    "Validation FAILED — {} error(s), {} warning(s)",
                    result.errors().len(),
                    result.warnings().len(),
                );
                println!();
                for diag in &result.diagnostics {
                    println!("  {diag}");
                }
                std::process::exit(1);
            } else if result.has_warnings() {
                println!(
                    "Validation PASSED with {} warning(s):",
                    result.warnings().len()
                );
                println!();
                for diag in &result.diagnostics {
                    println!("  {diag}");
                }
            } else {
                println!("Validation PASSED — no errors or warnings.");
            }
        }
        Err(e) => {
            println!("Error: {e}");
            std::process::exit(1);
        }
    }
}

fn cmd_config_inspect(file: &std::path::Path) {
    if !file.exists() {
        println!("Error: Configuration file not found: {}", file.display());
        std::process::exit(1);
    }

    match musterbox_config::parse::load_from_path(file) {
        Ok(config) => {
            let validated = config.normalize();
            let fingerprint = musterbox_config::fingerprint::compute_fingerprint(&validated);
            let redacted = musterbox_config::redact::redact_config(&validated);

            println!("{redacted}");
            println!();
            println!("fingerprint: {fingerprint}");
        }
        Err(e) => {
            println!("Error: {e}");
            std::process::exit(1);
        }
    }
}

fn cmd_config_generate(schema_version: u32) {
    println!("# MusterBox SDK Configuration");
    println!("# Generated by: musterbox config generate");
    println!();
    println!("schema_version = {schema_version}");
    println!();
    println!("[game]");
    println!("game_id = \"my-game\"");
    println!("display_name = \"My Game\"");
    println!("environment = \"sandbox\"");
    println!();
    println!("# [sdk]");
    println!("  # log_level = \"info\"");
    println!("  # offline_buffering = true");
    println!("  # event_queue_capacity = 1000");
    println!("  # shutdown_timeout_ms = 5000");
    println!();
    println!("# [transport]");
    println!("  # request_timeout_ms = 10000");
    println!("  # connect_timeout_ms = 10000");
    println!("  # max_retry_attempts = 5");
    println!("  # retry_base_delay_ms = 500");
    println!("  # retry_max_delay_ms = 30000");
    println!();
    println!("# [events]");
    println!("  # batch_size = 25");
    println!("  # flush_interval_ms = 1000");
    println!("  # max_event_size_bytes = 65536");
    println!();
    println!("# [diagnostics]");
    println!("  # enabled = true");
    println!("  # include_platform_info = true");
    println!("  # include_engine_info = true");
}

fn cmd_config_schema() {
    let schema = musterbox_config::schema::generate_schema();
    match serde_json::to_string_pretty(&schema) {
        Ok(json) => println!("{json}"),
        Err(e) => {
            println!("Error generating schema: {e}");
            std::process::exit(1);
        }
    }
}
