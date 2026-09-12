//! MusterBox SDK — headless Rust example.
//!
//! Demonstrates the complete SDK lifecycle in a plain Rust binary with no
//! game engine: initialize → start → authenticate → submit events → poll →
//! shutdown. The mock authenticator stands in for the MusterBox backend so the
//! example runs fully offline; in production the SDK talks to the real backend
//! and authentication uses `MusterBoxSdk::authenticate`.

use std::sync::Arc;
use std::time::Duration;

use musterbox_config::{
    AuthConfig, DiagnosticsConfig, Environment, EventConfig, GameConfig, LogLevel, MusterBoxConfig,
    SessionConfig, SdkConfig, TransportConfig, UnvalidatedConfig, ValidationMode, WebSocketConfig,
};
use musterbox_runtime::TickBudget;
use musterbox_sdk::{MusterBoxSdk, SdkEvent, ShutdownMode};
use musterbox_testkit::MockAuthenticator;

const GAME_ID: &str = "rust-headless-demo";

fn build_config() -> musterbox_config::ValidatedConfig {
    let raw = MusterBoxConfig {
        schema_version: 1,
        game: GameConfig {
            game_id: GAME_ID.into(),
            display_name: "Rust Headless Demo".into(),
            environment: Environment::Sandbox,
        },
        sdk: SdkConfig {
            log_level: LogLevel::Info,
            offline_buffering: true,
            event_queue_capacity: 256,
            shutdown_timeout_ms: 2000,
        },
        events: EventConfig {
            batch_size: 25,
            flush_interval_ms: 500,
            max_event_size_bytes: 65536,
        },
        websocket: WebSocketConfig {
            url_override: Some("ws://localhost:18080/ws".into()),
            wallet_url_override: None,
            connect_timeout_ms: 5000,
            heartbeat_interval_ms: 30000,
            heartbeat_timeout_ms: 10000,
            max_missed_heartbeats: 3,
            reconnect_delay_ms: 1000,
            max_reconnect_attempts: 3,
            resume_lifetime_secs: 300,
        },
        session: SessionConfig {
            token_refresh_threshold_percent: 80,
            credential_store_type: "in_memory".into(),
        },
        auth: AuthConfig::default(),
        transport: TransportConfig::default(),
        diagnostics: DiagnosticsConfig::default(),
    };
    UnvalidatedConfig::new(raw)
        .validate(ValidationMode::Standard)
        .expect("config must validate")
}

fn main() {
    println!("=== MusterBox SDK — Headless Rust Example ===");

    // 1. Configuration (validated from schema 1)
    let config = build_config();
    println!("config: valid, schema {}, environment sandbox", config.fingerprint());

    // 2. Initialize with a mock backend so the example runs offline
    let sdk = MusterBoxSdk::initialize_with_authenticator(config, Arc::new(MockAuthenticator::new()))
        .expect("initialize");
    println!("sdk: initialized, lifecycle={:?}", sdk.status().lifecycle);

    // 3. Start the runtime
    sdk.start().expect("start");
    println!("sdk: started");

    // 4. Authenticate a session
    let success = sdk
        .authenticate("demo@example.com", "demo-password")
        .expect("authenticate");
    println!(
        "session: authenticated game_id={}, requires_otp={}",
        success.credentials.game_id, success.requires_otp
    );

    // 5. Submit gameplay events
    let mut submitted = 0u32;
    for step in 0..10u32 {
        let payload = format!("{{\"step\":{step},\"value\":{}}}.5", step % 7);
        sdk.submit_event("gameplay.move", payload.as_bytes())
            .expect("submit_event");
        submitted += 1;
    }
    println!("events: submitted {submitted} gameplay.move events");

    // 6. Drive the manual runtime and poll delivered events
    let mut delivered = 0u32;
    for _ in 0..16 {
        let _ = sdk.tick(TickBudget::default());
        for event in sdk.poll_events(64) {
            if let SdkEvent::Lifecycle(l) = event {
                if l.message.contains("event:") {
                    delivered += 1;
                }
            }
        }
        if delivered >= submitted {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    println!("events: {delivered}/{submitted} delivered");

    // 7. Inspect status and diagnostics
    let status = sdk.status();
    println!(
        "status: lifecycle={:?} authenticated={} queue_depth={}",
        status.lifecycle, status.session_authenticated, status.queue_depth
    );
    let diagnostics = sdk.diagnostics_json();
    println!("diagnostics: version={}", diagnostics["sdk_version"]);

    // 8. Graceful shutdown
    sdk.shutdown(ShutdownMode::Graceful).expect("shutdown");
    println!("shutdown: graceful, lifecycle={:?}", sdk.status().lifecycle);

    let ok = delivered == submitted;
    println!("=== HEADLESS EXAMPLE {}", if ok { "PASS" } else { "FAIL" });
    std::process::exit(if ok { 0 } else { 1 });
}
