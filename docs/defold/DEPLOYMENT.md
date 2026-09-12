# MusterBox Defold — Deployment Guide

How to take the certified adapter into production. The adapter is a thin relay
(ADR-094); deployment is about wiring the certified SDK in, tuning the
adapter-owned scheduler, and validating the build.

## 1. Build artifacts

| Target | Artifact | Notes |
|---|---|---|
| Desktop / mobile (wasm-free) | `adapters/defold/` native extension (`musterbox`), 23-symbol C ABI | Compiled by the Defold build server / local SDK toolchain |
| HTML5 | `js/musterbox_web.js` + certified `window.MusterBoxWeb` facade in `index.html` | No wasm32 C ABI library; Lua routes via `html5.run` (ADR-085/086) |
| Dist | `dist/defold/musterbox-defold-1.0.0.zip` | Packaged via `scripts/package-defold.sh 1.0.0`; checksums in `dist/checksums/SHA256SUMS` |

## 2. Requirements

- **Defold toolchain.** `src/musterbox_defold.cpp` compiles only under the
  Defold SDK (`<dmsdk/sdk.h>`). This repo validates structurally + with the
  Lua harness; run one Defold build-server pass before release
  (`docs/defold/KNOWN_LIMITATIONS.md` item 1).
- **HTML5 facade.** The game's `index.html` must install the certified facade
  `window.MusterBoxWeb` (from `@musterbox/sdk-js` + `@musterbox/sdk-wasm`,
  ADR-085/086). The plugin has no fallback if it is absent.
- **Lua 5.1 / LuaJIT 2.1.** The module targets the Defold Lua runtime; it
  avoids 5.2+/5.4-only constructs.

## 3. Wiring checklist

1. Add `adapters/defold/` as a local extension (see `docs/defold/INSTALL.md`).
2. Copy `lua/musterbox.lua` into the project's Lua path.
3. HTML5 only: add the facade script tag to `index.html` and the
   `js/musterbox_web.js` plugin to the project.
4. `create` with the certified config (`schema_version = 1` and
   `game.game_id`, see `docs/defold/CONFIGURATION.md`).
5. Tune the scheduler for the title:
   - `set_poll_interval_ms(n)` — throttle polling when the event rate is low.
   - `set_max_events_per_frame(n)` — cap per-frame dispatch so the frame loop
     is never starved. Events are never dropped (lossless SDK queue).
6. Wire suspend/resume:
   - Native: automatic — the extension `OnEvent` hook pauses/resumes draining
     on DEACTIVATEAPP/ICONIFYAPP and ACTIVATEAPP/DEICONIFYAPP.
   - HTML5: hook `window.set_listener(WINDOW_EVENT_FOCUS_LOST/
     WINDOW_EVENT_FOCUS_GAINED)` and call
     `musterbox._set_scheduler_paused(true/false)` on focus change.
7. Register lifecycle/`authenticated`/`auth-failed` callbacks before starting
   the runtime.
8. Graceful shutdown: `shutdown(0)` then `destroy()` in the game-object
   `final()`.

## 4. Validation gates (run before every release)

Run from the repo root; all must pass:

| Gate | Command |
|---|---|
| Lua harness (native) | `luajit adapters/defold/tests/run_tests.lua` |
| Lua harness (HTML5) | `luajit adapters/defold/tests/run_tests.lua --web` |
| Perf harness | `luajit adapters/defold/tests/perf.lua` |
| Boundary scan | `scripts/check-sdk-boundaries.sh` |
| ABI symbols | `scripts/check-abi-symbols.sh` |
| Secrets | `scripts/check-secrets.sh` |
| Package | `scripts/package-defold.sh 1.0.0` |
| Checksums | `scripts/generate-checksums.sh` |

The `docs/defold/RELEASE_NOTES.md` documents the certified surface, packaging,
and known limitations for each release.

## 5. Runtime observability

- `get_scheduler_stats()` — polls, dispatched, poll_failures,
  callback_errors, last poll delta.
- `get_status()` / `get_diagnostics()` — SDK status and redacted diagnostics.
- `get_lifecycle()` — adapter state (`none/created/started/stopped/destroyed`).
- `on_error(handler)` / `get_error_count()` — global error handler for
  throwing callbacks and failed web async ops.

## 6. Rollout

1. Certify on a staged Defold build (see `reports/PROMPT_27A_DISCOVERY.md` for
   the structural gate chain).
2. Ship the zip from `dist/defold/` and the certified facade bundle for HTML5.
3. Verify checksums against `dist/checksums/SHA256SUMS`.
4. On the backend: confirm sessions, events, and purchases land with the
   expected game IDs.
