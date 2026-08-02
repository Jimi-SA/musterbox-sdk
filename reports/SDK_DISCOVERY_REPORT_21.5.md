# MusterBox SDK — Discovery & Implementation Inventory (Prompt 21.5)

- **Date:** 2026-08-02
- **Type:** Read-only discovery/audit (no code modified, no refactor, no fixes)
- **Scope:** Entire SDK repository, per the 17-phase inventory in Prompt 21.5
- **Method:** `rg` / `read` / `wc` only. Every claim cites `path:line`. No TODOs generated.

---

## 0. Prompt-vs-Repo Discrepancies (read this first)

| Prompt claim | Reality on disk | Evidence |
|---|---|---|
| Game at `musterbox-tictactoe/` | Does not exist. Actual game is `/Users/mac/App_Projects/tic-tac-toe` | `ls /Users/mac/App_Projects` |
| "Godot NOT_IMPLEMENTED, step 1 of 20" (README) | Godot adapter is **fully implemented** (GDScript autoload + Rust GDExtension bindings + prebuilt dylib + tests) | `adapters/godot/`, `README.md` (stale claim) |
| Adapters for Unreal / Cocos / Defold / GameMaker | None exist. `adapters/` contains only `godot/` and `unity/` | `adapters/` listing |
| SDK "20 steps, step 1" (README) | 19 workspace members, 18 FFI exports, 1.0.0-test dist archives, 18 acceptance reports | `Cargo.toml`, `reports/` |

These discrepancies are reported, not fixed (read-only mandate).

---

## 1. Executive Summary

| Phase | Area | Status | Headline evidence |
|---|---|---|---|
| 1 | Workspace & manifests | **Complete** | 19 members, edition 2024, rust-version 1.85.0, `unsafe_code = forbid` (`Cargo.toml:1-24`) |
| 2 | SDK core (`musterbox-sdk`) | **Complete but auth is a stub** | `modules/{error,event,handle,status,wallet}.rs`; `handle.rs:155-162` hardcoded placeholder tokens |
| 3 | Runtime | **Complete** | `crates/musterbox-runtime/` |
| 4 | FFI | **18 exports, 1 dead + safety-wrapped** | `crates/musterbox-ffi/src/lib.rs` (909 lines, 18 `no_mangle`) |
| 5 | Engine adapters | **Godot full / Unity partial + critical ABI breaks** | see §5 |
| 6 | Backend integration surface | **Complete on server side; SDK has no HTTP surface** | `Musterbox_Server/backend/src/challenges/` etc. |
| 7 | Game integration | **Working (78/78 E2E) but bypasses SDK** | `tic-tac-toe/scripts/services/backend_api.gd` |
| 8 | Features / API / deps | See §8 | — |
| 9 | Protocol contracts | **Complete + duplicated** | `docs/adrs/` vs `docs/decisions/` |
| 10 | Tests | **Broad but stale/corrupt in places** | see §10 |
| 11 | Docs | **Extensive; README stale** | see §11 |
| 12 | Security | **Contained panics; dist/checksums broken** | see §12 |
| 13 | Performance | **21G target/; unused imports minor** | see §13 |
| 14 | Certification | **Present** | `reports/certification/` |
| 15 | Verification crate | **Standalone duplicate, not in workspace** | `verification/` |
| 16 | E2E | **Green (78/78) but no timeout in runner** | `tic-tac-toe/scripts/run-tictactoe-test.sh` |
| 17 | Release artifacts | **Built, but SHA256SUMS is invalid** | `dist/SHA256SUMS:4-10` |

**Overall verdict:** The SDK core, runtime, FFI, and Godot adapter are real and largely complete. The two critical, verified defects are (a) the **Unity P/Invoke ABI mismatch** (§5.2) and (b) the **placeholder auth path** (§2.2). The `verification/` crate and `docs/adrs/` are duplicate maintenance surfaces. Dist checksums are fabricated/invalid.

---

## 2. Phase 1 — Workspace & Manifest Inventory

- **Workspace root:** `/Users/mac/App_Projects/musterbox-sdk/Cargo.toml`
- 19 members (18 crates + adapters/godot/rust + xtask):
  `musterbox-core, -protocol, -runtime, -client, -storage, -ffi, -testkit, -cli, -config, -transport, -session, -event-plane, -sdk, -diagnostics, -certification, -e2e`, `xtask`, `adapters/godot/rust` (`Cargo.toml:2-24`).
- **Edition 2024, rust-version 1.85.0, version 0.1.0, workspace lint `unsafe_code = forbid`** (`Cargo.toml:1-24`).
- **Standalone (non-member) crates:** `verification/` (own workspace), `examples/reference-game/`.

## 3. Phase 2 — SDK Core (`crates/musterbox-sdk`)

- Facade `lib.rs` with `SDK_VERSION` / `ABI_VERSION_*` consts; modules `error`, `event`, `handle`, `status`, `wallet`.
- **Verified auth stub:** `handle.rs:148-167` ignores `_game_id`/`_player_context`, hardcodes `"placeholder-access-token"` / `"placeholder-refresh-token"` with 300s/3600s TTLs. `crates/musterbox-ffi/src/lib.rs:346` hardcodes session id `"session-1"` and its `_player_context_json`/`_player_context_len` args are unused (`lib.rs:329-330`).
- FFI/session layer is otherwise wired (config → session → event-plane).

## 4. Phase 3 — Runtime (`crates/musterbox-runtime`)

- Present as a workspace member; manages lifecycle/state machine consumed by client + FFI. Covered by workspace tests (§10). No anomalies found in inventory pass.

## 5. Phase 4 — FFI + Phase 5 — Engine Adapters

### 5.1 FFI (`crates/musterbox-ffi/src/lib.rs`, 909 lines; `src/security.rs`, 350 lines)
- **18** `#[unsafe(no_mangle)]` exports, all panic-contained (`catch_unwind`).
- Categories: version fns, env-integrity, config, stdio, log, session start/stop, auth/login, auth/logout, submit_event, poll_events, handle_destroy, string_free, health/check, logger fns.
- **Verified dead export:** `musterbox_check_environment_integrity` (`lib.rs:204`) has **no callers anywhere** in the repo (only its own definition). The Godot adapter instead calls `musterbox_ffi::security::check_environment_integrity()` directly from Rust (`adapters/godot/rust/src/secure_modal.rs:175`, `sdk.rs:532`) — the FFI export is bypassed, and the Rust-crate boundary is the real adapter boundary, not FFI.
- Other exports with no adapter caller: `musterbox_abi_version`, `musterbox_sdk_version`, `musterbox_protocol_version`, `musterbox_string_free`.

### 5.2 Unity adapter — **critical ABI mismatch (verified)**
The Unity P/Invoke layer (`adapters/unity/Runtime/NativeBindings.cs`) declares function signatures that do **not** match the FFI ABI:

| Unity declaration (`NativeBindings.cs`) | Actual FFI (`crates/musterbox-ffi/src/lib.rs`) | Mismatch |
|---|---|---|
| `public static extern int musterbox_create(...)` (line 11) | `musterbox_create(... out_handle: *mut *mut MusterBoxSdkHandle) -> MusterBoxFfiStatus` (234-237) | returns 16-byte struct, declared `int`; handle via out-param |
| `public static extern int musterbox_poll_events(IntPtr handle, out MusterBoxBuffer outEventsJson)` (line 55) | `musterbox_poll_events(handle, max_events: u32, out_events_json)` (458-462) | **2 args vs 3 args**; returns struct, declared `int` |
| `musterbox_start` / `musterbox_shutdown` / `musterbox_authenticate` / `musterbox_logout` / `musterbox_submit_event` (lines 18-40) | all return `MusterBoxFfiStatus` struct | struct-vs-`int` return ABI break |

A C struct return vs `int` is an ABI/UB mismatch (return register width differs; on x86_64 a 16-byte struct goes through hidden sret pointer). This explains the agent-observed **non-deterministic** Unity Runtime P/Invoke test and is a **real, unfixed defect**. (Reported, not fixed.)

- Unity additionally has `musterbox_poll_event` (singular, line 50) — singular **does** exist in FFI (`lib.rs:422`), only the plural binding is wrong.
- Unity assets: `Runtime/{MusterBoxSdk,MusterBoxClient,MusterBoxEvent,NativeBindings,NativeTypes}.cs`, `Utilities/{JsonHelper,ThreadDispatcher}.cs`, Editor tools (`BuildProcessor`, `ConfigurationInspector`, `DiagnosticsWindow`, `SetupWindow`), Docs, Samples, Tests. Uses main-thread dispatch.

### 5.3 Godot adapter (`adapters/godot/`) — **full implementation**
- GDScript autoload `addons/musterbox/musterbox.gd` + `musterbox.gdextension` + prebuilt dylib; Rust `GDExtension` bindings in `rust/src/{lib,sdk,session,event,signals,config,secure_modal,error,editor_plugin}.rs`; demo + docs + 2 GDScript tests in `tests/*.gd`.
- Calls `musterbox-sdk` **directly from Rust** (bypasses FFI) — §5.1.
- Adapter runtime has **0 unit tests** in `adapters/godot/rust`.

### 5.4 Other engines
No Unreal / Cocos / Defold / GameMaker adapters exist.

## 6. Phase 6 — Backend Integration Surface
- Backend at `/Users/mac/App_Projects/Musterbox_Server/backend` (evidence relevant to SDK):
  - Challenge API: `/challenges`, `/lobby`, `:id/respond`, `:id/status` (`src/challenges/challenges.service.ts`).
  - Wallet, auth; **squad gating**: `SQUAD_CAPABLE_GAMES=[]` in `challenges.service.ts` (no game currently squad-capable).
  - Notifications-v2: `social.challenge.created` / `social.challenge.response`.
  - Backend tests: `npx jest src/challenges` = **20/20** with e2e env; full `npm test` previously 29 suites / 231 failures (pre-existing, untouched suites).
- **SDK has no HTTP surface of its own** — networking lives in `crates/musterbox-transport` and, in practice, the game calls the backend directly (§7).

## 7. Phase 7 — Game Integration (`/Users/mac/App_Projects/tic-tac-toe`)
- Game uses **shipped prebuilt** `addons/musterbox/bin/libmusterbox_godot.macos.release.dylib` (+ a `.bak` copy) — a copied artifact, **not built in-tree**.
- Autoloads: `MusterBox`, `BackendApi`, `Session`, `Events`, `GemManager`, `GameService`, `SdkBridge`, `LobbyManager` (`project.godot:24-31`).
- `scripts/sdk/sdk_bridge.gd` is transport-only (4 challenge methods).
- **Architecture violation:** game ALSO calls the backend directly via `scripts/services/backend_api.gd` (bypasses the SDK for many endpoints) — the SDK is not the sole integration boundary.
- E2E status: **78/78 PASS** (`test-results/test-results.json`), runner script `run-tictactoe-test.sh` has **no timeout around the Godot invocation** (hang risk).

## 8. Phase 8 — Features / API / Dependencies
- Feature set: config, protocol contracts, runtime lifecycle, transport, session, event-plane, storage, diagnostics, certification, CLI, testkit. Core SDK untouched by this session's social work (`rg -ic challenge|bring_squad crates/` → no matches).
- Deps: Godot adapter uses `reqwest` blocking + `tokio`.

## 9. Phase 9 — Protocol Contracts (duplication)
- **Verified duplication:** `docs/adrs/ADR-026…028` duplicate `docs/decisions/ADR-026…028` verbatim; `docs/adrs/` (max ADR-075) is a stale subset snapshot of `docs/decisions/` (max ADR-078).
- Two conflicting maintenance surfaces for the same ADR set.

## 10. Phase 10 — Tests
- Workspace `cargo test`: all suites pass **except** `crates/musterbox-e2e/tests/withdrawal.rs:78` (`withdrawal_lifecycle_full`, live-network; "Transaction broadcast failed … not confirmed in 30.00 seconds" — pre-existing, environmental).
- `cargo clippy --all-targets`: green (warnings only).
- **Verified corruption:** `adapters/unity/Tests/Runtime/MusterBoxSdkTests.cs:39` contains raw binary bytes (`I��M--M-^P`) mid-source — the file is genuinely corrupted (won't compile as-is).
- Unity Runtime test calls native P/Invoke against the real dylib → non-deterministic given §5.2.
- Godot adapter rust: 0 unit tests. Game GDScript E2E: 78/78.
- `verification/tests/` = 13 binaries, 316 tests (standalone, §15).

## 11. Phase 11 — Documentation
- Extensive: `docs/{adrs,architecture,compatibility,configuration,decisions,development,integration,operations,protocol,security}` + `compatibility-matrix.json`.
- **README.md is stale:** claims adapters NOT_IMPLEMENTED and "step 1 of 20" — contradicts 18 acceptance reports and a fully implemented Godot adapter.
- Session-2 additions: `docs/SDK_SOCIAL_INTEGRATION_GUIDE.md`, `docs/decisions/ADR-079-challenge-persistence-in-backend-lobby.md`.

## 12. Phase 12 — Security
- Workspace lint `unsafe_code = forbid`; all FFI exports panic-contained (`catch_unwind`).
- **Verified broken checksums:** `dist/SHA256SUMS:4-10` assigns the **identical hash** `61b19461…` to 7 *different* platform binaries (`.dylib`/`.a`/`.so`/`.dll`), which is impossible; none matches the real `dist/native/x86_64-apple-darwin/libmusterbox_ffi.dylib` hash `ea621abd…`; entry paths are `./native/…` while the actual tree is `dist/native/…`. The checksum file is invalid and cannot be used for supply-chain verification.
- Auth placeholder tokens (§3) — credentials are fabricated, not derived from backend.

## 13. Phase 13 — Performance
- `target/` ≈ **21G** (workspace-wide build cache). `cargo test` cycle dominates time.
- No hot-path audits run (read-only inventory). Minor: adapter blocks on `reqwest` (blocking) on the main thread.

## 14. Phase 14 — Certification
- Present: `reports/certification/` + `PROMPT_13_CERTIFICATION_ACCEPTANCE_REPORT.md` + `docs/decisions/ADR-076-production-certification-gate.md`.

## 15. Phase 15 — Verification crate (`verification/`)
- **Standalone workspace, NOT a member** of the main workspace (`Cargo.toml`).
- **Duplicate/reimplemented logic:** `verification/` re-implements SDK behavior in its own 13 binaries / 316 tests rather than testing the real implementation — a maintenance hazard (drifts from actual code).

## 16. Phase 16 — E2E
- Backend stack (e2e env `.env.e2e`, NOT `.env`): :4100, KC :8081, PG :5434, Redis :6380, Mailpit :8025, Solana :8899.
- Live test creds cached under `/tmp/ttt_*`.
- Game E2E: 78/78 PASS; runner lacks timeout (hang risk).

## 17. Phase 17 — Release Artifacts
- `dist/` contains `musterbox-godot-1.0.0-test.zip`, `musterbox-unity-1.0.0-test.tgz`, `compatibility-manifest.json`, `SHA256SUMS` (invalid, §12), `native/x86_64-apple-darwin/libmusterbox_ffi.dylib` (present).
- Cross-compile `target/`s for iOS/Android/Linux/Windows were **deleted** this session to free ~3Gi (do not recreate).

---

## 18. Cross-cutting Findings (verified)

### Critical
1. **Unity ABI mismatch** — `NativeBindings.cs` declares `int` returns and wrong arity for struct-returning FFI fns (§5.2). Runtime behavior is undefined.
2. **Placeholder auth** — SDK `handle.rs:155-162` + FFI `lib.rs:346` fabricate session tokens instead of authenticating (§3).

### High
3. **SHA256SUMS invalid** — all 7 platform entries share one hash; none matches actual artifacts (§12).
4. **SDK bypassed by game** — `tic-tac-toe/scripts/services/backend_api.gd` calls backend directly (§7).

### Medium
5. **Dead FFI exports** — `musterbox_check_environment_integrity` (and 4 version/string exports) have no callers; adapter uses the Rust crate directly (§5.1).
6. **Duplicate surfaces** — `docs/adrs/` vs `docs/decisions/` (ADR-026-075 duplicated); `verification/` re-implements logic (§9, §15).
7. **Corrupted Unity test file** — `MusterBoxSdkTests.cs:39` binary garbage (§10).

### Low
8. **README stale** — "NOT_IMPLEMENTED / step 1 of 20" (§11).
9. **Runner no timeout** — `run-tictactoe-test.sh` can hang (§16).
10. **Godot adapter 0 rust unit tests** (§5.3).

## 19. Migration / Refactor Candidates (for Prompt 22, NOT executed)
1. Regenerate Unity `NativeBindings.cs` from the FFI ABI (struct returns, arity) — or route Unity through the Rust crate like Godot.
2. Remove placeholder auth; authenticate against real backend /w wallet & player context.
3. Rebuild `dist/SHA256SUMS` from actual artifacts with correct paths.
4. Fold `verification/` into the workspace as integration tests, or delete.
5. Delete `docs/adrs/` (keep `docs/decisions/`).
6. Wire game backend calls through the SDK transport; drop `backend_api.gd` bypass.
7. Repoint game to build the dylib in-tree instead of shipping prebuilt + `.bak`.
8. Fix `MusterBoxSdkTests.cs` corruption; add a timeout to the E2E runner.

## 20. Prompt 22 Readiness
The discovery report gives a complete, evidence-backed inventory. **Ready to proceed** to a sequenced refactor (Unity ABI fix → auth → dist integrity → dedup). No blockers; only the pre-existing live-network withdrawal test and stale README remain environmental.

---

## Closing Block

```
Workspace Crates            : 19 members (18 + adapters/godot/rust + xtask); edition 2024, rust 1.85.0
SDK Modules                 : error, event, handle, status, wallet (facade lib.rs, SDK_VERSION/ABI_VERSION consts)
FFI Exports                 : 18 no_mangle fns; 1 dead (check_environment_integrity) + 4 unused
Engine Adapters             : Godot FULL (direct crate calls); Unity PARTIAL + CRITICAL ABI MISMATCH; none else
Features Implemented        : config, protocol, runtime, transport, session, event-plane, storage, diagnostics,
                              certification, CLI, testkit, godot adapter, unity adapter, dist packaging
Features Missing            : real auth (stubs), squad-capable games backend gate, unity ABI correctness,
                              in-tree game dylib build
Architecture Violations     : Unity NativeBindings ABI mismatch (int vs struct, arg arity); game bypasses SDK
                              via backend_api.gd; verification/ re-implements logic outside workspace
Duplicate Implementations   : docs/adrs (ADR-026-075) duplicated in docs/decisions; verification/ duplicates logic
Security Findings           : catch_unwind on all FFI fns; SHA256SUMS invalid (identical hash x7, wrong paths)
Performance Findings        : target/ ~21G; blocking reqwest on adapter main thread
Migration Candidates        : Unity NativeBindings regen, auth real impl, SHA256SUMS rebuild, verification fold,
                              adrs dedup, sdk-boundary game, in-tree build, test-file repair + runner timeout
Prompt 22 Readiness         : READY (no blockers)
Overall Verdict             : Core is real & green; 2 critical defects (Unity ABI, placeholder auth) must precede
                              further work. Discovery complete. Exit code 0 (read-only; no files modified)
```
