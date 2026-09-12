# MusterBox Bevy Adapter — Architecture

**Crate:** `musterbox-bevy` (`adapters/bevy/`) · **ADRs:** ADR-091, ADR-092 · **Version:** 1.0.0
**Bevy line:** 0.19 (native desktop targets) · **Rust MSRV:** 1.95.0

## 1. One-paragraph summary

`musterbox-bevy` is a thin, stateless ECS relay. A Bevy app constructs a
`MusterBoxConfig`, validates it through the certified `musterbox-config` crate,
and adds a `MusterBoxPlugin`. The plugin inserts resources, registers four
message channels, and schedules six systems: one `Startup` system that
initializes and starts the SDK (populating the purchase client and running the
one-time environment probe), four `Update` systems that dispatch game commands
into the core's engine-safe entry points (including purchases), tick the
manual-mode runtime, and forward SDK events into Bevy's message stream while
mirroring session/runtime/diagnostics, and one `Last` system that shuts the SDK
down on app exit. All business logic — authentication, sessions, transport,
protocol, purchases, retries, event processing, environment integrity — lives
in the certified `musterbox-sdk` core. The adapter holds no state of its own
beyond queues of pending commands and read-only projections of core status.

## 2. The binding model

Bevy is a Rust engine, so the adapter binds the **native Rust core directly** —
no FFI, no wasm bridge. This is the Rust analogue of the Unity/Unreal C-ABI
model (ADR-081 Layer 3, ADR-083): the engine adapter relays through
`musterbox-sdk`, which owns all networking and business logic.

| Seam | Component | Owner |
|---|---|---|
| Certified core | `musterbox-sdk`, `musterbox-runtime`, `musterbox-config`, `musterbox-transport`, `musterbox-session`, `musterbox-event-plane`, `musterbox-client`, … | Core crates (certified) |
| Engine adapter | `musterbox-bevy` (`adapters/bevy/`) | This crate — relay only |
| Engine | Bevy `App` / ECS | Game code |

The core's engine-safe surface (`MusterBoxSdk`) is called **synchronously on
the game thread** — exactly like `authenticate`'s contract ("callable from FFI
and engine adapters"). The manual-mode runtime requires a **per-frame `tick()`**
(ADR-021/025); the poll system performs it once per `Update`, bounding core
work with a `TickBudget`, then drains up to `MusterBoxPluginOptions::max_events_per_frame`
SDK events into a Bevy message channel.

## 3. Resources

| Resource | Contents | Writability |
|---|---|---|
| `MusterBoxConfigResource` | The `ValidatedConfig` (from the certified config crate) | Read-only |
| `MusterBoxSdkResource` | `Option<Arc<MusterBoxSdk>>` — `None` before startup / after shutdown | Internal (startup/shutdown systems) |
| `MusterBoxState` | `MusterBoxStateValue` mirror (`Uninitialized`/`Running`/`Stopped`/`Failed`) | Read-only |
| `MusterBoxSessionResource` | `SessionStatus` mirror | Read-only |
| `MusterBoxCommands` | Queue of game-issued commands, drained once per frame | Writable by game code |
| `MusterBoxPurchaseResource` | `Option<Arc<PurchaseClient>>` — the session-backed core client | Internal (startup system) |
| `MusterBoxPurchaseCommands` | Queue of game-issued purchase commands, drained once per frame | Writable by game code |
| `MusterBoxRuntimeStatus` | Adapter runtime snapshot (lifecycle, options, core queue depths, uptime) | Read-only |
| `MusterBoxDiagnostics` | SDK health snapshot + cached `EnvironmentCheckResult` | Read-only (environment re-probe is explicit) |
| `MusterBoxPluginOptions` | Per-frame event cap, tick budget, shutdown mode | Read-only |

The mirrors are recomputed every frame from `status()` / `session_status()` so
the **core remains the single source of truth**. The only writable adapter state
is the two pending-command queues.

## 4. Commands (inbound relay)

Game code pushes commands onto `MusterBoxCommands`; the dispatch system drains
them in order and calls the corresponding engine-safe core entry point:

| Command | Core call | Outcome |
|---|---|---|
| `SubmitEvent { event_type, payload }` | `submit_event(&str, &[u8])` | `MusterBoxCommandOutcome` per command |
| `Authenticate { identifier, password }` | `authenticate(&str, &str)` | `MusterBoxCommandOutcome` + `MusterBoxAuthResult` |
| `RefreshSession` | `refresh_session()` | `MusterBoxCommandOutcome` + `MusterBoxAuthResult` |
| `Logout` | `logout()` | `MusterBoxCommandOutcome` + `MusterBoxAuthResult` |
| `StartWalletStream { access_token }` | `start_wallet_stream(Option<&str>)` | `MusterBoxCommandOutcome` |
| `StopWalletStream` | `stop_wallet_stream()` | `MusterBoxCommandOutcome` |

Every command produces exactly one `MusterBoxCommandOutcome` carrying the
core's canonical `MBX-SDK-###` (or `MBX-SESSION-###`) code on failure. Auth
commands additionally produce a typed `MusterBoxAuthResult`
(`Authenticated` / `Refresh { refreshed }` / `LoggedOut` / `Failed`), derived
from the **same** single core call — never a double dispatch. Passwords are
moved into the core call and never logged or retained by the adapter.

## 4b. Purchases (inbound relay, ADR-092)

Purchases go through `MusterBoxPurchaseCommands` → the session-backed
`PurchaseClient` obtained from `MusterBoxSdk::purchase_client()`. The core owns
transport, bearer auth, endpoint paths, the environment pre-flight, and
response parsing; the adapter relays business data only (`MintRequest`,
`VerifyRequest`). One typed `MusterBoxPurchaseEvent` is emitted per command
(`PreflightReady`, `PreflightBlocked`, `VerifyValid`, `VerifyWrongPin`,
`VerifyFailed`, `SecurityEventReported`, `Failed`). See [PURCHASES.md](PURCHASES.md).

## 4c. Diagnostics (ADR-092)

`MusterBoxDiagnostics` projects core `SdkStatus` / `SessionStatus` and caches
the core's `check_environment_integrity()` result (probed once at startup,
re-probeable on demand via `refresh_environment()`). No integrity logic is
reimplemented. `MusterBoxRuntimeStatus` projects the plugin's own options next
to the core's status fields.

## 5. Events (outbound relay)

SDK events are forwarded **verbatim** as `MusterBoxEvent`, a tuple wrapper over
the certified native `SdkEvent` enum (`Lifecycle` / `Session` / `Pipeline` /
`Protocol`). Bevy 0.19's message API replaces the legacy event API; the adapter
uses `MessageWriter`/`MessageReader` (`Messages<MusterBoxEvent>`), and
`add_message` at plugin build. Accessors classify and serialize only — they
never reinterpret payloads.

## 6. Scheduling

| Schedule | Systems |
|---|---|
| `Startup` | `musterbox_startup` — initialize + start the SDK, populate the purchase client, run the environment probe (idempotent) |
| `Update` | `musterbox_dispatch_commands`, `musterbox_purchase_dispatch`, `musterbox_poll_events` (tick + drain), `musterbox_mirror_state` |
| `Last` | `musterbox_shutdown` — graceful shutdown on app exit (`run_if` SDK live) |

## 7. Boundary compliance

Enforced by `scripts/check-sdk-boundaries.sh` (sections 1 and 2 now scan
`adapters/bevy`): the adapter declares **no** HTTP/WS client crate and embeds
**no** backend endpoint URL literals. `#![forbid(unsafe_code)]` and the
workspace lint set (pedantic + nursery) keep the relay free of adapter-owned
behavior. See `docs/SDK_BOUNDARIES.md`.
