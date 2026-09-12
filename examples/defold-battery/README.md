# MusterBox Defold — Battery-Aware Scheduler Sample (`examples/defold-battery/`)

Demonstrates the 27D power-aware scheduler for mobile and HTML5:

* **`set_adaptive_polling(true, budget_ms)`** — the adapter measures the real
  per-poll cost (`os.clock`) and doubles the effective poll interval whenever
  the drain exceeds the frame budget, halving it back when the cost fits
  comfortably. The base `set_poll_interval_ms()` setting is preserved.
* **`set_idle_backoff(true, max_idle_ms)`** — after 3 consecutive polls that
  returned zero events, the effective interval is raised (to `max_idle_ms`);
  the instant a poll returns events it drops straight back to the base.
  Nothing is ever dropped — polling is just less frequent while the queue is
  empty.
* **observability** — `get_scheduler_stats()` exposes
  `effective_interval_ms`, `drain_cost_ms`, `idle_empty_polls`,
  `adaptive_budget_ms` and `idle_backoff_ms` so the live scheduler state can be
  rendered (e.g. an FPS/battery debug overlay).

## What is here

```
examples/defold-battery/
└── musterbox_battery.script    # a Defold game-object script
```

Source only — copy into a real Defold project (see `docs/defold/INSTALL.md`).

## Expected console output

```
[MusterBoxBattery] effective_interval=16ms drain_cost=0.014ms idle_empty_polls=0
[MusterBoxBattery] effective_interval=1000ms drain_cost=0.000ms idle_empty_polls=120
[MusterBoxBattery] effective_interval=16ms drain_cost=0.000ms idle_empty_polls=0   (after events arrive)
```

Both features are opt-in; the default path preserves the certified lossless
FIFO drain exactly.
