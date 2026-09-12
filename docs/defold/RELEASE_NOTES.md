# MusterBox Defold — Release Notes

## Unreleased — Advanced runtime features (27D)

Adapter-owned engine services on top of the certified runtime. Every feature is
**opt-in**; with all features off the certified lossless FIFO drain path is
unchanged (guarded by `tests/perf_regression.lua`).

### Added

- **Application lifecycle observability.** `on_app_event(cb)` / `off_app_event`
  observe `suspended` / `resumed` / `focus-lost` / `focus-gained` transitions.
  The native extension's `OnEvent` hook now emits distinct `suspended`/`resumed`
  notifications; HTML5 games forward focus via `_on_focus_lost` /
  `_on_focus_gained` (pause + dispatch / resume + drain-once).
- **`reset()`.** Clean collection-reload / runtime-restart path: tears down an
  existing runtime (existing ABI calls only), clears event + app-event
  registries, scheduler state, deferred work and counters; `on_error` handlers
  are kept as configuration.
- **Deferred scheduling.** `defer(cb, delay_ms)` main-thread, budget-shared
  callbacks with `cancel_deferred(handle)` and `get_pending_deferred()`.
- **Event shaping.** `set_priority_tags({...})` dispatches priority types first
  per batch (deterministic order preserved); `set_event_coalescing(true, n)`
  caps per-type per-batch dispatch keeping the last `n` (opt-in; default keeps
  the lossless guarantee).
- **Power-aware polling.** `set_adaptive_polling(true, budget_ms)` backs the
  poll interval off when the measured drain cost exceeds the frame budget;
  `set_idle_backoff(true, max_idle_ms)` raises the effective interval after
  consecutive empty polls. Exposed via `get_scheduler_stats()`
  (`effective_interval_ms`, `drain_cost_ms`, `idle_empty_polls`).
- **Diagnostics.** `adapter_version()` (SemVer) and `get_snapshot()` — a
  read-only, redacted adapter telemetry table safe for support logs;
  `set_callback_timing(true)` accumulates per-callback `os.clock` cost.
- **Samples.** `examples/defold-{lifecycle,deferred,battery,diagnostics}/`.
- **Docs.** `API_REFERENCE.md` and `KNOWN_LIMITATIONS.md` updated;
  `PLATFORM_MATRIX.md` added. See
  `reports/PROMPT_27D_ADVANCED_RUNTIME_CERTIFICATION_REPORT.md` and ADR-096.

## 1.0.0 (2026-08-05) — Production readiness & release certification (27C)

Certified config shape, native hook wiring, honest HTML5 contract, and
reproducible packaging — closes the 27C audit.

### Fixed (27C)

- **Certified config shape (C1).** `create` now accepts only the certified
  `{ schema_version = 1, game = { game_id = "..." } }` shape and rejects the
  legacy top-level `game_id` layout with an actionable error. Docs, samples,
  and tests updated to the certified shape.
- **Native lifecycle hooks wired (F1).** The module now assigns
  `_G.musterbox = M` at require time, so `lua_getglobal("musterbox")` in
  `src/musterbox_defold.cpp` (per-frame drain + app-focus scheduler hook)
  actually resolves when hosts use `local musterbox = require("musterbox")`.
- **HTML5 contract honesty (F2–F5).** `get_session_status` projects the flat
  shape from runtime status (`has_valid_token` is native-only); `refresh_session`
  is async (`refreshed` event) and `refresh_session_or_throw` never raises on
  web; `submit_event` returns `{ accepted = true }` on web (no event id);
  `abi_version()`/`protocol_version()` return `nil`/`""` on web and
  `sdk_version()` reads the runtime `version`.
- **Purchase docs corrected (C2).** `docs/defold/PURCHASES.md` now documents
  the certified `{ item_id, amount, purchase_id }` / `{ session_id,
  session_token, pin, amount, destination_address, idempotency_key }` /
  `{ event_type, details }` contract (pre-27A op shapes removed).
- **Error observability.** `on_error(handler)` / `off_error` /
  `get_error_count()` for throwing callbacks and failed web async ops;
  `_log(severity, msg)` uses Defold's `log` module when available.
- **App focus on HTML5 (C4).** Docs/sample switched from the nonexistent
  `sys.set_listener` to `window.set_listener(WINDOW_EVENT_FOCUS_LOST/GAINED)`.
- **TROUBLESHOOTING.md** added; harness grew to **49 native + 20 HTML5 tests**
  (exit 0), including DX validation, global-wiring, error observability, and
  stress suites (1000 create/start/shutdown/destroy cycles, 10k-event burst,
  malformed-config/payload fuzz).
- **Reproducible packaging (P5/P8).** `package-defold.sh` / `package-docs.sh`
  now pin zip/tar mtimes, feed `zip` a sorted file list with `-X` (APFS readdir
  order varies), and emit gzip with `-n` — rebuilds are byte-identical (two-run
  `cmp` verified). `compatibility-manifest.json` `min_version` corrected to
  `1.6.5`; `dist/defold/` is now packaged, verified, signed, and attached by
  the release workflow (was missing entirely), with a CI reproducibility gate.
- **SBOM count reconciled (F3).** `dist/manifests/sbom.spdx.json` currently
  lists **338 packages** (grew past the 27A changelog's 335/336 as later engine
  adapters added SBOM entries); CHANGELOG 27C entry records the current count.

### Certification

- 27C gates: 49/49 native + 20/20 HTML5 Lua tests, perf harness, boundary scan,
  ABI symbols, secrets, reproducible-package rebuild (deterministic hashes),
  checksum generation. Full details in
  `reports/PROMPT_27C_DISCOVERY.md` and
  `reports/PROMPT_27C_PRODUCTION_CERTIFICATION_REPORT.md`.

## 1.0.0 (2026-08-04) — Defold production runtime

Certified Defold adapter (ADR-094/095), SDK 1.0.0, C ABI 1.2.0.

### New (27B runtime)

- **Lifecycle state machine** (`lua/musterbox.lua`): `none → created →
  started → stopped → destroyed`, observable via `get_lifecycle()`, with exact
  rejection errors for duplicate/double/invalid transitions.
- **Lossless event scheduler**: `set_poll_interval_ms`, `set_max_events_per_frame`
  (default 64), `set_scheduler_paused` (native app-focus hook on
  DEACTIVATEAPP/ICONIFYAPP and ACTIVATEAPP/DEICONIFYAPP), and
  `get_scheduler_stats()`. Never blocks or drops; monotonic-clock throttling.
- **Deterministic dispatch**: registration-order per-tag callbacks, deduped,
  snapshotted for safe mid-list `off`, throwing callbacks isolated.
- **Corrected native OnEvent** (2-arg `dmExtension::OnEvent` signature — old
  1-arg form was called with two arguments by the engine, UB). `DrainEvents`
  now takes a monotonic `now_ms`; `SetSchedulerPaused` exposed for the hook.
- **HTML5**: full-outbox drain per call; `poll_and_dispatch` combines queue +
  outbox; `check_environment_integrity` native-only (facade has no
  `checkEnvironmentIntegrity`); purchases/tick/integrity return exact
  "not available on the HTML5 runtime" errors.
- **Complete `*_or_throw` surface** (14 variants) and expanded harness:
  49 native + 20 HTML5 tests (exit 0), perf harness (`tests/perf.lua`).
- **Samples**: `examples/defold-runtime/` (scheduler + app-lifecycle wiring),
  `examples/defold-gameplay/` (matchmaking/tournament/achievements as
  game-side `submit_event` kinds — out-of-scope G15, ADR-094).
- **Docs**: `DEPLOYMENT.md` + `BEST_PRACTICES.md`; `API_REFERENCE.md`,
  `ARCHITECTURE.md`, `EVENTS.md`, `KNOWN_LIMITATIONS.md` updated; ADR-095.

### New (27A foundation)

- **Native-extension relay** (`src/musterbox_defold.cpp`): registers a
  `musterbox_native` Lua module — one function per C ABI call (23-symbol ABI
  1.2.0) — with `dmExtension` lifecycle hooks (App/Init/Update/OnEvent/
  Finalize) and a per-frame event drain into Lua.
- **Idiomatic Lua API** (`lua/musterbox.lua`): `create/start/shutdown/destroy`,
  `authenticate/logout/refresh_session/get_session_status`, `submit_event`,
  `on/off`, `poll_and_dispatch`, `purchase_request/verify/report`,
  `get_status/get_diagnostics/check_environment_integrity/tick`, version
  getters, and `*_or_throw` variants.
- **HTML5 backend**: auto-selected when the `html5` module is present; routes
  through `js/musterbox_web.js` onto the certified `window.MusterBoxWeb` facade
  (ADR-085/086). Async outbox for create/authenticate/refresh/logout resolves
  into the same event registry.
- **Packaging** (`scripts/package-defold.sh`): stages the extension with
  prebuilt C ABI libraries under Defold's `lib/<arc-platform>/` layout (7
  platforms), verifies real binaries, and generates the Windows import library
  from the DLL export table.
- **Lua test harness** (`tests/`): runnable under LuaJIT 2.1 (Lua 5.1) without
  the Defold toolchain.
- **Samples**: `examples/defold-{basic,auth,events,purchases}/`.

### Platform support

| Platform | Native lib | HTML5 |
|---|---|---|
| Windows x64 / macOS (x64, arm64) / Linux x64 | C ABI relay | — |
| Android arm64 / iOS / iOS simulator | C ABI relay | — |
| HTML5 (wasm) | — | JS facade via `html5.run` |

### Known limitations

- Purchases and `check_environment_integrity` are native-only on HTML5
  (ADR-089 posture).
- No matchmaking/tournament/presence/wallet/notification APIs — the SDK surface
  is the 23-symbol C ABI; such concepts are game-side `submit_event` kinds
  (out-of-scope G15).
- The C++ bridge is Defold-SDK-gated; validation is structural/contract-level
  plus the Lua harness (no Defold build server in this environment).
- `musterbox_poll_event` (singular ABI convenience) is not relayed; the adapter
  uses the batch `poll_events` surface.

### Certification

- Boundaries: no endpoint literals, networking, business logic, or secrets in
  the adapter (ADR-094).
- Full details in `reports/PROMPT_27A_DEFOLD_FOUNDATION_REPORT.md` and
  `reports/PROMPT_27B_RUNTIME_CERTIFICATION_REPORT.md`.

## Previous

The 1.0 line prior to this release covered the Unity, Unreal, Bevy, Cocos, and
Godot adapters (see their `RELEASE_NOTES.md`). The core SDK release notes live
in `CHANGELOG.md`.
