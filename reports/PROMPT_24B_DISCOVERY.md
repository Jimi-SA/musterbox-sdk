# PROMPT 24B — Discovery Report

**Status:** Complete
**Date:** 2026-08-04
**Scope:** Audit of the 24A Unreal foundation against ADR-081..085; gap analysis
that drives Phases 2–20.

---

## 1. What 24A delivered (audited)

| Artifact | Status | Notes |
|---|---|---|
| `adapters/unreal/` plugin skeleton | OK | Runtime `MusterBox` + Editor `MusterBoxEditor`, UE 5.3 min / 5.4 target, no binaries committed |
| `MusterBoxNative` (18-symbol C-ABI wrapper) | OK | Correct ownership; free-once; thread-local error detail |
| `MusterBoxSubsystem` (GameInstance + Tickable) | OK | Polls outbox on game thread; async auth via worker → game-thread queue |
| Blueprint surface (FunctionLibrary + AsyncAuthenticate) | Partial | Only `Authenticate` has an async node |
| `MusterBoxTypes` | Partial | Status projection uses `lifecycle`; purchase/event/diagnostic types incomplete |
| Automation tests | Partial | 3 specs, graceful skip without lib |
| `examples/unreal-basic/` | Partial | Single actor sample; no multiplayer/BP samples |
| `docs/unreal/` (7 guides) + ADR-088 | OK | Config examples corrected to `schema_version` + `game.game_id` |
| `scripts/package-unreal.sh` | OK | Produces real-binary archive from `dist/native` |
| `reports/PROMPT_24A_*` | OK | Discovery + foundation report |

## 2. ADR-081..085 compliance (verified)

- **ADR-081 (architecture boundaries):** The adapter is Layer 3 only — type
  conversion, lifecycle wiring, event forwarding, UI. No business logic. The
  plugin declares **zero** networking modules in `MusterBox.Build.cs`
  (DeveloperSettings/Json/JsonUtilities only). **Compliant.**
- **ADR-082 (production authentication):** `authenticate`/`logout` call the C
  ABI directly; no token handling, no backend endpoints, no auth state in the
  adapter. **Compliant** for the surface the ABI exposes (see finding F1).
- **ADR-083 (boundary enforcement):** `check-sdk-boundaries.sh` already scans
  `adapters/unreal` for endpoint literals + HTTP/WS client references — clean
  (0 errors). **Compliant.**
- **ADR-084 (release packaging):** `package-unreal.sh` produces the archive with
  version manifest + real per-platform libs; ABI gate in module load.
  **Compliant** (see finding F3 for the ABI version ripple).
- **ADR-085 (GA certification):** the certification suite's matrix generator
  now includes `unreal` (added in 24A P20); suite shape updated.
  **Compliant.**

## 3. Findings (drive 24B)

### F1 — The C ABI cannot drive refresh, session-status, or purchases.

The frozen 18-symbol ABI (1.1.0) exposes `authenticate`/`logout` but **not**
`MusterBoxSdkHandle::refresh_session()`, `session_status()`, or
`PurchaseClient` (`mint_pin_session` / `verify_pin` / `report_security_event`).
Unity uses the same 18-symbol surface and therefore has no purchase path either;
Godot drives `PurchaseClient` directly as a Rust consumer.

For Unreal — a pure C-ABI host — Phases 3/9 are **impossible without an FFI
extension**. ADR-081 guideline #2 explicitly sanctions this: *"FFI changes are a
translation of an SDK call; if the FFI needs a value the SDK does not own, add
it to the SDK first."* The SDK owns everything needed; the FFI additions are
thin relays.

**Decision (ADR-089):** add 5 relay symbols and bump the ABI to **1.2.0**
(additive; all 1.1.0 consumers keep working):

1. `musterbox_refresh_session(handle, out_json)` → `{"refreshed":bool}`
2. `musterbox_get_session_status(handle, out_json)` → `SessionStatus` JSON
   (`authenticated`, `has_valid_token`, `game_id`, `session_id`; no tokens)
3. `musterbox_purchase_request(handle, request_json, out_json)` →
   `PurchasePreflight` JSON (`Ready`/`Blocked`)
4. `musterbox_purchase_verify(handle, verify_json, out_json)` →
   `PinVerifyOutcome` JSON (`Valid`/`WrongPin`/`Failed`)
5. `musterbox_purchase_report(handle, report_json, out_json)` → report result

### F2 — Polled events wrap SDK tags as a `message` string.

`RuntimeHandle::emit_sdk_event(tag)` queues `tag` as the event payload; the SDK
handle then re-wraps every polled event as
`{"Lifecycle":{"state":"event","message":"<tag>","timestamp_ms":N}}`. The
24A `DispatchEventJson` classifies on the outer tag (`Evt.EventType`), so the
`session-authenticated`/`session-expired`/`purchase*` branches are **dead code**.

Fix (P4): parse the outer tag (Lifecycle/Session/Pipeline/Protocol, Unity
`SdkEventParser` parity), and for `Lifecycle` events read the `message` string
to classify SDK-emitted tags (`session-authenticated`, `session-refreshed`,
`session-expired`, `session-logged-out`). This reads SDK-owned state — it does
not fabricate anything.

### F3 — ABI 1.1.0 → 1.2.0 ripple.

Updating the ABI version touches every gate/consumer:

- `crates/musterbox-sdk/src/lib.rs` + `crates/musterbox-ffi/src/lib.rs`
  `ABI_VERSION_*` → `1/2/0`
- `include/musterbox_ffi.h` + vendored copy: `MBX_ABI_VERSION_*` → `1.2.0`
- `adapters/unreal/.../MusterBoxNative.h` `ABIVersion` → `0x00010200u`
- `verification/cpp/cpp_abi_smoke.cpp` gate → `0x00010200u`
- `compatibility-matrix.json` + certification test `ffi_abi_version` → `1.2.0`
- `scripts/package-unreal.sh` version-manifest `sdk_abi` → `1.2.0`
- `scripts/check-abi-symbols.sh` SYMBOLS array + 18→23 in the output text
- Unity/Godot docs that cite the ABI constant (documentation only)
- ADR-088 header note (ABI 1.1.0 → 1.2.0)

### F4 — Parity reference confirmed.

Unity `SdkEventParser` keeps the outer tag and payload only — the Unreal
adapter's event translation should match (tag + inner payload + timestamp), with
the F2 message classification layered on for session/purchase delegates.
Godot is the behavior reference for `PurchaseClient` (mint → verify → report).

### F5 — Diagnostics shape known.

`musterbox_get_diagnostics` returns `DiagnosticsSnapshot` JSON
(`sdk_version`, `runtime_mode`, `lifecycle_state`, `health_status`, queue
capacities/depths, `worker_count`, `workers_running`, `workers_failed`,
`restart_count`, `panic_count`, `last_failure_code`, `started_at_ms`,
`uptime_ms`, `cancellation_requested`) — the basis for the Phase 12
Blueprint-accessible diagnostic struct.

### F6 — Config schema is SDK-validated only.

The SDK rejects configs missing `schema_version` / `game.game_id`;
`environment` is lowercase. The adapter must pass config through unmodified and
surface SDK validation errors via `OnError` (Phase 10/13) — no adapter-side
schema logic.

## 4. Phase plan mapping

| 24B Phase | Primary work | Depends on |
|---|---|---|
| 2 Lifecycle | Subsystem parity (Unity/Godot/WASM); purchase + refresh lifecycle | F1 |
| 3 Authentication | Refresh + session-status relays, delegates | F1 |
| 4 Events | F2 event classification; full delegate set | F2 |
| 5 Async | Async actions for all blocking calls | — |
| 6/7 Blueprint/C++ | Full API surface | 2–5 |
| 8 Transport | Status/diagnostics forward-only; no adapter networking | — |
| 9 Purchases | FFI relays + purchase delegates/async | F1 |
| 10 Config | JSON/config loading, SDK-only validation | — |
| 11 Logging | Log categories | — |
| 12 Diagnostics | Blueprint diagnostic struct | F5 |
| 13 Errors | Result structs; never swallow | — |
| 14 Memory | UTF-8/handle/lifetime audit | — |
| 15 Editor | Validation, diagnostics window, version/ABI viewers | — |
| 16 Packaging | Manifests + hashes | F3 |
| 17 Samples | Blueprint/Cpp/Multiplayer | 2–9 |
| 18 Testing | All suites | 2–9 |
| 19 Docs | 6 new guides + arch update | 2–18 |
| 20 Certification | Full gate run | all |

## 5. Verification summary

- ADR-081..085: **all compliant** (F1 is an approved, ADR-081-mandated extension).
- 24A implementation quality: sound; three concrete defects to fix (F2 dead
  classification, F1 missing relays, F3 ABI ripple).
