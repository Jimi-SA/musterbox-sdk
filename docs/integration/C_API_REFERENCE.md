# C API Reference

## Overview

The MusterBox C ABI is provided by the `musterbox-ffi` crate and exported as
`libmusterbox_ffi` (cdylib/staticlib). The authoritative declaration lives in
`include/musterbox_ffi.h`. ABI version: **1.2.0** (see
`MBX_ABI_VERSION_MAJOR/MINOR/PATCH` and `musterbox_abi_version()`).

All functions are `extern "C"` and panic-safe: a panic caught at the boundary
returns `MBX_FFI_PANIC_CAUGHT`.

## Types

```c
/* Result codes */
enum MusterBoxFfiResult {
    MBX_FFI_OK = 0,
    MBX_FFI_ERROR = 1,            /* recoverable SDK error */
    MBX_FFI_NULL_HANDLE = 2,      /* null handle/output pointer */
    MBX_FFI_INVALID_ARGUMENT = 3, /* malformed input */
    MBX_FFI_PANIC_CAUGHT = 4
};

/* Status returned (by value) by every fallible call */
typedef struct MusterBoxFfiStatus {
    enum MusterBoxFfiResult result;
    uint32_t error_code;        /* SDK error code when result != OK */
    const char *error_message;  /* heap string; free with musterbox_string_free */
} MusterBoxFfiStatus;

typedef struct MusterBoxSdkHandle MusterBoxSdkHandle; /* opaque */

typedef struct MusterBoxString { const char *data; size_t length; } MusterBoxString;
typedef struct MusterBoxBuffer { const uint8_t *data; size_t length; } MusterBoxBuffer;
```

## Functions

### Version

| Function | Signature | Returns |
|---|---|---|
| `musterbox_abi_version` | `uint32_t(void)` | `(major << 16) \| (minor << 8) \| patch`; currently `0x010100` |
| `musterbox_sdk_version` | `const char *(void)` | SDK version (`"1.0.0"`); static, never free |
| `musterbox_protocol_version` | `const char *(void)` | Protocol version (`"1.0"`); static, never free |

### Environment integrity

| Function | Signature | Notes |
|---|---|---|
| `musterbox_check_environment_integrity` | `(MusterBoxBuffer *out_json) → MusterBoxFfiStatus` | Writes JSON `{ok, level, platform, sdk_version, risks[]}` |

### Lifecycle

| Function | Signature | Notes |
|---|---|---|
| `musterbox_create` | `(const char *config_json, size_t config_len, MusterBoxSdkHandle **out_handle)` | Config is JSON; on success the caller owns `*out_handle` |
| `musterbox_start` | `(MusterBoxSdkHandle*)` | Starts the runtime (threaded mode) |
| `musterbox_shutdown` | `(MusterBoxSdkHandle*, uint32_t shutdown_mode)` | `0` = Graceful, `1` = Immediate; invalid mode → `MBX_FFI_INVALID_ARGUMENT` |
| `musterbox_destroy` | `(MusterBoxSdkHandle*)` | Frees the handle; returns `void`; no-op on `NULL` |

### Session

| Function | Signature | Notes |
|---|---|---|
| `musterbox_authenticate` | `(handle, const char *auth_json, size_t auth_json_len, MusterBoxString *out_session_id)` | `auth_json = {"identifier": "...", "password": "..."}`; on success writes the SDK session id |
| `musterbox_refresh_session` | `(handle, MusterBoxBuffer *out_session_json)` | ABI 1.2.0; forces a token refresh; writes `{"refreshed": true\|false}` |
| `musterbox_get_session_status` | `(handle, MusterBoxBuffer *out_status_json)` | ABI 1.2.0; session status without full diagnostics |
| `musterbox_logout` | `(MusterBoxSdkHandle*)` | Clears session/auth state |

> The SDK owns the full session/token lifecycle. Hosts must not read, store, or
> send tokens themselves; refresh and logout are driven through the SDK.

### Event submission

| Function | Signature | Notes |
|---|---|---|
| `musterbox_submit_event` | `(handle, const char *event_type, size_t event_type_len, const uint8_t *payload, size_t payload_len, MusterBoxString *out_event_id)` | Writes the assigned event id |

### Event polling

| Function | Signature | Notes |
|---|---|---|
| `musterbox_poll_event` | `(handle, MusterBoxBuffer *out_event_json)` | One event, or zero-length buffer when empty |
| `musterbox_poll_events` | `(handle, uint32_t max_events, MusterBoxBuffer *out_events_json)` | JSON array of up to `max_events` events |

Events are delivered by **polling**; there is no callback API. Engine adapters
poll once per frame.

### Manual-mode ticking

| Function | Signature | Notes |
|---|---|---|
| `musterbox_tick` | `(handle, uint32_t max_commands, uint32_t max_timers, uint32_t max_elapsed_ms, MusterBoxBuffer *out_tick_result_json)` | Advances the runtime in manual (host-driven) mode; `max_elapsed_ms` is reserved |

### Status and diagnostics

| Function | Signature | Notes |
|---|---|---|
| `musterbox_get_status` | `(handle, MusterBoxBuffer *out_status_json)` | `{lifecycle, session_authenticated, queue_depth, ...}` |
| `musterbox_get_diagnostics` | `(handle, MusterBoxBuffer *out_diagnostics_json)` | Redacted diagnostics |

### Purchase relays (ABI 1.2.0)

| Function | Signature | Notes |
|---|---|---|
| `musterbox_purchase_request` | `(handle, const char *request_json, size_t request_len, MusterBoxBuffer *out_json)` | `request_json = {"purchase_id", "item_id", "amount", ...}`; returns the backend purchase request result |
| `musterbox_purchase_verify` | `(handle, const char *verify_json, size_t verify_len, MusterBoxBuffer *out_json)` | Verifies a purchase receipt/status with the backend |
| `musterbox_purchase_report` | `(handle, const char *report_json, size_t report_len, MusterBoxBuffer *out_json)` | Reports a purchase outcome to the backend |

### Memory management

| Function | Signature |
|---|---|
| `musterbox_string_free` | `(MusterBoxString s)` |
| `musterbox_buffer_free` | `(MusterBoxBuffer b)` |

## Memory ownership

- `musterbox_create` → caller owns the handle; must call `musterbox_destroy`.
- Strings/buffers written through `*out_*` parameters are owned by the caller;
  free with `musterbox_string_free` / `musterbox_buffer_free`.
- `error_message` in `MusterBoxFfiStatus` is a heap string; free it the same
  way (`{s.data, strlen(s.data)}` → `musterbox_string_free`).
- Version strings are process-lifetime statics; never free them.
- All other parameters are borrowed; the caller retains ownership.

## Minimal C Example

```c
#include "musterbox_ffi.h"
#include <string.h>

int main(void) {
    MusterBoxSdkHandle *h = NULL;
    MusterBoxFfiStatus st;

    const char *cfg = "{ \"game\": { \"game_id\": \"mygame\", \"environment\": \"sandbox\" }, ... }";
    st = musterbox_create(cfg, strlen(cfg), &h);
    if (st.result != MBX_FFI_OK) return 1;

    musterbox_start(h);
    musterbox_submit_event(h, "game.score", 10, (const uint8_t*)"{\"s\":100}", 8, NULL);
    musterbox_shutdown(h, 0);
    musterbox_destroy(h);
    return 0;
}
```

Link against `libmusterbox_ffi`:

```bash
cc app.c -lmusterbox_ffi -o app
```

## Error Codes

- **FFI result codes** — `MBX_FFI_OK/ERROR/NULL_HANDLE/INVALID_ARGUMENT/PANIC_CAUGHT` above.
- **SDK error codes** (`error_code`): `1` InitializationFailed, `2` NotRunning,
  `3` AlreadyRunning, `4` InvalidConfig, `5` PipelineFull, `6` ShutdownTimeout,
  `8` SessionNotAuthenticated, `9` EventTooLarge, `10` InvalidEventPayload,
  `11` ManualTickRequired, `20` SessionError, `30` ProtocolError, `99` Internal.
  `error_code` `6` is also used by `musterbox_create` for JSON/validation errors.
- **Lifecycle error codes** (`musterbox_shutdown`): `10` invalid mode.

## Configuration

The config passed to `musterbox_create` is the JSON serialization of the SDK
config (see `docs/configuration/` and `musterbox config schema`). The FFI test
config in `crates/musterbox-ffi/src/lib.rs` (§ Tests) is a complete example.

## Related

- `docs/architecture/SDK_ARCHITECTURE_CONTRACT.md` — boundary rules for the C ABI
- ADR-048 (C ABI boundary), ADR-049 (opaque handle pattern),
  ADR-050 (panic containment), ADR-051 (version negotiation)
