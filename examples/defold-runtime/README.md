# MusterBox Defold — Runtime Sample (`examples/defold-runtime/`)

Demonstrates adapter-owned runtime concerns on top of the certified SDK:

* **lifecycle state machine** — `get_lifecycle()` observes
  `none → created → started → stopped → destroyed`; duplicate create, double
  destroy and invalid transitions are rejected.
* **event scheduler** — `set_poll_interval_ms()` + `set_max_events_per_frame()`
  bound per-frame dispatch so the game loop is never starved; the SDK queue is
  lossless, so throttled events are drained on a later frame.
* **scheduler observability** — `get_scheduler_stats()` reports polls,
  dispatched events, poll failures, callback errors, and the active settings.
* **app suspend/resume** — `set_scheduler_paused(true/false)` (also wired from
  the native extension's `OnEvent` hook on desktop/mobile) pauses draining while
  the app is in the background. Events are never dropped.
* **graceful shutdown** — `shutdown(0)` then `destroy()`, observing the state
  transitions.

## What is here

```
examples/defold-runtime/
└── musterbox_runtime.script    # a Defold game-object script driving the adapter
```

Source only — copy into a real Defold project (see `docs/defold/INSTALL.md`).

## Expected console output

```
[MusterBoxRuntime] lifecycle=none
[MusterBoxRuntime] lifecycle=created
[MusterBoxRuntime] lifecycle=started
[MusterBoxRuntime] status lifecycle=started
[MusterBoxRuntime] diagnostics version=1.0.0
[MusterBoxRuntime] scheduler polls=... dispatched=... callback_errors=0 interval_ms=16 budget=32
[MusterBoxRuntime] shutdown ok=true err=nil
[MusterBoxRuntime] lifecycle=destroyed
```
