# MusterBox Defold — Known Limitations

Accurate as of SDK 1.0.0 / ABI 1.2.0 (ADR-094).

## Runtime / build

1. **Defold-SDK-gated C++ bridge.** `src/musterbox_defold.cpp` compiles only
   under the Defold toolchain (needs `<dmsdk/sdk.h>`). Validation in this
   repository is structural/contract-level plus the Lua-layer harness
   (`tests/`); a Defold build-server pass is required for a full compile
   verification.
2. **HTML5 has no wasm32 C ABI library.** The native module registers no-op
   stubs on `__EMSCRIPTEN__`; the Lua layer routes through the certified
   `window.MusterBoxWeb` facade via `html5.run`. There is no fallback if the
   facade is absent — the game must install it in `index.html` (ADR-085/086).
3. **No per-frame native drain on HTML5.** The extension `Update` hook runs on
   native builds only; HTML5 games must call `poll_and_dispatch()` from their
   own `update()` (it drains both the SDK event queue and the web async
   outbox). `_poll_web_outbox()` remains available for explicit outbox handling.

## Features

4. **Purchases are native-only on HTML5** (ADR-089, matches Cocos):
   `purchase_request/verify/report` return
   `"purchases are not available on the HTML5 runtime"`.
5. **`musterbox_poll_event` (singular) is not relayed** — the adapter uses the
   batch `poll_events` surface only.
6. **`tick` is parity-only.** The adapter uses the SDK-threaded runtime; manual
   host-driven mode is exposed for API parity and returns an informational
   error on HTML5.
7. **`check_environment_integrity` is native-only on HTML5.** The certified
   facade has no `checkEnvironmentIntegrity`; the adapter returns
   `"check_environment_integrity is not available on the HTML5 runtime"`
   (mirrors the purchases posture, ADR-089). Native builds forward to the C ABI
   verbatim.
8. **No matchmaking / tournament / presence / wallet / notification APIs.**
   The certified SDK surface is the 23-symbol C ABI — such game concepts are
   expressed as game-side `submit_event` event kinds (see
   `examples/defold-gameplay/`), never as adapter-owned implementations
   (ADR-094). See `reports/PROMPT_27B_DISCOVERY.md` (out-of-scope G15).

## Behavior notes

9. **Web auth/refresh are async.** On HTML5 `authenticate` and `refresh_session`
   return `nil` immediately and resolve via the outbox into
   `authenticated`/`auth-failed`/`refreshed` events — do not use the
   `*_or_throw` variants on HTML5 for result capture (they never raise there).
10. **Web session/event/version shape divergences.** The certified HTML5 facade
    exposes a smaller surface than the native C ABI:
    - `get_session_status()` has no `has_valid_token` (native-only, `nil`).
    - `submit_event()` returns `{ accepted = true }` — no event id on web.
    - `abi_version()` returns `nil` and `protocol_version()` returns `""` on web
      (no C ABI boundary; the facade exposes no such fields). `sdk_version()`
      reports the runtime `version`.
    The adapter relays these honestly rather than fabricating values.
11. **Event timestamps on web-synthesized events** use `os.time()*1000`
    (second precision) for `authenticated`/`logged-out` outbox events; native
    events carry SDK millisecond timestamps.
12. **Backend dependence.** Live authentication/purchase flows require the
    backend (`localhost:4100` in dev); offline the SDK rejects with typed errors
    that the adapter forwards verbatim (samples log and continue).
13. **App suspend/resume is adapter scheduling only.** The native extension
    pauses/resumes the event-drain scheduler on DEACTIVATEAPP/ICONIFYAPP and
    ACTIVATEAPP/DEICONIFYAPP (and emits distinct `suspended`/`resumed`
    notifications to `_notify_lifecycle` for `on_app_event` observers); the SDK
    runtime itself is SDK-owned and untouched. HTML5 games pause via
    `_set_scheduler_paused` from
    `window.set_listener(WINDOW_EVENT_FOCUS_LOST/WINDOW_EVENT_FOCUS_GAINED)`
    or the `_on_focus_lost`/`_on_focus_gained` helpers (which also dispatch
    `focus-lost`/`focus-gained` app events).
14. **27D advanced scheduling is opt-in.** `defer`, `set_priority_tags`,
    `set_event_coalescing`, `set_adaptive_polling`, `set_idle_backoff` and
    `set_callback_timing` are all off by default; the certified lossless FIFO
    drain path is unchanged until a feature is enabled.
15. **Deferred timebase is `os.clock`-based.** `defer` schedules against the
    monotonic `os.clock` (millisecond resolution) — on HTML5 this is the only
    reliable clock in the Lua layer. The engine timestamp passed by the native
    `Update` hook is used for poll-interval throttling only.
16. **`idle_backoff` is intended for native Update-hook draining.** On HTML5
    there is no engine monotonic timestamp, so the effective-interval
    adjustment works off `os.clock`; behavior is equivalent but the resolution
    is coarser.
17. **`_set_timebase` is a test-only internal.** It overrides the deferred
    scheduling clock for deterministic tests; game code must not call it.
18. **`reset()` clears scheduler/event state but keeps `on_error` handlers.**
    `on_error` handlers are configuration, not session state; event and
    app-event listeners, deferred work, and diagnostics counters are reset for
    a clean collection-reload / runtime-restart path.

## Boundary

19. The adapter contains **no** endpoint literals, networking, business logic,
    session decision-making, or secrets (ADR-094). Anything appearing to do so
    is a defect.
