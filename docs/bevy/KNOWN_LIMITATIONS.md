# MusterBox Bevy Adapter — Known Limitations

Certified as of `musterbox-bevy` 1.0.0 (25C). None of these block the 1.0.0
release; each is either environmental or a documented scope boundary.

## 1. Live-backend verification is deferred

The 25C certification ran offline: the e2e mock backend (`localhost:4100`,
ADR-084) was not running in this environment. Runtime behavior was verified via
the deterministic lifecycle tests and the runnable headless demo; WebSocket
connectivity and real authentication round-trips require a live backend and
should be exercised in an integration environment before production launch.

## 2. Interactive in-game validation required

The certified surface is verified by build/test/clippy, the boundary gate, and
the runnable headless example (`examples/basic.rs`). Actual in-game runs inside
a shipping Bevy title still need on-device validation (per-frame behavior under
real frame pacing, concurrent ECS systems, platform-specific audio/UI
scheduling) — the standard posture for all engine adapters.

## 3. Bevy 0.19 only

The adapter targets Bevy **0.19** and its message API (`Message`,
`MessageWriter`, `App::add_message`). The legacy `EventWriter` / `App::add_event`
API of Bevy ≤ 0.18 is not supported. `bevy_ecs` 0.19 requires rustc **1.95.0+**;
workspace toolchains pinned below that cannot build the adapter (the workspace
`clippy.toml` MSRV of `1.85` predates this and is a non-blocking notice).

## 4. WebAssembly / web targets out of scope

Per ADR-091 the adapter binds the native Rust core directly; it does not ship a
wasm bridge. Browser/web deployment of the MusterBox SDK is covered by the
JavaScript adapters (`@musterbox/sdk-js`, `@musterbox/sdk-ts`), not by
`musterbox-bevy`.

## 5. Platform verification scope

1.0.0 was built and tested on `aarch64-apple-darwin` (rustc 1.96.0). The
native platform matrix (Windows/macOS/Linux/Android/iOS) is delivered by the
core's FFI artifacts and certified by the core CI, not re-built per adapter;
Rust toolchain differences across targets are the integrator's build-time
concern.

## 6. Message double-buffer semantics

`MusterBoxEvent` and `MusterBoxCommandOutcome` use Bevy 0.19's double-buffered
message API: a message written this frame is only readable by `MessageReader`
systems scheduled for the *next* frame. Systems that must react same-frame
should order themselves after `musterbox_poll_events` and read state mirrors
(`MusterBoxState` / `MusterBoxSessionResource`) instead. See
`docs/bevy/EVENTS.md`.

## 7. Purchase history is out of scope

The certified native core exposes no purchase-history API, so the adapter
deliberately does not invent one (ADR-092). Games track purchase history in
their own backend/analytics.

## 8. Purchase calls are synchronous

`mint_pin_session` / `verify_pin` / `report_security_event` run on the Update
schedule and may block for a network round-trip. The `PurchaseClient` is safe to
call from engine worker threads, so games that must avoid frame stutter around a
verify may offload it. The adapter keeps the simple synchronous path for the
user-gated PIN flow.
