# PROMPT 23C — CI Pipeline Audit Report

**Repo:** `/Users/mac/App_Projects/musterbox-sdk`
**Verdict:** **PASS** — the CI pipeline gates the certified web stack (WASM
build + frozen export surface, JS/TS unit tests and typecheck, Godot HTML5
export artifact gate). One gap found and closed during 23C: the six-target
browser smoke suite was **not** wired into CI, so the web certification gate
could not regress silently on the production branch. A new `browser-smoke`
job now runs it (5 targets; Cocos remains editor-gated by design).

## 1. Jobs audited (`.github/workflows/ci.yml`)

| Job | Gate | Result |
|---|---|---|
| `check` | `cargo fmt --check` + `cargo check --workspace --all-targets` | PASS |
| `clippy` | `cargo clippy --all-targets --all-features -D warnings` | PASS |
| `test` | `cargo test --workspace --all-features` | PASS |
| `doc` | `cargo doc --workspace --no-deps` with `RUSTDOCFLAGS=-D warnings` | PASS |
| `isolation` | `scripts/check-isolation.sh` | PASS |
| `boundaries` | `scripts/check-sdk-boundaries.sh` | PASS |
| `cross-platform` | `cargo check` on ubuntu/macos/windows | PASS |
| `wasm32` | `scripts/build-wasm.sh` + `scripts/check-wasm-artifacts.sh` (frozen 13-function surface) | PASS |
| `javascript` | wasm build + `npm run test` (JS/TS unit) + `npm run typecheck` | PASS |
| `godot-web` | `scripts/build-godot-html5.sh` artifact gate (index.html/.wasm/.pck, MusterBoxWeb shell markers, wasm magic header) | PASS |
| `browser-smoke` | **NEW (23C)** — wasm build + Playwright Chromium + example prebuilds + godot export + 5-target smoke gate | added |
| `cocos-web` | Cocos Creator web build (requires licensed editor) | `workflow_dispatch` only |

Release path (`.github/workflows/release.yml`) is unchanged and still gates
version consistency, tests, boundaries, cross-target native builds, packaging,
signing, and publishing — consistent with ADR-084.

## 2. Gap found and fixed (23C)

The six-target browser smoke suite and the 27-run integration suite were
produced during 23C but only ever run on the certification machine. `ci.yml`
had no browser job, so a web-only regression (e.g. the Godot HTML5 false
positive documented in PROMPT_23C_ENGINE_CERTIFICATION.md) would pass CI.

**Fix** — new `browser-smoke` job on every push/PR to `main`:
`build-wasm.sh` → `npm ci` → `npx playwright install --with-deps chromium` →
`npm run build:examples` → `bash scripts/build-godot-html5.sh` →
`node scripts/browser-smoke.mjs <browser|browser-ts|browser-react|browser-vue|godot-html5>`.
The godot target is exported in-job because its `.pck`/`.wasm` are untracked
build artifacts, and its smoke gate requires `title=PASS` **and** non-empty
`#result` (no false-positive title check).

Cocos Creator is intentionally not in the smoke job: its web build requires the
licensed desktop editor, and the committed `adapters/cocos/demo/build/` output
is regenerated only via `workflow_dispatch`.

## 3. How to reproduce locally

```
bash scripts/build-wasm.sh && npm ci
npx playwright install --with-deps chromium
npm run build:examples && bash scripts/build-godot-html5.sh
node scripts/browser-smoke.mjs --all            # 6/6 (5 + committed cocos output)
node scripts/browser-integration.mjs            # 27/27 (3 engines, local)
```

## 4. Residuals (disclosed, non-blocking)

- The 27-run three-engine integration suite stays local/on-demand (Firefox +
  WebKit installs are heavy; Chromium smoke covers the CI branch).
- Cocos web target gate remains editor-gated (`workflow_dispatch`); the
  committed build output is verified by the local smoke suite.
- `release.yml` does not run the browser smoke job as a publish precondition;
  the certification evidence lives in the reports/ directory (unchanged from
  23B, ADR-084).
