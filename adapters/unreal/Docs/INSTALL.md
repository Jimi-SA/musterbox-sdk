# MusterBox Unreal — Installation

Applies to the **MusterBox** Unreal Engine 5 plugin (`adapters/unreal/`),
SDK 1.0.0, C ABI 1.2.0.

## Requirements

- Unreal Engine **5.3+** (tested target 5.4), C++ project (Blueprint-only
  projects must enable "C++ classes" or use a precompiled plugin).
- The **MusterBox native runtime** for your platform, from the release
  distribution (`dist/native/<triple>/`) or built locally:
  `cargo build --release --package musterbox-ffi` (produces
  `libmusterbox_ffi` + `musterbox_ffi` static/dynamic per platform).
- No Unreal module is required at runtime beyond Core/CoreUObject/Engine.

## 1. Install the plugin

Copy the `adapters/unreal/` directory into your project:

```
YourProject/Plugins/MusterBox/
```

Enable it in `YourProject.uproject`:

```json
{
  "Plugins": [ { "Name": "MusterBox", "Enabled": true } ]
}
```

## 2. Install the native library

The plugin does **not** ship binaries (they come from the release pipeline).
Create the platform folder and copy the matching artifact:

| Platform | Path under `ThirdParty/MusterBoxSDK/lib/` | Artifact |
|---|---|---|
| Windows x64 | `Windows/musterbox_ffi.dll` + `Windows/musterbox_ffi.lib` | `dist/native/x86_64-pc-windows-msvc/musterbox_ffi.dll` |
| macOS x64 | `Mac/x86_64/libmusterbox_ffi.dylib` | `dist/native/x86_64-apple-darwin/libmusterbox_ffi.dylib` |
| macOS arm64 | `Mac/arm64/libmusterbox_ffi.dylib` | `dist/native/aarch64-apple-darwin/libmusterbox_ffi.dylib` |
| Linux x64 | `Linux/libmusterbox_ffi.so` | `dist/native/x86_64-unknown-linux-gnu/libmusterbox_ffi.so` |
| Android arm64 | `Android/arm64-v8a/libmusterbox_ffi.so` | `dist/native/aarch64-linux-android/libmusterbox_ffi.so` |
| iOS | `IOS/libmusterbox_ffi.a` | `dist/native/aarch64-apple-ios/libmusterbox_ffi.a` |

The `ThirdParty/MusterBoxSDK/lib/` layout mirrors the Unity adapter's
`Plugins/` mapping. `MusterBox.Build.cs` **hard-requires** the matching library
for the current platform and fails the build with an actionable message when it
is missing — there is no silent headers-only fallback. Windows additionally
needs the import library `musterbox_ffi.lib` (generated automatically at package
time by `scripts/package-unreal.sh`; a hand-rolled equivalent:
`llvm-readobj --coff-exports <dll>` → `.def` → `llvm-dlltool -m i386:x86-64
-d file.def -l musterbox_ffi.lib`).

Advanced variants staged by the release pipeline but **not** auto-linked by
`MusterBox.Build.cs`: `IOS/Simulator/libmusterbox_ffi.a` (x86_64 simulator,
link manually for sim-only tooling) and Android x86_64 (`dist/native`
`x86_64-linux-android`, for emulator/Chromebook targets — file a build-config
addition if you need it).

## 3. Verify installation

- Open the project; the output log should show:
  `LogMusterBox: MusterBox runtime OK (ABI 00010200, SDK 1.0.0, protocol 1.0)`.
- Run the automation tests:
  ```
  YourProject.exe -ExecCmds="Automation RunTests MusterBox; Quit"
  ```
  Expect `MusterBox.Runtime.*` specs to pass (they EarlyExit gracefully when
  the library is absent, so a passing run with the library installed proves
  the ABI bindings work).

## 4. Troubleshooting

| Symptom | Cause / fix |
|---|---|
| Build fails: `MusterBox SDK runtime not found for <platform>` | Library missing from `ThirdParty/MusterBoxSDK/lib/<platform>/`; install the matching artifact from the release distribution |
| `MusterBox runtime not loaded (musterbox_abi_version()==0)` | Library present but not loadable (missing dylib rpath / delay-load DLL next to the binary) |
| `MusterBox ABI mismatch: adapter expects 00010200, runtime reports ...` | Wrong runtime version; install matching ABI 1.2.0 |
| Link errors referencing `musterbox_*` | Import library missing for Windows (see §2) |

See `docs/unreal/QUICKSTART.md` for the first lifecycle, and
`docs/unreal/PLUGIN_GUIDE.md` for packaging into a distributable plugin.
