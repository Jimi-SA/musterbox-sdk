//! Edge-case verification — musterbox-protocol (30 tests).

use musterbox_protocol::command::SdkInitializeCommand;
use musterbox_protocol::event::{EventNamespace, GameplayObservation};
use musterbox_protocol::validate::{
    validate_message_id, validate_payload_size, validate_timestamp, validate_value,
};
use musterbox_protocol::{
    AcknowledgementEnvelope, AcknowledgementStatus, CanonicalMessage, CapabilitySet,
    CommandEnvelope, CommandKind, CompatibilityDecision, CompatibilityOffer, ContentFingerprint,
    EventBatch, EventEnvelope, EventKind, EventSource, ExtensionMap, ExtensionNamespace,
    GameId, MessageCategory, MessageId, ProtocolError, ProtocolErrorCode, ProtocolTimestamp,
    ProtocolValue, ProtocolVersion, ResponseEnvelope, ResponseOutcome, RetryDirective,
    SafeDetails, SequenceNumber, SequenceScope,
};

fn msg(s: &str) -> MessageId {
    MessageId::new(s).expect("valid id")
}

#[test]
fn id_new_accepts_valid() {
    assert!(MessageId::new("m1").is_ok());
    assert!(GameId::new("g").is_ok());
}

#[test]
fn id_new_rejects_empty() {
    assert!(MessageId::new("").is_err());
}

#[test]
fn id_new_rejects_over_128() {
    assert!(MessageId::new("x".repeat(129)).is_err());
}

#[test]
fn id_new_rejects_control_chars() {
    assert!(MessageId::new("a\u{0}b").is_err());
    assert!(MessageId::new("a\nb").is_err());
}

#[test]
fn id_serde_roundtrip() {
    let id = msg("roundtrip-1");
    let j = serde_json::to_string(&id).unwrap();
    let back: MessageId = serde_json::from_str(&j).unwrap();
    assert_eq!(back.as_str(), "roundtrip-1");
}

#[test]
fn id_len_and_as_str() {
    let id = msg("abc");
    assert_eq!(id.len(), 3);
    assert!(!id.is_empty());
    assert_eq!(id.as_str(), "abc");
}

#[test]
fn timestamp_ordering() {
    let a = ProtocolTimestamp::from_millis(1000);
    let b = ProtocolTimestamp::from_millis(2000);
    assert!(a.is_before(b));
    assert!(b.is_after(a));
    assert_eq!(a.duration_millis(b), 1000);
}

#[test]
fn timestamp_serde_rfc3339_utc() {
    let ts = ProtocolTimestamp::from_millis(1_700_000_000_000);
    let j = serde_json::to_string(&ts).unwrap();
    assert!(j.ends_with("Z\""));
    let back: ProtocolTimestamp = serde_json::from_str(&j).unwrap();
    assert_eq!(back.as_millis(), 1_700_000_000_000);
}

#[test]
fn timestamp_now_is_recent() {
    let now = ProtocolTimestamp::now();
    assert!(now.as_millis() > 1_600_000_000_000);
}

#[test]
fn sequence_new_and_next() {
    let s = SequenceNumber::new(1, SequenceScope::Session).unwrap();
    assert_eq!(s.value(), 1);
    assert_eq!(s.scope(), SequenceScope::Session);
    let next = s.next().unwrap();
    assert_eq!(next.value(), 2);
}

#[test]
fn sequence_zero() {
    assert_eq!(SequenceNumber::zero(SequenceScope::Stream).value(), 0);
}

#[test]
fn sequence_rejects_max() {
    assert!(SequenceNumber::new(u64::MAX, SequenceScope::Session).is_err());
}

#[test]
fn sequence_range_requires_same_scope() {
    let a = SequenceNumber::new(1, SequenceScope::Session).unwrap();
    let b = SequenceNumber::new(2, SequenceScope::Stream).unwrap();
    assert!(musterbox_protocol::sequence::validate_sequence_range(a, b).is_err());
    let c = SequenceNumber::new(2, SequenceScope::Session).unwrap();
    assert!(musterbox_protocol::sequence::validate_sequence_range(a, c).is_ok());
}

#[test]
fn protocol_version_current() {
    assert_eq!(ProtocolVersion::CURRENT, ProtocolVersion::new(1, 0));
    assert_eq!(ProtocolVersion::CURRENT.to_string(), "1.0");
}

#[test]
fn protocol_version_compatibility() {
    let v1 = ProtocolVersion::new(1, 0);
    let v11 = ProtocolVersion::new(1, 1);
    let v2 = ProtocolVersion::new(2, 0);
    assert!(v1.is_compatible_with(v1));
    assert!(v11.is_compatible_with(v1));
    assert!(!v1.is_compatible_with(v11));
    assert!(!v2.is_compatible_with(v1));
}

#[test]
fn protocol_value_validate_ok() {
    let v = ProtocolValue::Object(vec![
        ("k".into(), ProtocolValue::Integer(1)),
        ("arr".into(), ProtocolValue::Array(vec![ProtocolValue::Boolean(true)])),
    ]);
    assert!(v.validate().is_ok());
    assert_eq!(v.depth(), 2);
}

#[test]
fn protocol_value_nesting_too_deep_fails() {
    let mut inner = ProtocolValue::Null;
    for _ in 0..12 {
        inner = ProtocolValue::Array(vec![inner]);
    }
    assert!(inner.validate().is_err());
}

#[test]
fn protocol_value_nonfinite_decimal_fails() {
    let v = ProtocolValue::Decimal(f64::NAN);
    assert!(v.validate().is_err());
}

#[test]
fn protocol_value_serde_unsigned_roundtrip() {
    let big = ProtocolValue::Unsigned(u64::MAX);
    let j = serde_json::to_string(&big).unwrap();
    assert_eq!(j, "18446744073709551615");
    let back: ProtocolValue = serde_json::from_str(&j).unwrap();
    assert_eq!(back, big);
}

#[test]
fn message_category_serde() {
    assert_eq!(
        serde_json::to_string(&MessageCategory::Acknowledgement).unwrap(),
        "\"acknowledgement\""
    );
}

#[test]
fn event_kind_kebab_display() {
    assert_eq!(EventKind::SdkDegraded.to_string(), "sdk-degraded");
}

#[test]
fn command_envelope_serde_roundtrip() {
    let cmd = CommandEnvelope::new(
        msg("c1"),
        CommandKind::SdkInitializeRequested,
        SdkInitializeCommand {
            game_id: GameId::new("g1").unwrap(),
            configuration_fingerprint: Some("sha256:abc".into()),
        },
    );
    let j = serde_json::to_string(&cmd).unwrap();
    let back: CommandEnvelope<SdkInitializeCommand> = serde_json::from_str(&j).unwrap();
    assert_eq!(back.message_id().as_str(), "c1");
    assert_eq!(back.command.game_id.as_str(), "g1");
}

#[test]
fn event_envelope_serde_roundtrip() {
    let ev = EventEnvelope::new(
        msg("e1"),
        EventKind::GameplayObservationSubmitted,
        EventSource::GameClient,
        GameplayObservation {
            namespace: EventNamespace::new(EventNamespace::GAMEPLAY).unwrap(),
            kind: "move".into(),
            participant_id: None,
            match_id: None,
            tournament_id: None,
            client_sequence: None,
            payload: ProtocolValue::Integer(7),
        },
    );
    let j = serde_json::to_string(&ev).unwrap();
    let back: EventEnvelope<GameplayObservation> = serde_json::from_str(&j).unwrap();
    assert_eq!(back.message_id().as_str(), "e1");
    assert_eq!(back.event.kind, "move");
}

#[test]
fn ack_envelope_statuses() {
    let ack = AcknowledgementEnvelope::new(
        msg("a1"),
        msg("orig"),
        AcknowledgementStatus::Accepted,
    );
    let j = serde_json::to_string(&ack).unwrap();
    let back: AcknowledgementEnvelope = serde_json::from_str(&j).unwrap();
    assert_eq!(back.metadata.status, AcknowledgementStatus::Accepted);
}

#[test]
fn response_envelope_outcomes() {
    let accepted = ResponseEnvelope::<serde_json::Value>::accepted(msg("r1"), msg("c1"), serde_json::json!({"ok": true}));
    assert!(matches!(accepted.outcome, ResponseOutcome::Accepted(_)));
    let rejected = ResponseEnvelope::<serde_json::Value>::rejected(
        msg("r2"),
        msg("c2"),
        ProtocolError::new(ProtocolErrorCode::InvalidIdentifier, "bad id"),
    );
    assert!(matches!(rejected.outcome, ResponseOutcome::Rejected(_)));
}

#[test]
fn protocol_error_builder_chain() {
    let e = ProtocolError::new(ProtocolErrorCode::PayloadTooLarge, "too big")
        .with_path("events")
        .with_detail("saw 70000 bytes");
    assert_eq!(e.path.as_deref(), Some("events"));
    assert_eq!(e.safe_details.entries().len(), 1);
    assert_eq!(e.code, ProtocolErrorCode::PayloadTooLarge);
}

#[test]
fn protocol_error_code_strs_are_unique() {
    use musterbox_protocol::ProtocolErrorCode::*;
    let codes = [
        UnsupportedProtocolVersion, InvalidMessageCategory, MissingRequiredMetadata,
        InvalidIdentifier, InvalidTimestamp, InvalidSequenceNumber, InvalidCorrelationChain,
        PayloadTooLarge, PayloadNestingTooDeep, UnsupportedMessageKind,
        DuplicateMessageIdentifier, InvalidBatch, ExpiredCommand, InvalidIdempotencyKey,
        InvalidExtensionNamespace, ForbiddenReservedNamespace, NonFiniteNumericValue,
        InvalidAcknowledgement, IncompatibleCapabilities, MalformedSerializedMessage,
        UnknownRequiredField, InvalidResponseOutcome, InconsistentEnvelopeMetadata,
        UnsafeProtocolDetail, CanonicalizationFailure,
    ];
    let strs: Vec<&str> = codes.iter().map(ProtocolErrorCode::code_str).collect();
    let set: std::collections::HashSet<&str> = strs.iter().copied().collect();
    assert_eq!(strs.len(), 25);
    assert_eq!(set.len(), 25);
}

#[test]
fn retry_directive_default_mapping() {
    use musterbox_protocol::ProtocolErrorCode::*;
    assert_eq!(
        InvalidAcknowledgement.default_retry(),
        RetryDirective::RetryWithNewSession
    );
    assert_eq!(
        IncompatibleCapabilities.default_retry(),
        RetryDirective::RetryAfterReconfiguration
    );
    assert_eq!(
        DuplicateMessageIdentifier.default_retry(),
        RetryDirective::DoNotRetry
    );
}

#[test]
fn safe_details_accumulates() {
    let mut d = SafeDetails::new();
    assert!(d.is_empty());
    d.push("a");
    d.push("b");
    assert_eq!(d.entries(), &["a".to_string(), "b".to_string()]);
}

#[test]
fn batch_push_and_drain() {
    use musterbox_protocol::BatchId;
    let mut b = EventBatch::new(BatchId::new("b1").unwrap(), 2);
    assert!(b.is_empty());
    assert!(b.push(1).is_ok());
    assert!(b.push(2).is_ok());
    assert!(b.is_full());
    assert!(b.push(3).is_err());
    assert_eq!(b.drain(), vec![1, 2]);
    assert!(b.is_empty());
}

#[test]
fn batch_group_namespacing() {
    use musterbox_protocol::batch::BatchGroup;
    let mut g = BatchGroup::new("gameplay");
    assert!(g.is_empty());
    g.add(1);
    g.add(2);
    assert_eq!(g.count, 2);
    assert_eq!(g.namespace, "gameplay");
}

#[test]
fn extension_namespace_classification() {
    let reserved = ExtensionNamespace::new("musterbox.sdk").unwrap();
    assert!(reserved.is_reserved());
    let custom = ExtensionNamespace::new("developer.telemetry").unwrap();
    assert!(custom.is_custom());
    assert!(!custom.is_reserved());
}

#[test]
fn extension_namespace_rejects_oversize() {
    assert!(ExtensionNamespace::new("x".repeat(129)).is_err());
}

#[test]
fn extension_map_caps_at_16() {
    let mut map = ExtensionMap::new();
    for i in 0..16 {
        map.push(musterbox_protocol::ProtocolExtension {
            namespace: ExtensionNamespace::new(format!("developer.ext{i}")).unwrap(),
            version: 1,
            required: false,
            value: ProtocolValue::Null,
        })
        .unwrap();
    }
    assert!(map.push(musterbox_protocol::ProtocolExtension {
        namespace: ExtensionNamespace::new("developer.ext17").unwrap(),
        version: 1,
        required: false,
        value: ProtocolValue::Null,
    })
    .is_err());
    assert_eq!(map.len(), 16);
}

#[test]
fn canonical_hash_is_stable_sha256() {
    let a = CanonicalMessage::new("1.0", "command", "sdk.initialize", "m1", 1_700_000_000_000, serde_json::json!({"x": 1}));
    let b = CanonicalMessage::new("1.0", "command", "sdk.initialize", "m1", 1_700_000_000_000, serde_json::json!({"x": 1}));
    let ha = a.canonical_hash().unwrap();
    let hb = b.canonical_hash().unwrap();
    assert_eq!(ha.len(), 64);
    assert_eq!(ha, hb);
}

#[test]
fn content_fingerprint_hex_roundtrip() {
    let fp = ContentFingerprint::from_bytes(b"hello");
    let hex = fp.to_hex();
    assert_eq!(hex.len(), 64);
    let back = ContentFingerprint::from_hex(&hex).unwrap();
    assert_eq!(back, fp);
}

#[test]
fn content_fingerprint_rejects_bad_hex() {
    assert!(ContentFingerprint::from_hex("zz").is_err());
    assert!(ContentFingerprint::from_hex("ab").is_err());
}

#[test]
fn capability_compatibility() {
    let a = CapabilitySet::with_protocol_version("1.0");
    let mut b = CapabilitySet::with_protocol_version("1.0");
    b.categories = vec!["event".into(), "command".into()];
    // A bare set does not satisfy another set that requires categories.
    assert!(!a.is_compatible_with(&b));
    // The richer set satisfies the bare set's (empty) requirements.
    assert!(b.is_compatible_with(&a));
    // A provider that supports all required categories is compatible.
    let mut provider = CapabilitySet::with_protocol_version("1.0");
    provider.categories = vec!["event".into(), "command".into()];
    assert!(provider.is_compatible_with(&b));
    // Version mismatch always fails.
    let c = CapabilitySet::with_protocol_version("2.0");
    assert!(!c.is_compatible_with(&b));
}

#[test]
fn compatibility_decision_incompatible() {
    let offer = CompatibilityOffer::new("1.0", CapabilitySet::empty());
    let mut other = CapabilitySet::empty();
    other.protocol_versions = vec!["9.0".into()];
    let _ = &offer;
    let d = CompatibilityDecision::Incompatible {
        reason: "no common version".into(),
        supported_versions: vec!["1.0".into()],
    };
    assert!(!d.is_compatible());
}

#[test]
fn registry_has_default_kinds() {
    let r = musterbox_protocol::registry::build_default_registry();
    assert!(r.is_registered("sdk.initialize"));
    assert!(r.is_registered("event.submit"));
    assert!(r.is_registered("health.check"));
    assert!(r.validate_kind("sdk.initialize").is_ok());
    assert!(r.validate_kind("not.a.kind").is_err());
}

#[test]
fn validate_timestamp_rejects_future() {
    let future = ProtocolTimestamp::from_millis(9_999_999_999_999);
    assert!(validate_timestamp(&future, "root").is_err());
    let ok = ProtocolTimestamp::from_millis(1_700_000_000_000);
    assert!(validate_timestamp(&ok, "root").is_ok());
}

#[test]
fn validate_message_id_rejects_bad() {
    let bad = MessageId::new_unchecked("a/b");
    assert!(validate_message_id(&bad, "root").is_err());
    let good = msg("fine-id");
    assert!(validate_message_id(&good, "root").is_ok());
}

#[test]
fn validate_value_rejects_oversize_string() {
    let v = ProtocolValue::String("x".repeat(8193));
    assert!(validate_value(&v, "root").is_err());
}

#[test]
fn payload_size_bound_check() {
    assert!(validate_payload_size(10, 100, "root").is_ok());
    assert!(validate_payload_size(101, 100, "root").is_err());
}

#[test]
fn event_namespace_constants() {
    assert_eq!(EventNamespace::SDK, "musterbox.sdk");
    assert_eq!(EventNamespace::GAMEPLAY, "musterbox.gameplay");
    assert_eq!(EventNamespace::CUSTOM, "developer.custom");
    assert!(EventNamespace::new("").is_err());
    assert!(EventNamespace::new("x".repeat(129)).is_err());
}
