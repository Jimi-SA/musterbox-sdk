//! `MusterBox` SDK command-line interface.
//!
//! ## Current commands
//!
//! - `musterbox version` — Display SDK version information.
//! - `musterbox workspace-info` — Display workspace crate inventory and status.
//! - `musterbox init` — Interactive project initialization.
//! - `musterbox login` — Authenticate against the MusterBox backend.
//! - `musterbox logout` — Clear local session.
//! - `musterbox configure` — Interactive configuration editing.
//! - `musterbox configure set <key=value>` — Non-interactive config updates.
//! - `musterbox validate` — Validate configuration (with --strict and --json).
//! - `musterbox doctor` — Environment diagnostics.
//! - `musterbox config validate` — Validate a configuration file.
//! - `musterbox config inspect` — Display redacted configuration contents.
//! - `musterbox config generate` — Generate a default configuration file (with `--json`).
//! - `musterbox config schema` — Output the JSON Schema for configuration.
//! - `musterbox build` — Build native libraries for all targets.
//! - `musterbox package unity` — Create Unity SDK package.
//! - `musterbox package godot` — Godot adapter packaging.
//! - `musterbox testkit run-contracts` — Run contract test suites.
//! - `musterbox testkit start-headless` — Start headless test server.
//! - `musterbox testkit generate-fixtures` — Generate test fixture files.
//! - `musterbox testkit failure-sim` — Run failure simulations.
//! - `musterbox diagnostics generate` — Generate a diagnostic bundle.
//! - `musterbox diagnostics health --json` — Run health checks (JSON output).
//! - `musterbox doctor --verbose` — Verbose environment diagnostics.
//! - `musterbox security audit` — Run security audit checks.
//! - `musterbox security sbom` — Generate a Software Bill of Materials.
//! - `musterbox protocol version` — Display current protocol version (with `--json`).
//! - `musterbox protocol registry` — List registered message kinds.
//! - `musterbox protocol validate` — Validate a JSON message file.
//! - `musterbox protocol inspect` — Inspect a JSON protocol message.
//! - `musterbox protocol canonicalize` — Output canonical JSON form.
//! - `musterbox protocol fingerprint` — Compute SHA-256 fingerprint.
//! - `musterbox protocol schema` — Output the JSON Schema for protocol.
//! - `musterbox protocol negotiate` — Simulate compatibility negotiation.
//! - `musterbox certify` — Run the production certification suite.
//! - `musterbox certify --suite smoke` — Run the fast smoke subset.
//! - `musterbox certify --category events` — Run one certification category.
//!
//! ## Design
//!
//! The CLI does not connect to any backend. It operates entirely locally.

#![allow(
    clippy::print_stdout,
    clippy::exit,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::redundant_closure_for_method_calls,
    clippy::redundant_pattern_matching,
    clippy::uninlined_format_args,
    clippy::doc_markdown,
    clippy::assigning_clones,
    clippy::stable_sort_primitive,
    clippy::option_if_let_else,
    clippy::too_many_lines,
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    clippy::items_after_statements,
    clippy::match_same_arms,
    clippy::similar_names,
    clippy::if_same_then_else,
    clippy::map_unwrap_or,
    clippy::let_unit_value,
    clippy::unnecessary_wraps
)]

mod build_commands;
mod certification_commands;
mod diagnostics_commands;
mod doctor_commands;
mod init_commands;
mod pipeline_commands;
mod sdk_commands;
mod security_commands;
mod session_commands;
mod storage_commands;
mod testkit_commands;
mod transport_commands;
mod websocket_commands;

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
    /// Transport commands
    Transport {
        #[command(subcommand)]
        action: transport_commands::TransportAction,
    },
    /// Protocol management commands
    Protocol {
        #[command(subcommand)]
        action: ProtocolAction,
    },
    /// Session security commands
    Session {
        #[command(subcommand)]
        action: session_commands::SessionAction,
    },
    /// WebSocket event plane commands
    WebSocket {
        #[command(subcommand)]
        action: websocket_commands::WebSocketAction,
    },
    /// Outbound pipeline commands
    Pipeline {
        #[command(subcommand)]
        action: pipeline_commands::PipelineAction,
    },
    /// Storage journal commands
    Storage {
        #[command(subcommand)]
        action: storage_commands::StorageAction,
    },
    /// SDK introspection commands
    Sdk {
        #[command(subcommand)]
        action: sdk_commands::SdkAction,
    },
    /// Interactive project initialization
    Init {
        #[command(flatten)]
        args: init_commands::InitArgs,
    },
    /// Authenticate against the MusterBox backend
    Login {
        #[command(flatten)]
        args: init_commands::LoginArgs,
    },
    /// Logout and clear local session
    Logout,
    /// Configuration management
    Configure {
        #[command(subcommand)]
        action: init_commands::InitAction,
    },
    /// Validate configuration file
    Validate {
        /// Path to configuration file (default: musterbox.toml)
        #[arg(short, long, default_value = "musterbox.toml")]
        file: std::path::PathBuf,
        /// Strict mode for CI/CD
        #[arg(long)]
        strict: bool,
        /// JSON output for programmatic use
        #[arg(long)]
        json: bool,
    },
    /// Environment diagnostics
    Doctor {
        #[command(flatten)]
        args: doctor_commands::DoctorArgs,
    },
    /// Build native libraries
    Build {
        #[command(flatten)]
        args: build_commands::BuildArgs,
    },
    /// Package management commands
    Package {
        #[command(subcommand)]
        action: build_commands::BuildAction,
    },
    /// Testkit operations
    Testkit {
        #[command(subcommand)]
        action: testkit_commands::TestkitAction,
    },
    /// Diagnostics commands
    Diagnostics {
        #[command(subcommand)]
        action: diagnostics_commands::DiagnosticsAction,
    },
    /// Security commands
    Security {
        #[command(subcommand)]
        action: security_commands::SecurityAction,
    },
    /// Run the production certification suite
    Certify {
        #[command(flatten)]
        args: certification_commands::CertifyArgs,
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
        /// JSON output for programmatic use
        #[arg(long)]
        json: bool,
    },
    /// Output the JSON Schema for configuration
    Schema,
}

#[derive(Subcommand)]
enum ProtocolAction {
    /// Display current protocol version
    Version {
        /// JSON output for programmatic use
        #[arg(long)]
        json: bool,
    },
    /// List registered message kinds
    Registry,
    /// Validate a JSON protocol message file
    Validate {
        /// Path to JSON file
        #[arg(short, long)]
        file: PathBuf,
    },
    /// Inspect a JSON protocol message (pretty-print + metadata extraction)
    Inspect {
        /// Path to JSON file
        #[arg(short, long)]
        file: PathBuf,
    },
    /// Output canonical JSON form (JCS deterministic)
    Canonicalize {
        /// Path to JSON file
        #[arg(short, long)]
        file: PathBuf,
    },
    /// Compute SHA-256 fingerprint of a JSON file
    Fingerprint {
        /// Path to JSON file
        #[arg(short, long)]
        file: PathBuf,
    },
    /// Output the JSON Schema for protocol messages
    Schema,
    /// Simulate compatibility negotiation between two capability sets
    Negotiate {
        /// Local supported versions (comma-separated, e.g. "1.0,1.1")
        #[arg(short, long, default_value = "1.0")]
        local_versions: String,
        /// Remote supported versions (comma-separated)
        #[arg(short, long, default_value = "1.0")]
        remote_versions: String,
    },
}

fn main() {
    let cli = Cli::parse();

    match cli.command {
        Commands::Version => cmd_version(),
        Commands::WorkspaceInfo => cmd_workspace_info(),
        Commands::Config { action } => match action {
            ConfigAction::Validate { file } => cmd_config_validate(&file),
            ConfigAction::Inspect { file } => cmd_config_inspect(&file),
            ConfigAction::Generate {
                schema_version,
                json,
            } => {
                cmd_config_generate(schema_version, json);
            }
            ConfigAction::Schema => cmd_config_schema(),
        },
        Commands::Transport { action } => match action {
            transport_commands::TransportAction::Ping {
                url,
                count,
                timeout,
            } => {
                transport_commands::cmd_transport_ping(&url, count, timeout);
            }
            transport_commands::TransportAction::Diagnose { config } => {
                transport_commands::cmd_transport_diagnose(&config);
            }
        },
        Commands::Protocol { action } => match action {
            ProtocolAction::Version { json } => cmd_protocol_version(json),
            ProtocolAction::Registry => cmd_protocol_registry(),
            ProtocolAction::Validate { file } => cmd_protocol_validate(&file),
            ProtocolAction::Inspect { file } => cmd_protocol_inspect(&file),
            ProtocolAction::Canonicalize { file } => cmd_protocol_canonicalize(&file),
            ProtocolAction::Fingerprint { file } => cmd_protocol_fingerprint(&file),
            ProtocolAction::Schema => cmd_protocol_schema(),
            ProtocolAction::Negotiate {
                local_versions,
                remote_versions,
            } => cmd_protocol_negotiate(&local_versions, &remote_versions),
        },
        Commands::Session { action } => match action {
            session_commands::SessionAction::Authenticate(a) => {
                session_commands::cmd_session_authenticate(&a);
            }
            session_commands::SessionAction::Status(a) => {
                session_commands::cmd_session_status(&a);
            }
            session_commands::SessionAction::Logout(a) => {
                session_commands::cmd_session_logout(&a);
            }
        },
        Commands::WebSocket { action } => match action {
            websocket_commands::WebSocketAction::Diagnose(a) => {
                websocket_commands::cmd_websocket_diagnose(&a);
            }
            websocket_commands::WebSocketAction::ResumeSimulate(a) => {
                websocket_commands::cmd_websocket_resume_simulate(&a);
            }
        },
        Commands::Pipeline { action } => match action {
            pipeline_commands::PipelineAction::Status(a) => {
                pipeline_commands::cmd_pipeline_status(&a);
            }
            pipeline_commands::PipelineAction::Drain(a) => {
                pipeline_commands::cmd_pipeline_drain(&a);
            }
        },
        Commands::Storage { action } => match action {
            storage_commands::StorageAction::Inspect { db, json } => {
                storage_commands::cmd_storage_inspect(db.as_ref(), json);
            }
            storage_commands::StorageAction::Verify { db } => {
                if let Err(e) = storage_commands::cmd_storage_verify(&db) {
                    eprintln!("{e}");
                    std::process::exit(1);
                }
            }
            storage_commands::StorageAction::Smoke => {
                if let Err(e) = storage_commands::cmd_storage_smoke() {
                    eprintln!("{e}");
                    std::process::exit(1);
                }
            }
            storage_commands::StorageAction::Recover { db } => {
                if let Err(e) = storage_commands::cmd_storage_recover(&db) {
                    eprintln!("{e}");
                    std::process::exit(1);
                }
            }
            storage_commands::StorageAction::Compact { db, dry_run } => {
                if let Err(e) = storage_commands::cmd_storage_compact(&db, dry_run) {
                    eprintln!("{e}");
                    std::process::exit(1);
                }
            }
            storage_commands::StorageAction::Fixtures { db, test_data } => {
                if let Err(e) = storage_commands::cmd_storage_fixtures(&db, test_data) {
                    eprintln!("{e}");
                    std::process::exit(1);
                }
            }
        },
        Commands::Sdk { action } => match action {
            sdk_commands::SdkAction::Version => {
                sdk_commands::cmd_sdk_version();
            }
            sdk_commands::SdkAction::AbiVersion => {
                sdk_commands::cmd_sdk_abi_version();
            }
            sdk_commands::SdkAction::SmokeTest(a) => {
                sdk_commands::cmd_sdk_smoke_test(&a);
            }
        },
        Commands::Init { args } => {
            init_commands::cmd_init(&args);
        }
        Commands::Login { args } => {
            init_commands::cmd_login(&args);
        }
        Commands::Logout => {
            init_commands::cmd_logout();
        }
        Commands::Configure { action } => match action {
            init_commands::InitAction::Init(a) => {
                init_commands::cmd_init(&a);
            }
            init_commands::InitAction::Login(a) => {
                init_commands::cmd_login(&a);
            }
            init_commands::InitAction::Logout => {
                init_commands::cmd_logout();
            }
            init_commands::InitAction::Configure(a) => {
                init_commands::cmd_configure(&a);
            }
            init_commands::InitAction::Set { pairs } => {
                init_commands::cmd_set(&pairs);
            }
        },
        Commands::Validate { file, strict, json } => cmd_validate(&file, strict, json),
        Commands::Doctor { args } => {
            doctor_commands::cmd_doctor(&args);
        }
        Commands::Build { args } => {
            build_commands::cmd_build(&args);
        }
        Commands::Package { action } => match action {
            build_commands::BuildAction::Build(a) => {
                build_commands::cmd_build(&a);
            }
            build_commands::BuildAction::Unity(a) => {
                build_commands::cmd_package_unity(&a);
            }
            build_commands::BuildAction::Godot => {
                build_commands::cmd_package_godot();
            }
        },
        Commands::Testkit { action } => match action {
            testkit_commands::TestkitAction::RunContracts(a) => {
                testkit_commands::cmd_run_contracts(&a);
            }
            testkit_commands::TestkitAction::StartHeadless(a) => {
                testkit_commands::cmd_start_headless(&a);
            }
            testkit_commands::TestkitAction::GenerateFixtures(a) => {
                testkit_commands::cmd_generate_fixtures(&a);
            }
            testkit_commands::TestkitAction::RunFailureSimulation(a) => {
                testkit_commands::cmd_failure_simulation(&a);
            }
        },
        Commands::Diagnostics { action } => match action {
            diagnostics_commands::DiagnosticsAction::Generate(a) => {
                diagnostics_commands::cmd_diagnostics_generate(&a);
            }
            diagnostics_commands::DiagnosticsAction::Health(a) => {
                diagnostics_commands::cmd_diagnostics_health(&a);
            }
        },
        Commands::Security { action } => match action {
            security_commands::SecurityAction::Audit(a) => {
                security_commands::cmd_security_audit(&a);
            }
            security_commands::SecurityAction::Sbom(a) => {
                security_commands::cmd_security_sbom(&a);
            }
        },
        Commands::Certify { args } => {
            certification_commands::cmd_certify(&args);
        }
    }
}

fn cmd_validate(file: &std::path::Path, strict: bool, json_output: bool) {
    if !file.exists() {
        if json_output {
            let result = serde_json::json!({
                "valid": false,
                "errors": [{"message": "Configuration file not found", "code": "FILE_NOT_FOUND"}],
                "warnings": []
            });
            println!("{}", serde_json::to_string_pretty(&result).unwrap());
        } else {
            println!("Error: Configuration file not found: {}", file.display());
        }
        std::process::exit(1);
    }

    match musterbox_config::parse::load_from_path(file) {
        Ok(config) => {
            let mode = if strict {
                musterbox_config::ValidationMode::Strict
            } else {
                musterbox_config::ValidationMode::default()
            };
            let result = config.validate(mode);

            if json_output {
                let errors_set: Vec<String> =
                    result.errors().iter().map(|e| e.to_string()).collect();
                let json_result = serde_json::json!({
                    "valid": !result.has_errors(),
                    "errors": errors_set.iter().map(|e| serde_json::json!({"message": e})).collect::<Vec<_>>(),
                    "warnings": result.warnings().iter().map(|w| serde_json::json!({"message": w.to_string()})).collect::<Vec<_>>(),
                    "file": file.to_string_lossy()
                });
                println!("{}", serde_json::to_string_pretty(&json_result).unwrap());
                if result.has_errors() {
                    std::process::exit(1);
                }
                return;
            }

            println!("Configuration validation:");
            println!("  Schema version: {}", config.schema_version);
            println!("  Game ID:        {}", config.game.game_id);
            println!("  Environment:    {}", config.game.environment);

            if result.has_errors() {
                println!("  All fields:     INVALID");
                println!();
                for diag in &result.diagnostics {
                    println!("  {diag}");
                }
                std::process::exit(1);
            } else if result.has_warnings() {
                println!("  All fields:     VALID (with warnings)");
                println!();
                for diag in &result.diagnostics {
                    println!("  {diag}");
                }
            } else {
                println!("  All fields:     VALID");
                println!("  No security warnings");
            }
        }
        Err(e) => {
            if json_output {
                let err_result = serde_json::json!({
                    "valid": false,
                    "errors": [{"message": e.to_string(), "code": "PARSE_ERROR"}],
                    "warnings": []
                });
                println!("{}", serde_json::to_string_pretty(&err_result).unwrap());
            } else {
                println!("Error: {e}");
            }
            std::process::exit(1);
        }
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
    println!("  musterbox-diagnostics Diagnostics — logging, metrics, health, bundles");
    println!();
    println!(
        "Architecture phase:   Step 11 of 20 — Observability, Diagnostics, Security Hardening"
    );
    println!("  musterbox-event-plane  WebSocket event plane — state machine, heartbeats, resume");
    println!("  musterbox-session      Session security — short-lived credentials, token refresh");
    println!("  musterbox-client       Client — outbound pipeline orchestration");
    println!("Backend integration:  DISCONNECTED_BY_DESIGN");
    println!("Unity adapter:        IMPLEMENTED (adapters/unity/)");
    println!("Godot adapter:        IMPLEMENTED (adapters/godot/)");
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

fn cmd_config_generate(schema_version: u32, json: bool) {
    if json {
        let cfg = musterbox_config::MusterBoxConfig {
            websocket: musterbox_config::WebSocketConfig::default(),
            session: musterbox_config::SessionConfig::default(),
            auth: musterbox_config::AuthConfig::default(),
            schema_version,
            game: musterbox_config::GameConfig {
                game_id: "my-game".to_owned(),
                display_name: "My Game".to_owned(),
                environment: musterbox_config::Environment::Sandbox,
            },
            sdk: musterbox_config::SdkConfig::default(),
            transport: musterbox_config::TransportConfig::default(),
            events: musterbox_config::EventConfig::default(),
            diagnostics: musterbox_config::DiagnosticsConfig::default(),
        };
        match serde_json::to_string_pretty(&cfg) {
            Ok(json_str) => println!("{json_str}"),
            Err(e) => {
                println!("Error serializing configuration: {e}");
                std::process::exit(1);
            }
        }
        return;
    }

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
    println!("# [auth]");
    println!("  # base_url_override = \"https://api.example.com/api/v1\"");
    println!("  # device_id = \"device-1234\"");
    println!("  # device_name = \"My Device\"");
    println!("  # device_os = \"macos\"");
    println!("  # one_click = false");
    println!("  # clock_skew_grace_ms = 30000");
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

// ── Protocol commands ─────────────────────────────────────────────

fn cmd_protocol_version(json: bool) {
    let v = musterbox_protocol::ProtocolVersion::CURRENT;
    if json {
        let abi = format!(
            "{}.{}.{}",
            musterbox_ffi::ABI_VERSION_MAJOR,
            musterbox_ffi::ABI_VERSION_MINOR,
            musterbox_ffi::ABI_VERSION_PATCH
        );
        let out = serde_json::json!({
            "protocol_version": format!("{v}"),
            "sdk_version": env!("CARGO_PKG_VERSION"),
            "abi_version": abi,
        });
        println!("{}", serde_json::to_string_pretty(&out).unwrap());
        return;
    }

    println!("MusterBox Protocol");
    println!("  Version:          {v}");
    println!(
        "  Envelope limit:   {} bytes",
        musterbox_protocol::MAX_ENVELOPE_SIZE
    );
    println!("  Max extensions:   {}", musterbox_protocol::MAX_EXTENSIONS);
}

fn cmd_protocol_registry() {
    let registry = musterbox_protocol::registry::build_default_registry();
    let mut kinds: Vec<&str> = registry.kinds();
    kinds.sort();

    println!(
        "MusterBox Protocol — Message Registry ({} kinds)",
        kinds.len()
    );
    println!();

    let mut current_category = String::new();
    for kind in &kinds {
        if let Some(reg) = registry.get(kind) {
            if reg.category != current_category {
                current_category = reg.category.clone();
                println!("  [{current_category}]");
            }
            let resp = if reg.requires_response {
                " [response]"
            } else {
                ""
            };
            println!("    {:<40} {}{}", reg.kind, reg.description, resp);
        }
    }
}

fn cmd_protocol_validate(file: &std::path::Path) {
    if !file.exists() {
        println!("Error: File not found: {}", file.display());
        std::process::exit(1);
    }

    let content = match std::fs::read_to_string(file) {
        Ok(c) => c,
        Err(e) => {
            println!("Error reading file: {e}");
            std::process::exit(1);
        }
    };

    let value: serde_json::Value = match serde_json::from_str(&content) {
        Ok(v) => v,
        Err(e) => {
            println!("Validation FAILED — invalid JSON: {e}");
            std::process::exit(1);
        }
    };

    let mut errors: Vec<String> = Vec::new();

    // Resolve envelope — either top-level or nested under metadata.envelope
    let envelope = value
        .get("metadata")
        .and_then(|m| m.get("envelope"))
        .unwrap_or(&value);

    // Check protocol version
    if let Some(ver) = envelope.get("protocol_version") {
        let major = ver.get("major").and_then(|v| v.as_u64());
        let minor = ver.get("minor").and_then(|v| v.as_u64());
        match (major, minor) {
            (Some(m), _) if m != 1 => {
                errors.push(format!(
                    "MBX-PROTOCOL-001: unsupported major version {m} (expected 1)"
                ));
            }
            (None, _) => {
                errors.push("MBX-PROTOCOL-001: missing protocol_version.major".into());
            }
            _ => {}
        }
    } else {
        errors.push("MBX-PROTOCOL-003: missing required field 'protocol_version'".into());
    }

    // Check message ID
    if let Some(id) = envelope
        .get("message_id")
        .or_else(|| value.get("message_id"))
    {
        if let Some(s) = id.as_str() {
            if s.is_empty() {
                errors.push("MBX-PROTOCOL-004: empty message_id".into());
            }
            if s.len() > 128 {
                errors.push("MBX-PROTOCOL-004: message_id exceeds 128 characters".into());
            }
        } else {
            errors.push("MBX-PROTOCOL-004: message_id must be a string".into());
        }
    } else {
        errors.push("MBX-PROTOCOL-003: missing required field 'message_id'".into());
    }

    // Check category
    if let Some(cat) = value.get("category") {
        let valid = matches!(
            cat.as_str(),
            Some("command" | "event" | "response" | "acknowledgement" | "error" | "control")
        );
        if !valid {
            errors.push(format!(
                "MBX-PROTOCOL-002: invalid category: {}",
                cat.as_str().unwrap_or("<non-string>")
            ));
        }
    }

    // Check timestamp in envelope
    if let Some(created) = envelope.get("created_at") {
        if let Some(s) = created.as_str() {
            if !s.ends_with('Z') {
                errors.push("MBX-PROTOCOL-005: timestamp must end with 'Z' for UTC".into());
            }
        }
    }

    if errors.is_empty() {
        println!("Validation PASSED — message is structurally valid.");
    } else {
        println!("Validation FAILED — {} error(s):", errors.len());
        println!();
        for err in &errors {
            println!("  {err}");
        }
        std::process::exit(1);
    }
}

fn cmd_protocol_inspect(file: &std::path::Path) {
    if !file.exists() {
        println!("Error: File not found: {}", file.display());
        std::process::exit(1);
    }

    let content = match std::fs::read_to_string(file) {
        Ok(c) => c,
        Err(e) => {
            println!("Error reading file: {e}");
            std::process::exit(1);
        }
    };

    let value: serde_json::Value = match serde_json::from_str(&content) {
        Ok(v) => v,
        Err(e) => {
            println!("Error parsing JSON: {e}");
            std::process::exit(1);
        }
    };

    println!("MusterBox Protocol — Message Inspection");
    println!();

    // Resolve envelope — either top-level or nested under metadata.envelope
    let envelope = value
        .get("metadata")
        .and_then(|m| m.get("envelope"))
        .unwrap_or(&value);

    if let Some(ver) = envelope.get("protocol_version") {
        let major = ver
            .get("major")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(0);
        let minor = ver
            .get("minor")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(0);
        println!("  Protocol version: {major}.{minor}");
    }

    if let Some(id) = envelope
        .get("message_id")
        .or_else(|| value.get("message_id"))
        .and_then(|v| v.as_str())
    {
        println!("  Message ID:       {id}");
    }

    if let Some(cat) = value.get("category").and_then(|v| v.as_str()) {
        println!("  Category:         {cat}");
    }

    if let Some(created) = envelope.get("created_at").and_then(|v| v.as_str()) {
        println!("  Created at:       {created}");
    }
    if let Some(session) = envelope.get("session_id").and_then(|v| v.as_str()) {
        println!("  Session ID:       {session}");
    }
    if let Some(game) = envelope.get("game_id").and_then(|v| v.as_str()) {
        println!("  Game ID:          {game}");
    }
    if let Some(seq) = envelope.get("sequence") {
        let val = seq
            .get("value")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(0);
        let scope = seq.get("scope").and_then(|v| v.as_str()).unwrap_or("?");
        println!("  Sequence:         {scope}:{val}");
    }

    if let Some(meta) = value.get("metadata") {
        if let Some(kind) = meta.get("command_kind").or_else(|| meta.get("event_kind")) {
            if let Some(s) = kind.as_str() {
                println!("  Message kind:     {s}");
            }
        }
        if let Some(status) = meta.get("status") {
            if let Some(s) = status.as_str() {
                println!("  Ack status:       {s}");
            }
        }
    }

    if let Some(outcome) = value.get("outcome") {
        if outcome.get("accepted").is_some() {
            println!("  Outcome:          accepted");
        } else if let Some(err) = outcome.get("rejected") {
            let code = err.get("code").and_then(|v| v.as_str()).unwrap_or("?");
            let msg = err.get("message").and_then(|v| v.as_str()).unwrap_or("");
            println!("  Outcome:          rejected [{code}] {msg}");
        } else if let Some(def) = outcome.get("deferred") {
            let ref_id = def.get("reference").and_then(|v| v.as_str()).unwrap_or("?");
            println!("  Outcome:          deferred (ref: {ref_id})");
        }
    }

    println!();
    println!("Pretty-printed JSON:");
    println!();
    if let Ok(pretty) = serde_json::to_string_pretty(&value) {
        println!("{pretty}");
    }
}

fn cmd_protocol_canonicalize(file: &std::path::Path) {
    if !file.exists() {
        println!("Error: File not found: {}", file.display());
        std::process::exit(1);
    }

    let content = match std::fs::read_to_string(file) {
        Ok(c) => c,
        Err(e) => {
            println!("Error reading file: {e}");
            std::process::exit(1);
        }
    };

    // Parse and re-serialize to normalize
    let value: serde_json::Value = match serde_json::from_str(&content) {
        Ok(v) => v,
        Err(e) => {
            println!("Error parsing JSON: {e}");
            std::process::exit(1);
        }
    };

    match serde_json::to_string(&value) {
        Ok(json) => println!("{json}"),
        Err(e) => {
            println!("Error serializing: {e}");
            std::process::exit(1);
        }
    }
}

fn cmd_protocol_fingerprint(file: &std::path::Path) {
    if !file.exists() {
        println!("Error: File not found: {}", file.display());
        std::process::exit(1);
    }

    let content = match std::fs::read_to_string(file) {
        Ok(c) => c,
        Err(e) => {
            println!("Error reading file: {e}");
            std::process::exit(1);
        }
    };

    let value: serde_json::Value = match serde_json::from_str(&content) {
        Ok(v) => v,
        Err(e) => {
            println!("Error parsing JSON: {e}");
            std::process::exit(1);
        }
    };

    match musterbox_protocol::fingerprint::ContentFingerprint::from_json(&value) {
        Ok(fp) => {
            println!("SHA-256: {}", fp.to_hex());
        }
        Err(e) => {
            println!("Error computing fingerprint: {e}");
            std::process::exit(1);
        }
    }
}

fn cmd_protocol_schema() {
    let schema = serde_json::json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$id": "https://musterbox.dev/schemas/protocol/v1",
        "title": "MusterBox Protocol v1",
        "description": "JSON Schema for MusterBox SDK Protocol version 1.x message envelopes",
        "type": "object",
        "required": ["protocol_version", "message_id"],
        "properties": {
            "protocol_version": {
                "type": "object",
                "required": ["major", "minor"],
                "properties": {
                    "major": { "type": "integer", "const": 1 },
                    "minor": { "type": "integer", "minimum": 0 }
                }
            },
            "message_id": { "type": "string", "minLength": 1, "maxLength": 128 },
            "category": {
                "type": "string",
                "enum": ["command", "event", "response", "acknowledgement", "error", "control"]
            }
        }
    });

    match serde_json::to_string_pretty(&schema) {
        Ok(json) => println!("{json}"),
        Err(e) => {
            println!("Error: {e}");
            std::process::exit(1);
        }
    }
}

fn cmd_protocol_negotiate(local_versions: &str, remote_versions: &str) {
    let local: Vec<String> = local_versions
        .split(',')
        .map(|s| s.trim().to_string())
        .collect();
    let remote: Vec<String> = remote_versions
        .split(',')
        .map(|s| s.trim().to_string())
        .collect();

    println!("MusterBox Protocol — Compatibility Negotiation");
    println!();
    println!("  Local versions:   {local_versions}");
    println!("  Remote versions:  {remote_versions}");
    println!();

    // Find common versions
    let common: Vec<&String> = local.iter().filter(|v| remote.contains(v)).collect();

    if common.is_empty() {
        println!("  Result:           INCOMPATIBLE");
        println!("  Reason:           No common protocol versions");
        println!("  Local offered:    {}", local.join(", "));
        println!("  Remote offered:   {}", remote.join(", "));
    } else {
        // Pick the highest common version
        let negotiated = match common.last() {
            Some(v) => *v,
            None => unreachable!(),
        };
        println!("  Result:           COMPATIBLE");
        println!("  Negotiated:       {negotiated}");

        if local.len() > 1 || remote.len() > 1 {
            println!("  Local offered:    {}", local.join(", "));
            println!("  Remote offered:   {}", remote.join(", "));
        }
    }
}
