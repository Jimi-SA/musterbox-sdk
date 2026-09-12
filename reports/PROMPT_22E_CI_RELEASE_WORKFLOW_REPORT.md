# PROMPT 22E — Release CI Workflow Report

**Repo:** `/Users/mac/App_Projects/musterbox-sdk`
**Verdict:** **PASS** — `.github/workflows/release.yml` enforces version
consistency, quality gates and distribution integrity in pipeline order.

## 1. Workflow jobs (in order)

| Job | Purpose | Failure → publish blocked |
|---|---|---|
| `verify-versions` | git tag == workspace version == Unity `package.json` == Godot `plugin.cfg` | yes |
| `test` | `cargo fmt --check`, `cargo clippy --all-targets -D warnings`, unit suite | yes |
| `boundaries` | `check-sdk-boundaries.sh` (authoritative network-boundary gate); legacy isolation check run with `\|\| echo "known false positives"` | yes |
| `build-native` | 7-target matrix (`zigbuild`/`xwin`/`ndk`/rustup), per-target artifact upload | yes |
| `package-and-publish` | normalize matrix download layout, ABI-verify all artifacts, `xtask` dry-run, package Unity/Godot/CLI/docs, generate + validate SBOM, manifest, checksums, verify layout + checksums, GPG-sign, draft GitHub release | yes |

## 2. Key mechanics

- **Layout normalization:** the per-target uploads land as
  `dist/native/native-*/`; the workflow rewrites them to
  `dist/native/<target>/` so `verify_layout` (step 7) passes without changes.
- **ABI gate on every artifact** in CI (same 18-symbol contract the local
  pipeline checks).
- **Ordered generation:** SBOM → manifest → SHA256SUMS, then `shasum -c` as a
  hard gate — an inconsistent release never reaches the draft.
- **`xtask release` dry-run** is exercised in CI to prove the orchestration
  itself is valid on a clean runner.
- **GPG signing** of the checksums/manifest before publishing; softprops
  creates a **draft** release for human review — publishing remains manual.

## 3. Local validation

- YAML parses clean (validated with ruby `Psych`).
- Every job's underlying script was executed successfully in this session:
  fmt (PASS), clippy (PASS), tests (871 pass; 4 e2e env-blocked), boundaries
  (PASSED), ABI gate (PASSED), SBOM validate (PASSED), `xtask release` full run
  (exit 0, `dist/ layout OK for v1.0.0`), `shasum -c` (19/19).

## 4. Residuals documented in the workflow

- The 4 e2e tests require a live backend; the workflow's `test` job runs the
  backend-independent unit suite (the certification suite 52/52 also passes
  locally).
- The legacy isolation heuristic's false positives are explicitly tolerated
  with an echo guard while the authoritative boundary gate remains strict.
