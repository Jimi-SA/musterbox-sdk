# PROMPT 25A — Bevy Adapter: Repository Discovery Report

**Repo:** `/Users/mac/App_Projects/musterbox-sdk`
**Date:** 2026-08-04
**Verdict:** Discovery complete — the Bevy adapter binds the **native certified
Rust core directly** (`musterbox-sdk`, ADR-091). Bevy is a Rust engine, so the
adapter is the Rust analogue of the Unity/Unreal C-ABI relay model (ADR-081
Layer 3, ADR-083): no FFI, no wasm bridge. Bevy 0.19 is the binding line
(`bevy_ecs` 0.19 MSRV 1.95.0; local toolchain 1.96.0). The adapter is a
presentation-only ECS relay with zero business logic, exactly like every other
engine adapter.

## 1. What was inspected

| Domain | Location | Key findings |
|---|---|---|
| Engine adapter set | `adapters/` | cocos, godot (rust + html5), unity, unreal. **No Bevy adapter existed before this phase** — `adapters/bevy/` is new. The closest model is `adapters/godot/rust/`: a workspace member with a heavy engine dep (`gdext`, `crate-type = cdylib`) that relays `SdkError` → codes and `SdkEvent` verbatim |
| Core surface | `crates/musterbox-sdk/src/{handle,event,status,error,lib}.rs` | `MusterBoxSdk::initialize(ValidatedConfig)`, `start()`, `tick(TickBudget)`, `poll_events(max)`, `status()`, `session_status()`, `shutdown(ShutdownMode)`, sync engine-safe `authenticate(identifier, password)` ("callable from FFI and engine adapters"), `refresh_session()`, `logout()`, `submit_event(&str, &[u8])`, `start_wallet_stream(Option<&str>)`, `stop_wallet_stream()`. Native `SdkEvent` enum (`Lifecycle`/`Session`/`Pipeline`/`Protocol`) — relayed verbatim, no wasm `deliveryClass` wrapper. `SdkErrorCode` 13 variants, `code_str()` = `MBX-SDK-001`..`013` |
| Config crate | `crates/musterbox-config/src/{lib,validate,error}.rs` | `MusterBoxConfig` (no `Default`; `schema_version` + `game` mandatory, every other section `#[serde(default)]`), `MusterBoxConfig::from_json_str`, `UnvalidatedConfig::new/validate/inner` (no `from_validated`), `ValidatedConfig` Clone with private inner, `ValidationResult::errors()` accessor, `MBX-CONFIG-###` codes. Sub-configs (`SdkConfig`, `AuthConfig`, `TransportConfig`, `DiagnosticsConfig`) implement `Default` |
| Runtime | `crates/musterbox-runtime/src/runtime.rs` | **Manual mode requires a per-frame `tick()`** (ADR-021/025) to process the command queue and timers; `TickBudget{max_commands,max_timers,max_worker_steps,max_duration}` (Clone, not Copy). `start()`/`shutdown()` run offline (transport connects lazily/async) |
| Tag vocabulary | `crates/musterbox-wasm/src/runtime.rs` (native core emits the same tags) | `sdk-starting`, `sdk-started`, `configuration-accepted`, `sdk-stopping`, `sdk-stopped`, `session-opened`, `session-refreshed`, `session-logout-failed`, `session-closed`, `event-queued`, `command-processed`, `timer-executed` |
| Bevy line | `cargo search bevy` / crates.io | Bevy **0.19.0** is latest; `bevy_ecs 0.19.0` `rust-version` = 1.95.0; bevy not yet in local cargo cache (first build downloads ~200 crates). Network to the sparse index works |
| **Bevy 0.19 API shift** | `bevy_ecs-0.19.0/src/event/`, `message/`, `bevy_app-0.19.0/src/app.rs` | The legacy `EventWriter`/`EventReader`/`Events`/`App::add_event` API is **gone** in 0.19, replaced by the `Message` API: `Message` (derive), `MessageWriter`/`MessageReader`/`Messages`, `App::add_message`. `bevy_ecs::prelude` no longer exports `EventWriter`; the `Event` trait survives only for observer/entity events. Schedules `Startup`/`Update`/`Last` exported via `bevy_app::prelude` |
| Network boundary | `scripts/check-sdk-boundaries.sh` | Enforces ADR-083: only core crates may touch HTTP/WS. Manifest allowlist loop scans `adapters/godot/rust/Cargo.toml`; source ban loop scans `adapters/godot/rust`. **`adapters/bevy` was not scanned — the scan must be extended** (both loops) |
| ADRs | `docs/decisions/` | Index up to **ADR-090**. **Next ADR is ADR-091** — the Bevy thin-boundary record |
| Release/CI | `.github/workflows/` | Version-consistency → fmt/clippy/test → network boundary → native matrix → packaging. Workspace lints are pedantic + nursery (warn), `unwrap_used` warn |
| Build | root `Cargo.toml` | Workspace `members` list ends with `adapters/godot/rust`; **`adapters/bevy` must be added** |

## 2. The binding contract the adapter relays

Surface: `MusterBoxSdk` (native, synchronous, engine-safe). The adapter maps it
onto Bevy ECS:

- **Lifecycle** — `initialize` + `start` (Startup), `tick` (per-frame Update),
  `shutdown(ShutdownMode)` (Last).
- **Session** — `authenticate`, `refresh_session`, `logout` (commands,
  engine-safe entry points).
- **Events** — `submit_event`, `poll_events(max)`.
- **Introspection** — `status()` → `SdkStatus`, `session_status()` →
  `SessionStatus`.
- **Wallet** — `start_wallet_stream`, `stop_wallet_stream`.

**Delivery model (critical for Bevy):** the runtime is **manual-mode and
polled, never callback-driven** (ADR-021/025). The adapter ticks + drains once
per `Update`, bounded by `MusterBoxPluginOptions::max_events_per_frame` (128)
and a `TickBudget`. SDK events are forwarded into Bevy 0.19's `Messages`
channel as `MusterBoxEvent`.

**Error contract:** `SdkError` with stable `MBX-SDK-###` codes. The adapter
relays them verbatim as `MusterBoxCommandOutcome { success, code, message }`
and `MusterBoxAdapterError::Sdk(#[from] SdkError)`; no adapter error vocabulary.

**Config contract:** the adapter forwards the caller's config to the certified
config crate and performs **no validation, defaults, or enrichment** of its
own — exactly like the other adapters.

## 3. Boundary rules the adapter must obey (ADR-081 Layer 3 + ADR-083)

May do: ECS type marshaling, Bevy lifecycle wiring (Startup/Update/Last
schedules), per-frame bounded drain, event forwarding into `Messages`, engine
logging (`tracing`), config delegation, engine-safe core calls.

Must NEVER do: authentication workflows, credential storage, refresh
orchestration, retry/backoff/reconnection, event sequencing, batching, queue
management, protocol parsing, session state machines, HTTP/WebSocket
networking, endpoint paths, wallet/purchase orchestration, business rules,
error classification, security decisions. Enforced statically by
`scripts/check-sdk-boundaries.sh` (scan extended to `adapters/bevy`) and the
workspace lint set; `#![forbid(unsafe_code)]`.

## 4. Key facts driving the design

1. **Binding path:** native Rust core via `MusterBoxSdk` (ADR-091). Bevy 0.19
   desktop native is the certified target; the Bevy **web/wasm target is out of
   scope** for 1.0.0 (the wasm bridge path belongs to the JS/TS adapters,
   ADR-086/087/090).
2. **Polling cadence:** per-frame `Update` = `tick(TickBudget)` +
   `poll_events(max_events_per_frame)`, bounded and non-blocking (ADR-025).
   No callbacks cross the boundary.
3. **Message API (0.19):** the adapter uses `Message`/`MessageWriter`/
   `MessageReader`/`Messages` + `App::add_message` — Bevy 0.19 removed the
   legacy event writer/reader types.
4. **Single validation point:** `MusterBoxPlugin::new` validates once; the
   `ValidatedConfig` is stored and shared via `MusterBoxConfigResource`. No
   re-validation, no adapter-side parsing.
5. **No business logic anywhere:** the adapter only translates ECS into core
   calls and core events into ECS messages. It holds one writable queue
   (`MusterBoxCommands`) plus read-only mirrors of core status.
6. **Logging:** `tracing` for startup/shutdown/tick failures; credentials and
   tokens are never logged or retained (passwords move into the core call).
7. **Engine-safety:** `authenticate` is blocking and engine-safe; the adapter
   calls it on the game thread through the command queue, never per-frame by
   default.
8. **Conventions to follow:** new ADR **ADR-091** (`docs/decisions/`), crate at
   `adapters/bevy/`, docs under `docs/bevy/`, runnable example under
   `adapters/bevy/examples/` + `examples/bevy-basic/`, tests as
   `adapters/bevy/tests/` integration suite driving real Bevy schedules,
   boundary-scan additions to `check-sdk-boundaries.sh`, workspace member in
   root `Cargo.toml`, CHANGELOG entry.

## 5. Deliverable for this phase

This report. Next: `docs/bevy/ARCHITECTURE.md`, ADR-091, `adapters/bevy/` crate
(plugin/resources/events/systems/commands), verification (check/clippy/tests/
boundary), the remaining `docs/bevy/` guides, the runnable example, and the
final foundation report.
