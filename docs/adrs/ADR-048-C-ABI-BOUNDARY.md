# ADR-048: C ABI Boundary (FFI)

## Status

Accepted

## Context

The SDK must be callable from non-Rust languages (C++, C#, Unity, Unreal Engine) via a stable C ABI. This requires a carefully designed FFI layer that is safe, versioned, and idiomatic for C consumers.

## Decision

The `musterbox-ffi` crate provides a C ABI surface with these design principles:

1. **Opaque handles**: All SDK instances are referenced via `*mut MusterBoxSdkHandle` (a void pointer).
2. **Fixed-width types**: `i32`, `u64`, `*const c_char`, `size_t` are used consistently.
3. **Result codes**: Every function returns `MusterBoxFfiStatus` (i32 enum) — never panics.
4. **Panic containment**: All extern functions wrap their body in `std::panic::catch_unwind` with `AssertUnwindSafe`.
5. **Explicit memory ownership**: Documentation and naming clarify who owns allocated memory.
6. **ABI versioning**: `musterbox_abi_version()` returns a packed u32 (`major << 16 | minor << 8 | patch`).
7. **Null safety**: All pointer parameters are checked for null before dereference.

### Function categories

| Category | Functions |
|---|---|
| Lifecycle | musterbox_create, musterbox_start, musterbox_shutdown, musterbox_destroy |
| Auth | musterbox_authenticate, musterbox_logout |
| Events | musterbox_submit_event, musterbox_poll_event, musterbox_poll_events |
| Tick | musterbox_tick |
| Status | musterbox_get_status, musterbox_get_diagnostics |
| Memory | musterbox_string_free, musterbox_buffer_free |
| Version | musterbox_abi_version, musterbox_sdk_version, musterbox_protocol_version |

### Error codes

| Code | Meaning |
|---|---|---|
| MBX_FFI_OK (0) | Success |
| MBX_FFI_ERROR (1) | Generic SDK error |
| MBX_FFI_NULL_HANDLE (2) | Null pointer passed where handle expected |
| MBX_FFI_INVALID_ARGUMENT (3) | Invalid argument value |
| MBX_FFI_PANIC_CAUGHT (4) | Rust panic was caught |

### Auth boundary (since 22C)

`musterbox_authenticate` takes a credentials JSON payload
(`{"identifier": "...", "password": "..."}`) and returns the SDK session id via
`MusterBoxString`. The FFI boundary **never** carries tokens: the SDK owns the
session/token lifecycle (refresh, logout, expiry). Hosts only hand over
credentials and read back a session id. ABI version moved to **1.1.0**
(`0x00010100`) for the signature change. See ADR-082 for the SDK-side flow.

## Consequences

- Stable ABI that will not change between minor versions.
- Safe for C callers — no undefined behavior possible from the FFI boundary.
- Slight overhead from `catch_unwind` and handle indirection (negligible in practice).
- Each extern function is a thin wrapper (typically 5–15 lines), making auditing easy.
- New Rust SDK methods require corresponding FFI wrappers.

## Alternatives Considered

- **Direct Rust ABI export**: Not stable across Rust versions; cannot be consumed by C/C++.
- **C++ header generation (cbindgen)**: Useful but not a design distinction; cbindgen can be layered on top.
- **Error return via out-parameter**: More complex; return codes are simpler and sufficient.
