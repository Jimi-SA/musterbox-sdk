# PROMPT 25B — Bevy Adapter: Production Integration Report

**Status:** production integration complete. `musterbox-bevy` 1.0.0 ships the
production docs, a runnable demo, a verified source-distribution tarball, and a
compatibility-manifest + checksum trail. The remaining gate is the 25C
production-certification suite (`PROMPT_25C_BEVY_*` reports).

## 1. Deliverables

| # | Deliverable | Status |
|---|---|---|
| 1 | `docs/bevy/EVENTS.md` — tag vocabulary, message delivery model, command outcomes | done |
| 2 | `docs/bevy/AUTHENTICATION.md` — engine-safe auth relay, session mirror, security invariants | done |
| 3 | `docs/bevy/CONFIGURATION.md` — schema, defaults, validation modes, file parsing, environments | done |
| 4 | `docs/bevy/DEPLOYMENT.md` — consumption (path/git), artifact, production config, versioning | done |
| 5 | `docs/bevy/TROUBLESHOOTING.md` — build/runtime/config/message-API pitfalls | done |
| 6 | `scripts/package-bevy.sh` → `dist/bevy/musterbox-bevy-1.0.0.tar.gz` (verified contents) | done |
| 7 | Compatibility manifest: `bevy` engine entry + artifact hash | done |
| 8 | Checksums: `dist/checksums/SHA256SUMS` regenerated (26 files) and verified | done |
| 9 | Runnable demo (`examples/basic.rs`) + `examples/bevy-basic/README.md` | done |
| 10 | This report | done |

## 2. Architecture in one paragraph

The production surface is the same thin relay as 25A, now fully documented and
packaged. Game code issues `MusterBoxCommands` (authenticate / refresh /
logout / submit_event / wallet stream) drained once per `Update` into the
core's engine-safe entry points; the poll system ticks the manual-mode runtime
and forwards `SdkEvent` messages (`MusterBoxEvent`) bounded to
`max_events_per_frame`; `MusterBoxState` / `MusterBoxSessionResource` mirror
core status every frame. Configuration is validated exactly once by the
certified config crate. The distribution tarball carries the crate + certified
docs + sample, consumed by path/git dependency (the core crates are not on
crates.io).

## 3. Verification results

- **Quality gate (packaging script):** `cargo test -p musterbox-bevy` (19/19)
  and `cargo clippy -p musterbox-bevy --all-targets --all-features` run before
  any artifact is produced.
- **Tarball verified:** 20 checkpoints pass (Cargo.toml, src/, tests/,
  examples/, docs/, README present; no `target`/`.git`/`node_modules` leaked).
  Size 19,642 bytes.
- **Checksums:** `generate-checksums.sh` → 26 files; `shasum -a 256 -c` verifies
  all 26 (25 previous artifacts + the new Bevy tarball).
- **Manifest:** `dist/manifests/compatibility-manifest.json` now declares
  `bevy` (`min_version 0.19`, `crate_name musterbox-bevy`) with the artifact
  hash `b84ecb41a902cbfc8be9d70301681cd4a96f8dab9b7b5e854261d240b9ddf73b`.
- **Boundary scan:** `scripts/check-sdk-boundaries.sh` still passes with 0
  errors (the adapter is scanned in sections 1 and 2).

## 4. Notable decisions

1. **Source-distribution tarball instead of a `.crate`.** `cargo package`
   cannot resolve the unpublished workspace core crates as crates.io
   dependencies, so the artifact is a self-contained source tarball consumed by
   path/git dependency — consistent with how a Bevy game already vendors engine
   plugins.
2. **Bevy 0.19 message API as the public event surface.** The docs teach
   `MessageReader`/`MessageWriter` and the one-frame double-buffered semantics;
   troubleshooting covers the legacy-API migration explicitly.
3. **Docs mirror the other engine adapters** (`docs/unreal/`,
   `docs/cocos/`): same INSTALL / QUICKSTART / API_REFERENCE / LIFECYCLE /
   EVENTS / AUTHENTICATION / CONFIGURATION / DEPLOYMENT / TROUBLESHOOTING set,
   plus BEST_PRACTICES and ARCHITECTURE.
4. **Packaging gates on the full test suite.** `package-bevy.sh` refuses to
   produce an artifact unless tests and clippy pass — matching
   `package-cocos.sh`'s gate-first posture.

## 5. Known limitations

- **Live-backend verification deferred.** `localhost:4100` (the e2e mock
  backend) was down during 25B; runtime behavior was verified offline
  (deterministic lifecycle tests + runnable demo). The 25C suite will note the
  single live-backend gate as environment-blocked.
- **Bevy web target not packaged/certified** for 1.0.0 (ADR-091); the wasm
  bridge belongs to the JS/TS adapters.
- **Single toolchain verified.** Built and tested on
  `aarch64-apple-darwin` (rustc 1.96.0); the native platform matrix is covered
  by the core's CI, not re-run per adapter.

## 6. Files touched this phase

```
docs/bevy/            EVENTS.md, AUTHENTICATION.md, CONFIGURATION.md,
                      DEPLOYMENT.md, TROUBLESHOOTING.md (new)
scripts/              package-bevy.sh (new)
dist/bevy/            musterbox-bevy-1.0.0.tar.gz
dist/manifests/       compatibility-manifest.json (bevy entry + hash)
dist/checksums/       SHA256SUMS (26 files, verified)
adapters/bevy/        examples/basic.rs (runnable demo)
examples/bevy-basic/  README.md
```

Next: 25C certification — architecture audit, boundary report, DX
certification, and the production-certification report (`PROMPT_25C_BEVY_*`).
