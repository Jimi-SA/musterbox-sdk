# MusterBox Defold — Platform Capability Matrix

Certification posture for the 27D advanced runtime features across the
supported Defold platforms. "Verified" means covered by the Lua-layer harness
(`adapters/defold/tests/`, native + HTML5 stubs) in this repository; native C
bridge changes are **contract-level verified** (no Defold toolchain on the
certification host — see `KNOWN_LIMITATIONS.md`), and HTML5 behavior is
**stub-verified** (no browser on the certification host).

| Feature | Native (desktop) | Native (mobile) | HTML5 |
|---|---|---|---|
| Lifecycle state machine | Verified | Verified | Verified |
| `on_app_event` / `off_app_event` | Verified | Verified | Verified |
| `suspended`/`resumed` notifications | Verified (OnEvent → `_notify_lifecycle`, contract-level) | Same as desktop | n/a (no OnEvent in web builds) |
| `focus-lost`/`focus-gained` notifications | Game-driven via `window.set_listener` | Same | Verified (`_on_focus_lost`/`_on_focus_gained`) |
| Scheduler pause/resume on suspend | Verified | Verified | Game-driven (focus helpers) |
| `reset()` (collection reload / runtime restart) | Verified | Verified | Verified |
| `defer` / `cancel_deferred` / `get_pending_deferred` | Verified | Verified | Verified |
| Priority tags (`set_priority_tags`) | Verified | Verified | Verified |
| Event coalescing (`set_event_coalescing`) | Verified | Verified | Verified |
| Callback timing (`set_callback_timing`) | Verified | Verified | Verified |
| `set_adaptive_polling` | Verified | Verified | Verified (os.clock cost model) |
| `set_idle_backoff` | Verified | Verified | Enabled, but no native Update-hook timestamp on web (os.clock timebase) |
| `get_scheduler_stats` (extended) | Verified | Verified | Verified |
| `get_snapshot` / `adapter_version` | Verified | Verified | Verified |
| Error observability (`on_error`, counters) | Verified | Verified | Verified |

## Verification levels

- **Verified** — exercised by `tests/run_tests.lua` (native + `--web`) and
  `tests/perf_regression.lua` against the stub backends, all green.
- **Contract-level** — the C++ `OnEventMusterBox` change (distinct
  `suspended`/`resumed` notification to the Lua `_notify_lifecycle` hook) is
  verified against the Lua contract it invokes; a Defold build-server compile
  pass is still required for full C++ verification (pre-existing posture).
- **Stub-verified** — HTML5 focus behavior is verified against the `html5`
  stub facade; no real browser test is run on the certification host.

## Platform-specific notes

1. **Native desktop/mobile**: the extension `Update` hook drives the drain with
   the engine monotonic timestamp; idle backoff and adaptive polling use that
   clock. `suspended`/`resumed` arrive from the engine `OnEvent` hooks
   (DEACTIVATEAPP/ICONIFYAPP/ACTIVATEAPP/DEICONIFYAPP).
2. **HTML5**: `poll_and_dispatch()` is called by the game from `update()`; the
   timebase for deferred scheduling and adaptive cost measurement is `os.clock`
   (millisecond resolution). Focus transitions come from
   `window.set_listener(WINDOW_EVENT_FOCUS_LOST/GAINED)` routed through
   `_on_focus_lost`/`_on_focus_gained`.
3. **All platforms**: the default configuration (all 27D features off)
   preserves the certified lossless FIFO drain path exactly (perf regression
   gate).
