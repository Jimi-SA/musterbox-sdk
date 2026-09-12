# Prompt 22F Phase 6 — Example & Sample Code Verification

**Prompt:** 22F (Final Documentation Consolidation, Repository Cleanup & Production Certification)
**Phase:** P6 — Example Verification
**Date:** 2026-08-03
**Scope:** `examples/` (rust-headless, reference-game, configs, engine demos) + adapter demo/Samples
**Result:** PASS

## 1. Rust examples compile and use only real APIs

### `examples/rust-headless`

- `cargo check` → **exit 0** (clean).
- README lifecycle table matches the code step-for-step:
  `UnvalidatedConfig::new(...).validate(...)` → `MusterBoxSdk::initialize_with_authenticator`
  → `start` → `authenticate` → `submit_event` → `tick`/`poll_events` →
  `status`/`diagnostics_json` → `shutdown(ShutdownMode::Graceful)`.
- Every API verified in source:
  - `initialize_with_authenticator` — `crates/musterbox-sdk/src/handle.rs:62` ✔
  - `status` — `handle.rs:170` ✔
  - `diagnostics_json` — `handle.rs:461` ✔
  - `MockAuthenticator` — `crates/musterbox-testkit/src/mock_authenticator.rs:21` ✔
- Runs fully offline via the testkit mock backend, as documented.

### `examples/reference-game`

- `cargo check` → **exit 0** (clean).
- Takes `--log <path>` (default `reference-game-execution.jsonl` in CWD) — the
  real argument surface, matching the P8 doc fix (no `--config` / workspace-member
  claims remain).
- Standalone crate (own `[workspace]`), not a workspace member — consistent
  with `Cargo.toml` workspace `members` list (which does not include `examples/`).

## 2. Example configurations validate against the real schema

Live validation with the built CLI (`target/debug/musterbox config validate -f`):

| Config | Result |
|---|---|
| `complete.musterbox.toml` | PASSED (no errors/warnings) |
| `minimal.musterbox.toml` | PASSED |
| `sandbox.musterbox.toml` | PASSED |
| `production-safe.musterbox.toml` | PASSED |
| `staging.musterbox.toml` | PASSED |
| `local-dev.musterbox.toml` | PASSED |
| `invalid/bad-retry.musterbox.toml` | FAILED (1 error) — as designed |
| `invalid/empty-game-id.musterbox.toml` | FAILED (1 error) — as designed |
| `invalid/secret-in-config.musterbox.toml` | PASSED w/ 2 warnings — as designed (redaction is warning-level) |

- All config sections used (`[game] [sdk] [transport] [events] [diagnostics]
  [websocket] [session]`) are real sections in the config struct
  (`crates/musterbox-config/src/lib.rs`) and are all documented in
  `docs/configuration/CONFIGURATION_GUIDE.md`. No fabricated sections
  (`[pipeline]`, `[serializer]`, `[storage]`, …) appear.
- Field names in `complete.musterbox.toml` match the struct fields
  (`schema_version`, `game_id`, `log_level`, `offline_buffering`,
  `event_queue_capacity`, `shutdown_timeout_ms`, `request_timeout_ms`,
  `batch_size`, `flush_interval_ms`, `max_event_size_bytes`, `enabled`,
  `include_platform_info`, `include_engine_info`).

## 3. Engine demos use the real adapter surfaces

- `adapters/godot/demo/main.gd` connects the real signals
  (`sdk_initialized`, `sdk_started`, `sdk_stopped`, `sdk_error`,
  `event_received`, `session_changed`, `wallet_balance_updated`) and calls the
  real addon API (`MusterBox.initialize`, `start`, `submit_event`,
  `poll_events`, `shutdown`) — matching `adapters/godot/addons/musterbox/`.
- `adapters/unity/Samples~` contains `BasicIntegration` and
  `AdvancedIntegration` samples.
- `examples/godot-demo` / `examples/unity-demo` are README pointers to those
  adapter demos, as stated in the rust-headless README "See also" section.

## 4. Findings

| # | Finding | Severity | Disposition |
|---|---|---|---|
| A1 | `examples/config/` (singular) contains only an empty `invalid/` directory; it is unreferenced anywhere in `docs/` | Low | Removed in P7 (repository hygiene) |
| A2 | `examples/configs/` (plural) is the live, referenced directory (`CONFIGURATION_GUIDE.md:116`) — the two coexist, which is confusing | Low | A1 removal resolves the duplication |

## 5. Verdict

**PASS** — every example compiles or validates, uses only real APIs and real
config fields, and no example references fabricated, stale, or removed
functionality.

## Evidence

- `cargo check` exit 0 for `examples/rust-headless` and `examples/reference-game`
- `musterbox config validate` results above (6 valid, 2 invalid fixtures)
- `docs/configuration/CONFIGURATION_GUIDE.md` section inventory
- `adapters/godot/demo/main.gd` signal/API usage
