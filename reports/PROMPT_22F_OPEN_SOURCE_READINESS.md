# Prompt 22F Phase 9 — Open Source Readiness Audit

**Prompt:** 22F (Final Documentation Consolidation, Repository Cleanup & Production Certification)
**Phase:** P9 — Open Source Readiness
**Date:** 2026-08-03
**Scope:** community surfaces, licensing, contribution tooling, leak scan
**Result:** PASS WITH 1 BLOCKING FOLLOW-UP (license file/text inconsistency)

## 1. Community surfaces

| Surface | Present | Assessment |
|---|---|---|
| `README.md` | ✔ | Proper OSS landing page: positioning ("Bridge, not intelligence"), architecture overview, status table, engine-agnostic framing, links into `docs/` |
| `LICENSE` | ✔ | MIT License text, copyright 2026 MusterBox Team |
| `CONTRIBUTING.md` | ✔ | Requirements, adapter rules, workflow commands, ADR process — matches real tooling (see §3) |
| `SECURITY.md` | ✔ | Supported versions (1.0.x), responsible disclosure, SDK security principles consistent with ADR-077/078/080, token handling, dependency security |
| `CODE_OF_CONDUCT.md` | ✔ | Present (standard pledge) |
| `CHANGELOG.md` | ✔ | Real, structured (0.1.0 → 1.0.0 entries) |

## 2. Licensing — INCONSISTENCY (blocking follow-up)

- `LICENSE` file contains **MIT only**.
- Workspace `Cargo.toml` declares `license = "MIT OR Apache-2.0"`, inherited by
  all crates (`license.workspace = true`), but **no Apache-2.0 license text
  exists** in the repo.
- **Impact:** SPDX field promises a dual-license option that the repo does not
  actually grant. `cargo deny check licenses` (per `deny.toml`) gates on the
  declared field, so this inconsistency is invisible to CI but wrong for
  consumers.
- **Recommended fix (maintainer decision):** either (a) replace `MIT OR
  Apache-2.0` with `MIT` in `Cargo.toml`, or (b) add the Apache-2.0 license
  text as `LICENSE-APACHE` and reference it. **Not actioned** — a licensing
  decision is not a documentation edit.

## 3. Contribution tooling matches reality

- `CONTRIBUTING.md` workflow commands map 1:1 to existing scripts:
  - `cargo fmt --all -- --check` — matches `ci.yml`
  - `cargo clippy --workspace --all-targets --all-features -- -D warnings` — matches `ci.yml`
  - `cargo test --workspace --all-features` — matches `ci.yml`
  - `bash scripts/check-isolation.sh` — exists (`scripts/`)
- ADR process instructions align with the actual rules in
  `docs/decisions/README.md` (sequential numbering, `docs/decisions/`, format).
- All scripts referenced across ADR-083/084/076 and CONTRIBUTING exist:
  `check-isolation.sh`, `check-sdk-boundaries.sh`, `check-abi-symbols.sh`,
  `check-secrets.sh`, `run-certification.sh`, `verify-workspace.sh`,
  `package-{cli,docs,godot,unity}.sh`, `generate-{checksums,sbom,compatibility-matrix,changelog}.sh`,
  `validate-sbom.sh`, `sign-release.sh`, `fuzz-*.sh`, `setup-cross-compile.sh`,
  `inspect-binaries.sh` — 22 scripts total, all present.

## 4. Leak / internal-content scan

- **No** "confidential", "internal use", "not for distribution", or
  proprietary-marking content in `docs/` or `README.md`.
- **No** absolute build-machine paths (`/Users/mac`, `/home/*`, `C:\Users`) in
  docs (release-path remapping is handled by `.cargo/config.toml` at build time).
- `localhost:4100` appears only in ADR-083/084 as the documented isolated
  staging backend for e2e tests — legitimate test-infrastructure detail.
- No embedded credentials, keys, or tokens found in documentation.

## 5. Findings summary

| # | Finding | Severity | Disposition |
|---|---|---|---|
| F1 | License file (MIT) vs declared `MIT OR Apache-2.0` (no Apache text) | **High (blocking follow-up)** | Maintainer decision: narrow to MIT or add `LICENSE-APACHE` |
| F2 | `.github/` has no `ISSUE_TEMPLATE/`, `PULL_REQUEST_TEMPLATE.md`, `CODEOWNERS`, or `dependabot.yml` | Low | Non-blocking; nice-to-have for public repos (also flagged P7 F2) |
| F3 | No `docs/README.md` top index | Low | Fixed in P11 |
| F4 | `crates/musterbox-wasm/` orphaned/unbuildable | Low (repo, not docs) | Maintainer decision (P7 F1); unrelated to OSS surfacing |

## 6. Verdict

**PASS (conditional)** — the repo is publication-ready from a community-surface
and hygiene standpoint, with one blocking licensing follow-up (F1) that requires
a maintainer decision, and one cosmetic gap (F2).

## Evidence

- File inventory + `head`/`cat` of `LICENSE`, `SECURITY.md`, `CONTRIBUTING.md`,
  `CHANGELOG.md`, `CODE_OF_CONDUCT.md`
- `rg` leak scans (internal markings, absolute paths, credentials)
- `scripts/` listing (22 scripts) + existence check of referenced scripts
- `Cargo.toml` `license = "MIT OR Apache-2.0"` vs `LICENSE` (MIT)
