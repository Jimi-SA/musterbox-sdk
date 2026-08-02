# Prompt 18 — SDK Final Polish & Production Readiness Gap Closure — Acceptance Report

**Project:** Musterbox SDK — `/Users/mac/App_Projects/musterbox-sdk`
**Date:** 2026-08-01
**Scope:** Close the six production-readiness gaps identified after Prompt 17 — cross-compile toolchains (G1), real Godot FFI binaries (G2), CLI `--json` output (G3), Miri verification workflow (G4), SBOM in the release pipeline (G5), and zero clippy warnings (G6) — with tooling, CI, and documentation only (no SDK behavior changes). Miri UB/leak fixes landed as part of G4.

> This is an internal acceptance report. Changes remain **uncommitted** per project rule (never `git add`). All work is tooling/CI/docs in the SDK repo plus Miri-correctness fixes in `musterbox-ffi`.

---

## 1. Gap closure summary

| Gap | Title | Status |
|-----|-------|--------|
| G1 | Cross-compile toolchains for all 7 release targets | **CLOSED** |
| G2 | Real Godot FFI binaries (no placeholders) | **CLOSED** |
| G3 | CLI `--json` output | **CLOSED** |
| G4 | Miri verification workflow (UB + leak free) | **CLOSED** |
| G5 | SBOM in release pipeline | **CLOSED** |
| G6 | Zero clippy warnings | **CLOSED** |

**Overall verdict: PASS** — 6/6 gaps closed with tooling, CI, and docs; all mandatory verification gates green.

---

## 2. G1 — Cross-compile toolchains (`scripts/setup-cross-compile.sh`)

New one-shot bootstrap script: host detection (Darwin/Linux/Windows), rustup target install, tool install (brew `zig`/`llvm@21`; `cargo-zigbuild`, `cargo-xwin`, `cargo-ndk`), Android NDK discovery (`ANDROID_NDK_HOME` + common paths), per-OS skip messaging, and per-target verify (real `cargo build`/`cargo zigbuild`/`cargo xwin`/`cargo ndk`). Supports `--check-only` for CI.

**Verified** with `./scripts/setup-cross-compile.sh --check-only`:

```
  verify aarch64-linux-android ...
  ✓ aarch64-linux-android compiles
SUCCESS: All cross-compile toolchains installed and verified.
```

The 7 targets and the toolchains that build them (all verified this session):

| Target | Toolchain | Artifact | `file` |
|--------|-----------|----------|--------|
| `aarch64-apple-darwin` | rustup (host) | `.dylib` | Mach-O |
| `x86_64-apple-darwin` | rustup (host) | `.dylib` | Mach-O |
| `aarch64-apple-ios` | rustup | `.a` | ar archive |
| `x86_64-apple-ios` | rustup | `.a` | ar archive |
| `aarch64-linux-android` | `cargo ndk` (arm64-v8a) | `.so` | ELF |
| `x86_64-pc-windows-msvc` | `cargo xwin` (real MSVC CRT) | `.dll` | PE32+ |
| `x86_64-unknown-linux-gnu` | `cargo zigbuild` | `.so` | ELF |
| `aarch64-unknown-linux-gnu` | `cargo zigbuild` | `.so` | ELF |

Session fix: `aarch64-unknown-linux-gnu` rust-std was missing → `rustup target add`; windows requires `cargo xwin` (plain `cargo build` fails in `ring` on `assert.h`).

CI: `.github/workflows/cross-compile.yml` — 7-target matrix on ubuntu/macos/windows-latest, Android via `cargo ndk -t arm64-v8a` with NDK discovery, placeholder-artifact rejection (`wc -c`/`file`), per-target upload.

Docs: `docs/operations/CROSS_COMPILATION_GUIDE.md` (prereqs, per-OS commands, Android NDK, troubleshooting).

## 3. G2 — Real Godot FFI binaries (`scripts/package-godot.sh`)

Script rewritten to assemble **real** FFI libs from `dist/native/<triple>/` (or `target/<triple>/release/`), renamed to the exact `.gdextension` names under `addons/musterbox/bin/` — mac framework dirs, windows `.dll`, linux/android `.so`, ios `.a`. Every artifact is `file`-verified (ELF/Mach-O/PE32+/ar) and rejects `≤100`-byte placeholders. Fails unless all 10 `.gdextension` slots are populated and valid (unless `--mock` explicitly passed).

All 10 FFI release targets rebuilt this session (post-`leak_json_buffer` fix), `dist/native/` resynced from fresh `target/` builds, and the package re-created:

```
bash scripts/package-godot.sh 1.0.0-verify  →  all 10 slots OK (e.g. 864736 B dylib, 2491904 B dll, 826576 B so, 38938128 B a)
```

`unzip -l dist/musterbox-godot-1.0.0-verify.zip` confirms all 10 `bin/` entries with the fresh byte sizes; `nm` on the packaged dylib shows the exported `musterbox_*` ABI surface.

## 4. G3 — CLI `--json` output (`crates/musterbox-cli/src/main.rs`)

`--json` flag added for `ProtocolAction::Version` and `ConfigAction::Generate`; output emitted as structured JSON (machine-parseable). Formatted via `cargo fmt`.

## 5. G4 — Miri verification workflow (`.github/workflows/miri.yml` + UB/leak fixes)

### 5.1 Workflow
Push + PR on `main`, weekly cron (`0 3 * * 0`); `dtolnay/rust-toolchain@nightly` with `components: miri`; Swatinem cache; `cargo miri test -p musterbox-ffi`; `MIRIFLAGS: -Zmiri-disable-isolation` only (no leak-ignore); miri report artifact upload.

### 5.2 Correctness fixes (`crates/musterbox-ffi/src/lib.rs`)
Three classes of Miri findings fixed this session:
- **Allocator layout mismatch on dealloc**: JSON buffers were `Vec::with_capacity(len)` + `set_len` (raw pointer cast loses `Unique` provenance / exact capacity). Fixed via `leak_json_buffer(len)` helper — `Vec::with_capacity(len)` + `extend_from_slice`, `leak()`, returns `MusterBoxBuffer { data: leaked.as_mut_ptr(), length: len }`; all 5 JSON buffer sites rewritten. `get_diagnostics` had a leftover corrupt brace — fixed.
- **Leaked C allocations in tests**: tests now reclaim ownership — `free_status()` frees `error_message` via `CString::from_raw`; `invalid_shutdown_mode` frees before `destroy_sdk`; string-version tests free via `CString::from_raw`.
- **UB/leak sources removed** so Miri is clean **without** `-Zmiri-ignore-leaks`.

### 5.3 Local verification (strict gate)

```
MIRIFLAGS="-Zmiri-disable-isolation" cargo +nightly miri test -p musterbox-ffi
test result: ok. 21 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 8.88s
```

Zero leaked-allocation errors, zero undefined-behavior reports — the strict (no `-Zmiri-ignore-leaks`) gate passes.

Docs: `docs/operations/MIRI_VERIFICATION.md` (what was fixed + how to run the strict gate); RELEASE_CHECKLIST Miri step updated to the stricter command.

## 6. G5 — SBOM in the release pipeline (`scripts/generate-sbom.sh`, `scripts/validate-sbom.sh`)

- `generate-sbom.sh` — walks the Cargo dependency graph and emits an SPDX-2.3 JSON document with unique SPDXIDs and internal relationships.
- `validate-sbom.sh` — validates JSON, SPDX-2.3 schema, required fields, unique SPDXIDs, relationship resolution, and root package.
- Wired into `release.yml` ("Validate SBOM" step after `dist/sbom.spdx.json`) and `security.yml`.

**Verified:**

```
./scripts/generate-sbom.sh  → SUCCESS: SBOM generated (164487 bytes)
./scripts/validate-sbom.sh target/musterbox-sdk-sbom.spdx.json  → PASSED: SBOM validation succeeded
```

Docs: `docs/operations/SBOM_GENERATION.md`.

## 7. G6 — Zero clippy warnings

```
cargo clippy --workspace --all-targets --all-features -- -D warnings
Finished `dev` profile ... in 0.41s      (exit 0, zero warnings)
```

The 24 escaped-newline literal warnings in `musterbox-storage/src/sqlite.rs` (the only remaining clippy-warning source) were resolved by rewriting them as `concat!(...)`.

## 8. Mandatory verification (final battery)

| Gate | Command | Result |
|------|---------|--------|
| Format | `cargo fmt --all -- --check` | **PASS** (exit 0, zero warnings) |
| Lint | `cargo clippy --workspace --all-targets --all-features -- -D warnings` | **PASS** (exit 0) |
| Tests | `cargo test --workspace --all-features` | **PASS** — every `test result` line `ok`; **0 failures** |
| E2E | `cargo test -p musterbox-e2e` | **PASS** — `registration_is_verifiable_via_keycloak` (3.61s), `tournament_create_and_register` (3.05s), `wallet_lifecycle_full` (2.75s), `withdrawal_lifecycle_full` (3.91s), 3 boundary tests |
| Miri | `cargo +nightly miri test -p musterbox-ffi` (strict, no leak-ignore) | **PASS** — 21 passed, 0 failed, no UB, no leaks |
| Godot package | `bash scripts/package-godot.sh 1.0.0-verify` | **PASS** — all 10 `.gdextension` slots OK, real binaries |
| SBOM | `generate-sbom.sh` + `validate-sbom.sh` | **PASS** — SPDX-2.3 valid |
| Cross-compile | `./scripts/setup-cross-compile.sh --check-only` | **PASS** — all toolchains installed + verified |

### e2e flake note
During the full workspace run, `registration_is_verifiable_via_keycloak` intermittently 500'd. Root cause: the backend process predated a Colima container restart (stale Keycloak/axios connections) — `docker ps` showed the whole e2e stack had restarted seconds prior. After restarting the backend cleanly (`kill` + `bash scripts/e2e/up.sh`), the identical test passed standalone (3.61s) and in the full workspace gate. Not an SDK defect; documented here for future runs.

## 9. Verdict

**PASS** — All six production-readiness gaps are closed: 7-target cross-compilation tooling verified end-to-end, Godot package ships real FFI binaries for all 10 platform slots, CLI supports `--json`, Miri runs clean under the strict no-leak-ignore gate (with UB/leak fixes in `musterbox-ffi`), SBOM generation+validation is wired into release/security CI, and clippy is warning-free. All quality gates green.

## 10. Files changed (this prompt)

**New scripts**
- `scripts/setup-cross-compile.sh` (G1)
- `scripts/package-godot.sh` (rewritten, G2)
- `scripts/generate-sbom.sh`, `scripts/validate-sbom.sh` (G5)

**CI**
- `.github/workflows/cross-compile.yml` (new, G1)
- `.github/workflows/miri.yml` (new, G4)
- `.github/workflows/release.yml` (SBOM validate step, G5)
- `.github/workflows/security.yml` (SBOM validate step, G5)

**Docs**
- `docs/operations/CROSS_COMPILATION_GUIDE.md` (new, G1)
- `docs/operations/MIRI_VERIFICATION.md` (new/updated, G4)
- `docs/operations/SBOM_GENERATION.md` (new, G5)
- `docs/operations/RELEASE_CHECKLIST.md` (updated, G1/G4/G5)

**Code**
- `crates/musterbox-ffi/src/lib.rs` (G4 — `leak_json_buffer`, `free_status`, 5 JSON buffer sites, `get_diagnostics` brace, test frees)
- `crates/musterbox-storage/src/sqlite.rs` (G6 — `concat!` literals)
- `crates/musterbox-cli/src/main.rs` (G3 — `--json`)

**Artifacts**
- `dist/musterbox-godot-1.0.0-verify.zip` + `dist/native/<7 triples>/` (rebuilt with the `leak_json_buffer` fix)
- `target/musterbox-sdk-sbom.spdx.json` (G5, 315 packages / 314 relationships)
