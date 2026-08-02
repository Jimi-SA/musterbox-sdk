//! EVT-001..007 — event pipeline scenarios.

use musterbox_diagnostics::bundle::DiagnosticBundle;
use musterbox_sdk::TickBudget;
use musterbox_testkit::{FixtureGenerator, StorageTestHarness};

use crate::scenarios::{cert, fresh_sdk, sdk_with_queue_capacity, temp_dir};

/// EVT-001 — Events are accepted into the pipeline.
pub(crate) fn event_submission_acceptance() -> crate::runner::CertificationResult {
    cert(
        "EVT-001",
        "events",
        "Event submission accepted with stable id",
        || {
            let sdk = fresh_sdk();
            sdk.start().map_err(|e| format!("start failed: {e}"))?;
            let id = sdk
                .submit_event("cert.event", b"{\"k\":\"v\"}")
                .map_err(|e| format!("submit failed: {e}"))?;
            if id.0.is_empty() {
                return Err("submission returned an empty event id".into());
            }
            if sdk.status().queue_depth != 1 {
                return Err(format!(
                    "queue depth is {}, expected 1",
                    sdk.status().queue_depth
                ));
            }
            Ok(format!("event accepted with id {}", id.0))
        },
    )
}

/// EVT-002 — Queued events are delivered after a tick.
pub(crate) fn queued_event_delivery() -> crate::runner::CertificationResult {
    cert(
        "EVT-002",
        "events",
        "Queued events delivered on tick",
        || {
            let sdk = fresh_sdk();
            sdk.start().map_err(|e| format!("start failed: {e}"))?;
            let mut ids = Vec::new();
            for i in 0..3 {
                let id = sdk
                    .submit_event(&format!("delivery.{i}"), b"{}")
                    .map_err(|e| format!("submit {i} failed: {e}"))?;
                ids.push(id.0);
            }
            sdk.tick(TickBudget::default())
                .map_err(|e| format!("tick failed: {e}"))?;
            let events = sdk.poll_events(1024);
            let delivered = processed_events(&events);
            if delivered.len() < 3 {
                return Err(format!("only {}/3 events delivered", delivered.len()));
            }
            let unique: std::collections::HashSet<String> = ids.iter().cloned().collect();
            if unique.len() != 3 {
                return Err("event ids are not unique".into());
            }
            Ok(format!("{}/3 events delivered", delivered.len()))
        },
    )
}

/// EVT-003 — Events are delivered in submission order.
pub(crate) fn event_ordering_preserved() -> crate::runner::CertificationResult {
    cert(
        "EVT-003",
        "events",
        "Event ordering preserved end-to-end",
        || {
            let sdk = fresh_sdk();
            sdk.start().map_err(|e| format!("start failed: {e}"))?;
            for i in 0..3 {
                sdk.submit_event(&format!("order.{i}"), b"{}")
                    .map_err(|e| format!("submit {i} failed: {e}"))?;
            }
            sdk.tick(TickBudget::default())
                .map_err(|e| format!("tick failed: {e}"))?;
            let events = sdk.poll_events(1024);
            let order: Vec<String> = processed_types(&events)
                .into_iter()
                .filter(|t| t.starts_with("order."))
                .collect();
            if order.len() != 3 {
                return Err(format!("expected 3 ordered events, got {}", order.len()));
            }
            if order
                != vec![
                    "order.0".to_string(),
                    "order.1".to_string(),
                    "order.2".to_string(),
                ]
            {
                return Err(format!("order not preserved: {order:?}"));
            }
            Ok("order.0 -> order.1 -> order.2 preserved".into())
        },
    )
}

/// EVT-004 — Invalid payloads are rejected with stable error codes.
pub(crate) fn payload_validation() -> crate::runner::CertificationResult {
    cert("EVT-004", "events", "Invalid payloads rejected", || {
        let sdk = fresh_sdk();
        sdk.start().map_err(|e| format!("start failed: {e}"))?;
        match sdk.submit_event("cert.event", b"") {
            Err(e) if e.code_str() == "MBX-SDK-010" => {}
            Err(e) => return Err(format!("empty payload: unexpected error {e}")),
            Ok(_) => return Err("empty payload was accepted".into()),
        }
        match sdk.submit_event("", b"{}") {
            Err(e) if e.code_str() == "MBX-SDK-010" => {}
            Err(e) => return Err(format!("empty event_type: unexpected error {e}")),
            Ok(_) => return Err("empty event_type was accepted".into()),
        }
        let large = FixtureGenerator::generate_large_payload(70_000);
        match sdk.submit_event("cert.event", &large) {
            Err(e) if e.code_str() == "MBX-SDK-009" => {}
            Err(e) => return Err(format!("oversized payload: unexpected error {e}")),
            Ok(_) => return Err("oversized payload was accepted".into()),
        }
        Ok("MBX-SDK-010 and MBX-SDK-009 enforced".into())
    })
}

/// EVT-005 — The pipeline applies bounded backpressure.
pub(crate) fn pipeline_backpressure() -> crate::runner::CertificationResult {
    cert(
        "EVT-005",
        "events",
        "Pipeline backpressure enforced",
        || {
            let sdk = sdk_with_queue_capacity(2);
            sdk.start().map_err(|e| format!("start failed: {e}"))?;
            for i in 0..2 {
                sdk.submit_event(&format!("full.{i}"), b"{}")
                    .map_err(|e| format!("submit {i} failed: {e}"))?;
            }
            match sdk.submit_event("full.2", b"{}") {
                Err(e) if e.code_str() == "MBX-SDK-005" => {}
                Err(e) => return Err(format!("unexpected error on saturation: {e}")),
                Ok(_) => return Err("third event accepted into a capacity-2 queue".into()),
            }
            Ok("MBX-SDK-005 returned once the queue reached capacity".into())
        },
    )
}

/// EVT-006 — Events persist through the storage journal with integrity
/// metadata.
pub(crate) fn storage_journal_integrity() -> crate::runner::CertificationResult {
    cert(
        "EVT-006",
        "events",
        "Storage journal integrity and claiming",
        || {
            let harness = StorageTestHarness::new();
            let stored = harness
                .append_event(
                    "msg-1",
                    b"{\"kind\":\"cert\"}",
                    "content-fingerprint-1",
                    "envelope-fingerprint-1",
                )
                .map_err(|e| format!("append failed: {e}"))?;
            if stored.message_id != "msg-1" {
                return Err("stored message_id does not match".into());
            }
            if stored.content_fingerprint != "content-fingerprint-1" {
                return Err("content fingerprint not preserved".into());
            }
            harness.assert_healthy();
            harness.assert_pending_count(1);
            harness.advance_clock(1000);
            let claimed = harness
                .claim_pending("cert-owner", 10, 100_000, 60)
                .map_err(|e| format!("claim failed: {e}"))?;
            if claimed.events.len() != 1 {
                return Err("claimed batch does not contain the appended event".into());
            }
            if claimed.events[0].message_id != "msg-1" {
                return Err("claimed event does not match".into());
            }
            harness.assert_claimed_count(1);
            Ok("event persisted, fingerprint verified, claimed once".into())
        },
    )
}

/// EVT-007 — Diagnostic bundles serialize and persist for failed tests.
pub(crate) fn diagnostics_bundle_capture() -> crate::runner::CertificationResult {
    cert(
        "EVT-007",
        "events",
        "Diagnostic bundle serialization and save",
        || {
            let bundle =
                DiagnosticBundle::new("EVT-007").with_file("config.toml", "schema_version = 1");
            let json = bundle.to_json();
            let parsed: serde_json::Value = serde_json::from_str(&json)
                .map_err(|e| format!("bundle is not valid JSON: {e}"))?;
            if parsed["id"] != "EVT-007" {
                return Err("bundle id missing from JSON".into());
            }
            if parsed["files"]["config.toml"] != "schema_version = 1" {
                return Err("attached file missing from bundle".into());
            }
            let dir = temp_dir("evt-007");
            let path = bundle
                .save(&dir)
                .map_err(|e| format!("bundle save failed: {e}"))?;
            if !path.exists() {
                return Err("bundle file was not created".into());
            }
            Ok("bundle serialized and persisted".into())
        },
    )
}

fn processed_events(events: &[musterbox_sdk::SdkEvent]) -> Vec<&str> {
    events
        .iter()
        .filter_map(|e| match e {
            musterbox_sdk::SdkEvent::Lifecycle(event) => Some(event.message.as_str()),
            _ => None,
        })
        .filter(|m| m.starts_with("command-processed:event:"))
        .collect()
}

fn processed_types(events: &[musterbox_sdk::SdkEvent]) -> Vec<String> {
    processed_events(events)
        .into_iter()
        .filter_map(|m| m.split(':').nth(2).map(str::to_string))
        .collect()
}
