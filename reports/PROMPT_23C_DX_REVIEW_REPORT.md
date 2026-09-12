# PROMPT 23C — Developer Experience Review Report

**Repo:** `/Users/mac/App_Projects/musterbox-sdk`
**Verdict:** **PASS** — the certified web stack is as easy to adopt as the
native stack, with deterministic verification commands, import-map-first
examples, and versioned npm packages.

## 1. How a new user starts (measured, not assumed)

| Path | Steps from a clean checkout | Docs |
|---|---|---|
| Native (Rust/FFI) | `cargo build` → use `musterbox_sdk` crate or the C ABI | `integration/QUICKSTART.md` |
| Browser (JS) | `npm install @musterbox/sdk-js @musterbox/sdk-wasm` → copy import-map snippet → `create({config})` | `packages/sdk-js/README.md` |
| Godot HTML5 | open `adapters/godot/html5/demo/` → F6 export via `build-godot-html5.sh` | `adapters/godot/README.md`, `docs/wasm/BROWSER_VALIDATION.md` |
| Cocos web | import `@musterbox/sdk-js` via SystemJS import-map | `adapters/cocos/README.md` |
| Unity WebGL | import the adapter package → jslib facade | `adapters/unity/Documentation~/WEBGL.md` |

## 2. DX strengths verified in 23C

- **One command to verify everything:** `npm run certify:web` runs the full
  bundle (smoke, integration, TS certification, godot export gate). Per-target
  commands exist too (`npm run smoke:browser`, `node scripts/browser-integration.mjs`).
- **Import-map-first, no bundler required:** browser/TS/React/Vue/Godot/Cocos
  all boot the SDK through page-level import maps; a bundler is optional and
  out of the runtime path (ADR-086/087).
- **Idiomatic facade:** camelCase `create/start/submitEvent/tick/pollEvents/
  getStatus/getDiagnostics/authenticate/refresh/logout/flush/shutdown` with
  Promise-based async entry points; TypeScript declarations certified 5/5.
- **Engine parity documented:** the JSON-string bridge contract (ADR-087) is the
  single pattern every engine adapter follows, so Godot/Cocos/Unity consumers
  get identical behaviour from the same wasm runtime.
- **Fail-fast gates:** the Godot HTML5 smoke requires `title=PASS` **and**
  non-empty `#result`; a broken adapter cannot silently "pass".
- **Deterministic reproduction:** all suites are offline/deterministic and
  repeatable from the repo root (measured, see §4).

## 3. Friction points found and resolved during 23C

1. **Godot HTML5 silently failing** (the false positive) was a genuine DX trap:
   `document.title` defaulted to PASS even when the adapter never loaded. Now
   gated on real execution results, and the root cause is documented so future
   adapter authors avoid the untyped-Variant trap (`JavaScriptBridge.eval`).
2. **Node `file://` fetch gap** in the wasm-bindgen glue (ADR-086) — already
   fixed before 23C; the npm tarballs work under Node ≥ 20.
3. **Cocos/CUnity editor requirements** remain a documented friction point
   (build outputs are editor-generated); mitigated by smoke-testing committed
   Cocos output and code-reviewing the Unity jslib.

## 4. Measured verification

```
node scripts/browser-smoke.mjs --all      → 6/6 PASS (Chromium, incl. gated godot)
node scripts/browser-integration.mjs      → 27/27 PASS (chromium, firefox, webkit)
bash scripts/ts-certification.sh          → 5/5 cells PASS + clean declaration build
bash scripts/build-godot-html5.sh         → export + artifact gates PASS
godot --headless --path adapters/godot/html5/demo → 10/10 (native stub, exit 0)
```

## 5. Residuals (disclosed, non-blocking)

- Unity WebGL is contract-reviewed, not interactively executed (no editor in
  this environment); the jslib syntax check passes.
- Cocos web regeneration requires the licensed editor; committed output is
  smoke-verified.
- The 27-run three-engine integration suite is local/on-demand; CI gates the
  5-target Chromium smoke.
