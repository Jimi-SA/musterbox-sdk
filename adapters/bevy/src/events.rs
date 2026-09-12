//! Bevy events — the adapter's outbound surface. SDK events are forwarded
//! verbatim from the certified core; command outcomes carry the core's
//! canonical error codes.

use bevy_ecs_macros::Message;
use musterbox_sdk::SdkEvent;
use serde_json::Value;

/// A SDK event forwarded from the certified core into the Bevy event stream.
///
/// The adapter performs no event processing: the `SdkEvent` enum (with its
/// `Lifecycle` / `Session` / `Pipeline` / `Protocol` variants) is the certified
/// native event contract (ADR-091). Accessors classify and serialize only.
#[derive(Debug, Clone, Message)]
pub struct MusterBoxEvent(pub SdkEvent);

/// The coarse event kind, mirroring the variant of the core `SdkEvent` enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MusterBoxEventKind {
    /// Lifecycle / SDK-tag events (e.g. `sdk-started`, `session-opened`).
    Lifecycle,
    /// Session transitions.
    Session,
    /// Pipeline processing reports.
    Pipeline,
    /// Raw protocol values.
    Protocol,
}

impl MusterBoxEvent {
    /// Classify the core event variant.
    #[must_use]
    pub fn kind(&self) -> MusterBoxEventKind {
        match &self.0 {
            SdkEvent::Lifecycle(_) => MusterBoxEventKind::Lifecycle,
            SdkEvent::Session(_) => MusterBoxEventKind::Session,
            SdkEvent::Pipeline(_) => MusterBoxEventKind::Pipeline,
            SdkEvent::Protocol(_) => MusterBoxEventKind::Protocol,
        }
    }

    /// The SDK event tag or discriminator, when the core provides one:
    /// `Lifecycle` events carry the SDK tag in `message` (e.g. `sdk-started`),
    /// `Session`/`Pipeline` events carry a kind string.
    #[must_use]
    pub fn tag(&self) -> Option<&str> {
        match &self.0 {
            SdkEvent::Lifecycle(ev) => Some(&ev.message),
            SdkEvent::Session(ev) => Some(&ev.kind),
            SdkEvent::Pipeline(ev) => Some(&ev.kind),
            SdkEvent::Protocol(_) => None,
        }
    }

    /// Millisecond timestamp assigned by the core.
    #[must_use]
    pub fn timestamp_ms(&self) -> u64 {
        match &self.0 {
            SdkEvent::Lifecycle(ev) => ev.timestamp_ms,
            SdkEvent::Session(ev) => ev.timestamp_ms,
            SdkEvent::Pipeline(ev) => ev.timestamp_ms,
            SdkEvent::Protocol(_) => 0,
        }
    }

    /// The event payload as JSON. `Lifecycle`/`Session`/`Pipeline` payloads are
    /// serialized from their fields; `Protocol` values are forwarded verbatim.
    #[must_use]
    pub fn payload(&self) -> Value {
        match &self.0 {
            SdkEvent::Lifecycle(ev) => serde_json::json!({
                "state": ev.state,
                "message": ev.message,
            }),
            SdkEvent::Session(ev) => serde_json::json!({
                "kind": ev.kind,
                "message": ev.message,
            }),
            SdkEvent::Pipeline(ev) => serde_json::json!({
                "kind": ev.kind,
                "events_processed": ev.events_processed,
                "errors": ev.errors,
            }),
            SdkEvent::Protocol(value) => value.clone(),
        }
    }
}

/// Commands issued by game code. Drained each frame by
/// [`crate::systems::musterbox_dispatch_commands`] and relayed to the core.
#[derive(Debug, Clone)]
pub enum MusterBoxCommand {
    /// `submit_event(event_type, payload)`. Payload must be non-empty JSON
    /// (enforced by the core).
    SubmitEvent {
        /// Event type / discriminator.
        event_type: String,
        /// JSON payload bytes.
        payload: Vec<u8>,
    },
    /// `authenticate(identifier, password)` — relayed to the core's
    /// engine-safe entry point; credentials are never logged or retained.
    Authenticate {
        /// User identifier.
        identifier: String,
        /// User password.
        password: String,
    },
    /// `refresh_session()` — refresh the access token near expiry (SDK-owned).
    RefreshSession,
    /// `logout()` — best-effort server revoke + local clear (SDK-owned).
    Logout,
    /// `start_wallet_stream(access_token)` — optional JWT seed.
    StartWalletStream {
        /// Optional bearer token seed for the wallet gateway.
        access_token: Option<String>,
    },
    /// `stop_wallet_stream()`.
    StopWalletStream,
}

impl MusterBoxCommand {
    /// Stable command name for outcome reporting.
    #[must_use]
    pub fn name(&self) -> &'static str {
        match self {
            Self::SubmitEvent { .. } => "submit_event",
            Self::Authenticate { .. } => "authenticate",
            Self::RefreshSession => "refresh_session",
            Self::Logout => "logout",
            Self::StartWalletStream { .. } => "start_wallet_stream",
            Self::StopWalletStream => "stop_wallet_stream",
        }
    }
}

/// Result of a drained command, written once per command.
#[derive(Debug, Clone, Message)]
pub struct MusterBoxCommandOutcome {
    /// The command that produced this outcome.
    pub command: &'static str,
    /// Whether the core accepted the command.
    pub success: bool,
    /// Canonical `MBX-SDK-###` code on failure.
    pub code: Option<crate::MusterBoxErrorCode>,
    /// Human-readable message on failure.
    pub message: Option<String>,
}

impl MusterBoxCommandOutcome {
    /// A successful outcome.
    #[must_use]
    pub fn ok(command: &'static str) -> Self {
        Self {
            command,
            success: true,
            code: None,
            message: None,
        }
    }

    /// A failed outcome carrying the core's canonical code.
    #[must_use]
    pub fn err(command: &'static str, error: &musterbox_sdk::SdkError) -> Self {
        Self {
            command,
            success: false,
            code: Some(crate::MusterBoxErrorCode::from_sdk_error(error)),
            message: Some(error.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use musterbox_sdk::{LifecycleEvent, PipelineEvent, SessionEvent};

    #[test]
    fn classifies_all_core_variants() {
        let lifecycle = MusterBoxEvent(SdkEvent::Lifecycle(LifecycleEvent {
            state: "running".into(),
            message: "sdk-started".into(),
            timestamp_ms: 1,
        }));
        assert_eq!(lifecycle.kind(), MusterBoxEventKind::Lifecycle);
        assert_eq!(lifecycle.tag(), Some("sdk-started"));
        assert_eq!(lifecycle.timestamp_ms(), 1);

        let session = MusterBoxEvent(SdkEvent::Session(SessionEvent {
            kind: "session-opened".into(),
            message: "authenticated".into(),
            timestamp_ms: 2,
        }));
        assert_eq!(session.kind(), MusterBoxEventKind::Session);
        assert_eq!(session.tag(), Some("session-opened"));

        let pipeline = MusterBoxEvent(SdkEvent::Pipeline(PipelineEvent {
            kind: "batch-flushed".into(),
            events_processed: 3,
            errors: vec![],
            timestamp_ms: 3,
        }));
        assert_eq!(pipeline.kind(), MusterBoxEventKind::Pipeline);
        assert_eq!(pipeline.timestamp_ms(), 3);

        let protocol = MusterBoxEvent(SdkEvent::Protocol(serde_json::json!({"k": "v"})));
        assert_eq!(protocol.kind(), MusterBoxEventKind::Protocol);
        assert_eq!(protocol.tag(), None);
        assert_eq!(protocol.timestamp_ms(), 0);
        assert_eq!(protocol.payload(), serde_json::json!({"k": "v"}));
    }

    #[test]
    fn payload_serializes_typed_events() {
        let event = MusterBoxEvent(SdkEvent::Lifecycle(LifecycleEvent {
            state: "running".into(),
            message: "sdk-started".into(),
            timestamp_ms: 7,
        }));
        assert_eq!(
            event.payload(),
            serde_json::json!({"state": "running", "message": "sdk-started"})
        );
    }

    #[test]
    fn command_names_are_stable() {
        assert_eq!(MusterBoxCommand::RefreshSession.name(), "refresh_session");
        assert_eq!(MusterBoxCommand::Logout.name(), "logout");
        assert_eq!(
            MusterBoxCommand::SubmitEvent {
                event_type: "x".into(),
                payload: vec![],
            }
            .name(),
            "submit_event"
        );
    }

    #[test]
    fn outcome_ok_and_err() {
        let ok = MusterBoxCommandOutcome::ok("logout");
        assert!(ok.success);
        assert!(ok.code.is_none());

        let error = musterbox_sdk::SdkError::ManualTickRequired {
            code: musterbox_sdk::SdkErrorCode::ManualTickRequired,
        };
        let err = MusterBoxCommandOutcome::err("logout", &error);
        assert!(!err.success);
        assert_eq!(err.code.unwrap().0, "MBX-SDK-011");
    }
}
