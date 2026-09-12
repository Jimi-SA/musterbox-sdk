# PROMPT 22E — CLI Packaging Report

**Repo:** `/Users/mac/App_Projects/musterbox-sdk`
**Verdict:** **PASS** — the `musterbox` CLI ships as a versioned, host-targeted,
checksummed archive.

## 1. New deliverable (added in 22E)

`dist/cli/musterbox-cli-1.0.0-aarch64-apple-darwin.tar.gz`

The CLI previously had no distribution artifact; consumers could only run it
from a source checkout. `scripts/package-cli.sh` now produces a standalone,
versioned, per-host-target archive.

## 2. Contents

- `bin/musterbox` — the release-built binary for the current host target.
- `LICENSE`, `README.md`, `CLI_COMMANDS.md` — bundled documentation.
- Archive rooted at the package name/version for predictable extraction.

## 3. Verification

- Binary runs: the packaged `musterbox` executes (extract + execute check in
  the pipeline).
- **Path-leak scan:** 0 `/Users/|/home/` refs in the binary.
- **Checksummed:** entry in `SHA256SUMS` (19/19 OK) and in the manifest
  `artifact_hashes` under `cli/...` (18/18 match).
- Archive metadata: 0 `._`/`__MACOSX` entries (`COPYFILE_DISABLE=1` applied).
- Naming convention `musterbox-cli-<version>-<target>.tar.gz` mirrors the
  `native/<target>/` matrix so multi-platform CLI releases can co-exist.

## 4. Manifest linkage

```json
"cli": { "binary": "musterbox", "package": "crates/musterbox-cli", "version": "1.0.0" }
```

The manifest records where the CLI lives and what it is, so release tooling and
consumers can discover and verify it without guessing.

## 5. CI

The `package-and-publish` job calls `package-cli.sh` after the native build
matrix, then folds the archive into SBOM → manifest → checksums generation and
GPG signing alongside every other distributable.
