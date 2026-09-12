# PROMPT 25C — Bevy Adapter Boundary & Security Report

**Scope:** P2/P6 certification of `adapters/bevy/` (crate `musterbox-bevy` 1.0.0),
ADR-091. The Bevy adapter binds the **native Rust core directly** — the network,
transport, protocol, credentials, and purchases all live in the certified core,
never in the adapter.
**Result:** ✅ **PASS** — no boundary or security findings.

---

## 1. Network Boundary

- `adapters/bevy/` contains **zero network code**: no sockets, no TLS, no HTTP
  client. All connectivity lives in the certified `musterbox-transport` /
  `musterbox-runtime` core.
- `scripts/check-sdk-boundaries.sh` (extended to scan `adapters/bevy` in its
  manifest allowlist and source-ban loops) — **0 errors**, including the
  secure-purchase endpoint-path check (the single place such paths may appear
  is the SDK core).
- WebSocket connectivity is exercised only by the core's protocol/transport
  suites (offline); the adapter itself has no reachable network surface.

## 2. Storage & Persistence

- The adapter persists **nothing**: no files, no state directories, no
  credential vault, no cache. Session/status truth lives in memory in the core.
- No disk-write paths exist in the crate (verified by module inventory).

## 3. Credential & Token Handling

- `MusterBoxCommand::Authenticate { identifier, password }` → the strings are
  moved into `sdk.authenticate(...)` and **never retained** by the adapter
  (resources.rs:14 documents this invariant; `dispatch_one` passes them by
  reference into the core call and drops the command after dispatch).
- No token is ever stored in a Bevy resource. `MusterBoxSessionResource` mirrors
  only booleans/ids from `SessionStatus` (`authenticated`, `has_valid_token`,
  `game_id`, `session_id`) — no token material.
- Nothing in the adapter logs credentials (the only logging is adapter
  lifecycle/error via `tracing`; the auth command itself is not logged).

## 4. Dependency & Supply Surface

- `musterbox-bevy` depends on: `bevy_app`/`bevy_ecs`/`bevy_ecs_macros` (0.19),
  the three workspace core crates (`musterbox-config`, `musterbox-runtime`,
  `musterbox-sdk`) by **path**, `serde_json`, `thiserror`, `tracing`
  (dev-only: `tracing-subscriber`).
- The core crates are not pulled from crates.io — the artifact is a
  self-contained source tarball (`dist/bevy/musterbox-bevy-1.0.0.tar.gz`)
  consumed by path/git dependency, so the supply chain is pinned to the
  workspace sources being certified.
- SBOM (`dist/manifests/sbom.spdx.json`) records the adapter and its artifact
  (`SPDXRef-Package-331`, `-332`; relationships `DEPENDS_ON` under the root) and
  validates as SPDX JSON (334 packages, 333 relationships).
- `#![forbid(unsafe_code)]` — no unsafe third-party interaction surface from
  the adapter itself.

## 5. Input Validation & Error Hygiene

- Configuration validation is delegated entirely to the certified
  `musterbox-config` crate (`MusterBoxPlugin::new` validates once; `from_validated`
  skips re-validation). The adapter invents no validation rules.
- Command payloads are validated by the core (`submit_event` enforces non-empty
  JSON). The adapter relays verbatim.
- Error hygiene: exactly 2 adapter variants; command failures carry the core's
  canonical `MBX-SDK-###` codes via `MusterBoxErrorCode`. No invented codes, no
  swallowed errors — startup/start/tick/shutdown failures are logged with the
  core error and reflected in `MusterBoxStateValue::Failed`.

## 6. Memory & Panic Safety

- 100% safe Rust (`forbid(unsafe_code)`), single-threaded engine-bound access
  to the core via `Arc<MusterBoxSdk>` on the main thread — no data races by
  construction.
- Bounded per-frame work: `tick(tick_budget)` is core-budgeted and
  `poll_events(max_events_per_frame)` caps event forwarding (default 128),
  so a chatty core cannot starve the frame.
- Clippy `-p musterbox-bevy --all-targets --all-features` — zero findings
  (single pre-existing MSRV notice from workspace `clippy.toml` 1.85 vs
  bevy_ecs 1.95, filtered; not a crate defect).

## 7. Feature Completeness vs `@musterbox/sdk-ts`

The web SDK's surface maps to the native core as follows (ADR-091):

| sdk-ts surface | Bevy adapter |
|---|---|
| `authenticate` / `refreshSession` / `logout` | `MusterBoxCommands::{authenticate,refresh_session,logout}` |
| `submitEvent` | `MusterBoxCommands::submit_event` |
| wallet stream start/stop | `MusterBoxCommands::{start_wallet_stream,stop_wallet_stream}` |
| `getStatus` / `getSessionStatus` | `MusterBoxState` / `MusterBoxSessionResource` mirrors |
| event stream | `MusterBoxEvent` message (tag vocabulary preserved) |
| purchase API (web) | n/a on the web runtime; native purchase is core-owned via the FFI surface, not exposed through the Bevy relay |

The adapter exposes the complete engine-safe command + mirror surface; nothing
from the certified core is hidden or re-implemented.

## 8. Findings

**No boundary or security findings.** The adapter has no network, storage, or
credential-retention surface; validation and error codes are core-owned; the
crate is `forbid(unsafe_code)`; the supply chain is pinned to workspace sources
and reflected in the SBOM. Residuals are environmental (live backend down —
offline certification) and scope (wasm out of ADR-091's native direct-bind
model), both already documented in `docs/bevy/KNOWN_LIMITATIONS.md`.
