//! Bevy resources — thin handles and mirrors. All session/status state is a
//! read-only projection of the core (`SessionStatus` / `SdkStatus`).

use std::collections::VecDeque;
use std::sync::Arc;

use bevy_ecs_macros::Resource;

use musterbox_sdk::{MusterBoxSdk, SessionStatus};

/// The SDK handle, held as a Bevy resource.
///
/// `None` before the startup system initializes the SDK and after shutdown.
/// The adapter never stores credentials or tokens; passwords passed via
/// [`MusterBoxCommand::Authenticate`](crate::MusterBoxCommand::Authenticate)
/// are moved into the core call and never retained.
#[derive(Resource, Default, Clone)]
pub struct MusterBoxSdkResource(pub Option<Arc<MusterBoxSdk>>);

impl MusterBoxSdkResource {
    /// Convenience accessor for the live SDK handle.
    #[must_use]
    pub fn sdk(&self) -> Option<&Arc<MusterBoxSdk>> {
        self.0.as_ref()
    }
}

/// Adapter lifecycle state, derived each frame from the core's `SdkStatus`
/// (the core is the single source of truth). Mirrors the canonical 7-state
/// chain (`SdkLifecycleState`) 1:1 so games see identical state fidelity to
/// the Rust SDK, wasm runtime, and every other adapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MusterBoxStateValue {
    /// SDK not yet initialized.
    Uninitialized,
    /// SDK initializing (core is Starting).
    Starting,
    /// SDK initialized and running.
    Running,
    /// SDK running but degraded (core is Degraded).
    Degraded,
    /// SDK stopping (core is Stopping).
    Stopping,
    /// SDK stopped.
    Stopped,
    /// Initialization failed; the startup system logs the core error.
    Failed,
}

/// Current adapter lifecycle state.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct MusterBoxState(pub MusterBoxStateValue);

impl Default for MusterBoxState {
    fn default() -> Self {
        Self(MusterBoxStateValue::Uninitialized)
    }
}

impl MusterBoxState {
    /// Reflect the core lifecycle state onto the adapter mirror.
    #[must_use]
    pub fn from_sdk_status(status: &musterbox_sdk::SdkStatus) -> Self {
        let value = match status.lifecycle {
            musterbox_sdk::SdkLifecycleState::Uninitialized => MusterBoxStateValue::Uninitialized,
            musterbox_sdk::SdkLifecycleState::Starting => MusterBoxStateValue::Starting,
            musterbox_sdk::SdkLifecycleState::Running => MusterBoxStateValue::Running,
            musterbox_sdk::SdkLifecycleState::Degraded => MusterBoxStateValue::Degraded,
            musterbox_sdk::SdkLifecycleState::Stopping => MusterBoxStateValue::Stopping,
            musterbox_sdk::SdkLifecycleState::Stopped => MusterBoxStateValue::Stopped,
            musterbox_sdk::SdkLifecycleState::Failed => MusterBoxStateValue::Failed,
        };
        Self(value)
    }
}

/// Read-only mirror of the core session (`SessionStatus`), refreshed every
/// frame by [`crate::systems::musterbox_mirror_state`].
#[derive(Resource, Clone)]
pub struct MusterBoxSessionResource(pub SessionStatus);

impl Default for MusterBoxSessionResource {
    fn default() -> Self {
        Self(SessionStatus {
            authenticated: false,
            has_valid_token: false,
            game_id: String::new(),
            session_id: String::new(),
        })
    }
}

/// Commands issued by game code and drained by the command-dispatch system.
///
/// This is the adapter's only writable surface: it holds requests, never state.
#[derive(Resource, Default)]
pub struct MusterBoxCommands {
    queue: VecDeque<crate::events::MusterBoxCommand>,
}

impl MusterBoxCommands {
    /// Queue a `submit_event` request. The command is dispatched to the core on
    /// the next frame.
    pub fn submit_event(&mut self, event_type: impl Into<String>, payload: Vec<u8>) {
        self.push(crate::events::MusterBoxCommand::SubmitEvent {
            event_type: event_type.into(),
            payload,
        });
    }

    /// Queue an `authenticate` request (identifier + password).
    pub fn authenticate(&mut self, identifier: impl Into<String>, password: impl Into<String>) {
        self.push(crate::events::MusterBoxCommand::Authenticate {
            identifier: identifier.into(),
            password: password.into(),
        });
    }

    /// Queue a `refresh_session` request.
    pub fn refresh_session(&mut self) {
        self.push(crate::events::MusterBoxCommand::RefreshSession);
    }

    /// Queue a `logout` request.
    pub fn logout(&mut self) {
        self.push(crate::events::MusterBoxCommand::Logout);
    }

    /// Queue a wallet-stream start request.
    pub fn start_wallet_stream(&mut self, access_token: Option<String>) {
        self.push(crate::events::MusterBoxCommand::StartWalletStream { access_token });
    }

    /// Queue a wallet-stream stop request.
    pub fn stop_wallet_stream(&mut self) {
        self.push(crate::events::MusterBoxCommand::StopWalletStream);
    }

    fn push(&mut self, command: crate::events::MusterBoxCommand) {
        self.queue.push_back(command);
    }

    /// Number of commands awaiting dispatch.
    #[must_use]
    pub fn len(&self) -> usize {
        self.queue.len()
    }

    /// Whether any commands await dispatch.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }

    /// Drain all queued commands. Called by the dispatch system once per frame.
    pub(crate) fn drain(&mut self) -> Vec<crate::events::MusterBoxCommand> {
        self.queue.drain(..).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use musterbox_sdk::{SdkLifecycleState, SdkStatus};

    fn status(lifecycle: SdkLifecycleState) -> SdkStatus {
        SdkStatus {
            lifecycle,
            session_authenticated: false,
            queue_depth: 0,
            event_queue_depth: 0,
            uptime_ms: Some(0),
            pipeline_status: "idle".into(),
        }
    }

    #[test]
    fn state_mirror_maps_every_lifecycle() {
        for (core, adapter) in [
            (
                SdkLifecycleState::Uninitialized,
                MusterBoxStateValue::Uninitialized,
            ),
            (SdkLifecycleState::Starting, MusterBoxStateValue::Starting),
            (SdkLifecycleState::Running, MusterBoxStateValue::Running),
            (SdkLifecycleState::Degraded, MusterBoxStateValue::Degraded),
            (SdkLifecycleState::Stopping, MusterBoxStateValue::Stopping),
            (SdkLifecycleState::Stopped, MusterBoxStateValue::Stopped),
            (SdkLifecycleState::Failed, MusterBoxStateValue::Failed),
        ] {
            assert_eq!(
                MusterBoxState::from_sdk_status(&status(core)).0,
                adapter,
                "core state {core:?} must map to adapter state {adapter:?}"
            );
        }
    }

    #[test]
    fn commands_drain_in_order() {
        let mut commands = MusterBoxCommands::default();
        commands.submit_event("a", vec![1]);
        commands.refresh_session();
        commands.logout();

        assert_eq!(commands.len(), 3);
        let drained = commands.drain();
        assert_eq!(drained.len(), 3);
        assert!(commands.is_empty());
        assert_eq!(drained[0].name(), "submit_event");
        assert_eq!(drained[1].name(), "refresh_session");
        assert_eq!(drained[2].name(), "logout");
    }
}
