# MusterBox Defold — Events Sample (`examples/defold-events/`)

Demonstrates the event path: **submit_event → per-frame drain → on/off callback
registry**. Events received by `poll_and_dispatch` are forwarded verbatim
(`{ type = tag, timestamp_ms = n, payload = {...} }`); the adapter never
interprets payloads.

## What is here

```
examples/defold-events/
└── musterbox_events.script    # a Defold game-object script driving the adapter
```

Source only — copy into a real Defold project (see `docs/defold/INSTALL.md`).

## Expected console output

```
[MusterBoxEvents] #1 type=player-level-up at <ts>
[MusterBoxEvents] player reached level 2
[MusterBoxEvents] #2 type=mission.completed at <ts>
[MusterBoxEvents] #3 type=game.checkpoint at <ts>
```

## Event tags

`submit_event(kind, payload)` and the `on(tag, cb)` registry both use the SDK's
event tags (e.g. `player-level-up`, `mission.completed`). See
`docs/defold/EVENTS.md`.
