//! ABI contract regression tests for the MusterBox C FFI.
//!
//! These tests pin the *stable ABI* that the Unity adapter (and any future
//! C-ABI consumer) depends on:
//!   - `MusterBoxFfiResult` discriminants 0..=4
//!   - `repr(C)` struct layouts (2x`usize` handles/buffers, 16-byte status on 64-bit)
//!   - ABI version composition (1.2.0 -> `0x0001_0200`)
//!   - static, process-lifetime version strings
//!   - end-to-end round-trips through the exported functions, exercising the
//!     same ownership/free-pairing rules the Unity marshaling code relies on.
//!
//! The exports here must mirror `NativeBindings.cs` in `adapters/unity`.

#![allow(
    clippy::missing_panics_doc,
    clippy::must_use_candidate,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::cast_possible_truncation,
    clippy::needless_pass_by_value,
    clippy::too_many_lines
)]

use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::ptr;

use musterbox_ffi::{
    ABI_VERSION_MAJOR, ABI_VERSION_MINOR, ABI_VERSION_PATCH, MusterBoxBuffer, MusterBoxFfiResult,
    MusterBoxFfiStatus, MusterBoxSdkHandle, MusterBoxString, musterbox_abi_version,
    musterbox_authenticate, musterbox_buffer_free, musterbox_check_environment_integrity,
    musterbox_create, musterbox_destroy, musterbox_get_diagnostics, musterbox_get_status,
    musterbox_logout, musterbox_poll_event, musterbox_poll_events, musterbox_protocol_version,
    musterbox_sdk_version, musterbox_shutdown, musterbox_start, musterbox_string_free,
    musterbox_submit_event, musterbox_tick,
};

const CONFIG_JSON: &str = r#"{
    "schema_version": 1,
    "game": {
        "game_id": "abi-test-game",
        "display_name": "ABI Test",
        "environment": "sandbox"
    },
    "sdk": {
        "log_level": "info",
        "offline_buffering": true,
        "event_queue_capacity": 256,
        "shutdown_timeout_ms": 1000
    },
    "events": {
        "batch_size": 10,
        "flush_interval_ms": 500,
        "max_event_size_bytes": 65536
    },
    "session": {
        "token_refresh_threshold_percent": 80,
        "credential_store_type": "in_memory"
    },
    "websocket": {
        "connect_timeout_ms": 5000,
        "heartbeat_interval_ms": 30000,
        "heartbeat_timeout_ms": 10000,
        "max_missed_heartbeats": 3,
        "reconnect_delay_ms": 1000,
        "max_reconnect_attempts": 3,
        "resume_lifetime_secs": 300
    },
    "transport": {
        "request_timeout_ms": 1500,
        "connect_timeout_ms": 1500,
        "max_retry_attempts": 0
    },
    "auth": {
        "base_url_override": "http://127.0.0.1:1/api/v1",
        "device_id": "abi-test-device",
        "clock_skew_grace_ms": 30000
    }
}"#;

fn create_sdk() -> *mut MusterBoxSdkHandle {
    let config = CString::new(CONFIG_JSON).unwrap_or_default();
    let mut handle: *mut MusterBoxSdkHandle = ptr::null_mut();
    let status = unsafe { musterbox_create(config.as_ptr(), config.as_bytes().len(), &mut handle) };
    assert_eq!(
        status.result,
        MusterBoxFfiResult::MBX_FFI_OK,
        "create failed: {status:?}"
    );
    assert!(!handle.is_null());
    handle
}

fn free_status(status: MusterBoxFfiStatus) {
    if !status.error_message.is_null() {
        unsafe {
            let _ = CString::from_raw(status.error_message as *mut c_char);
        }
    }
}

fn buffer_json(buf: &MusterBoxBuffer) -> String {
    if buf.data.is_null() || buf.length == 0 {
        return String::new();
    }
    let slice = unsafe { std::slice::from_raw_parts(buf.data, buf.length) };
    std::str::from_utf8(slice).unwrap_or_default().to_string()
}

fn empty_buffer() -> MusterBoxBuffer {
    MusterBoxBuffer {
        data: ptr::null(),
        length: 0,
    }
}

#[test]
fn result_enum_discriminants_match_unity_contract() {
    assert_eq!(MusterBoxFfiResult::MBX_FFI_OK as i32, 0);
    assert_eq!(MusterBoxFfiResult::MBX_FFI_ERROR as i32, 1);
    assert_eq!(MusterBoxFfiResult::MBX_FFI_NULL_HANDLE as i32, 2);
    assert_eq!(MusterBoxFfiResult::MBX_FFI_INVALID_ARGUMENT as i32, 3);
    assert_eq!(MusterBoxFfiResult::MBX_FFI_PANIC_CAUGHT as i32, 4);
    assert_eq!(std::mem::size_of::<MusterBoxFfiResult>(), 4);
}

#[test]
fn struct_layouts_match_unity_contract() {
    assert_eq!(
        std::mem::size_of::<MusterBoxString>(),
        2 * std::mem::size_of::<usize>()
    );
    assert_eq!(
        std::mem::size_of::<MusterBoxBuffer>(),
        2 * std::mem::size_of::<usize>()
    );
    let expected_status = if std::mem::size_of::<usize>() == 8 {
        16
    } else {
        12
    };
    assert_eq!(std::mem::size_of::<MusterBoxFfiStatus>(), expected_status);
}

#[test]
fn abi_version_equals_1_2_0() {
    let version = unsafe { musterbox_abi_version() };
    assert_eq!(
        version,
        (ABI_VERSION_MAJOR << 16) | (ABI_VERSION_MINOR << 8) | ABI_VERSION_PATCH
    );
    assert_eq!(version, 0x0001_0200);
}

#[test]
fn version_strings_are_static_and_nonempty() {
    let sdk_first = unsafe { musterbox_sdk_version() };
    let sdk_second = unsafe { musterbox_sdk_version() };
    assert!(!sdk_first.is_null());
    assert_eq!(sdk_first, sdk_second, "sdk version must be a stable static");
    let sdk = unsafe { CStr::from_ptr(sdk_first) };
    assert!(!sdk.to_str().unwrap_or_default().is_empty());

    let proto_first = unsafe { musterbox_protocol_version() };
    let proto_second = unsafe { musterbox_protocol_version() };
    assert!(!proto_first.is_null());
    assert_eq!(proto_first, proto_second, "protocol version must be stable");
    let proto = unsafe { CStr::from_ptr(proto_first) };
    assert_eq!(proto.to_str().unwrap_or_default(), "1.0");
}

#[test]
fn environment_integrity_returns_tagged_json_buffer() {
    let mut out = empty_buffer();
    let status = unsafe { musterbox_check_environment_integrity(&mut out) };
    assert_eq!(status.result, MusterBoxFfiResult::MBX_FFI_OK);
    assert!(!out.data.is_null());
    let json = buffer_json(&out);
    assert!(json.starts_with('{'));
    assert!(json.contains("\"level\""));
    unsafe { musterbox_buffer_free(out) };
}

#[test]
fn invalid_create_reports_error_and_frees_message() {
    let bad = CString::new("not json").unwrap_or_default();
    let mut handle: *mut MusterBoxSdkHandle = ptr::null_mut();
    let status = unsafe { musterbox_create(bad.as_ptr(), bad.as_bytes().len(), &mut handle) };
    assert_eq!(status.result, MusterBoxFfiResult::MBX_FFI_ERROR);
    assert_eq!(status.error_code, 6);
    assert!(!status.error_message.is_null());
    assert!(handle.is_null());
    free_status(status);
}

#[test]
fn null_handle_reports_null_handle_and_frees_message() {
    let status = unsafe { musterbox_start(ptr::null_mut()) };
    assert_eq!(status.result, MusterBoxFfiResult::MBX_FFI_NULL_HANDLE);
    assert_eq!(status.error_code, 1);
    assert!(!status.error_message.is_null());
    free_status(status);
}

#[test]
fn invalid_shutdown_mode_reports_invalid_argument() {
    let handle = create_sdk();
    let status = unsafe { musterbox_shutdown(handle, 99) };
    assert_eq!(status.result, MusterBoxFfiResult::MBX_FFI_INVALID_ARGUMENT);
    assert_eq!(status.error_code, 10);
    free_status(status);
    unsafe { musterbox_destroy(handle) };
}

#[test]
fn full_lifecycle_round_trip_via_exports() {
    let handle = create_sdk();

    let mut status_buf = empty_buffer();
    let status = unsafe { musterbox_get_status(handle, &mut status_buf) };
    assert_eq!(status.result, MusterBoxFfiResult::MBX_FFI_OK);
    assert!(buffer_json(&status_buf).starts_with('{'));
    unsafe { musterbox_buffer_free(status_buf) };

    let status = unsafe { musterbox_start(handle) };
    assert_eq!(status.result, MusterBoxFfiResult::MBX_FFI_OK);

    let auth = CString::new(r#"{"identifier":"player@example.com","password":"hunter2"}"#)
        .unwrap_or_default();
    let mut out_id = MusterBoxString {
        data: ptr::null(),
        length: 0,
    };
    let status = unsafe {
        musterbox_authenticate(handle, auth.as_ptr(), auth.as_bytes().len(), &mut out_id)
    };
    // The auth base URL is an unreachable loopback port; the real login must
    // fail cleanly as a session error instead of fabricating a session.
    assert_eq!(status.result, MusterBoxFfiResult::MBX_FFI_ERROR);
    assert!(out_id.data.is_null());
    free_status(status);

    let et = CString::new("abi.test.event").unwrap_or_default();
    let payload = b"{\"action\":\"verify\"}";
    let mut out_eid = MusterBoxString {
        data: ptr::null(),
        length: 0,
    };
    let status = unsafe {
        musterbox_submit_event(
            handle,
            et.as_ptr(),
            et.as_bytes().len(),
            payload.as_ptr(),
            payload.len(),
            &mut out_eid,
        )
    };
    assert_eq!(status.result, MusterBoxFfiResult::MBX_FFI_OK);
    assert!(!out_eid.data.is_null());
    unsafe { musterbox_string_free(out_eid) };

    let mut tick_buf = empty_buffer();
    let status = unsafe { musterbox_tick(handle, 10, 5, 16, &mut tick_buf) };
    assert_eq!(status.result, MusterBoxFfiResult::MBX_FFI_OK);
    assert!(buffer_json(&tick_buf).starts_with('{'));
    unsafe { musterbox_buffer_free(tick_buf) };

    let mut drained = 0;
    loop {
        let mut evt = empty_buffer();
        let status = unsafe { musterbox_poll_event(handle, &mut evt) };
        assert_eq!(status.result, MusterBoxFfiResult::MBX_FFI_OK);
        if evt.data.is_null() || evt.length == 0 {
            unsafe { musterbox_buffer_free(evt) };
            break;
        }
        let raw = buffer_json(&evt);
        let tagged = raw.starts_with("{\"Lifecycle\"")
            || raw.starts_with("{\"Session\"")
            || raw.starts_with("{\"Pipeline\"")
            || raw.starts_with("{\"Protocol\"");
        assert!(
            tagged,
            "event JSON must be externally-tagged serde enum, got: {raw}"
        );
        drained += 1;
        unsafe { musterbox_buffer_free(evt) };
    }
    assert!(drained >= 1, "expected at least one pollable event");

    let mut batch = empty_buffer();
    let status = unsafe { musterbox_poll_events(handle, 10, &mut batch) };
    assert_eq!(status.result, MusterBoxFfiResult::MBX_FFI_OK);
    unsafe { musterbox_buffer_free(batch) };

    let mut diag = empty_buffer();
    let status = unsafe { musterbox_get_diagnostics(handle, &mut diag) };
    assert_eq!(status.result, MusterBoxFfiResult::MBX_FFI_OK);
    assert!(!diag.data.is_null());
    unsafe { musterbox_buffer_free(diag) };

    let status = unsafe { musterbox_logout(handle) };
    assert_eq!(status.result, MusterBoxFfiResult::MBX_FFI_OK);

    let status = unsafe { musterbox_shutdown(handle, 0) };
    assert_eq!(status.result, MusterBoxFfiResult::MBX_FFI_OK);

    unsafe { musterbox_destroy(handle) };
}

#[test]
fn free_functions_accept_null_and_zero_length() {
    unsafe {
        musterbox_string_free(MusterBoxString {
            data: ptr::null(),
            length: 0,
        });
        musterbox_buffer_free(MusterBoxBuffer {
            data: ptr::null(),
            length: 0,
        });
    }
}
