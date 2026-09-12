# MusterBox Unity ABI Guide

This document is the authoritative contract between the MusterBox C ABI
(`crates/musterbox-ffi`) and the Unity adapter (`adapters/unity`). Unity is the
only adapter that talks to the SDK over the C ABI — the Godot adapter links the
Rust crate directly — so this file doubles as the mirror for the C-ABI surface.

Per ADR-081, responsibilities are split:

- **SDK** (`musterbox-sdk`) owns all business logic.
- **FFI** (`musterbox-ffi`) owns the stable C ABI: opaque handles, panic
  containment, ownership, and error reporting.
- **Unity** owns nothing but P/Invoke declarations and marshaling.

Unity must never implement logic itself; it only translates. Every declaration
in `Runtime/NativeBindings.cs` must mirror a function in
`crates/musterbox-ffi/src/lib.rs`.

---

## 1. ABI Version

| Constant | Value | Source |
|---|---|---|
| `ABI_VERSION_MAJOR` | 1 | `crates/musterbox-ffi/src/lib.rs` |
| `ABI_VERSION_MINOR` | 2 | same |
| `ABI_VERSION_PATCH` | 0 | same |
| `musterbox_abi_version()` | `0x00010200` | `(MAJOR<<16)\|(MINOR<<8)\|PATCH` |
| `MusterBoxAbi.Version` (Unity) | `0x00010200` | `Runtime/NativeTypes.cs` |
| `dist/compatibility-manifest.json` `ffi_abi_version` | `"1.2.0"` | dist artifact |

`MusterBoxSdk.Initialize` calls `musterbox_abi_version()` **before** creating the
SDK and refuses to proceed on mismatch. If the plugin is missing entirely, the
call throws and a clear error is logged.

`musterbox_sdk_version()` returns the workspace crate version `1.0.0`,
matching `package.json` and the compatibility manifest — verified at runtime
via `scripts/check-abi-symbols.sh` and the FFI `abi_contract` tests.

## 2. The 18-Export Contract

Every export, its Rust signature, and the Unity binding. "Owner" says which side
allocates the returned memory; see §4 for who frees it.

| # | Export | Rust signature | Unity binding | Owner |
|---|---|---|---|---|
| 1 | `musterbox_abi_version` | `() -> u32` | `uint` | — |
| 2 | `musterbox_sdk_version` | `() -> *const c_char` | `IntPtr` | static |
| 3 | `musterbox_protocol_version` | `() -> *const c_char` | `IntPtr` | static |
| 4 | `musterbox_check_environment_integrity` | `(*mut MusterBoxBuffer) -> MusterBoxFfiStatus` | `out MusterBoxBuffer` | FFI (buffer) |
| 5 | `musterbox_create` | `(config_json, config_len, out_handle) -> Status` | `(string, UIntPtr, out IntPtr)` | FFI (handle) |
| 6 | `musterbox_start` | `(handle) -> Status` | `(IntPtr)` | — |
| 7 | `musterbox_shutdown` | `(handle, shutdown_mode: u32) -> Status` | `(IntPtr, uint)` | — |
| 8 | `musterbox_destroy` | `(handle) -> ()` | `(IntPtr) void` | Unity (frees) |
| 9 | `musterbox_authenticate` | `(handle, auth_json, auth_json_len, out_session_id) -> Status` | 4-arg | FFI (string) |
| 10 | `musterbox_logout` | `(handle) -> Status` | `(IntPtr)` | — |
| 11 | `musterbox_submit_event` | `(handle, event_type, type_len, payload, payload_len, out_event_id) -> Status` | 6-arg | FFI (string) |
| 12 | `musterbox_poll_event` | `(handle, out_event_json) -> Status` | `(IntPtr, out MusterBoxBuffer)` | FFI (buffer) |
| 13 | `musterbox_poll_events` | `(handle, max_events, out_events_json) -> Status` | `(IntPtr, uint, out MusterBoxBuffer)` | FFI (buffer) |
| 14 | `musterbox_tick` | `(handle, max_commands, max_timers, max_elapsed_ms, out_tick_result) -> Status` | 5-arg | FFI (buffer) |
| 15 | `musterbox_get_status` | `(handle, out_status_json) -> Status` | `(IntPtr, out MusterBoxBuffer)` | FFI (buffer) |
| 16 | `musterbox_get_diagnostics` | `(handle, out_diagnostics_json) -> Status` | `(IntPtr, out MusterBoxBuffer)` | FFI (buffer) |
| 17 | `musterbox_string_free` | `(MusterBoxString)` | `(MusterBoxString) void` | — |
| 18 | `musterbox_buffer_free` | `(MusterBoxBuffer)` | `(MusterBoxBuffer) void` | — |

All 18 are `#[unsafe(no_mangle)] pub unsafe extern "C"`, returned by value, Cdecl.
`scripts/check-abi-symbols.sh` verifies the symbol set against any built artifact.

## 3. Types & Layout

Rust (`repr(C)`) ↔ Unity (`StructLayout(LayoutKind.Sequential)`), 64-bit:

| Type | Rust | Unity | Size (64-bit) |
|---|---|---|---|
| `MusterBoxString` | `{ *const c_char data; usize length }` | `{ IntPtr Data; UIntPtr Length }` | 16 |
| `MusterBoxBuffer` | `{ *const u8 data; usize length }` | `{ IntPtr Data; UIntPtr Length }` | 16 |
| `MusterBoxFfiStatus` | `{ MusterBoxFfiResult result; u32 error_code; *const c_char error_message }` | `{ MusterBoxFfiResult Result; uint ErrorCode; IntPtr ErrorMessage }` | 16 |
| `MusterBoxFfiResult` | `MBX_FFI_OK=0, ERROR=1, NULL_HANDLE=2, INVALID_ARGUMENT=3, PANIC_CAUGHT=4` | `Ok=0, Error=1, NullHandle=2, InvalidArgument=3, PanicCaught=4` | 4 |
| handle | `*mut MusterBoxSdkHandle` (opaque) | `IntPtr` | 8 |

`MusterBoxShutdownMode`: `Graceful=0`, `Forced=1`. Rust names mode 1 "Immediate";
the value is what matters.

`AbiContractTests` asserts these sizes/discriminants at runtime on any Unity
version — the first line of defense against layout drift.

## 4. Memory Ownership Matrix

Rule: **the FFI allocates, the caller frees — using the matching free function,
exactly once.**

| Returned value | Allocated by | Free with | Unity call site |
|---|---|---|---|
| `out_handle` from `create` | FFI (`Box::into_raw`) | `musterbox_destroy` | `Shutdown`/`OnDestroy` |
| `out_session_id` from `authenticate` | FFI (`CString::into_raw`) | `musterbox_string_free` | `Authenticate` |
| `out_event_id` from `submit_event` | FFI (`CString::into_raw`) | `musterbox_string_free` | `SubmitEvent` |
| `out_event_json` / `out_events_json` / `out_tick_result` / `out_status` / `out_diagnostics` / `out_json` (integrity) | FFI (`Vec::leak`) | `musterbox_buffer_free` | `Update`, client methods |
| `error_message` in a non-OK `MusterBoxFfiStatus` | FFI (`CString::into_raw`) | `musterbox_string_free` | `ConsumeStatus` / `ToResult` |
| version strings (exports 2, 3) | FFI static (`OnceLock<CString>`) | **never** | never freed |

Notes:

- `musterbox_string_free`/`musterbox_buffer_free` tolerate null/zero-length inputs.
- Buffers returned with `Data == IntPtr.Zero` (e.g. empty poll) must not be freed;
  Unity checks before freeing.
- **Every** non-OK status carries a leaked `error_message` that must be freed.
  `MusterBoxSdk.ConsumeStatus` and `MusterBoxClient.ToResult` do this.
- Version strings are process-lifetime statics (fixed in 22B); calling them
  repeatedly no longer leaks, and callers must not free the pointer.

## 5. String Marshaling Rules

The ABI speaks **UTF-8, length-delimited**. Three rules:

1. **Inputs**: P/Invoke strings use `[MarshalAs(UnmanagedType.LPUTF8Str)]`, and
   the length argument must be a **byte count**
   (`NativeString.Utf8ByteCount(str)`), never `str.Length` (UTF-16 units).
   `LPStr` + `Length` silently breaks on any non-ASCII byte and must not be used.
2. **Outputs**: decode with `NativeString.FromUtf8(ptr, length)` (length-prefixed
   buffers) or `NativeString.FromUtf8CString(ptr)` (null-terminated ids).
   `Marshal.PtrToStringAnsi` mis-decodes UTF-8 and must not be used.
3. **Binary payloads**: `byte[]` lengths are already byte counts — pass
   `payload.Length` directly.

Config is JSON: `musterbox_create` parses the config with `serde_json`. Unity
samples/tests use `musterbox.json` (JSON object), **not** TOML. A TOML config
fails deserialization with `error_code == 6`.

## 6. Event JSON Shape

`poll_event`/`poll_events` return a serde **externally-tagged enum**, so every
event is an object with exactly one tag key. `poll_event` currently only ever
emits the `Lifecycle` variant:

```json
{"Lifecycle":{"state":"event","message":"...","timestamp_ms":123}}
```

`SdkEventParser.Parse` unwraps the tag into the client-facing
`SdkEvent { type, timestamp, payload }`:

- `type` = tag name (`Lifecycle` / `Session` / `Pipeline` / `Protocol`)
- `timestamp` = `timestamp_ms` as string
- `payload` = re-serialized inner object (snake_case keys preserved)
- unknown tags fall through to `type="Protocol"`, `payload` = raw JSON (lossless)

`JsonUtility.FromJson<SdkEvent>` alone does **not** work on the tagged shape.

## 7. Threading & Callbacks

- The ABI is **poll-based**. There are **no callbacks** in the current contract.
- `musterbox_authenticate` marshals a credentials JSON payload
  (`{"identifier": "...", "password": "..."}`) and returns the SDK session id.
  The SDK is the sole owner of the session/token lifecycle: hosts never touch
  tokens. Refresh and logout are SDK-driven (see ADR-082).
- All Unity calls happen on the main thread (`Update` polls events). The SDK
  itself is interior-mutability safe; Unity must still confine P/Invoke calls to
  one thread. `ThreadDispatcher` exists for main-thread marshaling of any
  background work.

## 8. Error Propagation

`MusterBoxFfiResult` is the coarse result; `error_code` carries the detail from
`sdk_error_to_ffi`:

| `SdkError` | code |
|---|---|
| `InitializationFailed` | 1 |
| `NotRunning` | 2 |
| `AlreadyRunning` | 3 |
| `InvalidConfig` | 4 |
| `PipelineFull` | 5 |
| `ShutdownTimeout` / create-JSON-error | 6 |
| `SessionNotAuthenticated` | 8 |
| `EventTooLarge` | 9 |
| `InvalidEventPayload` | 10 |
| `ManualTickRequired` | 11 |
| `SessionError` | 20 |
| `ProtocolError` | 30 |
| `Internal` | 99 |

Special statuses: null handle → `NullHandle` code 1; invalid arg (e.g. bad
shutdown mode) → `InvalidArgument` code 3 (or 10 for shutdown mode); panic caught
at the boundary → `PanicCaught` code 4. Unity raises `OnError(SdkError{Code,
Message})` on every failed call and always frees the FFI error message.

## 9. Plugin Packaging

The UPM archive ships **no binaries**; they are provisioned per project.

Layout (produced by both `scripts/package-unity.sh` and the editor tool):

```
Assets/Plugins/
  Windows/          musterbox_ffi.dll               (x86_64-pc-windows-msvc)
  macOS/x86_64/     libmusterbox_ffi.dylib          (x86_64-apple-darwin)
  macOS/arm64/      libmusterbox_ffi.dylib          (aarch64-apple-darwin)
  Linux/            libmusterbox_ffi.so             (x86_64-unknown-linux-gnu)
  Android/arm64-v8a/ libmusterbox_ffi.so            (aarch64-linux-android)
  iOS/              libmusterbox_ffi.a              (aarch64-apple-ios, device)
```

Provision with **`MusterBox > Native Plugins > Import`** (current platform or all
platforms). The tool locates `dist/native/` in the SDK repo, copies the artifacts,
and applies `PluginImporter` settings (platform enablement, CPU, Android ABI).
`MusterBox > Native Plugins > Validate Imported` reports missing files, and
`BuildProcessor` re-validates at preprocess-build time.

Targets currently in `dist/native`: linux-gnu, darwin (x86_64 + arm64), windows
msvc, android aarch64, iOS (aarch64 + x86_64). **Only arm64-v8a Android is
packaged** (no 32-bit); iOS Simulator needs a fat `.a` (see Limitations).

> **dist health (documented):** the checked-in `dist/native/*` artifacts are
> stale — they predate the `musterbox_check_environment_integrity` export and
> `dist/SHA256SUMS` lists one checksum for all seven files. Rebuild through the CI
> build matrix and gate with `scripts/check-abi-symbols.sh` before release.

## 10. Automated ABI Regression Tests

| Layer | Test | Runs without a plugin |
|---|---|---|
| Rust | `crates/musterbox-ffi/tests/abi_contract.rs` — layout, discriminants, version, static strings, full lifecycle round-trip, error/free pairing | yes (cargo) |
| Shell | `scripts/check-abi-symbols.sh` — 18-symbol presence in artifacts | yes |
| Unity | `Tests/Runtime/AbiContractTests.cs` — struct sizes, enums, ABI constant, event parser, UTF-8 helper | yes (EditMode-style `[Test]`) |
| Unity | `Tests/Runtime/MusterBoxSdkTests.cs` — native smoke (abi version, env integrity, JSON config lifecycle) | no |

## 11. Adding a New Export (Checklist)

1. Add `#[unsafe(no_mangle)] pub unsafe extern "C" fn` in `lib.rs`; bump ABI
   MINOR/PATCH and the manifest only on breaking changes.
2. Mirror it in `Runtime/NativeBindings.cs`; add a wrapper in `MusterBoxClient`/
   `MusterBoxSdk` if it is surfaced to games.
3. Add it to `scripts/check-abi-symbols.sh` and a Rust round-trip case in
   `abi_contract.rs`.
4. Document ownership + string rules in this file.

## 12. Known Limitations (as of 22C)

- `musterbox_authenticate` previously took `(game_id, ctx_json)` and fabricated a
  session id; since 22C it takes credentials JSON and returns the real backend
  session id (ABI 1.2.0). The old 6-arg signature is **gone** — hosts must pass
  `{"identifier", "password"}`.
- `MusterBoxClient` is a complete but currently unused parallel wrapper (the
  samples drive `MusterBoxSdk`). It is kept and fixed; prefer it for non-
  MonoBehaviour code.
- The editor `DiagnosticsWindow` renders a hard-coded JSON blob instead of calling
  `musterbox_get_diagnostics` (editor UX, not ABI).
- `musterbox_check_environment_integrity` is exported but had no Unity binding
  before 22B; it is now bound and exposed via `MusterBoxSdk.CheckEnvironmentIntegrity`.
- iOS Simulator support needs a universal (fat) `.a`.
