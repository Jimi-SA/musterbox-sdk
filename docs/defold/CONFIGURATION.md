# MusterBox Defold — Configuration

`musterbox.create` accepts either a config **table** (encoded to JSON) or a raw
**JSON string**. The adapter validates the certified top-level shape and then
forwards every field verbatim to the SDK — all semantic fields are owned by the
SDK core (`docs/configuration/CONFIGURATION_GUIDE.md`).

## Certified shape (required)

The SDK accepts **only** the certified config shape. A legacy top-level
`game_id` layout is rejected with an actionable error:

```lua
local ok, err = musterbox.create({
    schema_version = 1,                 -- required, must be 1
    game = {
        game_id = "your-game-id",       -- required, non-empty string
    },
})
```

`game.game_id` is a **public** game identifier (never a secret).

## All documented sections

```lua
musterbox.create({
    schema_version = 1,
    game = {
        game_id = "your-game-id",
        display_name = "My Game",       -- optional, human-readable name
        environment = "sandbox",        -- "local" | "sandbox" | "staging" | "production"
    },

    sdk = {
        log_level = "info",             -- off/error/warn/info/debug/trace
        offline_buffering = true,       -- buffer events while offline
        event_queue_capacity = 1000,
        shutdown_timeout_ms = 5000,
    },
    session = {
        token_refresh_threshold_percent = 80,
        credential_store_type = "in_memory",
    },
    auth = {
        -- base_url_override, device_id, device_name, device_os, location,
        -- one_click, clock_skew_grace_ms
    },
    websocket = {
        -- url_override, connect_timeout_ms, heartbeat_interval_ms,
        -- heartbeat_timeout_ms, max_missed_heartbeats, reconnect_delay_ms,
        -- max_reconnect_attempts, resume_lifetime_secs
    },
    transport = {
        -- request_timeout_ms, connect_timeout_ms, max_retry_attempts,
        -- retry_base_delay_ms, retry_max_delay_ms
    },
    events = {
        batch_size = 25,
        flush_interval_ms = 1000,
        max_event_size_bytes = 65536,
    },
    diagnostics = {
        enabled = true,
        include_platform_info = true,
        include_engine_info = true,
    },
})
```

Defaults, validation rules and security policy live in the SDK config guide.
The adapter validates only the top-level certified shape (`schema_version` and
`game.game_id`); invalid config is surfaced as a `create` failure with an
actionable error.

## Config-as-string

```lua
local ok, err = musterbox.create('{"schema_version":1,"game":{"game_id":"your-game-id"}}')
```

## Notes

- Config strings are decoded, validated against the certified shape, and
  re-encoded before forwarding (the adapter never modifies field semantics).
- The root config object rejects unknown top-level fields
  (`additionalProperties: false`); keep optional tuning fields under their
  documented section.
- Do not place secrets in config beyond what the SDK requires; see
  `docs/security/CREDENTIAL_SECURITY.md` for the credential policy.
