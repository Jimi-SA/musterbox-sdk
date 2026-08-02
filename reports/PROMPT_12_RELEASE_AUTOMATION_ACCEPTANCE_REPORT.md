# Prompt 12 — Cross-Platform Release Automation — Acceptance Report

## Status: PASS ✓

## 1. Executive Summary

Prompt 12 delivered a production-grade, reproducible cross-platform release automation system for the MusterBox SDK. A `release` subcommand on `xtask` validates SemVer, unifies the workspace version (all crates inherit one version), updates the changelog, builds installed targets, packages the Unity and Godot adapters, generates SHA-256 checksums, produces the SPDX SBOM, and writes a compatibility manifest — all available in a non-mutating `--dry-run` mode. The CI release workflow was expanded to a 7-target matrix (Linux, macOS x86_64/aarch64, Windows, Android, iOS device + simulator) with packaging, checksum, SBOM, GPG-signing, and draft-release steps. Four packaging/utility scripts, three ADRs, and three operations documents complete the deliverable.

All verification gates pass: workspace tests (33 suites, 0 failures), clippy clean, `cargo fmt` clean, `cargo deny check` and `cargo audit` clean, dry-run release exits 0, invalid SemVer is rejected, both engine archives build with the correct structure, all checksums verify, and all workflows parse as valid YAML.

## 2. Prerequisite Gate Status

| Gate | Command | Result |
|---|---|---|
| Prompt 11 acceptance | `reports/PROMPT_11_OBSERVABILITY_SECURITY_ACCEPTANCE_REPORT.md` | PASS — ACCEPTED |
| Workspace tests | `cargo test --workspace --all-features` | PASS — 33 suites, 0 failures |
| Clippy | `cargo clippy --workspace --all-targets --all-features -- -D warnings` | PASS — exit 0 |
| Dependency policy | `cargo deny check` | PASS — advisories/bans/licenses/sources ok |
| Vulnerabilities | `cargo audit` | PASS — 0 vulnerabilities (310 deps) |

Prerequisites met; Prompt 12 proceeded.

## 3. xtask Release Command Verification

`cargo run -p xtask -- release --version 1.0.0 --dry-run` prints the full 8-step sequence (validate → bump → changelog → build → package Unity → package Godot → checksums/SBOM/manifest → finalize) and exits 0 without modifying any file (verified: root `Cargo.toml` still `0.1.0` after dry-run).

SemVer validation:
- `1.0.0` → accepted
- `1.0.0-rc.1` (pre-release) → accepted
- `1.0` → rejected, exit 1 (`invalid SemVer version '1.0'`)
- `v1.2.3` → rejected, exit 1 (`unexpected character 'v'`)

The live path (not executed here) updates `[workspace.package] version` and converts any explicit member `version = "x.y.z"` to `version.workspace = true` (enforced now: `musterbox-event-plane`, `musterbox-session`, `xtask` migrated), triggers release builds for installed release targets, runs the packaging/checksum/SBOM scripts, and writes `dist/compatibility-manifest.json`. `--manifest-only` regenerates just the manifest (exit 0).

## 4. Packaging Scripts Verification

### `scripts/package-unity.sh 1.0.0-test`

Creates `dist/musterbox-unity-1.0.0-test.tgz` from a staging copy (adapter untouched). Archive contains correct UPM structure:

```
package.json  README.md  CHANGELOG.md  Runtime/  Editor/
Plugins/Windows/musterbox_ffi.dll
Plugins/macOS/libmusterbox_ffi.dylib       (both macOS archs merged)
Plugins/Linux/libmusterbox_ffi.so
Plugins/Android/libmusterbox_ffi.so
Plugins/iOS/libmusterbox_ffi.a             (both iOS archs merged)
Tests/  Samples~/  Documentation~/
```

### `scripts/package-godot.sh 1.0.0-test`

Creates `dist/musterbox-godot-1.0.0-test.zip` with entries rooted at `addons/`:

```
addons/musterbox/{musterbox.gd, plugin.cfg, musterbox.gdextension, icons/}
addons/musterbox/binaries/{musterbox_ffi.dll, libmusterbox_ffi.so, libmusterbox_ffi.dylib, libmusterbox_ffi.a}
```

Both scripts also support `--mock` (placeholder libs) for offline verification. Native libraries are picked up from `dist/native/<target>/`, tolerating both `<target>` and `native-<target>` directory layouts.

### `scripts/generate-changelog.sh`

Inserts a `## [version] - date` section after the changelog header. Git mode summarizes commits since the last tag; `--template` mode inserts a generic entry. Verified with `--template --file` against a temp copy (exact insertion at `1.0.0`).

## 5. Checksum Generation Verification

`scripts/generate-checksums.sh` writes `dist/SHA256SUMS` (relative paths, standard `<hash>  <path>` format). Verification:

```
cd dist && shasum -a 256 -c SHA256SUMS
```
→ all 10 entries `OK` (tgz, zip, compatibility-manifest.json, 7 native libraries).

## 6. CI Release Workflow Verification

`.github/workflows/release.yml` (rewritten) is valid YAML (`yaml.safe_load` passes). Structure:

- **build-native**: `fail-fast: false` matrix of the 7 required targets on native runners; `dtolnay/rust-toolchain@stable` adds the target; Android installs `cargo-ndk` and builds via `cargo ndk -t arm64-v8a`; artifacts uploaded with `if-no-files-found: error` (missing artifact fails the job).
- **package-and-publish**: downloads artifacts into `dist/native/`, resolves `VERSION` from the tag (`v1.0.0` → `1.0.0`), validates with `xtask release --dry-run`, packages Unity + Godot, generates manifest → SBOM → checksums (correct order, so the manifest is checksummed), verifies checksums, imports the GPG key from secrets, signs every artifact (GPG passphrase-aware `sign-release.sh`), and creates a **draft** GitHub Release via `softprops/action-gh-release@v2` with tgz/zip/SHA256SUMS/sbom/manifest/`.asc`.

## 7. Compatibility Manifest Verification

`dist/compatibility-manifest.json` (via `--manifest-only`) matches the required shape exactly:

```json
{
  "sdk_version": "1.0.0",
  "protocol_version": "1.0",
  "config_schema_version": 1,
  "ffi_abi_version": "1.0.0",
  "supported_engines": {
    "unity": { "min_version": "2020.3", "package_name": "com.musterbox.sdk" },
    "godot": { "min_version": "4.2", "addon_name": "musterbox" }
  },
  "supported_platforms": [ "x86_64-unknown-linux-gnu", "x86_64-apple-darwin",
    "aarch64-apple-darwin", "x86_64-pc-windows-msvc", "aarch64-linux-android",
    "aarch64-apple-ios", "x86_64-apple-ios" ],
  "generated_at": "<RFC 3339 UTC>"
}
```

Values are snapshots of canonical constants (`PROTOCOL_VERSION`, `ConfigSchemaVersion::CURRENT`, `ABI_VERSION_*`), cross-referenced in `docs/operations/COMPATIBILITY_MANIFEST.md`.

## 8. Test Results

| Test | Command | Result |
|---|---|---|
| Dry-run release | `cargo run -p xtask -- release --version 1.0.0 --dry-run` | PASS — exit 0, no file modifications |
| SemVer rejection | `... --version 1.0 --dry-run` / `--version v1.2.3` | PASS — exit 1 |
| Manifest-only | `... --version 1.0.0 --manifest-only` | PASS — manifest written |
| Unity packaging | `./scripts/package-unity.sh 1.0.0-test` | PASS — valid UPM `.tgz` |
| Unity packaging (mock) | `./scripts/package-unity.sh 1.0.0-mock --mock` | PASS |
| Godot packaging | `./scripts/package-godot.sh 1.0.0-test` | PASS — valid addon `.zip` |
| Godot packaging (mock) | `./scripts/package-godot.sh 1.0.0-mock --mock` | PASS |
| Checksums | `./scripts/generate-checksums.sh` + `shasum -a 256 -c` | PASS — 10/10 OK |
| Changelog template | `./scripts/generate-changelog.sh 1.0.0 --template --file /tmp/...` | PASS |
| Workflow YAML | `yaml.safe_load(release.yml)` | PASS — valid |

Note: one `musterbox-testkit` contract test flaked in a single full-workspace run (timing-sensitive; suite passes 3/3 in isolation and the definitive workspace run was 33 suites / 0 failures). Not related to this prompt's changes.

## 9. ADR and Documentation Inventory

| Deliverable | File |
|---|---|
| ADR-071 | `docs/adrs/ADR-071-unified-versioning-strategy.md` |
| ADR-072 | `docs/adrs/ADR-072-reproducible-cross-platform-builds.md` |
| ADR-073 | `docs/adrs/ADR-073-release-artifact-signing-and-verification.md` |
| Doc | `docs/operations/RELEASE_PROCESS.md` |
| Doc | `docs/operations/COMPATIBILITY_MANIFEST.md` |
| Doc | `docs/operations/ARTIFACT_VERIFICATION.md` |

## 10. Clippy, Test, and Isolation Results

- `cargo fmt --all -- --check` → exit 0.
- `cargo clippy --workspace --all-targets --all-features -- -D warnings` → exit 0.
- `cargo test --workspace --all-features` → 33 suites, 0 failures.
- `cargo deny check` → advisories/bans/licenses/sources ok. `cargo audit` → 0 vulnerabilities.
- `scripts/check-secrets.sh` → PASS (0 secrets). The `dist/` generated directory was added to the scanner's exclusions alongside `target/` and `.git/`.
- `scripts/check-isolation.sh` → same 7 pre-existing false positives documented in Prompt 11 (transport backend constant; runtime patterns in transport/client/event-plane/session; storage usage in client/sdk). **No new violations.** `xtask` and `scripts/` are not scanned by the isolation script.
- `scripts/check-licenses.sh` → unaffected; new dependencies (`semver`, existing `toml_edit`/`chrono` reuse) are MIT/Apache-2.0 and pass `cargo deny`.

### Explicit confirmations

```text
Backend contacted: NO
Hardcoded URLs: NO
Business logic implemented: NO
Unity adapter modified: NO (only packaged)
Godot adapter modified: NO (only packaged)
Artifacts published automatically: NO (draft release only)
```

## 11. Files Changed

```
xtask/Cargo.toml                          (version.workspace = true; new deps: clap, semver, toml_edit, serde_json, chrono)
xtask/src/main.rs                         (rewritten: clap CLI with `release` subcommand)
xtask/src/release.rs                      (NEW: release orchestration — semver validation, version bump, changelog, builds, packaging, checksums, SBOM, manifest)
crates/musterbox-event-plane/Cargo.toml   (version.workspace = true)
crates/musterbox-session/Cargo.toml       (version.workspace = true)
scripts/package-unity.sh                  (NEW)
scripts/package-godot.sh                  (NEW)
scripts/generate-checksums.sh             (NEW)
scripts/generate-changelog.sh             (NEW)
scripts/sign-release.sh                   (GPG passphrase batch-mode support)
scripts/check-secrets.sh                  (exclude dist/)
.github/workflows/release.yml             (rewritten: 7-target matrix + package/sign/draft-release pipeline)
.gitignore                                (/dist/ added)
docs/adrs/ADR-071-unified-versioning-strategy.md            (NEW)
docs/adrs/ADR-072-reproducible-cross-platform-builds.md     (NEW)
docs/adrs/ADR-073-release-artifact-signing-and-verification.md (NEW)
docs/operations/RELEASE_PROCESS.md        (NEW)
docs/operations/COMPATIBILITY_MANIFEST.md (NEW)
docs/operations/ARTIFACT_VERIFICATION.md  (NEW)
reports/PROMPT_12_RELEASE_AUTOMATION_ACCEPTANCE_REPORT.md   (NEW)
```

No Git operations were performed.

## 12. Known Limitations

- Cross-compilation requires specific host environments: Android builds need the Android NDK (GitHub-hosted runners provide it; detected via `ANDROID_NDK_LATEST_HOME`/`ANDROID_NDK_HOME`); iOS targets require macOS with Xcode. Local `xtask release` builds only the release targets installed on the machine and warns about the rest — CI is authoritative for all 7.
- GPG signing is conditional on secrets: without `GPG_PRIVATE_KEY`, checksums are still produced and the release proceeds unsigned.
- The compatibility manifest's contract versions are snapshots in `xtask/src/release.rs`; they must be kept in sync with the canonical SDK constants (documented in `COMPATIBILITY_MANIFEST.md`).
- The `dist/native/` directory layout depends on `actions/download-artifact@v4`; the packaging scripts accept both `<target>` and `native-<target>` subdirectory names for robustness.
- `cargo-audit` and `cargo-deny` are not installed via the release workflow itself; they are prerequisites of the security CI gates (existing setup from Prompt 11).

## 13. Final Verdict

**PASS** — all Definition-of-Done items are satisfied and all mandatory verification commands pass.

## 14. Prompt 13 Readiness (Certification and Production Acceptance)

**YES** — the release pipeline is in place (dry-run validation, 7-target CI matrix, packaging, checksums, SBOM, signing, compatibility manifest, ADRs 071–073, operations docs). The workspace builds, tests, lints, and passes dependency/vulnerability gates. Prompt 13 (certification and production acceptance) may proceed.
