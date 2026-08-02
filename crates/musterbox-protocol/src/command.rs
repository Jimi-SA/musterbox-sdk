//! Command envelope and command kinds.

use serde::{Deserialize, Serialize};
use std::fmt;

use crate::id::*;
use crate::metadata::EnvelopeMetadata;
use crate::value::ProtocolValue;
use crate::version::ProtocolVersion;

/// Supported command kinds.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CommandKind {
    SdkInitializeRequested,
    SessionOpenRequested,
    SessionCloseRequested,
    EventSubmissionRequested,
    FlushRequested,
    HealthCheckRequested,
    CompatibilityCheckRequested,
}

impl fmt::Display for CommandKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SdkInitializeRequested => write!(f, "sdk-initialize-requested"),
            Self::SessionOpenRequested => write!(f, "session-open-requested"),
            Self::SessionCloseRequested => write!(f, "session-close-requested"),
            Self::EventSubmissionRequested => write!(f, "event-submission-requested"),
            Self::FlushRequested => write!(f, "flush-requested"),
            Self::HealthCheckRequested => write!(f, "health-check-requested"),
            Self::CompatibilityCheckRequested => write!(f, "compatibility-check-requested"),
        }
    }
}

/// Command-specific metadata.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommandMetadata {
    /// Base envelope metadata.
    pub envelope: EnvelopeMetadata,
    /// Command kind.
    pub command_kind: CommandKind,
    /// Idempotency key for retry deduplication.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub idempotency_key: Option<IdempotencyKey>,
}

/// A versioned command envelope.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommandEnvelope<T> {
    /// Command metadata.
    pub metadata: CommandMetadata,
    /// Command payload.
    pub command: T,
}

impl CommandMetadata {
    /// Create command metadata.
    #[must_use]
    pub fn new(message_id: MessageId, kind: CommandKind) -> Self {
        Self {
            envelope: EnvelopeMetadata::minimal(message_id),
            command_kind: kind,
            idempotency_key: None,
        }
    }
}

impl<T> CommandEnvelope<T> {
    /// Create a command envelope.
    #[must_use]
    pub fn new(message_id: MessageId, kind: CommandKind, command: T) -> Self {
        Self {
            metadata: CommandMetadata::new(message_id, kind),
            command,
        }
    }

    /// Get the protocol version.
    #[must_use]
    pub fn protocol_version(&self) -> ProtocolVersion {
        self.metadata.envelope.protocol_version
    }

    /// Get the message ID.
    #[must_use]
    pub fn message_id(&self) -> &MessageId {
        &self.metadata.envelope.message_id
    }
}

/// SDK initialize command payload.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SdkInitializeCommand {
    pub game_id: GameId,
    pub configuration_fingerprint: Option<String>,
}

/// Session open command payload.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionOpenCommand {
    pub game_id: GameId,
    pub player_id: Option<PlayerId>,
}

/// Session close command payload.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionCloseCommand {
    pub reason: Option<String>,
}

/// Event submission command payload.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventSubmissionCommand {
    pub events: Vec<ProtocolValue>,
}

/// Flush command payload.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FlushCommand;

/// Health check command payload.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthCheckCommand;

/// Compatibility check command payload.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompatibilityCheckCommand {
    pub supported_versions: Vec<ProtocolVersion>,
    pub capabilities: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_kind_display() {
        assert_eq!(
            format!("{}", CommandKind::SdkInitializeRequested),
            "sdk-initialize-requested"
        );
        assert_eq!(
            format!("{}", CommandKind::HealthCheckRequested),
            "health-check-requested"
        );
    }

    #[test]
    fn command_envelope_creation() {
        let msg_id = MessageId::new("cmd-1").unwrap();
        let cmd = SdkInitializeCommand {
            game_id: GameId::new("game-1").unwrap(),
            configuration_fingerprint: None,
        };
        let env = CommandEnvelope::new(msg_id.clone(), CommandKind::SdkInitializeRequested, cmd);
        assert_eq!(env.message_id(), &msg_id);
        assert_eq!(env.protocol_version(), ProtocolVersion::CURRENT);
    }

    #[test]
    fn command_envelope_serialization() {
        let msg_id = MessageId::new("cmd-1").unwrap();
        let cmd = SdkInitializeCommand {
            game_id: GameId::new("game-1").unwrap(),
            configuration_fingerprint: None,
        };
        let env = CommandEnvelope::new(msg_id, CommandKind::SdkInitializeRequested, cmd);
        let json = serde_json::to_string(&env).unwrap();
        assert!(json.contains("sdk-initialize-requested"));
    }

    #[test]
    fn command_kind_serialization_roundtrip() {
        let kinds = [
            CommandKind::SdkInitializeRequested,
            CommandKind::SessionOpenRequested,
            CommandKind::SessionCloseRequested,
            CommandKind::EventSubmissionRequested,
            CommandKind::FlushRequested,
            CommandKind::HealthCheckRequested,
            CommandKind::CompatibilityCheckRequested,
        ];
        for kind in &kinds {
            let json = serde_json::to_string(kind).unwrap();
            let parsed: CommandKind = serde_json::from_str(&json).unwrap();
            assert_eq!(*kind, parsed);
        }
    }
}
