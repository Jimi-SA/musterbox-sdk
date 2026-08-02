# MusterBox SDK for Godot 4 — Quickstart

## Prerequisites

- Godot Engine 4.2 or later (GDExtension API)
- A compiled MusterBox Rust GDExtension library (see `adapters/godot/rust/`)
- Platform: macOS, Windows, Linux, Android, or iOS

## Installation

1. **Copy the addon** — Copy `addons/musterbox/` (including the `.gdextension` file) into your Godot project's `addons/` directory.

2. **Compile the Rust library** (if not prebuilt):
   ```
   cd adapters/godot/rust
   cargo build
   ```
   This produces `libmusterbox_godot.dylib` (or `.so`/`.dll`) under `rust/target/debug/`.

3. **Place the library** — For development you can symlink or copy the library to `res://bin/libmusterbox_godot.{ext}`, or adjust the paths in `musterbox.gdextension` to point at your build output:
   ```
   [libraries]
   macos.debug = "res://../rust/target/debug/libmusterbox_godot.dylib"
   ```

4. **Enable the plugin** — Open **Project → Project Settings → Plugins** and enable "MusterBox SDK".

5. **Restart the project** — The `MusterBox` autoload singleton will be available after restart.

## Minimal Code Example

```gdscript
func _ready():
    MusterBox.initialize()
    MusterBox.start()
    var payload = "{\"score\": 100}".to_utf8_buffer()
    MusterBox.submit_event("game.score", payload)
    MusterBox.shutdown()
```

## Configuration

Configure the SDK via `MusterBoxConfigResource`:

```gdscript
var config = MusterBoxConfigResource.new()
config.api_endpoint = "https://api.musterbox.dev/v1"
config.game_id = "my-game"
config.environment = "production"
MusterBox.initialize()
```

## Initialization and Shutdown

SDK lifecycle follows this order:

1. `MusterBox.initialize()` — Load config, set up internals.
2. `MusterBox.start()` — Begin processing (network, timers, etc.).
3. *(use the SDK)*
4. `MusterBox.shutdown()` — Graceful teardown.

## Event Submission

```gdscript
var payload = "{\"key\": \"value\"}".to_utf8_buffer()
var event_id = MusterBox.submit_event("custom.event_type", payload)
if event_id.is_empty():
    print("Event submission failed")
```

## Receiving Events

Connect to autoload signals:

```gdscript
MusterBox.connect("event_received", Callable(self, "_on_event"))
MusterBox.connect("sdk_error", Callable(self, "_on_error"))
```

## Important Notes

- **Thread safety** — The Rust GDExtension runs SDK logic in a background thread. All calls from GDScript are marshalled to the main thread. Do not access internal SDK state from `_thread` functions.
- **Polling** — The autoload automatically polls for SDK events each frame. You can disable this with `MusterBox._auto_poll = false` and call `MusterBox.poll_events()` manually.
- **macOS codesign** — If the library fails to load on macOS, remove the quarantine attribute: `xattr -dr com.apple.quarantine libmusterbox_godot.dylib`.
