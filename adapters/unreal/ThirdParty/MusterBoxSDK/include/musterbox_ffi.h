/*
 * musterbox_ffi.h — MusterBox SDK C ABI
 *
 * The stable, engine-agnostic C interface to the MusterBox SDK core.
 * ABI version: 1.2.0  (see MBX_ABI_VERSION_MAJOR/MINOR/PATCH)
 *
 * Memory rules:
 *   - musterbox_create: caller owns the returned handle; release with
 *     musterbox_destroy.
 *   - Strings/buffers written through *_out_* pointers are owned by the
 *     caller; release with musterbox_string_free / musterbox_buffer_free.
 *   - musterbox_sdk_version / musterbox_protocol_version return stable
 *     process-lifetime static strings; never free them.
 *   - All other parameters are borrowed; the caller retains ownership.
 *
 * Error_message in MusterBoxFfiStatus is a heap string; free it with
 * musterbox_string_free (free_message in the example below).
 */

#ifndef MUSTERBOX_FFI_H
#define MUSTERBOX_FFI_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* ── ABI version ─────────────────────────────────────────────────────────── */

#define MBX_ABI_VERSION_MAJOR 1
#define MBX_ABI_VERSION_MINOR 2
#define MBX_ABI_VERSION_PATCH 0

/* Result codes. Returned in MusterBoxFfiStatus.result. */
enum MusterBoxFfiResult {
    MBX_FFI_OK = 0,               /* success */
    MBX_FFI_ERROR = 1,            /* recoverable SDK error; see error_code/message */
    MBX_FFI_NULL_HANDLE = 2,      /* null handle or required output pointer */
    MBX_FFI_INVALID_ARGUMENT = 3, /* malformed input */
    MBX_FFI_PANIC_CAUGHT = 4      /* panic caught at the FFI boundary */
};

/* Status returned (by value) by every fallible call. */
typedef struct MusterBoxFfiStatus {
    enum MusterBoxFfiResult result; /* MBX_FFI_OK on success */
    uint32_t error_code;            /* SDK error code when result != OK (0 = none) */
    const char *error_message;      /* heap string; free with musterbox_string_free */
} MusterBoxFfiStatus;

/* Opaque SDK handle. Created by musterbox_create. */
typedef struct MusterBoxSdkHandle MusterBoxSdkHandle;

/* Heap string returned through an out parameter. Free with musterbox_string_free. */
typedef struct MusterBoxString {
    const char *data;
    size_t length;
} MusterBoxString;

/* Heap byte buffer returned through an out parameter. Free with musterbox_buffer_free. */
typedef struct MusterBoxBuffer {
    const uint8_t *data;
    size_t length;
} MusterBoxBuffer;

/* ── Version ─────────────────────────────────────────────────────────────── */

/* Packed ABI version: (major << 16) | (minor << 8) | patch. Static value. */
uint32_t musterbox_abi_version(void);

/* SDK version string ("1.0.0"). Static; do not free. */
const char *musterbox_sdk_version(void);

/* Protocol version string ("1.0"). Static; do not free. */
const char *musterbox_protocol_version(void);

/* ── Environment integrity ───────────────────────────────────────────────── */

/* Assess host environment for conditions that make protected PIN entry
 * untrustworthy. On success writes JSON into *out_json:
 *   { "ok": bool, "level": "SAFE"|"WARN"|"COMPROMISED",
 *     "platform": "...", "sdk_version": "...",
 *     "risks": [ { "name", "detail", "supported", "detected" } ] } */
MusterBoxFfiStatus musterbox_check_environment_integrity(MusterBoxBuffer *out_json);

/* ── Lifecycle ───────────────────────────────────────────────────────────── */

/* Create an SDK instance from a JSON config string.
 * On success writes a new handle into *out_handle (caller owns it). */
MusterBoxFfiStatus musterbox_create(const char *config_json, size_t config_len,
                                    MusterBoxSdkHandle **out_handle);

/* Start the SDK (initiates background runtime for threaded mode). */
MusterBoxFfiStatus musterbox_start(MusterBoxSdkHandle *handle);

/* Shutdown. shutdown_mode: 0 = Graceful, 1 = Immediate. */
MusterBoxFfiStatus musterbox_shutdown(MusterBoxSdkHandle *handle, uint32_t shutdown_mode);

/* Destroy the handle and free owned memory. No-op on NULL. */
void musterbox_destroy(MusterBoxSdkHandle *handle);

/* ── Session ─────────────────────────────────────────────────────────────── */

/* Authenticate against the backend. auth_json = {"identifier": "...", "password": "..."}.
 * On success writes the SDK session id (owned string) into *out_session_id. */
MusterBoxFfiStatus musterbox_authenticate(MusterBoxSdkHandle *handle,
                                          const char *auth_json, size_t auth_json_len,
                                          MusterBoxString *out_session_id);

/* Log out and clear session/auth state. */
MusterBoxFfiStatus musterbox_logout(MusterBoxSdkHandle *handle);

/* Refresh the stored session when near expiry (ABI 1.2.0). Writes a JSON
 * buffer: { "refreshed": bool }. "false" means the caller should re-authenticate. */
MusterBoxFfiStatus musterbox_refresh_session(MusterBoxSdkHandle *handle,
                                             MusterBoxBuffer *out_json);

/* Current SDK session status as JSON (ABI 1.2.0). No tokens cross the ABI:
 * { "authenticated": bool, "has_valid_token": bool,
 *   "game_id": string, "session_id": string } */
MusterBoxFfiStatus musterbox_get_session_status(MusterBoxSdkHandle *handle,
                                                MusterBoxBuffer *out_json);

/* ── Purchases (ABI 1.2.0) ─────────────────────────────────────────────── */

/* Secure-purchase pre-flight: environment integrity + one-time PIN session
 * mint. request_json = { "item_id", "amount", "purchase_id",
 *                         "platform"?, "details"? }.
 * Writes { "ready": true, "session": {...} } or
 *         { "ready": false, "blocked": true, "level", "risks": [...] }. */
MusterBoxFfiStatus musterbox_purchase_request(MusterBoxSdkHandle *handle,
                                              const char *request_json, size_t request_len,
                                              MusterBoxBuffer *out_json);

/* Single-shot server-side PIN verification. verify_json =
 * { "session_id", "session_token", "pin", "amount",
 *   "destination_address", "idempotency_key" }.
 * Writes { "valid": true, "payload": {...} } or
 *         { "valid": false, "wrong_pin": true, "locked", "attempts" } or
 *         { "valid": false, "failed": true, "code", "message" }. */
MusterBoxFfiStatus musterbox_purchase_verify(MusterBoxSdkHandle *handle,
                                             const char *verify_json, size_t verify_len,
                                             MusterBoxBuffer *out_json);

/* Best-effort security-event audit report. report_json =
 * { "event_type", "details": {...} }. Writes { "reported": true }. */
MusterBoxFfiStatus musterbox_purchase_report(MusterBoxSdkHandle *handle,
                                             const char *report_json, size_t report_len,
                                             MusterBoxBuffer *out_json);

/* ── Event submission ────────────────────────────────────────────────────── */

/* Submit a telemetry/game event. payload is arbitrary bytes; on success writes
 * the assigned event id (owned string) into *out_event_id. */
MusterBoxFfiStatus musterbox_submit_event(MusterBoxSdkHandle *handle,
                                          const char *event_type, size_t event_type_len,
                                          const uint8_t *payload, size_t payload_len,
                                          MusterBoxString *out_event_id);

/* ── Event polling ───────────────────────────────────────────────────────── */

/* Poll a single event. Writes an owned JSON buffer into *out_event_json, or a
 * zero-length buffer when the queue is empty. */
MusterBoxFfiStatus musterbox_poll_event(MusterBoxSdkHandle *handle,
                                        MusterBoxBuffer *out_event_json);

/* Poll up to max_events events. Writes an owned JSON array buffer into
 * *out_events_json. */
MusterBoxFfiStatus musterbox_poll_events(MusterBoxSdkHandle *handle, uint32_t max_events,
                                         MusterBoxBuffer *out_events_json);

/* ── Manual mode ticking ─────────────────────────────────────────────────── */

/* Advance the runtime for manual (host-driven) mode. max_elapsed_ms is
 * reserved. Writes a JSON TickResult into *out_tick_result_json. */
MusterBoxFfiStatus musterbox_tick(MusterBoxSdkHandle *handle,
                                  uint32_t max_commands, uint32_t max_timers,
                                  uint32_t max_elapsed_ms,
                                  MusterBoxBuffer *out_tick_result_json);

/* ── Status and diagnostics ──────────────────────────────────────────────── */

/* Current SDK status as JSON (lifecycle, session state, queue depths). */
MusterBoxFfiStatus musterbox_get_status(MusterBoxSdkHandle *handle,
                                        MusterBoxBuffer *out_status_json);

/* SDK diagnostics as JSON (redacted). */
MusterBoxFfiStatus musterbox_get_diagnostics(MusterBoxSdkHandle *handle,
                                             MusterBoxBuffer *out_diagnostics_json);

/* ── Memory management ───────────────────────────────────────────────────── */

/* Free an owned MusterBoxString returned by the ABI. No-op on empty struct. */
void musterbox_string_free(MusterBoxString s);

/* Free an owned MusterBoxBuffer returned by the ABI. No-op on empty struct. */
void musterbox_buffer_free(MusterBoxBuffer b);

#ifdef __cplusplus
} /* extern "C" */
#endif

#endif /* MUSTERBOX_FFI_H */
