//! Runnable demo: the secure-purchase relay — mint a one-time PIN session and,
//! on a live backend, verify a PIN.
//!
//! Run from the workspace root:
//!
//! ```console
//! $ cargo run -p musterbox-bevy --example purchases
//! ```
//!
//! **Offline**, the mint fails fast with a canonical core code
//! (`MBX-SDK-008`, unauthenticated) because the session-backed purchase client
//! reads its bearer token from the SDK session. **Against a live backend**,
//! authenticate first, then the same code reaches `PreflightReady`, the demo
//! attaches the one-time session to an entity via [`MusterBoxPinSession`], and
//! a player-submitted PIN is verified with `verify_pin`.

use bevy_app::{App, AppExit, Update};
use bevy_ecs::prelude::*;
use musterbox_bevy::prelude::*;
use musterbox_config::ValidationMode;
use tracing::{debug, info, warn};

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    let raw = MusterBoxConfig::from_json_str(
        r#"{"schema_version":1,"game":{"game_id":"bevy-purchase-demo","display_name":"Bevy Purchase Demo","environment":"sandbox"},"sdk":{"shutdown_timeout_ms":200}}"#,
    )
    .expect("valid config json");

    let plugin = MusterBoxPlugin::new(UnvalidatedConfig::new(raw), ValidationMode::Standard)
        .expect("configuration validates");

    App::new()
        .add_plugins(plugin)
        .init_resource::<PurchaseDemo>()
        .add_systems(
            Update,
            purchase_demo.after(musterbox_bevy::systems::musterbox_poll_events),
        )
        .run();
}

#[derive(Resource, Default)]
struct PurchaseDemo {
    mint_sent: bool,
    verify_sent: bool,
    finished: bool,
    settling_frames: u32,
}

fn purchase_demo(
    mut state: ResMut<PurchaseDemo>,
    mut events: MessageReader<MusterBoxPurchaseEvent>,
    mut purchase: ResMut<MusterBoxPurchaseCommands>,
    mut spawn: Commands,
    mut exit: MessageWriter<AppExit>,
) {
    for event in events.read() {
        match event {
            MusterBoxPurchaseEvent::PreflightReady { session } => {
                info!(
                    "pre-flight passed — one-time session {} ready (env {}, expires {}ms)",
                    session.session_id, session.env_level, session.expires_in_ms
                );
                // Attach the one-time session to an entity so the purchase UI
                // can drive the verify step.
                spawn.spawn(MusterBoxPinSession(session.clone()));
                if !state.verify_sent {
                    state.verify_sent = true;
                    purchase.verify_pin(
                        session,
                        "1234",
                        VerifyRequest::new(4.99, "0xDEMO", "demo-idem-1"),
                    );
                }
            }
            MusterBoxPurchaseEvent::PreflightBlocked { level, risks } => {
                warn!("purchase blocked — environment {level}: {risks:?}");
                state.finished = true;
            }
            MusterBoxPurchaseEvent::VerifyValid { payload } => {
                info!("PIN verified: {payload}");
                state.finished = true;
            }
            MusterBoxPurchaseEvent::VerifyWrongPin { locked, attempts } => {
                warn!("wrong PIN (attempt {attempts}, locked={locked})");
            }
            MusterBoxPurchaseEvent::VerifyFailed { code, message } => {
                warn!("PIN verification failed: {code} — {message}");
                state.finished = true;
            }
            MusterBoxPurchaseEvent::SecurityEventReported { event_type } => {
                debug!("security event reported: {event_type}");
            }
            MusterBoxPurchaseEvent::Failed {
                command,
                code,
                message,
            } => {
                warn!("{command} failed: {code} — {message}");
                state.finished = true;
            }
        }
    }

    if !state.mint_sent {
        state.mint_sent = true;
        purchase.mint_pin_session(MintRequest::new("sword_01", 4.99, "demo-purchase-1"));
        return;
    }

    state.settling_frames += 1;
    if state.finished && state.settling_frames >= 2 {
        info!("purchase demo complete — exiting");
        exit.write(AppExit::Success);
    }
}
