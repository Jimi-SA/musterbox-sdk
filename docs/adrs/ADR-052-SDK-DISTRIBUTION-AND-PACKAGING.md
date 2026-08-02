# ADR-052: SDK Distribution & Packaging

## Status

Accepted

## Context

The SDK must be distributed to game client developers and engine plugin authors. Rust crate consumers, C/C++ engine plugin authors, and CI/CD pipelines all have different packaging requirements.

## Decision

The repository is structured as a Cargo workspace with the following distribution targets:

### Rust crate consumers

- `musterbox-sdk` is published to crates.io (or an internal registry).
- Dependencies are workspace-managed for consistent versioning.
- Feature flags control optional behavior (e.g., `testkit` feature for test helpers).
- The SDK crate re-exports all necessary types from sub-crates.

### C ABI consumers (engine plugins)

- `musterbox-ffi` produces a `cdylib` (.dll/.so/.dylib) and/or `staticlib` (.lib/.a).
- A C header file is generated via `cbindgen` (part of the release pipeline).
- The shared library is versioned (`libmusterbox_sdk.so.1`) for `soname` compatibility.
- Engine adapter code (C, C++, C#) links against the C ABI.

### Documentation

- Rustdoc is published for the workspace.
- A standalone integration guide is maintained in `docs/integration/`.
- A C API reference is maintained alongside the Rust API.
- Changelog follows Keep a Changelog format.

### CI/CD

- All crates are checked, tested, and linted on every PR.
- The `cdylib` is built and smoke-tested in CI.
- Breaking ABI changes require a major version bump.
- Release artifacts include: crate, shared library, static library, C header, docs.

## Consequences

- Rust developers get a first-class crate experience.
- C/C++/C#/Unity/Unreal developers get a stable C ABI with header.
- Shared library versioning prevents silent ABI mismatches.
- CI ensures all targets build and pass tests before release.
- Multiple build targets add CI complexity (macOS, Linux, Windows, iOS, Android).

## Alternatives Considered

- **Single fat crate**: Would couple Rust API and FFI; dependency graph is cleaner with separation.
- **Header-only C++ wrapper**: More ergonomic for C++ but adds ABI surface; the C ABI is the foundation.
- **NuGet / C# package**: Future work; the C ABI is language-agnostic.
