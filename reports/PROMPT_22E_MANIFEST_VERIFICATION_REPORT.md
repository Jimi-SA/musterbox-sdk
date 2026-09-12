# PROMPT 22E — Compatibility Manifest Verification Report

**Repo:** `/Users/mac/App_Projects/musterbox-sdk`
**Verdict:** **PASS** — the manifest describes the release completely and
self-verifies.

## 1. File

`dist/manifests/compatibility-manifest.json`

## 2. Fields (top level)

| Field | Value |
|---|---|
| `sdk_version` | `1.0.0` |
| `ffi_abi_version` | `1.1.0` |
| `protocol_version` | `1.0` |
| `config_schema_version` | `1` |
| `supported_engines` | `unity` (`package_name`), `godot` (`addon_name`) + min versions |
| `cli` | `binary: musterbox`, `package: crates/musterbox-cli`, `version: 1.0.0` |
| `supported_platforms` | all 7 target triples |
| `git_revision` | `2db1fdd` (HEAD; no tags exist) |
| `generated_at` | regenerated on every pipeline run |
| `artifact_hashes` | **18 entries** (path → sha256) |

## 3. Self-verification

```
$ python3 -c "...compare hashlib.sha256(open('dist/'+k,'rb')) vs v..."
hashes: 18  mismatches: 0
```

- All 18 listed artifacts (13 native + unity + godot + cli + docs + sbom)
  re-derive to their recorded hash. The manifest and `SHA256SUMS` are excluded
  (self-referential).
- Independent `shasum -a 256 -c` confirms the same files (19/19 OK) — the two
  trust anchors agree.

## 4. Purpose

Consumers and tooling resolve the manifest to learn, in one machine-readable
place:

- which SDK/ABI/protocol version a release is (compatibility lookups),
- which engines and platforms are supported,
- where the CLI binary lives and what version it is,
- which git commit produced the release,
- the exact expected hash of every distributable.

## 5. CI role

- `verify-versions` job enforces tag/workspace/Unity/Godot equality before
  packaging.
- `package-and-publish` regenerates the manifest from the staged artifacts and
  re-verifies the hashes (`xtask release --manifest-only` path is available for
  the workflow).
