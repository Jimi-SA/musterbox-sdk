# PROMPT 22E — Native Cross-Platform Build Matrix Report

**Repo:** `/Users/mac/App_Projects/musterbox-sdk`
**Verdict:** **PASS** — all 7 targets built and staged (13 artifacts), every
artifact exposes the full 18-symbol ABI contract.

## 1. Matrix

| Target triple | Toolchain | Artifacts staged |
|---|---|---|
| `aarch64-apple-darwin` | rustup | `libmusterbox_ffi.dylib`, `libmusterbox_ffi.a` |
| `x86_64-apple-darwin` | rustup | `libmusterbox_ffi.dylib`, `libmusterbox_ffi.a` |
| `aarch64-apple-ios` | rustup | `libmusterbox_ffi.dylib`, `libmusterbox_ffi.a` |
| `x86_64-apple-ios` | rustup | `libmusterbox_ffi.dylib`, `libmusterbox_ffi.a` |
| `x86_64-unknown-linux-gnu` | `cargo-zigbuild` + `zig` | `libmusterbox_ffi.so`, `libmusterbox_ffi.a` |
| `x86_64-pc-windows-msvc` | `cargo-xwin` (ANGLE=NO) | `musterbox_ffi.dll` |
| `aarch64-linux-android` | `cargo-ndk` + NDK 27.1.12297006 | `libmusterbox_ffi.so`, `libmusterbox_ffi.a` |

iOS targets also produce `.a` static libraries (for the Godot iOS addon);
Android keeps its `.a` alongside the `.so`. **13 artifacts total.**

## 2. Build hygiene

- `.cargo/config.toml` `[build] rustflags` remap
  `/Users/mac/.cargo/registry/...=/cargo/registry` and `/Users/mac/.rustup=/rustup`
  so the standard library cannot leak host paths (`remap-path-prefix` is not a
  Cargo profile key — it is passed via rustflags).
- `xtask::strip_staticlib_debug` runs `llvm-strip --strip-debug` on every `.a`
  copied into `dist/` (DWARF inside `ring`/asm members is not covered by path
  remapping). The strip tool now resolves from PATH **or** Homebrew
  `llvm@21`/`llvm` prefixes so the pipeline no longer depends on the shell
  exporting it.
- Artifact whitelist in the build step: `dylib/so/dll/a` only — transient
  `.rlib/.d/.pdb/.lib` build outputs never reach `dist/`.
- Apple `.a` archives are LLVM-bitcode; the ABI gate reads them with
  `llvm-nm --no-llvm-bc -g` (Apple `nm` rejects "Unknown attribute kind (105)").
  `check-abi-symbols.sh` now resolves `llvm-nm`/`llvm-objdump` via a PATH-then-
  Homebrew-prefix fallback, so the gate passes even without the pipeline export.

## 3. ABI gate

```
=== ABI Symbol Check Summary ===
  Artifacts checked: 13
  Missing symbols:   0
PASSED: all artifacts expose the full 18-symbol ABI contract
```

The 18 symbols are the frozen contract mirrored by
`adapters/unity/Runtime/NativeBindings.cs`; version symbols
(`musterbox_abi_version`, `musterbox_sdk_version`, `musterbox_protocol_version`)
are included, proving the 1.1.0 ABI constants shipped in every binary.

## 4. Regression found & fixed during 22E

After the fmt pass the ABI gate reported **72 missing symbols** (4 Apple `.a`
files × 18). Root cause was environmental — `llvm-nm` was not on the shell's
PATH, so the archive branch fell back to Apple `nm`, which cannot read rustc's
LLVM-bitcode members. Fixed by the tool resolver above; gate re-passed with
0 missing. No artifact content changed.
