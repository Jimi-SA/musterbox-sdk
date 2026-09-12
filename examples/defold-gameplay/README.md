# MusterBox Defold — Gameplay Sample (`examples/defold-gameplay/`)

Demonstrates a full **login → gameplay** loop on the certified SDK:

* **login flow** — `create → start → authenticate`, with `authenticated` /
  `auth-failed` / `session-refreshed` handled through the callback registry.
* **gameplay events** — matchmaking, tournament, and achievement events are
  expressed as game-side event kinds through the certified `submit_event` event
  plane. The adapter relays them verbatim.
* **runtime diagnostics** — `get_diagnostics()` snapshot.
* **graceful shutdown** — `shutdown(0)` then `destroy()`.

## Why matchmaking/tournament/achievements are events, not APIs

The certified SDK surface is the 23-symbol C ABI (see
`reports/PROMPT_27B_DISCOVERY.md`): it exposes **no** matchmaking, tournament,
presence, wallet, or notification APIs. Exposing them would require
adapter-owned implementations, which ADR-094 forbids. Production games express
these concepts as game-side `submit_event` kinds — exactly what this sample does
with `matchmaking.queued`, `tournament.entered`, and `achievement.unlocked`.

## What is here

```
examples/defold-gameplay/
└── musterbox_gameplay.script    # a Defold game-object script driving the adapter
```

Source only — copy into a real Defold project (see `docs/defold/INSTALL.md`).

## Expected console output

```
[MusterBoxGameplay] session: <session-id>           (native)  OR
[MusterBoxGameplay] authenticated session=<id>       (HTML5, async)
[MusterBoxGameplay] matchmaking.queued event_id=<event-id> err=nil
[MusterBoxGameplay] tournament.entered event_id=<event-id> err=nil
[MusterBoxGameplay] achievement.unlocked event_id=<event-id> err=nil
[MusterBoxGameplay] diagnostics version=1.0.0
```

On HTML5 the login result arrives via the async outbox drained from `update()`.
