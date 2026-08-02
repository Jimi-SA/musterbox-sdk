//! `xtask` — workspace automation tasks for the MusterBox SDK.
//!
//! Current tasks:
//!
//! - `xtask release --version <semver> [--dry-run]` — orchestrate a
//!   cross-platform SDK release (version bump, changelog, builds, packaging,
//!   checksums, SBOM, compatibility manifest).
//! - `xtask release --version <semver> --manifest-only` — regenerate only the
//!   compatibility manifest (used by the CI release workflow).

mod release;

use clap::{Args, Parser, Subcommand};

use crate::release::{run, ReleaseOptions};

#[derive(Debug, Parser)]
#[command(
    name = "xtask",
    about = "MusterBox SDK workspace automation",
    disable_version_flag = true
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Orchestrate a cross-platform SDK release.
    Release(ReleaseArgs),
}

#[derive(Debug, Args)]
struct ReleaseArgs {
    /// Target SemVer version, e.g. 1.0.0.
    #[arg(long)]
    version: String,

    /// Simulate the release: print every operation without modifying files.
    #[arg(long)]
    dry_run: bool,

    /// Only regenerate the compatibility manifest for the given version.
    #[arg(long)]
    manifest_only: bool,
}

fn main() -> std::process::ExitCode {
    let cli = Cli::parse();
    let result = match cli.command {
        Command::Release(args) => run(&ReleaseOptions {
            version: args.version,
            dry_run: args.dry_run,
            manifest_only: args.manifest_only,
        }),
    };

    match result {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("xtask error: {error}");
            std::process::ExitCode::FAILURE
        }
    }
}
