# ADR-084: Release Packaging, Checksums and Distribution Integrity

**Status:** Accepted
**Date:** 2026-08-03
**Deciders:** SDK Architecture Team, Release Engineering, FFI Engineering, Platform
Engineering, Security Team
**Tags:** release, packaging, distribution, checksums, manifest, sbom, ci, versioning,
abi, cli

## Context

Prompt 22E requires the SDK to be distributed as a verifiable, coherent release
instead of a loose set of build artifacts. Before this ADR the project shipped
inconsistently:

- **Versions were divergent.** Workspace crates were `0.1.0` while the engine
  packages and the release manifest already claimed `1.0.0`. The FFI ABI version
  was not unified across `musterbox-sdk` and `musterbox-ffi`.
- **No canonical `dist/` layout.** Build artifacts were staged ad hoc into
  `dist/native/`; there were no packaged engine deliverables, no CLI archive, no
  checksum file, and no machine-readable manifest describing what a release
  actually contains.
- **No integrity guarantees.** Nothing linked artifacts to their hashes, nothing
  described the dependency provenance, and nothing verified that a staged
  release matches what a consumer would download.
- **No release CI.** `.github/workflows/release.yml` did not exist as a release
  pipeline; version consistency and ABI correctness were not enforced at publish
  time.

The goals are: (1) one version everywhere, (2) a stable, documented `dist/`
layout, (3) checksums + a manifest that are generated in dependency order and
self-verify, (4) an SBOM for dependency provenance, (5) a packaging script per
deliverable (native, Unity, Godot, CLI, docs), and (6) a CI release workflow
that blocks publishing on any inconsistency.

## Decision

### Versioning

- **SDK version = `1.0.0`** everywhere: workspace `Cargo.toml`
  `[workspace.package] version`, every crate, the CLI (`musterbox`), Unity
  `package.json`, Godot `plugin.cfg`, archives, the manifest, and the SBOM.
- **ABI version = `1.1.0`** (`ABI_VERSION_MAJOR/MINOR/PATCH = 1/1/0`), declared
  identically in `musterbox-sdk` and `musterbox-ffi`, and encoded in the
  manifest's `ffi_abi_version`.
- **Protocol version = `1.0`** and **config schema version = `1`**, recorded in
  the manifest with the SDK version for compatibility lookups.
- `SDK_VERSION` is derived from `env!("CARGO_PKG_VERSION")` so source and
  manifest cannot drift.

### Canonical `dist/` layout

```
dist/
├── native/<target>/          # per-triple FFI artifacts (dylib/so/dll/a)
├── unity/musterbox-unity-<v>.tgz
├── godot/musterbox-godot-<v>.zip
├── cli/musterbox-cli-<v>-<target>.tar.gz
├── docs/musterbox-docs-<v>.tar.gz
├── manifests/
│   ├── compatibility-manifest.json   # machine-readable release description
│   └── sbom.spdx.json                # SPDX-2.3 dependency provenance
└── checksums/SHA256SUMS              # sha256 of every distributable file
```

`xtask` release validation asserts this exact shape (missing dirs/files are
errors).

### Generation order (dependency-ordered)

1. Build + stage native artifacts (whitelist `dylib/so/dll/a`; strip debuginfo
   from static archives so no host paths leak).
2. Package Unity, Godot, CLI and docs from the staged/working tree.
3. Generate the SBOM (from `workspace.package` metadata).
4. Generate the manifest (18 `artifact_hashes` entries — the SHA256SUMS file
   itself and the manifest are excluded as self-referential).
5. Generate `SHA256SUMS` last, so the hashes cover the finalized files.

`verify_artifacts` then runs `shasum -a 256 -c` as a hard gate: a release that
does not checksum-verify cannot be produced by `xtask release`.

### Compatibility manifest

`dist/manifests/compatibility-manifest.json` records `sdk_version`,
`protocol_version`, `config_schema_version`, `ffi_abi_version`,
`supported_engines` (Unity, Godot), `cli` (binary `musterbox`, package path,
version), `supported_platforms`, `git_revision`, `generated_at`, and the
`artifact_hashes` map. Every listed hash re-verifies against the staged file.

### Packaging scripts

One idempotent script per deliverable under `scripts/`:

- `package-unity.sh` → `.tgz` of the Unity package (`package.json` 1.0.0).
- `package-godot.sh` → `.zip` of the Godot addon; per-platform debug slots fall
  back to the release binary with a yellow note when only release is shipped.
- `package-cli.sh` → versioned `.tar.gz` of the `musterbox` binary for the
  current host target.
- `package-docs.sh` → `.tar.gz` of the rendered docs.
- `generate-sbom.sh` reads `[workspace.package]` (not the virtual-workspace
  `[package]`) so the SBOM is named `musterbox-sdk-<v>-sbom`.
- `generate-changelog.sh` skips if the version header already exists
  (idempotency guard).

### Release CI

`.github/workflows/release.yml` enforces, in order:

1. `verify-versions`: the git tag, workspace version, Unity version and Godot
   version must all match.
2. `test`: `cargo fmt --check`, `cargo clippy --all-targets -D warnings`, and
   the unit test suite.
3. `boundaries`: `check-sdk-boundaries.sh` (authoritative network-boundary gate).
4. `build-native`: 7-target FFI matrix with per-target artifact upload.
5. `package-and-publish`: normalize the matrix download layout, ABI-verify every
   artifact, `xtask` dry-run, package all four deliverables, generate + validate
   SBOM, checksums, manifest, verify layout + checksums, GPG-sign, then open the
   draft GitHub release.

## Consequences

### Positive

- **One version to trust.** Version drift between crates, packages, manifest,
  SBOM and tag is impossible by construction and CI-blocked.
- **A release is self-verifying.** Consumers can independently recompute hashes
  from `SHA256SUMS`, cross-check the manifest, and validate provenance via the
  SBOM.
- **Stable layout.** Tooling (and any future publish script) can rely on the
  `dist/` contract instead of bespoke paths.
- **Cross-platform FFI is auditable.** The ABI gate runs over every staged
  artifact (PE export tables via `llvm-objdump -p`, archives via
  `llvm-nm --no-llvm-bc -g`) before any packaging step.
- **Dependency provenance is documented.** The SPDX SBOM records 329 packages
  and 328 relationships; licenses are allowlisted (including `MPL-2.0` for the
  Godot adapter's godot-rust dependency) and `cargo deny check licenses`
  passes.

### Negative

- Release builds remain environment-bound: native cross-target builds require
  `cargo-zigbuild`, `cargo-xwin`, `cargo-ndk`, `zig`, the Android NDK and
  `llvm-lib` (Homebrew `llvm@21`), and rustup targets — all are now documented
  prerequisites of the pipeline.
- The 4 live e2e tests (`keycloak_verify`, `tournament`, `wallet_lifecycle`,
  `withdrawal`) cannot pass in a run without the backend up at
  `http://localhost:4100`; the unit + certification suite (871 + 52) is
  backend-independent and passes.

## Migration

- Existing consumers relying on `0.1.0` crate versions must move to `1.0.0`.
  The C ABI is unchanged apart from the version-constant bump (`1.0.0` → `1.1.0`);
  no exported symbol was added, removed or renamed by this ADR.
- A fresh publish flow may be added on top of the draft-release output of the
  `package-and-publish` job; nothing in this ADR changes artifact content.

## Related

- ADR-083 (SDK boundary enforcement) — CI gates reused by the release workflow.
- ADR-080 (native-owned secure-purchase lifecycle) — FFI surface that the
  `dist/native` artifacts expose.
- `reports/PROMPT_22E_*.md` — Phase 22E acceptance evidence.
