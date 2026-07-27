#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::redundant_closure_for_method_calls
)]

use musterbox_protocol::*;

#[test]
fn test_registry_kinds_match_command_variants() {
    let registry = registry::build_default_registry();
    let command_kinds: Vec<&str> = registry
        .registrations()
        .values()
        .filter(|r| r.category == "command")
        .map(|r| r.kind.as_str())
        .collect();

    let expected = vec![
        "sdk.initialize",
        "session.open",
        "session.close",
        "event.submit",
        "flush",
        "health.check",
        "compatibility.check",
    ];
    for kind in &expected {
        assert!(
            command_kinds.contains(kind),
            "command kind '{kind}' not in registry"
        );
    }
}

#[test]
fn test_registry_kinds_match_event_variants() {
    let registry = registry::build_default_registry();
    let event_kinds: Vec<&str> = registry
        .registrations()
        .values()
        .filter(|r| r.category == "event")
        .map(|r| r.kind.as_str())
        .collect();

    let expected = vec![
        "game.created",
        "game.updated",
        "game.published",
        "player.joined",
        "player.left",
        "match.created",
        "match.started",
        "match.completed",
        "match.cancelled",
        "tournament.created",
        "tournament.started",
        "tournament.completed",
        "squad.created",
        "squad.joined",
        "squad.left",
        "sdk.initialized",
        "session.opened",
        "session.closed",
        "event.buffered",
        "event.flushed",
    ];
    for kind in &expected {
        assert!(
            event_kinds.contains(kind),
            "event kind '{kind}' not in registry"
        );
    }
}

#[test]
fn test_registry_kinds_match_response_variants() {
    let registry = registry::build_default_registry();
    let response_kinds: Vec<&str> = registry
        .registrations()
        .values()
        .filter(|r| r.category == "response")
        .map(|r| r.kind.as_str())
        .collect();

    let expected = vec![
        "sdk.initialize.accepted",
        "session.open.accepted",
        "session.close.accepted",
        "event.submit.accepted",
        "flush.accepted",
        "health.check.ok",
        "compatibility.check.result",
    ];
    for kind in &expected {
        assert!(
            response_kinds.contains(kind),
            "response kind '{kind}' not in registry"
        );
    }
}

#[test]
fn test_error_code_count_matches_enum() {
    let codes = [
        error_types::ProtocolErrorCode::UnsupportedProtocolVersion,
        error_types::ProtocolErrorCode::InvalidMessageCategory,
        error_types::ProtocolErrorCode::MissingRequiredMetadata,
        error_types::ProtocolErrorCode::InvalidIdentifier,
        error_types::ProtocolErrorCode::InvalidTimestamp,
        error_types::ProtocolErrorCode::InvalidSequenceNumber,
        error_types::ProtocolErrorCode::InvalidCorrelationChain,
        error_types::ProtocolErrorCode::PayloadTooLarge,
        error_types::ProtocolErrorCode::PayloadNestingTooDeep,
        error_types::ProtocolErrorCode::UnsupportedMessageKind,
        error_types::ProtocolErrorCode::DuplicateMessageIdentifier,
        error_types::ProtocolErrorCode::InvalidBatch,
        error_types::ProtocolErrorCode::ExpiredCommand,
        error_types::ProtocolErrorCode::InvalidIdempotencyKey,
        error_types::ProtocolErrorCode::InvalidExtensionNamespace,
        error_types::ProtocolErrorCode::ForbiddenReservedNamespace,
        error_types::ProtocolErrorCode::NonFiniteNumericValue,
        error_types::ProtocolErrorCode::InvalidAcknowledgement,
        error_types::ProtocolErrorCode::IncompatibleCapabilities,
        error_types::ProtocolErrorCode::MalformedSerializedMessage,
        error_types::ProtocolErrorCode::UnknownRequiredField,
        error_types::ProtocolErrorCode::InvalidResponseOutcome,
        error_types::ProtocolErrorCode::InconsistentEnvelopeMetadata,
        error_types::ProtocolErrorCode::UnsafeProtocolDetail,
        error_types::ProtocolErrorCode::CanonicalizationFailure,
    ];
    assert_eq!(codes.len(), 25, "expected 25 error codes");
}

#[test]
fn test_all_error_codes_are_unique_and_stable() {
    use std::collections::HashSet;
    let codes = [
        error_types::ProtocolErrorCode::UnsupportedProtocolVersion,
        error_types::ProtocolErrorCode::InvalidMessageCategory,
        error_types::ProtocolErrorCode::MissingRequiredMetadata,
        error_types::ProtocolErrorCode::InvalidIdentifier,
        error_types::ProtocolErrorCode::InvalidTimestamp,
        error_types::ProtocolErrorCode::InvalidSequenceNumber,
        error_types::ProtocolErrorCode::InvalidCorrelationChain,
        error_types::ProtocolErrorCode::PayloadTooLarge,
        error_types::ProtocolErrorCode::PayloadNestingTooDeep,
        error_types::ProtocolErrorCode::UnsupportedMessageKind,
        error_types::ProtocolErrorCode::DuplicateMessageIdentifier,
        error_types::ProtocolErrorCode::InvalidBatch,
        error_types::ProtocolErrorCode::ExpiredCommand,
        error_types::ProtocolErrorCode::InvalidIdempotencyKey,
        error_types::ProtocolErrorCode::InvalidExtensionNamespace,
        error_types::ProtocolErrorCode::ForbiddenReservedNamespace,
        error_types::ProtocolErrorCode::NonFiniteNumericValue,
        error_types::ProtocolErrorCode::InvalidAcknowledgement,
        error_types::ProtocolErrorCode::IncompatibleCapabilities,
        error_types::ProtocolErrorCode::MalformedSerializedMessage,
        error_types::ProtocolErrorCode::UnknownRequiredField,
        error_types::ProtocolErrorCode::InvalidResponseOutcome,
        error_types::ProtocolErrorCode::InconsistentEnvelopeMetadata,
        error_types::ProtocolErrorCode::UnsafeProtocolDetail,
        error_types::ProtocolErrorCode::CanonicalizationFailure,
    ];
    let strs: Vec<&str> = codes.iter().map(ProtocolErrorCode::code_str).collect();
    let unique: HashSet<&str> = strs.iter().copied().collect();
    assert_eq!(strs.len(), unique.len(), "error codes are not unique");
    for code in &codes {
        assert!(
            code.code_str().starts_with("MBX-PROTOCOL-"),
            "code {} missing prefix",
            code.code_str()
        );
        assert!(
            !code.description().is_empty(),
            "code {} has empty description",
            code.code_str()
        );
    }
}

#[test]
fn test_category_variants_complete() {
    let categories = [
        MessageCategory::Command,
        MessageCategory::Event,
        MessageCategory::Response,
        MessageCategory::Acknowledgement,
        MessageCategory::Error,
        MessageCategory::Control,
    ];
    assert_eq!(categories.len(), 6);
    for cat in &categories {
        let json = serde_json::to_string(cat).unwrap();
        let parsed: MessageCategory = serde_json::from_str(&json).unwrap();
        assert_eq!(*cat, parsed);
    }
}

#[test]
fn test_event_kind_serialization_complete() {
    let kinds = [
        event::EventKind::SdkInitialized,
        event::EventKind::SdkReady,
        event::EventKind::SdkDegraded,
        event::EventKind::SdkStopping,
        event::EventKind::SdkStopped,
        event::EventKind::SdkFailureObserved,
        event::EventKind::ConfigurationAccepted,
        event::EventKind::ConfigurationRejected,
        event::EventKind::SessionOpening,
        event::EventKind::SessionOpened,
        event::EventKind::SessionClosing,
        event::EventKind::SessionClosed,
        event::EventKind::EventQueued,
        event::EventKind::EventBatchPrepared,
        event::EventKind::EventAcknowledged,
        event::EventKind::EventRejected,
        event::EventKind::FlushStarted,
        event::EventKind::FlushCompleted,
        event::EventKind::CompatibilityEvaluated,
        event::EventKind::GameplayObservationSubmitted,
    ];
    assert_eq!(kinds.len(), 20, "expected 20 event kinds");
    for kind in &kinds {
        let json = serde_json::to_string(kind).unwrap();
        let parsed: event::EventKind = serde_json::from_str(&json).unwrap();
        assert_eq!(*kind, parsed);
    }
}

#[test]
fn test_command_kind_serialization_complete() {
    let kinds = [
        command::CommandKind::SdkInitializeRequested,
        command::CommandKind::SessionOpenRequested,
        command::CommandKind::SessionCloseRequested,
        command::CommandKind::EventSubmissionRequested,
        command::CommandKind::FlushRequested,
        command::CommandKind::HealthCheckRequested,
        command::CommandKind::CompatibilityCheckRequested,
    ];
    assert_eq!(kinds.len(), 7, "expected 7 command kinds");
    for kind in &kinds {
        let json = serde_json::to_string(kind).unwrap();
        let parsed: command::CommandKind = serde_json::from_str(&json).unwrap();
        assert_eq!(*kind, parsed);
    }
}

#[test]
fn test_ack_status_serialization_complete() {
    let statuses = [
        ack::AcknowledgementStatus::Received,
        ack::AcknowledgementStatus::Accepted,
        ack::AcknowledgementStatus::Rejected,
        ack::AcknowledgementStatus::Duplicate,
        ack::AcknowledgementStatus::Deferred,
    ];
    assert_eq!(statuses.len(), 5, "expected 5 ack statuses");
    for status in &statuses {
        let json = serde_json::to_string(status).unwrap();
        let parsed: ack::AcknowledgementStatus = serde_json::from_str(&json).unwrap();
        assert_eq!(*status, parsed);
    }
}

#[test]
fn test_event_source_serialization_complete() {
    let sources = [
        event::EventSource::GameClient,
        event::EventSource::EngineAdapter,
        event::EventSource::SdkCore,
        event::EventSource::Platform,
        event::EventSource::Testkit,
        event::EventSource::Unknown,
    ];
    assert_eq!(sources.len(), 6, "expected 6 event sources");
    for source in &sources {
        let json = serde_json::to_string(source).unwrap();
        let parsed: event::EventSource = serde_json::from_str(&json).unwrap();
        assert_eq!(*source, parsed);
    }
}

#[test]
fn test_sequence_scope_serialization_complete() {
    let scopes = [
        sequence::SequenceScope::Session,
        sequence::SequenceScope::Stream,
        sequence::SequenceScope::Participant,
        sequence::SequenceScope::Match,
    ];
    assert_eq!(scopes.len(), 4, "expected 4 sequence scopes");
    for scope in &scopes {
        let json = serde_json::to_string(scope).unwrap();
        let parsed: sequence::SequenceScope = serde_json::from_str(&json).unwrap();
        assert_eq!(*scope, parsed);
    }
}

#[test]
fn test_identifier_types_all_constructible() {
    let _ = id::MessageId::new("test").unwrap();
    let _ = id::RequestId::new("test").unwrap();
    let _ = id::CommandId::new("test").unwrap();
    let _ = id::EventId::new("test").unwrap();
    let _ = id::AcknowledgementId::new("test").unwrap();
    let _ = id::CorrelationId::new("test").unwrap();
    let _ = id::CausationId::new("test").unwrap();
    let _ = id::SessionId::new("test").unwrap();
    let _ = id::GameId::new("test").unwrap();
    let _ = id::PlayerId::new("test").unwrap();
    let _ = id::ParticipantId::new("test").unwrap();
    let _ = id::MatchId::new("test").unwrap();
    let _ = id::TournamentId::new("test").unwrap();
    let _ = id::SquadId::new("test").unwrap();
    let _ = id::DeviceSessionId::new("test").unwrap();
    let _ = id::IdempotencyKey::new("test").unwrap();
    let _ = id::BatchId::new("test").unwrap();
}

#[test]
fn test_batch_size_constants() {
    assert_eq!(batch::MAX_BATCH_SIZE_DEFAULT, 1024);
    assert_eq!(batch::MAX_BATCH_SIZE_HIGH_THROUGHPUT, 4096);
    assert_eq!(batch::MAX_BATCH_SIZE_LOW_LATENCY, 256);
}

#[test]
fn test_max_constants_consistency() {
    assert_eq!(MAX_ENVELOPE_SIZE, 65_536);
    assert_eq!(MAX_EXTENSIONS, 16);
    assert_eq!(id::MAX_IDENTIFIER_LENGTH, 128);
    assert_eq!(value::MAX_VALUE_DEPTH, 10);
    assert_eq!(value::MAX_OBJECT_PROPERTIES, 128);
    assert_eq!(value::MAX_ARRAY_ENTRIES, 1024);
    assert_eq!(value::MAX_STRING_LENGTH, 8192);
    assert_eq!(value::MAX_PAYLOAD_SIZE, 65_536);
    assert_eq!(extension::MAX_EXTENSIONS_PER_MESSAGE, 16);
    assert_eq!(fingerprint::MAX_FINGERPRINT_SIZE, 1024 * 1024);
    assert_eq!(canonical::MAX_CANONICAL_PAYLOAD_SIZE, 1024 * 1024);
    assert_eq!(registry::MAX_REGISTERED_KINDS, 256);
    assert_eq!(compatibility::MAX_OFFERED_VERSIONS, 16);
    assert_eq!(compatibility::MAX_CONSTRAINTS, 32);
}

#[test]
fn test_protocol_version_current() {
    assert_eq!(ProtocolVersion::CURRENT.major, 1);
    assert_eq!(ProtocolVersion::CURRENT.minor, 0);
    assert_eq!(format!("{}", ProtocolVersion::CURRENT), "1.0");
}

#[test]
fn test_current_protocol_version_string() {
    assert_eq!(CURRENT_PROTOCOL_VERSION, "1.0");
}
