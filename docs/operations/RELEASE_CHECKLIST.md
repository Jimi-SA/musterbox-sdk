# Release Checklist

Run every check below in order before cutting a release. Any failure stops the
release. This is the executable companion to the five staging gates described
in [PRODUCTION_READINESS.md](PRODUCTION_READINESS.md) and the pipeline in
[RELEASE_PROCESS.md](RELEASE_PROCESS.md).

## 0. Prerequisites

- [ ] Clean checkout of `main`
- [ ] `CHANGELOG.md` updated for the target version
- [ ] `cargo xtask release --version <VERSION> --dry-run` exits 0

## 1. Static analysis

- [ ] `cargo fmt --all -- --check` — exit 0, **zero escaped-newline warnings**
- [ ] `cargo clippy --workspace --all-targets --all-features -- -D warnings` —
      exit 0, zero warnings

## 2. Tests

- [ ] `cargo test --workspace --all-features` — all suites exit 0

## 3. Cross-compilation (all 7 targets)

- [ ] `./scripts/setup-cross-compile.sh --check-only` reports `SUCCESS`
- [ ] Every target builds `-p musterbox-ffi`:
      `x86_64-unknown-linux-gnu`, `x86_64-apple-darwin`,
      `aarch64-apple-darwin`, `x86_64-pc-windows-msvc`,
      `aarch64-linux-android`, `aarch64-apple-ios`, `x86_64-apple-ios`
- [ ] `.github/workflows/cross-compile.yml` matrix is green and artifacts are
      real ELF/Mach-O/PE32 libraries (the workflow rejects placeholders)

## 4. Memory safety

- [ ] `MIRIFLAGS="-Zmiri-disable-isolation" cargo +nightly miri test -p
      musterbox-ffi` — 21/21 pass, no UB, no leaked allocations
- [ ] `.github/workflows/miri.yml` is green

## 5. Supply chain

- [ ] `cargo deny check` — exit 0
- [ ] `cargo audit` — exit 0
- [ ] `./scripts/check-licenses.sh` — exit 0
- [ ] `./scripts/check-secrets.sh` — exit 0

## 6. SBOM

- [ ] `./scripts/generate-sbom.sh` — `SUCCESS`
- [ ] `./scripts/validate-sbom.sh` — `PASSED` (valid SPDX 2.3, non-empty
      packages, relationships resolve)

## 7. Packaging

- [ ] `./scripts/package-unity.sh <VERSION>` — `.tgz` produced
- [ ] `./scripts/package-godot.sh <VERSION>` — `.zip` produced and contains
      **real** shared libraries (the script fails on placeholders/missing
      binaries unless `--mock` is passed explicitly)
- [ ] `./scripts/generate-checksums.sh` — `SHA256SUMS` produced
- [ ] `shasum -a 256 -c dist/SHA256SUMS` — exit 0

## 8. Certification

- [ ] `./scripts/run-certification.sh` — `PASS`
- [ ] `./scripts/check-isolation.sh` — clean

## 9. Sign & publish (CI)

- [ ] Push tag `v<VERSION>`
- [ ] `.github/workflows/release.yml` — build-native matrix green
- [ ] `package-and-publish` job runs dry-run orchestration, packages,
      generates + validates SBOM, generates/verifies checksums, and (when GPG
      keys are configured) signs artifacts
- [ ] Review the draft release, confirm `CHANGELOG.md` as release notes
- [ ] Publish

## Sign-off

Release `<VERSION>` is approved for publishing.
