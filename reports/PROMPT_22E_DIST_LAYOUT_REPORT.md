# PROMPT 22E — Canonical `dist/` Layout Report

**Repo:** `/Users/mac/App_Projects/musterbox-sdk`
**Verdict:** **PASS** — the release tree is a stable, documented, machine-checked
7-directory layout (19 files).

## 1. The layout contract (ADR-084 §"Canonical dist/ layout")

```
dist/
├── native/<target>/          # per-triple FFI artifacts (dylib/so/dll/a)
├── unity/musterbox-unity-<v>.tgz
├── godot/musterbox-godot-<v>.zip
├── cli/musterbox-cli-<v>-<target>.tar.gz
├── docs/musterbox-docs-<v>.tar.gz
├── manifests/
│   ├── compatibility-manifest.json
│   └── sbom.spdx.json
└── checksums/SHA256SUMS
```

## 2. Actual tree (verified)

```
dist/
├── checksums/SHA256SUMS                                          (19 entries)
├── cli/musterbox-cli-1.0.0-aarch64-apple-darwin.tar.gz
├── docs/musterbox-docs-1.0.0.tar.gz
├── godot/musterbox-godot-1.0.0.zip
├── manifests/compatibility-manifest.json
├── manifests/sbom.spdx.json
├── native/aarch64-apple-darwin/libmusterbox_ffi.{a,dylib}
├── native/aarch64-apple-ios/libmusterbox_ffi.{a,dylib}
├── native/aarch64-linux-android/libmusterbox_ffi.{a,so}
├── native/x86_64-apple-darwin/libmusterbox_ffi.{a,dylib}
├── native/x86_64-apple-ios/libmusterbox_ffi.{a,dylib}
├── native/x86_64-pc-windows-msvc/musterbox_ffi.dll
├── native/x86_64-unknown-linux-gnu/libmusterbox_ffi.{a,so}
└── unity/musterbox-unity-1.0.0.tgz
```

13 native artifacts across 7 targets; 6 top-level distributables; 2 manifests;
1 checksum file. **19 files total.**

## 3. Enforcement in `xtask release` step 7 (`verify_layout`)

- Fails if any of the 7 dirs is missing.
- Fails if `SHA256SUMS` or `compatibility-manifest.json` are missing.
- Fails if any of the 7 `SUPPORTED_TARGETS` has no `dist/native/<target>/` dir
  (a release cannot silently drop a platform).
- Prints `dist/ layout OK for v1.0.0` only when all checks pass (observed in
  the final pipeline run).

## 4. Integrity properties

- **Dependency-ordered generation:** SBOM → manifest → SHA256SUMS, so hashes
  cover finalized files (the SHA256SUMS file and the manifest are excluded from
  the manifest's own hash map as self-referential).
- **`verify_artifacts` runs `shasum -a 256 -c` as a hard gate** — a release that
  does not checksum-verify cannot be produced.
- The Unity tgz previously embedded 60 in-place AppleDouble `._*` entries from
  bsdtar metadata handling; all package scripts now run tar with
  `COPYFILE_DISABLE=1 --exclude='._*' --exclude='__MACOSX'`. Regenerated Unity
  archive: **0 AppleDouble entries**.

## 5. Cross-check results (final regeneration)

- `shasum -a 256 -c`: **19/19 OK**, 0 duplicate hashes.
- Manifest self-verify: **18/18 hashes match**, 0 mismatches.
- `check-abi-symbols.sh`: 13 artifacts, **0 missing**, PASSED.
- Path-leak scan (shared + static libs + CLI binary): **0 `/Users/|/home/` refs**.
