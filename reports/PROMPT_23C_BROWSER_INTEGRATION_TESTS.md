# PROMPT 23C — Browser Integration Test Suite Report

**Repo:** `/Users/mac/App_Projects/musterbox-sdk`
**Verdict:** **PASS** — the certified WASM runtime is exercised end-to-end in a
real browser (Chromium, Firefox, WebKit) through every public `@musterbox/sdk-js`
interface against a mock MusterBox auth backend. **27/27 scenario-runs pass.**
One SDK defect surfaced and was fixed (failed init leaking the page-level
singleton); one harness defect (Playwright per-page contexts) was fixed.

## 1. What was built

| Deliverable | Path |
|---|---|
| Scenario page | `examples/browser-integration/index.html` + `app.js` |
| Multi-browser harness + mock auth backend | `scripts/browser-integration.mjs` |

The mock backend implements the auth wire contract from
`crates/musterbox-session/src/contract.rs` (`POST /api/v1/user/login`,
`POST /api/v1/auth/validate` with `x-refresh-token`, `POST /api/v1/user/s/logout`)
with CORS, an offline toggle, and per-token refresh-token rotation.

## 2. Coverage

Nine ordered scenarios, each asserting its own PASS/FAIL lines and setting
`document.title` (the harness keys off the title):

| # | Scenario | Public surface exercised | Failure path covered |
|---|---|---|---|
| 1 | `lifecycle` | `createMusterBox`, invalid config, `init`, `start`, `submitEvent`, `tick`, `pollEvents`, `getDiagnostics`, `shutdown`, singleton release | invalid config rejected with typed `MusterBoxError` |
| 2 | `auth-success` | `authenticate`, start, `submitEvent`, `tick`, `pollEvents` | — |
| 3 | `auth-failure` | `authenticate` | wrong password → `MusterBoxError`, stays unauthenticated |
| 4 | `refresh` | `authenticate`, `refresh` | — |
| 5 | `logout` | `authenticate`, `logout` | `refresh` after logout → `MusterBoxError` |
| 6 | `persist` | `authenticate` + `credentialStore:'localStorage'` | — |
| 7 | `persist-restored` | fresh page reload, `getStatus` | verifies restored session **without re-auth** |
| 8 | `offline` | `authenticate` with backend down | typed failure, clean state |
| 9 | `recover` | `authenticate` after backend restored | — |

## 3. Result matrix

| Scenario | Chromium | Firefox | WebKit |
|---|---|---|---|
| lifecycle | PASS | PASS | PASS |
| auth-success | PASS | PASS | PASS |
| auth-failure | PASS | PASS | PASS |
| refresh | PASS | PASS | PASS |
| logout | PASS | PASS | PASS |
| persist | PASS | PASS | PASS |
| persist-restored | PASS | PASS | PASS |
| offline | PASS | PASS | PASS |
| recover | PASS | PASS | PASS |

**Total: 27/27 PASS** (exit 0).

## 4. Defects found and fixed

1. **`@musterbox/sdk-js` singleton leak on failed init** — `createMusterBox({})`
   (or any config rejected by the runtime) threw, but the constructor had
   already claimed the page-level singleton (`MusterBox.#live`), so the caller
   could never construct another runtime. Fixed in `packages/sdk-js/src/index.js`
   (`init()` clears `#live` on failure; the Rust runtime validates config before
   claiming its thread-local slot, so no Rust change was needed). Added a
   regression test — the JS suite is now **17/17 pass**.
2. **Playwright context isolation in the harness** — `browser.newPage()`
   creates a fresh context per call, so `localStorage` was not shared between
   `persist` and `persist-restored`. The harness now creates one context per
   browser and reuses it across scenarios.

## 5. How to reproduce

```
node scripts/browser-integration.mjs                      # all installed browsers
node scripts/browser-integration.mjs --browser chromium   # single engine
```

Requires `npx playwright install chromium firefox webkit` (all three are
installed in this environment).

## 6. Residuals (disclosed, non-blocking)

- Auth network coverage uses the in-repo mock backend; live-environment
  certification remains out of scope for the browser suite.
- Scenarios run sequentially per browser (deterministic, ~50s per browser).
