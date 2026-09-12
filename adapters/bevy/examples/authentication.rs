//! Runnable demo: the authentication flow — `authenticate` → `refresh_session`
//! → `logout` — reading the typed [`MusterBoxAuthResult`] messages.
//!
//! Run from the workspace root:
//!
//! ```console
//! $ cargo run -p musterbox-bevy --example authentication
//! ```
//!
//! Offline, `authenticate` fails fast with a canonical core code
//! (`MBX-SESSION-006`) and `logout` still succeeds (local clear is
//! authoritative). Against a live MusterBox backend the same code reaches
//! `Authenticated`. The demo exits after observing the full flow.

use bevy_app::{App, AppExit, Update};
use bevy_ecs::prelude::*;
use musterbox_bevy::prelude::*;
use musterbox_config::ValidationMode;
use tracing::{info, warn};

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    let raw = MusterBoxConfig::from_json_str(
        r#"{"schema_version":1,"game":{"game_id":"bevy-auth-demo","display_name":"Bevy Auth Demo","environment":"sandbox"},"sdk":{"shutdown_timeout_ms":200}}"#,
    )
    .expect("valid config json");

    let plugin = MusterBoxPlugin::new(UnvalidatedConfig::new(raw), ValidationMode::Standard)
        .expect("configuration validates");

    App::new()
        .add_plugins(plugin)
        .init_resource::<AuthDemo>()
        .add_systems(
            Update,
            auth_demo.after(musterbox_bevy::systems::musterbox_poll_events),
        )
        .run();
}

#[derive(Resource, Default)]
struct AuthDemo {
    authenticate_sent: bool,
    refresh_sent: bool,
    logout_sent: bool,
    logged_out: bool,
    settling_frames: u32,
}

fn auth_demo(
    mut state: ResMut<AuthDemo>,
    mut auth: MessageReader<MusterBoxAuthResult>,
    mut commands: ResMut<MusterBoxCommands>,
    mut exit: MessageWriter<AppExit>,
) {
    for result in auth.read() {
        match result {
            MusterBoxAuthResult::Authenticated => info!("authenticated — session opened"),
            MusterBoxAuthResult::Refresh { refreshed } => {
                info!("refresh_session returned refreshed={refreshed}");
            }
            MusterBoxAuthResult::LoggedOut => {
                info!("logged out — local session cleared");
                state.logged_out = true;
            }
            MusterBoxAuthResult::Failed {
                action,
                code,
                message,
            } => warn!("{action} failed: {code} — {message}"),
        }
    }

    if !state.authenticate_sent {
        state.authenticate_sent = true;
        commands.authenticate("demo-user", "demo-password");
        return;
    }
    if !state.refresh_sent {
        state.refresh_sent = true;
        commands.refresh_session();
        return;
    }
    if !state.logout_sent {
        state.logout_sent = true;
        commands.logout();
        return;
    }

    state.settling_frames += 1;
    if state.logged_out && state.settling_frames >= 2 {
        info!("authentication demo complete — exiting");
        exit.write(AppExit::Success);
    }
}
