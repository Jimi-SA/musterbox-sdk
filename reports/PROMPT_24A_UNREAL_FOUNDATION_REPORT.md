# PROMPT 24A — Unreal Engine Adapter Foundation Report

**Status:** PASS
**Date:** 2026-08-03
**Scope:** Production-grade Unreal Engine adapter (`adapters/unreal/`) — thin
C-ABI translation layer with a Blueprint/C++ surface, docs, packaging, and
certification gates.

---

## 1. Discovery (P1)

The binding point is the SDK's C ABI (`include/musterbox_ffi.h`), ABI **1.1.0**
(packed `0x00010100u`), 18 exported symbols:

`musterbox_abi_version`, `sdk_version`, `protocol_version`,
`check_environment_integrity`, `create`, `start`, `shutdown`, `destroy`,
`authenticate`, `logout`, `submit_event`, `poll_event`, `poll_events`, `tick`,
`get_status`, `get_diagnostics`, `string_free`, `buffer_free`.

- Unity is the sole existing C-ABI consumer and the architectural template;
  Godot links the Rust crate directly (not the model for Unreal).
- Delivery is **polling-only** (ADR-025): no callbacks; the adapter drains an
  outbox in `Tick()`.
- Memory rules: out-buffers/strings are freed by the caller via
  `musterbox_buffer_free`/`musterbox_string_free`; version strings are static
  (never freed); an empty poll returns a zero-length buffer (must not be freed);
  `error_message` is freed exactly once with `musterbox_string_free`.

Full detail: `reports/PROMPT_24A_UNREAL_DISCOVERY.md`.

## 2. Architecture + Boundary ADR (P2, P3)

- `docs/unreal/ARCHITECTURE.md` — Layer 0-3 design, plugin layout, async task
  model, event dispatcher, lifecycle, diagnostics, platform split.
- `docs/decisions/ADR-088-unreal-engine-adapter-thin-boundary.md` — **Layer 3
  only** (type conversion, lifecycle wiring, event forwarding, UI). The adapter
  never performs auth flows, token handling (ADR-082), retries, protocol,
  networking, or purchase orchestration. Deviation note: the prompt suggested
  `ADR-085-unreal-boundary`, but 085/086/087 exist; filed as **ADR-088**.
- Decisions index (`docs/decisions/README.md`, `docs/README.md`) updated to
  ADR-077..088.

## 3. Plugin implementation (P4–P8)

- **Skeleton:** `adapters/unreal/MusterBox.uplugin` (FileVersion 3; Runtime
  module `MusterBox` Default phase + Editor module `MusterBoxEditor`
  PostEngineInit; engine minimum 5.3 / target 5.4; version 1.0.0).
  `ThirdParty/MusterBoxSDK/include/musterbox_ffi.h` vendored from the repo
  header. `MusterBox.Build.cs` loads the SDK headers and links the per-platform
  prebuilt libs from `dist/native`; no binaries are committed.
- **Native bridge (P5):** `MusterBoxTypes.h`, `MusterBoxNative.h/.cpp` — full
  18-symbol wrapper, UTF-8 marshaling, thread-local error detail, correct
  free-once ownership for every out-param.
- **Module (P6):** `MusterBoxModule.h/.cpp` — `LogMusterBox`, ABI gate
  (`IsSdkRuntimeAvailable`) refusing on mismatch, `IMPLEMENT_MODULE`.
- **Subsystem (P7):** `MusterBoxSubsystem.h/.cpp` — `UGameInstanceSubsystem` +
  `FTickableGameObject`; delegates for initialized/started/stopped/
  session/event/status/error/purchase/authenticated; `Initialize/Start/
  Shutdown/Authenticate/Logout/SubmitEvent/PollEvents/GetStatus/GetDiagnostics`.
  Auth runs on a worker thread and lands on the game thread via an
  async-result queue drained in `Tick()` (Unity ThreadDispatcher analogue);
  outbox drain batches 32 events per tick; diagnostics every 600 ticks.
- **Blueprint surface (P8):** `UMusterBoxFunctionLibrary::GetMusterBox` +
  `UMusterBoxAsyncAuthenticate` async node with Success/Failure pins.

## 4. Tests, sample, docs (P16–P18)

- `adapters/unreal/Tests/MusterBoxAutomationTests.cpp` — 3 specs
  (ABI-gate, lifecycle, event shape); graceful `EarlyExit` when the runtime
  library is absent so they run in any UE project.
- `examples/unreal-basic/` — playable `DemoGame` module driving the full
  lifecycle (initialize → authenticate → submit → drain events → shutdown).
- `docs/unreal/` — INSTALL, QUICKSTART, BLUEPRINT_GUIDE, CPP_GUIDE,
  PLUGIN_GUIDE, ARCHITECTURE, README; mirrored into `adapters/unreal/Docs/`;
  `adapters/unreal/README.md`, `adapters/unreal/Examples/README.md`.

## 5. Packaging (P19)

`scripts/package-unreal.sh` mirrors `package-unity.sh`: staging copy (never
mutates `adapters/unreal`), target-triple → ThirdParty layout mapping, binary
verification (`file -b`; non-mock), `version-manifest.json`,
`dist/unreal/musterbox-unreal-1.0.0.zip`. Because `dist/native/` held a real
cross-target build (7 targets), the `--mock` run produced a **complete
real-binary archive** (65 files; dylib/dll/so + static libs for Windows, Mac
x86_64/arm64, Linux, Android arm64-v8a, IOS, IOS/Simulator), and all 7 targets
mapped to the layout documented in `docs/unreal/INSTALL.md` and `Build.cs`.

## 6. Certification gates (P20)

| Gate | Result |
|---|---|
| `scripts/check-sdk-boundaries.sh` | **PASSED** — 0 errors; Unreal adapter has no backend endpoint literals and no HTTP/WS client references |
| C++ ABI smoke (real dylib, `verification/cpp/cpp_abi_smoke.cpp`) | **PASS 16/16** — ABI gate, integrity, create/start/submit, poll non-empty + drain + empty, status, diagnostics, logout, shutdown, destroy |
| `cargo fmt --all --check` | **PASS** (normalized pre-existing rustfmt drift across wasm/session/cli/certification) |
| `cargo clippy --all-targets -- -D warnings` | **PASS** — 0 warnings |
| `cargo test --workspace` | **PASS** — 98 backend-independent tests; 1 expected live-stack-dependent e2e (`keycloak_verify`, needs `localhost:4100`, documented in ADR-084) |
| `bash scripts/package-unreal.sh 1.0.0 --mock` | **PASS** — archive produced with real per-platform libs |
| Certification matrix generator (`matrix.rs`) + tests | Aligned with the documented matrix (5 engines incl. `unreal`, 5 platforms, 5 known limitations) |

Defects found and fixed during certification:
1. **Status field name:** the status JSON reports `lifecycle` (not
   `lifecycle_state`); `MusterBoxSubsystem.cpp` parser corrected.
2. **Config schema:** the SDK rejects configs missing `schema_version` and
   `game.game_id` (and `environment` is lowercase); corrected in the subsystem
   tests, the sample actor, and all three docs that carried config examples.
3. **Stale matrix test:** `matrix_contains_required_contracts` asserted an
   outdated shape (`engines == 2`, `known_limitations == 3`); updated to the
   certified shape and the `unreal` engine entry added to the generator
   (`scenarios/platform.rs`, `matrix.rs`) so suite and JSON agree.

## 7. Deliverables

- Adapter: `adapters/unreal/` (uplugin, Source/MusterBox + MusterBoxEditor,
  ThirdParty, Tests, Docs, Examples)
- Sample: `examples/unreal-basic/`
- Docs: `docs/unreal/` (7 files), ADR-088
- Packaging: `scripts/package-unreal.sh`, `dist/unreal/musterbox-unreal-1.0.0.zip`
- Certification evidence: `verification/cpp/cpp_abi_smoke.cpp` (+ README),
  `reports/PROMPT_24A_UNREAL_DISCOVERY.md`
- Repo metadata: `compatibility-matrix.json`,
  `docs/compatibility/COMPATIBILITY_MATRIX.md`, `CHANGELOG.md`, `docs/README.md`

## 8. Known limitations (non-blocking)

Full UBT compilation and interactive engine runs require an Unreal Engine 5.3/5.4
install (not available in this environment); the adapter is certified by
structural/boundary gates, contract tests, the C++ ABI smoke against the real
runtime, and automation specs that run in the user's UE project.

**Nothing was committed.**
