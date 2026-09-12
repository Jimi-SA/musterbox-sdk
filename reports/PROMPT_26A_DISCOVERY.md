# PROMPT 26A — Bevy Adapter: Repository Discovery

**Repo:** `/Users/mac/App_Projects/musterbox-sdk` · HEAD `2db1fdd` (no commits
made during 26A). This report records the state of the repository that the
Bevy adapter (26A) builds on.

---

## 1. Repo inventory (verified)

| Area | Location | Notes |
|---|---|---|
| Rust SDK core | `crates/musterbox-sdk/` | `MusterBoxSdk` handle, engine-safe entry points, `purchase_client()` |
| Core runtime | `crates/musterbox-runtime/` | manual + threaded modes, `TickBudget`, `TickResult` |
| Config | `crates/musterbox-config/` | `UnvalidatedConfig`/`ValidatedConfig`, `ValidationMode`, `MusterBoxConfig::from_json_str` |
| Transport | `crates/musterbox-transport/` | control-plane client, WS/HTTP, backoff (ADR-035) |
| Session | `crates/musterbox-session/` | `SessionManager`, bearer tokens |
| Protocol | `crates/musterbox-protocol/` | canonical messages, tags, golden fixtures |
| Security | `crates/musterbox-sdk/src/security.rs` | `check_environment_integrity`, `EnvironmentCheckResult`/`EnvironmentRisk` |
| Purchase | `crates/musterbox-sdk/src/purchase.rs` | `PurchaseClient` (mint/verify/report), `PinSession`, `PinVerifyOutcome`, `PurchasePreflight` |
| WASM runtime | `crates/musterbox-wasm/` | web facade (used by JS/TS + Cocos) |
| FFI (C ABI) | `crates/musterbox-ffi/` | 1.2.0 relays (Unity/Unreal native path) |
| JS/TS SDK | `packages/sdk-js`, `packages/sdk-ts` | browser adapters |
| Engine adapters | `adapters/{unity,godot,unreal,cocos,bevy}/` | Layer-3 relays |
| Docs | `docs/` | engine docs + `docs/decisions/` ADRs (91 files) |
| Cert suite | `verification/`, `reports/`, `scripts/` | boundary scan, checksums, package scripts |
| Release artifacts | `dist/` | per-engine packages, native libs, manifests, SBOM, checksums |

## 2. Certified boundaries (the rules the Bevy adapter must obey)

- ADR-002 rust-core-thin-adapters; ADR-081 sdk-architecture-boundaries;
  ADR-083 sdk-boundary-enforcement — adapters are **Layer 3**, zero business
  logic; the SDK owns transport, auth, session, protocol, purchases.
- ADR-019 runtime owns no engine objects; ADR-021 manual/threaded runtime modes
  (the Bevy adapter uses **manual mode**: explicit per-frame `tick`).
- ADR-020 bounded queues; ADR-025 polling instead of callbacks (the adapter
  polls events per frame).
- ADR-084 release packaging; ADR-085 GA certification; ADR-089/090 engine
  thin-boundary precedents (Unreal, Cocos). **ADR-091** is the Bevy adapter
  architecture ADR.

## 3. Native Rust SDK surface the Bevy adapter bridges (verified in source)

`MusterBoxSdk` (engine-safe, sync): `initialize(ValidatedConfig)`, `start()`,
`tick(TickBudget)`, `poll_events(max) -> Vec<SdkEvent>`, `status() ->
SdkStatus`, `session_status() -> SessionStatus`, `shutdown(ShutdownMode)`,
`authenticate(&str,&str)`, `refresh_session() -> bool`, `logout()`,
`submit_event(&str,&[u8])`, `start_wallet_stream(Option<&str>)`,
`stop_wallet_stream()`, `purchase_client() -> Arc<PurchaseClient>`.

- `SdkEvent` = `Lifecycle{state,message,timestamp_ms}` / `Session{kind,
  message,timestamp_ms}` / `Pipeline{kind,events_processed,errors,
  timestamp_ms}` / `Protocol(Value)`. Root tags emitted by the native core:
  `sdk-starting`, `sdk-started`, `configuration-accepted`, `sdk-stopping`,
  `sdk-stopped`, `session-opened`, `session-refreshed`, `session-logout-failed`,
  `session-closed`, `event-queued`, `command-processed:*`, `timer-executed:*`.
- `SdkStatus { lifecycle, session_authenticated, queue_depth,
  event_queue_depth, uptime_ms, pipeline_status }`; `SessionStatus {
  authenticated, has_valid_token, game_id, session_id }`.
- `PurchaseClient` (blocking, engine-thread safe, own current-thread Tokio
  runtime; ADR-080 secure-purchase lifecycle): `mint_pin_session(&MintRequest)
  -> Result<PurchasePreflight, SdkError>`, `verify_pin(session_id,
  session_token, pin, &VerifyRequest) -> Result<PinVerifyOutcome, SdkError>`,
  `report_security_event(&str, Value) -> Result<(), SdkError>`,
  `set_access_token(Option<&str>)`. Types `PinSession`, `PurchasePreflight`
  (`Ready`/`Blocked`), `PinVerifyOutcome` (`Valid`/`WrongPin`/`Failed`),
  `MintRequest::new(item_id, amount, purchase_id)`,
  `VerifyRequest::new(amount, destination_address, idempotency_key)`.
  **No purchase-history API exists in the native core** → the Bevy adapter
  documents that boundary (matches the Cocos purchase-boundary precedent).
- `security::check_environment_integrity() -> EnvironmentCheckResult { level,
  safe, risks }` is public at the SDK root — diagnostics can call it without
  reimplementing.

## 4. Existing Bevy adapter (25A/25B/25C) — what 26A inherits

`adapters/bevy/` crate `musterbox-bevy` 1.0.0, Bevy 0.19, rustc ≥ 1.95:
- `src/{lib,config,error,events,resources,plugin,systems}.rs`; `MusterBoxPlugin`
  validates config once, registers resources/messages/systems; Startup/Update/
  Last schedules; Bevy 0.19 message API (`MusterBoxEvent`,
  `MusterBoxCommandOutcome`).
- 13 docs (`docs/bevy/`), runnable `examples/basic.rs`, packaging
  `scripts/package-bevy.sh` (byte-reproducible), `dist/bevy/` artifact,
  manifest + SBOM entries, 26-file checksums, boundary scan extended.
- Certification trail: `PROMPT_25A/25B/25C_BEVY_*` reports (all PASS).

### Gaps 26A fills vs. the 25x surface

1. **Purchases (Phase 11)** — the biggest gap. The 25x adapter had no purchase
   bridge; 26A adds a thin `PurchaseClient` relay (mint pre-flight, PIN verify,
   security-event reporting) with typed commands/events — SDK-owned end to end.
2. **Module layout (Phase 4)** — the prompt's `components.rs`, `diagnostics.rs`,
   `auth.rs`, `purchase.rs`, `runtime.rs` are added; existing certified modules
   (`config/error/events/resources/plugin/systems`) stay intact.
3. **Auth/event typing** — `MusterBoxAuthResult` message for auth outcomes.
4. **Diagnostics + runtime status** resources and refresh.
5. **Components** — per-entity `MusterBoxPinSession` + `MusterBoxSdkAware`.
6. **ADR boundary doc** — `ADR-092-bevy-adapter-boundary.md` (ADR-091 is the
   architecture ADR; the prompt's requested filename is covered by the next
   number).
7. **Examples** — `authentication`, `events`, `purchases`.
8. **Tests** — auth, event, purchase, lifecycle + ECS integration.
9. **Docs** — `PURCHASES.md` + API_REFERENCE/EVENTS/AUTHENTICATION/ARCHITECTURE
   updates.
10. **Certification + reports** — 26A foundation report, all gates, PASS.

## 5. Environment facts

- Toolchain: rustc 1.96.0 (`aarch64-apple-darwin`); workspace MSRV 1.85
  (workspace `clippy.toml`), `bevy_ecs` 0.19 MSRV 1.95 — the latter drives the
  adapter's `rust-version = "1.95.0"`.
- Backend `localhost:4100` (ADR-084 e2e mock) is **down** — all work offline;
  purchase tests use the SDK's forced-risks path which short-circuits before
  any network call, and error paths that need no live backend.
- `target/` build artifacts were cleaned during 25C; a fresh `cargo` rebuild is
  expected.
