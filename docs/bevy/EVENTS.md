# MusterBox Bevy Adapter — Events

## The event model

The certified core emits events through its native `SdkEvent` enum
(`crates/musterbox-sdk/src/event.rs`), and the adapter forwards them
**verbatim** as `MusterBoxEvent` messages. There is no adapter-side event
processing, reclassification, or payload rewriting.

```rust
use bevy_ecs::prelude::*;
use musterbox_bevy::prelude::*;

fn on_sdk_events(mut events: MessageReader<MusterBoxEvent>) {
    for event in events.read() {
        info!("{} @ {} ms", event.tag().unwrap_or("?"), event.timestamp_ms());
    }
}
```

`MusterBoxEvent` is a tuple wrapper over `SdkEvent`. Accessors:

| Method | Returns | Purpose |
|---|---|---|
| `kind()` | `MusterBoxEventKind` | `Lifecycle` / `Session` / `Pipeline` / `Protocol` |
| `tag()` | `Option<&str>` | The SDK tag or kind string |
| `timestamp_ms()` | `u64` | Core timestamp |
| `payload()` | `serde_json::Value` | Classified JSON view |

## Delivery model

The runtime is **manual-mode and polled** (ADR-021/025). The adapter drains the
outbox once per `Update` — `musterbox_poll_events` calls `tick(TickBudget)`
then `poll_events(max_events_per_frame)` — and forwards up to 128 events per
frame into Bevy's message channel. Consume with `MessageReader`, exactly like
any other Bevy 0.19 message.

Do **not** call `poll_events` yourself in game systems: it is a bounded drain,
so a second call usually returns nothing, and it competes with the plugin's own
per-frame budget.

## Tags you will see

The core's tag vocabulary (also emitted by the wasm runtime; the native core
uses the same `emit_sdk_event` tags):

| Tag | Kind | Meaning |
|---|---|---|
| `sdk-starting` | Lifecycle | `start()` called |
| `sdk-started` | Lifecycle | Runtime running (manual mode) |
| `configuration-accepted` | Lifecycle | Validated config accepted |
| `session-opened` | Session | `authenticate` succeeded |
| `session-refreshed` | Session | `refresh_session` renewed the token |
| `session-logout-failed` | Session | `logout` server revoke failed |
| `session-closed` | Session | Session terminated |
| `event-queued` | Pipeline | `submit_event` accepted into the pipeline |
| `command-processed` | Pipeline | A submitted command was processed |
| `timer-executed` | Pipeline | A runtime timer fired |
| `sdk-stopping` | Lifecycle | `shutdown` initiated |
| `sdk-stopped` | Lifecycle | Runtime stopped |

Match on `tag()` (a stable `&str`), not on formatted messages.

## Command outcomes

One `MusterBoxCommandOutcome` message is emitted **per dispatched command**
(the command name, `success`, and — on failure — the core's canonical
`MBX-SDK-###` / `MBX-SESSION-###` code plus a message):

```rust
fn on_outcomes(mut outcomes: MessageReader<MusterBoxCommandOutcome>) {
    for outcome in outcomes.read() {
        if outcome.success {
            info!("{} ok", outcome.command);
        } else if let Some(code) = outcome.code {
            warn!("{} failed ({code}): {}", outcome.command, outcome.message.as_deref().unwrap_or(""));
        }
    }
}
```

## Typed domain messages

Auth commands additionally emit a typed `MusterBoxAuthResult`
(`Authenticated` / `Refresh { refreshed }` / `LoggedOut` / `Failed { action,
code, message }`). Purchase commands emit a typed `MusterBoxPurchaseEvent`
mirroring the core's pre-flight / verify contracts (`PreflightReady`,
`PreflightBlocked`, `VerifyValid`, `VerifyWrongPin`, `VerifyFailed`,
`SecurityEventReported`, `Failed`). Use these for exhaustive, statically
checkable flow logic; use `MusterBoxEvent` for the raw SDK stream. See
[AUTHENTICATION.md](AUTHENTICATION.md) and [PURCHASES.md](PURCHASES.md).

## Full payload example

```rust
match event.0 {
    SdkEvent::Protocol(value) => { /* raw protocol value, forwarded verbatim */ }
    _ => {}
}
```

The native `SdkEvent` enum is re-exported from the `prelude` for exhaustive
matching.
