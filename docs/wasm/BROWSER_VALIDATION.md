# Browser Validation

How the certified WASM runtime is validated inside real browsers, what is
guaranteed to work, and how to reproduce the validation locally.

This page is part of the 1.0 certification contract (ADR-085 gate 1: docs must
match the implementation). Every behaviour described below is exercised by the
automated suites referenced at the bottom.

## 1. Engines

The SDK ships as `@musterbox/sdk-js` (camelCase facade) + `@musterbox/sdk-wasm`
(compiled WASM runtime + browser glue) and is validated in three browser
engines:

| Engine | Version | How it is exercised |
|---|---|---|
| Chromium | headless-shell 1234 (Chromium 151) | full integration suite + 6-target smoke suite |
| Firefox | Playwright-bundled | full integration suite |
| WebKit | 26.5 (Playwright) | full integration suite |

The integration suite also covers the engine adapters in a browser:
plain JS, TypeScript, React, Vue, Godot HTML5, and Cocos Creator 3.8 web
builds (`scripts/browser-smoke.mjs --all`), plus the Unity WebGL adapter by
code review (no Unity editor in the certification environment).

## 2. What is validated

The full integration suite (`scripts/browser-integration.mjs`) drives the
runtime through every public interface against a mock MusterBox auth backend
implementing the wire contract in `crates/musterbox-session/src/contract.rs`:

- `POST /user/login` → `{ accessToken, refreshToken, expiresIn, user, requiresOTP }`
- `POST /auth/validate` (refresh-token rotation, header `x-refresh-token`)
- `POST /user/s/logout` → `204`

Scenario coverage (9 scenarios × 3 engines = 27 runs, all green):

| Scenario | Proves |
|---|---|
| `lifecycle` | invalid config rejected; init → start → submitEvent → tick → pollEvents → diagnostics → shutdown; singleton release after shutdown; a **failed init releases the singleton** so a new runtime can be created |
| `auth-success` | `authenticate()` against the real wire contract |
| `auth-failure` | wrong password → typed `MusterBoxError`, runtime stays unauthenticated |
| `refresh` | token rotation via `/auth/validate` |
| `logout` | server revocation + local credential clear; `refresh()` afterwards fails with a typed error |
| `persist` | `credentialStore: 'localStorage'` persists the session |
| `persist-restored` | a fresh page reload restores the session **without re-authentication** (`getStatus().authenticated === true`) |
| `offline` | backend unreachable → typed failure, clean state |
| `recover` | operations succeed again once the backend returns |

## 3. Guaranteed behaviour (as validated)

- Exactly one live `MusterBox` per page; a second live instance throws
  `ALREADY_INITIALIZED`; `shutdown()` releases the singleton.
- `createMusterBox(config)` with invalid config throws `INVALID_CONFIG` and
  does **not** poison the page (the singleton is released).
- `submitEvent(kind, payload)` is synchronous; `start()` is required before
  `tick()` and before events are processed.
- `authenticate/refresh/logout` are async and reach the backend at
  `authBaseUrl` (default derived from `environment`).
- `getAccessToken()` (`get_access_token` wasm export) returns the
  authenticated session's short-lived bearer token; it throws a
  `session-not-authenticated` `MusterBoxError` when no session exists, and is
  the single sanctioned way to obtain the identity token for authenticating
  against platform endpoints such as the Game SDK Match surfaces.
- `getStatus().authenticated` reflects a live stored session, including one
  restored from `localStorage` on a fresh page load.
- Persisted credentials live under the single versioned key
  `musterbox.credentials.v1`; a schema change invalidates old entries rather
  than corrupting them.
- `getDiagnostics().sdk_version === '1.0.0'` and
  `getDiagnostics().platform.runtime === 'browser'`.

## 3a. Godot HTML5 adapter — web-path correctness (23C)

The Godot HTML5 target drives the same certified runtime through a custom web
shell (`adapters/godot/html5/demo/export/web_custom.html`) exposing a
`window.MusterBoxWeb` facade consumed by the GDScript adapter. During 23C
certification the target's `document.title === 'PASS'` was found to be a false
positive: `available()` reported false, so the adapter's lifecycle checks never
ran. Root cause and fix:

| Cause | Fix |
|---|---|
| `JavaScriptBridge.eval()` converts JS booleans to an untyped Variant (not GDScript `bool`); `v == true` in a typed function failed to compile and the adapter script failed to load | `available()` now eval's `String(...)` and compares stringly (`"true"`); strings convert reliably across the bridge |
| `eval()` returns `null` for JS objects, so sync facade calls (`start`, `tick`, ...) came back null | facade returns JSON strings for sync calls; adapter JSON-parses them |
| GDScript `%` format precedence — async slot template's `%` bound only to the last concatenated string, so the JS slot was never created | build the template into one expression before `%` |
| `create()` called `JSON.parse` on an already-materialized object | facade accepts both string and object config |
| `auth-offline-rejected` asserted `.has("error")` but the real SDK rejection returns `{code, message}` (stub returns `error`) | accept either key |

Result: the web export runs the **real** SDK and passes all 11 lifecycle checks
(PASS adapter-available … PASS shutdown, `title=PASS` + non-empty `#result`).
Native headless (`godot --headless --path adapters/godot/html5/demo`) still
passes 10/10 via the stub. The smoke gate now requires `title=PASS` **and**
non-empty `#result` for this target.

## 4. Reproducing locally

```sh
npx playwright install chromium firefox webkit   # once

# Full integration suite (27/27 across three engines)
node scripts/browser-integration.mjs

# Single engine
node scripts/browser-integration.mjs --browser chromium

# Six engine-adapter smoke targets (Chromium)
node scripts/browser-smoke.mjs --all
```

## 5. Known constraints (disclosed)

- Network-facing auth scenarios use the in-repo mock backend; live-environment
  certification is out of scope for the browser suite.
- Scenarios run sequentially per engine for deterministic output.
- Unity WebGL is validated by code review + jslib contract check, not by an
  actual WebGL build (no Unity editor in this environment).
- The 6-target engine smoke suite runs in Chromium; Firefox/WebKit coverage of
  the SDK surface comes from the 27-run integration suite.
- Godot HTML5 correctness is enforced by the smoke gate (`title=PASS` **and**
  non-empty `#result`), not an ad-hoc title check.
- Full evidence: `reports/PROMPT_23C_BROWSER_INTEGRATION_TESTS.md` and
  `reports/PROMPT_23C_ENGINE_CERTIFICATION.md`.
- Governance: the JSON-string bridge contract, cross-browser posture, and CI
  gate are recorded in ADR-087; the 5 buildable smoke targets run on every CI
  push/PR to `main` (`.github/workflows/ci.yml` → `browser-smoke`).
