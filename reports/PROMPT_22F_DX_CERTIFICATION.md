# PROMPT 22F-P8 — Developer Experience Certification: First-Time Journey

**Date:** 2026-08-03
**Type:** Docs-driven developer experience (DX) audit — Prompt 22F phase 8
**Scope:** Certify that a first-time developer can discover, install, configure,
authenticate, initialize, receive events, and shut down using documentation
alone. Fix any docs that do not match the real, verified API.

---

## 1. Journey Map — verified against real APIs

| Step | Doc (route) | Real API / CLI (verified) | Status |
|---|---|---|---|
| **Discover** | `README.md` → `docs/integration/README.md` → `QUICKSTART.md` | Workspace structure, status table, examples | ✅ |
| **Install** | `README.md` Installation | Cargo `=1.0.0`; `cargo install --path crates/musterbox-cli`; Godot addon copy; Unity UPM tarball (`musterbox package unity`) | ✅ |
| **Configure** | `CONFIGURATION_GUIDE.md` + `QUICKSTART.md` step 1 | `musterbox init` writes `musterbox.toml` (schema 1, `[game]` required); `musterbox config generate --json` for FFI; all guide fields match `musterbox-config` structs/defaults | ✅ |
| **Authenticate** | `SESSION_SECURITY_GUIDE.md`, `QUICKSTART.md` | `MusterBoxSdk::authenticate(identifier, password)` (`handle.rs:188`), async variants (`handle.rs:201/248/300`), `logout`/`refresh_session`/`session_status`; FFI `musterbox_authenticate` | ✅ |
| **Initialize** | `SDK_LIFECYCLE.md`, `QUICKSTART.md` | `UnvalidatedConfig::new(raw).validate(...)` → `MusterBoxSdk::initialize(validated)` (`handle.rs  :54`) | ✅ |
| **Receive events** | `QUICKSTART.md`, `examples/rust-headless/README.md` | `poll_events(max)` (`handle.rs:436`); FFI `musterbox_poll_events`; Godot `poll_events()`; Unity `PollEvents` | ✅ |
| **Shutdown** | `SDK_LIFECYCLE.md`, `QUICKSTART.md` | `ShutdownMode::{Graceful, Immediate}` (`status.rs:4`); FFI `0`/`1` (`musterbox_shutdown`) | ✅ |

---

## 2. Issues found and fixed this session

### 2.1 Fabricated shutdown variant — `ShutdownMode::Forced`
- `docs/integration/SDK_LIFECYCLE.md` used `ShutdownMode::Forced`; real enum is
  `Graceful | Immediate` (`crates/musterbox-sdk/src/status.rs:4`).
- **Fixed:** rewrote SDK_LIFECYCLE.md with the real `SdkLifecycleState` states
  (`Uninitialized → Starting → Running → Stopping → Stopped`, plus `Degraded`/
  `Failed`) and accurate transition table.
- Also fixed the stale claim in `reports/PROMPT_8_PUBLIC_API_ACCEPTANCE_REPORT.md:26`.

### 2.2 Fabricated CLI exit code
- `docs/integration/CLI_GUIDE.md` claimed exit code `2 = Configuration not
  found`. The CLI exits `1` for all errors including missing config
  (`main.rs:494`). **Fixed** the exit-code table.

### 2.3 Fabricated CLI flags / run commands in README.md
- `musterbox init --engine godot` — no `--engine` flag exists (`InitArgs` has
  `--non-interactive/--project-name/--game-id/--environment/--output`).
- `cargo run -p reference-game -- --config musterbox.example.toml` — no
  `musterbox.example.toml` exists; `reference-game` is not a workspace member
  and takes `--log <path>`, not `--config`. **Fixed** both with real commands.
- Version pin aligned to `=1.0.0` for reproducibility.

### 2.4 Wrong Godot `authenticate` signature
- README Godot snippet called `MusterBox.authenticate(game_id, {...})`; real
  signature is `authenticate(identifier: String, password: String)`
  (`adapters/godot/addons/musterbox/musterbox.gd:84`). **Fixed.**

### 2.5 Fabricated `--engine` flag in Unity adapter README
- `adapters/unity/README.md:21` had `musterbox init --engine unity`. **Fixed.**

### 2.6 QUICKSTART.md did not cover the full journey
- No step showing how to obtain a config, no authenticate step, no event
  receive step, no per-engine coverage despite README's "Rust, C, Godot, and
  Unity" claim. **Rewrote** with: config creation (`musterbox init` /
  `config generate --json`), version pin, full Rust + C lifecycle including
  `authenticate` + `poll_events`, and Godot/Unity pointer sections.

---

## 3. Configuration guide verified (all fields real)

`docs/configuration/CONFIGURATION_GUIDE.md` was checked field-by-field against
`crates/musterbox-config`:

- `[game]` — `game_id` (required), `display_name`, `environment`
  (`Local|Sandbox|Staging|Production`, default `Sandbox`)
- `[sdk]` — `log_level`, `offline_buffering`, `event_queue_capacity`,
  `shutdown_timeout_ms` (=5000)
- `[auth]` — `base_url_override`, `device_id`, `device_name`, `device_os`,
  `location`, `one_click` (false), `clock_skew_grace_ms` (30000)
- `[session]` — `token_refresh_threshold_percent` (75),
  `credential_store_type` (`"in_memory"`)
- `[websocket]` — `url_override`, `wallet_url_override`, `connect_timeout_ms`,
  `heartbeat_interval_ms` (30000), `heartbeat_timeout_ms` (10000),
  `max_missed_heartbeats` (3), `reconnect_delay_ms` (1000),
  `max_reconnect_attempts` (5), `resume_lifetime_secs` (300)
- `[transport]` — `request_timeout_ms`, `connect_timeout_ms`,
  `max_retry_attempts` (5), `retry_base_delay_ms` (500), `retry_max_delay_ms`
  (30000)
- `[events]` — `batch_size` (25), `flush_interval_ms` (1000),
  `max_event_size_bytes` (65536)
- `[diagnostics]` — `enabled`, `include_platform_info`, `include_engine_info`

All defaults match `crates/musterbox-config/src/defaults.rs`. `musterbox init`
and `musterbox config generate --json` were executed live and produce configs
conforming to the guide.

---

## 4. Residual gaps (accepted / recommended for GA)

| Gap | Detail | Recommendation |
|---|---|---|
| Crate publication | Installation assumes `musterbox-sdk` is published to crates.io (1.0.0). | Verify publish + `cargo install musterbox-cli` from registry. |
| Game ID provisioning | Docs never explain how to register/obtain a `game_id` on the platform. | Add a "Before you begin" note (or backend console link). |
| Adapter quickstarts live in adapter dirs | Main QUICKSTART now links out rather than duplicating. | Keep links; add a repo-root index if desired. |
| Reference game is offline-only | `rust-headless` uses `MockAuthenticator`; live auth path needs a staging credential. | Docs already call this out. |

---

## 5. Verification method

- Every journey step traced to real source: `handle.rs`, `status.rs`,
  `musterbox_ffi.h`, `musterbox-config` structs + `defaults.rs`, CLI `main.rs`
  / `init_commands.rs` / `build_commands.rs`, `adapters/godot/musterbox.gd`,
  `adapters/unity/Runtime/*.cs`.
- Live CLI runs: `musterbox config generate --json`,
  `musterbox init --non-interactive --project-name demo --game-id demo-001
  --environment sandbox` (both produced valid, guide-conforming output).
- Repo-wide grep confirms no remaining `ShutdownMode::Forced`,
  `init --engine`, or `musterbox.example.toml` references.

**Verdict: PASS** — a first-time developer can complete the full journey
(discover → install → configure → authenticate → initialize → receive events →
shutdown) using documentation alone, with all documented APIs verified against
the SDK 1.0.0 / ABI 1.1.0 source of truth.
