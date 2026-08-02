# Release Process

This document describes how to cut a MusterBox SDK release using the automated
release pipeline.

## Overview

```
┌─────────────────────────────────────────────────────────────────────┐
│ 1. Decide version  2. Tag vX.Y.Z  3. CI builds all 7 targets        │
│ 4. CI packages     5. Review draft 6. Publish release                │
│    + signs + SBOM     release (manual)                               │
└─────────────────────────────────────────────────────────────────────┘
```

All crates share one unified version (ADR-071). Releasing vX.Y.Z means
bumping every crate to X.Y.Z and publishing the whole SDK together.

## Prerequisites

- A clean checkout of `main` with all CI gates green (format, clippy, tests,
  `cargo deny check`, `cargo audit`).
- An SSH/GitHub token with permission to create tags and releases.
- For signing: `GPG_PRIVATE_KEY`, `GPG_PASSPHRASE`, and
  `MUSTERBOX_SIGNING_KEY` configured as repository secrets.

## Step 1 — Validate the release locally

Run the release orchestration in dry-run mode to see every step the pipeline
will perform, without modifying any files:

```bash
cargo xtask release --version 1.0.0 --dry-run
```

The command:

1. Validates `1.0.0` as SemVer 2.0 (rejects invalid versions with a
   non-zero exit).
2. Lists the workspace manifests that would be bumped.
3. Prints the changelog, build, packaging, checksum, SBOM, and manifest steps.

## Step 2 — Update the changelog (optional)

Add an entry to `CHANGELOG.md` for the new version. You can generate a
template entry:

```bash
./scripts/generate-changelog.sh 1.0.0 --template
```

or a git-summarized entry when a git checkout is available:

```bash
./scripts/generate-changelog.sh 1.0.0
```

## Step 3 — Create the release tag

Tag the commit with `vX.Y.Z` and push. The tag triggers the
`.github/workflows/release.yml` workflow.

```bash
git tag -a v1.0.0 -m "MusterBox SDK v1.0.0"
git push origin v1.0.0
```

## Step 4 — CI builds and packages

The `build-native` job runs a matrix across the seven supported targets:

| Target triple | Artifact |
|---|---|
| `x86_64-unknown-linux-gnu` | `libmusterbox_ffi.so` |
| `x86_64-apple-darwin` | `libmusterbox_ffi.dylib` |
| `aarch64-apple-darwin` | `libmusterbox_ffi.dylib` |
| `x86_64-pc-windows-msvc` | `musterbox_ffi.dll` |
| `aarch64-linux-android` | `libmusterbox_ffi.so` |
| `aarch64-apple-ios` | `libmusterbox_ffi.a` |
| `x86_64-apple-ios` | `libmusterbox_ffi.a` |

Each cell fails loudly if its artifact is missing
(`if-no-files-found: error`).

The `package-and-publish` job then:

1. Downloads all native artifacts into `dist/native/<target>/`.
2. Validates the release orchestration with `xtask release --dry-run`.
3. Packages the Unity UPM archive (`musterbox-unity-<version>.tgz`).
4. Packages the Godot addon archive (`musterbox-godot-<version>.zip`).
5. Generates `dist/SHA256SUMS`.
6. Generates the SPDX SBOM (`dist/sbom.spdx.json`).
7. Generates `dist/compatibility-manifest.json`.
8. Verifies checksums.
9. Imports the GPG key and signs every artifact (`dist/*.asc`).

## Step 5 — Review the draft release

The workflow creates a **draft** GitHub Release (never automatic). Open it,
review the artifact list, and confirm:

- Both engine archives and all native libraries are present.
- `SHA256SUMS`, `sbom.spdx.json`, `compatibility-manifest.json` are present.
- `.asc` signatures exist for each artifact (if signing is configured).

## Step 6 — Publish

Click "Publish release" in the draft. This is the only step that makes
artifacts public; nothing else publishes automatically.

## Local dry-run vs. CI

`xtask release` performs the same steps locally, but builds only the release
targets installed on your machine (`rustup target list --installed`). Missing
targets are warnings. CI is the authoritative source for all seven targets.
