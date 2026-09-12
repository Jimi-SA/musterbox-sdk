//! Purchase relay — the thin bridge to the certified `PurchaseClient`.
//!
//! The adapter holds no purchase logic (ADR-092): it queues core-owned request
//! types (`MintRequest`, `VerifyRequest`), calls the session-backed
//! `PurchaseClient` obtained from `MusterBoxSdk::purchase_client()`, and
//! forwards the core's `PurchasePreflight` / `PinVerifyOutcome` as typed
//! messages. The core owns transport, bearer auth, endpoint paths, the
//! environment pre-flight, and response parsing.

use std::collections::VecDeque;
use std::sync::Arc;

use bevy_ecs::prelude::*;
use bevy_ecs_macros::Message;

use musterbox_sdk::{
    MintRequest, PinSession, PinVerifyOutcome, PurchaseClient, PurchasePreflight, VerifyRequest,
};

use crate::error::MusterBoxErrorCode;

/// The session-backed purchase client from the core, held as a Bevy resource.
///
/// `None` before the startup system populates it and after shutdown. The
/// client reads its bearer token from the SDK session; the adapter never sees
/// a token.
#[derive(Resource, Default, Clone)]
pub struct MusterBoxPurchaseResource(pub Option<Arc<PurchaseClient>>);

impl MusterBoxPurchaseResource {
    /// Convenience accessor for the live purchase client.
    #[must_use]
    pub fn client(&self) -> Option<&Arc<PurchaseClient>> {
        self.0.as_ref()
    }
}

/// A purchase operation requested by game code. Requests carry business data
/// only; the SDK owns everything else.
#[derive(Debug, Clone)]
pub enum MusterBoxPurchaseCommand {
    /// Mint a one-time PIN session. The core runs the environment pre-flight
    /// first and reports a security event when it blocks.
    MintPinSession {
        /// Core-owned mint request (business data only).
        request: MintRequest,
    },
    /// Verify a player-submitted PIN against a minted one-time session.
    VerifyPin {
        /// Session id from the pre-flight.
        session_id: String,
        /// Session token from the pre-flight.
        session_token: String,
        /// The submitted PIN.
        pin: String,
        /// Core-owned verify request (business data only).
        request: VerifyRequest,
    },
    /// Best-effort security-event report (core-owned).
    ReportSecurityEvent {
        /// Security event type.
        event_type: String,
        /// Free-form details forwarded to the backend.
        details: serde_json::Value,
    },
}

impl MusterBoxPurchaseCommand {
    /// Stable command name for outcome reporting.
    #[must_use]
    pub fn name(&self) -> &'static str {
        match self {
            Self::MintPinSession { .. } => "mint_pin_session",
            Self::VerifyPin { .. } => "verify_pin",
            Self::ReportSecurityEvent { .. } => "report_security_event",
        }
    }
}

/// Queue of purchase commands drained each frame by
/// [`musterbox_purchase_dispatch`].
///
/// Like [`crate::MusterBoxCommands`], this holds requests, never state.
#[derive(Resource, Default)]
pub struct MusterBoxPurchaseCommands {
    queue: VecDeque<MusterBoxPurchaseCommand>,
}

impl MusterBoxPurchaseCommands {
    /// Queue a PIN-session mint (pre-flight).
    pub fn mint_pin_session(&mut self, request: MintRequest) {
        self.push(MusterBoxPurchaseCommand::MintPinSession { request });
    }

    /// Queue a PIN verification against a minted one-time session. The session
    /// typically comes from a [`crate::MusterBoxPinSession`] component.
    pub fn verify_pin(
        &mut self,
        session: &PinSession,
        pin: impl Into<String>,
        request: VerifyRequest,
    ) {
        self.push(MusterBoxPurchaseCommand::VerifyPin {
            session_id: session.session_id.clone(),
            session_token: session.session_token.clone(),
            pin: pin.into(),
            request,
        });
    }

    /// Queue a best-effort security-event report.
    pub fn report_security_event(
        &mut self,
        event_type: impl Into<String>,
        details: serde_json::Value,
    ) {
        self.push(MusterBoxPurchaseCommand::ReportSecurityEvent {
            event_type: event_type.into(),
            details,
        });
    }

    fn push(&mut self, command: MusterBoxPurchaseCommand) {
        self.queue.push_back(command);
    }

    /// Number of purchase commands awaiting dispatch.
    #[must_use]
    pub fn len(&self) -> usize {
        self.queue.len()
    }

    /// Whether any purchase commands await dispatch.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }

    /// Drain all queued commands. Called by the dispatch system once per frame.
    pub(crate) fn drain(&mut self) -> Vec<MusterBoxPurchaseCommand> {
        self.queue.drain(..).collect()
    }
}

/// Typed outcome of a drained purchase command, mirroring the core's
/// `PurchasePreflight` / `PinVerifyOutcome` contracts (ADR-092).
#[derive(Debug, Clone, Message)]
pub enum MusterBoxPurchaseEvent {
    /// Pre-flight passed; a one-time PIN session is ready for the player.
    PreflightReady {
        /// The core-minted one-time session.
        session: PinSession,
    },
    /// Environment integrity blocked the purchase. Level and risk names are
    /// core-owned; the core has already reported `ENV_COMPROMISED`.
    PreflightBlocked {
        /// `COMPROMISED` / `WARN` level assigned by the core.
        level: String,
        /// Detected risk names.
        risks: Vec<String>,
    },
    /// PIN accepted; payload is the full backend verify response.
    VerifyValid {
        /// Backend verify response.
        payload: serde_json::Value,
    },
    /// PIN rejected; `locked` indicates rate limiting is now active.
    VerifyWrongPin {
        /// Whether the session is now locked.
        locked: bool,
        /// Attempts so far.
        attempts: i32,
    },
    /// Verify request failed (wrong session, expired, transport, ...).
    VerifyFailed {
        /// Backend error code.
        code: String,
        /// Backend error message.
        message: String,
    },
    /// Security event accepted by the backend (202).
    SecurityEventReported {
        /// The event type that was reported.
        event_type: String,
    },
    /// The purchase command failed before producing a business outcome.
    Failed {
        /// The command that failed.
        command: &'static str,
        /// Canonical core error code.
        code: MusterBoxErrorCode,
        /// Human-readable core error message.
        message: String,
    },
}

/// Update system: drain queued purchase commands through the core's blocking,
/// engine-thread-safe `PurchaseClient` methods and emit one typed event per
/// command.
pub fn musterbox_purchase_dispatch(
    purchase: Res<MusterBoxPurchaseResource>,
    mut commands: ResMut<MusterBoxPurchaseCommands>,
    mut events: MessageWriter<MusterBoxPurchaseEvent>,
) {
    let Some(client) = purchase.client().cloned() else {
        return;
    };
    for command in commands.drain() {
        events.write(dispatch_purchase(&client, command));
    }
}

fn dispatch_purchase(
    client: &Arc<PurchaseClient>,
    command: MusterBoxPurchaseCommand,
) -> MusterBoxPurchaseEvent {
    match command {
        MusterBoxPurchaseCommand::MintPinSession { request } => {
            match client.mint_pin_session(&request) {
                Ok(preflight) => map_preflight(preflight),
                Err(error) => failed("mint_pin_session", &error),
            }
        }
        MusterBoxPurchaseCommand::VerifyPin {
            session_id,
            session_token,
            pin,
            request,
        } => match client.verify_pin(&session_id, &session_token, &pin, &request) {
            Ok(outcome) => map_verify(outcome),
            Err(error) => failed("verify_pin", &error),
        },
        MusterBoxPurchaseCommand::ReportSecurityEvent {
            event_type,
            details,
        } => match client.report_security_event(&event_type, details) {
            Ok(()) => MusterBoxPurchaseEvent::SecurityEventReported { event_type },
            Err(error) => failed("report_security_event", &error),
        },
    }
}

/// Map the core pre-flight result to the typed adapter event.
fn map_preflight(preflight: PurchasePreflight) -> MusterBoxPurchaseEvent {
    match preflight {
        PurchasePreflight::Ready { session } => MusterBoxPurchaseEvent::PreflightReady { session },
        PurchasePreflight::Blocked { level, risks } => {
            MusterBoxPurchaseEvent::PreflightBlocked { level, risks }
        }
    }
}

/// Map the core verify outcome to the typed adapter event.
fn map_verify(outcome: PinVerifyOutcome) -> MusterBoxPurchaseEvent {
    match outcome {
        PinVerifyOutcome::Valid { payload } => MusterBoxPurchaseEvent::VerifyValid { payload },
        PinVerifyOutcome::WrongPin { locked, attempts } => {
            MusterBoxPurchaseEvent::VerifyWrongPin { locked, attempts }
        }
        PinVerifyOutcome::Failed { code, message } => {
            MusterBoxPurchaseEvent::VerifyFailed { code, message }
        }
    }
}

fn failed(command: &'static str, error: &musterbox_sdk::SdkError) -> MusterBoxPurchaseEvent {
    MusterBoxPurchaseEvent::Failed {
        command,
        code: MusterBoxErrorCode::from_sdk_error(error),
        message: error.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use musterbox_sdk::SdkError;
    use serde_json::json;

    #[test]
    fn command_names_are_stable() {
        assert_eq!(
            MusterBoxPurchaseCommand::MintPinSession {
                request: MintRequest::new("i", 1.0, "p"),
            }
            .name(),
            "mint_pin_session"
        );
        assert_eq!(
            MusterBoxPurchaseCommand::VerifyPin {
                session_id: "s".into(),
                session_token: "t".into(),
                pin: "1234".into(),
                request: VerifyRequest::new(1.0, "addr", "idem"),
            }
            .name(),
            "verify_pin"
        );
        assert_eq!(
            MusterBoxPurchaseCommand::ReportSecurityEvent {
                event_type: "E".into(),
                details: json!({}),
            }
            .name(),
            "report_security_event"
        );
    }

    #[test]
    fn commands_drain_in_order() {
        let mut commands = MusterBoxPurchaseCommands::default();
        commands.mint_pin_session(MintRequest::new("i", 1.0, "p"));
        commands.report_security_event("E", json!({"k": "v"}));

        assert_eq!(commands.len(), 2);
        let drained = commands.drain();
        assert_eq!(drained.len(), 2);
        assert!(commands.is_empty());
        assert_eq!(drained[0].name(), "mint_pin_session");
        assert_eq!(drained[1].name(), "report_security_event");
    }

    #[test]
    fn verify_pin_command_copies_session_fields() {
        let session = PinSession {
            session_id: "sid-1".into(),
            session_token: "tok-1".into(),
            expires_in_ms: 60_000,
            env_level: "SAFE".into(),
        };
        let mut commands = MusterBoxPurchaseCommands::default();
        commands.verify_pin(&session, "1234", VerifyRequest::new(1.0, "addr", "idem"));
        let drained = commands.drain();
        match &drained[0] {
            MusterBoxPurchaseCommand::VerifyPin {
                session_id,
                session_token,
                pin,
                request,
            } => {
                assert_eq!(session_id, "sid-1");
                assert_eq!(session_token, "tok-1");
                assert_eq!(pin, "1234");
                assert_eq!(request.amount, 1.0);
            }
            other => panic!("expected VerifyPin, got {other:?}"),
        }
    }

    #[test]
    fn maps_preflight_blocked_from_core() {
        let event = map_preflight(PurchasePreflight::Blocked {
            level: "COMPROMISED".into(),
            risks: vec!["DEVICE_ROOTED".into()],
        });
        match event {
            MusterBoxPurchaseEvent::PreflightBlocked { level, risks } => {
                assert_eq!(level, "COMPROMISED");
                assert!(risks.iter().any(|r| r == "DEVICE_ROOTED"));
            }
            other => panic!("expected PreflightBlocked, got {other:?}"),
        }
    }

    #[test]
    fn maps_verify_outcomes_from_core() {
        let valid = map_verify(PinVerifyOutcome::Valid {
            payload: json!({"ok": true}),
        });
        assert!(matches!(
            valid,
            MusterBoxPurchaseEvent::VerifyValid { ref payload }
                if payload.get("ok") == Some(&json!(true))
        ));

        let wrong = map_verify(PinVerifyOutcome::WrongPin {
            locked: false,
            attempts: 2,
        });
        match wrong {
            MusterBoxPurchaseEvent::VerifyWrongPin { locked, attempts } => {
                assert!(!locked);
                assert_eq!(attempts, 2);
            }
            other => panic!("expected VerifyWrongPin, got {other:?}"),
        }

        let failed = map_verify(PinVerifyOutcome::Failed {
            code: "PIN_SESSION_EXPIRED".into(),
            message: "expired".into(),
        });
        match failed {
            MusterBoxPurchaseEvent::VerifyFailed { code, .. } => {
                assert_eq!(code, "PIN_SESSION_EXPIRED");
            }
            other => panic!("expected VerifyFailed, got {other:?}"),
        }
    }

    #[test]
    fn failed_event_carries_canonical_code() {
        let error = SdkError::ManualTickRequired {
            code: musterbox_sdk::SdkErrorCode::ManualTickRequired,
        };
        match failed("verify_pin", &error) {
            MusterBoxPurchaseEvent::Failed {
                command,
                code,
                message,
            } => {
                assert_eq!(command, "verify_pin");
                assert_eq!(code.0, "MBX-SDK-011");
                assert!(!message.is_empty());
            }
            other => panic!("expected Failed, got {other:?}"),
        }
    }

    #[test]
    fn dispatch_blocks_on_forced_risk_without_network() {
        // Mirrors the core's own test: a rooted risk short-circuits the
        // pre-flight before any backend mint (the best-effort security-event
        // report to a dead port must not fail the purchase).
        let client = Arc::new(
            PurchaseClient::new("http://127.0.0.1:1", Some("test-token")).expect("client"),
        );
        let request = MintRequest {
            forced_risks: vec!["DEVICE_ROOTED".into()],
            ..MintRequest::new("item-1", 1.0, "purchase-1")
        };
        let event = dispatch_purchase(
            &client,
            MusterBoxPurchaseCommand::MintPinSession { request },
        );
        match event {
            MusterBoxPurchaseEvent::PreflightBlocked { level, risks } => {
                assert_eq!(level, "COMPROMISED");
                assert!(risks.iter().any(|r| r == "DEVICE_ROOTED"));
            }
            other => panic!("expected blocked pre-flight, got {other:?}"),
        }
    }
}
