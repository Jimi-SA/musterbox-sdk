//! Runnable demo: initialize the MusterBox SDK, wait for `sdk-started`,
//! submit a demo event, then exit cleanly.
//!
//! Run from the workspace root:
//!
//! ```console
//! $ cargo run -p musterbox-bevy --example basic
//! ```
//!
//! The demo is headless (no window) and works offline: the core's
//! manual-mode runtime starts without a backend connection.

use bevy_app::{App, AppExit, Update};
use bevy_ecs::prelude::*;
use musterbox_bevy::prelude::*;
use musterbox_config::ValidationMode;
use tracing::{debug, info};

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    let raw = MusterBoxConfig::from_json_str(
        r#"{"schema_version":1,"game":{"game_id":"bevy-demo","display_name":"Bevy Demo","environment":"sandbox"},"sdk":{"shutdown_timeout_ms":200}}"#,
    )
    .expect("valid config json");

    let plugin = MusterBoxPlugin::new(UnvalidatedConfig::new(raw), ValidationMode::Standard)
        .expect("configuration validates");

    App::new()
        .add_plugins(plugin)
        .init_resource::<DemoState>()
        .add_systems(
            Update,
            demo.after(musterbox_bevy::systems::musterbox_poll_events),
        )
        .run();
}

#[derive(Resource, Default)]
struct DemoState {
    submitted: bool,
    frames_after_submit: u32,
}

fn demo(
    mut state: ResMut<DemoState>,
    mut events: MessageReader<MusterBoxEvent>,
    mut commands: ResMut<MusterBoxCommands>,
    mut exit: MessageWriter<AppExit>,
) {
    for event in events.read() {
        match event.tag() {
            Some("sdk-started") => info!("SDK started — submitting demo event"),
            Some("event-queued") => info!("demo event queued by the core"),
            Some(tag) => debug!("SDK event: {tag}"),
            None => {}
        }
    }

    if !state.submitted {
        state.submitted = true;
        commands.submit_event("demo", br#"{"hello":"bevy"}"#.to_vec());
        return;
    }

    // Give the core a frame to process the command, then exit.
    state.frames_after_submit += 1;
    if state.frames_after_submit >= 2 {
        info!("demo complete — exiting");
        exit.write(AppExit::Success);
    }
}
