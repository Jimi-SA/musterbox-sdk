# Prompt 22F Phase 7 — Repository Hygiene Audit

**Prompt:** 22F (Final Documentation Consolidation, Repository Cleanup & Production Certification)
**Phase:** P7 — Repository Hygiene
**Date:** 2026-08-03
**Scope:** repo root, `examples/`, `.github/`, `crates/`, stray/generated artifacts
**Result:** PASS (1 cleanup applied; non-blocking findings documented)

## 1. Applied Cleanup

| Item | Action | Rationale |
|---|---|---|
| `examples/config/` (contained only an empty `invalid/` subdirectory) | **Removed** | Empty, untracked, and unreferenced anywhere in `docs/`, `reports/`, scripts, or workflows. The live directory is `examples/configs/` (referenced by `CONFIGURATION_GUIDE.md:116`). |

`examples/` now contains only real content: `configs/` (6 valid + 8 invalid
fixtures), `godot-demo/`, `reference-game/`, `rust-headless/`, `unity-demo/`.

## 2. Findings

### F1 — `crates/musterbox-wasm/` is orphaned and unbuildable (medium)

- Untracked, **not** a workspace member (absent from `Cargo.toml` `members`).
- Its `Cargo.toml` uses workspace inheritance (`version.workspace = true`,
  `edition.workspace = true`, `serde = { workspace = true }`, …) without a
  local `[workspace]`, so it cannot resolve as a standalone package and cannot
  build in its current state.
- Referenced nowhere: zero hits in `docs/`, `README.md`, or `reports/`.
- **Recommendation:** either add it to workspace `members` (and document it) or
  delete it. **Not actioned** — it is uncommitted working-tree content and the
  decision belongs to the maintainers.

### F2 — `.github/` lacks community surfaces (medium, feeds P9)

- `.github/` contains only `workflows/` (`ci.yml`, `cross-compile.yml`,
  `isolation.yml`, `miri.yml`, `release.yml`, `security.yml`).
- Missing: `ISSUE_TEMPLATE/`, `PULL_REQUEST_TEMPLATE.md`, `CODEOWNERS`,
  `.github/dependabot.yml`.
- Tracked in `PROMPT_22F_OPEN_SOURCE_READINESS.md` (P9).

### F3 — macOS `.DS_Store` files on disk (cosmetic)

- Present in many directories (root, `docs/`, `crates/`, `adapters/`,
  `examples/`, `schemas/`, `verification/`, `target/`).
- Already covered by `.gitignore` (`DS_Store`); none are tracked. No action
  required beyond eventual local cleanup.

### F4 — Empty Unity plugin staging dirs (benign)

- `adapters/unity/Plugins/{macOS,iOS,Linux,Android,Windows}/` and
  `Samples~/*/Scenes/` are empty on disk. Git does not track empty
  directories, so they are not repository state; they are build/editor staging
  locations.

### F5 — Untracked in-progress 22-series work (informational)

- Several crates/files are uncommitted: `crates/musterbox-native/`,
  `include/musterbox_ffi.h`, `crates/musterbox-sdk/src/{purchase,security}.rs`,
  `crates/musterbox-session/src/{auth,contract,jwt}.rs`,
  `crates/musterbox-testkit/src/mock_authenticator.rs`, `docs/decisions/ADR-082..085`,
  and all 22F reports. `musterbox-native` is a declared workspace member and
  is expected; the others are phase deliverables awaiting commit. Nothing in
  this phase commits without explicit user request.

### F6 — Intentional structures confirmed healthy

- `schemas/protocol/protocol-v1.schema.json` + `schemas/reserved/` (reserved
  slot) — intentional, present.
- `verification/` — separate standalone workspace with `REPORT.md`, unused by
  the SDK workspace by design.
- `.gitignore` correctly excludes `target/`, `dist/`, `Cargo.lock`,
  `.DS_Store`, `.env`.
- Root `Cargo.lock` exists on disk but is gitignored (SDK-style choice; note
  committed lockfiles aid reproducibility, not changed here).

## 3. Verdict

**PASS** — the one true hygiene defect (empty dead directory) is removed. No
tracked artifact is broken, no secrets/temp/build output are tracked, and the
remaining findings are decisions for maintainers (F1, F2) or cosmetic (F3, F4).

## Evidence

- `rmdir examples/config/invalid examples/config` (verified empty first)
- `git status --porcelain` / `git ls-files` scans
- `.gitignore` contents
- `find` scans for empty dirs, `.DS_Store`, temp files
- `rg` scans confirming zero references to the removed path
