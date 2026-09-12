# MusterBox Defold — Events

Events flow **SDK → adapter → your game**. The adapter never interprets
payloads; every event is forwarded verbatim.

## Submitting events

```lua
local musterbox = require("musterbox")

-- payload may be a table (encoded to JSON) or a raw JSON string
local event_id, err = musterbox.submit_event("player-level-up", { level = 7 })
if not event_id then
    print("submit failed: " .. tostring(err))
end
```

`submit_event_or_throw(kind, payload)` raises on failure. On HTML5
`submit_event` returns `{ accepted = true }` — the certified web runtime
assigns no event id.

## Receiving events

Register callbacks with `on`, remove with `off`:

```lua
local function on_level(ev)
    print(ev.type, ev.timestamp_ms, ev.payload.level)
end

musterbox.on("player-level-up", on_level)
-- ... later ...
musterbox.off("player-level-up", on_level)
```

Callbacks receive one table, verbatim from the SDK:

```
{ type = "player-level-up", timestamp_ms = 1720000000000, payload = { level = 7 } }
```

## Per-frame drain

- **Native:** the extension's `dmExtension::Update` hook calls
  `musterbox._drain(now_ms)` automatically once per frame, passing a monotonic
  clock so the scheduler's poll interval is frame-rate independent.
- **HTML5:** call it yourself in `update(self, dt)` — one call drains both the
  SDK event queue and the async outbox:

```lua
function update(self, dt)
    musterbox.poll_and_dispatch()   -- SDK event queue + web async outbox
end
```

`_poll_web_outbox()` still exists for explicit outbox handling; it is a no-op
on native. Events left over after the per-frame budget are **not dropped** —
they drain on the next frame.

## Scheduler

The drain is governed by an adapter-owned scheduler that never blocks the
frame loop:

- `set_poll_interval_ms(ms)` — skip polls until `ms` elapses (0 = every call).
- `set_max_events_per_frame(n)` — dispatch budget per frame (default 64).
- `set_scheduler_paused(bool)` — suspend draining (lossless). The native
  extension pauses/resumes automatically on app focus change; HTML5 games hook
  `window.set_listener(WINDOW_EVENT_FOCUS_LOST/WINDOW_EVENT_FOCUS_GAINED)`
  (see `examples/defold-runtime/`).
- `get_scheduler_stats()` — `{ polls, dispatched, poll_failures,
  callback_errors, last_poll_delta_ms, poll_interval_ms, max_events_per_frame,
  paused }`.

## Semantics

- Callbacks for one tag fire in **registration order**; registering the same
  callback twice fires once. `off` mid-list is safe and preserves order.
- A throwing callback is caught and counted in `get_scheduler_stats().
  callback_errors` (and logged as `[MusterBox] callback error for '<tag>'`) —
  it does not propagate into the engine update.
- Poll failures are swallowed (the SDK retries internally); dispatch simply
  skips that frame.
- Tags are the SDK's event tags, passed through unchanged (`player-level-up`,
  `mission.completed`, `game.checkpoint`, `sdk-started`, `authenticated`,
  `auth-failed`, `logged-out`, ...). See `docs/architecture/EVENT_JOURNAL_LIFECYCLE.md`
  for the canonical set. On HTML5 the adapter additionally bridges outbox
  results as `authenticated`/`auth-failed`/`logged-out`/`refreshed` events.
- Game concepts with no SDK API (matchmaking, tournament, achievements) are
  **game-side** `submit_event` kinds — the adapter never fabricates them
  (ADR-094; see `examples/defold-gameplay/`).

See `examples/defold-events/` for a working sample.
