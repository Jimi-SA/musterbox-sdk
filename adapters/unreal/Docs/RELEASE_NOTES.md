# MusterBox Unreal — Release Notes

## 1.0.0 (2026-08-04)

First certified GA release of the Unreal Engine adapter. Thin Layer-3 relay
over the MusterBox C ABI **1.2.0** (23 frozen symbols); all business logic,
transport, retries, and purchase orchestration live in the Rust SDK
(ADR-081/083/088).

### New in this release

- **Native runtime linkage** — `MusterBox.Build.cs` now hard-links the
  per-platform `musterbox_ffi` library (Windows DLL + import lib with
  delay-load, macOS dylib, Linux `.so`, Android `arm64-v8a`, iOS static).
  A missing library is a hard, actionable build error — no more silent
  headers-only builds.
- **Windows import library auto-generation** — `package-unreal.sh` builds
  `musterbox_ffi.lib` from the DLL export table with `llvm-readobj` +
  `llvm-dlltool` (no manual `lib.exe` step).
- **Async error fidelity** — all four Blueprint async nodes capture the real
  FFI `code`/`message` from `OnError` and replay it on the Failure pin.
  `Async Refresh Session` now reports `refreshed=false` as success and
  reserves Failure for a rejected call.
- **Secure purchases (ABI 1.2.0)** — `PurchaseRequest` / `PurchaseVerify` /
  `PurchaseReport` relays with honest failure semantics (unauthenticated →
  FFI code 8; success is never fabricated).
- **Docs** — new `API_REFERENCE.md` (full public surface) and
  `TROUBLESHOOTING.md`; `INSTALL.md` platform matrix corrected; all docs
  mirrored to `docs/unreal/`.
- **Samples in-package** — `Examples/unreal-basic/` (lifecycle + purchase
  demo), `Examples/unreal-auth/`, `Examples/unreal-events/`, and
  `Examples/unreal-purchases/` ship inside the plugin zip (25D).
- **Editor diagnostics** — Tools → MusterBox window (runtime availability,
  ABI/SDK/protocol versions); unused module deps removed.
- **Automation** — `MusterBox.Runtime.*` specs incl. the purchase-relay
  code-8 path; EarlyExit-safe when the library is absent.

### Supported platforms

| Platform | Arch | Artifact |
|---|---|---|
| Windows | x64 | `musterbox_ffi.dll` (+ import lib) |
| macOS | arm64 / x86_64 | `libmusterbox_ffi.dylib` |
| Linux | x64 | `libmusterbox_ffi.so` |
| Android | arm64-v8a | `libmusterbox_ffi.so` |
| iOS | device arm64 | `libmusterbox_ffi.a` |

All 7 release targets verified against the full **23-symbol** ABI
(`scripts/check-abi-symbols.sh` → PASS).

### Requirements

- Unreal Engine **5.3+** (tested target 5.4), C++ project.
- MusterBox SDK 1.0.0 runtime for the target platform (release distribution
  or `cargo build --release -p musterbox-ffi`).

### Certification

- Adapter boundary: `check-sdk-boundaries.sh` PASS (0 errors).
- SDK certification suite: **52/52** tests, verdict **PRODUCTION READY**.
- Rust: 90 tests pass; clippy clean; `cargo fmt --check` clean.
- C++ ABI smoke against host library: PASS (0 failures).
- Packaging: zip + `version-manifest.json` + verified `SHA256SUMS`.

See `KNOWN_LIMITATIONS.md` for the current limitation list and
`docs/unreal/` for the full guide set.
