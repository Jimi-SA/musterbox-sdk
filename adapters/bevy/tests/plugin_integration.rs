//! Integration tests: drive the plugin through real Bevy schedules and assert
//! the relay reaches the certified core and comes back.
//!
//! These tests run offline: `Manual`-mode `start()` never blocks on the backend,
//! so the SDK lifecycle (initialize → start → tick → shutdown) is fully
//! exercised without a network.

use bevy_app::{App, Last, Startup, Update};
use bevy_ecs::message::Messages;
use musterbox_bevy::prelude::*;
use musterbox_config::ValidationMode;

const VALID: &str = r#"{"schema_version":1,"game":{"game_id":"my-game","display_name":"My Game","environment":"sandbox"}}"#;

fn plugin(json: &str) -> MusterBoxPlugin {
    let raw = MusterBoxConfig::from_json_str(json).expect("valid config json");
    MusterBoxPlugin::new(UnvalidatedConfig::new(raw), ValidationMode::Standard)
        .expect("config validates")
}

#[test]
fn invalid_config_is_rejected_with_diagnostics() {
    let raw = MusterBoxConfig::from_json_str(
        r#"{"schema_version":1,"game":{"game_id":"","display_name":"My Game","environment":"sandbox"}}"#,
    )
    .expect("valid config json");

    let error = MusterBoxPlugin::new(UnvalidatedConfig::new(raw), ValidationMode::Standard)
        .expect_err("empty game_id must fail validation");
    match error {
        MusterBoxAdapterError::InvalidConfig { message } => {
            assert!(
                message.contains("game_id"),
                "diagnostic should name the field: {message}"
            );
        }
        other => panic!("expected InvalidConfig, got {other:?}"),
    }
}

#[test]
fn plugin_build_registers_resources_and_messages() {
    let mut app = App::new();
    app.add_plugins(plugin(VALID));

    assert!(
        app.world()
            .get_resource::<MusterBoxConfigResource>()
            .is_some()
    );
    assert!(app.world().get_resource::<MusterBoxSdkResource>().is_some());
    assert!(app.world().get_resource::<MusterBoxState>().is_some());
    assert!(
        app.world()
            .get_resource::<MusterBoxSessionResource>()
            .is_some()
    );
    assert!(app.world().get_resource::<MusterBoxCommands>().is_some());
    assert!(
        app.world()
            .get_resource::<Messages<MusterBoxEvent>>()
            .is_some()
    );
    assert!(
        app.world()
            .get_resource::<Messages<MusterBoxCommandOutcome>>()
            .is_some()
    );
}

#[test]
fn startup_initializes_and_starts_the_sdk() {
    let mut app = App::new();
    app.add_plugins(plugin(VALID));

    app.world_mut().run_schedule(Startup);

    let sdk = app.world().resource::<MusterBoxSdkResource>();
    assert!(
        sdk.sdk().is_some(),
        "Startup must initialize and start the SDK"
    );
    assert_eq!(
        app.world().resource::<MusterBoxState>().0,
        MusterBoxStateValue::Running
    );
}

#[test]
fn shutdown_removes_the_sdk_handle() {
    let mut app = App::new();
    app.add_plugins(plugin(VALID));

    app.world_mut().run_schedule(Startup);
    app.world_mut().run_schedule(Last);

    assert!(
        app.world()
            .resource::<MusterBoxSdkResource>()
            .sdk()
            .is_none(),
        "Last-schedule shutdown must take the SDK handle"
    );
}

#[test]
fn commands_are_dispatched_and_drain() {
    let mut app = App::new();
    app.add_plugins(plugin(VALID));
    app.world_mut().run_schedule(Startup);

    {
        let mut commands = app.world_mut().resource_mut::<MusterBoxCommands>();
        commands.submit_event("purchase", br#"{"item":"sword"}"#.to_vec());
    }

    app.world_mut().run_schedule(Update);

    let outcomes = app.world().resource::<Messages<MusterBoxCommandOutcome>>();
    let collected: Vec<_> = outcomes.iter_current_update_messages().collect();
    assert_eq!(collected.len(), 1, "one outcome per drained command");
    assert_eq!(collected[0].command, "submit_event");
    assert!(
        collected[0].success,
        "valid event should be accepted: {collected:?}"
    );

    assert!(
        app.world().resource::<MusterBoxCommands>().is_empty(),
        "dispatch must drain the command queue"
    );
}

#[test]
fn invalid_command_produces_canonical_error_code() {
    let mut app = App::new();
    app.add_plugins(plugin(VALID));
    app.world_mut().run_schedule(Startup);

    {
        let mut commands = app.world_mut().resource_mut::<MusterBoxCommands>();
        commands.submit_event("purchase", Vec::new());
    }

    app.world_mut().run_schedule(Update);

    let outcomes = app.world().resource::<Messages<MusterBoxCommandOutcome>>();
    let collected: Vec<_> = outcomes.iter_current_update_messages().collect();
    assert_eq!(collected.len(), 1);
    assert!(!collected[0].success);
    let code = collected[0]
        .code
        .expect("failure must carry a canonical code");
    assert!(
        code.0.starts_with("MBX-SDK-"),
        "code must be core-owned: {}",
        code.0
    );
}

#[test]
fn startup_lifecycle_events_are_forwarded() {
    let mut app = App::new();
    app.add_plugins(plugin(VALID));

    app.world_mut().run_schedule(Startup);
    app.world_mut().run_schedule(Update);

    let messages = app.world().resource::<Messages<MusterBoxEvent>>();
    let collected: Vec<_> = messages.iter_current_update_messages().collect();
    assert!(
        !collected.is_empty(),
        "starting the SDK must emit at least one lifecycle event"
    );
    assert!(collected.iter().any(|e| e.tag() == Some("sdk-started")));
}
