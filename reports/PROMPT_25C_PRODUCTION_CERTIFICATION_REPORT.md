# PROMPT 25C — Cocos Production Certification Report

**Repo:** `/Users/mac/App_Projects/musterbox-sdk`
**Scope:** production certification suite (P1–P12) for the **Cocos** adapter
(`adapters/cocos/`, `@musterbox/cocos`, SDK 1.0.0). Mapping: ADR-091 → **ADR-090**,
"Bevy" → **Cocos** (no Bevy adapter exists in the repo; 25A/25B covered Cocos).
**Artifact:** `dist/cocos/musterbox-cocos-1.0.0.tgz`
(sha256 `832934562815d54d495fd9b9d49cda6ff4fc2fc82faf4bb6dcc90e112c7af76c`),
repo HEAD `2db1fdd` (no commits made during certification).
**Verdict:** **PASS** — with two documented environmental residuals (live backend
down; Cocos Creator editor cannot run headless here) and one pre-existing,
ADR-089-documented packaging residual (manifest `ffi_abi_version`).

---

## 0. Gate Summary

| Gate | Phase | Result |
|---|---|---|
| Architecture + integration audit | P1, P3 | ✅ PASS (see `PROMPT_25C_ARCHITECTURE_AUDIT.md`) |
| Boundary + security review | P2, P6 | ✅ PASS (see `PROMPT_25C_BOUNDARY_REPORT.md`) |
| Lifecycle parity + error mapping | P4 | ✅ PASS |
| Wrapper runtime performance | P5 | ✅ PASS (numbers below) |
| Cross-platform / wasm artifacts | P7 | ✅ PASS |
| Packaging, version metadata, reproducibility | P8 | ✅ PASS |
| Test inventory + coverage | P9 | ✅ PASS |
| Documentation certification | P10 | ✅ PASS (5 files corrected) |
| Developer experience | P11 | ✅ PASS (see `PROMPT_25C_DX_CERTIFICATION.md`) |
| Final gates (fmt, clippy, tests, checksums) | P12 | ✅ PASS (1 environmental e2e failure) |

## 1. P4 — Lifecycle Parity & Error Mapping

Lifecycle parity with the reference surface (SDK 1.0.0 runtime, ADR-082):
`create(config) → start → (per-frame drain) → submit → getStatus →
getDiagnostics → authenticate/refresh/logout → shutdown`.

- Verified end-to-end against **real wasm** in headless Chromium
  (`tests/browser/smoke.html` + `scripts/browser-smoke.mjs`, 16 assertions):
  `initialize→start→submitEvent→drain` (tags `event-queued`, `sdk-starting`,
  `sdk-started`, `configuration-accepted`), `getSessionStatus`,
  `getDiagnostics`, `SDK_VERSION` = `1.0.0`, `refresh-failed` auth rejection,
  shutdown releases the manager.
- Error codes and event tags verified against
  `crates/musterbox-wasm/src/runtime.rs`/`error.rs`. Adapter throws exactly 4
  local codes (`NOT_AVAILABLE`, `NOT_INITIALIZED`, `NOT_STARTED`, `INTERNAL`);
  runtime owns the 13 stable codes. `INVALID_ARGUMENT`, `AUTH_REJECTED`,
  `ALREADY_INITIALIZED` are not thrown; 12 runtime tags confirmed
  (`sdk-starting`, `sdk-started`, `configuration-accepted`, `sdk-stopping`,
  `sdk-stopped`, `session-opened`, `session-refreshed`, `session-logout-failed`,
  `session-closed`, `event-queued`, `command-processed`, `timer-executed`).

## 2. P5 — Wrapper Runtime Performance

Probe (throwaway, 1e6-iteration microbenchmarks in the Node runtime) on this host:

| Operation | Result |
|---|---|
| `EventDispatcher.emit` (10 listeners/event) | ≈ 7.2 ms / 1e6 |
| `getSdkEventTag` + `toPayload` | ≈ 23.3 ms / 1e6 |
| `toPayloadJson` | ≈ 190 ms / 1e6 |
| `parseJsonString` | ≈ 560 ms / 1e6 |
| `manager.submitEvent → facade` (full path) | ≈ 881 ms / 1e6 |
| `pollEvents` (empty) | ≈ 280 ms / 1e6 |
| `getStatus` | ≈ 1.19 s / 1e6 |
| `forwardConfig` | ≈ 1.2 ms / 1e6 |
| `authenticate` (mocked async) | ≈ 5 µs / call |

The per-frame hot path is the zero-allocation `emit`; even the slowest full-path
numbers are far below per-frame budgets for realistic event volumes.

## 3. P7 — Cross-Platform

- **WebAssembly:** `scripts/check-wasm-artifacts.sh` → **OK** (442653-byte wasm,
  13 frozen exports present, glue + `.d.ts` verified).
- **Browser deployment:** web-desktop target verified in real headless Chromium
  (Playwright). Platform floor documented as ES2020 + Wasm (Chromium 89+,
  Firefox 108+, Safari 16.4+).
- **Desktop/native Cocos targets:** out of scope for this release — the adapter
  binds the web facade (ADR-090) only; the purchase API on native is the C ABI
  1.2.0 surface (documented, honest boundary). Cocos Creator 3.8.x (3.8.8
  reference) is the certified engine line.

## 4. P8 — Packaging, Version Metadata, Reproducibility

- **Tarball hash:** `832934562815d54d495fd9b9d49cda6ff4fc2fc82faf4bb6dcc90e112c7af76c`
  — **matches `dist/manifests/compatibility-manifest.json` exactly**.
- **Reproducibility confirmed:** `bash scripts/package-cocos.sh 1.0.0` re-run
  produced a **byte-identical** tarball (same sha256) — npm pack is
  deterministic and the rebuild is reproducible.
- **Checksums:** `cd dist && shasum -a 256 -c checksums/SHA256SUMS` → **25/25 OK**
  (re-verified after re-pack).
- **Manifest entry:** package `@musterbox/cocos`, sdk `1.0.0`, protocol `1.0`,
  ffi ABI `1.1.0` (see residual §6.3), engines `cocos` min `3.8`, git `2db1fdd`.
- **Tarball contents verified:** README, `cc-shim.d.ts`, build-template
  `index.html`, `dist/*.js` + `*.d.ts`, `src/*.ts`, `package.json` (34 files,
  84.6 kB unpacked). No source maps or checksums inside the tarball (those live
  at the `dist/` level; corrected in `DEPLOYMENT.md`).
- **Version consistency:** `SDK_VERSION` (runtime) = `1.0.0` = package.json =
  manifest sdk version.

## 5. P9 — Test Inventory

| Suite | Count | Result |
|---|---|---|
| Adapter unit (`adapters/cocos/tests/*.test.ts`, node:test) | 61 | ✅ PASS |
| Browser smoke (real wasm, headless Chromium, 16 assertions) | 16 | ✅ PASS |
| Rust workspace (all-features, **excl.** e2e) | 935 | ✅ PASS |
| — of which certification crate (`PLAT-001..006`, etc.) | 11 | ✅ PASS |
| — wasm runtime, config, validation, protocol, ffi suites | — | ✅ PASS |
| Rust `musterbox-e2e` (`registration_is_verifiable_via_keycloak`) | 1 | ⚠️ environmental (see §6.1) |
| `cargo fmt --all --check` | — | ✅ PASS |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | — | ✅ PASS |
| `scripts/check-sdk-boundaries.sh` | — | ✅ PASS (0 errors) |
| Demo + 4 samples `tsc` against `cc-shim.d.ts` | — | ✅ PASS (exit 0) |
| `tests/types.compat.ts` compile (typescript parity guard) | — | ✅ PASS |

Coverage of the prompt's axes: integration (lifecycle tests + browser smoke),
real-ECS (Component `update`/`onDestroy` drain via demo flow + smoke shutdown),
auth (lifecycle auth + smoke rejection), events (events-typed/events tests),
lifecycle (lifecycle tests), compatibility (types.compat). Purchase: no purchase
API on the web runtime — the sample documents the native boundary (no tests
possible/faked on the web surface; consistent with the runtime).

## 6. P10 + P12 — Documentation & Final Gates

### 6.1 Documentation drift corrected (5 files)

- `docs/cocos/ARCHITECTURE.md` — `SdkEvent.type` → `deliveryClass`; removed
  non-thrown `INVALID_ARGUMENT`/`ALREADY_INITIALIZED`; corrected event-tag list;
  config-builder → forward seam; removed the non-existent `requestAnimationFrame`
  fallback claim; `EventDispatcher` no-alloc/lossless semantics.
- `docs/cocos/API_REFERENCE.md` — removed the `INVALID_ARGUMENT` row; noted the
  adapter performs no argument validation.
- `docs/cocos/LIFECYCLE.md` — `AUTH_REJECTED` → `transport-failed` /
  `backend-rejected`.
- `docs/cocos/DEPLOYMENT.md` — npm tarball contents corrected (no source maps
  inside; checksums/manifest at `dist/` level, `shasum -a 256 -c` workflow).
- `examples/cocos-auth/assets/scripts/MusterBoxAuth.ts` — `AUTH_REJECTED`
  comment → `backend-rejected`.

**Re-scan result:** zero occurrences of `INVALID_ARGUMENT`, `AUTH_REJECTED`,
`ALREADY_INITIALIZED`, `session-authenticated`, `session-expired`-as-emitted,
`buildConfig`, `MusterBoxWeb.type`, or config-builder wording remain in
`docs/cocos/` + examples. `INSTALL.md`/`TROUBLESHOOTING.md`/`EVENTS.md`/
`CONFIGURATION.md`/`AUTHENTICATION.md`/`BEST_PRACTICES.md`/`QUICKSTART.md` were
audited and are consistent with source (facade strings, error codes, `SdkEvent`
shape, narrowers).

### 6.2 Release notes + limitations

- `docs/cocos/RELEASE_NOTES.md` and `docs/cocos/KNOWN_LIMITATIONS.md` added
  (mirrors the Unreal adapter convention).

### 6.3 Residuals (not 25C failures, documented)

1. **Live backend down** — `musterbox-e2e` `registration_is_verifiable_via_keycloak`
   fails on Connection refused at `http://localhost:4100/api/v1/user/register`
   (ADR-084 backend not running in this environment). Not a Cocos regression;
   all non-e2e suites pass.
2. **Cocos Creator editor headless build** unrunnable in this environment — the
   integration surface was validated through the real-browser seam (import map +
   `window.MusterBoxWeb`) and the unit harness instead.
3. **Manifest `ffi_abi_version 1.1.0`** while the core ABI is `1.2.0` — the
   documented ADR-089 staging residual (non-host artifacts refresh on the next
   release pipeline run); the Cocos manifest entry itself is correct and its hash
   is verified.

## 7. Verdict

**PASS** — the Cocos adapter (SDK 1.0.0) is production-ready under the 25C
certification suite: thin Layer-3 relay, boundary- and security-clean, lifecycle
and error surfaces matching the certified runtime, reproducible packaging with
verified integrity, complete and code-accurate documentation and samples, and
all automated gates green (935 Rust tests, 61 adapter unit tests, 16 assertion
real-wasm browser smoke, fmt/clippy clean, 25/25 checksums, tarball hash matches
manifest). Residuals are environmental or pre-existing ADR-089 packaging
staging, all documented.
