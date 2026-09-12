# MusterBox Bevy Adapter — Best Practices

## Keep the relay thin

The adapter is deliberately stateless. Do not add game logic, retries, caching,
re-authentication, or scheduling to `adapters/bevy/` — anything beyond
marshaling belongs in the certified core or your game systems. This is enforced
by the network-boundary scan (`scripts/check-sdk-boundaries.sh`) and the
workspace lint set; the adapter carries `#![forbid(unsafe_code)]`.

## Consume events through the message API

Bevy 0.19 replaces the legacy event API. Read SDK events and command outcomes
with `MessageReader<T>`:

```rust
fn my_system(mut events: MessageReader<MusterBoxEvent>) {
    for event in events.read() { /* ... */ }
}
```

Do not call `poll_events` yourself — `musterbox_poll_events` already ticks and
drains each frame. Calling it again returns whatever is left after the bounded
drain (usually nothing), and it can starve the plugin's own bounded drain.

## Issue commands, don't hold the SDK

Push requests onto `MusterBoxCommands` and react to `MusterBoxCommandOutcome`.
Dereferencing `MusterBoxSdkResource` and calling the core directly from game
systems is allowed (the handle is `Arc<MusterBoxSdk>`), but the queue keeps the
dispatch ordered, single-point, and testable. Prefer the queue.

## Authenticate on the game thread — but not every frame

`authenticate` is blocking and engine-safe (it may perform a network
round-trip). Queue it once per user action, never in a per-frame system.

## Never log secrets

The adapter never logs credentials, tokens, or session ids. Follow the same
rule in game systems: log outcome *success/failure and codes*, not values.

## Bound your reads

`max_events_per_frame` (default 128) bounds per-frame event forwarding. If a
game floods events, raise the cap or the tick budget in
`MusterBoxPluginOptions` — don't bypass the poll system.

## Check state before acting

Gate network-touching commands on `MusterBoxStateValue::Running`. Commands
queued while the SDK is not running are dispatched as `Noop`-free no-ops only
if a handle exists; the dispatch system skips dispatch entirely when no SDK
handle is present, so gate in game code.

## Use ValidationMode deliberately

`ValidationMode::Standard` is the default. `Strict` adds warnings-as-policy
checks from the certified config crate. The adapter never validates — it only
delegates.

## Keep the toolchain current

Bevy 0.19 requires Rust ≥ 1.95.0. The adapter pins `rust-version = "1.95.0"`;
running an older toolchain fails at dependency resolution, not at runtime.
