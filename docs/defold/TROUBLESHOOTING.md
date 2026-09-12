# MusterBox Defold — Troubleshooting

Common failures when integrating the certified adapter, with causes and fixes.
Cross-referenced from `INSTALL.md`; run the validation gates in
`DEPLOYMENT.md` before reporting issues.

## Config

| Symptom | Cause / fix |
|---|---|
| `create` fails: `config.schema_version is required (must be 1)` or `config.game is required` | The config must use the certified shape `{ schema_version = 1, game = { game_id = "..." } }` — see `CONFIGURATION.md`. |
| `create` fails: `top-level 'game_id' is not accepted` | Legacy layout `{ game_id = "..." }`. Move it into `game.game_id` and add `schema_version = 1`. |
| `create` fails: `config.game.game_id is required and must be a non-empty string` | `game.game_id` must be a non-empty string (pattern `^[a-zA-Z0-9_-]+$`, ≤ 128 chars). |
| `create` fails with an SDK validation error | The root config object rejects unknown top-level fields (`additionalProperties: false`); keep tuning fields under their documented section. |
| `create` fails: `config JSON is not a valid object` | The JSON string did not decode to an object (typo, trailing garbage, wrong quoting). |

## Lifecycle

| Symptom | Cause / fix |
|---|---|
| `start` fails: `runtime not created (call musterbox.create first)` | Call `create` before any operational call. On HTML5 a failed async `create` reverts the lifecycle to `none` — check the outbox for the `create` error. |
| `create` fails: `already created (state ...)` | Only one `create` per runtime. Treat the rejection as a bug in your flow, not a fallback path. |
| `destroy`/`shutdown` rejected: `already destroyed` / `already stopped` | Teardown is not idempotent by default; guard behind `get_lifecycle()`. |
| `sdk-started` never fires on native | The event is drained by the extension `Update` hook. If you never see it, confirm `ext.manifest` name matches `DM_DECLARE_EXTENSION` and that `require("musterbox")` succeeded (see `INSTALL.md` §6). |

## Native hook wiring (F1)

| Symptom | Cause / fix |
|---|---|
| Events only drain when you call `poll_and_dispatch()` manually on native | The extension `Update` hook resolves the module via `lua_getglobal(L, "musterbox")`. The module assigns `_G.musterbox` at require time — if you replaced or shadowed that global after `require`, the hook cannot resolve it. Keep the `local musterbox = require("musterbox")` binding; do not overwrite `_G.musterbox`. |

## HTML5

| Symptom | Cause / fix |
|---|---|
| No events dispatched | `update()` must call `musterbox.poll_and_dispatch()` (no native `Update` hook on web). It drains both the event queue and the web async outbox. |
| `authenticate` returns `nil` with no error | Expected — HTML5 auth is async. Resolve via `on("authenticated")` / `on("auth-failed")`; do not use `authenticate_or_throw` for result capture on web. |
| `refresh_session` returns `nil` with no error | Expected — HTML5 refresh is async; resolve via `on("refreshed")`. |
| `submit_event` returns a table `{ accepted = true }`, not an id | Expected — the certified web runtime assigns no event id. Treat `accepted == true` as success. |
| `get_session_status()` has no `has_valid_token` | Expected — that field is native-only; the web projection omits it. |
| `abi_version()` is `nil`, `protocol_version()` is `""` | Expected — no C ABI boundary on HTML5; `sdk_version()` reports the runtime `version`. |
| App focus does not pause draining | Hook `window.set_listener(WINDOW_EVENT_FOCUS_LOST/WINDOW_EVENT_FOCUS_GAINED)` and call `musterbox._set_scheduler_paused(bool)` (`sys.set_listener` does not exist). |
| Purchases return "not available on the HTML5 runtime" | Expected (ADR-089); ship purchase builds as native binaries. |
| `check_environment_integrity` returns "not available on the HTML5 runtime" | Expected — the certified facade has no `checkEnvironmentIntegrity`. |

## Events & scheduler

| Symptom | Cause / fix |
|---|---|
| A callback's `error(...)` propagates into your frame | Callbacks are isolated and counted in `get_scheduler_stats().callback_errors` and reported to `on_error` handlers — they never propagate. If one seems to, check you registered the callback through `musterbox.on`, not a raw table. |
| Events arrive late / in bursts | Tune `set_max_events_per_frame(n)` and `set_poll_interval_ms(n)`; the queue is lossless, so a low budget only delays dispatch. |
| `get_scheduler_stats().poll_failures` grows | Poll failures are swallowed (the SDK retries internally); on web this also counts a missing facade. Confirm the facade is installed for HTML5. |

## Build & install

| Symptom | Cause / fix |
|---|---|
| `module 'musterbox_native' not found` | Extension did not register the C module — check `ext.manifest` name and rebuild. |
| Link errors referencing `musterbox_*` on Windows | `musterbox_ffi.lib` missing from `lib/x86_64-win32/` (generate with `llvm-dlltool` as in `package-defold.sh`). |
| `require("musterbox")` fails | `lua/musterbox.lua` not copied into the project (`main/`). |
| Package hashes differ between rebuilds | Packaging pins zip/tar mtimes and uses `gzip -n`; if your local copy diverges, compare against `dist/checksums/SHA256SUMS` from the release. |

## Reporting

If none of the above applies, run the full validation gate list in
`DEPLOYMENT.md` §4 and report with the harness output and the exact error
string. Known platform/feature gaps are listed in `KNOWN_LIMITATIONS.md`.
