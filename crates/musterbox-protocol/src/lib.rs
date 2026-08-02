#![allow(
    clippy::missing_errors_doc,
    clippy::missing_const_for_fn,
    clippy::must_use_candidate,
    clippy::uninlined_format_args,
    clippy::use_self,
    clippy::format_collect,
    clippy::redundant_closure_for_method_calls,
    clippy::too_many_lines,
    clippy::wildcard_imports,
    clippy::doc_markdown,
    clippy::match_same_arms,
    clippy::option_if_let_else,
    clippy::bool_to_int_with_if,
    clippy::derivable_impls,
    clippy::if_not_else,
    clippy::explicit_iter_loop,
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::approx_constant,
    clippy::unwrap_used,
    clippy::panic,
    clippy::redundant_clone,
    clippy::unreadable_literal
)]

pub mod ack;
pub mod batch;
pub mod canonical;
pub mod category;
pub mod command;
pub mod compatibility;
pub mod error;
pub mod error_types;
pub mod event;
pub mod extension;
pub mod fingerprint;
pub mod id;
pub mod metadata;
pub mod registry;
pub mod response;
pub mod sequence;
pub mod timestamp;
pub mod validate;
pub mod value;
pub mod version;

pub use ack::{AcknowledgementEnvelope, AcknowledgementStatus};
pub use batch::EventBatch;
pub use canonical::CanonicalMessage;
pub use category::MessageCategory;
pub use command::{CommandEnvelope, CommandKind};
pub use compatibility::{CapabilitySet, CompatibilityDecision, CompatibilityOffer};
pub use error::ProtocolError;
pub use error_types::{
    ErrorCategory, ErrorSeverity, ProtocolErrorCode, RetryDirective, SafeDetails,
};
pub use event::{EventEnvelope, EventKind, EventSource};
pub use extension::{ExtensionMap, ExtensionNamespace, ProtocolExtension};
pub use fingerprint::ContentFingerprint;
pub use id::{
    AcknowledgementId, BatchId, CausationId, CommandId, CorrelationId, DeviceSessionId, EventId,
    GameId, IdempotencyKey, MatchId, MessageId, ParticipantId, PlayerId, RequestId, SessionId,
    SquadId, TournamentId,
};
pub use metadata::{EnvelopeMetadata, TraceContext};
pub use registry::MessageRegistry;
pub use response::{ResponseEnvelope, ResponseOutcome};
pub use sequence::{SequenceNumber, SequenceScope};
pub use timestamp::ProtocolTimestamp;
pub use value::ProtocolValue;
pub use version::ProtocolVersion;

pub const CURRENT_PROTOCOL_VERSION: &str = "1.0";
pub const MAX_ENVELOPE_SIZE: usize = 65536;
pub const MAX_EXTENSIONS: usize = 16;

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_protocol_version_reexport() {
        let v = ProtocolVersion::new(1, 0);
        assert_eq!(v.to_string(), "1.0");
    }

    #[test]
    fn test_message_category_reexport() {
        let cat = MessageCategory::Command;
        assert_eq!(cat.to_string(), "command");
    }

    #[test]
    fn test_message_id_reexport() {
        let id = MessageId::new("test-123").unwrap();
        assert_eq!(id.as_str(), "test-123");
    }

    #[test]
    fn test_timestamp_reexport() {
        let ts = ProtocolTimestamp::now();
        assert!(ts.as_millis() > 0);
    }

    #[test]
    fn test_content_fingerprint() {
        let fp = ContentFingerprint::from_bytes(b"test");
        assert_eq!(fp.to_hex().len(), 64);
    }

    #[test]
    fn test_canonical_message() {
        let msg = CanonicalMessage::new(
            "1.0",
            "command",
            "sdk.initialize",
            "msg-1",
            1700000000000,
            json!({"version": "1.0"}),
        );
        let bytes = msg.to_canonical_bytes().unwrap();
        assert!(!bytes.is_empty());
    }

    #[test]
    fn test_protocol_error() {
        let err = ProtocolError::new(
            ProtocolErrorCode::UnsupportedProtocolVersion,
            "Version mismatch".to_string(),
        );
        assert!(err.to_string().contains("Version mismatch"));
    }

    #[test]
    fn test_command_envelope() {
        let cmd = CommandEnvelope::new(
            MessageId::new("cmd-1").unwrap(),
            CommandKind::SdkInitializeRequested,
            json!({"version": "1.0"}),
        );
        assert_eq!(cmd.command, json!({"version": "1.0"}));
    }

    #[test]
    fn test_event_envelope() {
        let event = EventEnvelope::new(
            MessageId::new("evt-1").unwrap(),
            EventKind::SdkInitialized,
            EventSource::SdkCore,
            json!({"game_id": "game-1"}),
        );
        assert_eq!(event.event, json!({"game_id": "game-1"}));
    }

    #[test]
    fn test_response_envelope() {
        let resp = ResponseEnvelope::<()>::accepted(
            MessageId::new("resp-1").unwrap(),
            MessageId::new("cmd-1").unwrap(),
            (),
        );
        assert!(matches!(resp.outcome, ResponseOutcome::Accepted { .. }));
    }

    #[test]
    fn test_ack_envelope() {
        let ack = AcknowledgementEnvelope::new(
            MessageId::new("ack-1").unwrap(),
            MessageId::new("msg-1").unwrap(),
            AcknowledgementStatus::Received,
        );
        assert_eq!(ack.metadata.status, AcknowledgementStatus::Received);
    }

    #[test]
    fn test_event_batch() {
        let mut batch = EventBatch::new(BatchId::new("batch-1").unwrap(), 10);
        batch.push(json!({"event": "test"})).unwrap();
        assert_eq!(batch.count, 1);
    }

    #[test]
    fn test_extension_map() {
        let mut map = ExtensionMap::new();
        let ns = ExtensionNamespace::new("myext").unwrap();
        let ext = ProtocolExtension {
            namespace: ns,
            version: 1,
            required: false,
            value: ProtocolValue::Null,
        };
        assert!(map.push(ext).is_ok());
    }

    #[test]
    fn test_sequence_number() {
        let seq = SequenceNumber::new(42, SequenceScope::Session).unwrap();
        assert_eq!(seq.value(), 42);
    }

    #[test]
    fn test_protocol_value() {
        let val = ProtocolValue::String("test".to_string());
        assert!(matches!(val, ProtocolValue::String(ref s) if s == "test"));
    }

    #[test]
    fn test_registry() {
        let registry = registry::build_default_registry();
        assert!(registry.is_registered("sdk.initialize"));
        assert!(registry.is_registered("game.created"));
    }

    #[test]
    fn test_compatibility() {
        let cap = CapabilitySet::with_protocol_version("1.0");
        assert!(cap.protocol_versions.contains(&"1.0".to_string()));
    }

    #[test]
    fn test_current_protocol_version() {
        assert_eq!(CURRENT_PROTOCOL_VERSION, "1.0");
    }

    #[test]
    fn test_max_envelope_size() {
        assert_eq!(MAX_ENVELOPE_SIZE, 65536);
    }

    #[test]
    fn test_max_extensions() {
        assert_eq!(MAX_EXTENSIONS, 16);
    }
}
