# ADR-087: Web/Engine Certification — Cross-Browser Validation, JSON-String Bridge Contract, and CI Gate

**Status:** Accepted
**Date:** 2026-08-03
**Deciders:** SDK Architecture Team, Web Platform Team, Engine Integration Team, Release Engineering
**Tags:** javascript, wasm, browser, godot-html5, cocos, unity-webgl, certification, ci, adr-086

## Context

ADR-086 shipped the certified JS/TS SDK and the four web engine adapters, but
certification evidence was Chromium-only: Firefox/WebKit were recorded as a
known limitation, the Godot HTML5 target's smoke gate was weak, and the browser
smoke suite was not wired into CI. Before the 1.0 web distribution can be
called production-certified, three gaps had to close:

1. **Cross-browser evidence.** The integration suite must actually execute on
   Chromium, Firefox, and WebKit, not just assert on one engine.
2. **A real Godot gate.** `examples/godot-html5/index.html` gated on
   `document.title === 'PASS'`, which the shell could set even when the
   adapter never ran (the title defaulted to PASS before any lifecycle check).
3. **CI coverage.** A web-only regression (like the Godot false positive)
   could pass CI because no browser job existed on the main branch.

Root cause of the Godot false positive (investigated in 23C): the GDScript
adapter uses `JavaScriptBridge.eval()`, which returns JS booleans as an
untyped Variant and returns `null` for JS objects. The adapter's `available()`
compared `v == true` on a non-bool Variant, failed to compile, and the script
never ran — yet `document.title` was already `PASS`.

## Decision

### 1. The JSON-string bridge contract (Godot HTML5 + Cocos/Unity parity)

For sync adapter calls the shell facade (`web_custom.html`/`index.html`)
returns **JSON strings**, never JS objects or booleans:

- `available()` evals `String(...)` and asserts `"true"`.
- `start`, `submitEvent`, `tick`, `pollEvents`, `getStatus`, `getDiagnostics`,
  `shutdown` return JSON strings parsed on the GDScript side.
- `create` remains Promise-based and accepts a string **or** an already
  materialized object (`typeof cfg === 'string' ? JSON.parse(cfg) : cfg`).

This is the documented contract for any new engine adapter embedding the
certified runtime: the JS layer converts between the wasm facade and plain
JSON strings at the engine boundary, keeping the adapter behaviour-free
(ADR-081/083 invariant).

### 2. Strict Godot smoke gate

`scripts/browser-smoke.mjs` now requires **both** `document.title === 'PASS'`
**and** a non-empty `#result` for the Godot HTML5 target, so a shell-level
false positive cannot satisfy the gate. The exported target runs all 11
lifecycle checks against the real certified runtime.

### 3. Cross-browser certification evidence

`scripts/browser-integration.mjs` runs 27 scenarios on Chromium, Firefox, and
WebKit (3×27 = 81 executions) covering the auth wire contract, offline
rejection, token rotation, and the full lifecycle facade. Firefox/WebKit are
no longer a known limitation (ADR-086 trade-off superseded for the integration
surface).

### 4. CI browser gate

A new `browser-smoke` job on `ci.yml` builds the wasm, installs Playwright
Chromium, prebuilds the TS/React/Vue examples, exports the Godot HTML5 target,
and runs the 5 buildable smoke targets on every push/PR to `main`. Cocos
remains `workflow_dispatch` (licensed editor required).

## Consequences

**Positive**

- The Godot HTML5 target is verified end-to-end: the exported web app runs the
  real certified SDK and passes all 11 checks with a genuine PASS marker.
- Web results are now validated on all three major browser engines.
- The production branch has a machine-verifiable web gate; a web-only
  regression cannot silently pass CI.
- The JSON-string bridge contract gives engine implementers a single documented
  pattern (Godot HTML5 verified; Unity jslib/Cocos reviewed against it).

**Trade-offs / residuals**

- The 27-run three-engine integration suite stays local/on-demand (Firefox +
  WebKit Playwright installs are heavy); CI runs the Chromium smoke gate.
- Cocos web build still requires the licensed editor (`workflow_dispatch`).
- Unity WebGL remains code-reviewed (jslib syntax check), not executed in a
  browser.

**Notes**

- Supersedes the "Firefox/Safari untested" and "godot gated on title only"
  limitations recorded in ADR-086/23B. Extends the ADR-085 chain. Evidence:
  `reports/PROMPT_23C_*`, `docs/wasm/BROWSER_VALIDATION.md`, the
  `compatibility-matrix.json` `known_limitations` update.
