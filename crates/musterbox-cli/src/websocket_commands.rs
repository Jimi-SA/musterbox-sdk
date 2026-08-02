use std::path::PathBuf;

use clap::{Args, Subcommand};

#[derive(Subcommand)]
pub enum WebSocketAction {
    Diagnose(DiagnoseArgs),
    ResumeSimulate(ResumeSimulateArgs),
}

#[derive(Args)]
pub struct DiagnoseArgs {
    #[arg(short, long, default_value = "musterbox.toml")]
    pub config: PathBuf,
}

#[derive(Args)]
pub struct ResumeSimulateArgs {
    #[arg(short, long, default_value = "musterbox.toml")]
    pub config: PathBuf,
}

pub fn cmd_websocket_diagnose(args: &DiagnoseArgs) {
    let config = match load_config(&args.config) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Error: {e}");
            return;
        }
    };
    println!("WebSocket Diagnose");
    println!("  Config:          {}", args.config.display());
    println!();
    println!(
        "  URL override:        {}",
        config.websocket.url_override.as_deref().unwrap_or("(none)")
    );
    println!(
        "  Connect timeout:     {}ms",
        config.websocket.connect_timeout_ms
    );
    println!(
        "  Heartbeat interval:  {}ms",
        config.websocket.heartbeat_interval_ms
    );
    println!(
        "  Heartbeat timeout:   {}ms",
        config.websocket.heartbeat_timeout_ms
    );
    println!(
        "  Max missed pings:    {}",
        config.websocket.max_missed_heartbeats
    );
    println!(
        "  Reconnect delay:     {}ms",
        config.websocket.reconnect_delay_ms
    );
    println!(
        "  Max reconnect:       {}",
        config.websocket.max_reconnect_attempts
    );
    println!(
        "  Resume lifetime:     {}s",
        config.websocket.resume_lifetime_secs
    );
    println!();
    println!("  Connection state machine states:");
    println!("    DISCONNECTED → CONNECTING → AUTHENTICATING → CONNECTED");
    println!("    CONNECTED → DEGRADED → RECONNECTING → CONNECTED | AUTHENTICATING");
    println!("    * → CLOSING → CLOSED");
    println!();
    println!("  [local-only] Diagnosis without backend contact.");
}

pub fn cmd_websocket_resume_simulate(args: &ResumeSimulateArgs) {
    let config = match load_config(&args.config) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Error: {e}");
            return;
        }
    };
    println!("WebSocket Resume Simulation");
    println!("  Config:          {}", args.config.display());
    println!();
    println!(
        "  Resume token lifetime:  {}s",
        config.websocket.resume_lifetime_secs
    );
    println!(
        "  Max reconnect attempts: {}",
        config.websocket.max_reconnect_attempts
    );
    println!();
    println!("  Resume flow:");
    println!("    1. Preserve last acknowledged inbound sequence");
    println!("    2. Preserve resume token from backend");
    println!("    3. Apply exponential backoff with jitter");
    println!("    4. Send Resume message with token + sequences");
    println!("    5a. ResumeAccepted → receive gap-fill events");
    println!("    5b. ResumeRejected → fall back to full authentication");
    println!();
    println!("  [local-only] Simulation without backend contact.");
}

fn load_config(path: &PathBuf) -> Result<musterbox_config::MusterBoxConfig, String> {
    let contents = std::fs::read_to_string(path)
        .map_err(|e| format!("cannot read config file '{}': {e}", path.display()))?;
    musterbox_config::MusterBoxConfig::from_toml_str(&contents)
        .map_err(|e| format!("config parse error: {e}"))
}
