# MusterBox Defold — Deferred Scheduling Sample (`examples/defold-deferred/`)

Demonstrates the 27D deferred-scheduling surface — main-thread, budget-aware
work scheduling owned entirely by the adapter:

* **`defer(callback, delay_ms)`** — run a callback on the main thread no
  earlier than `delay_ms` from now. Deferred callbacks run at the next poll
  that is due and are FIFO (registration order).
* **`cancel_deferred(handle)`** / **`get_pending_deferred()`** — cancel queued
  work by its handle (returns `true` only if still pending) and observe the
  queue depth.
* **budget sharing** — deferred callbacks drain inside the same
  `max_events_per_frame` budget as event dispatch, so a single frame can never
  be flooded, and the SDK queue stays lossless.

## What is here

```
examples/defold-deferred/
└── musterbox_deferred.script    # a Defold game-object script
```

Source only — copy into a real Defold project (see `docs/defold/INSTALL.md`).

## Expected console output

```
[MusterBoxDeferred] staged handle=1 pending=1
[MusterBoxDeferred] cancel=true pending=0        (when skipped)
[MusterBoxDeferred] staged notification fired     (when not skipped)
[MusterBoxDeferred] pending at shutdown=0
```

`defer` is a scheduling convenience only — the SDK is never asked to run the
callback; the adapter drains it like an event during its own poll cycle.
