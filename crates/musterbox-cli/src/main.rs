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
//! - `musterbox protocol version` — Display current protocol version.
//! - `musterbox protocol registry` — List registered message kinds.
//! - `musterbox protocol validate` — Validate a JSON message file.
//! - `musterbox protocol inspect` — Inspect a JSON protocol message.
//! - `musterbox protocol canonicalize` — Output canonical JSON form.
//! - `musterbox protocol fingerprint` — Compute SHA-256 fingerprint.
//! - `musterbox protocol schema` — Output the JSON Schema for protocol.
//! - `musterbox protocol negotiate` — Simulate compatibility negotiation.
//!
//! ## Design
//!
//! The CLI does not connect to any backend. It operates entirely locally.

#![allow(
    clippy::print_stdout,
    clippy::exit,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::redundant_closure_for_method_calls,
    clippy::redundant_pattern_matching,
    clippy::assigning_clones,
    clippy::stable_sort_primitive,
    clippy::option_if_let_else,
    clippy::module_name_repetitions,
    clippy::must_use_candidate,
    clippy::missing_errors_doc,
    clippy::missing_panics_doc,
    clippy::doc_markdown
)]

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
    /// Protocol management commands
    Protocol {
        #[command(subcommand)]
        action: ProtocolAction,
    },
    /// Runtime system commands
    Runtime {
        #[command(subcommand)]
        action: RuntimeAction,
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

#[derive(Subcommand)]
enum ProtocolAction {
    /// Display current protocol version
    Version,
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

#[derive(Subcommand)]
enum RuntimeAction {
    /// Display runtime system information
    Inspect,
    /// Run a quick smoke test of the runtime
    Smoke,
    /// Show runtime lifecycle state machine info
    Lifecycle,
    /// Run a bounded saturation test on event queue
    SaturationTest {
        /// Number of events to push
        #[arg(short, long, default_value = "100")]
        count: usize,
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
            ConfigAction::Generate { schema_version } => cmd_config_generate(schema_version),
            ConfigAction::Schema => cmd_config_schema(),
        },
        Commands::Protocol { action } => match action {
            ProtocolAction::Version => cmd_protocol_version(),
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
        Commands::Runtime { action } => match action {
            RuntimeAction::Inspect => cmd_runtime_inspect(),
            RuntimeAction::Smoke => cmd_runtime_smoke(),
            RuntimeAction::Lifecycle => cmd_runtime_lifecycle(),
            RuntimeAction::SaturationTest { count } => cmd_runtime_saturation(count),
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
    println!("Architecture phase:   Step 3 of 20 — Protocol Contracts");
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

// ── Protocol commands ─────────────────────────────────────────────

fn cmd_protocol_version() {
    let v = musterbox_protocol::ProtocolVersion::CURRENT;
    println!("MusterBox Protocol");
    println!("  Version:          {v}");
    println!(
        "  Envelope limit:   {} bytes",
        musterbox_protocol::MAX_ENVELOPE_SIZE
    );
    println!(
        "  Max extensions:   {}",
        musterbox_protocol::MAX_EXTENSIONS
    );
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
            let resp = if reg.requires_response { " [response]" } else { "" };
            println!(
                "    {:<40} {}{}",
                reg.kind, reg.description, resp
            );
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
    if let Some(id) = envelope.get("message_id").or_else(|| value.get("message_id")) {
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
                errors.push(
                    "MBX-PROTOCOL-005: timestamp must end with 'Z' for UTC".into(),
                );
            }
        }
    }

    if errors.is_empty() {
        println!("Validation PASSED — message is structurally valid.");
    } else {
        println!(
            "Validation FAILED — {} error(s):",
            errors.len()
        );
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
        let major = ver.get("major").and_then(serde_json::Value::as_u64).unwrap_or(0);
        let minor = ver.get("minor").and_then(serde_json::Value::as_u64).unwrap_or(0);
        println!("  Protocol version: {major}.{minor}");
    }

    if let Some(id) = envelope.get("message_id").or_else(|| value.get("message_id")).and_then(|v| v.as_str()) {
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
        let val = seq.get("value").and_then(serde_json::Value::as_u64).unwrap_or(0);
        let scope = seq
            .get("scope")
            .and_then(|v| v.as_str())
            .unwrap_or("?");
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
            let code = err
                .get("code")
                .and_then(|v| v.as_str())
                .unwrap_or("?");
            let msg = err
                .get("message")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            println!("  Outcome:          rejected [{code}] {msg}");
        } else if let Some(def) = outcome.get("deferred") {
            let ref_id = def
                .get("reference")
                .and_then(|v| v.as_str())
                .unwrap_or("?");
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
        println!(
            "  Local offered:    {}",
            local.join(", ")
        );
        println!(
            "  Remote offered:   {}",
            remote.join(", ")
        );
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


// ── Runtime commands ──────────────────────────────────────────────

fn cmd_runtime_inspect() {
    println!("MusterBox Runtime — System Inspection");
    println!();
    println!("  Supported modes:    manual, threaded");
    println!("  Worker classes:     Critical, Restartable, Optional");
    println!("  Panic policy:       CancelAll, RestartWorkers, Propagate");
    println!("  Diagnostic levels:  Off, Summary, Full");
    println!("  Queue defaults:     commands=256, events=1024, timers=128");
    println!("  Cancel token:       cooperative cancellation, shared");
    println!("  Clock:              SystemClock (production), ManualClock (tests)");
    println!("  Tick budget:        configurable max events per tick");
}

fn cmd_runtime_smoke() {
    let runtime = musterbox_runtime::SdkRuntime::new(
        musterbox_runtime::RuntimeOptions::manual(),
    )
    .expect("runtime creation failed");
    let ctrl = runtime.controller();
    ctrl.start().expect("start failed");
    let handle = runtime.handle();
    handle.submit_command("smoke.ping".into()).expect("submit failed");
    std::thread::sleep(std::time::Duration::from_millis(50));
    ctrl.shutdown(true).expect("shutdown failed");
    println!("Runtime smoke test PASSED.");
}

fn cmd_runtime_lifecycle() {
    println!("MusterBox Runtime — Lifecycle State Machine");
    println!();
    println!("  States:");
    println!("    Uninitialized  → Initializing  → Running");
    println!("    Running        → Draining");
    println!("    Draining       → Stopped");
    println!("    Any            → Failed");
    println!();
    println!("  Manual mode:  start/stop controlled by caller");
    println!("  Threaded mode: internal thread with tick loop");
}

fn cmd_runtime_saturation(count: usize) {
    let runtime = musterbox_runtime::SdkRuntime::new(
        musterbox_runtime::RuntimeOptions::manual(),
    )
    .expect("runtime creation failed");
    let ctrl = runtime.controller();
    ctrl.start().expect("start failed");
    let handle = runtime.handle();
    let mut submitted = 0usize;
    let mut dropped = 0usize;
    for i in 0..count {
        match handle.submit_command(format!("saturation.cmd.{i}")) {
            Ok(_) => submitted += 1,
            Err(_) => dropped += 1,
        }
    }
    ctrl.shutdown(true).expect("shutdown failed");
    println!("Saturation test complete:");
    println!("  Submitted: {submitted}");
    println!("  Dropped:   {dropped}");
    println!("  Total:     {count}");
}

