# PROMPT 23B — P6 Security Audit Report (JS SDK + Web Adapters)

**Repo:** `/Users/mac/App_Projects/musterbox-sdk`
**Scope:** `@musterbox/sdk-js`, `@musterbox/sdk-wasm`, and the
browser/Godot HTML5/Cocos Creator/Unity WebGL adapter bridges.
**Verdict:** **PASS** — the JS layer is a behaviour-free relay with **zero**
network, storage, or DOM access; all security-sensitive logic remains in the
Rust/wasm runtime; no secrets; no dynamic code generation in SDK packages.

## 1. Secret scan

```
$ bash scripts/check-secrets.sh
Total potential secrets found: 0
PASSED: No secrets detected
```

Applies to the whole repo including the web adapter sources, templates, built
`examples/godot-html5/` and `adapters/cocos/demo/build/web-desktop/`. The
distributable web artifacts (built Godot export, built Cocos output) contain no
API keys or tokens.

## 2. Network / storage / DOM surface of the JS SDK

`packages/sdk-js/src/index.js` (283 lines, 8,069 bytes) was statically scanned
for host-environment access: **0** `fetch`, `XMLHttpRequest`, `WebSocket`,
`localStorage`, `sessionStorage`, `indexedDB`, `navigator`, `document.` or
`window.` references. The module imports only `@musterbox/sdk-wasm` (the
wasm-bindgen glue), converts snake_case→camelCase, serializes the JSON boundary,
and maps thrown `{code, message}` strings to typed `MusterBoxError`. The same
holds for the adapter layers (GDScript/C#/TypeScript relays to the
`window.MusterBoxWeb` facade).

This is the security invariant: **the JS/web layer cannot exfiltrate — it has
no transport or storage capability.** All sensitive state (credentials, keys,
sessions) lives inside the certified wasm runtime; default credential store is
`memory` (observed in runtime status: `credentialStore: memory`), matching the
documented storage trust model.

## 3. Dynamic code execution (CSP relevance)

| Artifact | `eval` / `new Function` | Notes |
|---|---|---|
| `@musterbox/sdk-js` | **0** | static, tree-shakeable |
| `@musterbox/sdk-wasm` glue (lib + generated) | **0** | wasm-bindgen output |
| Godot export (`examples/godot-html5/`) | 0 | engine uses standard script tags |
| Cocos output (`adapters/cocos/demo/build/web-desktop/`) | 1 | Cocos **SystemJS** loader evaluates modules |

The SDK itself is fully compatible with a `script-src` CSP that forbids
`eval`. The one `eval`-family usage found is inside Cocos's own `system.bundle.js`
(SystemJS module loader), which is a Cocos engine concern, not an SDK one.
Cocos-hosted deployments that enforce a strict CSP must allow `unsafe-eval` for
the engine's module loader or use a Cocos non-SystemJS loader variant.

## 4. Supply chain and origin

- The web SDK is served **same-origin** (import map → repo-local `/packages/*`)
  in every adapter template and the smoke server; there are no third-party CDN
  URLs in any template.
- WebAssembly is fetched as a static same-origin binary; the wasm has no
  network capability beyond what the JS host provides (none is wired).
- SBOM, checksums, and GPG-signed release attestation for the native surface
  were previously certified (PROMPT 22E); the JS SDK adds no new third-party
  runtime dependencies beyond wasm-bindgen glue (`@musterbox/sdk-wasm`).

## 5. Adapter boundary review

- **Unity WebGL (`musterbox_webgl.jslib`):** only JSON strings cross the
  JS↔C boundary; async operations are relayed through an outbox drained by
  `MusterBoxWeb_PollResult`; sync calls return malloc'd NUL-terminated JSON and
  throw-capture to `{"ok":false,"error":...}`. No eval, no host APIs.
- **Cocos (`MusterBox.ts`):** pure relay over the facade; `requestAnimationFrame`
  polling drain only; no DOM writes besides the smoke `document.title`.
- **Godot (`main.gd` + shell):** same facade contract; engine wasm is
  non-threaded (no SharedArrayBuffer / cross-origin isolation requirement).

## 6. Residuals

- Cocos SystemJS `eval` is an engine loader property (documented in §3); not an
  SDK defect.
- Unity WebGL bridge is code-review verified only (no editor available); its
  security posture is inherited from the reviewed jslib + facade contract.
- The `check-secrets.sh` TODO/FIXME pattern count (9) are code comments, not
  credentials; `Total potential secrets: 0`.
