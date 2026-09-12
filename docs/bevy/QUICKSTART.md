# MusterBox Bevy Adapter — Quickstart

This guide assumes Bevy 0.19 and Rust ≥ 1.95.0 (see `INSTALL.md`).

## 1. Configure

Build a `MusterBoxConfig`. The config crate's JSON parser fills every
non-game section with certified defaults; validation is delegated to the core
(`UnvalidatedConfig::validate`), never to the adapter:

```rust
use musterbox_config::{MusterBoxConfig, UnvalidatedConfig, ValidationMode};
use musterbox_bevy::MusterBoxPlugin;

let raw = MusterBoxConfig::from_json_str(
    r#"{"schema_version":1,"game":{"game_id":"my-game","display_name":"My Game","environment":"sandbox"}}"#,
)?;

let plugin = MusterBoxPlugin::new(UnvalidatedConfig::new(raw), ValidationMode::Standard)?;
```

Set `environment` to `"production"` for live traffic and provide the backend
URLs in the `transport` / `websocket` sections (see `docs/bevy/CONFIGURATION.md`).

## 2. Add the plugin

```rust
use bevy_app::App;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // ...build `plugin` as above...
    let mut app = App::new();
    app.add_plugins(plugin);
    app.run();
    Ok(())
}
```

The `Startup` system initializes and starts the SDK; the `Last` system shuts it
down when the app exits.

## 3. Read lifecycle state

`MusterBoxState` mirrors the core lifecycle every frame:

```rust
use bevy_ecs::prelude::*;
use musterbox_bevy::prelude::*;

fn watch_sdk(state: Res<MusterBoxState>) {
    match state.0 {
        MusterBoxStateValue::Running => info!("SDK running"),
        MusterBoxStateValue::Failed => error!("SDK failed"),
        _ => {}
    }
}
```

## 4. React to SDK events

SDK events arrive as `MusterBoxEvent` messages. Bevy 0.19 uses the message API,
so read them with `MessageReader`:

```rust
use bevy_ecs::prelude::*;
use musterbox_bevy::prelude::*;

fn on_sdk_events(mut events: MessageReader<MusterBoxEvent>) {
    for event in events.read() {
        match event.tag() {
            Some("sdk-started") => info!("SDK started"),
            Some("session-opened") => info!("session opened"),
            Some(tag) => debug!("SDK event: {tag}"),
            None => {}
        }
    }
}
```

## 5. Authenticate

Issue commands through the `MusterBoxCommands` resource; they are dispatched on
the next `Update`:

```rust
fn login(mut commands: ResMut<MusterBoxCommands>) {
    commands.authenticate("player@example.com", "hunter2");
}
```

One `MusterBoxCommandOutcome` message is emitted per command:

```rust
fn on_login_outcome(mut outcomes: MessageReader<MusterBoxCommandOutcome>) {
    for outcome in outcomes.read() {
        if outcome.success {
            info!("{} ok", outcome.command);
        } else if let Some(code) = outcome.code {
            warn!("{} failed with {}", outcome.command, code);
        }
    }
}
```

## 6. Submit an event

```rust
fn report_purchase(mut commands: ResMut<MusterBoxCommands>) {
    commands.submit_event("purchase", r#"{"item":"sword"}"#.as_bytes().to_vec());
}
```

## 7. Example

A complete, runnable example lives in the adapter crate:

```console
$ cargo run -p musterbox-bevy --example basic
```

It initializes the SDK, waits for `sdk-started`, submits a demo event, and
exits cleanly. See also `examples/bevy-basic/README.md`.
