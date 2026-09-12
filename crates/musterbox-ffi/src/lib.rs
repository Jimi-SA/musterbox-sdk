#![allow(
    non_camel_case_types,
    clippy::missing_errors_doc,
    clippy::missing_const_for_fn,
    clippy::must_use_candidate,
    clippy::module_name_repetitions,
    clippy::wildcard_imports,
    clippy::missing_panics_doc,
    clippy::doc_markdown,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::cast_possible_truncation,
    clippy::redundant_clone,
    clippy::ignored_unit_patterns,
    clippy::significant_drop_tightening,
    clippy::uninlined_format_args,
    clippy::use_self,
    clippy::not_unsafe_ptr_arg_deref,
    clippy::upper_case_acronyms,
    clippy::enum_variant_names,
    clippy::missing_safety_doc
)]

use std::ffi::CString;
use std::os::raw::c_char;
use std::panic::{self, AssertUnwindSafe};
use std::ptr;
use std::sync::OnceLock;

use musterbox_sdk::{
    MusterBoxConfig, MusterBoxSdk, SDK_VERSION, ShutdownMode, TickBudget, UnvalidatedConfig,
    ValidationMode,
};

pub mod security;

pub const ABI_VERSION_MAJOR: u32 = 1;
pub const ABI_VERSION_MINOR: u32 = 2;
pub const ABI_VERSION_PATCH: u32 = 0;

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MusterBoxFfiResult {
    MBX_FFI_OK = 0,
    MBX_FFI_ERROR = 1,
    MBX_FFI_NULL_HANDLE = 2,
    MBX_FFI_INVALID_ARGUMENT = 3,
    MBX_FFI_PANIC_CAUGHT = 4,
}

#[repr(C)]
#[derive(Debug)]
pub struct MusterBoxFfiStatus {
    pub result: MusterBoxFfiResult,
    pub error_code: u32,
    pub error_message: *const c_char,
}

#[repr(C)]
pub struct MusterBoxSdkHandle {
    _private: [u8; 0],
}

#[repr(C)]
pub struct MusterBoxString {
    pub data: *const c_char,
    pub length: usize,
}

#[repr(C)]
pub struct MusterBoxBuffer {
    pub data: *const u8,
    pub length: usize,
}

fn leak_json_buffer(bytes: Vec<u8>) -> MusterBoxBuffer {
    let len = bytes.len();
    let mut buf = Vec::with_capacity(len);
    buf.extend_from_slice(&bytes);
    let leaked = buf.leak();
    MusterBoxBuffer {
        data: leaked.as_mut_ptr(),
        length: len,
    }
}

fn ok_status() -> MusterBoxFfiStatus {
    MusterBoxFfiStatus {
        result: MusterBoxFfiResult::MBX_FFI_OK,
        error_code: 0,
        error_message: ptr::null(),
    }
}

fn mk_status(result: MusterBoxFfiResult, code: u32, msg: &str) -> MusterBoxFfiStatus {
    let c_msg = CString::new(msg).unwrap_or_default();
    let leaked = c_msg.into_raw();
    MusterBoxFfiStatus {
        result,
        error_code: code,
        error_message: leaked,
    }
}

fn error_status(code: u32, msg: &str) -> MusterBoxFfiStatus {
    mk_status(MusterBoxFfiResult::MBX_FFI_ERROR, code, msg)
}

fn panic_status() -> MusterBoxFfiStatus {
    mk_status(
        MusterBoxFfiResult::MBX_FFI_PANIC_CAUGHT,
        4,
        "panic caught at FFI boundary",
    )
}

fn null_handle_status() -> MusterBoxFfiStatus {
    mk_status(MusterBoxFfiResult::MBX_FFI_NULL_HANDLE, 1, "null handle")
}

fn invalid_arg_status(msg: &str) -> MusterBoxFfiStatus {
    mk_status(MusterBoxFfiResult::MBX_FFI_INVALID_ARGUMENT, 3, msg)
}

fn catch_panic<F>(f: F) -> MusterBoxFfiStatus
where
    F: FnOnce() -> MusterBoxFfiStatus + std::panic::UnwindSafe,
{
    match panic::catch_unwind(f) {
        Ok(status) => status,
        Err(_) => panic_status(),
    }
}

fn c_str_to_str<'a>(ptr: *const c_char, len: usize) -> Result<&'a str, MusterBoxFfiStatus> {
    if ptr.is_null() {
        return Err(null_handle_status());
    }
    let slice = unsafe { std::slice::from_raw_parts(ptr as *const u8, len) };
    std::str::from_utf8(slice).map_err(|_| invalid_arg_status("string is not valid UTF-8"))
}

fn c_buf_to_slice<'a>(ptr: *const u8, len: usize) -> Result<&'a [u8], MusterBoxFfiStatus> {
    if ptr.is_null() && len > 0 {
        return Err(null_handle_status());
    }
    if len == 0 {
        return Ok(&[]);
    }
    Ok(unsafe { std::slice::from_raw_parts(ptr, len) })
}

fn sdk_ref(handle: *mut MusterBoxSdkHandle) -> Result<&'static MusterBoxSdk, MusterBoxFfiStatus> {
    if handle.is_null() {
        return Err(null_handle_status());
    }
    Ok(unsafe { &*(handle as *const MusterBoxSdk) })
}

fn sdk_error_to_ffi(e: musterbox_sdk::SdkError) -> MusterBoxFfiStatus {
    let code = match &e {
        musterbox_sdk::SdkError::InitializationFailed { .. } => 1,
        musterbox_sdk::SdkError::NotRunning { .. } => 2,
        musterbox_sdk::SdkError::AlreadyRunning { .. } => 3,
        musterbox_sdk::SdkError::InvalidConfig { .. } => 4,
        musterbox_sdk::SdkError::PipelineFull { .. } => 5,
        musterbox_sdk::SdkError::ShutdownTimeout { .. } => 6,
        musterbox_sdk::SdkError::SessionNotAuthenticated { .. } => 8,
        musterbox_sdk::SdkError::EventTooLarge { .. } => 9,
        musterbox_sdk::SdkError::InvalidEventPayload { .. } => 10,
        musterbox_sdk::SdkError::ManualTickRequired { .. } => 11,
        musterbox_sdk::SdkError::SessionError { .. } => 20,
        musterbox_sdk::SdkError::ProtocolError { .. } => 30,
        musterbox_sdk::SdkError::Internal { .. } => 99,
    };
    error_status(code, &e.to_string())
}

// ── ABI Versioning ───────────────────────────────────────────────────

#[unsafe(no_mangle)]
pub unsafe extern "C" fn musterbox_abi_version() -> u32 {
    (ABI_VERSION_MAJOR << 16) | (ABI_VERSION_MINOR << 8) | ABI_VERSION_PATCH
}

// Version strings are memoized so repeated calls return a stable process-lifetime
// pointer instead of leaking a fresh allocation on every call. Callers must treat
// the returned pointer as a static value and must not free it.

static SDK_VERSION_CSTR: OnceLock<CString> = OnceLock::new();
static PROTOCOL_VERSION_CSTR: OnceLock<CString> = OnceLock::new();

#[unsafe(no_mangle)]
pub unsafe extern "C" fn musterbox_sdk_version() -> *const c_char {
    SDK_VERSION_CSTR
        .get_or_init(|| CString::new(SDK_VERSION).unwrap_or_default())
        .as_ptr()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn musterbox_protocol_version() -> *const c_char {
    PROTOCOL_VERSION_CSTR
        .get_or_init(|| CString::new("1.0").unwrap_or_default())
        .as_ptr()
}

// ── Environment Integrity ────────────────────────────────────────────

/// Assess the host environment for conditions that make protected PIN entry
/// untrustworthy. Returns a JSON `MusterBoxBuffer`:
///   { "ok": bool, "level": "SAFE"|"WARN"|"COMPROMISED",
///     "risks": [ { "name", "detail", "supported", "detected" } ] }
#[unsafe(no_mangle)]
pub unsafe extern "C" fn musterbox_check_environment_integrity(
    out_json: *mut MusterBoxBuffer,
) -> MusterBoxFfiStatus {
    catch_panic(AssertUnwindSafe(|| {
        let result = security::check_environment_integrity();
        let json = serde_json::json!({
            "ok": result.safe,
            "level": result.level,
            "platform": security::platform(),
            "sdk_version": security::SDK_VERSION,
            "risks": result.risks.iter().map(|r| serde_json::json!({
                "name": r.name,
                "detail": r.detail,
                "supported": r.supported,
                "detected": r.detected,
            })).collect::<Vec<_>>(),
        });
        let buffer = leak_json_buffer(
            serde_json::to_string(&json)
                .unwrap_or_default()
                .into_bytes(),
        );
        unsafe {
            if !out_json.is_null() {
                *out_json = buffer;
            }
        }
        ok_status()
    }))
}

// ── Lifecycle ────────────────────────────────────────────────────────

#[unsafe(no_mangle)]
pub unsafe extern "C" fn musterbox_create(
    config_json: *const c_char,
    config_len: usize,
    out_handle: *mut *mut MusterBoxSdkHandle,
) -> MusterBoxFfiStatus {
    catch_panic(AssertUnwindSafe(|| {
        if config_json.is_null() || out_handle.is_null() {
            return null_handle_status();
        }
        let json_str = match c_str_to_str(config_json, config_len) {
            Ok(s) => s,
            Err(e) => return e,
        };
        let raw_cfg: MusterBoxConfig = match serde_json::from_str(json_str) {
            Ok(c) => c,
            Err(e) => {
                return error_status(6, &format!("JSON deserialization failed: {e}"));
            }
        };
        let unvalidated = UnvalidatedConfig::new(raw_cfg);
        let validated = match unvalidated.validate(ValidationMode::Standard) {
            Ok(v) => v,
            Err(e) => {
                let msgs: Vec<String> = e.diagnostics.iter().map(|d| d.to_string()).collect();
                return error_status(6, &msgs.join("; "));
            }
        };
        let sdk = match MusterBoxSdk::initialize(validated) {
            Ok(s) => s,
            Err(e) => return sdk_error_to_ffi(e),
        };
        let handle = Box::into_raw(Box::new(sdk)) as *mut MusterBoxSdkHandle;
        unsafe { *out_handle = handle };
        ok_status()
    }))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn musterbox_start(handle: *mut MusterBoxSdkHandle) -> MusterBoxFfiStatus {
    catch_panic(AssertUnwindSafe(|| {
        let sdk = match sdk_ref(handle) {
            Ok(s) => s,
            Err(e) => return e,
        };
        match sdk.start() {
            Ok(()) => ok_status(),
            Err(e) => sdk_error_to_ffi(e),
        }
    }))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn musterbox_shutdown(
    handle: *mut MusterBoxSdkHandle,
    shutdown_mode: u32,
) -> MusterBoxFfiStatus {
    catch_panic(AssertUnwindSafe(|| {
        let sdk = match sdk_ref(handle) {
            Ok(s) => s,
            Err(e) => return e,
        };
        let mode = match shutdown_mode {
            0 => ShutdownMode::Graceful,
            1 => ShutdownMode::Immediate,
            _ => {
                return MusterBoxFfiStatus {
                    result: MusterBoxFfiResult::MBX_FFI_INVALID_ARGUMENT,
                    error_code: 10,
                    error_message: ptr::null(),
                };
            }
        };
        match sdk.shutdown(mode) {
            Ok(()) => ok_status(),
            Err(e) => sdk_error_to_ffi(e),
        }
    }))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn musterbox_destroy(handle: *mut MusterBoxSdkHandle) {
    if !handle.is_null() {
        unsafe {
            let _ = Box::from_raw(handle as *mut MusterBoxSdk);
        }
    }
}

// ── Session ──────────────────────────────────────────────────────────

#[unsafe(no_mangle)]
pub unsafe extern "C" fn musterbox_authenticate(
    handle: *mut MusterBoxSdkHandle,
    auth_json: *const c_char,
    auth_json_len: usize,
    out_session_id: *mut MusterBoxString,
) -> MusterBoxFfiStatus {
    catch_panic(AssertUnwindSafe(|| {
        let sdk = match sdk_ref(handle) {
            Ok(s) => s,
            Err(e) => return e,
        };
        let json_str = match c_str_to_str(auth_json, auth_json_len) {
            Ok(s) => s,
            Err(e) => return e,
        };
        let json: serde_json::Value = match serde_json::from_str(json_str) {
            Ok(v) => v,
            Err(e) => return invalid_arg_status(&format!("invalid auth JSON: {e}")),
        };
        let identifier = match json.get("identifier").and_then(serde_json::Value::as_str) {
            Some(s) if !s.is_empty() => s.to_string(),
            _ => {
                return invalid_arg_status("auth JSON requires non-empty 'identifier'");
            }
        };
        let password = match json.get("password").and_then(serde_json::Value::as_str) {
            Some(s) => s.to_string(),
            _ => return invalid_arg_status("auth JSON requires 'password'"),
        };
        match sdk.authenticate(&identifier, &password) {
            Ok(_) => {
                if !out_session_id.is_null() {
                    // The session identifier is SDK-owned state; the FFI
                    // layer only relays it across the ABI boundary.
                    let session_id = sdk.session_status().session_id;
                    let id = CString::new(session_id).unwrap_or_default();
                    let len = id.as_bytes().len();
                    unsafe {
                        *out_session_id = MusterBoxString {
                            data: id.into_raw(),
                            length: len,
                        };
                    }
                }
                ok_status()
            }
            Err(e) => sdk_error_to_ffi(e),
        }
    }))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn musterbox_logout(handle: *mut MusterBoxSdkHandle) -> MusterBoxFfiStatus {
    catch_panic(AssertUnwindSafe(|| {
        let sdk = match sdk_ref(handle) {
            Ok(s) => s,
            Err(e) => return e,
        };
        match sdk.logout() {
            Ok(()) => ok_status(),
            Err(e) => sdk_error_to_ffi(e),
        }
    }))
}

// ── Session refresh + status (ABI 1.2.0) ─────────────────────────────
//
// Thin relays of SDK-owned operations (ADR-082/089): the SDK performs the
// refresh and owns every value; the FFI only marshals JSON across the ABI.

/// Refresh the stored session when it is near expiry. The SDK skips the
/// network when the access token is still fresh. Writes a JSON buffer:
///   { "refreshed": bool }
/// `false` with a `session-expired` event means the caller must re-authenticate.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn musterbox_refresh_session(
    handle: *mut MusterBoxSdkHandle,
    out_json: *mut MusterBoxBuffer,
) -> MusterBoxFfiStatus {
    catch_panic(AssertUnwindSafe(|| {
        let sdk = match sdk_ref(handle) {
            Ok(s) => s,
            Err(e) => return e,
        };
        match sdk.refresh_session() {
            Ok(refreshed) => {
                let json = serde_json::json!({ "refreshed": refreshed });
                let buffer = leak_json_buffer(
                    serde_json::to_string(&json)
                        .unwrap_or_default()
                        .into_bytes(),
                );
                unsafe {
                    if !out_json.is_null() {
                        *out_json = buffer;
                    }
                }
                ok_status()
            }
            Err(e) => sdk_error_to_ffi(e),
        }
    }))
}

/// Current SDK session status as JSON (no tokens cross the ABI; ADR-082):
///   { "authenticated": bool, "has_valid_token": bool,
///     "game_id": string, "session_id": string }
#[unsafe(no_mangle)]
pub unsafe extern "C" fn musterbox_get_session_status(
    handle: *mut MusterBoxSdkHandle,
    out_json: *mut MusterBoxBuffer,
) -> MusterBoxFfiStatus {
    catch_panic(AssertUnwindSafe(|| {
        let sdk = match sdk_ref(handle) {
            Ok(s) => s,
            Err(e) => return e,
        };
        let status = sdk.session_status();
        let buffer = leak_json_buffer(
            serde_json::to_string(&status)
                .unwrap_or_default()
                .into_bytes(),
        );
        unsafe {
            if !out_json.is_null() {
                *out_json = buffer;
            }
        }
        ok_status()
    }))
}

// ── Purchases (ABI 1.2.0) ─────────────────────────────────────────────
//
// Relays for `PurchaseClient` (ADR-080/083): mint (pre-flight + PIN session),
// verify (single-shot PIN), and report (best-effort audit). The SDK owns the
// environment pre-flight, the endpoint contract, and the token; the FFI only
// marshals the request in and the outcome out.

/// Secure-purchase pre-flight: environment integrity check, then mint a one-time
/// PIN session. request_json = { "item_id", "amount", "purchase_id",
///                               "platform"?, "details"? }.
/// On success writes a JSON buffer:
///   Ready:  { "ready": true,  "session": { "session_id", "session_token",
///             "expires_in_ms", "env_level" } }
///   Blocked:{ "ready": false, "blocked": true, "level", "risks": [...] }
#[unsafe(no_mangle)]
pub unsafe extern "C" fn musterbox_purchase_request(
    handle: *mut MusterBoxSdkHandle,
    request_json: *const c_char,
    request_len: usize,
    out_json: *mut MusterBoxBuffer,
) -> MusterBoxFfiStatus {
    catch_panic(AssertUnwindSafe(|| {
        let sdk = match sdk_ref(handle) {
            Ok(s) => s,
            Err(e) => return e,
        };
        let json_str = match c_str_to_str(request_json, request_len) {
            Ok(s) => s,
            Err(e) => return e,
        };
        let json: serde_json::Value = match serde_json::from_str(json_str) {
            Ok(v) => v,
            Err(e) => return invalid_arg_status(&format!("invalid purchase request JSON: {e}")),
        };
        let item_id = match json.get("item_id").and_then(serde_json::Value::as_str) {
            Some(s) if !s.is_empty() => s.to_string(),
            _ => return invalid_arg_status("purchase request requires non-empty 'item_id'"),
        };
        let amount = match json.get("amount").and_then(serde_json::Value::as_f64) {
            Some(a) => a,
            _ => return invalid_arg_status("purchase request requires numeric 'amount'"),
        };
        let purchase_id = match json.get("purchase_id").and_then(serde_json::Value::as_str) {
            Some(s) if !s.is_empty() => s.to_string(),
            _ => return invalid_arg_status("purchase request requires non-empty 'purchase_id'"),
        };
        let mut request = musterbox_sdk::MintRequest::new(item_id, amount, purchase_id);
        if let Some(platform) = json.get("platform").and_then(serde_json::Value::as_str) {
            request.platform = platform.to_string();
        }
        if let Some(details) = json.get("details") {
            request.details = details.clone();
        }

        match sdk.purchase_client().mint_pin_session(&request) {
            Ok(preflight) => {
                let out = match preflight {
                    musterbox_sdk::PurchasePreflight::Ready { session } => {
                        serde_json::json!({
                            "ready": true,
                            "session": {
                                "session_id": session.session_id,
                                "session_token": session.session_token,
                                "expires_in_ms": session.expires_in_ms,
                                "env_level": session.env_level,
                            },
                        })
                    }
                    musterbox_sdk::PurchasePreflight::Blocked { level, risks } => {
                        serde_json::json!({
                            "ready": false,
                            "blocked": true,
                            "level": level,
                            "risks": risks,
                        })
                    }
                };
                let buffer =
                    leak_json_buffer(serde_json::to_string(&out).unwrap_or_default().into_bytes());
                unsafe {
                    if !out_json.is_null() {
                        *out_json = buffer;
                    }
                }
                ok_status()
            }
            Err(e) => sdk_error_to_ffi(e),
        }
    }))
}

/// Single-shot server-side PIN verification against a minted one-time session.
/// verify_json = { "session_id", "session_token", "pin", "amount",
///                 "destination_address", "idempotency_key" }.
/// On success writes a JSON buffer:
///   Valid:    { "valid": true,  "payload": {...} }
///   WrongPin: { "valid": false, "wrong_pin": true, "locked": bool, "attempts": int }
///   Failed:   { "valid": false, "failed": true, "code", "message" }
#[unsafe(no_mangle)]
pub unsafe extern "C" fn musterbox_purchase_verify(
    handle: *mut MusterBoxSdkHandle,
    verify_json: *const c_char,
    verify_len: usize,
    out_json: *mut MusterBoxBuffer,
) -> MusterBoxFfiStatus {
    catch_panic(AssertUnwindSafe(|| {
        let sdk = match sdk_ref(handle) {
            Ok(s) => s,
            Err(e) => return e,
        };
        let json_str = match c_str_to_str(verify_json, verify_len) {
            Ok(s) => s,
            Err(e) => return e,
        };
        let json: serde_json::Value = match serde_json::from_str(json_str) {
            Ok(v) => v,
            Err(e) => return invalid_arg_status(&format!("invalid verify JSON: {e}")),
        };
        let session_id = match json.get("session_id").and_then(serde_json::Value::as_str) {
            Some(s) if !s.is_empty() => s.to_string(),
            _ => return invalid_arg_status("verify requires non-empty 'session_id'"),
        };
        let session_token = match json
            .get("session_token")
            .and_then(serde_json::Value::as_str)
        {
            Some(s) => s.to_string(),
            _ => return invalid_arg_status("verify requires 'session_token'"),
        };
        let pin = match json.get("pin").and_then(serde_json::Value::as_str) {
            Some(s) if !s.is_empty() => s.to_string(),
            _ => return invalid_arg_status("verify requires non-empty 'pin'"),
        };
        let amount = match json.get("amount").and_then(serde_json::Value::as_f64) {
            Some(a) => a,
            _ => return invalid_arg_status("verify requires numeric 'amount'"),
        };
        let destination_address = match json
            .get("destination_address")
            .and_then(serde_json::Value::as_str)
        {
            Some(s) => s.to_string(),
            _ => return invalid_arg_status("verify requires 'destination_address'"),
        };
        let idempotency_key = match json
            .get("idempotency_key")
            .and_then(serde_json::Value::as_str)
        {
            Some(s) => s.to_string(),
            _ => return invalid_arg_status("verify requires 'idempotency_key'"),
        };

        let request =
            musterbox_sdk::VerifyRequest::new(amount, destination_address, idempotency_key);
        match sdk
            .purchase_client()
            .verify_pin(&session_id, &session_token, &pin, &request)
        {
            Ok(outcome) => {
                let out = match outcome {
                    musterbox_sdk::PinVerifyOutcome::Valid { payload } => {
                        serde_json::json!({ "valid": true, "payload": payload })
                    }
                    musterbox_sdk::PinVerifyOutcome::WrongPin { locked, attempts } => {
                        serde_json::json!({
                            "valid": false,
                            "wrong_pin": true,
                            "locked": locked,
                            "attempts": attempts,
                        })
                    }
                    musterbox_sdk::PinVerifyOutcome::Failed { code, message } => {
                        serde_json::json!({
                            "valid": false,
                            "failed": true,
                            "code": code,
                            "message": message,
                        })
                    }
                };
                let buffer =
                    leak_json_buffer(serde_json::to_string(&out).unwrap_or_default().into_bytes());
                unsafe {
                    if !out_json.is_null() {
                        *out_json = buffer;
                    }
                }
                ok_status()
            }
            Err(e) => sdk_error_to_ffi(e),
        }
    }))
}

/// Best-effort security-event audit report.
/// report_json = { "event_type", "details": {...} }.
/// Writes { "reported": true } on success.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn musterbox_purchase_report(
    handle: *mut MusterBoxSdkHandle,
    report_json: *const c_char,
    report_len: usize,
    out_json: *mut MusterBoxBuffer,
) -> MusterBoxFfiStatus {
    catch_panic(AssertUnwindSafe(|| {
        let sdk = match sdk_ref(handle) {
            Ok(s) => s,
            Err(e) => return e,
        };
        let json_str = match c_str_to_str(report_json, report_len) {
            Ok(s) => s,
            Err(e) => return e,
        };
        let json: serde_json::Value = match serde_json::from_str(json_str) {
            Ok(v) => v,
            Err(e) => return invalid_arg_status(&format!("invalid report JSON: {e}")),
        };
        let event_type = match json.get("event_type").and_then(serde_json::Value::as_str) {
            Some(s) if !s.is_empty() => s.to_string(),
            _ => return invalid_arg_status("report requires non-empty 'event_type'"),
        };
        let details = json
            .get("details")
            .cloned()
            .unwrap_or(serde_json::Value::Null);

        match sdk
            .purchase_client()
            .report_security_event(&event_type, details)
        {
            Ok(()) => {
                let json = serde_json::json!({ "reported": true });
                let buffer = leak_json_buffer(
                    serde_json::to_string(&json)
                        .unwrap_or_default()
                        .into_bytes(),
                );
                unsafe {
                    if !out_json.is_null() {
                        *out_json = buffer;
                    }
                }
                ok_status()
            }
            Err(e) => sdk_error_to_ffi(e),
        }
    }))
}

// ── Event Submission ─────────────────────────────────────────────────

#[unsafe(no_mangle)]
pub unsafe extern "C" fn musterbox_submit_event(
    handle: *mut MusterBoxSdkHandle,
    event_type: *const c_char,
    event_type_len: usize,
    payload: *const u8,
    payload_len: usize,
    out_event_id: *mut MusterBoxString,
) -> MusterBoxFfiStatus {
    catch_panic(AssertUnwindSafe(|| {
        let sdk = match sdk_ref(handle) {
            Ok(s) => s,
            Err(e) => return e,
        };
        let et = match c_str_to_str(event_type, event_type_len) {
            Ok(s) => s,
            Err(e) => return e,
        };
        let data = match c_buf_to_slice(payload, payload_len) {
            Ok(s) => s,
            Err(e) => return e,
        };
        match sdk.submit_event(et, data) {
            Ok(id) => {
                if !out_event_id.is_null() {
                    let cid = CString::new(id.to_string()).unwrap_or_default();
                    let len = cid.as_bytes().len();
                    unsafe {
                        *out_event_id = MusterBoxString {
                            data: cid.into_raw(),
                            length: len,
                        };
                    }
                }
                ok_status()
            }
            Err(e) => sdk_error_to_ffi(e),
        }
    }))
}

// ── Event Polling ────────────────────────────────────────────────────

#[unsafe(no_mangle)]
pub unsafe extern "C" fn musterbox_poll_event(
    handle: *mut MusterBoxSdkHandle,
    out_event_json: *mut MusterBoxBuffer,
) -> MusterBoxFfiStatus {
    catch_panic(AssertUnwindSafe(|| {
        let sdk = match sdk_ref(handle) {
            Ok(s) => s,
            Err(e) => return e,
        };
        match sdk.poll_event() {
            Some(event) => {
                let json = serde_json::to_string(&event).unwrap_or_default();
                let buffer = leak_json_buffer(json.into_bytes());
                unsafe {
                    if !out_event_json.is_null() {
                        *out_event_json = buffer;
                    }
                }
                ok_status()
            }
            None => {
                unsafe {
                    if !out_event_json.is_null() {
                        *out_event_json = MusterBoxBuffer {
                            data: ptr::null(),
                            length: 0,
                        };
                    }
                }
                ok_status()
            }
        }
    }))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn musterbox_poll_events(
    handle: *mut MusterBoxSdkHandle,
    max_events: u32,
    out_events_json: *mut MusterBoxBuffer,
) -> MusterBoxFfiStatus {
    catch_panic(AssertUnwindSafe(|| {
        let sdk = match sdk_ref(handle) {
            Ok(s) => s,
            Err(e) => return e,
        };
        let events = sdk.poll_events(max_events as usize);
        let json = serde_json::to_string(&events).unwrap_or_default();
        let buffer = leak_json_buffer(json.into_bytes());
        unsafe {
            if !out_events_json.is_null() {
                *out_events_json = buffer;
            }
        }
        ok_status()
    }))
}

// ── Manual Mode Ticking ──────────────────────────────────────────────

#[unsafe(no_mangle)]
pub unsafe extern "C" fn musterbox_tick(
    handle: *mut MusterBoxSdkHandle,
    max_commands: u32,
    max_timers: u32,
    _max_elapsed_ms: u32,
    out_tick_result_json: *mut MusterBoxBuffer,
) -> MusterBoxFfiStatus {
    catch_panic(AssertUnwindSafe(|| {
        let sdk = match sdk_ref(handle) {
            Ok(s) => s,
            Err(e) => return e,
        };
        let budget = TickBudget {
            max_commands: max_commands as usize,
            max_timers: max_timers as usize,
            max_worker_steps: 16,
            max_duration: std::time::Duration::from_millis(16),
        };
        match sdk.tick(budget) {
            Ok(result) => {
                let json = serde_json::to_string(&result).unwrap_or_default();
                let buffer = leak_json_buffer(json.into_bytes());
                unsafe {
                    if !out_tick_result_json.is_null() {
                        *out_tick_result_json = buffer;
                    }
                }
                ok_status()
            }
            Err(e) => sdk_error_to_ffi(e),
        }
    }))
}

// ── Status and Diagnostics ───────────────────────────────────────────

#[unsafe(no_mangle)]
pub unsafe extern "C" fn musterbox_get_status(
    handle: *mut MusterBoxSdkHandle,
    out_status_json: *mut MusterBoxBuffer,
) -> MusterBoxFfiStatus {
    catch_panic(AssertUnwindSafe(|| {
        let sdk = match sdk_ref(handle) {
            Ok(s) => s,
            Err(e) => return e,
        };
        let status = sdk.status();
        let json = serde_json::to_string(&status).unwrap_or_default();
        let buffer = leak_json_buffer(json.into_bytes());
        unsafe {
            if !out_status_json.is_null() {
                *out_status_json = buffer;
            }
        }
        ok_status()
    }))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn musterbox_get_diagnostics(
    handle: *mut MusterBoxSdkHandle,
    out_diagnostics_json: *mut MusterBoxBuffer,
) -> MusterBoxFfiStatus {
    catch_panic(AssertUnwindSafe(|| {
        let sdk = match sdk_ref(handle) {
            Ok(s) => s,
            Err(e) => return e,
        };
        let diag = sdk.diagnostics_json();
        let json = serde_json::to_string(&diag).unwrap_or_default();
        let buffer = leak_json_buffer(json.into_bytes());
        unsafe {
            if !out_diagnostics_json.is_null() {
                *out_diagnostics_json = buffer;
            }
        }
        ok_status()
    }))
}

// ── Memory Management ────────────────────────────────────────────────

#[unsafe(no_mangle)]
pub unsafe extern "C" fn musterbox_string_free(s: MusterBoxString) {
    if !s.data.is_null() {
        unsafe {
            let _ = CString::from_raw(s.data as *mut c_char);
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn musterbox_buffer_free(b: MusterBoxBuffer) {
    if !b.data.is_null() && b.length > 0 {
        unsafe {
            let _ = Vec::from_raw_parts(b.data as *mut u8, b.length, b.length);
        }
    }
}

// ── Tests ────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CString;

    fn create_test_config() -> CString {
        CString::new(
            r#"{
                "schema_version": 1,
                "game": {
                    "game_id": "ffi-test-game",
                    "display_name": "FFI Test",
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
                    "device_id": "ffi-test-device",
                    "clock_skew_grace_ms": 30000
                }
            }"#,
        )
        .unwrap()
    }

    fn create_sdk() -> *mut MusterBoxSdkHandle {
        let config = create_test_config();
        let mut handle: *mut MusterBoxSdkHandle = ptr::null_mut();
        let status =
            unsafe { musterbox_create(config.as_ptr(), config.as_bytes().len(), &mut handle) };
        assert_eq!(
            status.result,
            MusterBoxFfiResult::MBX_FFI_OK,
            "create failed: {:?}",
            status
        );
        handle
    }

    fn destroy_sdk(handle: *mut MusterBoxSdkHandle) {
        unsafe { musterbox_destroy(handle) }
    }

    fn free_status(status: MusterBoxFfiStatus) {
        if !status.error_message.is_null() {
            unsafe {
                let _ = CString::from_raw(status.error_message as *mut c_char);
            }
        }
    }

    #[test]
    fn abi_version_returns_valid() {
        let version = unsafe { musterbox_abi_version() };
        assert!(version > 0);
        let major = version >> 16;
        assert_eq!(major, ABI_VERSION_MAJOR);
    }

    #[test]
    fn sdk_version_returns_string() {
        let first = unsafe { musterbox_sdk_version() };
        let second = unsafe { musterbox_sdk_version() };
        assert!(!first.is_null());
        assert_eq!(first, second, "version string must be a stable static");
        let cstr = unsafe { std::ffi::CStr::from_ptr(first) };
        assert_eq!(cstr.to_str().unwrap(), SDK_VERSION);
    }

    #[test]
    fn protocol_version_returns_string() {
        let first = unsafe { musterbox_protocol_version() };
        let second = unsafe { musterbox_protocol_version() };
        assert!(!first.is_null());
        assert_eq!(first, second, "version string must be a stable static");
        let cstr = unsafe { std::ffi::CStr::from_ptr(first) };
        assert_eq!(cstr.to_str().unwrap(), "1.0");
    }

    #[test]
    fn create_and_destroy() {
        let handle = create_sdk();
        assert!(!handle.is_null());
        destroy_sdk(handle);
    }

    #[test]
    fn create_with_invalid_json() {
        let bad_json = CString::new("not json").unwrap();
        let mut handle: *mut MusterBoxSdkHandle = ptr::null_mut();
        let status =
            unsafe { musterbox_create(bad_json.as_ptr(), bad_json.as_bytes().len(), &mut handle) };
        assert_eq!(status.result, MusterBoxFfiResult::MBX_FFI_ERROR);
        assert!(handle.is_null());
        free_status(status);
    }

    #[test]
    fn create_with_null_handle() {
        let config = create_test_config();
        let status =
            unsafe { musterbox_create(config.as_ptr(), config.as_bytes().len(), ptr::null_mut()) };
        assert_eq!(status.result, MusterBoxFfiResult::MBX_FFI_NULL_HANDLE);
        free_status(status);
    }

    #[test]
    fn start_and_shutdown() {
        let handle = create_sdk();
        let status = unsafe { musterbox_start(handle) };
        assert_eq!(status.result, MusterBoxFfiResult::MBX_FFI_OK);
        let status = unsafe { musterbox_shutdown(handle, 0) };
        assert_eq!(status.result, MusterBoxFfiResult::MBX_FFI_OK);
        destroy_sdk(handle);
    }

    #[test]
    fn start_with_null_handle() {
        let status = unsafe { musterbox_start(ptr::null_mut()) };
        assert_eq!(status.result, MusterBoxFfiResult::MBX_FFI_NULL_HANDLE);
        free_status(status);
    }

    #[test]
    fn shutdown_with_null_handle() {
        let status = unsafe { musterbox_shutdown(ptr::null_mut(), 0) };
        assert_eq!(status.result, MusterBoxFfiResult::MBX_FFI_NULL_HANDLE);
        free_status(status);
    }

    #[test]
    fn invalid_shutdown_mode() {
        let handle = create_sdk();
        let status = unsafe { musterbox_shutdown(handle, 99) };
        assert_eq!(status.result, MusterBoxFfiResult::MBX_FFI_INVALID_ARGUMENT);
        free_status(status);
        destroy_sdk(handle);
    }

    #[test]
    fn submit_event() {
        let handle = create_sdk();
        unsafe { musterbox_start(handle) };
        let et = CString::new("test.event").unwrap();
        let payload = b"{}";
        let mut out_id = MusterBoxString {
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
                &mut out_id,
            )
        };
        assert_eq!(status.result, MusterBoxFfiResult::MBX_FFI_OK);
        assert!(!out_id.data.is_null());
        unsafe { musterbox_string_free(out_id) };
        unsafe { musterbox_shutdown(handle, 0) };
        destroy_sdk(handle);
    }

    #[test]
    fn poll_event_returns_ok() {
        let handle = create_sdk();
        unsafe { musterbox_start(handle) };
        let mut buf = MusterBoxBuffer {
            data: ptr::null(),
            length: 0,
        };
        let status = unsafe { musterbox_poll_event(handle, &mut buf) };
        assert_eq!(status.result, MusterBoxFfiResult::MBX_FFI_OK);
        unsafe { musterbox_buffer_free(buf) };
        unsafe { musterbox_shutdown(handle, 0) };
        destroy_sdk(handle);
    }

    #[test]
    fn get_status() {
        let handle = create_sdk();
        let mut buf = MusterBoxBuffer {
            data: ptr::null(),
            length: 0,
        };
        let status = unsafe { musterbox_get_status(handle, &mut buf) };
        assert_eq!(status.result, MusterBoxFfiResult::MBX_FFI_OK);
        assert!(!buf.data.is_null());
        unsafe { musterbox_buffer_free(buf) };
        destroy_sdk(handle);
    }

    #[test]
    fn get_diagnostics() {
        let handle = create_sdk();
        let mut buf = MusterBoxBuffer {
            data: ptr::null(),
            length: 0,
        };
        let status = unsafe { musterbox_get_diagnostics(handle, &mut buf) };
        assert_eq!(status.result, MusterBoxFfiResult::MBX_FFI_OK);
        assert!(!buf.data.is_null());
        unsafe { musterbox_buffer_free(buf) };
        destroy_sdk(handle);
    }

    #[test]
    fn authenticate() {
        let handle = create_sdk();
        unsafe { musterbox_start(handle) };
        let auth =
            CString::new(r#"{"identifier":"player@example.com","password":"hunter2"}"#).unwrap();
        let mut out_id = MusterBoxString {
            data: ptr::null(),
            length: 0,
        };
        let status = unsafe {
            musterbox_authenticate(handle, auth.as_ptr(), auth.as_bytes().len(), &mut out_id)
        };
        // The auth base URL points at an unreachable loopback port, so the real
        // login attempt must fail cleanly as a session error (no fake success).
        assert_eq!(status.result, MusterBoxFfiResult::MBX_FFI_ERROR);
        assert!(out_id.data.is_null());
        free_status(status);
        unsafe { musterbox_shutdown(handle, 0) };
        destroy_sdk(handle);
    }

    #[test]
    fn authenticate_invalid_auth_json() {
        let handle = create_sdk();
        let auth = CString::new("not json").unwrap();
        let status = unsafe {
            musterbox_authenticate(
                handle,
                auth.as_ptr(),
                auth.as_bytes().len(),
                ptr::null_mut(),
            )
        };
        assert_eq!(status.result, MusterBoxFfiResult::MBX_FFI_INVALID_ARGUMENT);
        free_status(status);
        destroy_sdk(handle);
    }

    #[test]
    fn authenticate_missing_identifier() {
        let handle = create_sdk();
        let auth = CString::new(r#"{"password":"x"}"#).unwrap();
        let status = unsafe {
            musterbox_authenticate(
                handle,
                auth.as_ptr(),
                auth.as_bytes().len(),
                ptr::null_mut(),
            )
        };
        assert_eq!(status.result, MusterBoxFfiResult::MBX_FFI_INVALID_ARGUMENT);
        free_status(status);
        destroy_sdk(handle);
    }

    #[test]
    fn authenticate_missing_password() {
        let handle = create_sdk();
        let auth = CString::new(r#"{"identifier":"player@example.com"}"#).unwrap();
        let status = unsafe {
            musterbox_authenticate(
                handle,
                auth.as_ptr(),
                auth.as_bytes().len(),
                ptr::null_mut(),
            )
        };
        assert_eq!(status.result, MusterBoxFfiResult::MBX_FFI_INVALID_ARGUMENT);
        free_status(status);
        destroy_sdk(handle);
    }

    #[test]
    fn logout() {
        let handle = create_sdk();
        unsafe { musterbox_start(handle) };
        let status = unsafe { musterbox_logout(handle) };
        assert_eq!(status.result, MusterBoxFfiResult::MBX_FFI_OK);
        unsafe { musterbox_shutdown(handle, 0) };
        destroy_sdk(handle);
    }

    #[test]
    fn tick() {
        let handle = create_sdk();
        unsafe { musterbox_start(handle) };
        let mut buf = MusterBoxBuffer {
            data: ptr::null(),
            length: 0,
        };
        let status = unsafe { musterbox_tick(handle, 10, 5, 16, &mut buf) };
        assert_eq!(status.result, MusterBoxFfiResult::MBX_FFI_OK);
        unsafe { musterbox_buffer_free(buf) };
        unsafe { musterbox_shutdown(handle, 0) };
        destroy_sdk(handle);
    }

    #[test]
    fn string_free_null() {
        let s = MusterBoxString {
            data: ptr::null(),
            length: 0,
        };
        unsafe { musterbox_string_free(s) };
    }

    #[test]
    fn buffer_free_null() {
        let b = MusterBoxBuffer {
            data: ptr::null(),
            length: 0,
        };
        unsafe { musterbox_buffer_free(b) };
    }

    #[test]
    fn ffi_error_codes_are_distinct() {
        let codes = [
            MusterBoxFfiResult::MBX_FFI_OK,
            MusterBoxFfiResult::MBX_FFI_ERROR,
            MusterBoxFfiResult::MBX_FFI_NULL_HANDLE,
            MusterBoxFfiResult::MBX_FFI_INVALID_ARGUMENT,
            MusterBoxFfiResult::MBX_FFI_PANIC_CAUGHT,
        ];
        let values: Vec<i32> = codes.iter().map(|c| *c as i32).collect();
        let unique: std::collections::HashSet<i32> = values.iter().copied().collect();
        assert_eq!(values.len(), unique.len());
    }

    #[test]
    fn poll_events_returns_ok() {
        let handle = create_sdk();
        unsafe { musterbox_start(handle) };
        let mut buf = MusterBoxBuffer {
            data: ptr::null(),
            length: 0,
        };
        let status = unsafe { musterbox_poll_events(handle, 10, &mut buf) };
        assert_eq!(status.result, MusterBoxFfiResult::MBX_FFI_OK);
        unsafe { musterbox_buffer_free(buf) };
        unsafe { musterbox_shutdown(handle, 0) };
        destroy_sdk(handle);
    }

    #[test]
    fn refresh_session_without_session_returns_not_refreshed() {
        let handle = create_sdk();
        let mut buf = MusterBoxBuffer {
            data: ptr::null(),
            length: 0,
        };
        // No session: the SDK short-circuits to Ok(false) without any network.
        let status = unsafe { musterbox_refresh_session(handle, &mut buf) };
        assert_eq!(status.result, MusterBoxFfiResult::MBX_FFI_OK);
        assert!(!buf.data.is_null());
        let json = unsafe {
            std::str::from_utf8(std::slice::from_raw_parts(buf.data, buf.length)).unwrap()
        };
        assert!(json.contains("\"refreshed\":false"), "got {json}");
        unsafe { musterbox_buffer_free(buf) };
        destroy_sdk(handle);
    }

    #[test]
    fn refresh_session_with_null_handle() {
        let status = unsafe { musterbox_refresh_session(ptr::null_mut(), ptr::null_mut()) };
        assert_eq!(status.result, MusterBoxFfiResult::MBX_FFI_NULL_HANDLE);
        free_status(status);
    }

    #[test]
    fn get_session_status_returns_sdk_state() {
        let handle = create_sdk();
        let mut buf = MusterBoxBuffer {
            data: ptr::null(),
            length: 0,
        };
        let status = unsafe { musterbox_get_session_status(handle, &mut buf) };
        assert_eq!(status.result, MusterBoxFfiResult::MBX_FFI_OK);
        assert!(!buf.data.is_null());
        let json = unsafe {
            std::str::from_utf8(std::slice::from_raw_parts(buf.data, buf.length)).unwrap()
        };
        assert!(json.contains("\"authenticated\":false"), "got {json}");
        assert!(json.contains("\"game_id\""), "got {json}");
        // No token may ever cross the ABI (ADR-082): the only permitted
        // mention is the `has_valid_token` boolean flag.
        assert!(
            !json.contains("access_token") && !json.contains("refresh_token"),
            "token value leaked: {json}"
        );
        unsafe { musterbox_buffer_free(buf) };
        destroy_sdk(handle);
    }

    #[test]
    fn purchase_request_invalid_json() {
        let handle = create_sdk();
        let req = CString::new("not json").unwrap();
        let status = unsafe {
            musterbox_purchase_request(handle, req.as_ptr(), req.as_bytes().len(), ptr::null_mut())
        };
        assert_eq!(status.result, MusterBoxFfiResult::MBX_FFI_INVALID_ARGUMENT);
        free_status(status);
        destroy_sdk(handle);
    }

    #[test]
    fn purchase_request_missing_item_id() {
        let handle = create_sdk();
        let req = CString::new(r#"{"amount":1.5,"purchase_id":"p-1"}"#).unwrap();
        let status = unsafe {
            musterbox_purchase_request(handle, req.as_ptr(), req.as_bytes().len(), ptr::null_mut())
        };
        assert_eq!(status.result, MusterBoxFfiResult::MBX_FFI_INVALID_ARGUMENT);
        free_status(status);
        destroy_sdk(handle);
    }

    #[test]
    fn purchase_request_without_session_is_not_fabricated() {
        let handle = create_sdk();
        unsafe { musterbox_start(handle) };
        let req = CString::new(r#"{"item_id":"item-1","amount":1.5,"purchase_id":"p-1"}"#).unwrap();
        let mut buf = MusterBoxBuffer {
            data: ptr::null(),
            length: 0,
        };
        let status = unsafe {
            musterbox_purchase_request(handle, req.as_ptr(), req.as_bytes().len(), &mut buf)
        };
        // Session-backed client has no credentials: the SDK must fail honestly
        // (SessionNotAuthenticated) rather than fabricate a PIN session.
        assert_eq!(status.result, MusterBoxFfiResult::MBX_FFI_ERROR);
        assert_eq!(status.error_code, 8, "expected SessionNotAuthenticated");
        assert!(buf.data.is_null());
        free_status(status);
        unsafe { musterbox_shutdown(handle, 0) };
        destroy_sdk(handle);
    }

    #[test]
    fn purchase_verify_invalid_json() {
        let handle = create_sdk();
        let req = CString::new("nope").unwrap();
        let status = unsafe {
            musterbox_purchase_verify(handle, req.as_ptr(), req.as_bytes().len(), ptr::null_mut())
        };
        assert_eq!(status.result, MusterBoxFfiResult::MBX_FFI_INVALID_ARGUMENT);
        free_status(status);
        destroy_sdk(handle);
    }

    #[test]
    fn purchase_verify_missing_session_id() {
        let handle = create_sdk();
        let req = CString::new(
            r#"{"session_token":"t","pin":"1234","amount":1,"destination_address":"0x1","idempotency_key":"k"}"#,
        )
        .unwrap();
        let status = unsafe {
            musterbox_purchase_verify(handle, req.as_ptr(), req.as_bytes().len(), ptr::null_mut())
        };
        assert_eq!(status.result, MusterBoxFfiResult::MBX_FFI_INVALID_ARGUMENT);
        free_status(status);
        destroy_sdk(handle);
    }

    #[test]
    fn purchase_report_invalid_json() {
        let handle = create_sdk();
        let req = CString::new("{}").unwrap();
        let status = unsafe {
            musterbox_purchase_report(handle, req.as_ptr(), req.as_bytes().len(), ptr::null_mut())
        };
        assert_eq!(status.result, MusterBoxFfiResult::MBX_FFI_INVALID_ARGUMENT);
        free_status(status);
        destroy_sdk(handle);
    }
}
