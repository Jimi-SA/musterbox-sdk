# PROMPT 25B — Cocos Creator Adapter: Production Integration Report

**Status:** production integration complete. `@musterbox/cocos` is a
certified thin TypeScript bridge over the certified WASM/JS SDK — typed events,
typed auth/session view, exhaustive error mapping, a real-browser gate against
the actual wasm runtime, samples, docs, and release packaging. All gates green.

## 1. Deliverables (phases 1–15)

| # | Phase | Delivered |
|---|---|---|
| 1 | Discovery | `reports/PROMPT_25B_DISCOVERY.md` (ADR matrix F1–F6) |
| 2 | Lifecycle | Parity verified against `@musterbox/sdk-js` (no code change needed, F1) |
| 3 | Auth | `getSessionStatus()` projection, restore-session sample, typed `session-*` event handling |
| 4 | Events | `SdkEventTag`/`LifecycleEventTag`/`SessionEventTag`/`GameplayEventTag`, `SdkEventPayload`, narrowers `getSdkEventTag`/`isKnownTag`/`isCommandProcessed`/`commandPayload`/`isTimerExecuted`/`timerTag`/`toPayload` |
| 5 | Browser | `scripts/browser-smoke.mjs` — real wasm + adapter in headless Chromium; wired into `run-tests.sh` |
| 6 | TS API | `API_REFERENCE.md` updated; `version` + `SDK_VERSION`; surface parity audit |
| 7 | Cocos | Editor integration documented (build template, attach-to-node, demo); editor build gate stays a documented limitation |
| 8 | Diagnostics | `getDiagnostics` relay + browser verification of real `sdk_version`/lifecycle; session projection |
| 9 | Perf | dispatcher emits without per-event snapshot; per-frame poll closure hoisted (no per-frame closures) |
| 10 | Errors | exhaustive mapping test — all 13 `WasmErrorCode` values verbatim, sync + async; `isMusterBoxError` guard; `INTERNAL` wrap |
| 11 | Samples | `cocos-auth`, `cocos-events`, `cocos-purchases` (+ existing `cocos-basic`) — all typecheck vs cc-shim |
| 12 | Testing | 61 unit tests + browser gate (was 40); boundary scan PASSED |
| 13 | Packaging | `scripts/package-cocos.sh` → `dist/cocos/musterbox-cocos-1.0.0.tgz`; manifest Cocos entry `@musterbox/cocos`; 25-file checksums verify |
| 14 | Docs | `EVENTS`/`AUTHENTICATION`/`CONFIGURATION`/`DEPLOYMENT`/`TROUBLESHOOTING` new; `API_REFERENCE`/`QUICKSTART` updated; docs index |
| 15 | Certification | This report; full gate suite green |

## 2. Architecture in one paragraph

The adapter remains a zero-logic relay (ADR-081 Layer 3, ADR-090): a Cocos
`MusterBox` `Component` hosts an engine-agnostic `LifecycleManager` + event
dispatcher, and every call crosses the `window.MusterBoxWeb` facade (installed
by the web build template) as a JSON-string boundary to the certified
`@musterbox/sdk-js` over the frozen 13-function wasm surface (ADR-086). 25B
added **typed presentation only**: the runtime's string-tagged event stream is
decoded by pure shape-assertion narrowers; session state is projected read-only
via `getSessionStatus()`; runtime error codes are surfaced verbatim. No
classification, networking, storage, or session logic was added — verified by
the boundary scan and the event tests.

## 3. Verification results

| Gate | Result |
|---|---|
| `bash adapters/cocos/scripts/run-tests.sh` | **PASSED** — 61/61 unit tests + browser gate |
| `scripts/check-sdk-boundaries.sh` | **PASSED** — 0 errors (Cocos ban, secure-purchase section) |
| Browser gate (real wasm, headless Chromium) | **PASSED** — 14/14 assertions; drained tags `event-queued, sdk-starting, sdk-started, configuration-accepted` |
| Demo typecheck (cc-shim harness) | **PASSED** (exit 0) |
| Samples typecheck (`cocos-basic/auth/events/purchases` + demo, cc-shim harness) | **PASSED** (exit 0) |
| `scripts/package-cocos.sh 1.0.0` | **PASSED** — tarball verified (dist + d.ts, src, cc-shim, build template) |
| `cd dist && shasum -a 256 -c checksums/SHA256SUMS` | **PASSED** — 25/25 |
| `cargo check -p musterbox-certification` | **PASSED** — after `COCOS_PACKAGE` → `@musterbox/cocos` |

## 4. Notable decisions

- **Typed events are types + pure narrowers, never routing logic.** The
  dispatcher still keys only on `deliveryClass` and `'*'`; tag→category mapping
  lives in docs/types, so a future runtime tag cannot break the adapter.
- **Purchase boundary is honest (F2).** The web runtime has no purchase API
  (ADR-086/089). The `cocos-purchases` sample drives purchase-relevant gameplay
  events through the certified `submitEvent` path and documents the native-only
  boundary instead of fabricating an API.
- **`getSessionStatus` lives on `LifecycleManager`** (engine-agnostic core) so
  it is unit-tested in Node; the `Component` delegates (thin wiring).
- **Browser gate reuses the exact build-template seam** (import map +
  `window.MusterBoxWeb` facade + adapter `dist/` as plain ES modules), so it
  validates the production path without a Cocos Creator install.
- **`SDK_VERSION` moved to `src/version.ts`** — the Component can import it
  without a cycle through the public entrypoint; a test pins it to
  `package.json`.

## 5. Known limitations

- **Cocos Creator editor build/export** cannot be executed in this environment
  (no editor headless run; the Cocos engine d.ts present on disk produces
  pre-existing engine typing noise). The build-template wiring is structurally
  gated and the real-browser gate covers the runtime path the template serves.
- **Native (non-web) Cocos builds** are not covered — the web runtime has no
  purchase API; native purchase surfaces (C ABI 1.2.0, ADR-089) are reached via
  native adapters and are out of scope for this web adapter.
- The offline browser gate shows two expected `ERR_NAME_NOT_RESOLVED` console
  errors from the sandbox backend DNS lookups (auth/logout network attempts);
  the typed rejection assertions pass.

## 6. Files touched this phase

- `adapters/cocos/src/` — `events.ts` (narrowers + emit micro-perf),
  `types.ts` (event tags, payloads, `SessionStatus`), `errors.ts`
  (`isMusterBoxError`), `lifecycle.ts` (`getSessionStatus`), `MusterBox.ts`
  (delegation + `version`), `version.ts` (new), `index.ts` (exports)
- `adapters/cocos/tests/` — `events-typed.test.ts`, `errors-mapping.test.ts`,
  `version.test.ts` (new); `lifecycle.test.ts` (session-status tests)
- `adapters/cocos/tests/browser/smoke.html` + `scripts/browser-smoke.mjs` (new)
- `adapters/cocos/cc-shim.d.ts` (Label + `property` for samples), `package.json`
  (`files` += build template), `README.md` (new), `scripts/run-tests.sh` (browser gate)
- `examples/cocos-auth|events|purchases/` (new), docs `docs/cocos/` (5 new + 2 updated)
- `scripts/package-cocos.sh` (new), `dist/cocos/` (tarball),
  `dist/manifests/compatibility-manifest.json` (Cocos package_name + hash),
  `dist/checksums/SHA256SUMS` (regenerated)
- `crates/musterbox-certification/src/scenarios/platform.rs` (`COCOS_PACKAGE`)
- `reports/PROMPT_25B_DISCOVERY.md`, `CHANGELOG.md`
