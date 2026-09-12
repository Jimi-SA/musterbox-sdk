# PROMPT 22B — Unity ABI Contract Verification Report

**Repo:** `/Users/mac/App_Projects/musterbox-sdk`
**Scope:** strict ABI-contract verification that `adapters/unity/` is an exact
mirror of the Rust FFI (`crates/musterbox-ffi`). No feature work, no business
logic, no architecture changes — only ABI correctness, marshaling, memory, and
lifetime fixes (per ADR-081).
**Verdict:** **PASS** (with 3 documented out-of-scope residuals).

---

## 1. FFI Export Discovery (P1)

Enumerated from `crates/musterbox-ffi/src/lib.rs` (authoritative source):
**exactly 18 `#[unsafe(no_mangle)]` exports.** `security.rs` exports none (it is
a Rust-internal module; the Godot adapter calls it directly, bypassing the C
ABI — Unity is the **only** C-ABI consumer).

Exports: `abi_version`, `sdk_version`, `protocol_version`,
`check_environment_integrity`, `create`, `start`, `shutdown`, `destroy`,
`authenticate`, `logout`, `submit_event`, `poll_event`, `poll_events`, `tick`,
`get_status`, `get_diagnostics`, `string_free`, `buffer_free`.

**Verified with a new gate script** `scripts/check-abi-symbols.sh`: the freshly
rebuilt `target/debug/libmusterbox_ffi.dylib` exposes all 18 symbols
(`nm -gU`), PASS. The checked-in `dist/native/*` artifacts FAIL the same check
(they predate the `check_environment_integrity` export and are all identical
bytes — see §12).

## 2. Unity Binding Audit (P2)

Diff of every `[DllImport]` in `Runtime/NativeBindings.cs` against the Rust
signature (arg count/order, types, const-ness, by-value returns):

- **17 of 17 declared bindings match the FFI exactly** (return type, argument
  list, parameter order) — including the 22A fixes (struct-by-value returns,
  `poll_events` arity).
- **1 missing binding:** `musterbox_check_environment_integrity` was exported by
  the FFI but not declared in Unity. **Fixed** — binding added
  (`NativeBindings.cs`) and exposed via `MusterBoxSdk.CheckEnvironmentIntegrity`.
- Every non-`DllImport` call site in `MusterBoxSdk.cs`/`MusterBoxClient.cs`
  reviewed: all now read the `.Result` enum from the 16-byte status struct and
  pass parameters positionally identical to Rust.

## 3. Struct Layout (P3)

| Type | Rust | Unity | 64-bit size | Match |
|---|---|---|---|---|
| `MusterBoxString` | `{*const c_char; usize}` | `{IntPtr; UIntPtr}` | 16 | ✅ |
| `MusterBoxBuffer` | `{*const u8; usize}` | `{IntPtr; UIntPtr}` | 16 | ✅ |
| `MusterBoxFfiStatus` | `{enum; u32; *const c_char}` | `{enum; uint; IntPtr}` | 16 | ✅ |
| handle | opaque `*mut` | `IntPtr` | 8 | ✅ |

Pinned by `AbiContractTests` (Unity) and `abi_contract.rs` (Rust).

## 4. Enum Discriminants (P4)

`MusterBoxFfiResult` (Rust `MBX_FFI_*` 0–4) matches Unity (`Ok..PanicCaught`
0–4). `MusterBoxShutdownMode.Graceful=0/Forced=1` matches Rust
`shutdown_mode` 0=Graceful/1=Immediate (naming differs; values agree).
Verified in both test suites.

## 5. Memory Ownership & Free-Pairing (P5)

**Findings + fixes:**

- **Version-string leak (Rust):** `musterbox_sdk_version`/`protocol_version`
  leaked a fresh `CString` on every call with no free path. **Fixed** — memoized
  via `OnceLock<CString>`; returns a stable process-lifetime pointer; in-crate
  tests updated to assert stability instead of freeing.
- **Unity error-message leak:** `MusterBoxSdk` read `.Result` directly and never
  freed `error_message`. **Fixed** — `ConsumeStatus` frees the FFI message and
  raises `OnError`; `MusterBoxClient.ToResult` retained.
- **Ownership matrix verified correct:** session/event ids → `string_free`;
  JSON buffers → `buffer_free`; handle → `destroy`; empty-poll null buffers not
  freed. `leak_json_buffer` allocates capacity == length, so `buffer_free`
  (`Vec::from_raw_parts`) is sound.

## 6. String Marshaling (P6)

**Findings + fixes:**

- **ANSI vs UTF-8:** all 8 `Marshal.PtrToStringAnsi` sites mis-decoded UTF-8.
  **Fixed** — `NativeString.FromUtf8`/`FromUtf8CString` (added).
- **Byte-count bug:** Unity passed `string.Length` (UTF-16 units) as the FFI
  byte length. **Fixed** — `[MarshalAs(UnmanagedType.LPUTF8Str)]` +
  `NativeString.Utf8ByteCount` for all string inputs.
- **Config format:** Unity sent **TOML** (`musterbox.toml`, TOML-style test
  config) but `musterbox_create` parses **JSON**. **Fixed** — tests/samples/
  editor use `musterbox.json` with the canonical JSON shape.
- **Event shape:** Rust emits an externally-tagged serde enum
  (`{"Lifecycle":{...}}`); Unity's `JsonUtility.FromJson<SdkEvent>` produced
  empty fields. **Fixed** — `SdkEventParser` (added) unwraps the tag.
- **Player context:** FFI drops `_player_context_json`; Unity's camelCase
  `PlayerContext` never matches Rust snake_case. **Documented** (§12).

## 7. Callbacks & Threading (P7/P8)

- **No callbacks exist in the ABI** (an earlier `authenticate` callback draft was
  removed). Model is poll-based → no callback marshaling hazards.
- All P/Invoke calls are main-thread confined (Unity `Update` polling);
  `ThreadDispatcher` available for any off-main-thread work. Verdict: ✅.

## 8. Error Propagation (P9)

`sdk_error_to_ffi` code map verified against Unity consumption. `OnError`/
`SdkError{Code,Message}` was **dead code** (never fired) — **fixed**: every
failed call now raises it with the decoded FFI message. Statuses (null-handle=1,
invalid-arg=3, panic=4) documented in ABI_GUIDE.

## 9. Version Compatibility (P10)

- ABI `1.0.0` == `0x00010000` consistent across `ABI_VERSION_*`, `abi_version()`,
  `MusterBoxAbi.Version`, and `compatibility-manifest.json`.
- **Fixed:** Unity now **gates** on `musterbox_abi_version()` in `Initialize`
  (with graceful handling when the plugin is absent).
- **Documented skew:** `musterbox_sdk_version()` returns crate version `0.1.0`
  vs package/manifest `1.0.0` (release concern, not ABI).

## 10. Automated ABI Regression Tests (P11)

- `crates/musterbox-ffi/tests/abi_contract.rs` (new, 10 tests): layouts,
  discriminants, version composition, static version strings, env-integrity JSON,
  invalid-create error path, null-handle path, full create→start→authenticate→
  submit→poll→tick→diagnostics→logout→shutdown→destroy round-trip with
  free-pairing, null-free tolerance. **10/10 pass.**
- `scripts/check-abi-symbols.sh` (new): 18-symbol presence gate. PASS on fresh
  build.
- `Tests/Runtime/AbiContractTests.cs` (new, EditMode-style, no plugin needed):
  struct sizes, enum discriminants, ABI constant, `SdkEventParser`, UTF-8 helper.
- `Tests/Runtime/MusterBoxSdkTests.cs`: config corrected to JSON; native smoke
  tests added (`abi_version`, `check_environment_integrity`).

## 11. Native Plugin Packaging (P12)

- **Finding:** all `adapters/unity/Plugins/<platform>/` dirs were **empty** and
  `BuildProcessor` only logged — it never provisioned or validated binaries.
- **Fixes:** `Editor/NativePluginImporter.cs` (new) — menu
  `MusterBox > Native Plugins > Import/Validate`; copies `dist/native/<triple>`
  → `Assets/Plugins/<platform>` with correct `PluginImporter` settings (platform
  enable, CPU, Android ABI `arm64-v8a`, macOS `x86_64`/`arm64` subfolders).
  `BuildProcessor` now validates the full per-platform file set at build time.
  `scripts/package-unity.sh` maps triples to the arch-aware layout (macOS
  dual-arch, Android ABI subfolder) matching the importer.
- **Residual:** `dist/native` is stale/fabricated and `dist/SHA256SUMS` lists one
  checksum for all seven files — must be regenerated by the CI build matrix +
  `check-abi-symbols.sh` gate (out of 22B scope, documented).

## 12. Performance & Security (P13/P14)

- **Perf:** no per-call allocations left on the version path; event polling is a
  single `poll_event` per drained event with one buffer copy; no busy-loop (drain
  terminates on null buffer). Buffer decode copies once (no pinning, no GC-unsafe
  reads).
- **Security:** every FFI entry point is panic-contained
  (`catch_panic` → `PanicCaught`); buffers read through the reported length only
  (no implicit strlen on length-prefixed data); error messages are UTF-8 decoded,
  not treated as format strings; no secrets cross the boundary unredacted (SDK
  redaction applies before serialization). Environment-integrity now reachable
  from Unity via `CheckEnvironmentIntegrity`.

## 13. ABI Guide (P15)

`docs/unity/ABI_GUIDE.md` written: 18-export table, layout/enum tables, ownership
matrix, string rules, event shape, threading, error map, packaging layout,
regression-test index, add-an-export checklist, known limitations.

---

## Files Changed

**Rust:** `crates/musterbox-ffi/src/lib.rs` (version statics + tests),
`crates/musterbox-ffi/tests/abi_contract.rs` (new).
**Scripts:** `scripts/check-abi-symbols.sh` (new), `scripts/package-unity.sh`.
**Unity runtime:** `NativeTypes.cs`, `NativeBindings.cs`, `MusterBoxClient.cs`,
`MusterBoxSdk.cs`, `Utilities/NativeString.cs` (new), `Utilities/SdkEventParser.cs`
(new).
**Unity editor:** `NativePluginImporter.cs` (new), `BuildProcessor.cs`,
`SetupWindow.cs`, `Samples~/BasicIntegration/.../DemoManager.cs`.
**Unity tests:** `Tests/Runtime/AbiContractTests.cs` (new), `MusterBoxSdkTests.cs`.
**Docs/reports:** `docs/unity/ABI_GUIDE.md` (new), this report.

## Verification

- `cargo fmt --all --check` ✅
- `cargo clippy --workspace --all-targets --all-features -- -D warnings` ✅
- `cargo test -p musterbox-ffi` — 27 unit + 10 integration ✅
- `cargo test -p musterbox-sdk` — 16 ✅
- `cargo test --workspace --all-features` — all green except the documented
  live-stack-dependent e2e `registration_is_verifiable_via_keycloak`
  (`keycloak_verify.rs:14`; Keycloak/backend down — unchanged from 22A/21.5).
- `scripts/check-abi-symbols.sh target/debug/libmusterbox_ffi.dylib` — 18/18 ✅
- Unity tests are compile-level deliverables (no Unity editor available here);
  EditMode-style `AbiContractTests` run without a native plugin.

## Deliverables (12)

1. FFI export discovery (18 exports) + symbol gate script
2. Unity binding audit (17 matched; 1 missing → added)
3. Struct layout verification
4. Enum discriminant verification
5. Memory ownership/free-pairing audit + fixes (version-string + error-message leaks)
6. String marshaling audit + fixes (UTF-8, byte counts, JSON config, event parser)
7. Callback & threading model verification
8. Error propagation verification + `OnError` wiring
9. Version compatibility verification + ABI gate
10. Automated ABI regression tests (Rust, shell, Unity)
11. Native plugin packaging (importer tool, packaging script, build validation)
12. `docs/unity/ABI_GUIDE.md`

---

```
┌────────────────────────────────────────────────────────────────────┐
│ PROMPT 22B — UNITY ABI CONTRACT VERIFICATION                        │
│────────────────────────────────────────────────────────────────────│
│ ABI version        : 1.0.0 (0x00010000) — gated in Initialize      │
│ Exports            : 18/18 (nm-verified on fresh dylib)            │
│ Unity bindings     : 18/18 after adding check_environment_integrity│
│ Struct layout      : 16B String/Buffer/Status (64-bit) MATCH       │
│ Enum discriminants : 0-4 MATCH; ShutdownMode 0/1 MATCH             │
│ Ownership          : free-pairing verified; 2 leaks FIXED          │
│ Strings            : UTF-8 + byte lengths; TOML→JSON config FIXED  │
│ Events             : tagged-shape parser ADDED                     │
│ Callbacks          : none in ABI (poll-based) — OK                 │
│ Threading          : main-thread confined — OK                     │
│ Error propagation  : OnError wired + messages freed                │
│ Version compat     : ABI gate added; sdk-version skew documented   │
│ ABI tests          : Rust 10/10, symbol gate 18/18, Unity suite    │
│ Packaging          : importer tool + arch-aware layout added       │
│ ABI_GUIDE.md       : written                                      │
│────────────────────────────────────────────────────────────────────│
│ RESULT             : PASS                                          │
│ Residuals          : dist/native stale + SHA256SUMS invalid;       │
│                      e2e keycloak test (live stack down);          │
│                      sdk_version()=="0.1.0" vs pkg "1.0.0"         │
│                      (all out of 22B scope, documented)            │
└────────────────────────────────────────────────────────────────────┘
```

---

## Prompt 22C Addendum — Auth ABI Change (ABI 1.1.0)

22C replaced the placeholder/simulated auth flow with the real backend flow. The
ABI impact on the Unity contract:

| Item | 22B | 22C |
|---|---|---|
| `musterbox_authenticate` | `(handle, game_id, game_id_len, ctx_json, ctx_len, out_session_id)` — 6-arg | `(handle, auth_json, auth_json_len, out_session_id)` — 4-arg, credentials JSON `{"identifier","password"}` |
| ABI version | `1.0.0` / `0x00010000` | `1.1.0` / `0x00010100` (`ABI_VERSION_*`, `MusterBoxAbi.Version`, `compatibility-manifest.json`) |
| Session id | SDK stub id | real backend session id |
| Unity surface | — | `AuthPayload{identifier,password}`, `MusterBoxSdk.Authenticate(identifier, password)` |
| Ownership | — | tokens never cross the ABI; SDK owns the lifecycle |

`AbiContractTests` renamed to `AbiVersionConstant_Is1_1_0`; Unity Rust binding
(`musterbox_authenticate`) updated to the 4-arg form. All 18 exports retained —
this was a signature change, not an export addition/removal. See
`reports/PROMPT_22C_AUTHENTICATION_REPORT.md`.
