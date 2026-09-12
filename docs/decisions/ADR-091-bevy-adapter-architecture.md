# ADR-091: Bevy Adapter Architecture

**Status:** Accepted
**Date:** 2026-08-04
**Deciders:** SDK Architecture Team, Bevy Integration Team, Security Team, Release Engineering
**Tags:** bevy, rust, ecs, adapter, thin-relay, certification

## Context

Bevy is a pure-Rust game engine with an ECS core. The MusterBox SDK 1.0.0 line
ships a certified **Rust core** (`musterbox-sdk` crate) that also compiles to
the certified WebAssembly runtime (`wasm32-unknown-unknown`, ADR-085/086) and a
certified C ABI (`musterbox-ffi`, ADR-089) used by the Unity/Unreal adapters.
The web adapters (Godot HTML5, Cocos Creator, Unity WebGL) relay through a
browser facade (`window.MusterBoxWeb`) over the wasm runtime.

A Bevy adapter must not re-implement anything: the certified core already
provides authentication (ADR-082), the network boundary (ADR-083), the event
pipeline, purchases, and the wallet stream. Because Bevy is Rust, the adapter
can bind the **native Rust core directly** — the same code the JS/Wasm SDK is
built from — with full type safety and no FFI layer. This is the pure-Rust
analogue of the Unity/Unreal C-ABI bindings (ADR-089).

Two facts constrain the design:

1. **No Rust business logic may be duplicated.** The adapter must never perform
   authentication, session management, networking, transport, protocol
   parsing, purchases, matchmaking, retry logic, or event processing. All of it
   stays in `musterbox-sdk` / the certified sub-crates.
2. **The engine layer must remain stateless and thin.** The adapter holds only a
   handle to the SDK, a command queue, and ECS plumbing. Session state is a
   read-only mirror of `SessionStatus` owned by the core.

## Decision

### 1. Package and dependency surface

- New crate `musterbox-bevy` under `adapters/bevy/`, version 1.0.0 (workspace
  version), Rust edition 2024, `rust-version = 1.95` (the Bevy 0.19 MSRV).
- Direct dependencies: `musterbox-sdk` (certified core), `musterbox-config`
  (certified config crate, re-exported for the plugin surface), `serde_json`
  (event payload relay), `tracing` (logging routed through Bevy's subscriber),
  and the **minimal Bevy crates** `bevy_app`, `bevy_ecs`, `bevy_ecs_macros`
  (0.19 — the current Bevy release). No renderer, windowing, or async runtime
  dependency: the adapter is an app/ECS plugin, not a game.
- The adapter stays a workspace member so the workspace gates
  (`cargo test/clippy/fmt --workspace`) cover it, matching the Godot adapter.

### 2. Plugin, resources, systems, events

- `MusterBoxPlugin` (Bevy `Plugin`) validates the caller's
  `UnvalidatedConfig` via the certified config crate at app-build time and
  inserts a bootstrap resource. Options: `max_events_per_frame` (default 128),
  `tick_budget` (default `TickBudget::default()`), `shutdown_mode` (default
  `ShutdownMode::Graceful`).
- Resources:
  - `MusterBoxSdkResource(Option<Arc<MusterBoxSdk>>)` — the SDK handle; `None`
    until startup.
  - `MusterBoxConfigResource(ValidatedConfig)` — validated config (clone).
  - `MusterBoxCommands` — a `VecDeque` of user-issued commands drained each
    frame by a system. Commands: `SubmitEvent`, `Authenticate`, `RefreshSession`,
    `Logout`, `StartWalletStream`, `StopWalletStream`.
  - `MusterBoxState` — adapter readiness (Uninitialized/Running/Stopped/Failed);
    derived each frame from `sdk.status()` (core is the source of truth).
  - `MusterBoxSessionResource(SessionStatus)` — read-only mirror of the core
    session, refreshed each frame from `sdk.session_status()`.
- Systems:
  - `musterbox_startup` (Startup) — `MusterBoxSdk::initialize(config)` then
    `start()`; logs and sets `Failed` on error. Idempotent.
  - `musterbox_dispatch_commands` (Update) — drains `MusterBoxCommands` through
    the core's synchronous engine-safe entry points; writes
    `MusterBoxCommandOutcome` events.
  - `musterbox_poll_events` (Update) — `sdk.tick(budget)` (manual mode requires
    a per-frame tick to process the command queue, see `musterbox-runtime`) then
    `sdk.poll_events(max_events_per_frame)`; forwards each `SdkEvent` as a
    `MusterBoxEvent`.
  - `musterbox_mirror_state` (Update) — refreshes `MusterBoxState` and
    `MusterBoxSessionResource` from the core.
  - `musterbox_shutdown` (Last) — idempotent graceful `shutdown(mode)` on app
    exit.
- Events:
  - `MusterBoxEvent(pub SdkEvent)` — forwards the certified native event enum
    verbatim (`Lifecycle`/`Session`/`Pipeline`/`Protocol`), with thin accessors
    (`kind()`, `tag()`, `payload()`, `timestamp_ms()`) that classify and
    serialize but perform no processing. The browser envelope
    (`deliveryClass` + `emittedAtMs` + `event`) is a wasm-facade serialization
    detail and is **not** reproduced natively — no duplicated logic.
  - `MusterBoxCommandOutcome { command, success, code, message }` — result of a
    drained command; `code` is the core's canonical `SdkError::code_str()`.

### 3. Async / scheduling model

- The core exposes synchronous engine-safe entry points (`authenticate`,
  `logout`, `refresh_session`) that block on a core-owned tokio runtime
  ("callable from FFI and engine adapters"). The adapter calls these from the
  command-dispatch system; it owns no async runtime and spawns no tasks.
- The per-frame hot path is `tick` + `poll_events(max)` — bounded, non-blocking,
  allocation-light (single Vec per frame).

### 4. Boundary

- The adapter declares no HTTP/WS client crate, no endpoint literals, no
  storage access, no credential retention (passwords are moved into the core
  call and never logged). Enforced by `scripts/check-sdk-boundaries.sh` (Bevy
  adapter added to the scan) and `tests/boundary.rs`.
- Purchases are reached only through `purchase_client()` from the core; the
  wallet stream through the core's wallet entry points. No purchase/wallet
  logic in the adapter.

### 5. Cross-platform

- **Desktop (native):** certified — the adapter and core build, test, and run
  on native targets.
- **WebAssembly / browser deployment of the Bevy adapter:** out of scope for
  1.0.0. Bevy's web target (Bevy → wasm) is not executed in this certification;
  the certified wasm runtime itself remains the supported web surface via
  ADR-086 for web engines. Documented as a known limitation.

## Consequences

**Positive**

- Bevy games embed the exact certified Rust runtime natively; behaviour is
  identical to the C-ABI and wasm targets.
- Zero duplicated business logic; the boundary is statically verifiable.
- Natural Bevy integration (Plugin/Resource/Event/System, Startup/Update/Last
  scheduling) with no engine-lock-in beyond the thin relay.
- Full type safety: `ValidatedConfig`, `SdkEvent`, `SdkStatus`, `SessionStatus`
  cross the seam without lossy serialization.

**Trade-offs / residuals**

- Bevy 0.19 is the certified version line; older Bevy releases are not covered
  by this ADR.
- Native core networking requires a reachable MusterBox backend for
  authenticate/refresh; the SDK otherwise runs offline-buffering (core-owned).
- Web target not executed in 1.0.0 (see §5).
