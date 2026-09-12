# MusterBox SDK — Godot 4 API Reference

- [MusterBoxNode](#musterboxnode)
- [MusterBoxConfigResource](#musterboxconfigresource)
- [MusterBoxEvent](#musterboxevent)
- [MusterBoxSession](#musterboxsession)
- [MusterBoxSessionStatus](#musterboxsessionstatus)
- [MusterBoxError](#musterboxerror)
- [MusterBoxEditorPlugin](#musterboxeditorplugin)
- [MusterBox (Autoload Singleton)](#musterbox-autoload-singleton)

---

## MusterBoxNode

The core GDExtension node. All SDK operations go through this class.

### Signals

| Signal | Arguments | Description |
|--------|-----------|-------------|
| `sdk_initialized` | — | Fired after `initialize()` completes successfully. |
| `sdk_started` | — | Fired after `start()` completes. |
| `sdk_stopped` | — | Fired after `shutdown()` completes. |
| `sdk_error(code: int, message: String)` | Error code, human-readable message | Fired on internal SDK errors. |
| `event_received(event_type: String, payload: PackedByteArray, timestamp_ms: int)` | Event type string, raw payload bytes, timestamp | Fired when the SDK receives an event from the server. |
| `session_changed(authenticated: bool)` | New authentication state | Fired when session authentication state changes. |

### Properties

| Property | Type | Description |
|----------|------|-------------|
| `config_resource` | MusterBoxConfigResource | SDK configuration. Must be set before `initialize()`. |
| `auto_poll` | bool | Enable automatic event polling in `_process`. Default: `true`. |
| `poll_max` | int | Maximum events to poll per frame. Default: `10`. |

### Methods

| Method | Returns | Description |
|--------|---------|-------------|
| `initialize() -> int` | `int` | Initialize the SDK. Returns `0` on success, non-zero on error. |
| `start() -> int` | `int` | Start SDK processing. Returns `0` on success. |
| `shutdown(mode: int = 0) -> int` | `int` | Shut down the SDK. `mode`: 0=graceful, 1=force. |
| `submit_event(event_type: String, payload: PackedByteArray) -> String` | `String` | Submit an event. Returns event ID string, or empty on failure. |
| `poll_events(max_count: int = 10) -> Array` | `Array` of `MusterBoxEvent` | Poll pending events from the SDK. |
| `authenticate(identifier: String, password: String) -> int` | `int` | Authenticate a player session. Returns `0` on success. |
| `logout() -> int` | `int` | Log out the current session. Returns `0` on success. |
| `refresh_session() -> int` | `int` | Request a session-token refresh. Returns `0` on success (never fabricates success). |
| `get_status() -> Dictionary` | `Dictionary` | Get current SDK status (lifecycle, session, uptime). |
| `get_session_status() -> Dictionary` | `Dictionary` | Get detailed session status. |
| `tick(budget_usec: int = 5000) -> Dictionary` | `Dictionary` | Run one SDK tick with a time budget in microseconds. |
| `get_diagnostics() -> Dictionary` | `Dictionary` | Get diagnostic information (memory, thread stats, etc.). |
| `get_version() -> Dictionary` | `Dictionary` | Get version information (SDK version, API version, build). |

---

## MusterBoxConfigResource

A `Resource` that holds SDK configuration.

### Properties

| Property | Type | Description |
|----------|------|-------------|
| `api_endpoint` | String | Base URL for the MusterBox API. |
| `game_id` | String | Unique identifier for the game. |
| `environment` | String | Environment name (`"development"`, `"staging"`, `"production"`). |
| `api_key` | String | Optional API key for server-side authentication. |
| `storage_path` | String | Custom path for SDK storage data. |
| `log_level` | int | Log verbosity level (0=error, 1=warn, 2=info, 3=debug). |
| `max_events_per_second` | int | Rate-limit for event submission. |
| `auto_flush_interval_ms` | int | Interval for auto-flushing event queues. |
| `enable_analytics` | bool | Toggle analytics collection. |
| `enable_crash_reporting` | bool | Toggle crash report collection. |

---

## MusterBoxEvent

Represents a single event received from the SDK.

### Properties

| Property | Type | Description |
|----------|------|-------------|
| `type` | String | The event type identifier. |
| `payload` | PackedByteArray | Raw payload bytes (typically JSON). |
| `timestamp_ms` | int | Server timestamp in milliseconds. |
| `id` | String | Unique event identifier. |

---

## MusterBoxSession

Represents an SDK session.

### Properties

| Property | Type | Description |
|----------|------|-------------|
| `game_id` | String | The game identifier associated with this session. |
| `player_id` | String | Authenticated player identifier. |
| `display_name` | String | Player display name. |
| `token` | String | Session authentication token. |
| `created_at` | int | Session creation timestamp (ms). |
| `expires_at` | int | Session expiration timestamp (ms). |
| `authenticated` | bool | Whether the session is authenticated. |

---

## MusterBoxSessionStatus

Provides status information about the current session.

### Properties

| Property | Type | Description |
|----------|------|-------------|
| `authenticated` | bool | Whether there is an authenticated session. |
| `session_id` | String | Unique session identifier. |
| `player_id` | String | Authenticated player ID (empty if not authenticated). |
| `auth_method` | String | Authentication method used. |
| `auth_time_ms` | int | Timestamp of authentication. |

---

## MusterBoxError

Represents an SDK error.

### Properties

| Property | Type | Description |
|----------|------|-------------|
| `code` | int | Canonical numeric error code (mirrors the FFI `error_code`). |
| `code_string` | String | Machine-readable error code (e.g. `"MBX-SDK-008"`). |
| `message` | String | Human-readable error message. |

### Common Error Codes

Codes match the certified C-ABI error model (`musterbox_ffi`), identical across
Unity, Unreal, and Defold.

| Code | Description |
|------|-------------|
| 1 | Initialization failed |
| 2 | SDK not running |
| 3 | SDK already running |
| 4 | Invalid configuration |
| 5 | Pipeline full |
| 6 | Shutdown timeout |
| 8 | Session not authenticated |
| 9 | Event too large |
| 10 | Invalid event payload |
| 11 | Manual tick required |
| 20 | Session error |
| 30 | Protocol error |
| 99 | Internal error |

---

## MusterBoxEditorPlugin

An `EditorPlugin` that registers the MusterBox node in the Godot editor.

No user-callable methods. Automatically activated when the plugin is enabled.

---

## MusterBox (Autoload Singleton)

The autoload singleton wraps `MusterBoxNode` for convenient access from anywhere.

### Signals

Same signals as `MusterBoxNode`, re-emitted by the singleton.

| Signal | Arguments |
|--------|-----------|
| `sdk_initialized` | — |
| `sdk_started` | — |
| `sdk_stopped` | — |
| `sdk_error(code: int, message: String)` | Error code, message |
| `event_received(event_type: String, payload: PackedByteArray, timestamp_ms: int)` | Event type, payload, timestamp |
| `session_changed(authenticated: bool)` | Authenticated state |

### Methods

All methods delegate to the internal `MusterBoxNode` instance.

| Method | Returns | Description |
|--------|---------|-------------|
| `initialize(config_path: String = "")` | `int` | Initialize the SDK. Optionally load config from a path. |
| `start()` | `int` | Start SDK processing. |
| `shutdown(mode: int = 0)` | `int` | Shut down the SDK. |
| `submit_event(event_type: String, payload: PackedByteArray)` | `String` | Submit an event. |
| `poll_events(max_count: int = 10)` | `Array` | Poll events from the SDK. |
| `authenticate(identifier: String, password: String)` | `int` | Authenticate a player. |
| `logout()` | `int` | Log out the current session. |
| `refresh_session()` | `int` | Request a session-token refresh. |
| `get_status()` | `Dictionary` | Get SDK status. |
| `get_session_status()` | `Dictionary` | Get session status. |
| `tick(budget_usec: int = 5000)` | `Dictionary` | Run one tick. |
| `get_diagnostics()` | `Dictionary` | Get diagnostics. |
| `get_version()` | `Dictionary` | Get version info. |
