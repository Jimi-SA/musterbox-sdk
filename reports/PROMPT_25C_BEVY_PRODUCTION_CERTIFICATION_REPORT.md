# PROMPT 25C — Bevy Production Certification Report

**Repo:** `/Users/mac/App_Projects/musterbox-sdk`
**Scope:** production certification suite (P1–P12) for the **Bevy** adapter
(crate `musterbox-bevy` 1.0.0, `adapters/bevy/`, ADR-091 — native Rust-core
direct bind, pure-Rust analogue of the Unity/Unreal C-ABI model).
**Artifact:** `dist/bevy/musterbox-bevy-1.0.0.tar.gz`
(sha256 `6be5d077866e657f7300a3bb9caff4ee031eca89042a9624b0c7aacfeeda8cbd`),
repo HEAD `2db1fdd` (no commits made during certification).
**Verdict:** **PASS** — with three documented environmental/scope residuals
(live backend down; interactive in-game validation deferred; Bevy 0.19 only,
rustc ≥ 1.95 required).

---

## 0. Gate Summary

| Gate | Phase | Result |
|---|---|---|
| Architecture + integration audit | P1, P3 | ✅ PASS (see `PROMPT_25C_BEVY_ARCHITECTURE_AUDIT.md`) |
| Boundary + security review | P2, P6 | ✅ PASS (see `PROMPT_25C_BEVY_BOUNDARY_REPORT.md`) |
| Lifecycle parity + error mapping | P4 | ✅ PASS |
| Adapter runtime performance | P5 | ✅ PASS (numbers below) |
| Cross-platform / packaging | P7, P8 | ✅ PASS (native matrix via core; deterministic artifact) |
| Test inventory + coverage | P9 | ✅ PASS |
| Documentation certification | P10 | ✅ PASS (matrix row + release-docs pair added) |
| Developer experience | P11 | ✅ PASS (see `PROMPT_25C_BEVY_DX_CERTIFICATION.md`) |
| Final gates (fmt, clippy, tests, checksums) | P12 | ✅ PASS (954 workspace tests) |

## 1. P4 — Lifecycle Parity & Error Mapping

Lifecycle parity with the reference surface (SDK 1.0.0 runtime, ADR-082):
`create/validate → start → (per-frame tick + poll) → submit_event →
status/session mirrors → authenticate/refresh/logout → shutdown`.

- Verified against **real Bevy schedules** (`tests/plugin_integration.rs`, 7
  tests driving an actual `App` through `Startup`/`Update`/`Last`):
  config validation rejects bad input with diagnostics; resources + messages
  registered by `Plugin::build`; startup initializes and starts the SDK;
  startup lifecycle events are forwarded; commands dispatch and drain with one
  outcome per command; invalid commands produce the canonical `MBX-SDK-###`
  code; shutdown removes the SDK handle.
- Error codes: the adapter adds exactly 2 local variants
  (`InvalidConfig`, transparent `Sdk`); command failures carry the core's 13
  stable codes (`MBX-SDK-001..013`) via `MusterBoxErrorCode` (verified:
  `ManualTickRequired` → `MBX-SDK-011`).
- Tag vocabulary matches the native core's `emit_sdk_event` call sites:
  `sdk-starting`, `sdk-started`, `configuration-accepted`, `sdk-stopping`,
  `sdk-stopped`, `session-opened`, `session-refreshed`, `session-logout-failed`,
  `session-closed`, `event-queued`, `command-processed:*`, `timer-executed:*`.

## 2. P5 — Adapter Runtime Performance

Release-mode probe (throwaway test, removed after certification; `rustc
1.96.0`, `aarch64-apple-darwin`):

| Operation | Result |
|---|---|
| Full event classification incl. JSON payload serialization | ≈ 124 ns/op |
| Command queue push (`MusterBoxCommands::submit_event`) | ≈ 48 ns/op |
| Outcome message construction | < 1 ns/op |

The per-frame hot path (`tick` + `poll_events`) is bounded and non-blocking
(`max_events_per_frame` default 128); per-op cost is far below any realistic
per-frame budget for an ECS game loop.

## 3. P7 + P8 — Cross-Platform, Packaging, Reproducibility

- **Native direct bind (ADR-091):** the adapter binds the Rust core in-process;
  there is no wasm bridge. The native platform matrix (Windows/macOS/Linux/
  Android/iOS) is delivered by the core's FFI artifacts (in `dist/native/`)
  and certified by the core CI. This host verified `aarch64-apple-darwin`
  (rustc 1.96.0).
- **Artifact hash:** `6be5d077866e657f7300a3bb9caff4ee031eca89042a9624b0c7aacfeeda8cbd`
  — **matches `dist/manifests/compatibility-manifest.json` exactly**. (The
  25B-packaged hash `b84ecb41…` predated the 25C doc additions and the
  determinism fix; this hash is the final certified artifact and supersedes it.)
- **Reproducibility:** `package-bevy.sh` now produces **byte-identical**
  tarballs across runs (verified twice during certification). Determinism fixes
  landed this phase: pinned staged-file mtimes (`touch`), `tar --no-xattrs
  --no-acls` (drops macOS `com.apple.provenance`/quarantine records), and
  `gzip -n` (zeroed gzip header).
- **Checksums:** `dist/checksums/SHA256SUMS` → **26/26 OK** (`shasum -a 256 -c`).
- **Manifest:** `supported_engines.bevy` = `{min_version: 0.19, crate_name:
  musterbox-bevy}`; artifact hash registered. SBOM records the package
  (`SPDXRef-Package-331`) and artifact (`-332`) under the root's `DEPENDS_ON`.
- **Tarball contents verified (20 checkpoints):** Cargo.toml, src/, tests/,
  examples/, docs/ (13 docs incl. RELEASE_NOTES/KNOWN_LIMITATIONS), README;
  no `target`/`.git`/`node_modules` leakage. Size 25,551 bytes.

## 4. P9 — Test Inventory

| Suite | Count | Result |
|---|---|---|
| Adapter integration (real Bevy schedules, `adapters/bevy/tests`) | 7 | ✅ PASS |
| Adapter unit (`adapters/bevy/src/*`) | 10 | ✅ PASS |
| Adapter doctests | 2 | ✅ PASS |
| Rust workspace (`--all-features`, excl. e2e) | **954** | ✅ PASS |
| `cargo fmt --all --check` | — | ✅ PASS |
| `cargo clippy -p musterbox-bevy --all-targets --all-features` | — | ✅ PASS (zero findings; single pre-existing MSRV notice) |
| `scripts/check-sdk-boundaries.sh` | — | ✅ PASS (0 errors) |
| Runnable demo `examples/basic.rs` | — | ✅ PASS (exit 0) |
| Performance probe (release, removed) | 3 | ✅ PASS |

Coverage of the prompt's axes: integration (schedule-driven lifecycle tests +
runnable demo), real-ECS (Bevy `App`/`Update` schedules, double-buffered
`MessageReader` verification), auth (engine-safe relay command path), events
(event classification/tag/payload + lifecycle-event forwarding), lifecycle
(startup/shutdown idempotency), compatibility (boundary script + manifest +
SBOM). Purchase: the web-only purchase API does not exist on the native
core's engine-safe surface; the adapter does not fake it (documented).

## 5. P10 + P12 — Documentation & Final Gates

### 5.1 Documentation drift corrected (3 items)

1. `docs/compatibility/COMPATIBILITY_MATRIX.md` — added the `Bevy 0.19` engine
   row (was missing entirely) and a Bevy known-limitation note.
2. `docs/bevy/RELEASE_NOTES.md` + `docs/bevy/KNOWN_LIMITATIONS.md` added
   (mirrors the Unreal/Cocos convention).
3. SBOM + manifest refreshed (bevy package/artifact, updated `sbom.spdx.json`
   hash) and `SHA256SUMS` regenerated (26 files).

**Re-scan result:** the 13 `docs/bevy/` files were audited against source
(strings, error codes, message API, tag vocabulary, struct shapes) with **zero
drift**. No occurrences of invented error codes, stale API names, or wrong
struct shapes remain.

### 5.2 Residuals (not 25C failures, documented)

1. **Live backend down** — the e2e mock backend (`localhost:4100`, ADR-084)
   was not running; WebSocket/auth round-trips were not exercised live. All
   offline suites pass; a live integration run is required before production.
2. **Interactive in-game validation deferred** — the surface is verified via
   schedules, the demo, and the runnable example; a shipping Bevy title needs
   on-device validation (standard posture for all engine adapters).
3. **Bevy 0.19 only / rustc ≥ 1.95** — the adapter uses the 0.19 message API;
   `bevy_ecs` MSRV 1.95 exceeds the workspace `clippy.toml` MSRV 1.85
   (pre-existing, non-blocking notice). wasm/web is out of ADR-091's
   native-bind scope (JS adapters cover it).

## 6. Verdict

**PASS** — the Bevy adapter (SDK 1.0.0) is production-ready under the 25C
certification suite: thin Layer-3 native relay, boundary- and security-clean
(zero network/storage surface, `forbid(unsafe_code)`), lifecycle and error
surfaces matching the certified runtime, bounded per-frame hot path (~124 ns/op
event classification), **byte-reproducible** packaging with a manifest/checksum
verified artifact, complete and code-accurate docs and demo, and all automated
gates green (954 workspace tests incl. the adapter's 19, fmt/clippy clean,
26/26 checksums, 0 boundary errors). Residuals are environmental or scope,
all documented.
