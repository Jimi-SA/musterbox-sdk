# PROMPT 25B — Cocos Creator Production Integration: Discovery Report

**Status:** discovery complete. 25A's thin adapter is verified in place and
compliant; 25B gaps are enumerated below and drive the production integration.

## 1. What 25A delivered (audited)

| Area | State | Verified |
|---|---|---|
| Architecture | `docs/cocos/ARCHITECTURE.md`; thin relay (Layer 2/3), facade seam `window.MusterBoxWeb` | ✓ |
| Project structure | `adapters/cocos/` library (`src/` ×9), Node suite (`tests/` ×8), demo project with sync-copied library, build template | ✓ |
| Runtime bridge | `src/bridge.ts` — discovery + JSON marshaling; no networking/storage | ✓ |
| TypeScript API | mirrors `@musterbox/sdk-js` surface (lifecycle, auth, events, diagnostics, shutdown) | ✓ |
| WASM integration | via `@musterbox/sdk-js` + `@musterbox/sdk-wasm` import map; facade `create` → `createMusterBox` | ✓ |
| Configuration | `src/config.ts` (collect + forward; SDK validates) | ✓ |
| Documentation | `docs/cocos/` INSTALL/QUICKSTART/API_REFERENCE/LIFECYCLE/BEST_PRACTICES/ARCHITECTURE | ✓ |
| Build pipeline | `tsc` dist build, `run-tests.sh`, `sync-demo-lib.sh`, `check-sdk-boundaries.sh` §3b | ✓ |

Baseline gate: `bash adapters/cocos/scripts/run-tests.sh` → **PASSED**
(40 tests). `scripts/check-sdk-boundaries.sh` → **PASSED** (0 errors).

## 2. ADR compliance (verified against the current decision records)

| ADR | Subject | 25B note |
|---|---|---|
| ADR-081 | SDK architecture boundaries (Layer 1 owns auth/transport/session) | Adapter holds only `ready`/`started` flags; **compliant** |
| ADR-082 | Production authentication (SDK is the sole auth client) | Adapter relays `authenticate/refresh/logout`; never sees tokens — **compliant** |
| ADR-083 | SDK boundary enforcement | `check-sdk-boundaries.sh` §3b + `tests/boundary.test.ts` — **compliant** |
| ADR-084 | Release packaging & distribution | `dist/` conventions + package manifest — extend for the Cocos package (P13) |
| ADR-086 | Certified JS/TS SDK + web adapters (frozen 13-function wasm surface) | The brief labels this "Cocos adapter boundary"; the *Cocos-specific* boundary ADR is **ADR-090**. Both apply — **compliant** |
| ADR-090 | Cocos Creator adapter thin boundary | 25A filing; this prompt's contract — **compliant** |
| ADR-089 | Native C ABI 1.2.0 relays (refresh/session-status/purchases) | Native-only surface; the **web runtime does not expose it** (see F2) |

## 3. Findings (drive 25B)

### F1 — Lifecycle surface is complete and parity-clean

`initialize → start → authenticate → refresh → logout → submitEvent → tick →
pollEvents → getStatus → getDiagnostics → flush → shutdown` matches
`@musterbox/sdk-js` one-for-one (verified against `packages/sdk-js/index.d.ts`).
Lifecycle parity with Rust SDK / Unity / Godot / Unreal holds through the shared
certified runtime. **No adapter changes needed for Phase 2.**

### F2 — The web runtime has NO purchase or transport surface

The frozen wasm surface (`crates/musterbox-wasm/src/api.rs`, ADR-086) is 13
functions: no `purchase_*`, no WS/session-status queries. Purchases
(purchase_request/verify/report) and `get_session_status` exist only on the
native C ABI 1.2.0 (ADR-089). Because the adapter is a zero-logic relay
(ADR-081/090), it **cannot** fabricate a purchase API. 25B therefore:
- types the purchase/transport categories as **forward-compatible** typed
  interfaces, clearly documented as "reserved — emitted when the certified
  runtime grows the surface";
- ships `cocos-purchases` as a sample that drives purchase-relevant gameplay
  events through the certified `submitEvent` pipeline (the only certified web
  path), with the native-only boundary documented.

### F3 — Runtime event stream is small and string-tagged

`SdkEvent { deliveryClass, emittedAtMs, event }` where `event` is a string tag
or, for command echoes, parsed JSON (`event_to_json`,
`crates/musterbox-wasm/src/runtime.rs`). Emitted tags today:

| Tag | Class | Category |
|---|---|---|
| `sdk-starting`, `sdk-started`, `configuration-accepted` | operational | Lifecycle |
| `sdk-stopping`, `sdk-stopped` | critical | Lifecycle |
| `session-opened`, `session-refreshed`, `session-closed`, `session-logout-failed` | critical | Session |
| `event-queued` | critical | Gameplay |
| `command-processed:<json>` | operational | Gameplay |
| `timer-executed:<tag>` | diagnostic | Diagnostic |

No `session-expired` event is emitted by the runtime today (refresh expiry
returns `RefreshFailed`); ADR-082 documents expiry as SDK-owned. Phase 4 adds
**strongly typed** payloads/tag helpers over this stream (types only — no
classification logic in the adapter).

### F4 — Error mapping is complete but untested against every code

`errors.ts` re-throws the runtime's `{ code, message }` (all 14 `WasmErrorCode`
values from `crates/musterbox-wasm/src/error.rs`) as `MusterBoxError`. Phase 10
adds an exhaustive mapping test (one case per code) and a `isMusterBoxError`
type guard.

### F5 — No real-browser verification of the adapter yet

25A's executable browser gate was deferred (no Creator install). Playwright
+ headless Chromium **are available** in this environment, and the adapter is
engine-agnostic except `cc`, so Phase 5/12 adds a **real-browser integration
test** that runs the certified wasm + adapter lifecycle in Chromium (and
cross-browser where runnable) without needing the Cocos editor.

### F6 — Packaging/distribution not yet extended for the adapter

`dist/` has `javascript/`, `native/`, `unity/`, `godot/`, `unreal/` and a
`compatibility-manifest.json`; there is no `dist/cocos/` artifact and the
manifest lists Cocos as `@musterbox/sdk-js`. Phase 13 packages
`@musterbox/cocos` (tarball + d.ts + source maps), extends the compatibility
manifest, and pins SHA-256 hashes in `dist/checksums/SHA256SUMS`.

## 4. Phase plan mapping

| 25B phase | Work | Primary artifacts |
|---|---|---|
| 2 Lifecycle | verify parity; no code change (F1) | report |
| 3 Auth | restore-session pattern + typed session status projection + auth event types | `src/types.ts`, `events`, docs |
| 4 Events | typed tags/payloads + pure narrowers + category docs | `src/events.ts`, `EVENTS.md` |
| 5 Browser | Chromium integration test over real wasm | `tests/` + browser script |
| 6 TS API | surface parity audit vs sdk-js d.ts | API_REFERENCE.md |
| 7 Cocos | component/scene/build validation (docs; editor gate deferred) | docs |
| 8 Diagnostics | `getSessionStatus` projection, env integrity, cc-log wiring | `src/`, docs |
| 9 Perf | dispatcher allocation audit + micro-opts | `src/events.ts` |
| 10 Errors | exhaustive code mapping tests + `isMusterBoxError` guard | `tests/` |
| 11 Samples | `cocos-basic` (exists), `cocos-auth`, `cocos-events`, `cocos-purchases` | `examples/cocos-*/` |
| 12 Testing | unit/browser/integration/lifecycle/auth/events/perf suites | `tests/` |
| 13 Packaging | `dist/cocos/` tarball, d.ts, source maps, manifest, hashes | `dist/` |
| 14 Docs | AUTHENTICATION, EVENTS, CONFIGURATION, DEPLOYMENT, API_REFERENCE, TROUBLESHOOTING | `docs/cocos/` |
| 15 Certification | full gate suite → PASS verdict | `reports/PROMPT_25B_COCOS_PRODUCTION_REPORT.md` |

## 5. Verification summary

- Baseline green (40 unit tests, boundary scan 0 errors).
- Certified wasm artifacts present and verified
  (`scripts/check-wasm-artifacts.sh` → OK, frozen 13-function surface).
- Playwright + headless Chromium available → real-browser gate is runnable in
  this environment (unlike the Cocos-editor gate, which stays a documented
  limitation).
- No code changes are required for lifecycle parity (F1); the production work
  concentrates on typed events (F3), error/robustness tests (F4), real-browser
  verification (F5), samples, packaging (F6), docs, and certification.
