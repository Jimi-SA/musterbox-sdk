# PROMPT 25C — Cocos Adapter Boundary & Security Report

**Repo:** `/Users/mac/App_Projects/musterbox-sdk`
**Scope:** 25C P2 (feature completeness + boundary) + P6 (security review) for the
Cocos adapter (`adapters/cocos/`, `@musterbox/cocos`, SDK 1.0.0).
**Method:** `scripts/check-sdk-boundaries.sh`; a literal scan of
`adapters/cocos/src/`, `demo/`, and `examples/cocos-*` for storage/network/
credential access; dependency surface review; public-API parity check against
`@musterbox/sdk-ts`.
**Verdict:** **PASS** — the adapter owns no networking, no storage, and no
credential material; the backend boundary is enforced by the Rust core (ADR-083)
and statically proven here.

---

## 1. Network Boundary

- Adapter source contains **zero endpoint literals, zero fetch/XHR/WebSocket, and
  no `net`/`http` imports** — the only cross-boundary call is the in-process
  `window.MusterBoxWeb` facade (ADR-090).
- `bash scripts/check-sdk-boundaries.sh` → **PASSED, 0 errors**, including the
  "Cocos adapter ban": no endpoint literals, no networking/storage usage.
- Backend transport, retries, and endpoint knowledge are owned by the Rust core
  (ADR-081/083); the adapter relays JSON strings only.

## 2. Storage & Persistence

- No `localStorage` / `sessionStorage` / `IndexedDB` / cookies / file-system
  access anywhere in the adapter, demo, or samples.
- `credentialStore` config (when present) is forwarded verbatim to the runtime,
  which owns persistence semantics; the adapter never touches it.

## 3. Credential & Token Handling

- `authenticate(identifier, password)` **relays the parameters to the facade**
  and returns the runtime's `SubmitResult`; the adapter does not log, store, or
  retain either argument.
- The only log statement containing a value is the static warning string on
  component destroy — no user data, tokens, or passwords can reach the log via
  adapter code.
- Tokens never cross the L2 seam: `SessionInfo` exposes expiry/refresh metadata
  only; the session object remains inside the runtime.
- Security scan over adapter + demo + samples: only match for
  `password`/`token`/`credential` is the relayed `authenticate` signature; no
  storage writes, no secret material.

## 4. Dependency & Supply Surface

- Runtime Node requirement: none. The published `@musterbox/cocos` package has
  zero npm runtime dependencies; the only compile-time import is the engine `cc`
  module (typed by `cc-shim.d.ts`).
- The certified `@musterbox/sdk-js` + `@musterbox/sdk-wasm` packages are loaded by
  the build template at page load (import map), never vendored into the Cocos
  project.

## 5. Input Validation & Error Hygiene

- The adapter intentionally performs **no argument validation** (correct: the
  runtime owns validation; `invalid-config` / `invalid-event-payload` are runtime
  codes). It converts any non-shape throw into a typed `MusterBoxError` with code
  `internal` — no raw exceptions leak to game code untyped.
- Error-code surface verified against `crates/musterbox-wasm`: adapter-local
  `NOT_AVAILABLE`, `NOT_INITIALIZED`, `NOT_STARTED`, `INTERNAL` + the 13 stable
  runtime codes. See PROMPT_25C_ARCHITECTURE_AUDIT.md §6.

## 6. Memory & Panic Safety

- Wasm layer is safe Rust; the adapter JS is ES2020, no `unsafe`, no manual
  memory management.
- Panics are runtime-owned and surfaced through diagnostics
  (`panic_count`); the adapter forwards diagnostics verbatim (SDK redacts).

## 7. Feature Completeness vs `@musterbox/sdk-ts`

- Public surface (`initialize`, `start`, `submitEvent`, `getStatus`,
  `getDiagnostics`, `authenticate`, `refresh`, `logout`, `flush`, `shutdown`,
  `tick`, `pollEvents`, event narrowers) is complete for the web runtime.
- Compile-time parity is enforced by `tests/types.compat.ts`: mutual
  assignability with `@musterbox/sdk-ts` for `Config`, `SdkEvent`,
  `RuntimeStatus`, `SessionInfo`, `Diagnostics`, `SubmitResult` (compiled in the
  tests build via `tsconfig.tests.json`).
- **Honest gap:** there is **no purchase API on the web/wasm runtime** — the
  `cocos-purchases` sample explicitly documents the native (C ABI 1.2.0)
  boundary rather than faking it (verified against `musterbox-ffi`).

## 8. Findings

1. **PASS** — Network boundary enforced; boundary script reports 0 errors.
2. **PASS** — No storage/persistence access in the engine layer.
3. **PASS** — No credential or token material in adapter memory/logs.
4. **PASS** — Zero runtime npm dependencies; supply surface is the import-mapped
   certified package pair.
5. **PASS** — Purchase surface honestly reports web/native boundary (no fabricated
   success semantics).
