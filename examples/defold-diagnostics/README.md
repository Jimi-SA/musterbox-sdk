# MusterBox Defold — Diagnostics & Scheduling-Shaping Sample (`examples/defold-diagnostics/`)

Demonstrates the 27D adapter-owned diagnostics and event-shaping surface:

* **`get_snapshot()`** — a single read-only snapshot of adapter telemetry:
  `adapter_version`, `lifecycle`, `uptime_ms`, app-event counters, scheduler
  stats, pending deferred work and error count. Adapter-owned only — it never
  contains SDK-internal data or secrets, so it is safe to surface in support
  logs.
* **`adapter_version()`** — SemVer of the adapter itself, independent of the
  SDK's `sdk_version()`.
* **`set_priority_tags({ ... })`** — priority event types dispatch before all
  others in a poll batch; order within each group stays deterministic (batch
  order). Time-sensitive results are never starved by telemetry floods.
* **`set_event_coalescing(true, n)`** — at most `n` of the same type per batch
  (the last `n` kept, batch order preserved). Opt-in; the default preserves the
  certified lossless FIFO guarantee.
* **`set_callback_timing(true)`** — accumulates per-callback `os.clock` cost
  into `scheduler_stats.callback_time_total_ms` / `callback_time_max_ms` for
  hot-path profiling.

## What is here

```
examples/defold-diagnostics/
└── musterbox_diagnostics.script    # a Defold game-object script
```

Source only — copy into a real Defold project (see `docs/defold/INSTALL.md`).

## Expected console output

```
[MusterBoxDiagnostics] v1.0.0 lifecycle=started uptime_ms=1024 polls=64 dispatched=128 coalesced=0 cb_err=0 cb_avg_ms=0.002 cb_max_ms=0.008
```

`coalesced` counts dropped duplicate events since the session began;
`cb_err` counts failed callbacks; both feed the standard adapter error
telemetry.
