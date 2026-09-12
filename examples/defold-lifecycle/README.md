# MusterBox Defold — Lifecycle Observer Sample (`examples/defold-lifecycle/`)

Demonstrates the 27D adapter-owned application-lifecycle observability surface
(all pure wiring — the SDK runtime is never paused or touched by the adapter):

* **`on_app_event` / `off_app_event`** — observe `suspended` / `resumed` /
  `focus-lost` / `focus-gained` transitions. On native builds the extension's
  `OnEvent` hook emits distinct `suspended`/`resumed` notifications; on HTML5
  the game forwards focus changes via `window.set_listener`.
* **read-only telemetry** — `get_app_event_count()` plus per-type counters
  (`suspend_count`, `resume_count`, `focus_lost_count`, `focus_gained_count`)
  in `get_snapshot()`.
* **HTML5 focus helpers** — `_on_focus_lost()` pauses the drain and emits the
  transition; `_on_focus_gained()` resumes and drains once so events queued
  while unfocused are delivered on the next frame.
* **`reset()`** — clean re-init path for collection reload / runtime restart:
  tears down an existing runtime via existing ABI calls, clears event +
  app-event registries, scheduler state and deferred work. `on_error` handlers
  are kept (they are configuration, not session state).

## What is here

```
examples/defold-lifecycle/
└── musterbox_lifecycle.script    # a Defold game-object script
```

Source only — copy into a real Defold project (see `docs/defold/INSTALL.md`).

## Expected console output

```
[MusterBoxLifecycle] app resumed        (native: emitted by OnEvent on ACTIVATEAPP)
[MusterBoxLifecycle] focus lost         (HTML5: window WINDOW_EVENT_FOCUS_LOST)
[MusterBoxLifecycle] focus gained       (HTML5: window WINDOW_EVENT_FOCUS_GAINED)
[MusterBoxLifecycle] adapter v1.0.0 lifecycle=started app_events=4 suspend=1 resume=1 focus_lost=1 focus_gained=1
[MusterBoxLifecycle] reset=true lifecycle=none
```

`focus-lost` / `focus-gained` are emitted on both backends when the game
forwards `window.set_listener` events; `suspended` / `resumed` are native-only
(distinct transitions from the engine's app-state events).
