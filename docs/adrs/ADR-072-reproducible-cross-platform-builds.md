# ADR-072: Reproducible Cross-Platform Builds

## Status

Accepted

## Context

The SDK ships native libraries for Windows, macOS, Linux, Android, and iOS. Each target has a different toolchain, linker, and packaging convention, and a release must be buildable by anyone with the documented tools. Without a reproducible matrix, artifacts vary between machines, and a release can silently omit a platform.

## Decision

Cross-platform builds are performed by a fixed matrix in the CI release workflow (`.github/workflows/release.yml`) and mirrored by the local `xtask release` orchestration.

### Target Matrix

| Target triple | Runner | Artifact |
|---|---|---|
| `x86_64-unknown-linux-gnu` | ubuntu-latest | `libmusterbox_ffi.so` |
| `x86_64-apple-darwin` | macos-latest | `libmusterbox_ffi.dylib` |
| `aarch64-apple-darwin` | macos-latest | `libmusterbox_ffi.dylib` |
| `x86_64-pc-windows-msvc` | windows-latest | `musterbox_ffi.dll` |
| `aarch64-linux-android` | ubuntu-latest | `libmusterbox_ffi.so` |
| `aarch64-apple-ios` | macos-latest | `libmusterbox_ffi.a` |
| `x86_64-apple-ios` | macos-latest | `libmusterbox_ffi.a` |

### Rules

- Each matrix cell builds `musterbox-ffi` (`--release`) on its native runner; no emulation.
- Android builds use `cargo-ndk` against the GitHub-hosted Android NDK.
- iOS targets produce the static library (`staticlib`); macOS/Linux/Windows produce dynamic libraries.
- `xtask release` mirrors the matrix locally, building only the release targets installed on the machine (`rustup target list --installed`); missing targets are a warning, not an error, because CI covers them.
- Artifacts are separated per target into `dist/native/<target>/` before engine packaging.
- Every artifact is captured with `actions/upload-artifact@v4` using `if-no-files-found: error`, so an empty build fails the job instead of silently dropping a platform.

## Consequences

### Positive

- **Reproducibility** — the matrix is declarative and shared between CI and the local tool.
- **Correct toolchains** — each platform is built on its native runner.
- **Fail loud** — a missing artifact fails the release instead of shipping a partial SDK.

### Negative

- Android cross-compilation depends on the GitHub-hosted NDK path conventions.
- Local machines without every target installed produce partial `dist/native/` trees (documented limitation).

### Risks

- iOS static libraries cannot be linked without the Apple toolchain; building on macOS runners only.
- NDK version drift on hosted runners; mitigated by pinning via `cargo install cargo-ndk --locked`.
