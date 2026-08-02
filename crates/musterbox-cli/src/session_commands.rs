use std::path::PathBuf;

use clap::{Args, Subcommand};

#[derive(Subcommand)]
pub enum SessionAction {
    Authenticate(AuthenticateArgs),
    Status(StatusArgs),
    Logout(LogoutArgs),
}

#[derive(Args)]
pub struct AuthenticateArgs {
    #[arg(short, long, default_value = "musterbox.toml")]
    pub config: PathBuf,
    #[arg(short, long)]
    pub game_id: String,
}

#[derive(Args)]
pub struct StatusArgs {
    #[arg(short, long, default_value = "musterbox.toml")]
    pub config: PathBuf,
}

#[derive(Args)]
pub struct LogoutArgs {
    #[arg(short, long, default_value = "musterbox.toml")]
    pub config: PathBuf,
}

pub fn cmd_session_authenticate(args: &AuthenticateArgs) {
    let config = match load_config(&args.config) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Error: {e}");
            return;
        }
    };
    println!("Session Authenticate");
    println!("  Config:          {}", args.config.display());
    println!("  Game ID:         {}", args.game_id);
    println!();
    println!(
        "  Credential store:    {}",
        config.session.credential_store_type
    );
    println!(
        "  Token refresh pct:   {}",
        config.session.token_refresh_threshold_percent
    );
    println!();
    println!("  [local-only] Authentication would request credentials via HTTP control plane.");
    println!("  No backend contacted.");
}

pub fn cmd_session_status(args: &StatusArgs) {
    let config = match load_config(&args.config) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Error: {e}");
            return;
        }
    };
    println!("Session Status");
    println!("  Config:          {}", args.config.display());
    println!("  Game ID:         {}", config.game.game_id);
    println!("  Environment:     {}", config.game.environment);
    println!();
    println!(
        "  Credential store:    {}",
        config.session.credential_store_type
    );
    println!(
        "  Token refresh pct:   {}",
        config.session.token_refresh_threshold_percent
    );
    println!();
    println!(
        "  WebSocket URL:       {}",
        config
            .websocket
            .url_override
            .as_deref()
            .unwrap_or("(default)")
    );
    println!(
        "  WS connect timeout:  {}ms",
        config.websocket.connect_timeout_ms
    );
    println!(
        "  WS heartbeat:        {}ms interval, {}ms timeout",
        config.websocket.heartbeat_interval_ms, config.websocket.heartbeat_timeout_ms
    );
    println!(
        "  Max reconnect:       {}",
        config.websocket.max_reconnect_attempts
    );
    println!();
    println!("  [local-only] Session status displayed without contacting backend.");
}

pub fn cmd_session_logout(args: &LogoutArgs) {
    match load_config(&args.config) {
        Ok(c) => {
            println!("Session Logout");
            println!("  Config:  {}", args.config.display());
            println!("  Game:    {}", c.game.game_id);
            println!();
            println!("  Credentials would be cleared from store.");
            println!("  No backend contacted.");
        }
        Err(e) => {
            eprintln!("Error: {e}");
        }
    }
}

fn load_config(path: &PathBuf) -> Result<musterbox_config::MusterBoxConfig, String> {
    let contents = std::fs::read_to_string(path)
        .map_err(|e| format!("cannot read config file '{}': {e}", path.display()))?;
    musterbox_config::MusterBoxConfig::from_toml_str(&contents)
        .map_err(|e| format!("config parse error: {e}"))
}
