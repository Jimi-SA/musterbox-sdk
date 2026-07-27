//! Common envelope metadata.

use serde::{Deserialize, Serialize};

use crate::extension::ExtensionMap;
use crate::id::*;
use crate::sequence::SequenceNumber;
use crate::timestamp::ProtocolTimestamp;
use crate::version::ProtocolVersion;

/// Optional trace context for distributed tracing.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TraceContext {
    /// Trace identifier.
    pub trace_id: String,
    /// Span identifier.
    pub span_id: String,
}

/// Common metadata shared across all envelope types.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnvelopeMetadata {
    /// Protocol version used to encode this message.
    pub protocol_version: ProtocolVersion,
    /// Unique message identifier.
    pub message_id: MessageId,
    /// Correlation ID — groups related operations.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub correlation_id: Option<CorrelationId>,
    /// Causation ID — points to the causing message.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub causation_id: Option<CausationId>,
    /// Session ID — scoped to an SDK session.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
    /// Game ID — references the game.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub game_id: Option<GameId>,
    /// Sequence number within declared scope.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sequence: Option<SequenceNumber>,
    /// When the message was created.
    pub created_at: ProtocolTimestamp,
    /// When the message was sent (may differ from created_at).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sent_at: Option<ProtocolTimestamp>,
    /// When the message expires.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<ProtocolTimestamp>,
    /// Optional trace context.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trace_context: Option<TraceContext>,
    /// Extension data.
    #[serde(default, skip_serializing_if = "ExtensionMap::is_empty")]
    pub extensions: ExtensionMap,
}

impl EnvelopeMetadata {
    /// Create minimal metadata with required fields.
    #[must_use]
    pub fn minimal(message_id: MessageId) -> Self {
        Self {
            protocol_version: ProtocolVersion::CURRENT,
            message_id,
            correlation_id: None,
            causation_id: None,
            session_id: None,
            game_id: None,
            sequence: None,
            created_at: ProtocolTimestamp::now(),
            sent_at: None,
            expires_at: None,
            trace_context: None,
            extensions: ExtensionMap::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn minimal_metadata() {
        let msg_id = MessageId::new("msg-1").unwrap();
        let meta = EnvelopeMetadata::minimal(msg_id.clone());
        assert_eq!(meta.protocol_version, ProtocolVersion::CURRENT);
        assert_eq!(meta.message_id, msg_id);
        assert!(meta.correlation_id.is_none());
        assert!(meta.session_id.is_none());
        assert!(meta.extensions.is_empty());
    }

    #[test]
    fn serialization_roundtrip() {
        let msg_id = MessageId::new("msg-1").unwrap();
        let mut meta = EnvelopeMetadata::minimal(msg_id);
        meta.correlation_id = Some(CorrelationId::new("corr-1").unwrap());
        meta.session_id = Some(SessionId::new("sess-1").unwrap());

        let json = serde_json::to_string(&meta).unwrap();
        let parsed: EnvelopeMetadata = serde_json::from_str(&json).unwrap();
        assert_eq!(meta.message_id, parsed.message_id);
        assert_eq!(meta.correlation_id, parsed.correlation_id);
    }

    #[test]
    fn optional_fields_skipped() {
        let msg_id = MessageId::new("msg-1").unwrap();
        let meta = EnvelopeMetadata::minimal(msg_id);
        let json = serde_json::to_string(&meta).unwrap();
        assert!(!json.contains("correlation_id"));
        assert!(!json.contains("session_id"));
    }
}
