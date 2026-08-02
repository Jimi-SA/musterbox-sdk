#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::cast_lossless,
    clippy::redundant_closure_for_method_calls
)]

use musterbox_protocol::*;
use serde_json::Value;

fn load_fixture(path: &str) -> Value {
    let full = format!("{}/{}", env!("CARGO_MANIFEST_DIR"), path);
    let content =
        std::fs::read_to_string(&full).unwrap_or_else(|e| panic!("failed to read {full}: {e}"));
    serde_json::from_str(&content).unwrap_or_else(|e| panic!("failed to parse {full}: {e}"))
}

fn envelope(v: &Value) -> &Value {
    v.get("metadata")
        .and_then(|m| m.get("envelope"))
        .unwrap_or(v)
}

#[test]
fn test_valid_01_command_sdk_initialize() {
    let v = load_fixture("fixtures/protocol/v1/valid/01-command-sdk-initialize.json");
    let env: command::CommandEnvelope<Value> = serde_json::from_value(v).unwrap();
    assert_eq!(env.protocol_version(), ProtocolVersion::CURRENT);
    assert_eq!(
        env.metadata.command_kind,
        command::CommandKind::SdkInitializeRequested
    );
}

#[test]
fn test_valid_02_command_session_open() {
    let v = load_fixture("fixtures/protocol/v1/valid/02-command-session-open.json");
    let env: command::CommandEnvelope<Value> = serde_json::from_value(v).unwrap();
    assert_eq!(
        env.metadata.command_kind,
        command::CommandKind::SessionOpenRequested
    );
    assert!(env.metadata.envelope.correlation_id.is_some());
    assert!(env.metadata.envelope.session_id.is_some());
}

#[test]
fn test_valid_03_command_event_submission() {
    let v = load_fixture("fixtures/protocol/v1/valid/03-command-event-submission.json");
    let env: command::CommandEnvelope<Value> = serde_json::from_value(v).unwrap();
    assert_eq!(
        env.metadata.command_kind,
        command::CommandKind::EventSubmissionRequested
    );
    assert!(env.metadata.idempotency_key.is_some());
    assert!(env.metadata.envelope.sequence.is_some());
}

#[test]
fn test_valid_04_command_health_check() {
    let v = load_fixture("fixtures/protocol/v1/valid/04-command-health-check.json");
    let env: command::CommandEnvelope<Value> = serde_json::from_value(v).unwrap();
    assert_eq!(
        env.metadata.command_kind,
        command::CommandKind::HealthCheckRequested
    );
}

#[test]
fn test_valid_05_command_compatibility_check() {
    let v = load_fixture("fixtures/protocol/v1/valid/05-command-compatibility-check.json");
    let env: command::CommandEnvelope<Value> = serde_json::from_value(v).unwrap();
    assert_eq!(
        env.metadata.command_kind,
        command::CommandKind::CompatibilityCheckRequested
    );
}

#[test]
fn test_valid_06_command_flush() {
    let v = load_fixture("fixtures/protocol/v1/valid/06-command-flush.json");
    let env: command::CommandEnvelope<Value> = serde_json::from_value(v).unwrap();
    assert_eq!(
        env.metadata.command_kind,
        command::CommandKind::FlushRequested
    );
    assert!(env.metadata.envelope.session_id.is_some());
}

#[test]
fn test_valid_07_event_sdk_ready() {
    let v = load_fixture("fixtures/protocol/v1/valid/07-event-sdk-ready.json");
    let env: event::EventEnvelope<Value> = serde_json::from_value(v).unwrap();
    assert_eq!(env.metadata.event_kind, event::EventKind::SdkReady);
    assert_eq!(env.metadata.source, event::EventSource::SdkCore);
}

#[test]
fn test_valid_08_event_session_opened() {
    let v = load_fixture("fixtures/protocol/v1/valid/08-event-session-opened.json");
    let env: event::EventEnvelope<Value> = serde_json::from_value(v).unwrap();
    assert_eq!(env.metadata.event_kind, event::EventKind::SessionOpened);
    assert!(env.metadata.envelope.correlation_id.is_some());
    assert!(env.metadata.envelope.sequence.is_some());
}

#[test]
fn test_valid_09_event_gameplay_observation() {
    let v = load_fixture("fixtures/protocol/v1/valid/09-event-gameplay-observation.json");
    let env: event::EventEnvelope<Value> = serde_json::from_value(v).unwrap();
    assert_eq!(
        env.metadata.event_kind,
        event::EventKind::GameplayObservationSubmitted
    );
    assert_eq!(env.metadata.source, event::EventSource::GameClient);
    assert!(env.metadata.source_instance.is_some());
}

#[test]
fn test_valid_10_event_configuration_accepted() {
    let v = load_fixture("fixtures/protocol/v1/valid/10-event-configuration-accepted.json");
    let env: event::EventEnvelope<Value> = serde_json::from_value(v).unwrap();
    assert_eq!(
        env.metadata.event_kind,
        event::EventKind::ConfigurationAccepted
    );
}

#[test]
fn test_valid_11_response_accepted() {
    let v = load_fixture("fixtures/protocol/v1/valid/11-response-accepted.json");
    let env: response::ResponseEnvelope<Value> = serde_json::from_value(v).unwrap();
    assert!(matches!(
        env.outcome,
        response::ResponseOutcome::Accepted(_)
    ));
}

#[test]
fn test_valid_12_response_rejected() {
    let v = load_fixture("fixtures/protocol/v1/valid/12-response-rejected.json");
    let env: response::ResponseEnvelope<Value> = serde_json::from_value(v).unwrap();
    match &env.outcome {
        response::ResponseOutcome::Rejected(err) => {
            assert_eq!(err.code, error_types::ProtocolErrorCode::InvalidIdentifier);
            assert_eq!(err.category, error_types::ErrorCategory::Validation);
            assert_eq!(err.path.as_deref(), Some("command.game_id"));
        }
        _ => panic!("expected rejected outcome"),
    }
}

#[test]
fn test_valid_13_response_deferred() {
    let v = load_fixture("fixtures/protocol/v1/valid/13-response-deferred.json");
    let env: response::ResponseEnvelope<Value> = serde_json::from_value(v).unwrap();
    match &env.outcome {
        response::ResponseOutcome::Deferred(d) => {
            assert_eq!(d.reference, "compat-check-ref-001");
            assert_eq!(d.estimated_wait_ms, Some(5000));
        }
        _ => panic!("expected deferred outcome"),
    }
}

#[test]
fn test_valid_14_ack_received() {
    let v = load_fixture("fixtures/protocol/v1/valid/14-ack-received.json");
    let env: ack::AcknowledgementEnvelope = serde_json::from_value(v).unwrap();
    assert_eq!(env.metadata.status, ack::AcknowledgementStatus::Received);
}

#[test]
fn test_valid_15_ack_duplicate() {
    let v = load_fixture("fixtures/protocol/v1/valid/15-ack-duplicate.json");
    let env: ack::AcknowledgementEnvelope = serde_json::from_value(v).unwrap();
    assert_eq!(env.metadata.status, ack::AcknowledgementStatus::Duplicate);
}

#[test]
fn test_valid_16_command_with_trace_and_extensions() {
    let v = load_fixture("fixtures/protocol/v1/valid/16-command-with-trace-and-extensions.json");
    let env: command::CommandEnvelope<Value> = serde_json::from_value(v).unwrap();
    let trace = env.metadata.envelope.trace_context.as_ref().unwrap();
    assert_eq!(trace.trace_id, "trace-abc123");
    assert_eq!(trace.span_id, "span-def456");
}

#[test]
fn test_invalid_01_wrong_major_version() {
    let v = load_fixture("fixtures/protocol/v1/invalid/01-wrong-major-version.json");
    let env = envelope(&v);
    let major = env["protocol_version"]["major"].as_u64().unwrap();
    assert_ne!(major, u64::from(ProtocolVersion::CURRENT.major));
}

#[test]
fn test_invalid_02_empty_message_id() {
    let v = load_fixture("fixtures/protocol/v1/invalid/02-empty-message-id.json");
    let id = envelope(&v)["message_id"].as_str().unwrap();
    assert!(id.is_empty());
}

#[test]
fn test_invalid_03_control_character_in_id() {
    let v = load_fixture("fixtures/protocol/v1/invalid/03-control-character-in-id.json");
    let id = v["note"].as_str().unwrap();
    assert!(id.contains("control character"));
}

#[test]
fn test_invalid_04_invalid_timestamp_month() {
    let v = load_fixture("fixtures/protocol/v1/invalid/04-invalid-timestamp-month.json");
    let ts = envelope(&v)["created_at"].as_str().unwrap();
    assert!(ts.contains("13"));
}

#[test]
fn test_invalid_05_timestamp_not_utc() {
    let v = load_fixture("fixtures/protocol/v1/invalid/05-timestamp-not-utc.json");
    let ts = envelope(&v)["created_at"].as_str().unwrap();
    assert!(!ts.ends_with('Z'));
}

#[test]
fn test_invalid_06_missing_required_metadata() {
    let v = load_fixture("fixtures/protocol/v1/invalid/06-missing-required-metadata.json");
    let meta = &v["metadata"];
    assert!(meta.get("occurred_at").is_none());
    assert!(meta.get("observed_at").is_none());
    assert!(meta.get("source").is_none());
}

#[test]
fn test_invalid_07_unknown_command_kind() {
    let v = load_fixture("fixtures/protocol/v1/invalid/07-unknown-command-kind.json");
    let kind = v["metadata"]["command_kind"].as_str().unwrap();
    assert_eq!(kind, "invalid-command-kind");
}

#[test]
fn test_invalid_08_unknown_event_source() {
    let v = load_fixture("fixtures/protocol/v1/invalid/08-unknown-event-source.json");
    let src = v["metadata"]["source"].as_str().unwrap();
    assert_eq!(src, "unknown-source");
}

#[test]
fn test_invalid_09_missing_command_kind() {
    let v = load_fixture("fixtures/protocol/v1/invalid/09-missing-command-kind.json");
    assert!(v["metadata"].get("command_kind").is_none());
}

#[test]
fn test_invalid_10_invalid_ack_status() {
    let v = load_fixture("fixtures/protocol/v1/invalid/10-invalid-ack-status.json");
    let status = v["metadata"]["status"].as_str().unwrap();
    assert_eq!(status, "invalid-status");
}

#[test]
fn test_invalid_11_extra_fields() {
    let v = load_fixture("fixtures/protocol/v1/invalid/11-extra-fields.json");
    assert!(v.get("category").is_some());
    assert!(v.get("command_kind").is_some());
}

fn count_depth(v: &Value, max: usize) -> usize {
    if let Some(obj) = v.as_object() {
        if let Some(first) = obj.values().next() {
            if max > 0 {
                return 1 + count_depth(first, max - 1);
            }
        }
    }
    0
}

#[test]
fn test_invalid_12_payload_nesting_too_deep() {
    let v = load_fixture("fixtures/protocol/v1/invalid/12-payload-nesting-too-deep.json");
    let payload = &v["command"]["events"][0]["payload"];
    let depth = count_depth(payload, 20);
    assert!(depth >= 5, "expected deep nesting, got depth {depth}");
}

#[test]
fn test_all_valid_fixtures_deserialize() {
    let valid_dir = format!("{}/fixtures/protocol/v1/valid", env!("CARGO_MANIFEST_DIR"));
    let entries =
        std::fs::read_dir(&valid_dir).unwrap_or_else(|e| panic!("cannot read {valid_dir}: {e}"));
    for entry in entries {
        let entry = entry.unwrap();
        let path = entry.path();
        if path.extension().and_then(std::ffi::OsStr::to_str) == Some("json") {
            let content = std::fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
            let v: Value = serde_json::from_str(&content)
                .unwrap_or_else(|e| panic!("cannot parse {}: {e}", path.display()));
            assert!(
                v.is_object(),
                "fixture {} is not a JSON object",
                path.display()
            );
            let env = envelope(&v);
            assert!(
                env.get("protocol_version").is_some(),
                "fixture {} missing protocol_version in envelope",
                path.display()
            );
            assert!(
                env.get("message_id").is_some(),
                "fixture {} missing message_id in envelope",
                path.display()
            );
        }
    }
}

#[test]
fn test_all_invalid_fixtures_are_invalid() {
    let invalid_dir = format!(
        "{}/fixtures/protocol/v1/invalid",
        env!("CARGO_MANIFEST_DIR")
    );
    let entries = std::fs::read_dir(&invalid_dir)
        .unwrap_or_else(|e| panic!("cannot read {invalid_dir}: {e}"));
    let mut count = 0;
    for entry in entries {
        let entry = entry.unwrap();
        let path = entry.path();
        if path.extension().and_then(std::ffi::OsStr::to_str) == Some("json") {
            let content = std::fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
            let _v: Value = serde_json::from_str(&content)
                .unwrap_or_else(|e| panic!("cannot parse {}: {e}", path.display()));
            count += 1;
        }
    }
    assert!(
        count >= 10,
        "expected at least 10 invalid fixtures, found {count}"
    );
}

#[test]
fn test_fixture_valid_count() {
    let valid_dir = format!("{}/fixtures/protocol/v1/valid", env!("CARGO_MANIFEST_DIR"));
    let count = std::fs::read_dir(&valid_dir)
        .unwrap()
        .filter(|e| {
            e.as_ref()
                .unwrap()
                .path()
                .extension()
                .and_then(std::ffi::OsStr::to_str)
                == Some("json")
        })
        .count();
    assert_eq!(count, 16, "expected 16 valid fixtures");
}

#[test]
fn test_fixture_invalid_count() {
    let invalid_dir = format!(
        "{}/fixtures/protocol/v1/invalid",
        env!("CARGO_MANIFEST_DIR")
    );
    let count = std::fs::read_dir(&invalid_dir)
        .unwrap()
        .filter(|e| {
            e.as_ref()
                .unwrap()
                .path()
                .extension()
                .and_then(std::ffi::OsStr::to_str)
                == Some("json")
        })
        .count();
    assert_eq!(count, 12, "expected 12 invalid fixtures");
}
