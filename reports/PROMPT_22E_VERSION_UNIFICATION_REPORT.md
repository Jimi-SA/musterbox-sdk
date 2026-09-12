# PROMPT 22E — Version Unification Report

**Repo:** `/Users/mac/App_Projects/musterbox-sdk`
**Verdict:** **PASS** — every surface converges on `1.0.0` (SDK) / `1.1.0` (ABI).

## 1. The divergence (before)

Workspace crates were `0.1.0` while the engine packages, archives and release
manifest already claimed `1.0.0`. The FFI ABI version was not unified across
`musterbox-sdk` and `musterbox-ffi`. No git tags existed.

## 2. Unification audit (after)

| Surface | Value | Source of truth |
|---|---|---|
| Workspace crates | `1.0.0` | `Cargo.toml [workspace.package] version = "1.0.0"` (all 12 crates inherit) |
| In-workspace path deps | no `version=` pin | `crates/*/Cargo.toml`, `adapters/godot/rust/Cargo.toml`, `xtask/Cargo.toml` |
| SDK runtime version | `1.0.0` | `env!("CARGO_PKG_VERSION")` in `musterbox-sdk` |
| FFI ABI | `1.1.0` | `ABI_VERSION_MAJOR=1 MINOR=1 PATCH=0` in **both** `musterbox-sdk` and `musterbox-ffi` |
| CLI binary / crate | `musterbox` / `1.0.0` | `crates/musterbox-cli` |
| Unity UPM package | `1.0.0` | `packages/unity/package.json` → confirmed inside `dist/unity/musterbox-unity-1.0.0.tgz` |
| Godot addon | `1.0.0` | `adapters/godot/addons/musterbox/plugin.cfg` |
| Archives | `-1.0.0-` in name | unity tgz, godot zip, cli tar.gz, docs tar.gz |
| Compatibility manifest | `sdk_version: 1.0.0`, `ffi_abi_version: 1.1.0`, `protocol_version: 1.0`, `config_schema_version: 1` | `dist/manifests/compatibility-manifest.json` |
| SBOM | `musterbox-sdk-1.0.0-sbom` | `dist/manifests/sbom.spdx.json` |
| Changelog | single `[1.0.0]` entry | `CHANGELOG.md` (collapsed from 4 duplicate entries) |

## 3. Tooling that enforces convergence

- `xtask release --version 1.0.0` validates the version and bumps/regenerates
  changelog + packages together; step 1 (`version validate`) rejects drift.
- `generate-changelog.sh` has an idempotency guard (`rg "^## \\[$VERSION\\]$"`
  → skip) so repeated runs no longer duplicate the `[1.0.0]` header.
- CI `verify-versions` job fails the release unless
  `git tag == workspace version == Unity version == Godot version`.
- `check-abi-symbols.sh` verifies the 3 version symbols
  (`musterbox_abi_version/sdk_version/protocol_version`) exist in **every**
  staged artifact — ABI constants cannot silently drift.
- `generate-sbom.sh` reads `[workspace.package]` (the prior `[package]` read on
  a virtual workspace mis-named the SBOM).

## 4. ABI compatibility note

Bumping the ABI constant `1.0.0 → 1.1.0` is metadata-only: **no exported symbol
was added, removed or renamed** (the 18-symbol contract is unchanged and fully
present in all 13 artifacts). See ADR-084, "Migration".
