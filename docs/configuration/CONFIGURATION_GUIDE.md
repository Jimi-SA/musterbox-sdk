# MusterBox SDK Configuration Guide

## Quick Start

Create a `musterbox.toml` in your project root:

```toml
schema_version = 1

[game]
game_id = "my-awesome-game"
display_name = "My Awesome Game"
environment = "sandbox"
```

This is a valid minimal configuration. All other fields use sensible defaults.

## Configuration Sections

### `[game]` — Game Identity (Required)

| Field | Type | Default | Description |
|-------|------|---------|-------------|
| `game_id` | string | — | Public game identifier (required, alphanumeric + hyphens/underscores, max 128 chars) |
| `display_name` | string | `""` | Human-readable game name |
| `environment` | enum | `"sandbox"` | Deployment environment: `local`, `sandbox`, `staging`, `production` |

### `[sdk]` — Runtime Settings

| Field | Type | Default | Description |
|-------|------|---------|-------------|
| `log_level` | enum | `"info"` | Log level: `off`, `error`, `warn`, `info`, `debug`, `trace` |
| `offline_buffering` | bool | `true` | Buffer events when offline |
| `event_queue_capacity` | u32 | `1000` | Maximum events in the in-memory queue |
| `shutdown_timeout_ms` | u64 | `5000` | Graceful shutdown timeout in milliseconds |

### `[auth]` — Authentication Settings

| Field | Type | Default | Description |
|-------|------|---------|-------------|
| `base_url_override` | string | `null` | Override the backend auth API base URL (e.g. `https://api.musterbox.com/api/v1`) |
| `device_id` | string | `null` | Device identifier sent with login/refresh/logout requests |
| `device_name` | string | `null` | Human-readable device name |
| `device_os` | string | `null` | Device OS description |
| `location` | string | `null` | Location sent with login requests |
| `one_click` | bool | `false` | Request a persistent (offline) refresh token |
| `clock_skew_grace_ms` | u64 | `30000` | Clock-skew grace for token expiry derivation, in milliseconds |

### `[session]` — Session Security Settings

| Field | Type | Default | Description |
|-------|------|---------|-------------|
| `token_refresh_threshold_percent` | u8 | `75` | Percent of token lifetime before refresh is triggered |
| `credential_store_type` | string | `"in_memory"` | Credential store to use |

### `[websocket]` — WebSocket Connection Settings

| Field | Type | Default | Description |
|-------|------|---------|-------------|
| `url_override` | string | `null` | Override the default WebSocket URL |
| `wallet_url_override` | string | `null` | Override the wallet real-time balance WebSocket URL |
| `connect_timeout_ms` | u64 | `10000` | Connection establishment timeout |
| `heartbeat_interval_ms` | u64 | `30000` | Interval between heartbeat pings |
| `heartbeat_timeout_ms` | u64 | `10000` | Timeout for heartbeat response |
| `max_missed_heartbeats` | u32 | `3` | Maximum missed heartbeats before disconnect |
| `reconnect_delay_ms` | u64 | `1000` | Delay between reconnection attempts |
| `max_reconnect_attempts` | u32 | `5` | Maximum reconnection attempts before giving up |
| `resume_lifetime_secs` | u64 | `300` | Duration after which a resume token expires |

### `[transport]` — Network Policy

| Field | Type | Default | Description |
|-------|------|---------|-------------|
| `request_timeout_ms` | u64 | `10000` | Per-request timeout in milliseconds |
| `connect_timeout_ms` | u64 | `10000` | Connection establishment timeout |
| `max_retry_attempts` | u32 | `5` | Maximum retry attempts per operation |
| `retry_base_delay_ms` | u64 | `500` | Base delay between retries |
| `retry_max_delay_ms` | u64 | `30000` | Maximum delay between retries |

### `[events]` — Event Pipeline

| Field | Type | Default | Description |
|-------|------|---------|-------------|
| `batch_size` | u32 | `25` | Events to batch before flushing |
| `flush_interval_ms` | u64 | `1000` | Interval between flushes |
| `max_event_size_bytes` | u32 | `65536` | Maximum size of a single event |

### `[diagnostics]` — Diagnostic Configuration

| Field | Type | Default | Description |
|-------|------|---------|-------------|
| `enabled` | bool | `true` | Whether diagnostics are enabled |
| `include_platform_info` | bool | `true` | Include platform information |
| `include_engine_info` | bool | `true` | Include engine information |

## Validation

Configuration is validated in four stages:
1. **Structure** — Required sections exist
2. **Semantic** — Value ranges and consistency
3. **Security** — Secret detection and unsafe configs
4. **Compatibility** — Schema version and unknown fields

Use `musterbox config validate` to check your configuration.

## JSON Schema

Generate a JSON Schema for IDE autocompletion:

```bash
musterbox config schema > musterbox-config.schema.json
```

## Environment Profiles

See `examples/configs/` for ready-to-use profiles:
- `minimal.musterbox.toml` — Bare minimum
- `local-dev.musterbox.toml` — Local development
- `sandbox.musterbox.toml` — Developer testing
- `staging.musterbox.toml` — Pre-production
- `production-safe.musterbox.toml` — Live integration
- `complete.musterbox.toml` — All fields explicitly set
