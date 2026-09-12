# PROMPT 25A — Bevy Adapter: Foundation Report

**Status:** foundation complete. `musterbox-bevy` (`adapters/bevy/`) is a
working, verified thin ECS relay over the native certified Rust SDK, with docs,
a runnable example, tests, and the boundary scan extended. The remaining phase
(25B production integration + 25C certification) is scoped below.

## 1. Deliverables

| Phase | Deliverable | Status |
|---|---|---|
| 1 | `reports/PROMPT_25A_BEVY_DISCOVERY.md` | done |
| 2 | `docs/bevy/ARCHITECTURE.md` | done |
| 3 | `docs/decisions/ADR-091-bevy-adapter-architecture.md` (+ index), `scripts/check-sdk-boundaries.sh` (sections 1 + 2), workspace member in root `Cargo.toml` | done |
| 4–7 | `adapters/bevy/` crate (`lib`, `config`, `error`, `events`, `resources`, `plugin`, `systems`) | done |
| 8 | lifecycle wiring — Startup init/start, Update dispatch+tick+drain+mirror, Last shutdown | done |
| 9 | bounded per-frame drain (`max_events_per_frame` = 128) — documented + enforced | done |
| 10 | `examples/basic.rs` (runnable, verified) + `examples/bevy-basic/README.md` | done |
| 11 | unit + integration suite — **19/19 pass** (real Bevy schedules, offline) | done |
| 12 | `docs/bevy/` INSTALL, QUICKSTART, API_REFERENCE, LIFECYCLE, BEST_PRACTICES (+ ARCHITECTURE) | done |
| 13 | final gates (`cargo check`, `clippy --all-targets -D`, `fmt`, boundary scan) + this report | done |

## 2. Architecture in one paragraph

`musterbox-bevy` is a thin Rust ECS relay. Game code builds a `MusterBoxConfig`
(JSON or struct), hands it to `MusterBoxPlugin::new`, which validates it
**exactly once** through the certified `musterbox-config` crate. The plugin
inserts six resources (`MusterBoxSdkResource`, `MusterBoxConfigResource`,
`MusterBoxState`, `MusterBoxSessionResource`, `MusterBoxCommands`,
`MusterBoxPluginOptions`), registers two message channels (`MusterBoxEvent`,
`MusterBoxCommandOutcome`) via Bevy 0.19's `add_message`, and schedules five
systems: `Startup` initializes + starts the SDK; `Update` drains game commands
into the core's engine-safe entry points, ticks the manual-mode runtime with a
`TickBudget`, forwards up to 128 SDK events per frame into `Messages`, and
mirrors `SdkStatus`/`SessionStatus`; `Last` shuts the SDK down gracefully. All
business logic lives in the certified core; the adapter holds one writable
queue and read-only projections.

## 3. Verification results

- **`cargo check -p musterbox-bevy`** — clean.
- **`cargo clippy -p musterbox-bevy --all-targets --all-features`** — zero
  warnings (workspace pedantic + nursery set). Only the pre-existing workspace
  MSRV notice (clippy.toml 1.85 vs crate 1.95) remains, unrelated to the crate.
- **`cargo fmt -p musterbox-bevy --check`** — clean.
- **`cargo test -p musterbox-bevy`** — **19/19 pass** (10 unit + 7 integration
  + 2 doctests). The integration suite drives real Bevy schedules
  (`run_schedule(Startup/Update/Last)`) and asserts the relay reaches the core
  offline: invalid config rejected with core diagnostics, resources/messages
  registered, SDK initialized + Running, graceful shutdown removes the handle,
  commands dispatched + drained, invalid command → canonical `MBX-SDK-###`
  code, `sdk-started` lifecycle event forwarded.
- **Runnable example** (`cargo run -p musterbox-bevy --example basic`) —
  verified end-to-end: `SDK initialized and running` → `sdk-started` →
  demo event submitted → graceful shutdown, exit code 0.
- **Boundary scan** (`bash scripts/check-sdk-boundaries.sh`) — **PASSED, 0
  errors**, with `adapters/bevy` genuinely scanned in sections 1 and 2.

## 4. Notable decisions

1. **Native-core binding, not FFI/wasm.** Bevy is Rust; the adapter calls
   `MusterBoxSdk` directly on the game thread (ADR-091). This is the Rust
   analogue of the Unity/Unreal C-ABI model.
2. **Bevy 0.19 message API.** 0.19 removed `EventWriter`/`EventReader`/
   `Events`/`add_event`; the adapter uses `Message`/`MessageWriter`/
   `MessageReader`/`Messages` + `add_message`. This was found during
   compilation (not assumed from 0.15 docs).
3. **Single validation point.** `MusterBoxPlugin::new` validates once and
   stores the `ValidatedConfig`; the Startup system consumes a clone. No
   double validation, no adapter-side config parsing (the planned
   `UnvalidatedConfig::from_validated` does not exist in the config crate, so
   the plugin holds the validated config directly).
4. **Direct-dependency posture.** `musterbox-bevy` depends on the core crates
   via workspace path deps (`musterbox-config`, `musterbox-sdk`,
   `musterbox-runtime`), `bevy_app`/`bevy_ecs`/`bevy_ecs_macros` 0.19,
   `serde_json`, `thiserror`, `tracing`. Relative paths are `../../crates`
   (bevy sits at `adapters/bevy`, one level shallower than godot's
   `adapters/godot/rust`).
5. **`MusterBoxErrorCode` wraps the canonical code string.** Command failures
   surface `MBX-SDK-###` verbatim; `MusterBoxAdapterError` has exactly two
   variants (`InvalidConfig`, `Sdk(#[from] SdkError)`) — no adapter vocabulary.

## 5. Boundary-scan extension

`scripts/check-sdk-boundaries.sh` now scans `adapters/bevy` in section 1 (the
manifest allowlist loop) and section 2 (the source ban loop). The crate
declares no HTTP/WS client and embeds no backend endpoint URL literals; the
scan passes with 0 errors in both directions.

## 6. Known limitations

- **Bevy web (`wasm32`) target not certified** for 1.0.0 — the wasm bridge
  path belongs to the JS/TS adapters (ADR-086/087/090). Native desktop is the
  certified line (ADR-091).
- **Live backend not exercised.** `localhost:4100` (the e2e mock backend) was
  down during this phase; all lifecycle tests are offline and deterministic.
  The example documents how to point at production.
- **Bevy 0.19-only.** The adapter pins 0.19 (and MSRV 1.95.0); older Bevy
  lines are not supported.

## 7. Files touched this phase

```
docs/bevy/            ARCHITECTURE.md, INSTALL.md, QUICKSTART.md,
                      API_REFERENCE.md, LIFECYCLE.md, BEST_PRACTICES.md
adapters/bevy/        Cargo.toml, src/{lib,config,error,events,resources,
                      plugin,systems}.rs, tests/plugin_integration.rs,
                      examples/basic.rs
examples/bevy-basic/  README.md
scripts/              check-sdk-boundaries.sh (sections 1 + 2)
docs/                 decisions/ADR-091, decisions/README.md (index),
                      README.md (docs index)
Cargo.toml            workspace members: + adapters/bevy
CHANGELOG.md          [Unreleased] Added (Bevy 25A)
reports/              PROMPT_25A_BEVY_DISCOVERY.md, this report
```

Next: 25B production integration (EVENTS / AUTHENTICATION / CONFIGURATION /
DEPLOYMENT / TROUBLESHOOTING docs, packaging, compatibility manifest), then the
25C certification suite (`PROMPT_25C_BEVY_*` reports).
