//! ECS systems — the adapter's runtime plumbing.
//!
//! Every system delegates to the certified core: initialize/start/shutdown,
//! command dispatch, the per-frame tick + poll drain, and a read-only state
//! mirror. No business logic lives here.

use std::sync::Arc;

use bevy_ecs::prelude::*;

use musterbox_sdk::MusterBoxSdk;

use crate::config::MusterBoxConfigResource;
use crate::diagnostics::MusterBoxDiagnostics;
use crate::events::{MusterBoxCommand, MusterBoxCommandOutcome, MusterBoxEvent};
use crate::plugin::MusterBoxPluginOptions;
use crate::purchase::MusterBoxPurchaseResource;
use crate::resources::{
    MusterBoxCommands, MusterBoxSdkResource, MusterBoxSessionResource, MusterBoxState,
    MusterBoxStateValue,
};
use crate::runtime::MusterBoxRuntimeStatus;

/// Startup system: initialize + start the SDK from the validated config, then
/// populate the purchase client and run the one-time environment probe.///
/// Idempotent. On failure the adapter state is set to `Failed` and the core
/// error is logged; game code can react to the `Failed` state.
pub fn musterbox_startup(
    mut sdk: ResMut<MusterBoxSdkResource>,
    mut state: ResMut<MusterBoxState>,
    config: Res<MusterBoxConfigResource>,
    mut purchase: ResMut<MusterBoxPurchaseResource>,
    mut diagnostics: ResMut<MusterBoxDiagnostics>,
) {
    if sdk.sdk().is_some() {
        return;
    }

    match MusterBoxSdk::initialize(config.0.clone()) {
        Ok(handle) => {
            let handle = Arc::new(handle);
            match handle.start() {
                Ok(()) => {
                    purchase.0 = Some(handle.purchase_client());
                    diagnostics.refresh_environment();
                    sdk.0 = Some(handle);
                    state.0 = MusterBoxStateValue::Running;
                    tracing::info!("MusterBox SDK initialized and running");
                }
                Err(error) => {
                    state.0 = MusterBoxStateValue::Failed;
                    tracing::error!(error = %error, "MusterBox SDK start failed");
                }
            }
        }
        Err(error) => {
            state.0 = MusterBoxStateValue::Failed;
            tracing::error!(error = %error, "MusterBox SDK initialize failed");
        }
    }
}

/// Update system: drain user-issued commands into the core's engine-safe
/// entry points and emit one outcome event per command. Auth commands also
/// emit a typed [`crate::auth::MusterBoxAuthResult`]; both are derived from the
/// same single SDK call.
pub fn musterbox_dispatch_commands(
    sdk: Res<MusterBoxSdkResource>,
    mut commands: ResMut<MusterBoxCommands>,
    mut outcomes: MessageWriter<MusterBoxCommandOutcome>,
    mut auth: MessageWriter<crate::auth::MusterBoxAuthResult>,
) {
    let Some(handle) = sdk.sdk().cloned() else {
        return;
    };
    for command in commands.drain() {
        if let Some((result, outcome)) = crate::auth::dispatch_auth(&handle, &command) {
            outcomes.write(outcome);
            auth.write(result);
        } else {
            outcomes.write(dispatch_one(&handle, &command));
        }
    }
}

fn dispatch_one(sdk: &Arc<MusterBoxSdk>, command: &MusterBoxCommand) -> MusterBoxCommandOutcome {
    let name = command.name();
    match command {
        MusterBoxCommand::SubmitEvent {
            event_type,
            payload,
        } => match sdk.submit_event(event_type, payload) {
            Ok(_) => MusterBoxCommandOutcome::ok(name),
            Err(error) => MusterBoxCommandOutcome::err(name, &error),
        },
        MusterBoxCommand::StartWalletStream { access_token } => {
            sdk.start_wallet_stream(access_token.as_deref());
            MusterBoxCommandOutcome::ok(name)
        }
        MusterBoxCommand::StopWalletStream => {
            sdk.stop_wallet_stream();
            MusterBoxCommandOutcome::ok(name)
        }
        // Auth commands (Authenticate/RefreshSession/Logout) are dispatched by
        // `crate::auth::dispatch_auth` so the typed `MusterBoxAuthResult` and
        // the generic outcome come from one core call.
        MusterBoxCommand::Authenticate { .. }
        | MusterBoxCommand::RefreshSession
        | MusterBoxCommand::Logout => unreachable!("auth commands are handled in the caller"),
    }
}

/// Update system: advance the manual-mode runtime with a bounded tick, then
/// drain up to `max_events_per_frame` SDK events into the Bevy event stream.
///
/// This is the adapter's per-frame hot path: bounded, non-blocking, one Vec
/// allocation per frame.
pub fn musterbox_poll_events(
    sdk: Res<MusterBoxSdkResource>,
    mut events: MessageWriter<MusterBoxEvent>,
    options: Res<MusterBoxPluginOptions>,
) {
    let Some(handle) = sdk.sdk().cloned() else {
        return;
    };
    if let Err(error) = handle.tick(options.tick_budget.clone()) {
        tracing::warn!(error = %error, "MusterBox SDK tick failed");
    }
    for sdk_event in handle.poll_events(options.max_events_per_frame) {
        events.write(MusterBoxEvent(sdk_event));
    }
}

/// Update system: refresh the adapter's read-only state mirrors from the core.
/// The core is the single source of truth; the mirrors only project it.
pub fn musterbox_mirror_state(
    sdk: Res<MusterBoxSdkResource>,
    mut state: ResMut<MusterBoxState>,
    mut session: ResMut<MusterBoxSessionResource>,
    mut runtime: ResMut<MusterBoxRuntimeStatus>,
    mut diagnostics: ResMut<MusterBoxDiagnostics>,
    options: Res<MusterBoxPluginOptions>,
) {
    let Some(handle) = sdk.sdk() else {
        return;
    };
    let status = handle.status();
    state.0 = MusterBoxState::from_sdk_status(&status).0;
    session.0 = handle.session_status();
    runtime.refresh(&status, &options);
    diagnostics.refresh(&status, &session.0);
}

/// Last-schedule system: shut the SDK down on app exit. Idempotent — the SDK
/// handle is removed on the first run so the `run_if` guard disables it after.
pub fn musterbox_shutdown(
    mut sdk: ResMut<MusterBoxSdkResource>,
    options: Res<MusterBoxPluginOptions>,
) {
    let Some(handle) = sdk.0.take() else {
        return;
    };
    match handle.shutdown(options.shutdown_mode) {
        Ok(()) => tracing::info!("MusterBox SDK shut down"),
        Err(error) => tracing::warn!(error = %error, "MusterBox SDK shutdown failed"),
    }
}
