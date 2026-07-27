# MusterBox SDK

**Bridge, not intelligence.**

MusterBox SDK is a cross-engine SDK that connects games to the MusterBox platform. It is currently being developed as an independent Rust workspace, disconnected from the production backend by design.

## Status

| Component | Status |
|---|---|
| Rust workspace | Compiling |
| Backend integration | `DISCONNECTED_BY_DESIGN` |
| Unity adapter | `NOT_IMPLEMENTED` |
| Godot adapter | `NOT_IMPLEMENTED` |
| Current step | 1 of 20 |

## Principles

- The SDK is a **bridge**, not the authority
- The backend is authoritative for all gameplay, financial, and identity truth
- All local results are provisional until backend acceptance
- Engine adapters are thin wrappers, not duplicated business logic
- `unsafe` code is isolated to the FFI crate only

## Workspace Structure

```
crates/
  musterbox-core        SDK concepts, lifecycle, sessions
  musterbox-protocol    Versioned envelopes, serialization
  musterbox-runtime     Async management, background workers
  musterbox-client      High-level SDK coordination
  musterbox-storage     Local buffering, session persistence
  musterbox-ffi         Stable C ABI, opaque handles
  musterbox-testkit     Mock transport, deterministic helpers
  musterbox-cli         Command-line interface
adapters/
  unity/                Unity adapter (placeholder)
  godot/                Godot adapter (placeholder)
docs/                   Architecture and ADRs
```

## Prerequisites

Install Rust via [rustup](https://rustup.rs/):

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

## Quick Start

```bash
# Verify workspace
cargo fmt --all -- --check
cargo check --workspace --all-targets
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
cargo doc --workspace --no-deps

# Run CLI
cargo run -p musterbox-cli -- version
cargo run -p musterbox-cli -- workspace-info

# Run isolation check
bash scripts/check-isolation.sh

# Full verification
bash scripts/verify-workspace.sh
```

## What Is NOT Implemented Yet

This is intentional. Step 1 establishes the foundation:

- No networking or HTTP clients
- No WebSocket connections
- No authentication logic
- No Unity bindings
- No Godot bindings
- No gameplay event submission
- No wallet operations
- No tournament logic
- No backend connection
- No production URLs

These will be implemented in subsequent steps through explicit architecture decisions.

## License

MIT OR Apache-2.0
