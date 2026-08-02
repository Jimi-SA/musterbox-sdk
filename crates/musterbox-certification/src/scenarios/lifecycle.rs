//! LIFE-001..005 — SDK lifecycle scenarios.

use musterbox_sdk::{SdkEvent, ShutdownMode};

use crate::scenarios::{cert, fresh_sdk};

/// LIFE-001 — A full lifecycle transitions through every state correctly.
pub(crate) fn full_lifecycle() -> crate::runner::CertificationResult {
    cert(
        "LIFE-001",
        "lifecycle",
        "Full lifecycle transition sequence",
        || {
            let sdk = fresh_sdk();
            if sdk.status().lifecycle != musterbox_sdk::SdkLifecycleState::Uninitialized {
                return Err("initial lifecycle is not uninitialized".into());
            }
            sdk.start().map_err(|e| format!("start failed: {e}"))?;
            if sdk.status().lifecycle != musterbox_sdk::SdkLifecycleState::Running {
                return Err("lifecycle is not running after start".into());
            }
            sdk.shutdown(ShutdownMode::Graceful)
                .map_err(|e| format!("shutdown failed: {e}"))?;
            if sdk.status().lifecycle != musterbox_sdk::SdkLifecycleState::Stopped {
                return Err("lifecycle is not stopped after shutdown".into());
            }
            let events = sdk.poll_events(1024);
            let lifecycle_count = events.len();
            if lifecycle_count == 0 {
                return Err("lifecycle events were not delivered".into());
            }
            Ok(format!("{lifecycle_count} lifecycle events delivered"))
        },
    )
}

/// LIFE-002 — Starting an already-running SDK is rejected.
pub(crate) fn duplicate_start_rejected() -> crate::runner::CertificationResult {
    cert("LIFE-002", "lifecycle", "Duplicate start rejected", || {
        let sdk = fresh_sdk();
        sdk.start()
            .map_err(|e| format!("first start failed: {e}"))?;
        match sdk.start() {
            Err(e) if e.code_str() == "MBX-SDK-003" => {
                Ok(format!("rejected with {}", e.code_str()))
            }
            Err(e) => Err(format!("unexpected error: {e}")),
            Ok(()) => Err("duplicate start unexpectedly succeeded".into()),
        }
    })
}

/// LIFE-003 — Commands submitted before start are rejected.
pub(crate) fn command_rejected_before_start() -> crate::runner::CertificationResult {
    cert(
        "LIFE-003",
        "lifecycle",
        "Commands rejected before start",
        || {
            let sdk = fresh_sdk();
            match sdk.submit_event("cert.event", b"{}") {
                Err(e) if e.code_str() == "MBX-SDK-002" => {
                    Ok(format!("rejected with {}", e.code_str()))
                }
                Err(e) => Err(format!("unexpected error: {e}")),
                Ok(_) => Err("submit before start unexpectedly succeeded".into()),
            }
        },
    )
}

/// LIFE-004 — Graceful shutdown drains queued commands.
pub(crate) fn graceful_shutdown_drains() -> crate::runner::CertificationResult {
    cert(
        "LIFE-004",
        "lifecycle",
        "Graceful shutdown drains queued work",
        || {
            let sdk = fresh_sdk();
            sdk.start().map_err(|e| format!("start failed: {e}"))?;
            for i in 0..5 {
                sdk.submit_event(&format!("drain.{i}"), b"{}")
                    .map_err(|e| format!("submit {i} failed: {e}"))?;
            }
            sdk.shutdown(ShutdownMode::Graceful)
                .map_err(|e| format!("shutdown failed: {e}"))?;
            if sdk.status().lifecycle != musterbox_sdk::SdkLifecycleState::Stopped {
                return Err("lifecycle is not stopped after graceful shutdown".into());
            }
            let events = sdk.poll_events(1024);
            let processed = count_processed(&events, "drain.");
            if processed < 5 {
                return Err(format!("only {processed}/5 queued commands were drained"));
            }
            Ok(format!("{processed}/5 queued commands drained before stop"))
        },
    )
}

/// LIFE-005 — Immediate shutdown stops without draining.
pub(crate) fn immediate_shutdown_stops() -> crate::runner::CertificationResult {
    cert(
        "LIFE-005",
        "lifecycle",
        "Immediate shutdown stops promptly",
        || {
            let sdk = fresh_sdk();
            sdk.start().map_err(|e| format!("start failed: {e}"))?;
            sdk.submit_event("cancel.me", b"{}")
                .map_err(|e| format!("submit failed: {e}"))?;
            sdk.shutdown(ShutdownMode::Immediate)
                .map_err(|e| format!("shutdown failed: {e}"))?;
            if sdk.status().lifecycle != musterbox_sdk::SdkLifecycleState::Stopped {
                return Err("lifecycle is not stopped after immediate shutdown".into());
            }
            let events = sdk.poll_events(1024);
            let processed = count_processed(&events, "cancel.me");
            if processed != 0 {
                return Err(format!(
                    "immediate shutdown processed {processed} queued commands"
                ));
            }
            Ok("stopped without processing queued command".into())
        },
    )
}

fn count_processed(events: &[SdkEvent], needle: &str) -> usize {
    events
        .iter()
        .filter_map(|e| match e {
            SdkEvent::Lifecycle(event) => Some(event.message.as_str()),
            SdkEvent::Session(_) | SdkEvent::Pipeline(_) | SdkEvent::Protocol(_) => None,
        })
        .filter(|message| message.contains(needle))
        .count()
}
