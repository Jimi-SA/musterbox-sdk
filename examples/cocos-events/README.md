# MusterBox Cocos — Events Sample (`examples/cocos-events/`)

Demonstrates the typed event surface over the runtime's event stream:
subscribing per delivery class and to `'*'`, decoding runtime tags with the
pure narrowers, and decoding `command-processed` echoes and `timer-executed`
diagnostics.

## What is here

```
examples/cocos-events/
└── assets/scripts/
    └── MusterBoxEvents.ts      # a Cocos Creator Component driving the adapter
```

Source only — copy into a real Cocos Creator 3.8.x project.

## What it demonstrates

- **Lossless forwarding** — the adapter drains the runtime outbox once per
  frame and forwards each `SdkEvent` to its `deliveryClass` bucket
  (`critical` / `operational` / `diagnostic`) and to `'*'`. Events are never
  inspected or rewritten (ADR-090).
- **Pure narrowers** — `getSdkEventTag`, `isKnownTag`, `isCommandProcessed`,
  `commandPayload`, `isTimerExecuted`, `timerTag`, `toPayload` decode the
  runtime's emitted payloads. These are shape assertions only — no
  classification logic in the adapter.
- **`command-processed` echoes** — every accepted `submitEvent` echoes the
  submitted envelope `{ type, payload, emittedAtMs }` through the pipeline;
  `commandPayload()` decodes it.
- **`timer-executed` diagnostics** — `timerTag()` extracts the timer tag.
- **Forward compatibility** — tags the runtime may add in future releases are
  still forwarded (reported as `(new) <tag>`).

## Adding to a Cocos Creator project

1. Install `@musterbox/cocos` or sync-copy the adapter sources into
   `assets/musterbox/` (see `docs/cocos/INSTALL.md`).
2. Copy `assets/scripts/MusterBoxEvents.ts` into your project's `assets/`.
3. Attach `MusterBoxEvents` to a persistent node and add the **MusterBox web
   build template** so `window.MusterBoxWeb` is present at runtime.

## API used

```
sdk.on('critical' | 'operational' | 'diagnostic' | '*', listener)
getSdkEventTag(event)     -> string tag
isKnownTag(tag)           -> boolean
isCommandProcessed(event) -> boolean   (commandPayload(event) -> envelope)
isTimerExecuted(event)    -> boolean   (timerTag(event) -> timer tag)
toPayload(event)          -> discriminated SdkEventPayload union
sdk.submitEvent(kind, payload)
```

See `docs/cocos/EVENTS.md` for the full events guide.
