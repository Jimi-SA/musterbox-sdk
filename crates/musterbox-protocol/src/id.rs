//! Core protocol identifiers.
//!
//! All identifiers are opaque strings with validated format.
//! They do not assume UUID, database keys, or specific structure.

use std::fmt;
use serde::{Deserialize, Serialize};

/// Maximum identifier length.
pub const MAX_IDENTIFIER_LENGTH: usize = 128;

/// Minimum identifier length.
pub const MIN_IDENTIFIER_LENGTH: usize = 1;

/// Error for invalid identifiers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidIdentifier(pub String);

impl fmt::Display for InvalidIdentifier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid identifier: {}", self.0)
    }
}

impl std::error::Error for InvalidIdentifier {}

/// Validate an identifier string.
///
/// Rules:
/// - Must not be empty
/// - Must not exceed [`MAX_IDENTIFIER_LENGTH`]
/// - Must not contain control characters (0x00..=0x1F, 0x7F)
/// - Must not contain path traversal characters
fn validate_identifier(value: &str) -> Result<(), InvalidIdentifier> {
    if value.is_empty() {
        return Err(InvalidIdentifier("empty identifier".into()));
    }
    if value.len() > MAX_IDENTIFIER_LENGTH {
        return Err(InvalidIdentifier(format!(
            "identifier exceeds maximum length of {MAX_IDENTIFIER_LENGTH}"
        )));
    }
    for c in value.chars() {
        if c.is_control() {
            return Err(InvalidIdentifier(
                "identifier contains control character".into(),
            ));
        }
    }
    if value.contains('\\') || value.contains('\0') {
        return Err(InvalidIdentifier(
            "identifier contains path separator or null".into(),
        ));
    }
    Ok(())
}

macro_rules! define_identifier {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
        pub struct $name(String);

        impl $name {
            /// Create a new identifier, validating format.
            ///
            /// # Errors
            ///
            /// Returns [`InvalidIdentifier`] if the value is empty, too long,
            /// or contains invalid characters.
            pub fn new(value: impl Into<String>) -> Result<Self, InvalidIdentifier> {
                let s = value.into();
                validate_identifier(&s)?;
                Ok(Self(s))
            }

            /// Create without validation — for internal use only.
            ///
            /// # Safety
            ///
            /// Callers must ensure the value is valid.
            #[must_use]
            pub fn new_unchecked(value: impl Into<String>) -> Self {
                Self(value.into())
            }

            /// Get the inner string value.
            #[must_use]
            pub fn as_str(&self) -> &str {
                &self.0
            }

            /// Get the byte length.
            #[must_use]
            pub fn len(&self) -> usize {
                self.0.len()
            }

            /// Returns true if the identifier is empty.
            #[must_use]
            pub fn is_empty(&self) -> bool {
                self.0.is_empty()
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}", self.0)
            }
        }

        impl AsRef<str> for $name {
            fn as_ref(&self) -> &str {
                &self.0
            }
        }

        impl From<$name> for String {
            fn from(id: $name) -> Self {
                id.0
            }
        }
    };
}

define_identifier!(
    /// Unique message identifier — present on every top-level protocol message.
    MessageId
);

define_identifier!(
    /// Request identifier for tracking client-initiated requests.
    RequestId
);

define_identifier!(
    /// Command identifier — specific to command messages.
    CommandId
);

define_identifier!(
    /// Event identifier — specific to event messages.
    EventId
);

define_identifier!(
    /// Acknowledgement identifier.
    AcknowledgementId
);

define_identifier!(
    /// Correlation ID — groups related operations into one workflow.
    CorrelationId
);

define_identifier!(
    /// Causation ID — points to the message that directly caused this message.
    CausationId
);

define_identifier!(
    /// Session identifier — scoped to an SDK session.
    SessionId
);

define_identifier!(
    /// Game identifier — references a game registration.
    GameId
);

define_identifier!(
    /// Player identifier — references a player account.
    PlayerId
);

define_identifier!(
    /// Participant identifier — references a tournament participant.
    ParticipantId
);

define_identifier!(
    /// Match identifier — references a specific match instance.
    MatchId
);

define_identifier!(
    /// Tournament identifier — references a tournament.
    TournamentId
);

define_identifier!(
    /// Squad identifier — references a team or squad.
    SquadId
);

define_identifier!(
    /// Device session identifier — scoped to a device.
    DeviceSessionId
);

define_identifier!(
    /// Idempotency key — for command retry deduplication.
    IdempotencyKey
);

define_identifier!(
    /// Batch identifier — identifies an event batch.
    BatchId
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_identifier() {
        let id = MessageId::new("test-msg-123").unwrap();
        assert_eq!(id.as_str(), "test-msg-123");
    }

    #[test]
    fn empty_identifier_fails() {
        assert!(MessageId::new("").is_err());
    }

    #[test]
    fn too_long_identifier_fails() {
        let long = "a".repeat(MAX_IDENTIFIER_LENGTH + 1);
        assert!(MessageId::new(long).is_err());
    }

    #[test]
    fn control_character_fails() {
        assert!(MessageId::new("test\x00msg").is_err());
        assert!(MessageId::new("test\x1Fmsg").is_err());
    }

    #[test]
    fn path_separator_fails() {
        assert!(MessageId::new("test\\msg").is_err());
    }

    #[test]
    fn null_fails() {
        assert!(MessageId::new("test\x00msg").is_err());
    }

    #[test]
    fn display() {
        let id = MessageId::new("abc").unwrap();
        assert_eq!(format!("{id}"), "abc");
    }

    #[test]
    fn length() {
        let id = MessageId::new("abc").unwrap();
        assert_eq!(id.len(), 3);
        assert!(!id.is_empty());
    }

    #[test]
    fn serialization_roundtrip() {
        let id = SessionId::new("sess-123").unwrap();
        let json = serde_json::to_string(&id).unwrap();
        let parsed: SessionId = serde_json::from_str(&json).unwrap();
        assert_eq!(id, parsed);
    }

    #[test]
    fn case_preserved() {
        let id = GameId::new("MyGame").unwrap();
        assert_eq!(id.as_str(), "MyGame");
    }

    #[test]
    fn max_length_boundary() {
        let max = "a".repeat(MAX_IDENTIFIER_LENGTH);
        assert!(MessageId::new(max).is_ok());
    }

    #[test]
    fn from_string_conversion() {
        let id = GameId::new("test").unwrap();
        let s: String = id.into();
        assert_eq!(s, "test");
    }

    #[test]
    fn various_identifier_types() {
        let _ = RequestId::new("req-1").unwrap();
        let _ = CommandId::new("cmd-1").unwrap();
        let _ = EventId::new("evt-1").unwrap();
        let _ = AcknowledgementId::new("ack-1").unwrap();
        let _ = CorrelationId::new("corr-1").unwrap();
        let _ = CausationId::new("caus-1").unwrap();
        let _ = PlayerId::new("player-1").unwrap();
        let _ = ParticipantId::new("part-1").unwrap();
        let _ = MatchId::new("match-1").unwrap();
        let _ = TournamentId::new("tourn-1").unwrap();
        let _ = SquadId::new("squad-1").unwrap();
        let _ = DeviceSessionId::new("dev-1").unwrap();
        let _ = IdempotencyKey::new("idem-1").unwrap();
        let _ = BatchId::new("batch-1").unwrap();
    }
}
