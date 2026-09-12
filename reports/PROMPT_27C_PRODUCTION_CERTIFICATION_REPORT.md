# PROMPT 27C — Defold Production Readiness, Developer Experience & Release Certification — Certification Report

**Status:** PASS
**Date:** 2026-08-05
**Repo:** `/Users/mac/App_Projects/musterbox-sdk` · HEAD `2db1fdd`

---

## Objective

Fix every 27C audit finding on the MusterBox Defold adapter (F1 critical
native hook wiring, C1 critical config shape, C2 purchase contract docs,
F2–F5 web contract honesty, D1–D8 distribution defects), add developer
experience + diagnostics + stress coverage, make release packaging
byte-reproducible, update all docs/samples, and certify the result. Hard
constraints carried over: the adapter stays a thin relay (ADR-094/095, ABI
1.2.0) with zero business logic, and no commits are made by 27C.

---

## Deliverables

| Item | Location | Notes |
|---|---|---|
| Config validation (C1) | `adapters/defold/lua/musterbox.lua` | Strict `{schema_version=1, game={game_id=...}}`; legacy `game_id` rejected with actionable error; JSON configs decoded/validated/re-encoded |
| Global wiring (F1) | `adapters/defold/lua/musterbox.lua` | `_G.musterbox = M` at require time so native `lua_getglobal` lifecycle hooks resolve |
| Web honesty (F2–F5) | `adapters/defold/lua/musterbox.lua` | Flat web status projection (no `has_valid_token`), async `refresh_session` + `refreshed` event, native-only `refresh_session_or_throw`, honest `abi_version`/`protocol_version`/`sdk_version` on web |
| Error observability (P3) | `adapters/defold/lua/musterbox.lua` | `on_error`/`off_error`/`get_error_count`; `_log(severity, msg)` via Defold `log` |
| Tests (P7) | `adapters/defold/tests/run_tests.lua` | **49 native + 20 HTML5** (exit 0); DX validation, global wiring, error observability, stress (1000 lifecycle cycles, 10k-event burst @64/frame, malformed-config/payload fuzz) |
| Stubs | `adapters/defold/tests/musterbox_native.lua`, `tests/stubs-web/html5.lua` | Certified purchase/status/version shapes; no fake ABI fields |
| Perf harness | `adapters/defold/tests/perf.lua` | Certified config shape; figures unchanged within noise |
| Samples (P6) | `examples/defold-{basic,auth,events,gameplay,purchases,runtime}/` | All 6 configs → certified shape; purchases rewritten to `{item_id,amount,purchase_id}` contract; runtime sample → `window.set_listener`; gameplay `session-refreshed` → `refreshed` |
| Docs (P2/C2/F2–F5) | `docs/defold/` (14 files) | `TROUBLESHOOTING.md` added; CONFIGURATION/PURCHASES rewritten; web divergences + `on_error` in API_REFERENCE/KNOWN_LIMITATIONS/BEST_PRACTICES; RELEASE_NOTES 27C |
| Reproducible packaging (P5/P8) | `scripts/package-defold.sh`, `package-docs.sh` (+ unreal, godot) | Pinned mtimes, sorted `zip -qX` feed, `--no-xattrs` + `gzip -n` |
| Release pipeline (D2/F4) | `.github/workflows/release.yml`, `ci.yml` | Defold packaged → layout-verified → GPG-signed → attached + reproducibility gate; new CI `defold` job (native + web suites, sample syntax) |
| Manifest / SBOM | `dist/manifests/compatibility-manifest.json` | Defold `min_version` `1.0` → `1.6.5`; SBOM reconciled at 338 packages |
| CHANGELOG | `CHANGELOG.md`, `README.md` | 27C entry; stale `ABI 1.1.0` → `1.2.0` |
| Reports | `reports/PROMPT_27C_DISCOVERY.md`, this file | Discovery + certification |

---

## Genuine bugs fixed

- **F1 (critical) — dead native lifecycle hooks.** `lua_getglobal("musterbox")`
  in `src/musterbox_defold.cpp` never resolved because the documented
  `require` pattern binds locally. Native builds shipped with no per-frame
  drain and no focus pause/resume. Fixed with `_G.musterbox = M`.
- **F2 — fabricated `has_valid_token`** on web `get_session_status`.
- **F3 — synchronous `refresh_session` claim** on web (actually async).
- **F4 — fabricated `abi_version`/`protocol_version`** on web.
- **F5 — docs claimed a fake web event id** for `submit_event`.
- **C1 (critical) — verbatim JSON passthrough + legacy config shape**; strict
  certified shape enforced with actionable errors.
- **C4 — nonexistent `sys.set_listener`** in the runtime sample.
- **D — non-reproducible packaging, wrong `min_version`, Defold absent from
  the release pipeline, stale ABI 1.1.0, SBOM count mismatch.**

---

## Test summary

| Suite | Tests | Result |
|---|---|---|
| Native (LuaJIT 2.1, Lua 5.1) | 49 | PASS |
| HTML5 (web stubs) | 20 | PASS |
| **Lua total** | **69** | **PASS** |
| Perf harness | 80k events | 46.7k evt/s total (dispatch 52.3k, frame-budget 37.8k, fanout 13.7M) |
| Workspace crates | all | PASS (sole failure: pre-existing offline E2E — `musterbox-e2e` keycloak, needs `localhost:4100`; unrelated to 27C) |
| Clippy | workspace, all targets/features | PASS (`-D warnings`) |
| ABI symbols | 13 native artifacts | PASS (23/23 symbols each) |
| Boundary scan | `check-sdk-boundaries.sh` | PASS (0 errors) |
| Secrets scan | `check-secrets.sh` | PASS (0 secrets) |
| Checksums | `dist/checksums/SHA256SUMS` | PASS (27/27 verify) |
| Reproducibility | defold zip + docs tar.gz | PASS (byte-identical two-run `cmp`, mock and real binaries) |

Coverage highlights:
- **DX:** legacy `game_id` rejected (table + JSON string) with the certified
  shape in the message; malformed certified configs rejected; unknown extra
  fields tolerated (serde parity); global wiring verified; `on_error` fires
  for throwing callbacks and failed web async ops with `{source, op,
  event_type}` context.
- **Stress:** 1000 create/start/shutdown/destroy cycles; 10k-event burst at
  the 64-event frame budget (lossless); 500 web lifecycle cycles; fuzz of
  malformed configs and payloads.
- **Web contract:** `submit_event` → `{accepted=true}`; flat status
  projection; async refresh + `refreshed`; version metadata honesty; `on_error`
  on failed async op.

---

## Artifact hashes

| Artifact | SHA-256 |
|---|---|
| `dist/defold/musterbox-defold-1.0.0.zip` | `f5eecb0a21d5faec54fdf71e0d91f85059a499752714d113f4c5dc3792a2c06a` |
| `dist/docs/musterbox-docs-1.0.0.tar.gz` | `43c6b5a6615abfe5474bc3e5e691a236d1a0046a6a18a66b95d073358ddd8861` |
| `dist/manifests/compatibility-manifest.json` | `2dc03d186a147fe1d2a330e9268799aa6923481ec35760b21e753d39758b118c` |
| `dist/manifests/sbom.spdx.json` (unchanged — Cargo.lock stable) | `ed7abc2b5b8a55f1c7125bfa242ad167b03a116407ff7be4c80f94dcdc2cb932` |

All 27 files in `dist/checksums/SHA256SUMS` verify from `dist/`. The defold
zip and docs tar.gz are byte-reproducible: a rebuild with no input changes
reproduces the exact hash above (verified with real native binaries; the
manifest/SBOM are regenerated at release time by `cargo xtask release`).

---

## Certification statements

1. **Config contract certified (C1).** `create` accepts exactly the certified
   `schema_version 1` shape and rejects every legacy/malformed variant with an
   actionable message; JSON-string configs are validated, not passed through.
2. **Native hooks certified (F1).** The module global is set at require time;
   `src/musterbox_defold.cpp` lifecycle hooks resolve on native.
3. **Web contract certified (F2–F5).** Every web divergence from the native
   surface is now honest, documented, and stub-tested — no fabricated fields,
   synchronous claims, or event ids.
4. **Purchase contract certified (C2).** Docs and the sample match the
   certified `{item_id, amount, purchase_id}` / `{ready,...}` / `{valid,
   payload}` / `{reported}` shapes.
5. **Distribution certified (D).** Byte-reproducible packaging, corrected
   `min_version` (1.6.5), Defold packaged/signed/attached in release CI with a
   reproducibility gate, SBOM count reconciled (338).
6. **Diagnostics certified (P3).** `on_error`/`get_error_count` + `_log` give
   production users a structured error surface.
7. **Boundaries held.** No endpoint literals, networking, secrets, or business
   logic in the adapter; thin relay per ADR-094/095.
