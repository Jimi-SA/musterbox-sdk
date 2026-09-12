# MusterBox Bevy Adapter — API Reference

Version 1.0.0 · Bevy 0.19 · `crate = musterbox_bevy`

All public types are re-exported from the `prelude`, together with the core
configuration types the adapter needs. The adapter's **only** contract is the
relay: every call below delegates to the certified `musterbox-sdk` /
`musterbox-config` / `musterbox-runtime` crates.

---

## Plugin

### `MusterBoxPlugin::new(config: UnvalidatedConfig, mode: ValidationMode) -> Result<Self, MusterBoxAdapterError>`

Validates the unvalidated config via the certified config crate. Fails with
`MusterBoxAdapterError::InvalidConfig` (joined core diagnostics) on invalid
input. Config validation happens exactly once, here.

### `MusterBoxPlugin::from_validated(config: ValidatedConfig) -> Self`

Skips validation for callers who already hold a `ValidatedConfig`.

### `MusterBoxPlugin::with_options(self, options: MusterBoxPluginOptions) -> Self`

Overrides per-frame behavior (builder-style). Chain after construction.

### `MusterBoxPluginOptions`

| Field | Default | Meaning |
|---|---|---|
| `max_events_per_frame` | `128` | Bounded SDK events drained per `Update` |
| `tick_budget` | `TickBudget::default()` | Core-owned manual-mode tick budget |
| `shutdown_mode` | `ShutdownMode::Graceful` | Shutdown mode used on app exit |

---

## Resources

### `MusterBoxSdkResource` (`Option<Arc<MusterBoxSdk>>`)

The live SDK handle. `None` before `Startup` and after shutdown. `sdk()`
returns `Option<&Arc<MusterBoxSdk>>`.

### `MusterBoxState` (`pub MusterBoxStateValue`)

Frame-fresh mirror of the core lifecycle.

| Value | Meaning |
|---|---|
| `Uninitialized` | SDK not yet initialized |
| `Running` | Core `Running` or `Degraded` |
| `Stopped` | Core `Stopped` |
| `Failed` | Core `Failed` (startup error is logged) |

### `MusterBoxSessionResource` (`pub SessionStatus`)

Frame-fresh mirror of `session_status()` (`authenticated`, `has_valid_token`,
`game_id`, `session_id`).

### `MusterBoxConfigResource` (`pub ValidatedConfig`)

The validated configuration, readable by game systems.

### `MusterBoxCommands`

Queue of commands dispatched on the next `Update`:

| Method | Core call |
|---|---|
| `submit_event(event_type, payload: Vec<u8>)` | `submit_event` |
| `authenticate(identifier, password)` | `authenticate` (engine-safe, blocking) |
| `refresh_session()` | `refresh_session` |
| `logout()` | `logout` |
| `start_wallet_stream(access_token: Option<String>)` | `start_wallet_stream` |
| `stop_wallet_stream()` | `stop_wallet_stream` |
| `len()` / `is_empty()` | — |

### `MusterBoxPurchaseResource` (`Option<Arc<PurchaseClient>>`)

The session-backed purchase client from the core (`sdk.purchase_client()`),
populated at startup. `client()` returns `Option<&Arc<PurchaseClient>>`. The
adapter never sees a bearer token — the client reads it from the SDK session.

### `MusterBoxPurchaseCommands`

Queue of purchase commands dispatched on the next `Update` by
`musterbox_purchase_dispatch`:

| Method | Core call |
|---|---|
| `mint_pin_session(request: MintRequest)` | `PurchaseClient::mint_pin_session` (blocking) |
| `verify_pin(&PinSession, pin, request: VerifyRequest)` | `PurchaseClient::verify_pin` (blocking) |
| `report_security_event(event_type, details: Value)` | `PurchaseClient::report_security_event` (blocking) |
| `len()` / `is_empty()` | — |

`MintRequest::new(item_id, amount, purchase_id)` and
`VerifyRequest::new(amount, destination_address, idempotency_key)` are
core-owned request types re-exported from the `prelude`.

### `MusterBoxRuntimeStatus`

Frame-fresh adapter runtime snapshot: `lifecycle`, `max_events_per_frame`,
`tick_budget`, `shutdown_mode`, `pipeline_status`, `queue_depth`,
`event_queue_depth`, `uptime_ms`. Options are the adapter's own; every status
field is a projection of core `SdkStatus`.

### `MusterBoxDiagnostics`

Frame-fresh health snapshot: `sdk_version` (core `SDK_VERSION`), `lifecycle`,
`session_authenticated`, `has_valid_token`, `environment:
Option<EnvironmentCheckResult>`, `pipeline_status`, `queue_depth`,
`event_queue_depth`, `uptime_ms`. `environment` is the core's
`check_environment_integrity()` result, cached after the startup probe;
`refresh_environment()` re-probes on demand. No integrity logic is
reimplemented.

---

## Components

### `MusterBoxPinSession(pub PinSession)`

Attaches a core-minted one-time PIN session to an entity (e.g. a purchase-modal
entity) so the game can drive the verify step. `.session()` borrows the
core-owned session.

### `MusterBoxSdkAware`

Marker component for entities that opt in to SDK awareness (pure intent; the
adapter never queries it).

---

## Messages (Bevy 0.19 message API)

### `MusterBoxEvent(pub SdkEvent)`

Forwarded verbatim from the core. Accessors (classification only, no
reinterpretation):

| Method | Returns |
|---|---|
| `kind()` | `MusterBoxEventKind` (`Lifecycle` / `Session` / `Pipeline` / `Protocol`) |
| `tag()` | `Option<&str>` — `sdk-started`, `session-opened`, `batch-flushed`, … |
| `timestamp_ms()` | `u64` core timestamp |
| `payload()` | `serde_json::Value` serialized from core fields |

### `MusterBoxCommandOutcome`

One per dispatched command: `command: &'static str`, `success: bool`,
`code: Option<MusterBoxErrorCode>` (`MBX-SDK-###` / `MBX-SESSION-###` on
failure), `message`.

### `MusterBoxAuthResult`

One per dispatched auth command (`authenticate` / `refresh_session` / `logout`),
derived from the same single core call as the generic outcome:

| Variant | Meaning |
|---|---|
| `Authenticated` | `authenticate` succeeded |
| `Refresh { refreshed }` | `refresh_session` returned; false = fresh/absent session |
| `LoggedOut` | `logout` succeeded (local clear authoritative) |
| `Failed { action, code, message }` | Core error with canonical `MBX-###` code |

### `MusterBoxPurchaseEvent`

One per dispatched purchase command, mirroring the core's pre-flight / verify
contracts:

| Variant | Core source |
|---|---|
| `PreflightReady { session: PinSession }` | `PurchasePreflight::Ready` |
| `PreflightBlocked { level, risks }` | `PurchasePreflight::Blocked` |
| `VerifyValid { payload: Value }` | `PinVerifyOutcome::Valid` |
| `VerifyWrongPin { locked, attempts }` | `PinVerifyOutcome::WrongPin` |
| `VerifyFailed { code, message }` | `PinVerifyOutcome::Failed` |
| `SecurityEventReported { event_type }` | `report_security_event` (202) |
| `Failed { command, code, message }` | `SdkError` before a business outcome |

### `MusterBoxErrorCode(pub &'static str)`

The canonical core code string. Display-able.

---

## Errors

`MusterBoxAdapterError`:

| Variant | Source | Code |
|---|---|---|
| `InvalidConfig { message }` | config validation | core `MBX-CONFIG-###` diagnostics |
| `Sdk(#[from] SdkError)` | any SDK operation | core `MBX-SDK-###` |

The adapter adds no error vocabulary of its own.
