//! Runnable demo: consume the SDK event stream ([`MusterBoxEvent`]) and the
//! typed command outcomes, classifying each event by kind and tag.
//!
//! Run from the workspace root:
//!
//! ```console
//! $ cargo run -p musterbox-bevy --example events
//! ```
//!
//! The demo is headless and works offline: starting the manual-mode SDK emits
//! lifecycle events (`sdk-starting`, `sdk-started`, ...). The demo exits after
//! observing a few of them.

use bevy_app::{App, AppExit, Update};
use bevy_ecs::prelude::*;
use musterbox_bevy::prelude::*;
use musterbox_config::ValidationMode;
use tracing::info;

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    let raw = MusterBoxConfig::from_json_str(
        r#"{"schema_version":1,"game":{"game_id":"bevy-events-demo","display_name":"Bevy Events Demo","environment":"sandbox"},"sdk":{"shutdown_timeout_ms":200}}"#,
    )
    .expect("valid config json");

    let plugin = MusterBoxPlugin::new(UnvalidatedConfig::new(raw), ValidationMode::Standard)
        .expect("configuration validates");

    App::new()
        .add_plugins(plugin)
        .init_resource::<EventDemo>()
        .add_systems(
            Update,
            event_demo.after(musterbox_bevy::systems::musterbox_poll_events),
        )
        .run();
}

#[derive(Resource, Default, Debug)]
struct EventDemo {
    seen: u32,
    started: bool,
    settling_frames: u32,
}

fn event_demo(
    mut state: ResMut<EventDemo>,
    mut events: MessageReader<MusterBoxEvent>,
    mut exit: MessageWriter<AppExit>,
) {
    for event in events.read() {
        state.seen += 1;
        let kind = match event.kind() {
            MusterBoxEventKind::Lifecycle => "lifecycle",
            MusterBoxEventKind::Session => "session",
            MusterBoxEventKind::Pipeline => "pipeline",
            MusterBoxEventKind::Protocol => "protocol",
        };
        let tag = event.tag().unwrap_or("-");
        info!(
            "[{}] {kind}:{tag} at {}ms",
            state.seen,
            event.timestamp_ms()
        );
        if event.tag() == Some("sdk-started") {
            state.started = true;
        }
    }

    if state.started {
        state.settling_frames += 1;
    }
    if state.started && state.seen >= 3 && state.settling_frames >= 2 {
        info!("events demo complete — {state:?}");
        exit.write(AppExit::Success);
    }
}
