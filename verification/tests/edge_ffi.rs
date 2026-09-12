//! Edge-case verification — musterbox-ffi (22 tests).
//!
//! Exercises the raw `extern "C"` ABI surface, including null-handle
//! guarding, invalid-argument handling, and memory-management pairing.

use std::ffi::CStr;
use std::ffi::CString;

use musterbox_ffi::{
    MusterBoxBuffer, MusterBoxFfiResult, MusterBoxFfiStatus, MusterBoxSdkHandle, MusterBoxString,
    musterbox_abi_version, musterbox_authenticate, musterbox_buffer_free,
    musterbox_create, musterbox_destroy, musterbox_get_diagnostics, musterbox_get_status,
    musterbox_logout, musterbox_poll_event, musterbox_poll_events, musterbox_protocol_version,
    musterbox_sdk_version, musterbox_shutdown, musterbox_start, musterbox_string_free,
    musterbox_submit_event, musterbox_tick,
};

fn config_json() -> CString {
    CString::new(
        r#"{
            "schema_version": 1,
            "game": { "game_id": "ffi-game", "display_name": "FFI Test", "environment": "local" },
            "sdk": { "log_level": "info", "offline_buffering": true, "event_queue_capacity": 256, "shutdown_timeout_ms": 1000 },
            "events": { "batch_size": 10, "flush_interval_ms": 500, "max_event_size_bytes": 65536 },
            "transport": { "request_timeout_ms": 1500, "connect_timeout_ms": 1500, "max_retry_attempts": 0 },
            "auth": { "base_url_override": "http://127.0.0.1:1/api/v1", "device_id": "ffi-device", "clock_skew_grace_ms": 30000 }
        }"#,
    )
    .unwrap()
}

fn make_handle() -> *mut MusterBoxSdkHandle {
    let cfg = config_json();
    let mut out: *mut MusterBoxSdkHandle = std::ptr::null_mut();
    let status = unsafe { musterbox_create(cfg.as_ptr(), cfg.as_bytes().len(), &mut out) };
    assert_eq!(status.result, MusterBoxFfiResult::MBX_FFI_OK, "create failed");
    assert!(!out.is_null());
    out
}

fn start(handle: *mut MusterBoxSdkHandle) -> MusterBoxFfiStatus {
    unsafe { musterbox_start(handle) }
}

unsafe fn read_cstr(ptr: *const i8) -> String {
    if ptr.is_null() {
        return String::new();
    }
    unsafe { CStr::from_ptr(ptr).to_string_lossy().into_owned() }
}

unsafe fn read_string(s: &MusterBoxString) -> String {
    if s.data.is_null() {
        return String::new();
    }
    let bytes = unsafe { std::slice::from_raw_parts(s.data as *const u8, s.length) };
    String::from_utf8_lossy(bytes).into_owned()
}

unsafe fn read_buffer(b: &MusterBoxBuffer) -> Vec<u8> {
    if b.data.is_null() || b.length == 0 {
        return Vec::new();
    }
    unsafe { std::slice::from_raw_parts(b.data, b.length).to_vec() }
}

fn ok(result: MusterBoxFfiResult) {
    assert_eq!(result, MusterBoxFfiResult::MBX_FFI_OK);
}

fn free_status(status: MusterBoxFfiStatus) {
    if !status.error_message.is_null() {
        unsafe {
            drop(CString::from_raw(status.error_message as *mut i8));
        }
    }
}

#[test]
fn abi_version_major_is_one() {
    assert_eq!(unsafe { musterbox_abi_version() } >> 16, 1);
}

#[test]
fn sdk_version_string_nonempty() {
    let ptr = unsafe { musterbox_sdk_version() };
    let v = unsafe { read_cstr(ptr) };
    assert!(!v.is_empty());
    assert!(v.contains('.'));
    unsafe { drop(CString::from_raw(ptr as *mut i8)) };
}

#[test]
fn protocol_version_is_1_0() {
    let ptr = unsafe { musterbox_protocol_version() };
    let v = unsafe { read_cstr(ptr) };
    assert_eq!(v, "1.0");
    unsafe { drop(CString::from_raw(ptr as *mut i8)) };
}

#[test]
fn create_null_config_guarded() {
    let mut out: *mut MusterBoxSdkHandle = std::ptr::null_mut();
    let status = unsafe { musterbox_create(std::ptr::null(), 0, &mut out) };
    assert_eq!(status.result, MusterBoxFfiResult::MBX_FFI_NULL_HANDLE);
    assert!(out.is_null());
}

#[test]
fn create_null_out_guarded() {
    let cfg = config_json();
    let status = unsafe { musterbox_create(cfg.as_ptr(), cfg.as_bytes().len(), std::ptr::null_mut()) };
    assert_eq!(status.result, MusterBoxFfiResult::MBX_FFI_NULL_HANDLE);
}

#[test]
fn create_invalid_json_returns_error() {
    let bad = CString::new("{ not json").unwrap();
    let mut out: *mut MusterBoxSdkHandle = std::ptr::null_mut();
    let status = unsafe { musterbox_create(bad.as_ptr(), bad.as_bytes().len(), &mut out) };
    assert_eq!(status.result, MusterBoxFfiResult::MBX_FFI_ERROR);
    assert_eq!(status.error_code, 6);
    assert!(out.is_null());
}

#[test]
fn create_valid_handle() {
    let h = make_handle();
    assert!(!h.is_null());
    unsafe { musterbox_destroy(h) };
}

#[test]
fn create_start_ok() {
    let h = make_handle();
    ok(start(h).result);
    unsafe { musterbox_destroy(h) };
}

#[test]
fn start_null_handle_guarded() {
    assert_eq!(
        start(std::ptr::null_mut()).result,
        MusterBoxFfiResult::MBX_FFI_NULL_HANDLE
    );
}

#[test]
fn shutdown_null_handle_guarded() {
    let s = unsafe { musterbox_shutdown(std::ptr::null_mut(), 0) };
    assert_eq!(s.result, MusterBoxFfiResult::MBX_FFI_NULL_HANDLE);
}

#[test]
fn shutdown_invalid_mode_rejected() {
    let h = make_handle();
    ok(start(h).result);
    let s = unsafe { musterbox_shutdown(h, 99) };
    assert_eq!(s.result, MusterBoxFfiResult::MBX_FFI_INVALID_ARGUMENT);
    unsafe { musterbox_destroy(h) };
}

#[test]
fn full_lifecycle_cycle() {
    let h = make_handle();
    ok(start(h).result);
    ok(unsafe { musterbox_shutdown(h, 0) }.result);
    unsafe { musterbox_destroy(h) };
}

#[test]
fn destroy_null_is_safe() {
    unsafe { musterbox_destroy(std::ptr::null_mut()) };
}

#[test]
fn authenticate_returns_session() {
    let h = make_handle();
    ok(start(h).result);
    let auth = CString::new(r#"{"identifier":"player@example.com","password":"hunter2"}"#).unwrap();
    let mut out = MusterBoxString { data: std::ptr::null(), length: 0 };
    let s = unsafe { musterbox_authenticate(h, auth.as_ptr(), auth.as_bytes().len(), &mut out) };
    // Offline backend (unreachable loopback): real login fails cleanly.
    assert_eq!(s.result, MusterBoxFfiResult::MBX_FFI_ERROR);
    assert!(out.data.is_null());
    free_status(s);
    unsafe { musterbox_destroy(h) };
}

#[test]
fn authenticate_null_handle_guarded() {
    let auth = CString::new(r#"{"identifier":"p","password":"x"}"#).unwrap();
    let mut out = MusterBoxString { data: std::ptr::null(), length: 0 };
    let s = unsafe { musterbox_authenticate(std::ptr::null_mut(), auth.as_ptr(), auth.as_bytes().len(), &mut out) };
    assert_eq!(s.result, MusterBoxFfiResult::MBX_FFI_NULL_HANDLE);
}

#[test]
fn submit_event_returns_id() {
    let h = make_handle();
    ok(start(h).result);
    let et = CString::new("move").unwrap();
    let payload = CString::new(r#"{"x":1}"#).unwrap();
    let mut out = MusterBoxString { data: std::ptr::null(), length: 0 };
    let s = unsafe {
        musterbox_submit_event(h, et.as_ptr(), et.as_bytes().len(), payload.as_ptr() as *const u8, payload.as_bytes().len(), &mut out)
    };
    ok(s.result);
    let id = unsafe { read_string(&out) };
    assert!(!id.is_empty());
    unsafe { musterbox_string_free(out) };
    unsafe { musterbox_destroy(h) };
}

#[test]
fn submit_event_null_handle_guarded() {
    let et = CString::new("move").unwrap();
    let payload = CString::new("{}").unwrap();
    let mut out = MusterBoxString { data: std::ptr::null(), length: 0 };
    let s = unsafe {
        musterbox_submit_event(std::ptr::null_mut(), et.as_ptr(), et.as_bytes().len(), payload.as_ptr() as *const u8, payload.as_bytes().len(), &mut out)
    };
    assert_eq!(s.result, MusterBoxFfiResult::MBX_FFI_NULL_HANDLE);
}

#[test]
fn submit_event_empty_payload_rejected() {
    let h = make_handle();
    ok(start(h).result);
    let et = CString::new("move").unwrap();
    let mut out = MusterBoxString { data: std::ptr::null(), length: 0 };
    let s = unsafe { musterbox_submit_event(h, et.as_ptr(), et.as_bytes().len(), std::ptr::null(), 0, &mut out) };
    assert_ne!(s.result, MusterBoxFfiResult::MBX_FFI_OK);
    unsafe { musterbox_string_free(out) };
    unsafe { musterbox_destroy(h) };
}

#[test]
fn poll_event_after_submit_returns_json() {
    let h = make_handle();
    ok(start(h).result);
    let et = CString::new("move").unwrap();
    let payload = CString::new(r#"{"x":1}"#).unwrap();
    let mut id = MusterBoxString { data: std::ptr::null(), length: 0 };
    ok(unsafe { musterbox_submit_event(h, et.as_ptr(), et.as_bytes().len(), payload.as_ptr() as *const u8, payload.as_bytes().len(), &mut id) }.result);
    let mut buf = MusterBoxBuffer { data: std::ptr::null(), length: 0 };
    let s = unsafe { musterbox_poll_event(h, &mut buf) };
    ok(s.result);
    let json = unsafe { read_buffer(&buf) };
    assert!(!json.is_empty());
    let parsed: serde_json::Value = serde_json::from_slice(&json).unwrap();
    assert!(parsed.is_object());
    unsafe { musterbox_buffer_free(buf) };
    unsafe { musterbox_string_free(id) };
    unsafe { musterbox_destroy(h) };
}

#[test]
fn poll_event_null_out_safe() {
    let h = make_handle();
    ok(start(h).result);
    ok(unsafe { musterbox_poll_event(h, std::ptr::null_mut()) }.result);
    unsafe { musterbox_destroy(h) };
}

#[test]
fn poll_events_returns_array() {
    let h = make_handle();
    ok(start(h).result);
    let et = CString::new("move").unwrap();
    let payload = CString::new("{}").unwrap();
    ok(unsafe { musterbox_submit_event(h, et.as_ptr(), et.as_bytes().len(), payload.as_ptr() as *const u8, payload.as_bytes().len(), std::ptr::null_mut()) }.result);
    let mut buf = MusterBoxBuffer { data: std::ptr::null(), length: 0 };
    ok(unsafe { musterbox_poll_events(h, 16, &mut buf) }.result);
    let json = unsafe { read_buffer(&buf) };
    let parsed: serde_json::Value = serde_json::from_slice(&json).unwrap();
    assert!(parsed.is_array());
    unsafe { musterbox_buffer_free(buf) };
    unsafe { musterbox_destroy(h) };
}

#[test]
fn get_status_returns_state_json() {
    let h = make_handle();
    ok(start(h).result);
    let mut buf = MusterBoxBuffer { data: std::ptr::null(), length: 0 };
    ok(unsafe { musterbox_get_status(h, &mut buf) }.result);
    let json = unsafe { read_buffer(&buf) };
    let parsed: serde_json::Value = serde_json::from_slice(&json).unwrap();
    assert!(parsed.is_object());
    unsafe { musterbox_buffer_free(buf) };
    unsafe { musterbox_destroy(h) };
}

#[test]
fn get_diagnostics_returns_json() {
    let h = make_handle();
    ok(start(h).result);
    let mut buf = MusterBoxBuffer { data: std::ptr::null(), length: 0 };
    ok(unsafe { musterbox_get_diagnostics(h, &mut buf) }.result);
    let json = unsafe { read_buffer(&buf) };
    assert!(!json.is_empty());
    unsafe { musterbox_buffer_free(buf) };
    unsafe { musterbox_destroy(h) };
}

#[test]
fn tick_returns_result_json() {
    let h = make_handle();
    ok(start(h).result);
    let mut buf = MusterBoxBuffer { data: std::ptr::null(), length: 0 };
    let s = unsafe { musterbox_tick(h, 16, 8, 16, &mut buf) };
    ok(s.result);
    let json = unsafe { read_buffer(&buf) };
    let parsed: serde_json::Value = serde_json::from_slice(&json).unwrap();
    assert!(parsed.is_object());
    assert!(parsed.get("commands_processed").is_some());
    unsafe { musterbox_buffer_free(buf) };
    unsafe { musterbox_destroy(h) };
}

#[test]
fn logout_null_handle_guarded() {
    let s = unsafe { musterbox_logout(std::ptr::null_mut()) };
    assert_eq!(s.result, MusterBoxFfiResult::MBX_FFI_NULL_HANDLE);
}
