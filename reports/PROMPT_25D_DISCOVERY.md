# PROMPT 25D — Unreal Engine Adapter: Discovery Report

**Repo:** `/Users/mac/App_Projects/musterbox-sdk`
**Date:** 2026-08-04
**Status:** Discovery complete — gap-fill + re-certify (24A/24B/24C built and
certified the adapter PRODUCTION READY; 25D verifies it, closes the remaining
brief gaps, and produces the 25D deliverables).

---

## 1. Executive summary

The Unreal Engine adapter (`adapters/unreal/`) already exists and was certified
**PRODUCTION READY** by prior milestones 24A/24B/24C (all PASS). The 25D brief
was therefore executed as a **gap-fill + re-certification**: audit the existing
implementation against every 25D requirement, fix the genuine gaps and doc
defects found, produce the 25D-named reports, and re-run the certification
gates. Nothing was rebuilt from scratch; the certified thin-boundary
architecture (ADR-088) is confirmed intact.

## 2. What was inspected (Phase 1 audit)

### 2.1 Unreal Module architecture
- **Runtime module** `Source/MusterBox/` (`MusterBox.Build.cs`, UE 5.3+,
  `Public/` + `Private/`): `MusterBoxModule` (IModuleInterface + ABI gate),
  `MusterBoxSubsystem` (UGameInstanceSubsystem + FTickableGameObject),
  `MusterBoxNative` (C ABI wrapper), `MusterBoxTypes`, `MusterBoxFunctionLibrary`,
  `MusterBoxAsyncActions`.
- **Editor module** `Source/MusterBoxEditor/` (`MusterBoxEditor.Build.cs`,
  LoadingPhase `PostEngineInit`): a read-only Slate diagnostics window
  (`Tools → MusterBox → Open Diagnostics`) showing runtime availability, ABI
  version, SDK/protocol version, subsystem state. **Note:** ARCHITECTURE.md
  previously described phantom files (`MusterBoxBlueprintValidator.cpp`,
  `MusterBoxEditorStyle.cpp`) — the actual editor module is a diagnostics panel
  (defect D1, fixed in Phase 9).
- **Plugin descriptor** `MusterBox.uplugin`: Runtime + Editor modules,
  `EngineVersion 5.4.0`, `MinimumEngineVersion 5.3.0`, no external plugins,
  valid FileVersion 3 (the 24C invalid-field defect was already fixed).

### 2.2 UObject lifecycle
- Single `UMusterBoxSubsystem` per GameInstance. `Initialize()` (subsystem)
  creates the subsystem; `Initialize(config)` calls `musterbox_create`;
  `Deinitialize()` routes through `DestroySdk()` so a GameInstance teardown
  never leaks a handle. Shutdown ordering is bounded-wait (30 s) for in-flight
  workers before the native `destroy` (no use-after-free).

### 2.3 Blueprint-callable APIs
- `UMusterBoxFunctionLibrary` (static): `GetMusterBox(WorldContext)`,
  `IsRuntimeAvailable(WorldContext)`, `LoadConfigFromFile`.
- `UMusterBoxSubsystem` (all BlueprintCallable): `Initialize`, `Start`,
  `Shutdown(Mode)`, `IsAvailable`, `IsInitialized`, `Authenticate`,
  `Logout`, `RefreshSession`, `GetSessionStatus`, `GetSessionStatusJson`,
  `PurchaseRequest/Verify/Report`, `SubmitEvent`, `PollEvents`,
  `GetStatusJson`, `GetStatus`, `GetDiagnosticsJson`, `GetDiagnostics`,
  `GetSDKVersion`.

### 2.4 Async Blueprint nodes
- `UMusterBoxAsyncActionBase` (abstract) — shared FFI error capture.
- `AsyncAuthenticate`, `AsyncRefreshSession`, `AsyncPurchase` (Request/Verify/
  Report), `AsyncLogout` — all `BlueprintInternalUseOnly` + WorldContext,
  Success/Failure pins, `SetReadyToDestroy()` on completion. No native pointer
  reaches Blueprint.

### 2.5 Delegates
- 12 dynamic multicast `BlueprintAssignable` delegates declared in
  `MusterBoxTypes.h` (after the structs so the async-actions header is
  self-contained). Delegate surface matches API_REFERENCE.md exactly.
  **Defect D2:** ARCHITECTURE.md §6 listed an `OnDiagnosticsUpdated` delegate
  that does not exist in code (diagnostics are polled via `GetDiagnostics()`);
  removed in Phase 9.

### 2.6 Tick system
- `UMusterBoxSubsystem` is `FTickableGameObject`. `Tick()` is the **only** place
  the SDK outbox is drained (game thread; ADR-025 polling model). Pending async
  results are drained first, then a bounded `poll_event` loop, then a
  rate-limited status refresh (every 600 ticks ≈ 10 s at 60 fps).
  `IsTickable()` returns `bInitialized` only — zero cost when idle.

### 2.7 WebAssembly / browser compatibility
- Native targets bind the frozen C ABI (`musterbox_ffi`, 23 symbols, ABI
  1.2.0). An Unreal **HTML5 target is future work**: it would bind the certified
  wasm runtime (`@musterbox/sdk-wasm`) through the JSON-string bridge contract
  (ADR-087) — same C++/Blueprint surface, no adapter changes (documented in
  INSTALL.md §Platforms). Not built in 25D (no UBT host for HTML5).

### 2.8 Packaging model
- `scripts/package-unreal.sh <version> [--mock]`: stages `adapters/unreal/`,
  adds native libs from `dist/native/<triple>/`, samples from
  `examples/unreal-basic/Source/DemoGame`, generates the Windows import library
  via llvm-dlltool, writes an in-archive `version-manifest.json`, and zips to
  `dist/unreal/musterbox-unreal-<version>.zip`. Real-binary verification of
  every shipped native lib (fails on placeholders).
- Current `dist/unreal/musterbox-unreal-1.0.0.zip` exists and is **up to date**
  (zip mtime ≥ newest adapter file mtime). SHA256SUMS entry
  `1aa20e30674314affc94787e7216340fca7c74cc355874e39dfc05dad056c9da` present.
- 24C documented the full packaging pipeline (zip + manifest + checksums +
  import lib) as PASS.

### 2.9 Plugin layout
- Matches Epic conventions and the documented layout: `Source/`, `Content/`,
  `Resources/`, `Docs/`, `Examples/`, `Tests/`, `ThirdParty/`. The `Docs/`
  mirror inside the plugin is missing `README.md` (only lives under
  `docs/unreal/`); intentional (README is a repo-level pointer) but noted.

### 2.10 UE version matrix
- Plugin: `EngineVersion 5.4.0`, `MinimumEngineVersion 5.3.0` → **UE 5.3, 5.4**.
- `compatibility-matrix.json`: unreal `versions: ["5.3","5.4"]`, `minimum: 5.3`,
  `package: MusterBox`.
- **UE 5.2 is NOT supported** (Build.cs + uplugin gate at 5.3). The 25D brief
  lists UE5.2+; this is a documented deviation — the adapter targets the current
  LTS 5.3/5.4 line. No code path depends on 5.4-only APIs (verified: only
  `EngineVersion` metadata names 5.4), so 5.3 is the floor.

## 3. Certified building blocks (24A/24B/24C — verified, not redone)

| Domain | Evidence | Status |
|---|---|---|
| Thin boundary / C-ABI binding | `MusterBoxNative.cpp` — 23 symbols, UTF-8 marshaling, ownership matrix, thread-local FFI error detail | OK |
| ABI gate | `FMusterBoxModule::IsSdkRuntimeAvailable` == `0x00010200` | OK |
| No duplicated logic | No auth/refresh/retry/queue/protocol logic; only type conversion + lifecycle wiring + forwarding | OK |
| Async bridging | Worker-pool + game-thread queue (Unity ThreadDispatcher analogue) | OK |
| Purchases | 3 JSON relays through one shared worker; SDK owns all purchase logic | OK |
| Automation tests | `Tests/MusterBoxAutomationTests.cpp` (5 specs: ABI gate, lifecycle, event shape, session relays, purchase relays) | OK |
| Boundary enforcement | `check-sdk-boundaries.sh` scans `adapters/unreal/Source` + `Tests` for endpoint literals + HTTP/WS clients | OK |
| SDK_BOUNDARIES.md | Unreal section present (line 60) | OK |

## 4. Gaps vs the 25D brief (to close in this milestone)

| # | 25D requirement | Current state | Action |
|---|---|---|---|
| G1 | `reports/PROMPT_25D_DISCOVERY.md` | missing | this report |
| G2 | `docs/unreal/AUTHENTICATION.md` | missing | create |
| G3 | `docs/unreal/EVENTS.md` | missing | create |
| G4 | `docs/unreal/CONFIGURATION.md` | missing | create |
| G5 | `docs/unreal/QUICKSTART.md` update | exists (config sample uses `{"game":{"id":...}}`; the real required field is `game.game_id`) | fix config sample + add links |
| G6 | `docs/unreal/API_REFERENCE.md` update | exists, accurate | add cross-links to new docs; no API change |
| G7 | `docs/SDK_BOUNDARIES.md` update | unreal entry exists | refresh date + cross-ref new docs |
| G8 | Samples `examples/unreal-auth/`, `examples/unreal-events/`, `examples/unreal-purchases/` | only `unreal-basic` | create 3 sample projects (source-only, mirroring unreal-basic) |
| G9 | `reports/PROMPT_25D_UNREAL_PRODUCTION_REPORT.md` | missing | produce (Phase 12) |
| G10 | `docs/decisions/ADR-091-unreal-engine-adapter-thin-boundary.md` | ADR-091 is **taken by Bevy**; the Unreal thin-boundary ADR already exists as **ADR-088** | map the brief's ADR request to ADR-088 (repo precedent: ADR-088's own note renumbers brief-suggested ADR numbers); no duplicate ADR |
| G11 | Packaging refresh | zip up-to-date today, but G2–G4/G8 add content | repack after docs/samples land; update SHA256SUMS + manifest |
| G12 | UE5.2 | unsupported by design (5.3 floor) | document in CONFIGURATION/INSTALL; no code change |

## 5. Defects found during this audit (fixed in this milestone)

| # | Defect | Location | Fix |
|---|---|---|---|
| D1 | Phantom editor files `MusterBoxBlueprintValidator.cpp` / `MusterBoxEditorStyle.cpp` described | `docs/unreal/ARCHITECTURE.md` §2 | Correct to the real diagnostics-panel editor module |
| D2 | Non-existent `OnDiagnosticsUpdated` delegate documented | `docs/unreal/ARCHITECTURE.md` §6 | Remove from the delegate table (diagnostics are polled via `GetDiagnostics()`) |

## 6. Boundary rules re-confirmed (ADR-088)

- Adapter may only: lifecycle wiring, UObject exposure, Blueprint APIs, engine
  event forwarding, I/O conversion, async callback bridging.
- Never: auth workflows, credential storage, refresh orchestration, retry,
  event sequencing, protocol parsing, session state machines, HTTP/WS
  networking, endpoint paths, wallet/purchase orchestration, error
  classification, security decisions.
- Tokens never cross the ABI (ADR-082). SDK is polled, never callback-driven
  (ADR-025).

## 7. Key facts driving 25D execution

1. **Binding path:** C ABI (`musterbox_ffi`, 23 symbols, ABI 1.2.0) — the Unity
   model. HTML5 future: certified wasm via JSON-string bridge contract.
2. **Polling cadence:** game-thread `Tick()` drains `poll_event` each frame;
   JSON copied to `FString` before any UObject access.
3. **Async:** blocking FFI calls run on the worker pool; results marshal back via
   the game-thread queue drained in `Tick()`.
4. **Handle safety:** bounded wait on in-flight workers before `destroy`;
   `Deinitialize()` guarantees shutdown+destroy on game exit.
5. **Docs are mirrored** from `docs/unreal/` to `adapters/unreal/Docs/` (only
   README is intentionally repo-only). New docs must be mirrored to keep the
   packaged plugin self-contained.
6. **Nothing committed.** HEAD remains `2db1fdd`; all adapter work is untracked
   in the working tree.

## 8. Deliverable for this phase

This report. Next: Phase 9 docs (AUTHENTICATION.md, EVENTS.md, CONFIGURATION.md +
QUICKSTART/API_REFERENCE/SDK_BOUNDARIES + ARCHITECTURE defect fixes), Phase 10
samples (unreal-auth / unreal-events / unreal-purchases), Phase 11 packaging
(repack + checksums + manifest), Phase 12 certification gates +
`PROMPT_25D_UNREAL_PRODUCTION_REPORT.md`.
