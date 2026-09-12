# MusterBox Unreal — Configuration

The Unreal adapter does **not** validate or interpret configuration — it passes
the config JSON verbatim to the SDK's `musterbox_create` (via `Initialize`).
The SDK owns schema validation, defaults, fingerprinting, redaction, and
versioning (see `docs/configuration/CONFIGURATION_GUIDE.md`). A config with an
invalid `schema_version` or missing `game.game_id` fails in `musterbox_create`
and is surfaced via `OnError` — never silently accepted.

## Passing config to the SDK

Two equivalent ways:

### 1. Inline JSON (C++)

```cpp
const FString Config = TEXT("{\"schema_version\":1,\"game\":{\"game_id\":\"my-game\",\"environment\":\"sandbox\"}}");
MusterBox->Initialize(Config);
```

### 2. Load from file (Blueprint / C++)

```cpp
FString ConfigJson;
FString Error;
if (UMusterBoxFunctionLibrary::LoadConfigFromFile(TEXT("Config/MusterBox.json"), ConfigJson, Error))
{
    MusterBox->Initialize(ConfigJson);
}
else
{
    UE_LOG(LogTemp, Error, TEXT("config load failed: %s"), *Error);
}
```

Blueprint: `Load Config From File` (function library) → `Initialize`.

`LoadConfigFromFile` is pure file I/O. It does not validate; the SDK does.

## Minimal valid config

```json
{
  "schema_version": 1,
  "game": {
    "game_id": "my-awesome-game",
    "environment": "sandbox"
  }
}
```

- `schema_version` (int, required) — config schema version.
- `game.game_id` (string, required) — public game identifier
  (alphanumeric + hyphens/underscores, max 128 chars).
- `game.environment` (enum, default `sandbox`) — `local`, `sandbox`,
  `staging`, or `production`.

Everything else uses SDK defaults.

## Configuration sections (owned by the SDK)

| Section | Purpose | Notable fields |
|---|---|---|
| `[game]` | Game identity | `game_id` (required), `environment`, `display_name` |
| `[sdk]` | Runtime behavior | `log_level`, `offline_buffering`, `event_queue_capacity`, `shutdown_timeout_ms` |
| `[auth]` | Auth request metadata | `device_id`, `device_name`, `one_click`, `clock_skew_grace_ms` |
| `[session]` | Session security | `token_refresh_threshold_percent`, `credential_store_type` |
| `[websocket]` | Real-time connections | `url_override`, `heartbeat_*`, `reconnect_*`, `resume_lifetime_secs` |
| `[transport]` | Network policy | `request_timeout_ms`, `max_retry_attempts`, `retry_base_delay_ms`, `retry_max_delay_ms` |
| `[events]` | Event pipeline | `batch_size`, `flush_interval_ms`, `max_event_size_bytes` |
| `[diagnostics]` | Diagnostics | sampling/verbosity knobs |

The adapter forwards the JSON as-is (single string through `musterbox_create`).
Full field documentation: `docs/configuration/CONFIGURATION_GUIDE.md`.

> **Note on JSON vs TOML:** the C ABI consumes **JSON** config. Author it as
> JSON in Unreal (`LoadConfigFromFile` reads a `.json` file). The repository's
> TOML examples (`musterbox.toml`) are for the Rust/CLI surfaces.

## Security

- Config is validated, fingerprinted, and redacted by the SDK — the adapter
  never reads secrets from it and never logs it (ADR-082/083).
- Do **not** embed production credentials or bearer tokens in config; the SDK
  owns credential material and keeps it out of Unreal.
- `environment: "production"` only after backend approval; use `sandbox` while
  developing (see `docs/operations/PRODUCTION_READINESS.md`).

## Engine version

The plugin requires **UE 5.3+** (`MinimumEngineVersion 5.3.0` in
`MusterBox.uplugin`; validated in `MusterBox.Build.cs`). UE 5.2 is not
supported. Current target is UE 5.4.

## See also

- `docs/configuration/CONFIGURATION_GUIDE.md` — full schema + defaults.
- `docs/configuration/CONFIGURATION_ERROR_CODES.md` — config validation codes
  (surface via `OnError`).
- `docs/unreal/QUICKSTART.md` — end-to-end lifecycle.
- `docs/unreal/INSTALL.md` — plugin + native library installation.
