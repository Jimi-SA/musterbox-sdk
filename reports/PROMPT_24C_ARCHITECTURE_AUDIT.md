# PROMPT 24C — Phase 1: Unreal Adapter Architecture Audit

**Status:** PASS
**Date:** 2026-08-04
**Scope:** Structural audit of `adapters/unreal/` — module layout, layering,
business-logic boundary, threading/ownership, build system + ThirdParty
linkage, editor tooling, plugin descriptor, packaging, and docs coverage.
**Baseline:** ABI **1.2.0** (23 symbols), ADR-081/082/083/088/089.

---

## 1. Verdict

The adapter is a clean **Layer-3 presentation/relay** over the frozen MusterBox C
ABI. All business logic (auth, session lifecycle, purchase security, event
classification, retry/backoff) lives in the Rust SDK; the adapter only marshals
types and calls `musterbox_ffi`. No HTTP/WS/client, no credentials in the
adapter, no fabricated results. Two pre-existing defects were found and fixed
during this audit (see §9): the runtime module **never linked the native
library** (headers-only build), and the plugin descriptor carried an invalid
non-standard field.

## 2. Module inventory

| Path | Role | Lines |
|---|---|---|
| `Source/MusterBox/Public/MusterBoxTypes.h` | All USTRUCTs + dynamic delegates (session status, purchase result, diagnostics, event, error, `EMusterBoxPurchaseRelay`) | 234 |
| `Source/MusterBox/Public/MusterBoxSubsystem.h` | `UMusterBoxSubsystem` (GameInstance), 12 delegates, async methods, `AsyncOpsInFlight` | ~150 |
| `Source/MusterBox/Public/MusterBoxAsyncActions.h` | 4 Blueprint async nodes + shared `UMusterBoxAsyncActionBase` | ~140 |
| `Source/MusterBox/Public/MusterBoxFunctionLibrary.h` | Static Blueprint accessors (no native pointers) | ~30 |
| `Source/MusterBox/Public/MusterBoxModule.h` / `.cpp` | Runtime module; ABI gate `0x00010200` at `StartupModule` | ~15 / ~40 |
| `Source/MusterBox/Private/MusterBoxNative.h/.cpp` | UTF-8 marshaling + ownership matrix over the 23 C symbols | ~40 / ~200 |
| `Source/MusterBox/Private/MusterBoxSubsystem.cpp` | Worker dispatch, tick drain, event routing | 808 |
| `Source/MusterBox/Private/MusterBoxAsyncActions.cpp` | Node wiring (FFI error replay) | 195 |
| `Source/MusterBox/Private/MusterBoxFunctionLibrary.cpp` | `GetMusterBox` world-context lookup | ~30 |
| `Source/MusterBox/MusterBox.Build.cs` | Platform linkage (rewritten, §6) | 117 |
| `Source/MusterBoxEditor/**` | Editor diagnostics window (Slate), Tools menu | ~180 |
| `Tests/MusterBoxAutomationTests.cpp` | 10+ automation tests incl. purchase relay code-8 test | ~220 |
| `Examples/MusterBoxDemoActor.*` + `MusterBoxPurchaseDemoActor.*` | Runtime + purchase demos (async logout handshake) | — |
| `ThirdParty/MusterBoxSDK/include/musterbox_ffi.h` | Vendored canonical C header (byte-identical to `include/musterbox_ffi.h`) | 1 file |

## 3. Layering (top → bottom)

1. **Blueprint surface** — `UMusterBoxFunctionLibrary` (static, BlueprintCallable,
   world-context aware) + 4 `UBlueprintAsyncActionBase` nodes (`AsyncAuthenticate`,
   `AsyncRefreshSession`, `AsyncPurchase`, `AsyncLogout`) with Success/Failure pins.
   No native/FFI types leak into Blueprint; `EMusterBoxPurchaseRelay` is a pure UENUM.
2. **Subsystem** — `UMusterBoxSubsystem` (GameInstance) owns the single `SdkHandle`,
   starts/stops async workers, and raises the 12 delegates. Pure UObject layer.
3. **Async workers** — C++ threads (created per-op, joined via `WaitForAsyncOps`
   before native flush on shutdown). Workers call the C ABI, never touch UObjects.
4. **Native wrapper** — `MusterBoxNative.cpp` is the only translation unit calling
   the 23 symbols; enforces the FFI ownership matrix (caller frees owned
   `MusterBoxString`/`MusterBoxBuffer` exactly once; static version strings never
   freed).
5. **C ABI** — `musterbox_ffi.h` 1.2.0. No SDK internals are reachable from Unreal.

Layer 3→2 communication is lock-protected queue + game-thread `Tick()` drain
(ADR-025 polling pattern). This is structurally identical to the Unity adapter
(ThreadDispatcher model) and the Godot adapter.

## 4. Business-logic boundary (ADR-081/083/088/089)

- `bash scripts/check-sdk-boundaries.sh` → **PASSED (0 errors)** on this audit
  run. No HTTP/WS client references, no network config, no
  retry/backoff/reconnect logic in any adapter source.
- No token/credential material in the adapter: `GetSessionStatus(Json)` projects
  only `authenticated`, `has_valid_token`, `game_id`, `session_id` (ADR-082);
  tokens never cross the ABI.
- Purchase flow is a pure relay: `PurchaseRequest/Verify/Report` forward JSON and
  surface the SDK's honest result. When unauthenticated the FFI returns code 8
  (`SessionNotAuthenticated`) and the adapter surfaces it on the Failure pin —
  success is never fabricated (24B F1/F2 resolution).
- `refresh_session` returns `{"refreshed":false}` (caller re-authenticates);
  the async node maps this to `Success(false)` and reserves the Failure pin for a
  rejected call (see §9, Fix 24C-3).

## 5. Threading, lifecycle, and ownership

- Single `SdkHandle` guarded by `bInitialized`; `Shutdown()` → `WaitForAsyncOps`
  (30 s cap) → native `musterbox_shutdown` + `musterbox_destroy`. Async ops are
  tracked with `std::atomic<int32> AsyncOpsInFlight`; `FinishAsyncOp()` wired into
  every worker completion path (24B).
- Workers never touch `UObject`/FFI-owned buffers after the done-delegate is
  enqueued; the result structs are copied POD before enqueue.
- FFI memory ownership enforced in `MusterBoxNative.cpp` (free-once; double-free
  of a zeroed struct is a no-op per ABI).
- Shutdown race fixed in 24B: worker completion is drained before native flush, so
  a late worker cannot touch a destroyed SDK state.

## 6. Build system and ThirdParty linkage (root finding, FIXED)

**Finding 24C-1 (critical):** `MusterBox.Build.cs` previously added only the
include path and `PublicIncludePaths` and **never linked the native library** —
the adapter built headers-only with no runtime. Packaging shipped libs that the
build would silently ignore.

**Fix:** `MusterBox.Build.cs` rewritten to hard-require a matching per-platform
library, mirroring `docs/unreal/INSTALL.md` and the Unity NativePluginImporter:

| Platform | Lib path | Mechanism |
|---|---|---|
| Win64 | `lib/Windows/musterbox_ffi.dll` + `musterbox_ffi.lib` | import lib link + `PublicDelayLoadDLLs` + `RuntimeDependencies(NonUFS)` |
| Mac (arm64/x86_64) | `lib/Mac/<arch>/libmusterbox_ffi.dylib` | direct dylib + staged `RuntimeDependencies` |
| Linux | `lib/Linux/libmusterbox_ffi.so` | direct `.so` + staged |
| Android | `lib/Android/arm64-v8a/libmusterbox_ffi.so` | direct `.so` + staged |
| iOS | `lib/IOS/libmusterbox_ffi.a` | static archive (in link) |
| other | — | `MBX_UNSUPPORTED_PLATFORM=1`, headers compile; runtime gated |

Missing library → `BuildException` with an actionable message naming the missing
path. Unused `DeveloperSettings` dependency removed.

**Windows import library:** the packaged plugin must ship `musterbox_ffi.lib`.
`scripts/package-unreal.sh` now generates it from the DLL export table at package
time (LLVM toolchain) — see §8.

## 7. Editor module and plugin descriptor

- `MusterBoxEditor` (Editor type, `PostEngineInit`): Slate diagnostics window
  opened from `Tools → MusterBox`; shows runtime availability, ABI version, SDK
  and protocol version. Uses `FAppStyle::Get()` (SlateCore `Styling/AppStyle.h`).
- **Fix 24C-2:** removed the non-standard `"AllowUnrealPluginLoading": false`
  field from `MusterBox.uplugin` (invalid in FileVersion 3 descriptors) and
  trimmed unused `EditorStyle`/`Blutility` module deps and uplugin
  `AdditionalDependencies`.
- Descriptor: `VersionName 1.0.0`, `Version 1000000`, `EngineVersion 5.4.0`,
  `MinimumEngineVersion 5.3.0`, Category Analytics, `CanContainContent true`.
  Module `LoadingPhase Default` (runtime) / `PostEngineInit` (editor).

## 8. Packaging (`scripts/package-unreal.sh`)

- Stages `package/` → `dist/unreal/musterbox-unreal-<ver>.zip`; embeds
  `version-manifest.json` (`sdk_abi: 1.2.0`).
- Copies per-platform libs from `dist/native/<triple>/`; verifies each binary
  before staging.
- **Fix 24C-3 (verified):** Windows import-lib generation. `llvm-dlltool` cannot
  take a DLL directly; the script now does `llvm-readobj --coff-exports` →
  `musterbox_ffi.def` (`LIBRARY`/`EXPORTS`) → `llvm-dlltool -m i386:x86-64
  -d file.def -l musterbox_ffi.lib`. Verified end-to-end: a real archive
  (`current ar archive`, 60 `musterbox_` members) is produced in the zip.
- Removes empty directories before zipping. Real-mode run produced a 127 MB zip
  with all 7 target libraries + the import lib.

## 9. Defects found and fixed in this audit

| ID | Finding | Fix |
|---|---|---|
| 24C-1 | Runtime module never linked the native library | Build.cs platform-lib linkage (§6) |
| 24C-2 | Invalid `AllowUnrealPluginLoading` in uplugin; unused EditorStyle/Blutility deps | Removed (§7) |
| 24C-3 | `llvm-dlltool` direct `-l lib dll` invocation broken | readobj → .def → dlltool pipeline, verified (§8) |
| 24C-4 | Stale "18 frozen symbols" comment in `MusterBoxNative.cpp` | → "23 frozen (ABI 1.2.0)" |
| 24C-5 | Stale ABI `00010100` in `Docs/INSTALL.md` log expectation | → `00010200` |
| 24C-6 | Async nodes lost FFI error detail: `OnAuthDone` packed the session id into the error message; refresh success/failure conflated | New `UMusterBoxAsyncActionBase` UFUNCTION error-capture replay; `Success(false)` for `refreshed:false`, `Failure` only for a rejected refresh (§10) |

## 10. Async error propagation (Fix 24C-6 detail)

Because `FMusterBoxErrorDelegate` is a *dynamic* delegate, nodes cannot bind
lambdas. All four nodes now derive from `UMusterBoxAsyncActionBase`, which binds a
single `UFUNCTION() OnAsyncError` to `Subsystem->OnError` during the pending
window and replays the captured FFI `code/message` on the Failure pin. The
subsystem raises `OnError` *before* the completion delegate on every failure path
(verified at `MusterBoxSubsystem.cpp:207–223`), so the replay carries the real FFI
detail instead of a generic fallback.

## 11. Docs coverage

`adapters/unreal/Docs/` (mirrored to `docs/unreal/`): INSTALL, QUICKSTART,
BLUEPRINT_GUIDE, CPP_GUIDE, PURCHASES, PLUGIN_GUIDE, ARCHITECTURE, README —
all ABI 1.2.0 / 23 symbols. INSTALL platform matrix matches the Build.cs mapping.
**Open:** `API_REFERENCE.md` and `TROUBLESHOOTING.md` do not exist yet (Phase 10
deliverable), and `CHANGELOG.md`'s Unreleased section covers 24B but not 24C.

## 12. ADR compliance matrix

| ADR | Requirement | Status |
|---|---|---|
| ADR-081 | Thin boundary; extend the SDK first | PASS (relays added to ABI 1.2.0 via ADR-089, then adapter) |
| ADR-082 | Tokens never cross the ABI | PASS (session-status projection, no token fields) |
| ADR-083 | No client/network in adapter | PASS (boundary scan 0 errors) |
| ADR-084 | Release packaging + integrity | PASS (zip + manifest; real-mode run verified) |
| ADR-085 | GA readiness certification | In progress — final gate Phase 12 |
| ADR-088 | Unreal thin-boundary contract | PASS (this audit) |
| ADR-089 | C-ABI extension 1.2.0 relays | PASS (23 symbols, honest code-8 failures) |

## 13. Open items (forwarded to later phases)

- Non-host `dist/native` Windows/iOS/Android artifacts are a stale 18-symbol
  snapshot; the release pipeline rebuilds all 7 targets (CI) — must be re-run
  before GA packaging (Phase 8 note).
- iOS Simulator / Android x86_64 ABI variants are not linked (device arm64 only);
  acceptable scope, recorded for Known Limitations.
- No local Unreal toolchain — C++ validation is structural/boundary/smoke;
  a UBT compile is required on a host with UE 5.3/5.4 (Known Limitations).
- `CHANGELOG.md` Unreleased needs a 24C entry at release time.
