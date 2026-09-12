# MusterBox Cocos — Events

The adapter relays the certified runtime's event stream to your game. Events
are **losslessly forwarded** — never inspected, filtered, or rewritten
(ADR-090). All decoding is done by pure, exported helpers.

## The `SdkEvent` shape

```ts
{ deliveryClass: 'critical' | 'operational' | 'diagnostic'; emittedAtMs: number; event: unknown }
```

`event` is what the runtime emits (`crates/musterbox-wasm/src/runtime.rs` →
`event_to_json`): a **string tag**, a `command-processed:<json>` echo string,
or (after JSON parse) the echoed command envelope.

## Tags the runtime emits today

| Tag | Delivery class | Meaning |
|---|---|---|
| `sdk-starting` | operational | Runtime is starting |
| `sdk-started` | operational | Runtime is ready and running |
| `configuration-accepted` | operational | Config accepted by the SDK |
| `sdk-stopping` | critical | Runtime is stopping |
| `sdk-stopped` | critical | Runtime fully stopped |
| `session-opened` | critical | Authenticated; session established |
| `session-refreshed` | critical | Credentials rotated |
| `session-logout-failed` | critical | Server-side logout failed |
| `session-closed` | critical | Session ended |
| `event-queued` | critical | A submitted event was queued |
| `command-processed:<json>` | operational | Echo of a submitted envelope |
| `timer-executed:<tag>` | diagnostic | A timer fired |

Notes:

- **Purchase and transport events are not emitted on the web runtime.** The
  frozen 13-function wasm surface (ADR-086) has no purchase API; purchases
  exist only on the native C ABI 1.2.0 (ADR-089). See `examples/cocos-purchases/`.
- No `session-expired` event is emitted today — refresh expiry surfaces as the
  `RefreshFailed` error. The runtime owns expiry (ADR-082).
- **Forward compatibility:** a newer runtime may add tags. They still arrive on
  your listeners — handle unknown tags defensively.

## Subscribing

The adapter drains the runtime outbox **once per frame** from `update(dt)` and
forwards each event to its `deliveryClass` bucket **and** to `'*'`:

```ts
sdk.on('critical',    (e) => { /* critical events */ });
sdk.on('operational', (e) => { /* operational events */ });
sdk.on('diagnostic',  (e) => { /* diagnostic events */ });
sdk.on('*',           (e) => { /* every event */ });
const off = sdk.on('*', listener);
off(); // unsubscribe
```

`on(kind, listener)` returns an unsubscribe function. Because `update()` drains
every frame, prefer `on()` over manual `pollEvents()` — a manual poll after the
frame's drain legitimately returns nothing.

## Pure narrowers (`./events`)

All helpers are pure shape assertions over the emitted payload — no
classification logic in the adapter:

| Helper | Returns | Use |
|---|---|---|
| `getSdkEventTag(event)` | `string` | The tag (`'session-opened'`, `'command-processed'`, `'timer-executed'`, …) |
| `isKnownTag(tag)` | `boolean` | True when `tag` is one of the documented `SdkEventTag` values |
| `isCommandProcessed(event)` | `boolean` | True for a command echo |
| `commandPayload(event)` | `CommandProcessedPayload \| null` | The echoed envelope `{ type, payload, emittedAtMs }` |
| `isTimerExecuted(event)` | `boolean` | True for a `timer-executed:<tag>` event |
| `timerTag(event)` | `string \| null` | The timer tag |
| `toPayload(event)` | `SdkEventPayload` | Discriminated payload view (tag union) |

Example:

```ts
import { getSdkEventTag, isCommandProcessed, commandPayload, isKnownTag } from '../musterbox/events';

function onEvent(event: SdkEvent): void {
  const tag = getSdkEventTag(event);
  if (isCommandProcessed(event)) {
    const echo = commandPayload(event);   // { type, payload, emittedAtMs }
    console.log('echoed command', echo?.type);
    return;
  }
  if (isKnownTag(tag)) {
    // switch over the known tags...
  } else {
    // unknown/forward-compatible tag
  }
}
```

## Strongly typed surface (`./types`)

- `SdkEventTag` / `LifecycleEventTag` / `SessionEventTag` / `GameplayEventTag`
  — union types over the documented tags.
- `CommandProcessedPayload` — `{ type: string; payload: unknown; emittedAtMs: number }`.
- `TimerExecutedPayload` — `{ timerTag: string }`.
- `SdkEventPayload` — the discriminated union produced by `toPayload()`.

These are **types only**; the adapter performs no event routing beyond delivery
class. See `examples/cocos-events/` for a complete sample.
