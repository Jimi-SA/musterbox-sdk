# ADR-071: Unified Versioning Strategy

## Status

Accepted

## Context

The workspace contains fifteen crates plus the `xtask` tool. Without a versioning strategy, each crate could drift to a different version, making dependency resolution, troubleshooting, and support statements ambiguous. The SDK is distributed as a single coherent artifact set (native libraries, Unity UPM package, Godot addon), so a developer expects one version number for the whole SDK. At the same time, releasing every crate with an individually maintained version creates release friction and risks version skew across the C ABI, protocol, and engine adapters.

## Decision

All workspace crates share a single unified version, stored once in `[workspace.package] version` of the root `Cargo.toml`.

- Member crates declare `version.workspace = true` and inherit the root version. Explicit `version = "x.y.z"` fields are not used.
- The version follows SemVer 2.0 (`major.minor.patch`, optional `-prerelease` and `+build` metadata), validated by `semver` at release time.
- `xtask release` is the only supported mechanism for changing the version. In dry-run mode it prints the planned change; in live mode it updates the root manifest and converts any explicit member version to workspace inheritance.
- The compatibility manifest records `sdk_version` (the unified version) alongside the independently versioned protocol (`1.0`), configuration schema (1), and FFI ABI (`1.0.0`) contracts, so a single release pins all four.

## Consequences

### Positive

- **Single source of truth** — one value drives every crate; no drift is possible.
- **Simple support statements** — "MusterBox SDK v1.2.0" is unambiguous.
- **Release automation** — `xtask release` only touches one file in the common case.
- **Contract snapshotting** — the manifest ties SDK version to protocol/schema/ABI versions.

### Negative

- Crates that could theoretically evolve independently are forced to move in lockstep.
- A patch on one crate requires a patch bump of the whole workspace (acceptable for a distribution-oriented SDK).

### Risks

- Workspace version changes require a consistent `Cargo.lock`; the release pipeline rebuilds the workspace after the bump so the lock is regenerated automatically.
- `version.workspace = true` requires Cargo 1.64+; the workspace already requires Rust 1.85.
