# ADR-086: Certified JavaScript/TypeScript SDK and Web Engine Adapters

**Status:** Accepted
**Date:** 2026-08-03
**Deciders:** SDK Architecture Team, Web Platform Team, Security Team, Release Engineering
**Tags:** javascript, typescript, wasm, web, godot-html5, cocos, unity-webgl, certification

## Context

The 1.0.0 line ships native bindings (FFI ABI 1.1.0) plus the certified
WebAssembly runtime target (`wasm32-unknown-unknown`, 13-function frozen
surface). What was missing after ADR-085 was a **certified, documented web
distribution**: an official JS/TS SDK on npm, and thin adapters that embed the
same wasm runtime inside the four web engine runtimes (plain browser,
Godot HTML5, Cocos Creator web, Unity WebGL).

Two facts constrained the design:

1. **No Rust business logic may be duplicated.** Every web target must run the
   exact same certified runtime (`@musterbox/sdk-wasm`), never a re-implementation.
2. **The JS layer must be behaviour-free.** The browser surface cannot hold
   credentials, transport, or storage logic; all of that stays inside the wasm
   runtime (security invariant, ADR-081/083).

Additionally, the wasm-bindgen glue's default init fetches the `.wasm` via
`new URL(..., import.meta.url)`, which works in browsers (HTTP import maps) but
not under Node's `file://` scheme — so `@musterbox/sdk-js`'s declared
`engines.node >= 20` was not actually satisfiable at runtime.

## Decision

### 1. Package layout

Three npm packages under `packages/`, versioned 1.0.0 and published together:

- `@musterbox/sdk-wasm` — the wasm-bindgen-instrumented runtime binary + glue.
  A new `lib/index.js` entry keeps the glue's browser behaviour and, in Node,
  reads the binary from disk and hands the bytes to the same `__wbg_init`
  loader (fixes the Node `file://` fetch gap without changing the glue).
- `@musterbox/sdk-js` — thin, behaviour-free camelCase facade over the raw
  snake_case wasm exports (`createMusterBox`, `submitEvent`, `pollEvents`,
  ...). Zero network/storage/DOM access of its own.
- `@musterbox/sdk-ts` — re-exports `@musterbox/sdk-js` with full static types.

All packages are ESM-only, `sideEffects: false`, `engines.node >= 20`, with
`exports` type+import conditions. Browsers consume them via page-level import
maps mapping `@musterbox/sdk-js` / `@musterbox/sdk-wasm` to the repo's
`packages/*` sources (or an equivalent static asset host).

### 2. Engine adapters (thin relays, no logic)

All four embed the same `window.MusterBoxWeb` facade (sync
`start/submitEvent/tick/pollEvents/getStatus/getDiagnostics/shutdown`,
Promise-returning `create/authenticate/refresh/logout/flush`):

- **Browser** — vanilla JS, TS (`@musterbox/sdk-ts`), React 19, Vue 3 examples.
- **Godot HTML5** — non-threaded export (`thread_support=false`, no COEP
  requirement) with a custom web shell that installs the facade.
- **Cocos Creator 3.8** — SystemJS import-map bootstrap in the web template;
  demo self-bootstraps its component on the literal `director_after_scene_launch`
  event (the serialized-scene class registry is unavailable in headless builds
  and the `inlineEnum` release build has no Director event constants).
- **Unity WebGL** — `musterbox_webgl.jslib` + C# relay driving the same
  facade; code-review verified (no Unity editor in the build environment).

### 3. Certification gates

A web target is **certified** when all of the following hold (re-runnable):

- `scripts/check-wasm-artifacts.sh` passes (frozen 13-function export surface
  on the distributed binary).
- `scripts/package-js.sh 1.0.0` produces the three tarballs into
  `dist/javascript/` with verified contents, and the sdk-js unit suite passes.
- `node scripts/browser-smoke.mjs --all` reports **PASS** for all six targets
  (browser, browser-ts, browser-react, browser-vue, godot-html5, cocos-web).
- The npm tarballs install in a clean Node ≥ 20 project and run a full
  create → start → submit → tick → poll → shutdown lifecycle.
- `reports/PROMPT_23B_{COMPATIBILITY,SECURITY,PERFORMANCE}_AUDIT_REPORT.md`
  are on file and disclose their test scope (Chromium-only execution; Unity
  WebGL is contract-reviewed, not executed).

### 4. Manifest bookkeeping

- `compatibility-matrix.json` and `dist/manifests/compatibility-manifest.json`
  declare the `js` (ES2020+ import-map baseline) and `cocos` (3.8) engines
  alongside `unity`/`godot`; the manifest pins SHA-256 hashes of the three JS
  tarballs; `dist/checksums/SHA256SUMS` covers every dist file.
- The SBOM (`sbom.spdx.json`) lists the three npm packages as document
  packages, validated by `scripts/validate-sbom.sh`.

## Consequences

**Positive**

- Every web engine embeds byte-for-byte the same certified Rust runtime; web
  results are consistent with native and are covered by the same ADR-085/086
  certification posture.
- The security invariant holds: the JS/web layer has no exfiltration path
  (no transport or storage of its own), verified by static scan and audit.
- Node ≥ 20 runtime usage now works from the npm tarballs (wasm init wrapper).
- Packaging is repeatable (`package-js.sh`), reproducible in CI, and the six
  smoke targets give a machine-verifiable web gate.

**Trade-offs / residuals**

- Execution is verified on Chromium only; Firefox/Safari rely on the documented
  import-map + ES2020 floor (recorded as a known limitation in the matrix).
- Unity WebGL is verified by code review + jslib syntax check, not executed.
- Cocos's SystemJS module loader uses `eval`; deployments with a strict CSP
  must allow `unsafe-eval` for the engine loader (SDK code itself is eval-free).
- Godot HTML5 is shipped non-threaded; a threaded build requires a COEP/COI
  host.

**Notes**

- Supersedes nothing; extends the ADR-085 chain. Re-verified by the PROMPT 23B
  P5/P6/P7 audit reports and the 6/6 browser smoke suite.
