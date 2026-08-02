use std::path::PathBuf;

use clap::{Args, Subcommand};

#[derive(Subcommand)]
pub enum PipelineAction {
    Status(StatusArgs),
    Drain(DrainArgs),
}

#[derive(Args)]
pub struct StatusArgs {
    #[arg(short, long, default_value = "musterbox.toml")]
    pub config: PathBuf,
}

#[derive(Args)]
pub struct DrainArgs {
    #[arg(short, long, default_value = "musterbox.toml")]
    pub config: PathBuf,
}

pub fn cmd_pipeline_status(args: &StatusArgs) {
    let config = match load_config(&args.config) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Error: {e}");
            return;
        }
    };
    println!("Outbound Pipeline Status");
    println!("  Config:          {}", args.config.display());
    println!();
    println!("  Batch size:          {}", config.events.batch_size);
    println!(
        "  Flush interval:      {}ms",
        config.events.flush_interval_ms
    );
    println!(
        "  Max event size:      {} bytes",
        config.events.max_event_size_bytes
    );
    println!();
    println!("  Pipeline stages:");
    println!("    1. Protocol validation");
    println!("    2. Sequence assignment (monotonic, per-session)");
    println!("    3. Event ID assignment (UUIDv7)");
    println!("    4. In-memory submission queue (bounded)");
    println!("    5. Storage journal append (Pending state)");
    println!("    6. Batch formation (count/size/interval)");
    println!("    7. WebSocket send (Claimed state)");
    println!("    8. Backend acknowledgement");
    println!("    9. Dead-letter after retry exhaustion");
    println!();
    println!("  [local-only] Status displayed without backend contact.");
}

pub fn cmd_pipeline_drain(args: &DrainArgs) {
    let config = match load_config(&args.config) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Error: {e}");
            return;
        }
    };
    println!("Pipeline Drain");
    println!("  Config:          {}", args.config.display());
    println!();
    println!("  Batch size:    {}", config.events.batch_size);
    println!();
    println!("  Draining all pending events from storage journal...");
    println!("  [local-only] Drain simulated without backend contact.");
}

fn load_config(path: &PathBuf) -> Result<musterbox_config::MusterBoxConfig, String> {
    let contents = std::fs::read_to_string(path)
        .map_err(|e| format!("cannot read config file '{}': {e}", path.display()))?;
    musterbox_config::MusterBoxConfig::from_toml_str(&contents)
        .map_err(|e| format!("config parse error: {e}"))
}
