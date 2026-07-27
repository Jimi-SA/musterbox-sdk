//! Event envelope, event kinds, event source, and gameplay observation.

use std::fmt;
use serde::{Deserialize, Serialize};

use crate::id::*;
use crate::metadata::EnvelopeMetadata;
use crate::sequence::SequenceNumber;
use crate::timestamp::ProtocolTimestamp;
use crate::value::ProtocolValue;
use crate::version::ProtocolVersion;

/// Supported event kinds.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EventKind {
    SdkInitialized,
    SdkReady,
    SdkDegraded,
    SdkStopping,
    SdkStopped,
    SdkFailureObserved,
    ConfigurationAccepted,
    ConfigurationRejected,
    SessionOpening,
    SessionOpened,
    SessionClosing,
    SessionClosed,
    EventQueued,
    EventBatchPrepared,
    EventAcknowledged,
    EventRejected,
    FlushStarted,
    FlushCompleted,
    CompatibilityEvaluated,
    GameplayObservationSubmitted,
}

impl fmt::Display for EventKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SdkInitialized => write!(f, "sdk-initialized"),
            Self::SdkReady => write!(f, "sdk-ready"),
            Self::SdkDegraded => write!(f, "sdk-degraded"),
            Self::SdkStopping => write!(f, "sdk-stopping"),
            Self::SdkStopped => write!(f, "sdk-stopped"),
            Self::SdkFailureObserved => write!(f, "sdk-failure-observed"),
            Self::ConfigurationAccepted => write!(f, "configuration-accepted"),
            Self::ConfigurationRejected => write!(f, "configuration-rejected"),
            Self::SessionOpening => write!(f, "session-opening"),
            Self::SessionOpened => write!(f, "session-opened"),
            Self::SessionClosing => write!(f, "session-closing"),
            Self::SessionClosed => write!(f, "session-closed"),
            Self::EventQueued => write!(f, "event-queued"),
            Self::EventBatchPrepared => write!(f, "event-batch-prepared"),
            Self::EventAcknowledged => write!(f, "event-acknowledged"),
            Self::EventRejected => write!(f, "event-rejected"),
            Self::FlushStarted => write!(f, "flush-started"),
            Self::FlushCompleted => write!(f, "flush-completed"),
            Self::CompatibilityEvaluated => write!(f, "compatibility-evaluated"),
            Self::GameplayObservationSubmitted => write!(f, "gameplay-observation-submitted"),
        }
    }
}

/// Event source classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EventSource {
    GameClient,
    EngineAdapter,
    SdkCore,
    Platform,
    Testkit,
    Unknown,
}

impl fmt::Display for EventSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::GameClient => write!(f, "game-client"),
            Self::EngineAdapter => write!(f, "engine-adapter"),
            Self::SdkCore => write!(f, "sdk-core"),
            Self::Platform => write!(f, "platform"),
            Self::Testkit => write!(f, "testkit"),
            Self::Unknown => write!(f, "unknown"),
        }
    }
}

/// Event-specific metadata.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventMetadata {
    /// Base envelope metadata.
    pub envelope: EnvelopeMetadata,
    /// Event kind.
    pub event_kind: EventKind,
    /// When the source claims the event occurred.
    pub occurred_at: ProtocolTimestamp,
    /// When the SDK observed or recorded the event.
    pub observed_at: ProtocolTimestamp,
    /// Event source classification.
    pub source: EventSource,
    /// Optional source instance identifier for diagnostics.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_instance: Option<String>,
    /// Delivery attempt number (0 for first attempt).
    #[serde(default)]
    pub delivery_attempt: u32,
}

/// Event namespace for gameplay observations.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct EventNamespace(String);

impl EventNamespace {
    /// Well-known namespaces.
    pub const SDK: &'static str = "musterbox.sdk";
    pub const GAMEPLAY: &'static str = "musterbox.gameplay";
    pub const CUSTOM: &'static str = "developer.custom";

    /// Create a new event namespace.
    ///
    /// # Errors
    ///
    /// Returns an error if the namespace is empty or too long.
    pub fn new(value: impl Into<String>) -> Result<Self, String> {
        let s = value.into();
        if s.is_empty() {
            return Err("empty namespace".into());
        }
        if s.len() > 128 {
            return Err("namespace too long".into());
        }
        Ok(Self(s))
    }

    /// Get the inner string.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for EventNamespace {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Generic gameplay observation — a client-submitted claim awaiting validation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameplayObservation {
    /// Event namespace.
    pub namespace: EventNamespace,
    /// Observation kind within the namespace.
    pub kind: String,
    /// Participant ID (optional).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub participant_id: Option<ParticipantId>,
    /// Match ID (optional).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub match_id: Option<MatchId>,
    /// Tournament ID (optional).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tournament_id: Option<TournamentId>,
    /// Client-side sequence number.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub client_sequence: Option<SequenceNumber>,
    /// Observation payload.
    pub payload: ProtocolValue,
}

/// A versioned event envelope.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventEnvelope<T> {
    /// Event metadata.
    pub metadata: EventMetadata,
    /// Event payload.
    pub event: T,
}

impl EventMetadata {
    /// Create event metadata.
    #[must_use]
    pub fn new(
        message_id: MessageId,
        kind: EventKind,
        source: EventSource,
    ) -> Self {
        let now = ProtocolTimestamp::now();
        Self {
            envelope: EnvelopeMetadata::minimal(message_id),
            event_kind: kind,
            occurred_at: now,
            observed_at: now,
            source,
            source_instance: None,
            delivery_attempt: 0,
        }
    }
}

impl<T> EventEnvelope<T> {
    /// Create an event envelope.
    #[must_use]
    pub fn new(message_id: MessageId, kind: EventKind, source: EventSource, event: T) -> Self {
        Self {
            metadata: EventMetadata::new(message_id, kind, source),
            event,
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
    fn event_kind_display() {
        assert_eq!(format!("{}", EventKind::SdkReady), "sdk-ready");
        assert_eq!(
            format!("{}", EventKind::GameplayObservationSubmitted),
            "gameplay-observation-submitted"
        );
    }

    #[test]
    fn event_source_display() {
        assert_eq!(format!("{}", EventSource::GameClient), "game-client");
        assert_eq!(format!("{}", EventSource::SdkCore), "sdk-core");
    }

    #[test]
    fn event_envelope_creation() {
        let msg_id = MessageId::new("evt-1").unwrap();
        let env = EventEnvelope::new(
            msg_id.clone(),
            EventKind::SdkReady,
            EventSource::SdkCore,
            (),
        );
        assert_eq!(env.message_id(), &msg_id);
        assert_eq!(env.metadata.source, EventSource::SdkCore);
    }

    #[test]
    fn gameplay_observation() {
        let obs = GameplayObservation {
            namespace: EventNamespace::new(EventNamespace::GAMEPLAY).unwrap(),
            kind: "score-updated".into(),
            participant_id: Some(ParticipantId::new("p1").unwrap()),
            match_id: None,
            tournament_id: None,
            client_sequence: None,
            payload: ProtocolValue::Object(vec![
                ("score".into(), ProtocolValue::Integer(100)),
            ]),
        };
        let json = serde_json::to_string(&obs).unwrap();
        assert!(json.contains("musterbox.gameplay"));
    }

    #[test]
    fn event_kind_serialization_roundtrip() {
        let kinds = [
            EventKind::SdkInitialized,
            EventKind::SdkReady,
            EventKind::SessionOpened,
            EventKind::GameplayObservationSubmitted,
        ];
        for kind in &kinds {
            let json = serde_json::to_string(kind).unwrap();
            let parsed: EventKind = serde_json::from_str(&json).unwrap();
            assert_eq!(*kind, parsed);
        }
    }

    #[test]
    fn event_namespace() {
        assert_eq!(EventNamespace::SDK, "musterbox.sdk");
        assert_eq!(EventNamespace::GAMEPLAY, "musterbox.gameplay");
        assert!(EventNamespace::new("").is_err());
        assert!(EventNamespace::new("valid.ns").is_ok());
    }
}
