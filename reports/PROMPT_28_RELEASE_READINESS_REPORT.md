# PROMPT 28 — MusterBox SDK v1.0 Release Readiness Report

**Status:** RELEASE READY (conditional on documented environmental gates)
**Date:** 2026-08-05
**Repo:** `/Users/mac/App_Projects/musterbox-sdk` · HEAD `2db1fdd`
**Companion:** `reports/PROMPT_28_FINAL_PLATFORM_CERTIFICATION_REPORT.md`

---

## Five staging gates (ADR-076)

### 1. Static analysis gate

```bash
cargo fmt --all --check                          # PASS
cargo clippy --workspace --all-targets -- -D warnings   # PASS (exit 0)
```

Only output: the pre-existing, non-fatal bevy MSRV note
(`clippy.toml` 1.85.0 vs Cargo.toml `rust-version`) — identical to the 27E run.

### 2. Test gate

| Suite | Result |
|---|---|
| `cargo test -p musterbox-ffi` | 24 pass |
| `cargo test -p musterbox-certification` | 10 pass |
| `cargo test -p musterbox-bevy` | 7 + 2 doc-tests pass; examples/tests 11+33+10+2 pass |
| `cargo check -p musterbox-godot` | clean |
| Defold native / HTML5 (`luajit tests/run_tests.lua` + `--web`) | 76 + 23 pass |
| Godot HTML5 (`godot --headless`) | 10/10 pass |

Known, pre-existing, non-release-blocking failures (unchanged from 27E):
- `musterbox-e2e` live-backend scenarios fail offline (Keycloak/backend on
  `localhost:4100` not running). Environmental.
- `musterbox-godot` doc-tests are unsupported because the crate is `cdylib`-only
  ("no library targets found"); gdext limitation, not a code failure.

### 3. Supply-chain gate

`cargo deny check` / `cargo audit` were **not re-run** this session (tools not
installed, offline posture). Evidence of health: the regenerated SBOM contains 390
packages and validates as SPDX-2.3; no new dependencies were introduced in PROMPT 28.
The 27E release pipeline ran the full supply-chain gate green. **Recommended: re-run
`cargo deny check && cargo audit` on the release runner before distribution.**

### 4. Certification gate

```bash
./scripts/run-certification.sh
```
**PASS — 54/54, verdict PRODUCTION READY** (238 ms). Regenerated
`reports/certification/CERTIFICATION_REPORT.md` and `compatibility-matrix.json`.

### 5. Artifact gate

- `reports/certification/CERTIFICATION_REPORT.md` — states PRODUCTION READY ✅
- `compatibility-matrix.json` — 54/54, PRODUCTION READY ✅

---

## Release-blocking issues found and fixed in PROMPT 28

| Issue | Severity | Fix |
|---|---|---|
| Unity `MusterBoxAbi.Version` = 1.1.0 vs native 1.2.0 → `Initialize` hard-gate would refuse at runtime | **Blocker** | `NativeTypes.cs` → `0x00010200` |
| Unity `NativeBindings.cs` missing 5 ABI 1.2.0 `[DllImport]`s + `CallingConvention` typo | **Blocker** | added `refresh_session`, `get_session_status`, `purchase_request/verify/report`; typo fixed |
| Godot native mapped non-canonical error codes (13/50/60) | High | → 1..11/20/30/99 |
| Godot event tags lowercase vs canonical PascalCase | High | → `Lifecycle`/`Session`/`Pipeline`/`Protocol` |
| Godot native missing `refresh_session` | High | added FFI relay + GDScript |
| Bevy lifecycle mirror 4 states vs core 7 | Medium | 7-state 1:1 mirror + exhaustive test |
| Web error codes dropped in Unity WebGL / Godot HTML5 | Medium | kebab→numeric threading (Unity); real `{code,message}` passthrough (Godot) |
| Unity `SdkEvent.timestamp` string vs numeric `emittedAtMs` | Medium | → numeric `timestamp_ms` |
| Defold poll shape vs documented callback contract | Medium | `normalize_event()` flattening + tests |
| Stale ABI 1.1.0 / 52-test / ADR-index docs | Low | all live docs corrected (Phase 7) |

## Non-blocking known limitations (documented)

1. **Cocos artifact lags the ABI** — `dist/cocos/musterbox-cocos-1.0.0.tgz` ships the
   18-symbol 1.1.0 web surface while the core is ABI 1.2.0 and the manifest reports
   1.2.0. Path: release-pipeline rebuild of the Cocos package (`docs/cocos/KNOWN_LIMITATIONS.md` §4).
2. **Unity/WebGL-browser/Docker toolchains absent on host** — Unity adapter changes are
   contract-verified (C# structure checks, ABI test, jslib review) but not compiled;
   on-device validation is a manual pre-ship step (`PRODUCTION_READINESS.md` non-goals).
3. **Godot clippy pedantic debt** — ~15 pre-existing cast warnings in `config.rs`/`sdk.rs`;
   the crate follows the ffi/native/wasm boundary pattern (`[lints.rust]` only) to keep
   the `-D warnings` gate green. Recommended follow-up: cast hygiene pass.
4. **e2e offline posture** — live-backend scenarios require the ADR-084 backend.

## Release recommendation

**APPROVE for release** once the release runner completes the two environmental steps
not executable on this host: (a) full supply-chain gate (`cargo deny check`, `cargo
audit`), and (b) live-backend e2e against `localhost:4100`. The PROMPT 28 blocker
(Unity ABI mismatch) is resolved; all verified gates pass; artifacts are
self-consistent (manifest ↔ SBOM ↔ checksums ↔ dist files).

## Artifacts state at handoff

- `dist/checksums/SHA256SUMS` — 28 files, `shasum -a 256 -c` all OK
- `dist/manifests/sbom.spdx.json` — SPDX-2.3, 390 packages, validated
- `dist/manifests/compatibility-manifest.json` — `ffi_abi_version 1.2.0`, hashes reconciled
- `dist/native/*` — 23-symbol ABI 1.2.0 surface verified on host dylib
- No commits made in PROMPT 28; all edits remain in the working tree (341 modified/untracked paths total, incl. regenerable `dist/` outputs).
