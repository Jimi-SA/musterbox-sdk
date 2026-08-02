# ADR-081: SDK Architecture Boundaries

**Status:** Accepted  
**Date:** 2026-08-02  
**Deciders:** SDK Architecture Team, FFI Engineering, Cross-Engine Runtime Engineering  
**Tags:** architecture, boundaries, ffi, adapters, dependency, layering

## Context

Prompt 21.5 (SDK Discovery & Audit) produced an evidence-based inventory of the
repository and identified architectural boundary violations. This ADR codifies
the ownership rules those violations exposed, so the layering is explicit and
enforceable for future contributors.

The SDK spans multiple layers with very different jobs: a Rust core that owns
all product behavior, a C ABI layer for cross-language interop, per-engine
adapters that only bridge to a host engine, and games that must consume the SDK
as their single integration boundary.

## Decision

Every crate in the repository belongs to exactly one architectural layer and
must own only the responsibilities of that layer. Dependencies flow strictly
downward; no layer may depend on a layer above it.

### Layer 1 — SDK Core (`crates/musterbox-*`, package `musterbox-sdk`)

**Owns:**
- Business logic, runtime, state machines
- Wallet state, purchase orchestration
- Authentication state, session management
- Event processing, networking abstraction (transport, event-plane, wallet stream)
- Storage, configuration, diagnostics, protocol, certification, shared engine logic

**Must never depend on:** any engine (Godot, Unity, Unreal, Cocos, Defold,
GameMaker). No engine types, engine crates, or engine symbols may appear in any
SDK crate. Engine references in CLI packaging tooling, diagnostics engine
detection, and certification version checks are path/version strings and are
explicitly permitted as tooling, not engine code.

### Layer 2 — FFI (`crates/musterbox-ffi`)

**Owns:**
- The C ABI, the `no_mangle` export surface
- Pointer safety, memory ownership, buffer management
- Callbacks and marshalling of SDK state across the ABI

**Must never contain:** business logic, engine code, networking, rendering, or
authentication/session-state logic. The FFI layer is a relay: it calls the SDK
and converts results. Any value it returns (session ids, event ids, statuses)
must be read from SDK-owned state — never fabricated inside the FFI layer.

### Layer 3 — Engine Adapters (`adapters/*`)

**Owns:**
- Type conversions (including exact FFI ABI marshalling), engine lifecycle
- Signal/event forwarding, engine callbacks, engine object registration
- Engine UI that renders SDK state

**Must never own:** wallet logic, purchase logic, authentication logic, business
rules, backend clients, runtime state, session state. If an adapter needs such a
capability, the SDK must own it.

### Layer 4 — Games

Must communicate through the SDK. Game code must never call backend APIs
directly when an equivalent SDK capability exists. Where no SDK capability
exists yet, the gap is documented and the game may relay through a thin game-side
transport until the SDK grows the capability.

## Enforced Rules

- **Allowed dependencies:** SDK core → runtime/sub-crates; FFI → SDK core; adapters → SDK core + FFI; games → adapters.
- **Forbidden dependencies:** any SDK crate → adapter; any adapter → business logic the SDK should own; FFI → networking/engine; reverse/circular dependencies anywhere in the graph.
- The workspace `unsafe_code = forbid` lint remains; the FFI crate is the only sanctioned unsafe surface (as a library, and adapters call it as a Rust library where it remains a pure relay).
- Engine adapters that compile against the FFI crate as Rust may call it directly; the C `no_mangle` exports are for non-Rust hosts. In both cases the adapter only converts types and forwards signals — it never re-implements SDK behavior.

## Future Contributor Guidelines

1. Add new product behavior to the SDK core. Never to FFI or an adapter.
2. FFI changes are a translation of an SDK call; if the FFI needs a value the SDK does not own, add it to the SDK first.
3. Adapter code that needs wallet, purchase, auth, session, or backend-networking behavior is a signal the SDK API is incomplete: extend the SDK, do not implement in the adapter.
4. Any direct backend call from a game must be justified by a documented missing-SDK-capability note; once the SDK capability lands, the game must route through it.
5. Engine types never cross into `crates/`. Adapter types never cross into `crates/`.
6. Run the Phase 10 gate (`cargo fmt --all`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `cargo test --workspace --all-features`) before merging.

## Consequences

- Ownership of session state, purchase orchestration, and backend networking is unambiguous: the SDK owns it.
- The Unity adapter's FFI bindings must mirror `MusterBoxFfiStatus` and friends exactly (the ABI is the contract; the adapter owns the conversion).
- The Godot `secure_modal` module currently carries purchase orchestration + a backend HTTP client that belong in the SDK; that is a known, scheduled migration (see 22A Migration Notes), not the intended long-term shape.
- A follow-up migration prompt is required to relocate adapter-owned business logic into the SDK; this ADR makes the target state explicit so the migration can proceed without re-litigating ownership.

## Related

- ADR-078: MPC-Only Wallet Mandate
- ADR-077: SDK as Facilitator, Backend as Authority
- `reports/PROMPT_22A_ARCHITECTURE_BOUNDARY_REPORT.md`
- `reports/SDK_DISCOVERY_REPORT_21.5.md`
