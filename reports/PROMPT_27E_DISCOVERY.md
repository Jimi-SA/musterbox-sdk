# PROMPT 27E — Defold Ecosystem Integration, Tooling & Long-Term Certification — Discovery & Gap Analysis

**Status:** Complete (gaps G1–G10 identified; implementation plan in this document)
**Date:** 2026-08-05
**Repo:** `/Users/mac/App_Projects/musterbox-sdk` · HEAD `2db1fdd`
**Scope:** validate the production-certified Defold adapter (27A/27B/27C/27D) against
the full MusterBox ecosystem — native SDK, C ABI, WebAssembly, JS/TS, Unity, Godot,
Cocos, Bevy, Unreal, CLI, release pipeline, and certification tooling — then harden
ABI evolution readiness, developer tooling, cross-adapter consistency, long-term
maintainability, migration/upgrade validation, certification-toolchain integration,
sample certification, and the ecosystem certification. No SDK business logic;
ADR-094/095/096/083/086, ABI 1.2.0.

---

## 1. Audit method

Three focused exploration passes plus targeted file verification:

1. **Certification tooling inventory** — `crates/musterbox-certification/` (suite
   registration, platform constants, matrix generation, run scripts) and the release
   pipeline (`xtask/src/release.rs`, `.github/workflows/release.yml`).
2. **Cross-adapter consistency** — ABI surface, version metadata, event-tag
   vocabulary, configuration shape, lifecycle models, and documentation structure
   across Unity, Godot, JS/TS, Cocos, Bevy, Unreal, and Defold.
3. **Defold internals** — module layout, packaging (`package-defold.sh`), the Lua
   harness, samples, and the absence of developer tooling.

"Certified" means implemented + tested; "partial" means implemented but not
observable/verified; "gap" means missing.

## 2. Ecosystem inventory

| # | Ecosystem component | Interop status | Notes |
|---|---|---|---|
| E1 | Native SDK core (`musterbox-sdk`) | ✅ certified | 23 FFI symbols relayed; ABI 1.2.0 (`0x00010200`); `MBX_ABI_VERSION_*` in `include/musterbox_ffi.h` |
| E2 | C ABI boundary (`musterbox-ffi`) | ✅ certified | `check-abi-symbols.sh` PASS (0 missing); no adapter-owned symbols leak |
| E3 | WebAssembly / HTML5 facade | ✅ certified | `js/musterbox_web.js` relays the certified facade; stub-verified only (no browser on host) |
| E4 | JS/TS web SDK | ⚠️ partial | Same certified event/protocol model; no Defold-specific interop test (different runtime) |
| E5 | Unity adapter | ⚠️ partial | ABI 1.1.0 (`0x00010100`), 18 FFI symbols — **behind** 1.2.0; no refresh/session/purchases surface |
| E6 | Godot adapter | ✅ certified | Links Rust crates directly (no FFI relay); no ABI-version divergence by construction |
| E7 | Cocos Creator | ⚠️ partial | Web-only build; `@musterbox/cocos`; ABI-equivalent to HTML5 facade |
| E8 | Bevy adapter | ✅ certified | `musterbox-bevy` 0.19 crate; links Rust crates directly; **absent from certification matrix generator** |
| E9 | Unreal adapter | ⚠️ partial | ABI 1.2.0 (`0x00010200`); contract/structural-verified only (UBT requires engine install) |
| E10 | CLI (`musterbox-cli`) | ⚠️ partial | `certify`, `--matrix`, report generation; **no Defold package/certify integration** |
| E11 | Certification suite | ⚠️ partial | 52 tests/9 categories; **defold declared but never exercised** (no PLAT assertion) |
| E12 | Release pipeline (`xtask`) | ❌ gap | Manifest generator emits **only unity+godot**; committed manifest has 7 engines (drift) |
| E13 | CI (`ci.yml` / `release.yml`) | ⚠️ partial | `defold` job runs tests + web tests + sample syntax; **no perf regression, no defold doctor**; `verify-versions` checks Unity/Godot only |

## 3. Findings

- **G1 — certification suite never exercises Defold (E11).** `platform.rs` declares
  `DEFOLD_VERSIONS`/`DEFOLD_MINIMUM`/`DEFOLD_PACKAGE` but no PLAT scenario asserts
  them; the Rust suite cannot regress on Defold packaging facts.
- **G2 — Bevy absent from the certification matrix (E8).** `matrix.rs` emits 6 engines
  (unity/godot/js/cocos/unreal/defold); the committed release manifest includes bevy.
  Three sources of engine truth disagree: `platform.rs` constants, `matrix.rs`, and
  `xtask/src/release.rs`.
- **G3 — manifest drift / generator regression (E12).** `generate_manifest` in
  `xtask/src/release.rs` serializes a 2-engine manifest (unity+godot). The next
  `cargo xtask release --manifest-only` would clobber the committed 7-engine manifest.
  The committed manifest's `defold/musterbox-defold-1.0.0.zip` hash (`e11ea16d…`) is
  also stale vs the current artifact (`f5eecb0a…`, rebuilt during 27D).
- **G4 — Defold absent from release-pipeline version checks (E13).** `verify-versions`
  asserts Unity and Godot package versions only; Defold's `ADAPTER_VERSION` and
  `version-manifest.json` are never validated against the tag.
- **G5 — no Defold doctor/validation tooling (E12/E13).** No script packages the
  Defold gates (syntax, native suite, web suite, perf regression, boundary, ABI,
  version consistency) into one reproducible check; CI does not run perf regression
  for Defold.
- **G6 — ABI evolution readiness (E2).** The adapter relays `abi_version()` but never
  checks it against the ABI it was built for; a future ABI bump would surface as a
  runtime crash rather than a diagnosable warning.
- **G7 — documentation drift (E13).** `docs/compatibility/README.md` cites FFI ABI
  "1.1.0" (should be 1.2.0) and references a nonexistent `COMPATIBILITY_MANIFEST.md`
  (the real artifact is `dist/manifests/compatibility-manifest.json`; the doc is
  `COMPATIBILITY_MATRIX.md`). Defold docs lack a `LIFECYCLE.md` present for other
  adapters (bevy/cocos).
- **G8 — no config pre-validation helper (E1/E10).** Config shape is validated inside
  `create()` only; developers have no public, zero-SDK tool to check a config before
  wiring it into a game.
- **G9 — maintainability debt (E1).** `lua/musterbox.lua` is a 1,543-line single file;
  `tests/run_tests.lua` is 1,678 lines. The 15 `*_or_throw` wrappers repeat an
  identical `if x == nil then error(...) end; return x` shape. (The line-114 alignment
  glitch reported in the pre-audit is already clean in the current file.)
- **G10 — sample/artifact drift risk.** All 10 Defold samples exist but their scripts
  and READMEs have never been consistency-checked as a group; the packaged zip has
  drifted from the manifest hash (G3).

## 4. Implementation plan (Phases 2–10)

| Phase | Deliverables |
|---|---|
| 2 — ABI evolution readiness | `check_abi_compatibility()` (pure Lua, compares `abi_version()` against the ABI the adapter was built for), create-time warning on mismatch (graceful, no block), ABI-strategy doc section |
| 3 — Developer tooling | `validate_config()` public helper (certified-shape check, zero SDK calls); `scripts/validate-defold.sh` doctor script (syntax + native/web suites + perf regression + boundary + ABI + version consistency) |
| 4 — Cross-adapter consistency | `docs/defold/LIFECYCLE.md`; fix `docs/compatibility/README.md` ABI drift + manifest reference; document ABI-surface divergence vs Unity in discovery report |
| 5 — Long-term maintainability | Dedup `*_or_throw` wrappers via two guard helpers (behaviour-identical, test-covered); document module-boundary recommendations |
| 6 — Migration & upgrade validation | Repackage defold zip, regenerate `SHA256SUMS` + compatibility manifest so hashes match artifacts; upgrade-path doc section (version/ABI/config) |
| 7 — Certification toolchain | PLAT-007 Defold + PLAT-008 Bevy scenarios (suite 52 → 54); Bevy entry in `matrix.rs` + `known_limitations` Defold note; fix `xtask` manifest generator to all 7 engines; wire Defold into `verify-versions` + CI defold job |
| 8 — Sample certification | Consistency pass over all 10 `examples/defold-*` samples (certified config shape, lifecycle wiring, README headers) |
| 9 — Final ecosystem validation | Interop tables verified, boundary scan, ABI symbol check, artifact-hash vs manifest check, doc consistency scan |
| 10 — Ecosystem certification | Full gate run + `PROMPT_27E_ECOSYSTEM_CERTIFICATION_REPORT.md` + CHANGELOG + docs indexes |

## 5. Constraints (carried from the brief)

- No SDK business logic: every change is adapter-owned wiring/tooling/telemetry.
- No modification of certified default behaviour; new surfaces are opt-in and
  deterministic; the certified lossless FIFO path is preserved (27D).
- C++ edits are contract-level verified only (no Defold toolchain on host).
- HTML5 real-browser behaviour is stub-verified only (no browser on host).
- No live backend (`localhost:4100`) — offline posture.
- Certification crate and release-pipeline changes are verified via `cargo` on this
  host and dry-run only; the committed manifest/checksums are untracked build
  artifacts and may be regenerated.
