# MusterBox Bevy Adapter — Configuration

## Who validates

The adapter **never validates, defaults, or enriches** configuration. You build
a `MusterBoxConfig` and hand it to `MusterBoxPlugin::new`, which validates it
**exactly once** through the certified `musterbox-config` crate
(`UnvalidatedConfig::validate`). Validation diagnostics surface as
`MusterBoxAdapterError::InvalidConfig` with the core's `MBX-CONFIG-###` codes
inlined.

```rust
use musterbox_config::{MusterBoxConfig, UnvalidatedConfig, ValidationMode};

let raw = MusterBoxConfig::from_json_str(
    r#"{"schema_version":1,"game":{"game_id":"my-game","display_name":"My Game","environment":"sandbox"}}"#,
)?;

let plugin = MusterBoxPlugin::new(UnvalidatedConfig::new(raw), ValidationMode::Standard)?;
```

## The config schema

The root `MusterBoxConfig` (config crate, `config_schema_version` 1) has one
mandatory section, `game`, plus `schema_version`. Every other section fills
from certified defaults when omitted (`#[serde(default)]`):

| Section | Notable fields (defaults in parens) |
|---|---|
| `game` *(required)* | `game_id` (non-empty, required), `display_name`, `environment` (`local`/`sandbox`/`staging`/`production`) |
| `sdk` | `log_level`, `offline_buffering` (true), `event_queue_capacity` (256), `shutdown_timeout_ms` (5000) |
| `events` | `batch_size`, `flush_interval_ms`, `max_event_size_bytes` (65536) |
| `transport` | `request_timeout_ms` (10000), `connect_timeout_ms`, `max_retry_attempts`, `retry_base_delay_ms`, `retry_max_delay_ms`, `base_url_override` |
| `websocket` | `url_override`, `wallet_url_override`, `connect_timeout_ms`, `heartbeat_interval_ms`, `heartbeat_timeout_ms`, `max_missed_heartbeats`, `reconnect_delay_ms`, `max_reconnect_attempts`, `resume_lifetime_secs` |
| `session` | `token_refresh_threshold_percent` (80), `credential_store_type` (`in_memory`) |
| `auth` | `base_url_override`, `device_id/name/os`, `location`, `one_click`, `clock_skew_grace_ms` |
| `diagnostics` | `enabled`, `include_platform_info`, `include_engine_info` |

The full field reference lives in `docs/configuration/CONFIGURATION_GUIDE.md`
(same schema the SDK core consumes).

## Validation modes

| Mode | Behavior |
|---|---|
| `Standard` | Structural checks + error-level policy rules |
| `Strict` | Adds warning-as-policy checks |

Choose deliberately; the adapter does not interpret the mode, it delegates it.

## Build a config from a file

`MusterBoxConfig::from_json_str` / `from_toml_str` parse a config file
(`schema_version` + `game` required). A common game bootstrap:

```rust
let text = std::fs::read_to_string("musterbox.json")?;
let raw = MusterBoxConfig::from_json_str(&text)?;
let plugin = MusterBoxPlugin::new(UnvalidatedConfig::new(raw), ValidationMode::Standard)?;
```

## Environment guidance

- `local` — testkit / mock server (`localhost:4100`); default URL overrides.
- `sandbox` — developer testing.
- `staging` — controlled pre-production.
- `production` — live traffic; supply `transport` / `websocket` URL overrides
  from your backend deployment (see `DEPLOYMENT.md`).

The validated config stays available at runtime via
`MusterBoxConfigResource` for any system that needs it.
