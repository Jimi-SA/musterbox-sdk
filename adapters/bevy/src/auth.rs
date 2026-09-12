//! Typed authentication outcomes.
//!
//! Every auth command drained from [`crate::MusterBoxCommands`] produces one
//! [`MusterBoxAuthResult`] in addition to the generic
//! [`MusterBoxCommandOutcome`]. Both are derived from the **same** single SDK
//! call; the core is never invoked twice for one command (ADR-092).

use std::sync::Arc;

use bevy_ecs_macros::Message;

use musterbox_sdk::MusterBoxSdk;

use crate::error::MusterBoxErrorCode;
use crate::events::{MusterBoxCommand, MusterBoxCommandOutcome};

/// Typed result of a drained authentication command.
#[derive(Debug, Clone, PartialEq, Eq, Message)]
pub enum MusterBoxAuthResult {
    /// `authenticate` succeeded; the core session is authenticated.
    Authenticated,
    /// `refresh_session` completed; `refreshed` is false when the session was
    /// fresh or absent.
    Refresh {
        /// Whether a token refresh was performed.
        refreshed: bool,
    },
    /// `logout` succeeded; the core cleared the local session.
    LoggedOut,
    /// The command failed, carrying the core's canonical `MBX-SDK-###` code.
    Failed {
        /// The command that failed.
        action: &'static str,
        /// Canonical core error code.
        code: MusterBoxErrorCode,
        /// Human-readable core error message.
        message: String,
    },
}

/// Dispatch an auth command to the core and produce its typed result plus the
/// generic outcome. Returns `None` for non-auth commands (which the command
/// dispatcher handles separately). Each SDK call happens exactly once.
pub(crate) fn dispatch_auth(
    sdk: &Arc<MusterBoxSdk>,
    command: &MusterBoxCommand,
) -> Option<(MusterBoxAuthResult, MusterBoxCommandOutcome)> {
    let name = command.name();
    let pair = match command {
        MusterBoxCommand::Authenticate {
            identifier,
            password,
        } => match sdk.authenticate(identifier, password) {
            Ok(_) => (
                MusterBoxAuthResult::Authenticated,
                MusterBoxCommandOutcome::ok(name),
            ),
            Err(error) => (
                MusterBoxAuthResult::Failed {
                    action: name,
                    code: MusterBoxErrorCode::from_sdk_error(&error),
                    message: error.to_string(),
                },
                MusterBoxCommandOutcome::err(name, &error),
            ),
        },
        MusterBoxCommand::RefreshSession => match sdk.refresh_session() {
            Ok(refreshed) => {
                let mut outcome = MusterBoxCommandOutcome::ok(name);
                outcome.message = Some(if refreshed {
                    "session refreshed".to_string()
                } else {
                    "session fresh; no refresh needed".to_string()
                });
                (MusterBoxAuthResult::Refresh { refreshed }, outcome)
            }
            Err(error) => (
                MusterBoxAuthResult::Failed {
                    action: name,
                    code: MusterBoxErrorCode::from_sdk_error(&error),
                    message: error.to_string(),
                },
                MusterBoxCommandOutcome::err(name, &error),
            ),
        },
        MusterBoxCommand::Logout => match sdk.logout() {
            Ok(()) => (
                MusterBoxAuthResult::LoggedOut,
                MusterBoxCommandOutcome::ok(name),
            ),
            Err(error) => (
                MusterBoxAuthResult::Failed {
                    action: name,
                    code: MusterBoxErrorCode::from_sdk_error(&error),
                    message: error.to_string(),
                },
                MusterBoxCommandOutcome::err(name, &error),
            ),
        },
        _ => return None,
    };
    Some(pair)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auth_result_matches_on_variants() {
        let ok = MusterBoxAuthResult::Refresh { refreshed: false };
        assert_eq!(ok, MusterBoxAuthResult::Refresh { refreshed: false });
        assert_ne!(ok, MusterBoxAuthResult::LoggedOut);
    }
}
