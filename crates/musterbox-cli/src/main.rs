//! # musterbox-cli
//!
//! MusterBox SDK command-line interface.
//!
//! ## Current commands
//!
//! - `musterbox version` — Display SDK version information.
//! - `musterbox workspace-info` — Display workspace crate inventory and status.
//!
//! ## Design
//!
//! The CLI does not connect to any backend. It operates entirely locally.

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "musterbox",
    about = "MusterBox cross-engine SDK CLI",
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
}

fn main() {
    let cli = Cli::parse();

    match cli.command {
        Commands::Version => cmd_version(),
        Commands::WorkspaceInfo => cmd_workspace_info(),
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
    println!("  musterbox-cli        CLI — this tool");
    println!();
    println!("Architecture phase:   Step 1 of 20 — Foundation and Isolation");
    println!("Backend integration:  DISCONNECTED_BY_DESIGN");
    println!("Unity adapter:        NOT_IMPLEMENTED");
    println!("Godot adapter:        NOT_IMPLEMENTED");
    println!("Current step:         1 of 20");
}

#[cfg(test)]
mod tests {
    use assert_cmd::Command;
    use predicates::prelude::*;

    #[test]
    fn version_command_succeeds() {
        Command::cargo_bin("musterbox")
            .unwrap()
            .arg("version")
            .assert()
            .success()
            .stdout(predicate::str::contains("MusterBox SDK"));
    }

    #[test]
    fn workspace_info_command_succeeds() {
        Command::cargo_bin("musterbox")
            .unwrap()
            .arg("workspace-info")
            .assert()
            .success()
            .stdout(predicate::str::contains("DISCONNECTED_BY_DESIGN"));
    }
}
