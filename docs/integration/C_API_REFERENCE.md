# C API Reference

## Types

```c
typedef void* MusterBoxSdkHandle;
typedef int32_t MusterBoxFfiStatus;

typedef struct {
    const char* data;
    size_t len;
} MusterBoxString;

typedef struct {
    const uint8_t* data;
    size_t len;
} MusterBoxBuffer;
```

## Status codes

```c
#define MBX_FFI_OK               0
#define MBX_FFI_ERROR            1
#define MBX_FFI_NULL_HANDLE      2
#define MBX_FFI_INVALID_ARGUMENT 3
#define MBX_FFI_PANIC_CAUGHT     4
```

## Functions

### Lifecycle

| Function | Signature | Description |
|---|---|---|
| `musterbox_create` | `(const char* config_json) → MusterBoxSdkHandle*` | Create SDK from JSON config |
| `musterbox_start` | `(MusterBoxSdkHandle*) → MusterBoxFfiStatus` | Start SDK |
| `musterbox_shutdown` | `(MusterBoxSdkHandle*, int32_t mode) → MusterBoxFfiStatus` | Shutdown (0=graceful, 1=forced) |
| `musterbox_destroy` | `(MusterBoxSdkHandle*) → MusterBoxFfiStatus` | Destroy handle and free memory |

### Authentication

| Function | Signature | Description |
|---|---|---|
| `musterbox_authenticate` | `(MusterBoxSdkHandle*, const char* token, size_t len) → MusterBoxFfiStatus` | Set auth token |
| `musterbox_logout` | `(MusterBoxSdkHandle*) → MusterBoxFfiStatus` | Clear auth state |

### Events

| Function | Signature | Description |
|---|---|---|
| `musterbox_submit_event` | `(MusterBoxSdkHandle*, const char* ty, size_t ty_len, const uint8_t* payload, size_t payload_len) → MusterBoxFfiStatus` | Submit an event |
| `musterbox_poll_event` | `(MusterBoxSdkHandle*, MusterBoxString* out) → MusterBoxFfiStatus` | Poll single event |
| `musterbox_poll_events` | `(MusterBoxSdkHandle*, MusterBoxBuffer* out) → MusterBoxFfiStatus` | Poll all pending events |

### Tick

| Function | Signature | Description |
|---|---|---|
| `musterbox_tick` | `(MusterBoxSdkHandle*, uint64_t budget_us) → MusterBoxFfiStatus` | Advance tick |

### Status

| Function | Signature | Description |
|---|---|---|
| `musterbox_get_status` | `(MusterBoxSdkHandle*, MusterBoxString* out) → MusterBoxFfiStatus` | Get status as JSON |
| `musterbox_get_diagnostics` | `(MusterBoxSdkHandle*, MusterBoxString* out) → MusterBoxFfiStatus` | Get diagnostics as JSON |

### Memory

| Function | Signature | Description |
|---|---|---|
| `musterbox_string_free` | `(MusterBoxString* s)` | Free string returned by FFI |
| `musterbox_buffer_free` | `(MusterBoxBuffer* b)` | Free buffer returned by FFI |

### Version

| Function | Signature | Description |
|---|---|---|
| `musterbox_abi_version` | `() → uint32_t` | Packed ABI version |
| `musterbox_sdk_version` | `() → const char*` | SDK version string |
| `musterbox_protocol_version` | `() → const char*` | Protocol version string |

## Memory ownership

- `musterbox_create` → caller owns handle, must call `musterbox_destroy`.
- `musterbox_string_free` / `musterbox_buffer_free` → caller frees returned data.
- All other parameters are borrowed; caller retains ownership.
