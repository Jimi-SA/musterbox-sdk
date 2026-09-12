# ADR-088: Unreal Engine Adapter — Thin Boundary and C-ABI Integration

**Status:** Accepted
**Date:** 2026-08-03
**Deciders:** SDK Architecture Team, Engine Integration Team, Unreal Platform Team, Security Team
**Tags:** unreal, cpp, blueprint, c-abi, engine-adapter, boundary, adr-081, adr-083

> Note: the PROMPT 24A brief labels this "ADR-085-unreal-boundary"; ADR-085
> (GA readiness) already exists, so this record is filed as **ADR-088** per the
> repository's sequential numbering (docs/decisions/README.md).

## Context

The certified SDK supports the native C ABI (23 symbols, ABI 1.2.0) consumed by
the Unity adapter, plus the wasm runtime consumed by the web adapters. Unreal
Engine 5 is the next first-class engine integration. Unreal is an **intended**
C-ABI consumer (ADR-048/052). The adapter must be a thin, presentation-only
translation layer (ADR-081 Layer 3) with **zero business logic**: the SDK owns
authentication, session, events, transport, retries, protocol, storage,
diagnostics, and purchases (ADR-082/083).

## Decision

1. **Binding path.** The Unreal adapter binds the SDK exclusively through the
   frozen C ABI (`include/musterbox_ffi.h`, `crates/musterbox-ffi`), the same
   surface as the Unity adapter. It never links SDK crates directly and never
   re-implements the facade. (HTML5 future: certified wasm runtime via the
   JSON-string bridge contract, ADR-087.)

2. **Layer 3 responsibilities only.** The adapter may only:
   - initialize, start, shutdown, destroy (SDK lifecycle)
   - authenticate, logout (relay; tokens never cross the ABI, ADR-082)
   - submit events, poll events (outbox drain, ADR-025)
   - receive events and forward them as Unreal multicast delegates
   - purchases through the SDK-owned purchase surface (no local flow)
   - lifecycle, status, diagnostics, logging
   Everything else belongs inside the SDK.

3. **Strictly forbidden in Unreal:**
   - authentication workflows, credential storage, refresh orchestration
   - retry logic, backoff, reconnection
   - event sequencing, batching, queue management, protocol parsing
   - session state machines (adapter holds only handle + initialized flag)
   - HTTP/WebSocket networking and backend endpoint paths
   - wallet/purchase orchestration and PIN validation
   - business rules, error classification, security decisions

4. **Threading.** UObjects are only touched on the game thread. The SDK is
   polled (never callback-driven); the game thread drains the outbox in Tick.
   Blocking calls (authenticate) run on a worker and marshal results back via
   the game-thread queue (Unity `ThreadDispatcher` analogue).

5. **Memory.** The ABI's ownership matrix is enforced exactly: caller frees
   handles/buffers/strings with the matching free function, exactly once;
   version strings are never freed; UTF-8 byte lengths throughout.

6. **ABI gate.** The adapter verifies `musterbox_abi_version()` == 1.2.0 at
   module load and refuses to initialize on mismatch.

7. **Enforcement.** `scripts/check-sdk-boundaries.sh` is extended to scan
   `adapters/unreal/` for endpoint literals and forbidden tokens; the boundary
   is documented in `docs/unreal/ARCHITECTURE.md` and `docs/SDK_BOUNDARIES.md`.

## Consequences

**Positive**

- Unreal games get the identical certified runtime and behaviour as Unity,
  Godot, and web consumers; SDK is the single source of truth.
- The adapter is reviewable: it contains only marshaling, lifecycle wiring,
  and delegate forwarding.
- No token or credential material exists in Unreal code (ADR-082 holds).

**Trade-offs / residuals**

- ABI 1.1.0 exposed no purchase-specific symbol; ADR-089 extended the ABI to
  1.2.0 with `purchase_request` / `purchase_verify` / `purchase_report` thin
  relays so the PIN flow stays SDK-owned per ADR-080 while remaining reachable
  from the pure C-ABI host.
- Unreal builds require an Unreal Engine install (UBT); CI can run structural,
  boundary, and code-review gates but not a full UBT compile (same posture as
  Unity WebGL / Cocos editor-gated builds).

**Related**

- Extends the chain: ADR-081 (layers), ADR-083 (network boundary), ADR-086/087
  (web adapters). Evidence: `reports/PROMPT_24A_UNREAL_DISCOVERY.md`,
  `docs/unreal/ARCHITECTURE.md`, `reports/PROMPT_24A_UNREAL_FOUNDATION_REPORT.md`.
