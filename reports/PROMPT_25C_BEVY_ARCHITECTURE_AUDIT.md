# PROMPT 25C — Bevy Adapter Architecture Audit

**Repo:** `/Users/mac/App_Projects/musterbox-sdk`
**Scope:** P1/P3 certification of `adapters/bevy/` (crate `musterbox-bevy` 1.0.0),
ADR-091. Bevy maps the **native Rust core directly** (pure-Rust analogue of the
Unity/Unreal C-ABI model; no wasm bridge).
**Result:** ✅ **PASS** — no architecture findings.

---

## 1. Layer Model

```
game (Bevy app)
   │  MusterBoxCommands  (queue)      MessageWriter → MusterBoxEvent /
   │                                   MusterBoxCommandOutcome
   ▼
adapters/bevy  (musterbox-bevy)   ←  Layer 3: thin stateless relay
   │  Startup/Update/Last systems
   ▼
musterbox-sdk (MusterBoxSdk)      ←  certified core handle (in-process)
   │
   ▼
musterbox-runtime / transport / protocol / wasm? no — native
```

- `musterbox-bevy` is **Layer 3**: it holds no business logic. Every system
  delegates to `MusterBoxSdk` (`initialize`, `start`, `tick`, `poll_events`,
  `status`, `session_status`, `shutdown`) or the engine-safe auth relay
  (`authenticate`, `refresh_session`, `logout`).
- `#![forbid(unsafe_code)]` (lib.rs:25) — the adapter is 100% safe Rust.

## 2. Module Inventory (`adapters/bevy/src/`)

| Module | Role | Lines | Findings |
|---|---|---|---|
| `lib.rs` | Crate root, `prelude`, forbids unsafe | 68 | clean |
| `plugin.rs` | `MusterBoxPlugin`, `MusterBoxPluginOptions`; validates config once; registers resources/messages/systems | 140 | clean |
| `config.rs` | `MusterBoxConfigResource`; `validate_config` delegates to `musterbox-config` | 60 | clean |
| `error.rs` | `MusterBoxAdapterError` (2 variants); `MusterBoxErrorCode` newtype over `MBX-SDK-###` | 69 | clean |
| `events.rs` | `MusterBoxEvent` (core `SdkEvent` wrapper), `MusterBoxCommand`, `MusterBoxCommandOutcome` | 254 | clean |
| `resources.rs` | `MusterBoxSdkResource`, `MusterBoxState`, `MusterBoxSessionResource`, `MusterBoxCommands` | 206 | clean |
| `systems.rs` | `musterbox_startup` / `dispatch_commands` / `poll_events` / `mirror_state` / `shutdown` | 162 | clean |

Dependencies (Cargo.toml): `bevy_app`, `bevy_ecs`, `bevy_ecs_macros` (0.19);
workspace `musterbox-config` / `musterbox-runtime` / `musterbox-sdk` (path);
`serde_json`, `thiserror`, `tracing`. No unsafe, no network code, no storage
code in the crate.

## 3. Engine Integration — Bevy mapping

| Bevy concept | Adapter use |
|---|---|
| `Plugin::build` | validates config once (`MusterBoxPlugin::new`), inserts 6 resources, registers 2 messages via `App::add_message`, adds 5 systems |
| Resources | `MusterBoxSdkResource` (Arc handle), `MusterBoxState`, `MusterBoxSessionResource` (mirrors), `MusterBoxCommands` (queue), `MusterBoxConfigResource`, `MusterBoxPluginOptions` |
| Messages | `MusterBoxEvent`, `MusterBoxCommandOutcome` (Bevy 0.19 message API, double-buffered) |
| Schedules | `Startup` init+start; `Update` dispatch → poll → mirror; `Last` graceful shutdown (guarded by `run_if` on live handle) |
| Ordering | `musterbox_dispatch_commands` runs before `musterbox_poll_events` in the tuple, so a `submit_event` queued this frame is submitted before the frame's tick processes it; the `basic` example additionally chains `demo.after(musterbox_poll_events)` to read polled events same-frame |

The plugin registers messages/systems **after** config validation — a plugin
that fails validation never touches the `App`.

## 4. Threading / Async Model

- **Single-threaded engine-bound relay.** The SDK core is wrapped in
  `Arc<MusterBoxSdk>` and only ever called from Bevy `Update`/`Last` systems on
  the main thread. `MusterBoxSdkResource` is `Clone` (Arc) but the adapter never
  spawns threads.
- The core's `authenticate`/`refresh_session`/`logout` are the documented
  engine-safe entry points, called synchronously per drained command.
- No blocking waits in `Update`: the per-frame hot path is a bounded
  `tick(tick_budget)` + `poll_events(max_events_per_frame)` (defaults 128).

## 5. Statelessness & Ownership

- The adapter is **stateless**: all session/status truth lives in the core.
  `MusterBoxState` / `MusterBoxSessionResource` are read-only projections
  refreshed each frame by `musterbox_mirror_state` (`from_sdk_status`).
- The only writable adapter surface is `MusterBoxCommands` — a request queue,
  drained to zero every frame. Stateful game data never crosses into the SDK.
- Credentials passed via `MusterBoxCommand::Authenticate` are moved into the
  core call and never retained by the adapter (documented in resources.rs:14).

## 6. Error Model (verified against source)

- Adapter surface: exactly **2** adapter-local variants
  (`MusterBoxAdapterError::InvalidConfig`, `MusterBoxAdapterError::Sdk`).
  `InvalidConfig` carries the joined diagnostics from the certified
  `musterbox-config` validation; `Sdk` is `#[from] SdkError` (transparent).
- Command failures surface the core's **13 stable codes** as
  `MusterBoxErrorCode(&'static str)` = `code_str()` = `MBX-SDK-001..013`
  (verified: `ManualTickRequired` → `MBX-SDK-011`).
- The adapter adds **no error vocabulary of its own**; no local codes are
  invented. Startup failure is logged and reflected as `MusterBoxStateValue::Failed`.

## 7. ADR Trail

- **ADR-091** (`docs/decisions/ADR-091-bevy-adapter-architecture.md`) — Bevy
  adapter architecture: direct native Rust-core bind, Layer-3 thin relay, message
  API, packaging as source tarball. Written and indexed (docs/README.md,
  ADR index).
- Consistent with ADR-075 (certification), ADR-082 (SDK 1.0.0 runtime surface),
  and the existing engine-adapter family (Unity/Godot/Unreal/Cocos).

## 8. Findings

**No architecture findings.** The crate is a textbook Layer-3 relay: safe Rust,
single-threaded engine-bound, stateless mirrors, core-owned validation and
error vocabulary, Bevy 0.19 message API, idempotent startup/shutdown. The only
notes (non-blocking, documented) are the workspace `clippy.toml` MSRV `1.85` vs
bevy_ecs `1.95` divergence (pre-existing) and the deferred live-backend gate
(environmental).
