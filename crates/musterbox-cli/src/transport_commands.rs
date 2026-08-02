use std::path::{Path, PathBuf};
use std::time::Instant;

use clap::{Args, Subcommand};
use musterbox_config::{Environment, MusterBoxConfig};

use musterbox_transport::{ControlPlaneClient, DefaultEndpointResolver};

#[derive(Debug, Args)]
pub struct TransportCommand {
    #[command(subcommand)]
    pub action: TransportAction,
}

#[derive(Debug, Subcommand)]
pub enum TransportAction {
    /// Ping a control-plane endpoint and measure latency
    Ping {
        /// URL to ping (e.g. `<https://sandbox-api.musterbox.dev/health>`)
        url: String,
        /// Number of pings to send
        #[arg(long, default_value = "3")]
        count: u32,
        /// Timeout in seconds for each request
        #[arg(long, default_value = "5")]
        timeout: u64,
    },
    /// Diagnose transport connectivity from config
    Diagnose {
        /// Path to maysterbox configuration file
        #[arg(short, long, default_value = "musterbox.toml")]
        config: PathBuf,
    },
}

pub fn cmd_transport_ping(url: &str, count: u32, timeout_secs: u64) {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("failed to build tokio runtime");
    rt.block_on(async {
        run_ping(url, count, timeout_secs).await;
    });
}

pub fn cmd_transport_diagnose(config_path: &Path) {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("failed to build tokio runtime");
    rt.block_on(async {
        run_diagnose(config_path).await;
    });
}

async fn run_ping(url: &str, count: u32, timeout_secs: u64) {
    println!("Transport Ping");
    println!("  URL:     {url}");
    println!("  Count:   {count}");
    println!("  Timeout: {timeout_secs}s");
    println!();

    let tconfig = musterbox_config::TransportConfig {
        request_timeout_ms: timeout_secs * 1000,
        connect_timeout_ms: 5000,
        max_retry_attempts: 1,
        retry_base_delay_ms: 100,
        retry_max_delay_ms: 500,
    };

    let resolver = DefaultEndpointResolver::with_base_url(Environment::Local, url.to_string());
    let client = match ControlPlaneClient::new(Box::new(resolver), &tconfig) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Failed to create transport client: {}", e);
            return;
        }
    };

    let mut successes = 0u32;
    let mut total_latency = std::time::Duration::ZERO;

    for i in 0..count {
        let start = Instant::now();
        let result = client
            .send_request(
                reqwest::Method::GET,
                "/",
                None::<&serde_json::Value>,
                false,
                None,
                None,
            )
            .await;
        let elapsed = start.elapsed();

        match result {
            Ok(msg) => {
                successes += 1;
                total_latency += elapsed;
                println!(
                    "  Ping {} — {}ms (category: {})",
                    i + 1,
                    elapsed.as_millis(),
                    msg.category()
                );
            }
            Err(e) => {
                println!(
                    "  Ping {} — {}ms (error: [{}] {})",
                    i + 1,
                    elapsed.as_millis(),
                    e.code_str(),
                    e.message
                );
            }
        }
    }

    println!();
    if successes > 0 {
        let avg = total_latency / successes;
        println!(
            "  Results: {}/{} successful, avg latency: {}ms",
            successes,
            count,
            avg.as_millis()
        );
    } else {
        println!("  Results: 0/{} successful", count);
    }
}

async fn run_diagnose(config_path: &Path) {
    println!("Transport Diagnostics");
    println!("  Config: {}", config_path.display());
    println!();

    let contents = match std::fs::read_to_string(config_path) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Failed to read config: {}", e);
            return;
        }
    };

    let parsed = match MusterBoxConfig::from_toml_str(&contents) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Failed to parse config: {:?}", e);
            return;
        }
    };

    println!("  Environment: {:?}", parsed.game.environment);
    println!("  Game ID:     {}", parsed.game.game_id);
    println!();

    let resolver = DefaultEndpointResolver::new(parsed.game.environment);
    let tconfig = musterbox_config::TransportConfig {
        request_timeout_ms: 5000,
        connect_timeout_ms: 3000,
        max_retry_attempts: 1,
        retry_base_delay_ms: 100,
        retry_max_delay_ms: 500,
    };
    let client = match ControlPlaneClient::new(Box::new(resolver), &tconfig) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Failed to create transport client: {}", e);
            return;
        }
    };

    let endpoints = [
        ("health", "/v1/health"),
        ("session", "/v1/session"),
        ("compatibility", "/v1/compatibility"),
    ];

    for (name, path) in &endpoints {
        match client.endpoint_resolver().resolve_control_plane_url(path) {
            Ok(raw) => println!(
                "  {} endpoint: {}",
                name,
                musterbox_transport::redact::redact_url(&raw)
            ),
            Err(e) => println!("  {} endpoint: (unresolvable: {})", name, e.message),
        }

        let start = Instant::now();
        let result = client
            .send_request(
                reqwest::Method::GET,
                path,
                None::<&serde_json::Value>,
                false,
                None,
                None,
            )
            .await;
        let elapsed = start.elapsed();

        match result {
            Ok(_) => println!("    Reachable ({}ms)", elapsed.as_millis()),
            Err(e) => println!(
                "    Unreachable ({}ms): [{}] {}",
                elapsed.as_millis(),
                e.code_str(),
                e.message
            ),
        }
        println!();
    }
}
