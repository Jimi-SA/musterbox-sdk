# MusterBox Unreal — Plugin Guide

How the **MusterBox** plugin is structured, built, and packaged.

## Layout

```
MusterBox.uplugin            # descriptor: Runtime (MusterBox) + Editor (MusterBoxEditor)
Source/
  MusterBox/                 # Runtime module — game/target load
    MusterBox.Build.cs       # deps + ThirdParty MusterBoxSDK linkage
    Public/  MusterBoxModule.h, MusterBoxSubsystem.h, MusterBoxNative.h,
             MusterBoxTypes.h, MusterBoxFunctionLibrary.h, MusterBoxAsyncActions.h
    Private/ MusterBoxModule.cpp, MusterBoxSubsystem.cpp, MusterBoxNative.cpp,
             MusterBoxFunctionLibrary.cpp, MusterBoxAsyncActions.cpp
  MusterBoxEditor/           # Editor-only module (ABI gate surfaced in editor log)
ThirdParty/MusterBoxSDK/
  include/musterbox_ffi.h    # authoritative C ABI header (copied from include/)
  lib/<platform>/...         # populated by package-unreal.sh from dist/native/<triple>/
Content/                     # plugin content (icons, example assets)
Resources/                   # Icon128.png etc.
Docs/                        # INSTALL, QUICKSTART, BLUEPRINT_GUIDE, CPP_GUIDE, PLUGIN_GUIDE
Examples/                    # pointer to examples/unreal-basic/
Tests/                       # automation spec source (MusterBoxAutomationTests.cpp)
```

## Conventions

- **Epic plugin standards:** FileVersion 3 descriptor, explicit module loading
  phases (`Default` for Runtime, `PostEngineInit` for Editor), `CanContainContent`
  true, module names prefixed with the plugin name.
- **Dependency flow (ADR-081):** the Editor module depends on the Runtime
  module; the Runtime module never depends on editor/UnrealEd.
- **No binaries committed:** the plugin ships source + the C header; native
  libraries are supplied by the release distribution (see `INSTALL.md`).

## Build

```
# From a UE project with the plugin installed:
UnrealBuildTool YourGameEditor Mac Development \
  -Project=YourGame.uproject -TargetType=Editor -Progress
```

## Packaging

`scripts/package-unreal.sh <version>` assembles a distributable plugin zip into
`dist/unreal/`:

1. Stages `adapters/unreal/` (source + header + Docs + Tests) from a temp copy.
2. Copies native libraries from `dist/native/<triple>/` into
   `ThirdParty/MusterBoxSDK/lib/<platform>/` using the INSTALL mapping.
3. Verifies every copied library is a real ELF/Mach-O/PE/ar binary ≥ 100 bytes
   (`file -b`), unless `--mock` is passed.
4. Writes `dist/unreal/musterbox-unreal-<version>.zip` with a version manifest
   and is included in `dist/checksums/SHA256SUMS` + SBOM + compatibility
   manifest at release time.

## CI / release wiring (24A foundation)

- `scripts/check-sdk-boundaries.sh` scans `adapters/unreal/` for forbidden
  endpoint literals and purchase tokens (no adapter networking).
- `scripts/package-unreal.sh` is added to the release packaging set alongside
  `package-unity.sh` / `package-godot.sh`.
- `compatibility-matrix.json` + `docs/compatibility/COMPATIBILITY_MATRIX.md`
  list Unreal (UE 5.3+).
- A UBT compile cannot run in this repository's CI (no UE install); structural,
  boundary, and ABI-symbol gates cover the adapter, and the
  `MusterBox.Runtime.*` automation specs run on the user's UE project
  (graceful EarlyExit without the library). This matches the Unity WebGL /
  Cocos editor-gated posture.
