use std::path::PathBuf;

use clap::{Args, Subcommand};

use musterbox_sdk::{MusterBoxSdk, ShutdownMode, TickBudget, UnvalidatedConfig, ValidationMode};

#[derive(Subcommand)]
pub enum SdkAction {
    /// Display SDK version, protocol version, and ABI version
    Version,
    /// Display only the ABI version (for engine adapter compatibility checks)
    AbiVersion,
    /// Initialize SDK, start, submit test event, poll, shut down
    SmokeTest(SmokeTestArgs),
}

#[derive(Args)]
pub struct SmokeTestArgs {
    /// Path to configuration file (default: musterbox.toml)
    #[arg(short, long, default_value = "musterbox.toml")]
    pub config: PathBuf,
}

pub fn cmd_sdk_version() {
    println!("MusterBox SDK Version");
    println!("  SDK:             {}", musterbox_sdk::SDK_VERSION);
    println!(
        "  ABI:             {}.{}.{}",
        musterbox_sdk::ABI_VERSION_MAJOR,
        musterbox_sdk::ABI_VERSION_MINOR,
        musterbox_sdk::ABI_VERSION_PATCH,
    );
    println!(
        "  Protocol:        {} (query via `musterbox protocol version`)",
        musterbox_protocol::ProtocolVersion::CURRENT
    );
    println!("  Rust edition:    2024");
    let profile = option_env!("PROFILE").unwrap_or("unknown");
    println!("  Build profile:   {profile}");
}

pub fn cmd_sdk_abi_version() {
    println!(
        "{}.{}.{}",
        musterbox_sdk::ABI_VERSION_MAJOR,
        musterbox_sdk::ABI_VERSION_MINOR,
        musterbox_sdk::ABI_VERSION_PATCH,
    );
}

pub fn cmd_sdk_smoke_test(args: &SmokeTestArgs) {
    let path = &args.config;
    if !path.exists() {
        println!("Error: config file not found: {}", path.display());
        std::process::exit(1);
    }
    let contents = match std::fs::read_to_string(path) {
        Ok(c) => c,
        Err(e) => {
            println!("Error: cannot read config: {e}");
            std::process::exit(1);
        }
    };
    let raw_cfg: musterbox_config::MusterBoxConfig = match toml::from_str(&contents) {
        Ok(c) => c,
        Err(e) => {
            println!("Error: config parse error: {e}");
            std::process::exit(1);
        }
    };
    let unvalidated = UnvalidatedConfig::new(raw_cfg);
    let validated = match unvalidated.validate(ValidationMode::Standard) {
        Ok(v) => v,
        Err(e) => {
            println!("Config validation failed:");
            for d in &e.diagnostics {
                println!("  {d}");
            }
            std::process::exit(1);
        }
    };

    println!("MusterBox SDK — Smoke Test");
    println!();
    println!("  Phase 1/6: Initializing SDK ...");
    let sdk = match MusterBoxSdk::initialize(validated) {
        Ok(s) => s,
        Err(e) => {
            println!("  FAILED: {e}");
            std::process::exit(1);
        }
    };
    println!("  OK");

    println!("  Phase 2/6: Starting SDK ...");
    if let Err(e) = sdk.start() {
        println!("  FAILED: {e}");
        std::process::exit(1);
    }
    println!("  OK");

    println!("  Phase 3/6: Submitting test event ...");
    match sdk.submit_event("sdk.smoke_test", b"{}") {
        Ok(id) => println!("  OK (id: {id})"),
        Err(e) => {
            println!("  FAILED: {e}");
            std::process::exit(1);
        }
    }

    println!("  Phase 4/6: Polling events ...");
    let events = sdk.poll_events(10);
    println!("  OK ({} event(s))", events.len());

    println!("  Phase 5/6: Ticking (manual mode) ...");
    let budget = TickBudget::default();
    match sdk.tick(budget) {
        Ok(result) => println!(
            "  OK (commands: {}, events: {})",
            result.commands_processed, result.events_emitted
        ),
        Err(e) => {
            println!("  FAILED: {e}");
            std::process::exit(1);
        }
    }

    println!("  Phase 6/6: Shutting down SDK ...");
    if let Err(e) = sdk.shutdown(ShutdownMode::Graceful) {
        println!("  FAILED: {e}");
        std::process::exit(1);
    }
    println!("  OK");

    println!();
    println!("Smoke test PASSED — all 6 phases completed successfully.");
}
