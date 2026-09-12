# MusterBox Unreal — Known Limitations

Current as of **release 1.0.0** (SDK 1.0.0, C ABI **1.2.0**, UE 5.3/5.4).
Each entry: scope, why it exists, and the path forward.

## 1. No local Unreal compile validation in CI of this audit

- **Scope:** A Unreal Build Tool toolchain was unavailable in the certification
  environment, so the adapter C++ was validated structurally (include/header
  parity, ownership matrix, boundary scan, C++ ABI smoke against the host
  library) rather than compiled by UBT.
- **Path:** the plugin must be compiled once on a UE 5.3/5.4 host (C++ project)
  as part of GA validation; `MusterBox.Build.cs` is written to fail loudly if a
  library or dependency is missing.

## 2. Windows import library requires LLVM tooling at package time

- **Scope:** `musterbox_ffi.lib` is generated from the DLL export table with
  `llvm-readobj` + `llvm-dlltool` (`scripts/package-unreal.sh`). The script
  auto-detects LLVM under Homebrew paths; if neither `llvm-dlltool` nor
  `llvm-readobj` is found, the plugin stages without the `.lib` and the Windows
  build will fail at link with a clear message.
- **Path:** install LLVM (or `brew install llvm`), or commit a pre-built
  `.lib`. The release pipeline runs on a Windows runner and can produce one
  from MSVC instead.

## 3. Platform/arch coverage

- Android ships **arm64-v8a only**; x86_64 (emulator/Chromebook) and armeabi-v7a
  are not auto-linked by `MusterBox.Build.cs`. The artifacts are staged by the
  release pipeline when present.
- iOS ships the **device** `libmusterbox_ffi.a`; the simulator variant
  (`IOS/Simulator/`) is staged but not auto-linked.
- Unsupported platforms (e.g. consoles) compile headers-only with
  `MBX_UNSUPPORTED_PLATFORM=1`; the runtime is gated at load time.
- **Path:** add a build-config entry per needed ABI (documented in `INSTALL.md`).

## 4. macOS/iOS dylib loadability

- On macOS the `libmusterbox_ffi.dylib` must be resolvable at process load
  (staged next to the game binary). Unreal's NonUFS `RuntimeDependencies`
  handles standard packaging; unusual signing/rpath setups may need manual
  embedding.
- **Path:** follow `INSTALL.md`; confirm the runtime line
  `MusterBox runtime OK (ABI 00010200, ...)` appears in the log.

## 5. Polling event model

- The SDK outbox is drained on the game thread each tick (ADR-025 polling;
  callbacks across the ABI are intentionally not used). A high event rate means
  per-event JSON parse on the game thread. `PollEvents(MaxEvents)` is the
  explicit manual-drain escape hatch for batching.
- **Path:** keep per-tick event volume bounded; batch via `PollEvents`.

## 6. No console/analytics-provider integration

- The plugin is a thin SDK relay. There is no built-in analytics-dashboard
  push, crash reporter, or ad-provider bridge.
- **Path:** consumers integrate `OnEventReceived`/`SubmitEvent` with their own
  provider stack.

## 7. Editor-only module does not function in packaged builds

- `MusterBoxEditor` (Tools → MusterBox diagnostics) is Editor-type; it is not
  present in shipping builds. Runtime behavior is unaffected.
- **Path:** expected by design.

## 8. No C#/BP-generated API for the editor diagnostics panel

- The diagnostics window is Slate/C++ only; no Blueprint-exposed editor API.
- **Path:** not needed for GA; add if editor scripting users require it.
