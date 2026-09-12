//! Integration tests for the 26A foundation surface: auth outcomes, purchase
//! relay, diagnostics, runtime status, and the component types.
//!
//! All tests run offline. Auth and purchase paths are deterministic without a
//! backend: `logout` clears local state authoritatively, `refresh_session`
//! short-circuits with no stored credentials, unauthenticated purchase calls
//! fail fast with `SessionNotAuthenticated`, and a forced-risk mint blocks
//! before any network call (mirroring the core's own test).

use std::sync::Arc;

use bevy_app::{App, Last, Startup, Update};
use bevy_ecs::message::Messages;
use musterbox_bevy::prelude::*;
use musterbox_config::ValidationMode;
use musterbox_sdk::{MintRequest, PurchaseClient, VerifyRequest};

const VALID: &str = r#"{"schema_version":1,"game":{"game_id":"my-game","display_name":"My Game","environment":"sandbox"}}"#;

fn plugin() -> MusterBoxPlugin {
    let raw = MusterBoxConfig::from_json_str(VALID).expect("valid config json");
    MusterBoxPlugin::new(UnvalidatedConfig::new(raw), ValidationMode::Standard)
        .expect("config validates")
}

fn started_app() -> App {
    let mut app = App::new();
    app.add_plugins(plugin());
    app.world_mut().run_schedule(Startup);
    app
}

#[test]
fn startup_populates_purchase_client_and_environment_probe() {
    let app = started_app();

    assert!(
        app.world()
            .resource::<MusterBoxPurchaseResource>()
            .client()
            .is_some(),
        "startup must hand the session-backed purchase client to the adapter"
    );

    let diagnostics = app.world().resource::<MusterBoxDiagnostics>();
    assert!(
        diagnostics.environment.is_some(),
        "startup must run the core's environment integrity probe"
    );
}

#[test]
fn mirror_refreshes_runtime_and_diagnostics() {
    let mut app = started_app();
    app.world_mut().run_schedule(Update);

    let runtime = app.world().resource::<MusterBoxRuntimeStatus>();
    assert_eq!(
        runtime.lifecycle,
        MusterBoxStateValue::Running,
        "runtime must mirror the core lifecycle"
    );
    assert_eq!(runtime.max_events_per_frame, 128);

    let diagnostics = app.world().resource::<MusterBoxDiagnostics>();
    assert_eq!(diagnostics.lifecycle, MusterBoxStateValue::Running);
    assert!(
        diagnostics.environment.is_some(),
        "environment probe result must persist in the mirror"
    );
    assert_eq!(diagnostics.sdk_version, musterbox_sdk::SDK_VERSION);
}

#[test]
fn auth_commands_emit_typed_results() {
    let mut app = started_app();

    {
        let mut commands = app.world_mut().resource_mut::<MusterBoxCommands>();
        commands.logout();
        commands.refresh_session();
    }

    app.world_mut().run_schedule(Update);

    let auth = app.world().resource::<Messages<MusterBoxAuthResult>>();
    let collected: Vec<_> = auth.iter_current_update_messages().collect();
    assert_eq!(collected.len(), 2, "one typed result per auth command");

    assert!(
        matches!(collected[0], MusterBoxAuthResult::LoggedOut,),
        "logout succeeds offline (authoritative local clear): {collected:?}"
    );
    assert!(
        matches!(
            collected[1],
            MusterBoxAuthResult::Refresh { refreshed: false },
        ),
        "no stored session means no refresh: {collected:?}"
    );
}

#[test]
fn auth_command_failure_carries_canonical_code() {
    let mut app = started_app();

    {
        let mut commands = app.world_mut().resource_mut::<MusterBoxCommands>();
        commands.authenticate("user", "wrong-password");
    }

    app.world_mut().run_schedule(Update);

    let auth = app.world().resource::<Messages<MusterBoxAuthResult>>();
    let collected: Vec<_> = auth.iter_current_update_messages().collect();
    assert_eq!(collected.len(), 1);
    match &collected[0] {
        MusterBoxAuthResult::Failed {
            action,
            code,
            message,
        } => {
            assert_eq!(*action, "authenticate");
            assert!(
                code.0.starts_with("MBX-"),
                "code must be core-owned: {}",
                code.0
            );
            assert!(!message.is_empty());
        }
        other => panic!("offline authenticate must fail, got {other:?}"),
    }

    // The generic outcome is still emitted exactly once for the same call.
    let outcomes = app.world().resource::<Messages<MusterBoxCommandOutcome>>();
    let outcome_count = outcomes
        .iter_current_update_messages()
        .filter(|o| o.command == "authenticate")
        .count();
    assert_eq!(
        outcome_count, 1,
        "one outcome per command, no double-dispatch"
    );
}

#[test]
fn purchase_mint_fails_fast_without_session() {
    let mut app = started_app();

    {
        let mut commands = app.world_mut().resource_mut::<MusterBoxPurchaseCommands>();
        commands.mint_pin_session(MintRequest::new("item-1", 9.99, "purchase-1"));
    }

    app.world_mut().run_schedule(Update);

    let events = app.world().resource::<Messages<MusterBoxPurchaseEvent>>();
    let collected: Vec<_> = events.iter_current_update_messages().collect();
    assert_eq!(collected.len(), 1);
    match &collected[0] {
        MusterBoxPurchaseEvent::Failed {
            command,
            code,
            message,
        } => {
            assert_eq!(*command, "mint_pin_session");
            assert!(
                code.0.starts_with("MBX-SDK-"),
                "code must be core-owned: {}",
                code.0
            );
            assert!(!message.is_empty());
        }
        other => panic!("unauthenticated mint must fail, got {other:?}"),
    }
    assert!(
        app.world()
            .resource::<MusterBoxPurchaseCommands>()
            .is_empty(),
        "purchase dispatch must drain the queue"
    );
}

#[test]
fn purchase_preflight_blocks_on_forced_risk() {
    let mut app = started_app();

    // Override the session-backed client with a fixed-token one so the blocked
    // pre-flight branch (which short-circuits before any backend mint) is
    // reachable offline — mirroring the core's own test.
    let client =
        Arc::new(PurchaseClient::new("http://127.0.0.1:1", Some("test-token")).expect("client"));
    app.world_mut()
        .resource_mut::<MusterBoxPurchaseResource>()
        .0 = Some(client);

    {
        let mut commands = app.world_mut().resource_mut::<MusterBoxPurchaseCommands>();
        let request = MintRequest {
            forced_risks: vec!["DEVICE_ROOTED".into()],
            ..MintRequest::new("item-1", 9.99, "purchase-1")
        };
        commands.mint_pin_session(request);
    }

    app.world_mut().run_schedule(Update);

    let events = app.world().resource::<Messages<MusterBoxPurchaseEvent>>();
    let collected: Vec<_> = events.iter_current_update_messages().collect();
    assert_eq!(collected.len(), 1);
    match &collected[0] {
        MusterBoxPurchaseEvent::PreflightBlocked { level, risks } => {
            assert_eq!(level, "COMPROMISED");
            assert!(
                risks.iter().any(|r| r == "DEVICE_ROOTED"),
                "core must report the forced risk: {risks:?}"
            );
        }
        other => panic!("forced risk must block the pre-flight, got {other:?}"),
    }
}

#[test]
fn verify_pin_routes_through_the_client() {
    let mut app = started_app();

    {
        let mut commands = app.world_mut().resource_mut::<MusterBoxPurchaseCommands>();
        let session = PinSession {
            session_id: "sid-1".into(),
            session_token: "tok-1".into(),
            expires_in_ms: 60_000,
            env_level: "SAFE".into(),
        };
        commands.verify_pin(
            &session,
            "1234",
            VerifyRequest::new(4.5, "addr-1", "idem-1"),
        );
    }

    app.world_mut().run_schedule(Update);

    let events = app.world().resource::<Messages<MusterBoxPurchaseEvent>>();
    let collected: Vec<_> = events.iter_current_update_messages().collect();
    assert_eq!(collected.len(), 1);
    assert!(
        matches!(&collected[0], MusterBoxPurchaseEvent::Failed { command, .. } if *command == "verify_pin"),
        "unauthenticated verify must fail via the client, got {collected:?}"
    );
}

#[test]
fn pin_session_component_can_carry_the_core_session() {
    let mut app = App::new();
    app.add_plugins(plugin());
    app.world_mut().run_schedule(Startup);

    let world = app.world_mut();
    world
        .spawn(MusterBoxPinSession(PinSession {
            session_id: "sid-1".into(),
            session_token: "tok-1".into(),
            expires_in_ms: 60_000,
            env_level: "SAFE".into(),
        }))
        .insert(MusterBoxSdkAware);

    let mut query = world.query::<&MusterBoxPinSession>();
    let count = query.iter(world).count();
    assert_eq!(count, 1, "one entity carries the core PIN session");
}

#[test]
fn messages_and_resources_are_registered() {
    let mut app = App::new();
    app.add_plugins(plugin());

    assert!(
        app.world()
            .get_resource::<MusterBoxPurchaseResource>()
            .is_some()
    );
    assert!(
        app.world()
            .get_resource::<MusterBoxPurchaseCommands>()
            .is_some()
    );
    assert!(
        app.world()
            .get_resource::<MusterBoxRuntimeStatus>()
            .is_some()
    );
    assert!(app.world().get_resource::<MusterBoxDiagnostics>().is_some());
    assert!(
        app.world()
            .get_resource::<Messages<MusterBoxAuthResult>>()
            .is_some()
    );
    assert!(
        app.world()
            .get_resource::<Messages<MusterBoxPurchaseEvent>>()
            .is_some()
    );
}

#[test]
fn shutdown_keeps_adapter_resources_intact() {
    let mut app = started_app();
    app.world_mut().run_schedule(Last);

    assert!(
        app.world()
            .resource::<MusterBoxSdkResource>()
            .sdk()
            .is_none(),
        "shutdown must take the SDK handle"
    );
    assert!(
        app.world()
            .resource::<MusterBoxDiagnostics>()
            .environment
            .is_some(),
        "diagnostics persist for tooling after shutdown"
    );
}
