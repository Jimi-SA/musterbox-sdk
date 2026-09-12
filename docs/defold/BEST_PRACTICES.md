# MusterBox Defold — Best Practices

Guidance for games integrating the certified MusterBox SDK through the Defold
adapter. Keep the adapter a thin relay (ADR-094): every rule below keeps
business logic on the **game side** and forwards operational requests to the
certified SDK verbatim.

## Lifecycle

1. **One create.** Call `create(config)` once at game start. The adapter
   rejects duplicate create — treat the rejection as a bug, not a flow.
2. **Observe, don't guess.** Use `get_lifecycle()` for state checks; the
   state machine (`none → created → started → stopped → destroyed`) mirrors the
   certified lifecycle.
3. **Start before operating.** `authenticate`/`submit_event`/`tick`/
   `purchase_*` reject calls before `create` and after `destroy` with a clear
   error — check the return value rather than swallowing it.
4. **Register before start.** Attach `on("sdk-started", ...)` and auth
   callbacks immediately after `create` so no event is missed between `start()`
   and your first `poll_and_dispatch()`.

## Events

5. **Forward verbatim.** Callbacks receive the raw event table
   `{ type, timestamp_ms, payload }`. Never reinterpret, rename, or add meaning
   to event fields adapter-side.
6. **Ordering is guaranteed.** Callbacks for one tag fire in registration
   order; register the same callback twice and it fires once. Prefer one
   listener per concern over dynamic re-registration.
7. **Isolate callbacks.** A throwing callback is caught and counted in
   `get_scheduler_stats().callback_errors` — it never breaks the drain.
   Use `pcall` inside callbacks for game-side handling you must not lose.
8. **Matchmaking/tournament/achievements are events, not APIs.** The SDK has
   no such APIs. Emit them as game-side `submit_event` kinds
   (e.g. `matchmaking.queued`, `tournament.entered`, `achievement.unlocked`);
   see `examples/defold-gameplay/`.

## Scheduler

9. **Bound the frame cost.** Set `set_max_events_per_frame(n)` to the largest
   value your frame budget tolerates (default 64). The queue is lossless —
   remaining events drain on the next frame.
10. **Throttle when idle.** `set_poll_interval_ms(n)` skips polls between
    ticks. The native `Update` hook passes a monotonic clock so throttling works
    automatically; the idle poll cost is sub-microsecond (see
    `tests/perf.lua`).
11. **Pause on background.** Wire `set_scheduler_paused` to app focus loss
    (HTML5: `window.set_listener(WINDOW_EVENT_FOCUS_LOST/FOCUS_GAINED)`) or rely
    on the native `OnEvent` hook (desktop/mobile). Events are never dropped
    while paused.

## HTML5

12. **Drain both paths.** From `update()`, call `poll_and_dispatch()` (event
    queue + async outbox are drained together) — a single call per frame is
    enough; no separate `_poll_web_outbox()` needed.
13. **Async auth/refresh.** `authenticate` and `refresh_session` return `nil`
    immediately on HTML5; resolve via `on("authenticated")`/`on("auth-failed")`/
    `on("refreshed")`. Don't capture results synchronously and don't use the
    `*_or_throw` variants on the web backend.
14. **Facade is required.** `window.MusterBoxWeb` must be installed in
    `index.html`; the plugin has no fallback.

## Error handling

15. **Match the convention.** Plain calls return `result` or `nil, err`; void
    calls return `ok, err`. Use `*_or_throw` only in bootstrap/setup paths —
    in gameplay, branch on `(nil, err)` and degrade gracefully (see the
    samples' offline log-and-continue pattern).
16. **Observe failures centrally.** Register `on_error(handler)` once at startup
    to see throwing callbacks and failed web async ops (`get_error_count()`
    totals them); use `pcall` inside callbacks for game-side handling you must
    not lose.
17. **Offline is expected.** Live auth/purchases need the backend; offline the
    SDK returns typed errors forwarded verbatim. Design menus to handle
    `auth-failed` and `nil, err` without crashing.

## Security

18. **No secrets in the adapter.** Never put credentials, tokens, or endpoints
    in adapter code or config payloads beyond the certified config fields.
19. **Redacted diagnostics.** `get_diagnostics()` is redacted per
    `docs/security/REDACTION_POLICY.md`; don't log raw session payloads.

## Shutdown

20. **Graceful always.** `shutdown(0)` (graceful) then `destroy()` in
    `final()`. Immediate shutdown (`1`) is for forced teardown only.
21. **Idempotent teardown.** The adapter rejects double `destroy`/pre-create
    `shutdown`; guard teardown behind `get_lifecycle()` when multiple paths can
    trigger it.
