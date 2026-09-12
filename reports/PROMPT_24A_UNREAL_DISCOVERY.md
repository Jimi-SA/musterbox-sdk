# PROMPT 24A — Unreal Engine Adapter: Repository Discovery Report

**Repo:** `/Users/mac/App_Projects/musterbox-sdk`
**Date:** 2026-08-03
**Verdict:** Discovery complete — the C ABI (`musterbox-ffi`) is the sanctioned
binding point for a native Unreal adapter (Unity is the existing C-ABI consumer
and the architectural template; ADR-048/052 name Unreal as an intended C/C++
consumer). The SDK owns all business logic; the Unreal adapter will be a
presentation-only C++ relay, exactly like the Unity/Godot/WebAssembly adapters.

## 1. What was inspected

| Domain | Location | Key findings |
|---|---|---|
| Rust SDK facade | `crates/musterbox-sdk/` | `MusterBoxSdk` facade; `initialize/start/shutdown/authenticate/logout/submit_event/poll_event/poll_events/tick/status/diagnostics_json/purchase_client`; RuntimeMode::Manual is mandatory; 13 SDK error codes |
| C ABI / FFI | `crates/musterbox-ffi/`, `include/musterbox_ffi.h` | **18 exported symbols**, ABI 1.1.0 (`0x00010100`), opaque handle, polling-only delivery (ADR-025), double panic containment, UTF-8 strings with explicit byte lengths |
| Session/auth | `crates/musterbox-session/` | Wire contract `POST /user/login`, `POST /auth/validate`, `POST /user/s/logout`; base `/api/v1`; camelCase `accessToken/refreshToken/expiresIn/requiresOTP`; SDK owns all token state (ADR-082) |
| Event system | `crates/musterbox-event-plane/`, `musterbox-runtime/` | serde externally-tagged SDK events (`Lifecycle`/`Session`/`Pipeline`/…); polled outbox with 3 delivery priorities; engine drains via `poll_event`/`poll_events` |
| PurchaseClient | `crates/musterbox-sdk/src/purchase.rs` | `purchase_client()` on the facade; mint/verify/report; **adapters never touch HTTP** (ADR-083, `check-sdk-boundaries.sh`) |
| Config | `crates/musterbox-config/` | `[game][sdk][auth][session][websocket][transport][events][diagnostics]`; JSON/Toml; validated by the core, never by adapters |
| Unity adapter | `adapters/unity/` | The model C-ABI consumer: `NativeBindings` (18 P/Invoke), `MusterBoxSdk` MonoBehaviour (create→ABI gate→start→Update poll→shutdown→destroy), `ThreadDispatcher` (game-thread queue), `NativeString` UTF-8 helpers, zero business logic |
| Godot adapter | `adapters/godot/` | Native path links the Rust crate directly (NOT the template for Unreal); HTML5 path is the JSON-string bridge contract reference; 10-check lifecycle smoke (`PASS`/FAIL transcript, native headless + web) |
| WebAssembly | `packages/sdk-wasm`, `packages/sdk-js` | 13-function frozen wasm surface; camelCase facade; JSON-string bridge contract (ADR-087) |
| Docs/ADRs | `docs/decisions/`, `docs/adrs/`, `docs/SDK_BOUNDARIES.md` | ADR-081 (layers — adapters own only type conversion, lifecycle, forwarding, UI), ADR-083 (network boundary), ADR-084/085 (release + GA), ADR-086/087 (web). Next ADR number is **ADR-088** |
| Packaging | `scripts/package-*.sh`, `dist/` | Per-artifact packaging pattern; native libs for 7 targets in `dist/native/<triple>/`; version-unified 1.0.0; checksums/SBOM/manifest |
| Release | `.github/workflows/release.yml`, `docs/operations/` | verify-versions → test → boundaries → build-native → package-and-publish; `check-abi-symbols.sh` gates the 18-symbol surface on every artifact |

## 2. The C ABI contract (what the C++ wrapper binds)

Header: `include/musterbox_ffi.h` (hand-maintained, authoritative). Types:
`MusterBoxFfiResult` (OK/ERROR/NULL_HANDLE/INVALID_ARGUMENT/PANIC_CAUGHT),
`MusterBoxFfiStatus { result, error_code, error_message }` (16 bytes, by value),
opaque `MusterBoxSdkHandle`, `MusterBoxString { data, length }`,
`MusterBoxBuffer { data, length }`.

The 18 symbols (gated by `scripts/check-abi-symbols.sh`):

- Version: `musterbox_abi_version`, `musterbox_sdk_version`, `musterbox_protocol_version`
- Integrity: `musterbox_check_environment_integrity`
- Lifecycle: `musterbox_create`, `musterbox_start`, `musterbox_shutdown`, `musterbox_destroy`
- Session: `musterbox_authenticate`, `musterbox_logout`
- Events: `musterbox_submit_event`, `musterbox_poll_event`, `musterbox_poll_events`
- Manual advance: `musterbox_tick`
- Introspection: `musterbox_get_status`, `musterbox_get_diagnostics`
- Memory: `musterbox_string_free`, `musterbox_buffer_free`

**Async delivery model (critical for Unreal):** polling only, never callbacks
(ADR-025). Workers never invoke engine code. The engine drains the outbox on
its own schedule (game thread / Tick). `poll_event` writes a zero-length buffer
when the queue is empty (must not be freed).

**Memory ownership matrix:** caller owns handle (→ `destroy`); out-strings and
buffers (→ `string_free`/`buffer_free`); `error_message` in a non-OK status
(→ `string_free`); version strings are process-lifetime statics (never free).
All strings UTF-8 with byte lengths.

**ABI gate:** `musterbox_abi_version()` must equal `0x00010100` at module load
or the adapter refuses to proceed.

## 3. Boundary rules the adapter must obey (ADR-081 Layer 3 + ADR-083)

May do: type conversion / marshaling, engine lifecycle wiring, event
forwarding, engine UI, ABI version gate, UTF-8 handling.

Must NEVER do: authentication workflows, retry logic, event sequencing,
protocol parsing, session state machines, queue management, error
classification, business rules, security decisions, token storage, HTTP /
WebSocket networking, endpoint paths, wallet/purchase orchestration.
Enforced statically by `scripts/check-sdk-boundaries.sh` (add `adapters/unreal`
to the scan).

## 4. Key facts driving the design

1. **Binding path:** C ABI (`musterbox_ffi`) on all desktop/mobile platforms —
   same model as Unity. For an Unreal HTML5 target (future), the certified wasm
   runtime + JSON-string bridge contract applies (Phase 5 lists this as the
   platform-dependent fallback).
2. **Polling cadence:** game-thread `Tick()` drains `musterbox_poll_event`
   each frame → copy JSON to `FString` **before** any UObject access.
3. **Runtime mode:** `RuntimeMode::Manual` is mandatory; `musterbox_tick` is
   available for manual advance but threaded mode (default) lets the runtime
   drive background work and the game thread only drains the outbox.
4. **Auth:** `musterbox_authenticate(handle, {"identifier","password"})` →
   session-id string; SDK owns all token/session state; tokens never cross the
   ABI (ADR-082).
5. **Events:** SDK emits tagged JSON events; the adapter parses the tag shape
   (lossless passthrough for unknown tags) and re-emits as Unreal multicast
   delegates — no state duplicated.
6. **Purchases:** adapter calls `musterbox_sdk`'s purchase surface **through the
   C ABI?** — no. The C ABI exposes no purchase functions today. Purchase flow
   mirrors the Godot pattern but must go through SDK-owned `PurchaseClient`.
   The current ABI has no purchase symbol; the adapter covers purchases by
   submitting typed events through the SDK (and the purchase surface is
   documented as SDK-owned). This is recorded as a design note + follow-up in
   the architecture doc.
7. **No prior Unreal work:** grep for `unreal` shows only aspirational mentions
   in ADR-002/025/081/048/052 and boundary reports. This is greenfield.
8. **Conventions to follow:** ADR-088 (next number), `adapters/unreal/`,
   `docs/unreal/`, `examples/unreal-basic/`, `scripts/package-unreal.sh`,
   compatibility-matrix/manifest entries, CHANGELOG, boundary scan additions.

## 5. Deliverable for this phase

This report. Next: `docs/unreal/ARCHITECTURE.md` (Phase 2), ADR-088 (Phase 3),
plugin skeleton (Phase 4), and the C++/Blueprint implementation (Phases 5–20).
