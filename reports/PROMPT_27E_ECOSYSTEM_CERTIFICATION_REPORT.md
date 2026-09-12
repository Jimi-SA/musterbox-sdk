# PROMPT 27E — Defold Ecosystem Integration, Tooling & Long-Term Certification — Certification Report

**Status:** PASS
**Date:** 2026-08-05
**Repo:** `/Users/mac/App_Projects/musterbox-sdk` · HEAD `2db1fdd`

---

## Objective

Validate the production-certified Defold adapter (27A/27B/27C/27D) against the full
MusterBox ecosystem — native SDK, C ABI, WebAssembly, JS/TS, Unity, Godot, Cocos,
Bevy, Unreal, CLI, release pipeline, certification tooling — then harden ABI
evolution readiness, developer tooling, cross-adapter consistency, long-term
maintainability, migration/upgrade validation, certification-toolchain integration,
sample certification, and the ecosystem certification. No SDK business logic;
ADR-094/095/096/083/086, ABI 1.2.0. The user approved including both cross-cutting
certification fixes: the xtask manifest generator emitting all 7 engines, and the
Defold PLAT-007 + Bevy PLAT-008 scenarios (suite 52 → 54).

---

## Deliverables

| Item | Location | Notes |
|---|---|---|
| ABI evolution readiness | `adapters/defold/lua/musterbox.lua` | `check_abi_compatibility()` — pure Lua, compares `abi_version()` against the built-for ABI (`EXPECTED_ABI_PACKED = 0x00010200`, `EXPECTED_ABI_STRING = "1.2.0"`, `format_abi()`); `create()` logs a warning on mismatch but never blocks; HTML5 returns `{web=true}` |
| Developer tooling | `adapters/defold/lua/musterbox.lua`, `scripts/validate-defold.sh` | `validate_config(config)` — public certified-shape pre-check, table or JSON string, zero SDK calls, returns `true` or `nil, err`; doctor script runs 5 gates: [1/5] syntax, [2/5] native + web suites, [3/5] perf regression, [4/5] ABI/version consistency (`ADAPTER_VERSION` == workspace, FFI header 1.2.0, `EXPECTED_ABI_PACKED`), [5/5] SDK boundary scan — **ALL DEFOLD GATES PASS** |
| Cross-adapter consistency | `docs/defold/LIFECYCLE.md` (new), `docs/compatibility/README.md` | Lifecycle doc (state machine, core + app lifecycle tables, HTML5 focus helpers, collection reload/reset) matching the bevy/cocos doc set; compatibility README ABI drift fixed (1.1.0 → 1.2.0) and `COMPATIBILITY_MANIFEST.md` reference corrected to `dist/manifests/compatibility-manifest.json` (the real doc is `COMPATIBILITY_MATRIX.md`) |
| Maintainability | `adapters/defold/lua/musterbox.lua` | 15 `*_or_throw` wrappers deduped behind four guard helpers (`raise_on_failure`, `raise_on_error`, `raise_on_async_error`, `raise_on_nil`) with `error(msg, 3)` preserving game call-site semantics; behaviour-identical, full test coverage retained |
| Migration & upgrade validation | `dist/defold/musterbox-defold-1.0.0.zip`, `dist/checksums/SHA256SUMS`, `dist/manifests/compatibility-manifest.json` | Zip repackaged byte-reproducibly (double-pack `cmp` verified) → new SHA-256 `e80af3cf1206ff31ef13c9c05c5b2aaad1fdf45a45457400e646495633b8a3f8`; `SHA256SUMS` regenerated (28 files, `shasum -a 256 -c` OK); manifest regenerated via xtask so the defold entry hash **matches** the artifact (G3/G10 drift eliminated) |
| Certification toolchain | `crates/musterbox-certification/src/`, `xtask/src/release.rs`, `.github/workflows/*`, `scripts/run-certification.sh` | PLAT-007 `defold_minimum_version` + PLAT-008 `bevy_minimum_version` scenarios; `BEVY_VERSIONS/BEVY_MINIMUM/BEVY_CRATE` constants; suite 52 → 54 (`CERTIFICATION_TEST_COUNT`); `matrix.rs` emits 7 engines + Defold contract-only known-limitation; xtask `certified_engines()` emits all 7 engines (`engine_spec()` + `DefoldSpec {min_version, extension_name, ffi_abi_version}`) with serialization test; `verify-versions` now checks Defold `ADAPTER_VERSION`; CI defold job runs perf regression + doctor; release package job runs the production certification suite |
| Samples | `examples/defold-basic/` + all 10 samples | Consistency pass: certified config shape everywhere; `musterbox_basic.script` extended to demo `validate_config()` + `check_abi_compatibility()`; README updated; syntax-checked |
| Test harness | `adapters/defold/tests/run_tests.lua`, `tests/musterbox_native.lua` | **74 native + 23 HTML5** (exit 0) incl. `check_abi_compatibility` + `validate_config` API-surface and web-behaviour coverage; line-114 alignment glitch in the test file fixed; `abi_version()` no longer records a call (matches C++ side-effect-free getter) |

---

## Gap coverage (from `reports/PROMPT_27E_DISCOVERY.md`)

| Gap | Fix | Verified |
|---|---|---|
| G1 — certification suite never exercises Defold | PLAT-007 `defold_minimum_version` scenario registered in `suite.rs` | suite 54/54 PASS |
| G2 — Bevy absent from certification matrix | `matrix.rs` bevy entry (0.19, crate `musterbox-bevy`) + `known_limitations` count 6 | `compatibility-matrix.json` lists 7 engines incl. bevy |
| G3 — manifest generator emits 2 engines | xtask `certified_engines()` all 7 engines; manifest regenerated | defold entry `{min_version 1.6.5, extension_name musterbox, ffi_abi_version 1.2.0}`; artifact hash matches |
| G4 — Defold absent from version checks | `verify-versions` checks Defold `ADAPTER_VERSION` | release.yml verified (dry-run) |
| G5 — no Defold doctor | `scripts/validate-defold.sh` (5 gates) | ALL DEFOLD GATES PASS |
| G6 — ABI evolution readiness | `check_abi_compatibility()` + non-blocking create-time warning | native + web tests green |
| G7 — doc drift | LIFECYCLE.md added; compatibility README ABI + manifest reference fixed | docs scan clean |
| G8 — no config pre-validation | `validate_config()` public helper (zero SDK calls) | native + web tests green |
| G9 — `*_or_throw` duplication | 4 guard helpers, behaviour-identical | full suite green |
| G10 — sample/artifact drift | sample consistency pass + byte-reproducible repackage + hash reconciliation | `shasum -c` OK; manifest hash == artifact |

---

## Ecosystem interop (from discovery E1–E13)

| # | Component | Final status | Notes |
|---|---|---|---|
| E1 | Native SDK core | ✅ certified | 23 FFI symbols, ABI 1.2.0 (`0x00010200`) |
| E2 | C ABI boundary | ✅ certified | `check-abi-symbols.sh` PASS — 13 artifacts, 0 missing, full 23-symbol contract |
| E3 | WebAssembly / HTML5 facade | ✅ certified (stub) | web suite 23 green; `check_abi_compatibility` → `{web=true}` |
| E4 | JS/TS web SDK | ⚠️ partial (pre-existing) | same certified event/protocol model; no cross-runtime interop test |
| E5 | Unity adapter | ⚠️ partial (pre-existing) | ABI 1.1.0 / 18 symbols — documented divergence, out of 27E scope |
| E6 | Godot adapter | ✅ certified | links Rust crates directly; no ABI divergence by construction |
| E7 | Cocos Creator | ⚠️ partial (pre-existing) | web-only build, facade-equivalent |
| E8 | Bevy adapter | ✅ certified | now **in** the certification matrix (G2) |
| E9 | Unreal adapter | ⚠️ partial (pre-existing) | ABI 1.2.0; contract/structural-verified only (no engine install) |
| E10 | CLI | ⚠️ partial (pre-existing) | no Defold package/certify integration |
| E11 | Certification suite | ✅ certified | 54 tests / 9 categories; defold + bevy exercised |
| E12 | Release pipeline (xtask) | ✅ certified | manifest generator emits all 7 engines (regression test added) |
| E13 | CI / release.yml | ✅ certified | defold perf regression + doctor in CI; defold in `verify-versions`; certification suite in release package job |

---

## Verification gates

| Gate | Command | Result |
|---|---|---|
| Certification suite | `bash scripts/run-certification.sh` | **54 executed / 54 passed — PRODUCTION READY** (report + `compatibility-matrix.json` regenerated) |
| Defold native + web | `luajit tests/run_tests.lua` (+ web harness) | **74 native + 23 HTML5, exit 0** |
| Perf regression | `tests/perf_regression.lua` | PASS (lossless default path preserved) |
| Defold doctor | `bash scripts/validate-defold.sh` | ALL DEFOLD GATES PASS (5/5) |
| ABI symbols | `bash scripts/check-abi-symbols.sh dist/native/*/*` | PASSED — 13 artifacts, 0 missing, full 23-symbol contract |
| SBOM | `bash scripts/validate-sbom.sh dist/manifests/sbom.spdx.json` | OK — valid SPDX-2.3, 338 packages, 337 relationships |
| Secrets | `bash scripts/check-secrets.sh` | PASSED — 0 potential secrets |
| fmt | `cargo fmt --check` (workspace + xtask) | clean |
| clippy | `cargo clippy --workspace --all-targets -- -D warnings` (+ xtask) | exit 0 (pre-existing bevy MSRV warning noise only) |
| Build | `cargo build --workspace` | PASS (2m21s; freed 4.6G `target/debug/incremental` after transient disk-full) |
| Cert crate unit tests | `cargo test -p musterbox-certification` | 11/11 green (incl. `default_suite_contains_54_tests`) |
| xtask unit tests | `cargo test` in `xtask/` | green (`certified_engines_covers_all_seven_engines`) |
| Manifest/artifact reconciliation | `shasum -a 256` vs `compatibility-manifest.json` | defold hash matches the packaged zip |
| Checksums | `shasum -a 256 -c dist/checksums/SHA256SUMS` | 28/28 OK |

## Exclusions

- **`cargo test --workspace` e2e:** `crates/musterbox-e2e/tests/keycloak_verify.rs:14` (`registration_is_verifiable_via_keycloak`), `tournament.rs:20` (`tournament_create_and_register`), `wallet_lifecycle.rs:16` (`wallet_lifecycle_full`), `withdrawal_lifecycle_full` fail in this offline posture (need keycloak/backend on `localhost:4100`). **Pre-existing environmental failures, unrelated to 27E** (zero e2e diffs).
- C++ edits are contract-level verified only (no Defold toolchain on host); HTML5 is stub-verified (no browser on host).
- Unity 1.1.0 ABI divergence and other partial components (E4/E5/E7/E9/E10) are documented, pre-existing, and out of scope.
- No commits made; `dist/` artifacts (manifest/checksums) are untracked, regenerable build outputs.

---

## Conclusion

**PROMPT 27E — PASS.** The Defold adapter is now validated against the full MusterBox
ecosystem and hardened for long-term evolution: ABI drift is detectable at runtime
(`check_abi_compatibility`), configs are pre-checkable (`validate_config`), the
certification suite actually exercises Defold and Bevy (54/54, PLAT-007/008), the
release pipeline can no longer clobber the 7-engine manifest (xtask regression test +
all-7 emission), release/CI gate Defold (`verify-versions`, doctor, perf regression,
production certification run), and packaging/manifest hashes are reconciled to the
byte-reproducible artifact. All gates green; the only failing tests are the known
pre-existing offline-gated e2e suite.
