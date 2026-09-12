# MusterBox Defold Adapter — Lifecycle

The adapter projects the certified core lifecycle onto Defold's extension and
script lifecycle. The **core SDK is the single source of truth** (ADR-094); the
adapter is a thin relay that owns only the extension wiring, the application
state machine, and the scheduler pause/drain policy.

## Adapter state machine

The adapter tracks its own state, distinct from the core's runtime lifecycle.
`musterbox.get_lifecycle()` returns the current value.

```
              require("musterbox")
                    |
                    v
                [none]  <-- not yet created
                    |
             musterbox.create(cfg)
                    |
              (failure) | (success)
                    v        v
                (stays [none])   [created]
                                 |
                          musterbox.start()
                                 |
                                 v
                              [started]
                             /         \
              shutdown("graceful")   shutdown("immediate")
                             \         /
                              v       v
                            [stopped]
                                |
                          musterbox.destroy() / reset()
                                |
                                v
                          [destroyed]
```

- **`none`** — not created. Most SDK calls return an actionable "runtime not
  created" error.
- **`created`** — runtime initialized; `start()` moves to `started`.
- **`started`** — runtime active and draining (subject to the scheduler
  policy, see below).
- **`stopped`** — after `shutdown(mode)`; `start()` may be called again.
- **`destroyed`** — after `destroy()` or `reset()`; `create()` may be called
  again.

## Core lifecycle wiring

| Event | Adapter hook | Effect |
|---|---|---|
| Extension `AppInit` | `luaopen` / `init` | registers `musterbox`; no SDK work yet |
| Extension `AppUpdate` | `poll_and_dispatch` (via `_drain`) | frame-budgeted lossless drain of core events |
| `AppFinalize` | `shutdown` + `destroy` | tears down the SDK handle on engine exit |
| Game `init()` | `musterbox.create(cfg)` + `musterbox.start()` | boot the runtime |
| Game `final()` | `musterbox.shutdown(mode)` + `musterbox.destroy()` | ordered teardown |

The `Update` drain runs every frame and is lossless: the certified queue is
never dropped, only deferred when the scheduler is paused or the frame budget
is exhausted.

## Application lifecycle (native)

The native extension forwards engine application events to Lua as distinct
transition kinds. Register a listener with `musterbox.on_app_event(cb)`:

```lua
local function on_app(cb)
    -- cb = { type = "suspended"|"resumed"|"focus-lost"|"focus-gained",
    --        timestamp_ms = <monotonic ms>, lifecycle = <adapter state> }
end
```

| Engine event | Adapter kind | Adapter behavior |
|---|---|---|
| `DEACTIVATEAPP` / `ICONIFYAPP` | `suspended` | pause the drain (queue stays lossless) |
| `ACTIVATEAPP` / `DEICONIFYAPP` | `resumed` | resume drain + dispatch immediately |
| Focus lost (game-driven) | `focus-lost` | `_on_focus_lost()`: pause + drain once |
| Focus gained (game-driven) | `focus-gained` | `_on_focus_gained()`: resume + drain |

`resumed` and `focus-gained` dispatch once immediately so events queued while
backgrounded are delivered without waiting for the next budget.

### HTML5

Web builds have no `OnEvent` hooks. Route the game's single
`window.set_listener` handler through the focus helpers:

```lua
local function on_window(event, data)
    if event == window.WINDOW_EVENT_FOCUS_LOST then
        musterbox._on_focus_lost()
    elseif event == window.WINDOW_EVENT_FOCUS_GAINED then
        musterbox._on_focus_gained()
    end
end
window.set_listener(on_window)
```

See `PLATFORM_MATRIX.md` for the per-platform verification posture.

## Collection reload / runtime restart

`musterbox.reset()` returns the adapter to a clean state and tears down the
runtime through the certified ABI. Call it from a reloaded `init()` before
re-`create()`:

```lua
function init(self)
    if musterbox.get_lifecycle() ~= "none" then
        musterbox.reset()
    end
    musterbox.create(config)
    musterbox.start()
end
```

`reset()` clears the scheduler configuration (polling, coalescing, callback
timing), deferred work, app-event listeners, and counters; registered `on_error`
handlers are preserved. See `API_REFERENCE.md` for the full reset contract.

## Related

- `ARCHITECTURE.md` — thin-relay design (ADR-094/095)
- `PLATFORM_MATRIX.md` — per-platform verification matrix
- `BEST_PRACTICES.md` — production wiring patterns
- `API_REFERENCE.md` — lifecycle, app-event, and scheduler reference
