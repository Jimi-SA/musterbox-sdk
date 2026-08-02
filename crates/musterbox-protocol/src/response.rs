//! Response envelope and outcomes.

use serde::{Deserialize, Serialize};

use crate::error::ProtocolError;
use crate::id::*;
use crate::metadata::EnvelopeMetadata;
use crate::version::ProtocolVersion;

/// Response outcome — the result of processing a command.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase", tag = "type")]
pub enum ResponseOutcome<T> {
    /// The request was accepted.
    Accepted(T),
    /// The request was rejected.
    Rejected(ProtocolError),
    /// The request requires further processing.
    Deferred(DeferredResponse),
}

/// Deferred response — indicates further processing needed.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeferredResponse {
    /// Reference for future resolution.
    pub reference: String,
    /// Estimated wait time in milliseconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub estimated_wait_ms: Option<u64>,
    /// Message describing why it was deferred.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

/// Response-specific metadata.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResponseMetadata {
    /// Base envelope metadata.
    pub envelope: EnvelopeMetadata,
    /// The command this response is for.
    pub command_message_id: MessageId,
    /// The command kind this response is for.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub command_kind: Option<String>,
}

/// A versioned response envelope.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResponseEnvelope<T> {
    /// Response metadata.
    pub metadata: ResponseMetadata,
    /// Response outcome.
    pub outcome: ResponseOutcome<T>,
}

impl ResponseMetadata {
    /// Create response metadata.
    #[must_use]
    pub fn new(message_id: MessageId, command_message_id: MessageId) -> Self {
        Self {
            envelope: EnvelopeMetadata::minimal(message_id),
            command_message_id,
            command_kind: None,
        }
    }
}

impl<T> ResponseEnvelope<T> {
    /// Create an accepted response.
    #[must_use]
    pub fn accepted(message_id: MessageId, command_message_id: MessageId, result: T) -> Self {
        Self {
            metadata: ResponseMetadata::new(message_id, command_message_id),
            outcome: ResponseOutcome::Accepted(result),
        }
    }

    /// Create a rejected response.
    #[must_use]
    pub fn rejected(
        message_id: MessageId,
        command_message_id: MessageId,
        error: ProtocolError,
    ) -> Self {
        Self {
            metadata: ResponseMetadata::new(message_id, command_message_id),
            outcome: ResponseOutcome::Rejected(error),
        }
    }

    /// Create a deferred response.
    #[must_use]
    pub fn deferred(
        message_id: MessageId,
        command_message_id: MessageId,
        deferred: DeferredResponse,
    ) -> Self {
        Self {
            metadata: ResponseMetadata::new(message_id, command_message_id),
            outcome: ResponseOutcome::Deferred(deferred),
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

/// SDK initialize accepted result.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SdkInitializeAccepted {
    pub sdk_version: String,
    pub protocol_version: ProtocolVersion,
}

/// Session open accepted result.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionOpenAccepted {
    pub session_id: SessionId,
}

/// Health check accepted result.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthCheckAccepted {
    pub status: String,
    pub timestamp: crate::timestamp::ProtocolTimestamp,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error_types::ProtocolErrorCode;

    #[test]
    fn accepted_response() {
        let msg_id = MessageId::new("resp-1").unwrap();
        let cmd_id = MessageId::new("cmd-1").unwrap();
        let resp = ResponseEnvelope::accepted(
            msg_id.clone(),
            cmd_id.clone(),
            SdkInitializeAccepted {
                sdk_version: "0.1.0".into(),
                protocol_version: ProtocolVersion::CURRENT,
            },
        );
        assert_eq!(resp.message_id(), &msg_id);
    }

    #[test]
    fn rejected_response() {
        let msg_id = MessageId::new("resp-2").unwrap();
        let cmd_id = MessageId::new("cmd-2").unwrap();
        let err = ProtocolError::new(ProtocolErrorCode::InvalidIdentifier, "bad id");
        let resp = ResponseEnvelope::<()>::rejected(msg_id, cmd_id, err);
        match &resp.outcome {
            ResponseOutcome::Rejected(e) => {
                assert_eq!(e.code, ProtocolErrorCode::InvalidIdentifier);
            }
            _ => panic!("expected rejected"),
        }
    }

    #[test]
    fn deferred_response() {
        let msg_id = MessageId::new("resp-3").unwrap();
        let cmd_id = MessageId::new("cmd-3").unwrap();
        let deferred = DeferredResponse {
            reference: "ref-123".into(),
            estimated_wait_ms: Some(5000),
            message: Some("processing".into()),
        };
        let resp = ResponseEnvelope::<()>::deferred(msg_id, cmd_id, deferred);
        match &resp.outcome {
            ResponseOutcome::Deferred(d) => assert_eq!(d.reference, "ref-123"),
            _ => panic!("expected deferred"),
        }
    }

    #[test]
    fn response_serialization() {
        let msg_id = MessageId::new("resp-1").unwrap();
        let cmd_id = MessageId::new("cmd-1").unwrap();
        let resp = ResponseEnvelope::accepted(msg_id, cmd_id, ());
        let json = serde_json::to_string(&resp).unwrap();
        assert!(json.contains("accepted"));
    }
}
