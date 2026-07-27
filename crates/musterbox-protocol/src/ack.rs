//! Acknowledgement envelope.

use std::fmt;
use serde::{Deserialize, Serialize};

use crate::error::ProtocolError;
use crate::id::*;
use crate::metadata::EnvelopeMetadata;
use crate::timestamp::ProtocolTimestamp;
use crate::version::ProtocolVersion;

/// Acknowledgement status — distinguishes receipt from acceptance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AcknowledgementStatus {
    /// The message was received.
    Received,
    /// The message was accepted for processing.
    Accepted,
    /// The message was rejected.
    Rejected,
    /// The message is a duplicate.
    Duplicate,
    /// The message is deferred for later processing.
    Deferred,
}

impl fmt::Display for AcknowledgementStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Received => write!(f, "received"),
            Self::Accepted => write!(f, "accepted"),
            Self::Rejected => write!(f, "rejected"),
            Self::Duplicate => write!(f, "duplicate"),
            Self::Deferred => write!(f, "deferred"),
        }
    }
}

/// Acknowledgement-specific metadata.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AcknowledgementMetadata {
    /// Base envelope metadata.
    pub envelope: EnvelopeMetadata,
    /// The message being acknowledged.
    pub acknowledged_message_id: MessageId,
    /// Acknowledgement status.
    pub status: AcknowledgementStatus,
    /// When the message was processed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub processed_at: Option<ProtocolTimestamp>,
    /// Error details if rejected.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<ProtocolError>,
}

/// A versioned acknowledgement envelope.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AcknowledgementEnvelope {
    /// Acknowledgement metadata.
    pub metadata: AcknowledgementMetadata,
}

impl AcknowledgementMetadata {
    /// Create acknowledgement metadata.
    #[must_use]
    pub fn new(
        message_id: MessageId,
        acknowledged_message_id: MessageId,
        status: AcknowledgementStatus,
    ) -> Self {
        Self {
            envelope: EnvelopeMetadata::minimal(message_id),
            acknowledged_message_id,
            status,
            processed_at: Some(ProtocolTimestamp::now()),
            error: None,
        }
    }
}

impl AcknowledgementEnvelope {
    /// Create an acknowledgement.
    #[must_use]
    pub fn new(
        message_id: MessageId,
        acknowledged_message_id: MessageId,
        status: AcknowledgementStatus,
    ) -> Self {
        Self {
            metadata: AcknowledgementMetadata::new(message_id, acknowledged_message_id, status),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ack_status_display() {
        assert_eq!(format!("{}", AcknowledgementStatus::Received), "received");
        assert_eq!(format!("{}", AcknowledgementStatus::Accepted), "accepted");
        assert_eq!(format!("{}", AcknowledgementStatus::Rejected), "rejected");
        assert_eq!(format!("{}", AcknowledgementStatus::Duplicate), "duplicate");
        assert_eq!(format!("{}", AcknowledgementStatus::Deferred), "deferred");
    }

    #[test]
    fn ack_creation() {
        let msg_id = MessageId::new("ack-1").unwrap();
        let target_id = MessageId::new("msg-target").unwrap();
        let ack = AcknowledgementEnvelope::new(
            msg_id.clone(),
            target_id.clone(),
            AcknowledgementStatus::Received,
        );
        assert_eq!(ack.message_id(), &msg_id);
        assert_eq!(ack.metadata.acknowledged_message_id, target_id);
    }

    #[test]
    fn ack_serialization() {
        let msg_id = MessageId::new("ack-1").unwrap();
        let target_id = MessageId::new("msg-1").unwrap();
        let ack = AcknowledgementEnvelope::new(
            msg_id,
            target_id,
            AcknowledgementStatus::Accepted,
        );
        let json = serde_json::to_string(&ack).unwrap();
        assert!(json.contains("accepted"));
    }

    #[test]
    fn ack_status_serialization_roundtrip() {
        let statuses = [
            AcknowledgementStatus::Received,
            AcknowledgementStatus::Accepted,
            AcknowledgementStatus::Rejected,
            AcknowledgementStatus::Duplicate,
            AcknowledgementStatus::Deferred,
        ];
        for status in &statuses {
            let json = serde_json::to_string(status).unwrap();
            let parsed: AcknowledgementStatus = serde_json::from_str(&json).unwrap();
            assert_eq!(*status, parsed);
        }
    }
}
