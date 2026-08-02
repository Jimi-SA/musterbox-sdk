# ADR-059: Godot Adapter API Surface

## Status

Accepted

## Context

Godot 4 developers interact with native extensions through GDScript or C#. The Godot adapter must expose the MusterBox SDK functionality in a way that feels natural for Godot developers — using nodes, signals, resources, and autoload singletons rather than raw function calls.

The API surface must cover:
- SDK initialization, start, and shutdown
- Configuration management
- Session authentication and logout
- Event submission
- Diagnostics and status queries
- Signal-based event delivery

## Decision

We expose three Godot-facing API entry points, following Godot conventions:

### 1. `MusterBoxNode` (Node)

The primary SDK node. Users add it to a scene or instantiate it programmatically.

```gdscript
# Basic usage
var musterbox = MusterBoxNode.new()
musterbox.config_path = "res://musterbox.toml"
add_child(musterbox)
musterbox.start()
```

Exposed methods (via `#[func]`):
- `start() -> bool` — Initialize and start the SDK
- `shutdown() -> void` — Graceful shutdown
- `authenticate(token: String) -> bool` — Session authentication
- `logout() -> void` — Clear session
- `submit_event(kind: String, payload: Dictionary) -> String` — Submit event, returns event ID
- `get_status() -> Dictionary` — SDK status
- `get_diagnostics() -> Dictionary` — Diagnostic information

Signals (via `#[signal]`):
- `sdk_ready` — Emitted after successful start
- `sdk_stopped` — Emitted after shutdown
- `sdk_error(code: int, message: String)` — Emitted on SDK error
- `authenticated` — Emitted after successful authentication
- `authentication_failed(reason: String)` — Emitted on auth failure
- `event_submitted(event_id: String)` — Emitted after event is submitted
- `event_failed(event_id: String, error: String)` — Emitted on event failure

### 2. `MusterBoxConfigResource` (Resource)

A Godot Resource for configuration. Can be created in the inspector or loaded from a `.toml` or `.res` file.

```gdscript
var config = MusterBoxConfigResource.new()
config.game_id = "my-game"
config.environment = "sandbox"
config.log_level = "debug"
```

Exported properties for inspector editing:
- `game_id: String`
- `display_name: String`
- `environment: String` (enum: sandbox, staging, production)
- `log_level: String` (enum: trace, debug, info, warn, error)
- `offline_buffering: bool`
- `event_queue_capacity: int`
- `request_timeout_ms: int`
- `connect_timeout_ms: int`

### 3. `MusterBox` Autoload Singleton

For quick access without manual node setup. Registered as an autoload in the plugin's `plugin.cfg`.

```gdscript
# Access anywhere in the project
MusterBox.start()
MusterBox.submit_event("game.start", {"level": "tutorial"})
```

Provides the same methods as `MusterBoxNode` but as a global singleton. Internally creates and manages a `MusterBoxNode` instance.

### Serialization

- All Dictionary-based payloads use Godot's native `Dictionary` type, which maps to Rust's `HashMap<String, Variant>` via `gdext`.
- Complex types are serialized as JSON strings within Dictionary values, matching the `musterbox-protocol` envelope format.
- Signal arguments use Godot's native types (String, int, bool, Dictionary) for natural GDScript consumption.

## Consequences

### Positive

- **Natural Godot patterns** — Node, Resource, and Autoload are familiar to all Godot developers.
- **Signal-based events** — Godot's signal system provides decoupled, familiar event handling.
- **Inspector support** — `MusterBoxConfigResource` can be configured in the Godot editor UI.
- **Zero boilerplate** — The autoload singleton works without any scene setup.

### Negative

- **API duplication** — Three entry points means maintaining three sets of method signatures.
- **Godot version coupling** — Signal and property declarations must match `gdext` expectations.
- **Dictionary overhead** — Serialization between Godot Dictionary and Rust JSON adds small runtime cost.

### Risks

- The autoload singleton may conflict with other autoloads or custom project setups.
- Users may misuse signals as synchronous callbacks; documentation must emphasize async patterns.
- Resource serialization format changes between Godot 4.x minor versions may break config files.
