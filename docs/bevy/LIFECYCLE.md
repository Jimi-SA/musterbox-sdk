# MusterBox Bevy Adapter — Lifecycle

The adapter projects the certified core lifecycle onto Bevy's schedules. The
**core is the single source of truth**; the adapter only reflects it.

## State machine

```
                 (plugin added)
                      |
                      v
              [Uninitialized]  <-- MusterBoxSdkResource is None
                      |
               Startup pass: MusterBoxSdk::initialize + start
                      |
             (failure) | (success)
                      v        v
                [Failed]   [Running]   <-- MusterBoxSdkResource is Some
                              |
                        Last pass: shutdown()
                              |
                              v
                        [Stopped]   <-- handle removed (resource None)
```

`MusterBoxState` is recomputed each `Update` from `SdkStatus.lifecycle`; the
core's `Degraded` maps to `Running` (degradation is a runtime, not adapter,
condition).

## What runs when

| Bevy schedule | System | Effect |
|---|---|---|
| `Startup` (first pass) | `musterbox_startup` | `initialize` + `start`; idempotent while a handle exists; failures → `Failed` + `tracing::error!` |
| `Update` (every frame) | `musterbox_dispatch_commands` | drain `MusterBoxCommands` → core, one `MusterBoxCommandOutcome` each |
| `Update` | `musterbox_poll_events` | `tick(TickBudget)` then `poll_events(max_events_per_frame)` → `Messages<MusterBoxEvent>` |
| `Update` | `musterbox_mirror_state` | refresh `MusterBoxState` + `MusterBoxSessionResource` |
| `Last` (app exit) | `musterbox_shutdown` | `shutdown(shutdown_mode)`; `run_if` live SDK; removes the handle (idempotent) |

## Manual-mode tick

The certified runtime runs in **manual mode** (ADR-021/025): the adapter must
call `tick()` every frame for command queue / timer processing, and drain the
event outbox itself. `musterbox_poll_events` does both, bounded — core work is
budgeted by `TickBudget` (default: 32 commands, 16 timers, 32 worker steps,
16 ms max duration) and at most `max_events_per_frame` (128) events are drained
per frame. The drain is non-blocking.

## Events you will see

The core emits `Lifecycle`/`Session`/`Pipeline`/`Protocol` events through the
certified `emit_sdk_event` path. Common tags (matching the SDK's tag
vocabulary): `sdk-starting`, `sdk-started`, `configuration-accepted`,
`session-opened`, `session-refreshed`, `session-closed`, `event-queued`,
`command-processed`, `timer-executed`, plus lifecycle/stoppage tags
(`sdk-stopping`, `sdk-stopped`). Read them via `MessageReader<MusterBoxEvent>`.

## Shutdown

On app exit the `Last` system calls `shutdown(mode)` with the configured
`ShutdownMode` (default `Graceful`, honoring `shutdown_timeout_ms`). The handle
is taken from the resource first, so a second `Last` pass is a no-op. If the
app restarts the same `App` (rare), `Startup` runs again and re-initializes.
