# PROMPT 22E — Engine Packaging Report (Unity & Godot)

**Repo:** `/Users/mac/App_Projects/musterbox-sdk`
**Verdict:** **PASS** — both engine packages are real, versioned, and
AppleDouble-clean.

## 1. Unity UPM package

`dist/unity/musterbox-unity-1.0.0.tgz`

- `package.json` version confirmed `1.0.0` inside the archive (staged from
  `packages/unity/`, never mutating the source tree).
- Native plugins laid out per `Editor/NativePluginImporter.cs`: `Windows/`,
  `macOS/arm64/`, `macOS/x86_64/`, `Linux/`, `Android/arm64-v8a/`, `iOS/`,
  `iOS/Simulator/`, with real binaries lifted from `dist/native/<target>/`.
- Contents verified: 126 entries incl. `Runtime/` (8 files), `Editor/` (6),
  `Tests/Runtime` + `Tests/Editor`, `Samples~/`, `Documentation~/`.
- **Clean archives:** the previous run embedded 60 in-place AppleDouble `._*`
  metadata entries (bsdtar artifact for xattr-bearing files); `package-unity.sh`
  now uses `COPYFILE_DISABLE=1 tar --exclude='._*' --exclude='__MACOSX'`.
  Regenerated archive: **0 AppleDouble entries**.
- **Static validation only** (Unity editor unavailable): the C# P/Invoke
  signature set in `NativeBindings.cs` is contract-checked against the ABI gate
  (18/18 symbols present in every staged binary).

## 2. Godot addon

`dist/godot/musterbox-godot-1.0.0.zip`

- `plugin.cfg` version `1.0.0`; addon rooted at `addons/musterbox/`
  (`.gdextension` `musterbox.gdextension`).
- **10 real binaries** — no placeholders.
- `package-godot.sh` ships release binaries for per-platform `debug`/`release`
  slots and falls back to the release binary for missing debug slots with a
  yellow note (CI ships release only).
- **0 `__MACOSX`/`._` entries** in the zip.

## 3. Shared integrity

- Both archives are first-class entries in `SHA256SUMS` and the manifest
  `artifact_hashes` (both re-verified: 19/19 and 18/18).
- Both are produced by idempotent scripts that stage copies — source trees
  (`adapters/unity`, `adapters/godot`) are never modified.
