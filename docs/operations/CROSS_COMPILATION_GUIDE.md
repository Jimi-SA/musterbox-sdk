# Cross-Compilation Guide

This guide documents how to build the MusterBox FFI shared libraries for all
seven supported release targets from a single host machine, and how the
toolchain is installed and verified.

## Supported targets

| Target triple | Platform | Build method |
|---|---|---|
| `x86_64-unknown-linux-gnu` | Linux x86_64 | `cargo zigbuild` (zig as C toolchain) |
| `x86_64-apple-darwin` | macOS Intel | native `cargo build` |
| `aarch64-apple-darwin` | macOS Apple Silicon | native `cargo build` |
| `x86_64-pc-windows-msvc` | Windows x86_64 | `cargo xwin` (real MSVC CRT + SDK) |
| `aarch64-linux-android` | Android arm64 | `cargo ndk` (Android NDK) |
| `aarch64-apple-ios` | iOS arm64 | native `cargo build` (Xcode CLT) |
| `x86_64-apple-ios` | iOS simulator x86_64 | native `cargo build` (Xcode CLT) |

The FFI crate is `crates/musterbox-ffi` and produces `libmusterbox_ffi.{so,
dylib}` / `musterbox_ffi.dll` / `libmusterbox_ffi.a` per target.

## Why zig/zxwin/ndk?

`ring v0.17` (a dependency of the TLS stack) compiles C and asm via the `cc`
crate, so each target needs a working C toolchain. macOS does not ship a
Linux GCC cross compiler, so we install one:

- **Linux**: zig's bundled C compiler (`cargo zigbuild`).
- **Windows**: `cargo xwin` downloads the genuine MSVC CRT + Windows SDK and
  drives `clang-cl` + `lld-link` from Homebrew `llvm@21`.
- **Android**: `cargo ndk` wraps the Android NDK toolchain
  (`ANDROID_NDK_HOME`).

## One-shot setup

Run the setup script (installs toolchains and verifies every target):

```bash
./scripts/setup-cross-compile.sh
```

Pass `--check-only` to verify existing toolchains without installing anything:

```bash
./scripts/setup-cross-compile.sh --check-only
```

Expected output ends with:

```
SUCCESS: All cross-compile toolchains installed and verified.
```

### Manual prerequisites (macOS host)

- [Homebrew](https://brew.sh)
- Rust via [rustup](https://rustup.rs)
- Xcode Command Line Tools (`xcode-select --install`) with the iPhoneOS
  platform for the iOS targets
- Android SDK with NDK at `~/Library/Android/sdk/ndk` (any version)
- Homebrew `zig`, `llvm@21`

## Building a single target

```bash
# Linux (from macOS)
cargo zigbuild --release --target x86_64-unknown-linux-gnu -p musterbox-ffi

# Windows (real MSVC)
cargo xwin build --release --target x86_64-pc-windows-msvc -p musterbox-ffi

# Android
export ANDROID_NDK_HOME="$HOME/Library/Android/sdk/ndk/<version>"
cargo ndk -t arm64-v8a build --release -p musterbox-ffi

# Apple targets (native on macOS)
cargo build --release --target aarch64-apple-darwin -p musterbox-ffi
```

Artifacts land in `target/<triple>/release/`.

## Known gotchas

- **zig version**: the MSVC path needs a zig whose bundled `mmintrin.h` is
  intact; if the Windows build fails inside `ring`/`sqlite3`, prefer
  `cargo xwin` (recommended) over `cargo zigbuild --target
  x86_64-pc-windows-msvc`.
- **`-D warnings` in CI**: `RUSTFLAGS=-D warnings` is set in workflows, so a
  warning anywhere in the dependency graph fails the build. Keep the workspace
  lint-clean.
- **iOS targets require Xcode**: `setup-cross-compile.sh` skips iOS with a
  message when the `iPhoneOS.platform` SDK is absent.

## CI

The `.github/workflows/cross-compile.yml` matrix builds all seven targets on
their native runners (ubuntu/macos/windows-latest), verifies each artifact is a
real ELF/Mach-O/PE32 shared library (rejects 5-byte placeholders), and uploads
them for the packaging jobs.
