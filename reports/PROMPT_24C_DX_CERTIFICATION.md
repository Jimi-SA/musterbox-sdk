# PROMPT 24C — Unreal Adapter DX Certification

**Status:** PASS
**Date:** 2026-08-04
**Scope:** Developer-experience certification of `adapters/unreal/` across the
whole lifecycle: install, first run, Blueprint discoverability, error
visibility, editor tooling, samples, automation, docs, and packaging.
**Verdict:** The plugin meets GA DX bar. Two gaps found during this walk were
fixed (samples now ship in the package; async nodes surface real FFI errors).

---

## 1. Install experience (PASS)

- Copy plugin → enable in `.uproject` → drop platform lib into
  `ThirdParty/MusterBoxSDK/lib/<platform>/`. `MusterBox.Build.cs` now **fails
  loudly with an actionable message** when the lib is missing (no more silent
  headers-only build that worked but did nothing at runtime).
- Windows import lib is auto-generated at package time — no manual `lib.exe`
  step (verified: 23 exports in the packaged DLL, matching `.lib` produced by
  the script).
- `INSTALL.md` matrix verified against `MusterBox.Build.cs` mapping; stale
  "headers-only fallback" and "ABI 00010100" claims corrected; simulator /
  Android-x86_64 variants documented as not auto-linked.

## 2. First run (PASS)

- `QUICKSTART.md` walks Initialize → Start → Authenticate → SubmitEvent →
  PollEvents → Logout → Shutdown with a runnable graph reference.
- The log line `LogMusterBox: MusterBox runtime OK (ABI 00010200, ...)` is the
  documented success signal; automation tests (`Automation RunTests MusterBox`)
  verify ABI bindings against a real library.

## 3. Blueprint discoverability (PASS)

- Everything is under the **MusterBox** category: `BlueprintPure`/`BlueprintCallable`
  accessors with `WorldContext`, 8 dynamic delegates all `BlueprintAssignable`,
  4 `BlueprintAsyncActionBase` nodes with Success/Failure pins, all structs
  `BlueprintType` with `BlueprintReadOnly` fields, enums `BlueprintType`.
- No native/FFI types leak into Blueprint; `EMusterBoxPurchaseRelay` is the only
  purchase-facing enum.

## 4. Error visibility (PASS — fixed during certification)

- **Before:** the Authenticate async node packed the session id into the error
  message on failure; refresh conflated "nothing to refresh" with failure.
- **Now:** every async node captures the real `OnError` (FFI `code`/`message`)
  via a shared `UMusterBoxAsyncActionBase::OnAsyncError` UFUNCTION and replays it
  on the Failure pin. `Async Refresh Session` maps `{"refreshed":false}` to
  `Success(false)` and reserves Failure for a rejected call. Purchase relays
  surface code 8 (`SessionNotAuthenticated`) verbatim.
- The FFI ownership matrix is enforced (free-once), so error strings never
  dangle or double-free.

## 5. Editor tooling (PASS)

- `Tools → MusterBox` opens the Slate diagnostics window: runtime availability,
  ABI version, SDK/protocol versions, editable from C++ via
  `FMusterBoxEditorModule::OpenDiagnosticsWindow()`. Unused `EditorStyle`/
  `Blutility` deps removed (uses `FAppStyle`).

## 6. Samples (PASS — fixed during certification)

- **Before:** the package's `Examples/` folder shipped only a pointer README;
  the runnable sample lived at the repo root.
- **Now:** `package-unreal.sh` stages `examples/unreal-basic/Source/DemoGame/`
  into `Examples/DemoGame/` in the zip, so `MusterBoxDemoActor` (lifecycle +
  async-logout handshake) and `MusterBoxPurchaseDemoActor` (BeginPlay →
  Initialize → Start → PurchaseRequest → OnPurchaseResult → StepPurchaseVerify)
  are runnable straight from the package. Verified present in the built zip.

## 7. Automation (PASS)

- `Tests/MusterBoxAutomationTests.cpp` — `MusterBox.Runtime.*` specs including
  the ABI gate, lifecycle, event shape, session relays, and the purchase
  relay code-8 path (`FMusterBoxPurchaseRelayTest`). EarlyExit gracefully when
  the library is absent so a green run with the library installed proves the
  bindings.

## 8. Docs (PASS)

Complete, mirrored set in `adapters/unreal/Docs/` and `docs/unreal/`:
INSTALL, QUICKSTART, BLUEPRINT_GUIDE, CPP_GUIDE, PURCHASES, PLUGIN_GUIDE,
ARCHITECTURE, README, plus the two new **API_REFERENCE.md** and
**TROUBLESHOOTING.md** (this phase). All doc indexes updated; all ABI-1.2.0.

## 9. Packaging (PASS)

- `dist/unreal/musterbox-unreal-1.0.0.zip` (137 MB): 7 target libraries (all
  **23-symbol**, rebuilt locally this audit), auto-generated Windows import lib,
  `version-manifest.json`, vendored `musterbox_ffi.h` (byte-identical to
  canonical), source, tests, docs, and the sample module.
- `dist/checksums/SHA256SUMS` regenerated and verified (`shasum -a 256 -c` OK).

## 10. Residual DX notes (non-blocking)

- `MBX_UNSUPPORTED_PLATFORM=1` platforms (e.g. console ports) compile headers
  only and are gated at runtime — intentional, documented in `INSTALL.md`.
- Android x86_64 / iOS Simulator ABIs are staged but not auto-linked (see
  `INSTALL.md`); a build-config addition is the prescribed path.
