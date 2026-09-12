# PROMPT 23B — P5 Compatibility Audit Report (JS SDK + Web Adapters)

**Repo:** `/Users/mac/App_Projects/musterbox-sdk`
**Scope:** `@musterbox/sdk-js`, `@musterbox/sdk-wasm`, `@musterbox/sdk-ts`, and the
browser/Godot HTML5/Cocos Creator/Unity WebGL adapters.
**Verdict:** **PASS** — the web surface targets a single well-defined runtime
profile (modern evergreen browsers with WebAssembly + import maps + ES modules),
verified end-to-end in real execution on 6 targets.

## 1. Web platform surface used

The certified SDK and all adapters use only baseline web platform primitives:

| Capability | Used by | Notes |
|---|---|---|
| WebAssembly | all | `@musterbox/sdk-wasm` (wasm32-unknown-unknown, 442,653 bytes) |
| ES modules (`type: module`) | sdk-js/sdk-ts, examples, Unity template | ESM-only distribution; no CJS/UMD build |
| Import maps | sdk-js→sdk-wasm; Godot/Cocos/Unity templates | Bare specifier `@musterbox/sdk-js`/`@musterbox/sdk-wasm` resolved at page level |
| WebGL2 | Godot, Cocos | Godot non-threaded; Cocos `gfx-webgl2` + WebGL1 fallback |
| Canvas2D / rAF | all examples | event drain + frame loop |
| `document.title` | smoke protocol | `PASS`/`FAIL` assertion marker |
| Web Workers | none | runtime is single-threaded per page by design |

The JS SDK itself touches **no** DOM, storage, or network APIs (verified by
static scan — zero `fetch`/`XMLHttpRequest`/`WebSocket`/`localStorage`/
`indexedDB`/`navigator` references in `packages/sdk-js/src/index.js`), so it is
portable to any WebAssembly-capable JS host (browser, worker, Node ≥ 20).

## 2. Browser test matrix (real execution)

All smoke tests run headless against **Chromium Headless Shell 151.0.7922.34**
(Playwright `chromium-headless-shell` v1234) over a local HTTP server:

| Target | Engine/stack | Result | Measured boot→title |
|---|---|---|---|
| `/examples/browser/` | Vanilla JS | **PASS** | 503 ms |
| `/examples/browser-ts/` | TypeScript (`@musterbox/sdk-ts`) | **PASS** | — |
| `/examples/browser-react/` | React 19 | **PASS** | — |
| `/examples/browser-vue/` | Vue 3 | **PASS** | — |
| `/examples/godot-html5/` | Godot 4.7.1 export | **PASS** | 18,028 ms |
| `/adapters/cocos/demo/build/web-desktop/` | Cocos Creator 3.8.8 | **PASS** | 2,140 ms |

Import-map syntax, WebAssembly streaming instantiation, and the ESM `importmap`
are all exercised on the smoke server. **Chromium is the sole tested engine**;
the import-map feature and the ES2020+ syntax baseline (optional chaining, `??`,
private fields) imply the following support floor for untested browsers:
Chrome/Edge ≥ 89, Firefox ≥ 108, Safari ≥ 16.4 (first import-map support),
Opera ≥ 75. Older browsers require an import-map polyfill or a bundler build;
the `import` export condition in `@musterbox/sdk-js`/`@musterbox/sdk-wasm`
package.json makes bundler consumption (Vite/esbuild/webpack) the supported
fallback path.

## 3. Engine adapter compatibility

| Adapter | Tested | Runtime embedding |
|---|---|---|
| Browser (JS/TS/React/Vue) | **Executed (PASS)** | `<script type="importmap">` + module script |
| Godot HTML5 | **Executed (PASS)** | custom shell with import map + `window.MusterBoxWeb` facade |
| Cocos Creator 3.8 web | **Executed (PASS)** | SystemJS import map (`systemjs-importmap` type) + facade |
| Unity WebGL (2020.3+) | Code review only (no editor here) | template with both `UnityLoader.instantiate` and `createUnityInstance` paths + facade |

All four expose an identical `window.MusterBoxWeb` facade: sync
`start/submitEvent/tick/pollEvents/getStatus/getDiagnostics/shutdown` and
Promise-returning `create/authenticate/refresh/logout/flush`. GDScript, C#, and
TypeScript adapters are pure relays — the facade contract is the single
compatibility point across engines.

## 4. Cross-origin isolation profile

The smoke server sends `Cross-Origin-Opener-Policy: same-origin` only (no
`Cross-Origin-Embedder-Policy`), so pages are **not** `crossOriginIsolated`.
Consequences, all handled:

- Godot HTML5 is exported **non-threaded** (`thread_support=false`) — threading
  would require COEP/COI and the same-origin embedding of the wasm.
- The wasm runtime is single-threaded per page (documented); no SharedArrayBuffer.
- A COEP-enabled host can additionally run threaded builds; nothing in the SDK
  depends on it.

## 5. Export-surface compatibility (frozen ABI)

The wasm module exports 30 symbols: **13 public API** functions
(`init`, `start`, `authenticate`, `refresh`, `logout`, `submit_event`, `tick`,
`poll_events`, `get_status`, `get_diagnostics`, `flush`, `shutdown`, `version`)
plus wasm-bindgen glue (`memory`, `__wbindgen_*`, closure trampolines).
`scripts/check-wasm-artifacts.sh` gates the 13-function surface. The camelCase
JS surface is `MusterBox` (create/start/submitEvent/tick/pollEvents/getStatus/
getDiagnostics/authenticate/refresh/logout/flush/shutdown), `MusterBoxError`,
`isMusterBoxErrorShape`, `SDK_NAME`, `SDK_VERSION`.

## 6. Version / Node baseline

- `@musterbox/sdk-js` and `@musterbox/sdk-ts` declare `engines.node >= 20`;
  verified on Node v22.23.1 (16/16 unit tests pass).
- Package fields: `"type": "module"`, `"exports"` with `types` + `import`
  conditions, `"sideEffects": false` (tree-shaking friendly). `@musterbox/sdk-ts`
  re-exports sdk-js with static types; `tsc --noEmit` clean.

## 7. Residuals / limits

- Only Chromium was executed; Firefox/Safari rely on the documented import-map +
  ES2020 floor and are not yet smoke-tested (playwright browser matrix is a
  follow-up, not a gate).
- Unity WebGL remains code-review verified (no Unity editor in this
  environment); the jslib bridge is syntax-checked but not run.
- Godot/Cocos render via WebGL2; a WebGL1-only device falls back to the engine
  defaults, which may not include WebGPU/WebGL2-only effects.
