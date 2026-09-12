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
    /// Account identifier (email or username)
    #[arg(short, long)]
    pub identifier: String,
    /// Account password
    #[arg(short, long)]
    pub password: String,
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
    println!("  Exchanging credentials via HTTP control plane ...");

    let Some(sdk) = build_sdk(&args.config) else {
        return;
    };
    if let Err(e) = sdk.start() {
        eprintln!("Error: SDK start failed: {e}");
        return;
    }
    match sdk.authenticate(&args.identifier, &args.password) {
        Ok(success) => {
            println!();
            println!("  Authentication successful");
            println!("  Session ID:      {}", success.credentials.session_id);
            println!("  Requires OTP:    {}", success.requires_otp);
            println!(
                "  Access expires:  {}ms",
                success
                    .credentials
                    .access_token_expires_at_ms
                    .saturating_sub(success.credentials.issued_at_ms)
            );
        }
        Err(e) => {
            eprintln!();
            eprintln!("  Authentication failed: {e}");
        }
    }
    let _ = sdk.shutdown(musterbox_sdk::ShutdownMode::Graceful);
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
        Ok(_c) => {
            println!("Session Logout");
            println!("  Config:  {}", args.config.display());
            println!();
            println!("  Revoking session via HTTP control plane ...");

            let Some(sdk) = build_sdk(&args.config) else {
                return;
            };
            if let Err(e) = sdk.start() {
                eprintln!("Error: SDK start failed: {e}");
                return;
            }
            match sdk.logout() {
                Ok(()) => println!("  Session revoked and cleared locally."),
                Err(e) => eprintln!("  Logout failed: {e}"),
            }
            let _ = sdk.shutdown(musterbox_sdk::ShutdownMode::Graceful);
        }
        Err(e) => {
            eprintln!("Error: {e}");
        }
    }
}

fn build_sdk(path: &std::path::Path) -> Option<musterbox_sdk::MusterBoxSdk> {
    let contents = std::fs::read_to_string(path).ok()?;
    let raw_cfg: musterbox_config::MusterBoxConfig = toml::from_str(&contents).ok()?;
    let unvalidated = musterbox_sdk::UnvalidatedConfig::new(raw_cfg);
    let validated = match unvalidated.validate(musterbox_sdk::ValidationMode::Standard) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("Config validation failed:");
            for d in &e.diagnostics {
                eprintln!("  {d}");
            }
            return None;
        }
    };
    match musterbox_sdk::MusterBoxSdk::initialize(validated) {
        Ok(s) => Some(s),
        Err(e) => {
            eprintln!("Error: SDK initialization failed: {e}");
            None
        }
    }
}

fn load_config(path: &PathBuf) -> Result<musterbox_config::MusterBoxConfig, String> {
    let contents = std::fs::read_to_string(path)
        .map_err(|e| format!("cannot read config file '{}': {e}", path.display()))?;
    musterbox_config::MusterBoxConfig::from_toml_str(&contents)
        .map_err(|e| format!("config parse error: {e}"))
}
