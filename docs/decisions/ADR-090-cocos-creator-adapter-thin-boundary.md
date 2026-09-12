# ADR-090: Cocos Creator Adapter — Thin TypeScript Boundary over the Certified WebAssembly Runtime

**Status:** Accepted
**Date:** 2026-08-04
**Deciders:** SDK Architecture Team, Engine Integration Team, Cocos Platform Team, Security Team
**Tags:** cocos, typescript, wasm, web, engine-adapter, boundary, adr-081, adr-083, adr-086

> Note: the PROMPT 25A brief labels this "ADR-086-cocos-adapter-boundary";
> ADR-086 (certified JS/TS SDK and web engine adapters) already exists, so this
> record is filed as **ADR-090** per the repository's sequential numbering
> (docs/decisions/README.md).

## Context

The certified SDK ships a WebAssembly runtime (`@musterbox/sdk-wasm`) wrapped
by a behaviour-free JavaScript facade (`@musterbox/sdk-js`, ADR-086) with full
static types (`@musterbox/sdk-ts`). ADR-086 names Cocos Creator as a web
adapter target. Cocos Creator 3.8.x is a first-class engine integration: its
web/WebGL build runs in the browser, exactly where the certified wasm runtime
is the sanctioned engine. The adapter must be a thin, presentation-only
TypeScript translation layer (ADR-081 Layer 3) with **zero business logic**: the
SDK owns authentication, session, events, transport, retries, protocol,
storage, and diagnostics (ADR-082/083). A pre-25A Cocos demo project
(`adapters/cocos/demo/`) already demonstrates the relay pattern and the
build-template loading contract; the 25A deliverable promotes it to a canonical
library while preserving every boundary invariant.

## Decision

1. **Binding path.** The Cocos adapter binds the SDK exclusively through the
   certified wasm runtime via the JSON-string bridge contract (ADR-086/087),
   i.e. the `@musterbox/sdk-js` camelCase facade (typed by `@musterbox/sdk-ts`).
   In the compiled Cocos web bundle the facade is reached through the
   `window.MusterBoxWeb` relay installed by the custom build template
   (importmap → `@musterbox/sdk-js` + `@musterbox/sdk-wasm`). The adapter never
   imports Rust crates and never re-implements the facade. (Native Cocos
   targets, future: the certified C ABI, ADR-088/089 — out of scope for 25A.)

2. **Layer 3 responsibilities only.** The adapter may only:
   - initialize, start, shutdown (SDK lifecycle)
   - authenticate, refresh, logout (relay; tokens never leave the SDK, ADR-082)
   - submit events, poll events (per-frame outbox drain, ADR-025)
   - receive events and forward them to a Cocos event target
   - lifecycle, status, diagnostics, logging (forwarded verbatim)
   Everything else belongs inside the SDK.

3. **Strictly forbidden in the Cocos adapter:**
   - authentication workflows, credential storage, refresh orchestration
   - retry logic, backoff, reconnection
   - event sequencing, batching, queue management, protocol parsing
   - session state machines (the adapter holds only `ready`/`started` flags)
   - HTTP/WebSocket networking and backend endpoint paths
   - wallet/purchase orchestration and PIN validation
   - business rules, error classification, security decisions
   - `localStorage`/`sessionStorage`/cookie access (storage is the runtime's
     pluggable backends, ADR-026)

4. **Threading / scheduling.** All SDK interaction happens on the Cocos main
   thread. The runtime is polled (never callback-driven); the adapter drains the
   outbox once per frame (both `Component.update(dt)` and a
   `requestAnimationFrame` fallback). Async SDK calls return Promises resolved
   via normal microtask semantics.

5. **Singleton.** The runtime holds one instance per page; the adapter mirrors
   that contract with exactly one live adapter, released on `shutdown()`
   (idempotent), so a page can re-initialize.

6. **Config.** The adapter builds the `MusterBoxConfig` object and forwards it
   as-is to the SDK. **No validation, no defaults, no enrichment** — validation
   and fingerprinting happen inside the certified runtime
   (`WasmConfig::validate` → shared manifest validator).

7. **Enforcement.** `scripts/check-sdk-boundaries.sh` is extended to scan
   `adapters/cocos/` for endpoint literals, forbidden tokens, storage access,
   and networking references; the boundary is documented in
   `docs/cocos/ARCHITECTURE.md` and `docs/SDK_BOUNDARIES.md`. A library-level
   unit test additionally asserts the adapter never references transport,
   protocol, or storage identifiers beyond the facade seam.

## Consequences

**Positive**

- Cocos games get the identical certified runtime and behaviour as Unity,
  Godot, Unreal, and web consumers; the SDK is the single source of truth.
- The adapter is reviewable: it contains only marshaling, lifecycle wiring,
  event forwarding, and config construction.
- No token or credential material exists in Cocos code (ADR-082 holds);
  credential-store selection is purely a config passthrough.
- Reuses the existing headless build gate
  (`scripts/build-cocos-html5.sh`) and browser smoke test.

**Trade-offs / residuals**

- Cocos Creator compiles only a project's `assets/`, so the demo carries a thin
  relay copy of the library entry (kept in sync by the build step) rather than
  importing the package source directly.
- Headless/CI Cocos builds cannot serialize custom components into scenes, so
  the demo self-attaches its component at runtime and headless editor exit
  codes are not asserted (artifact gates instead).
- A full Cocos build requires a Cocos Creator 3.8.x install; CI runs
  structural, boundary, TypeScript, and browser-smoke gates but not an editor
  build (same posture as Unreal UBT / Unity WebGL editor-gated builds).

**Related**

- Extends the chain: ADR-081 (layers), ADR-083 (network boundary), ADR-086/087
  (web adapters), ADR-088/089 (native C-ABI adapters). Evidence:
  `reports/PROMPT_25A_COCOS_DISCOVERY.md`, `docs/cocos/ARCHITECTURE.md`,
  `reports/PROMPT_25A_COCOS_FOUNDATION_REPORT.md`.
