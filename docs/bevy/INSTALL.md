# MusterBox Bevy Adapter — Installation

## Requirements

- **Rust toolchain ≥ 1.95.0** (Bevy 0.19 MSRV). `cargo --version` will confirm.
- **Bevy 0.19.x** (resolved by the adapter's `bevy_app` / `bevy_ecs` /
  `bevy_ecs_macros` = `0.19` dependencies).
- Native desktop target. The Bevy web (`wasm32`) target is **out of scope** for
  `musterbox-bevy` 1.0.0 (ADR-091) — see the Known Limitations in the release
  notes.

## Add the dependency

The adapter is a workspace member, so a path dependency keeps it in sync with
the certified core crates:

```toml
[dependencies]
musterbox-bevy = { path = "../musterbox-sdk/adapters/bevy" }
```

To consume the published crate instead:

```toml
[dependencies]
musterbox-bevy = "1.0"
```

The adapter re-exports the core configuration types it needs through its
`prelude`, so a game does **not** need to add `musterbox-config` directly:

```rust
use musterbox_bevy::prelude::*;
```

## Minimum viable app

```rust,no_run
use bevy_app::App;
use musterbox_bevy::prelude::*;
use musterbox_config::ValidationMode;

fn main() {
    let raw = MusterBoxConfig::from_json_str(
        r#"{"schema_version":1,"game":{"game_id":"my-game","display_name":"My Game","environment":"sandbox"}}"#,
    )
    .expect("valid config json");

    let plugin = MusterBoxPlugin::new(UnvalidatedConfig::new(raw), ValidationMode::Standard)
        .expect("configuration validates");

    App::new().add_plugins(plugin).run();
}
```

The plugin starts the SDK during the first `Startup` pass and shuts it down
gracefully on app exit.

## Verify the install

```console
$ cargo check
$ cargo test
```

Both commands pass with no warnings. If your project's MSRV is below 1.95.0,
Bevy 0.19 cannot build; raise the toolchain or pin an older Bevy line (not
supported by this adapter).
