# ADR-092: Bevy Adapter Boundary — Foundation Modules

**Status:** Accepted
**Date:** 2026-08-04
**Deciders:** SDK Architecture Team, Bevy Integration Team, Security Team
**Tags:** bevy, rust, ecs, adapter, boundary, purchases, diagnostics, authentication

## Context

ADR-091 fixed the Bevy adapter's architecture: a thin, stateless ECS relay over
the native Rust core, with every business operation delegated to `musterbox-sdk`.
The 25-series certification (PROMPT 25A/25B/25C) shipped the base crate
(`config/error/events/resources/plugin/systems`), a purchase relay was **not**
part of that surface, and the module layout the adapter needed for a production
foundation was incomplete:

1. **Purchases.** The certified core owns the entire secure-purchase lifecycle
   (`crates/musterbox-sdk/src/purchase.rs`): `PurchaseClient` owns the HTTP
   transport, bearer authentication, endpoint paths, environment pre-flight, and
   response parsing, and exposes blocking, engine-thread-safe
   `mint_pin_session` / `verify_pin` / `report_security_event`. `MusterBoxSdk`
   already hands adapters a session-backed client via `purchase_client()`
   (`handle.rs:371`). The Bevy adapter had no relay for it.
2. **Module layout.** A production adapter needs the `components.rs` /
   `diagnostics.rs` / `auth.rs` / `purchase.rs` / `runtime.rs` surface the
   broader program defines, while keeping the certified modules intact.
3. **Typed outbound surface.** Beyond the generic `MusterBoxEvent` /
   `MusterBoxCommandOutcome`, game code needs typed results for authentication
   outcomes and purchase outcomes so that the ECS edge is explicit and
   statically checkable.
4. **Diagnostics.** The core exposes `check_environment_integrity()` /
   `EnvironmentCheckResult` (`security.rs`, re-exported at the SDK root). The
   adapter should surface it without re-implementing any integrity logic.

## Decision

Extend `musterbox-bevy` with five thin modules. Each module only projects,
classifies, and relays the certified core's surface — the boundary contract of
ADR-002/081/083 is unchanged, and the boundary scan (`scripts/check-sdk-boundaries.sh`,
`tests/boundary.rs`) continues to pass.

### 1. `components.rs` — per-entity components

- `MusterBoxSdkAware` — marker component for game entities that opt in to SDK
  awareness (pure intent; the adapter never queries it).
- `MusterBoxPinSession(pub PinSession)` — carries the one-time PIN session on an
  entity (e.g. a purchase-modal entity) so the game can drive the verify step.
  `PinSession` is core-owned; the adapter only stores it.

### 2. `diagnostics.rs` — `MusterBoxDiagnostics` resource

A snapshot resource holding `sdk_version` (from the core's `SDK_VERSION`),
`lifecycle`, `session_authenticated`, `has_valid_token`, `environment:
Option<EnvironmentCheckResult>` (core's `check_environment_integrity()`, cached
after the initial probe and re-probeable on demand), `pipeline_status`,
`queue_depth`, `event_queue_depth`, `uptime_ms`. Refreshed by the mirror system
from `sdk.status()` / `sdk.session_status()`. The environment check itself is
core-owned; the adapter only stores the returned result.

### 3. `runtime.rs` — `MusterBoxRuntimeStatus` resource

A snapshot of the adapter runtime: `lifecycle`, `max_events_per_frame`,
`tick_budget`, `shutdown_mode`, `pipeline_status`, `queue_depth`,
`event_queue_depth`, `uptime_ms`. It is the adapter's own configuration projected
next to the core's status; the core remains the source of truth for every
status field.

### 4. `auth.rs` — `MusterBoxAuthResult` message

A typed message written once per drained auth command (`Authenticate`,
`RefreshSession`, `Logout`): `Authenticated`, `Refresh { refreshed }`,
`LoggedOut`, `Failed { action, code, message }`. It is derived from the same
single SDK call that produces the generic `MusterBoxCommandOutcome` — the two
never invoke the core twice. `code` is the core's canonical `MBX-SDK-###`.

### 5. `purchase.rs` — the purchase relay

- `MusterBoxPurchaseResource(Option<Arc<PurchaseClient>>)` — populated at
  startup from `sdk.purchase_client()` (session-backed; the core owns the token).
- `MusterBoxPurchaseCommands` — queue of `MusterBoxPurchaseCommand`
  (`MintPinSession { request: MintRequest }`, `VerifyPin { session_id,
  session_token, pin, request: VerifyRequest }`, `ReportSecurityEvent {
  event_type, details }`). Requests are core-owned request types; the adapter
  holds business data only.
- `MusterBoxPurchaseEvent` — typed message mirroring the core's
  `PurchasePreflight` / `PinVerifyOutcome`: `PreflightReady { session }`,
  `PreflightBlocked { level, risks }`, `VerifyValid { payload }`,
  `VerifyWrongPin { locked, attempts }`, `VerifyFailed { code, message }`,
  `SecurityEventReported { event_type }`, `Failed { command, code, message }`.
- `musterbox_purchase_dispatch` (Update) — drains the queue and calls the
  client's **blocking** methods (safe on engine worker threads per the core's
  contract; the client owns a current-thread Tokio runtime).

### Boundaries that stay fixed

- No HTTP/WS crate, no endpoint literals, no bearer tokens, no credential
  retention in the adapter. Purchase clients always come from the core.
- **No purchase-history surface:** the native core exposes no purchase-history
  API, so the adapter does not invent one (mirrors the Cocos purchase-boundary
  precedent). Documented as a known limitation.
- Blocking purchase calls run on the main thread during the Update schedule;
  the PIN flow is user-gated and rare, and the SDK's `PurchaseClient` is
  explicitly safe to call from engine worker threads, so a game that needs to
  avoid frame stutter may run `verify_pin` from its own worker. The adapter
  keeps the simple synchronous path.
- Environment diagnostics reuse `check_environment_integrity()`; no integrity
  logic is re-implemented.

## Consequences

**Positive**

- The Bevy adapter now bridges the full certified native surface (lifecycle,
  events, session, wallet, **purchases**, diagnostics) with a typed, statically
  checkable ECS edge.
- Zero new business logic: every module calls into the certified core or
  projects its output. The boundary scan stays green.
- `MusterBoxAuthResult` / `MusterBoxPurchaseEvent` give game code explicit,
  exhaustively matchable results instead of stringly outcomes.
- The `components/diagnostics/auth/purchase/runtime` layout matches the
  production module map; existing certified modules are untouched.

**Trade-offs / residuals**

- Purchase operations are synchronous on the Update schedule (documented above;
  the client is worker-thread safe for games that need to offload).
- Purchase history remains out of scope until the native core exposes it.
- Environment integrity is probed once at startup and cached; re-probing is
  explicit and on-demand (`MusterBoxDiagnostics::refresh_environment()`).
