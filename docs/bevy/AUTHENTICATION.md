# MusterBox Bevy Adapter — Authentication

## The model

Authentication is **owned by the certified core**. `MusterBoxSdk::authenticate`
is an engine-safe, synchronous entry point ("callable from FFI and engine
adapters"); it performs the network round-trip, stores the session via the
configured credential store, and is the sole owner of session state. The Bevy
adapter relays requests and projects status — it never stores credentials,
tokens, or session ids.

## Authenticate

Queue the request (dispatched on the next `Update`):

```rust
fn login(mut commands: ResMut<MusterBoxCommands>) {
    commands.authenticate("player@example.com", "hunter2");
}
```

React to the outcome and to the session events:

```rust
fn on_login(mut auth: MessageReader<MusterBoxAuthResult>,
            mut events: MessageReader<MusterBoxEvent>) {
    for result in auth.read() {
        match result {
            MusterBoxAuthResult::Authenticated => info!("authenticated"),
            MusterBoxAuthResult::Failed { action, code, message } =>
                warn!("{action} failed ({code}): {message}"),
            _ => {}
        }
    }
    for event in events.read() {
        if event.tag() == Some("session-opened") {
            info!("session opened");
        }
    }
}
```

Every auth command emits a typed `MusterBoxAuthResult` (`Authenticated` /
`Refresh { refreshed }` / `LoggedOut` / `Failed`) **in addition to** the generic
`MusterBoxCommandOutcome`; both come from the same single core call.

`authenticate` is blocking (network + crypto). Queue it once per user action —
never call it from a per-frame system.

## Session mirror

`MusterBoxSessionResource` is refreshed every `Update` from
`session_status()`:

| Field | Meaning |
|---|---|
| `authenticated` | Currently authenticated |
| `has_valid_token` | A usable access token is present |
| `game_id` | Authenticating game |
| `session_id` | SDK-owned session identifier (empty until authenticated) |

```rust
fn show_session(session: Res<MusterBoxSessionResource>) {
    info!("authenticated={} token={}", session.0.authenticated, session.0.has_valid_token);
}
```

## Refresh

`commands.refresh_session()` relays to `refresh_session()`. The core decides
whether a refresh is needed (token near the refresh threshold); the outcome's
message reports `session refreshed` or `session fresh`.

## Logout

`commands.logout()` performs a best-effort server revoke plus local clear,
then emits `session-closed`. Gate UI on `MusterBoxStateValue::Running` and the
`session` mirror.

## Security invariants

- Passwords are moved into the core call and **never logged or retained** by
  the adapter.
- Credential storage is configured in the core (`credential_store_type`, e.g.
  `"in_memory"`); the adapter cannot change it at runtime.
- The adapter holds no tokens. `has_valid_token` reflects core state only.

See `docs/security/` and the SDK's `AUTHENTICATION` documentation for the core
authentication workflow and trust model.
