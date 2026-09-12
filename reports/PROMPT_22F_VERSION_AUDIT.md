# PROMPT 22F — Version Consistency Audit

**Date:** 2026-08-03
**Phase:** 3
**Scope:** Every version-bearing surface: SDK, ABI, protocol, config schema,
Cargo, package.json, plugin.cfg, compatibility artifacts, docs.

---

## 1. Version surface map

| Version | Truth source | Value | Distributed in |
|---|---|---|---|
| SDK | `Cargo.toml` workspace `version` | `1.0.0` | all 18 crates (`version.workspace = true`), Godot rust crate, Unity `package.json`, `plugin.cfg` |
| FFI ABI | `musterbox-ffi` `ABI_VERSION_{MAJOR,MINOR,PATCH}` | `1.1.0` (packed `0x010100`) | `musterbox_abi_version()`, matrix, manifest |
| Protocol | `musterbox-protocol::ProtocolVersion::CURRENT` | `1.0` (two-part) | matrix, manifest, `musterbox protocol version` |
| Config schema | `musterbox-config::ConfigSchemaVersion::CURRENT` | `1` | matrix, manifest, `config generate`, docs |
| Rust | workspace `rust-version` / `edition` | `1.85.0` / `2024` | docs |
| Engines | certification constants (`platform.rs`) | Unity min `2020.3` (4 versions); Godot min `4.2` (`4.2`,`4.3`) | matrix, manifest, docs |

## 2. Verified consistent (no conflicts)

- **SDK 1.0.0** — single source `Cargo.toml:26`; every crate, adapter, and
  artifact derives from it. No `0.x` or mismatched semver anywhere in docs,
  manifests, or `CHANGELOG.md`.
- **ABI 1.1.0** — `musterbox-ffi` constants (`1/1/0`), packed `0x010100`,
  18 `pub unsafe extern "C"` exports; matches `CHANGELOG.md`, `docs/adrs/ADR-048`,
  `compatibility-matrix.json`, `compatibility-manifest.json`.
- **Protocol 1.0** — two-part, non-semver, everywhere it matters:
  `musterbox-protocol` `Display` prints `1.0`; `compatibility-matrix.json`,
  `compatibility-manifest.json`, `docs/protocol/PROTOCOL_VERSIONING.md`,
  `musterbox sdk version` and `musterbox protocol version` all report `1.0`.
- **Config schema 1** — `ConfigSchemaVersion::CURRENT.0 == 1`; `config generate`
  emits `schema_version = 1`; `CONFIGURATION_GUIDE` and manifests agree.
- **Rust 1.85.0 / edition 2024** — workspace `Cargo.toml:27-28`; docs agree
  (`DOCTOR_COMMAND.md`, `ADR-071`, `rust-headless/README.md`).
- **Engine versions** — Unity/Godot min+versions identical across
  `crates/musterbox-certification/src/scenarios/platform.rs`,
  `compatibility-matrix.json`, `compatibility-manifest.json`,
  `docs/compatibility/COMPATIBILITY_MATRIX.md`.
- **Canonical sources** cited by `docs/operations/COMPATIBILITY_MANIFEST.md`
  all exist (`PROTOCOL_VERSION`, `CURRENT_PROTOCOL_VERSION`,
  `ConfigSchemaVersion::CURRENT`, `ABI_VERSION_*`).

## 3. Discrepancies found (flagged, not modified — code-level)

### D1 — Duplicate `ProtocolVersion` type in `musterbox-core`
`crates/musterbox-core/src/lib.rs:52` defines its own three-part, semver-style
`ProtocolVersion { major, minor, patch }` (Display `1.0.0`). It is used only by
`SdkVersion::current()` (`lib.rs:44`) and the top-level CLI command
`musterbox version`, which prints:

```
Protocol:  1.0.0
```

This contradicts the two-part protocol contract (`musterbox-protocol`, Display
`1.0`) that every other surface uses.

- **Affected:** `musterbox version` (top-level) output.
- **Not affected:** `musterbox protocol version`, `musterbox sdk version`,
  manifests, matrix, docs — all report `1.0`.
- **Recommendation (follow-up, out of 22F doc-only scope):** have
  `SdkVersion` reuse `musterbox-protocol::ProtocolVersion`, or drop the core
  duplicate and format the CLI display from the protocol crate.

### D2 — Matrix platform coverage vs shipped artifacts
`compatibility-matrix.json` platform table (from certification `PLATFORMS`)
claims:
- windows: `x86_64`, `aarch64`
- linux: `x86_64`, `aarch64`
- android: `arm64-v8a`, `armeabi-v7a`, `x86_64`
- ios: `arm64`, `x86_64-simulator`

`dist/native/` actually ships **7 targets only**: linux-x86_64, macos
x86_64+aarch64, windows-x86_64, android-aarch64, ios aarch64+x86_64. The
`compatibility-manifest.json` correctly lists the 7 shipped targets.

- **Interpretation:** the matrix is the "certified platform set" contract,
  the manifest is the shipped set. The gap is undocumented.
- **Recommendation (follow-up):** either ship the full certified set or
  annotate the matrix to distinguish *certified* from *shipped* architectures.

## 4. Result

Version consistency is **PASS** for all documentation and distribution
artifacts. Two code-level discrepancies (D1, D2) are documented for follow-up;
neither creates a documentation conflict, and both are outside the 22F
no-code-change constraint.
