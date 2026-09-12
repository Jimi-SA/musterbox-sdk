# PROMPT 25C — Bevy Adapter DX Certification

**Scope:** P11 certification of the developer experience for `musterbox-bevy`
1.0.0 (ADR-091).
**Result:** ✅ **PASS** — first-time journey, sample, docs, type safety and
diagnostics all verified; 2 minor non-blocking findings with fixes applied.

---

## 1. First-Time Journey (mapped to shipped docs)

1. **Install** — `docs/bevy/INSTALL.md`: consume the source tarball via path/git
   dependency (core crates are unpublished, so `cargo add` from crates.io is not
   available); Bevy 0.19 + rustc 1.95.0+ prerequisites.
2. **Wire up** — `docs/bevy/QUICKSTART.md`: `App::new().add_plugins(MusterBoxPlugin::new(...))`
   with the two-line config + plugin snippet; read events with `MessageReader`.
3. **Configure** — `docs/bevy/CONFIGURATION.md`: JSON schema, defaults,
   `ValidationMode`, file parsing, per-environment values.
4. **Learn the surface** — `API_REFERENCE.md` (plugin, commands, messages,
   resources), `EVENTS.md` (tags, double-buffer semantics), `LIFECYCLE.md`,
   `AUTHENTICATION.md` (engine-safe relay), `BEST_PRACTICES.md`,
   `DEPLOYMENT.md` (packaging/versioning), `TROUBLESHOOTING.md` (build/runtime/
   config/message-API pitfalls), `ARCHITECTURE.md`, `RELEASE_NOTES.md`,
   `KNOWN_LIMITATIONS.md`.
5. **Run a demo** — `examples/basic.rs` (headless) + `examples/bevy-basic/README.md`.

All 13 docs share the naming and structure of the other engine adapters, so an
integrator moving from the Unreal/Cocos/Godot docs finds the same orientation.

## 2. Sample (verified against the real API)

`examples/basic.rs` compiles against the crate's public API and runs
end-to-end with **exit 0**: init → `sdk-started` (read via `MessageReader` in a
`demo` system ordered `after(musterbox_poll_events)`) → `submit_event` →
`AppExit::Success` after two frames → graceful shutdown. It uses `tracing_subscriber`
for observability and requests exit only when the SDK is confirmed running —
a realistic, copy-pasteable integration baseline.

## 3. Type Safety & Discoverability

- All outbound/inbound surfaces are strongly typed: `MusterBoxCommand` enum,
  `MusterBoxEvent(SdkEvent)` wrapper with `kind()`/`tag()`/`payload()` accessors,
  `MusterBoxStateValue`, `MusterBoxErrorCode`, `SessionStatus` mirror.
- The `prelude` re-exports the plugin, options, commands, events, resources,
  states and the config crate types (`MusterBoxConfig`, `UnvalidatedConfig`,
  `ValidationMode`, `Environment`) — one `use musterbox_bevy::prelude::*;`.
- Bevy 0.19 **message API** is used correctly (`Message` derive,
  `MessageWriter`/`MessageReader`, `App::add_message`); the docs teach the
  double-buffered one-frame-delay semantics explicitly, preventing the classic
  same-frame-miss trap.

## 4. Error-Message Quality

- `MusterBoxAdapterError` displays joined core validation diagnostics
  (`"invalid MusterBox configuration: game_id cannot be empty"`) — verified by
  unit test.
- Command failures carry the canonical `MBX-SDK-###` code + human message on
  `MusterBoxCommandOutcome`; the adapter never manufactures its own codes.
- Failures are `tracing::error!`/`warn!` logged with the core error and
  reflected in `MusterBoxStateValue::Failed` so game code can react.

## 5. Tooling

- `cargo test -p musterbox-bevy` — **19/19** pass (10 unit, 7 integration,
  2 doctests). Doctests double as compile-checked API samples.
- `cargo clippy -p musterbox-bevy --all-targets --all-features` — clean
  (only the pre-existing MSRV notice).
- `cargo fmt --all --check` — clean.
- `scripts/package-bevy.sh` runs the test + clippy gate before producing the
  artifact, and rejects unwanted dirs (`target`, `.git`, `node_modules`).
- `cargo test --release` perf probe (throwaway, removed) confirms the hot path:
  full event classification incl. JSON payload ~124 ns/op, command queue push
  ~48 ns/op, outcome construction <1 ns/op.

## 6. Documentation Certification

Cross-checked `docs/bevy/` against source (strings, error codes, message API,
tag vocabulary, struct shapes):

- `MusterBoxEvent` shape, `tag()` semantics, `MusterBoxEventKind` — match
  events.rs.
- Message API (`add_message`, `MessageReader`, double buffer) — matches plugin.rs
  and bevy 0.19.
- Error surface (2 variants, `MBX-SDK-###`) — matches error.rs.
- Tags (`sdk-started`, `session-opened`, `session-refreshed`, `session-closed`,
  `session-logout-failed`, `command-processed:*`, `timer-executed:*`,
  `event-queued`, `configuration-accepted`, `sdk-stopping`, `sdk-stopped`) —
  match the core's `emit_sdk_event` call sites.
- `SessionStatus` / `SdkStatus` mirrors — match resources.rs.
- Install/consume instructions — match the packaged artifact.

**Findings applied this run:**
1. `COMPATIBILITY_MATRIX.md` — added the `Bevy 0.19` engine row (was missing
   entirely) and Bevy known-limitation note.
2. Added `docs/bevy/RELEASE_NOTES.md` + `docs/bevy/KNOWN_LIMITATIONS.md`
   (mirrors the Unreal/Cocos convention).
3. SBOM + manifest refreshed with the bevy package/artifact and updated
   `sbom.spdx.json` hash; `SHA256SUMS` regenerated (26 files, verified).

## 7. Findings

**PASS with 2 non-blocking findings (both fixed):** the compatibility matrix
lacked the Bevy row, and the release-docs pair (`RELEASE_NOTES.md`,
`KNOWN_LIMITATIONS.md`) was missing. Both are now shipped. No remaining DX gaps
for a Bevy integrator.
