# MusterBox Cocos — Troubleshooting

## Facade missing at runtime

| Symptom | Cause / fix |
|---|---|
| `MusterBoxWeb is missing — use the MusterBox build-template` | Built without the custom template. Confirm the MusterBox build template is selected and `rg 'MusterBoxWeb' build/web-desktop/index.html` matches. |
| `NOT_AVAILABLE` during discovery | The template's module script did not run — Wasm/CORS failure in the dev server, or the certified SDK files aren't served at the import-map URLs. Check the network tab for the `sdk-js` / `sdk-wasm` fetches. |
| Facade loads in dev but not in the deployed build | The import map points at paths that don't exist on your host. Serve `packages/sdk-js/` + `packages/sdk-wasm/` next to the build or fix the import map (see `DEPLOYMENT.md`). |

## Lifecycle errors

| Symptom | Cause / fix |
|---|---|
| `NOT_INITIALIZED` on `start()` / `submitEvent()` / `getStatus()` | `await initialize()` first. The adapter guards the lifecycle (see `LIFECYCLE.md`). |
| `NOT_STARTED` on `tick()` | Call `start()` before `tick()` (manual mode only). |
| Second `initialize()` returns the same status | Expected — `initialize` is idempotent while alive. |

## Auth failures

| Symptom | Cause / fix |
|---|---|
| `authenticate` rejects offline | Expected. The runtime is network-backed; offline it rejects with the runtime's typed code (`backend-rejected` / `refresh-failed`). See `AUTHENTICATION.md`. |
| `refresh-failed` on relaunch | The stored refresh token expired. Fall back to `authenticate(...)` (restore-session pattern). |
| `session-logout-failed` event | Server-side revocation failed; retry `logout()`. |

## Event stream

| Symptom | Cause / fix |
|---|---|
| Manual `pollEvents()` returns `[]` right after `submitEvent()` | Expected — `update()` drains the outbox every frame, so the events were already forwarded to your `on(...)` listeners. Subscribe with `on()` instead. |
| No `session-expired` event | Not emitted today — expiry surfaces as `refresh-failed` (SDK-owned, ADR-082). |
| "Unknown tag" in your switch | A newer runtime emitted a tag this release doesn't know. Handle it defensively (`isKnownTag`), it's still forwarded. |

## Event payloads / errors

| Symptom | Cause / fix |
|---|---|
| `event.event` is a JSON string | That's a `command-processed` echo; use `commandPayload(event)` to decode the envelope. |
| Unmapped throw becomes `code: 'internal'` | A non-shape failure was wrapped as `INTERNAL`. Check the console for the original message. |
| `invalid-config` at `initialize` | The runtime rejected the config. Remove unsupported keys (see `CONFIGURATION.md`). |

## Still stuck?

- Run `bash adapters/cocos/scripts/run-tests.sh` to confirm the adapter itself
  is green.
- Run `bash scripts/check-sdk-boundaries.sh` — it must end `PASSED` (0 errors).
- Read the docs in order: `INSTALL.md` → `QUICKSTART.md` → `LIFECYCLE.md` →
  `AUTHENTICATION.md` → `EVENTS.md`.
