# Bevy Basic Sample

A minimal, headless Bevy app showing the full `musterbox-bevy` lifecycle:

1. **Configure** — a `MusterBoxConfig` built from JSON, validated by the
   certified config crate.
2. **Add the plugin** — `MusterBoxPlugin` starts the SDK on the first
   `Startup` pass.
3. **Wait for `sdk-started`** — SDK events arrive as `MusterBoxEvent`
   messages (Bevy 0.19 message API).
4. **Submit an event** — `MusterBoxCommands::submit_event` dispatches on the
   next `Update` and is acknowledged by the core.
5. **Exit** — the app requests `AppExit`, and the `Last` schedule shuts the SDK
   down gracefully.

## Run it

```console
$ cargo run -p musterbox-bevy --example basic
```

Expected output (abridged):

```text
INFO SDK started — submitting demo event
INFO demo event queued by the core
INFO demo complete — exiting
```

The sample is fully offline: the core's manual-mode runtime starts and processes
commands without a backend connection. Swap `"environment":"sandbox"` for
`"production"` and add transport/websocket URLs (see
`docs/bevy/CONFIGURATION.md`) to run against a live backend.

## What to read next

- `docs/bevy/QUICKSTART.md` — the same flow, step by step
- `docs/bevy/LIFECYCLE.md` — schedules, manual-mode tick, event tags
- `docs/bevy/API_REFERENCE.md` — the full public surface
