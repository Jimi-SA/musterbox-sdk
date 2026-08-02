# ADR-057: Cross-Platform Native Library Distribution

## Status

Accepted

## Context

The MusterBox SDK must support Windows, macOS, Linux, Android, and iOS. Native libraries must be compiled for each platform and distributed as part of the Unity package.

## Decision

### Build targets

| Platform | Rust target | Library name | Unity folder |
|---|---|---|---|
| Windows x86_64 | `x86_64-pc-windows-gnu` | `musterbox_ffi.dll` | `Plugins/Windows/` |
| macOS x86_64 | `x86_64-apple-darwin` | `libmusterbox_ffi.dylib` | `Plugins/macOS/` |
| macOS arm64 | `aarch64-apple-darwin` | `libmusterbox_ffi.dylib` | `Plugins/macOS/` |
| Linux x86_64 | `x86_64-unknown-linux-gnu` | `libmusterbox_ffi.so` | `Plugins/Linux/` |
| Android arm64 | `aarch64-linux-android` | `libmusterbox_ffi.so` | `Plugins/Android/` |
| iOS arm64 | `aarch64-apple-ios` | `libmusterbox_ffi.a` | `Plugins/iOS/` |

### Build automation

- `musterbox build --target all` builds all targets sequentially.
- Cross-compilation toolchains must be installed separately (documented in CLI output).
- Release builds use `--release` for optimized libraries.

### Unity plugin system

- Unity automatically selects the correct native library based on platform.
- The `BuildProcessor` editor script verifies native library presence at build time.

### Distribution

- Libraries are bundled in the Unity package `Plugins/` folder.
- The `.tgz` archive includes all platform libraries.
- Engine adapter plugins may redistribute only the required platform library.

## Consequences

- 6 platform targets = 6 builds per release.
- Cross-compilation requires toolchain setup (documented by `musterbox doctor`).
- Unity's plugin system handles platform selection automatically.
- The build command reports missing toolchains and provides guidance.

## Alternatives Considered

- **Universal binary (macOS)**: Both x86_64 and arm64 can be merged via `lipo`.
- **Android fat AAR**: Possible but adds complexity; per-architecture build is simpler.
- **iOS framework**: Static library works with Unity's iOS build pipeline.
