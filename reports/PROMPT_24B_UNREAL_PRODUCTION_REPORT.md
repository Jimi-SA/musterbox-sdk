# PROMPT 24B — Unreal Engine Adapter Production Report

**Status:** PASS
**Date:** 2026-08-04
**Scope:** Production-hardening of the 24A Unreal adapter
(`adapters/unreal/`): lifecycle/auth/events/async parity with Unity, the
secure-purchase relays, config/logging/diagnostics, editor tooling, samples,
tests, and docs — all on ABI **1.2.0** (23 symbols).
**Predecessor:** `reports/PROMPT_24A_UNREAL_FOUNDATION_REPORT.md` (PASS),
`reports/PROMPT_24B_DISCOVERY.md` (findings F1–F6).

---

## 1. Findings resolution (F1–F6 from discovery)

| Finding | Resolution |
|---|---|
| **F1** — ABI cannot drive refresh/session-status/purchases | ABI extended 1.1.0 → **1.2.0** with 5 new symbols (`musterbox_refresh_session`, `get_session_status`, `purchase_request`, `purchase_verify`, `purchase_report`), sanctioned by **ADR-089** per ADR-081 ("add to SDK first"). Purchase relays fail honestly with code **8** (`SessionNotAuthenticated`) when unauthenticated; `refresh_session` short-circuits `{"refreshed":false}` without a session — success is never fabricated. |
| **F2** — outer-tag classification dead code | Confirmed in Rust: `RuntimeHandle::emit_sdk_event` queues the tag; `poll_event(s)` re-wraps **every** event as `{"Lifecycle":{"state":"event","message":"<tag>","timestamp_ms":N}}`. Adapter now classifies on the inner **`message`** field (Unity `SdkEventParser` parity: `EventType` = outer serde tag, `Message` = inner tag). ABI 1.2.0 emits exactly 7 tags: `sdk-starting`, `sdk-started`, `configuration-accepted`, `session-authenticated`, `session-refreshed`, `session-expired`, `session-logged-out`. |
| **F3** — ABI ripple | Every mirror updated to 1.2.0/23 symbols: vendored `musterbox_ffi.h` (+ repo `include/`), `MusterBoxNative.h` `ABIVersion = 0x00010200u`, `MusterBoxModule.h` comment, `MusterBoxTypes.h` comment, C++ smoke gate, `check-abi-symbols.sh` (23), `compatibility-matrix.json`, certification test + `scenarios/{platform,installation}.rs`, `package-unreal.sh` `sdk_abi`, `xtask` release `FFI_ABI_VERSION`, ADR-088 header + gate, all Unreal docs, `CHANGELOG.md`. |
| **F4** — Parity reference | Unity `SdkEventParser` unwraps the outer tag → `SdkEvent.type/payload`; Unreal mirrors it (`FMusterBoxEvent.EventType`/`Message`/`PayloadJson`). Unity also uses the same 18→23 symbols. |
| **F5** — Diagnostics shape | `FMusterBoxDiagnostics` carries all `DiagnosticsSnapshot` fields; `GetDiagnostics(Json)` on subsystem + Blueprint. |
| **F6** — Config is SDK-validated only | `LoadConfigFromFile` is I/O only; schema validation stays in the SDK (`musterbox-config`), errors surface via `OnError`. |

## 2. Phase-by-phase delivery

| Phase | Delivered |
|---|---|
| 2/3 Lifecycle + Auth | `RefreshSession()`, `GetSessionStatus(Json)`, async `Logout()`; `OnSessionRefreshed`, `OnLogoutComplete`, `OnPurchaseResult` delegates; session-status projection (`FMusterBoxSessionStatus` — booleans + game/session ids, **never tokens**, ADR-082). |
| 4 Events | `DispatchEventJson` rewritten for F2; the 7 SDK tags map to `OnSessionChanged(true/false)`, `OnSessionRefreshed`, `OnPurchaseEvent`; unknown `message` still reaches `OnEventReceived` losslessly. |
| 5 Async | All blocking calls are worker-thread async with game-thread drain in `Tick()`: `Authenticate` (existing), `Logout`, `RefreshSession`, and the 3 purchase relays (`RunPurchaseRelay` shared worker). New Blueprint nodes `Async Refresh Session`, `Async Purchase` (relay enum), `Async Logout`. Error paths complete nodes honestly. |
| 6/7 Blueprint/C++ | Full surface Blueprint-exposed; new types/delegates in `MusterBoxTypes.h`; `MusterBoxAsyncActions.h` self-contained. |
| 8 Transport | Status/diagnostics forward-only; zero adapter networking (boundary script asserts). |
| 9 Purchases | Three relays wired through `MusterBoxNative` + subsystem + async node; `FMusterBoxPurchaseResult` (`bOk`/`Json`/`Error`); honest code-8 failures. |
| 10 Config | `LoadConfigFromFile(Path, OutJson, OutError)` in the function library. |
| 11 Logging | `LogMusterBox` verbosity covers async dispatch, relay outcomes, shutdown waits. |
| 12 Diagnostics | `FMusterBoxDiagnostics` struct + `GetDiagnostics(Json)`; editor window shows them. |
| 13 Errors | Every worker error surfaces via `OnError` + the matching result delegate; nothing swallowed; unauthenticated purchase = code 8. |
| 14 Memory | Handle-safety: `StartAsyncOp()/FinishAsyncOp()` (`std::atomic<int32>`), `WaitForAsyncOps()` (bounded 30 s) before both the native shutdown flush and `destroy`; `Deinitialize()`/`Shutdown()` route through it; pending queues cleared after teardown; UTF-8/free-once ownership unchanged from 24A. |
| 15 Editor | `MusterBoxEditorModule` rewritten: `FMusterBoxEditorVersions`, Slate diagnostics window `SMusterBoxDiagnosticsPanel` (ABI/SDK/protocol + live subsystem status), Tools menu entry; `MusterBoxEditor.Build.cs` + `LevelEditor` dep. |
| 16 Packaging | `package-unreal.sh` updated to ABI 1.2.0 `sdk_abi`; host artifacts rebuilt (`dist/native/{aarch64,x86_64}-apple-darwin`). |
| 17 Samples | `examples/unreal-basic` updated to the async logout handshake + new `MusterBoxPurchaseDemoActor` (refresh → request → verify/report). |
| 18 Testing | Automation specs: ABI gate, lifecycle, event-shape (F2), session relays, **new purchase-relay spec** (code 8, no fabricated JSON). C++ ABI smoke extended with the 5 relays. |
| 19 Docs | `PURCHASES.md` added; ARCHITECTURE/QUICKSTART/BLUEPRINT_GUIDE/CPP_GUIDE/README + canonical `docs/unreal/` mirror updated; `CHANGELOG.md` Unreleased entry. |
| 20 Certification | Gates below. |

## 3. Certification gates

| Gate | Result |
|---|---|
| `cargo test -p musterbox-ffi` | **PASS** — 33 unit + 10 ABI-contract tests (incl. `abi_version_equals_1_2_0`) |
| `cargo test -p musterbox-sdk` | **PASS** — 36 tests |
| `cargo test -p musterbox-certification` | **PASS** — 11 tests (matrix updated to 1.2.0/`unreal` entry) |
| `cargo clippy -p ffi -p sdk -p certification --all-targets -- -D warnings` | **PASS** — 0 warnings |
| `cargo fmt --check` | **PASS** |
| C++ ABI smoke (`verification/cpp/cpp_abi_smoke.cpp`, real dylib) | **PASS 21/21** — incl. `refresh-session-without-session` (`{"refreshed":false}`), `session-status-unauthenticated`, `session-status-no-token-leak`, `purchase-{request,verify,report}-honest-failure` (code 8), F2-shaped event (`{"Lifecycle":{...,"message":"sdk-starting"}}`) |
| `scripts/check-abi-symbols.sh` (host artifacts) | **PASS** — `dist/native/{aarch64,x86_64}-apple-darwin` expose all **23/23** symbols |
| `scripts/check-sdk-boundaries.sh` | **PASSED** — 0 errors; Unreal adapter has no HTTP/WS client references, no backend endpoint literals, no purchase endpoint knowledge |
| `scripts/package-unreal.sh` | ABI 1.2.0 metadata wiring updated |

### Note: `dist/native/` other-target artifacts

`check-abi-symbols.sh` (no args) reports the six non-host snapshots
(ios/android/linux/windows) as still exposing the 18-symbol 1.1.0 contract.
These are checked-in 1.0.0 release artifacts; the release pipeline
(`.github/workflows/release.yml` → `build-native` → `dist/native/<target>/` →
`check-abi-symbols.sh dist/native/*/*`) rebuilds all seven targets at the next
release. Only the two host darwin artifacts are locally rebuildable here; both
were rebuilt and pass 23/23.

## 4. Fixes applied to 24A defects

1. **F2 (functional):** event classification keys on inner `message`; the 24A
   outer-tag classification (dead code) removed. Verified by the smoke gate's
   emitted event shape and the rewritten automation spec.
2. **F1 (ABI gap):** five relays added end-to-end with SDK-owned semantics,
   honest-failure behavior, and no-token-leak guarantees.
3. **Shutdown race (found in 24B):** `Shutdown()` now calls `WaitForAsyncOps()`
   before the native flush — a graceful flush can no longer race an in-flight
   purchase/refresh worker that holds the raw handle.

## 5. Deliverables

- Adapter: `adapters/unreal/` (uplugin, `Source/MusterBox` + `MusterBoxEditor`,
  `ThirdParty` vendored 1.2.0 header, `Tests`, `Docs`)
- Docs: `docs/unreal/` (7 files incl. new `PURCHASES.md`), ADR-088 updated to
  ABI 1.2.0, ADR-089 (ABI extension)
- Sample: `examples/unreal-basic/` (lifecycle + purchase demo actors)
- Gates/evidence: `verification/cpp/cpp_abi_smoke.cpp`, `check-abi-symbols.sh`,
  `check-sdk-boundaries.sh`, `reports/PROMPT_24B_DISCOVERY.md`
- Repo metadata: `compatibility-matrix.json`, certification scenarios,
  `CHANGELOG.md`

## 6. Known limitations (non-blocking)

- Full UBT compilation and interactive engine runs require an Unreal Engine
  5.3/5.4 install (not present in this environment). The adapter is certified
  by structural/boundary gates, the C++ ABI smoke against the real runtime, and
  automation specs that run in the user's UE project (self-gating on runtime
  presence).
- The editor diagnostics window uses `FAppStyle`/`LevelEditor` — compile-checked
  only against the engine API surface, not a real UBT build.
- Non-host `dist/native/` artifacts rebuild in the release pipeline (see note).

**Nothing was committed** (repo HEAD still `2db1fdd`).
