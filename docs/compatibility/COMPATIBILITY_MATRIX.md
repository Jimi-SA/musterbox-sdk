# Compatibility Matrix

The compatibility matrix is the single certified contract for a MusterBox
SDK release: what it works with, what it requires, and what is certified to
work. It is produced by the certification crate (ADR-075).

## Schema

`matrix_version: "1.0"` — JSON document with these top-level fields:

| Field | Type | Value |
|---|---|---|
| `matrix_version` | string | `"1.0"` |
| `generated_at` | string | RFC 3339 generation timestamp |
| `sdk_version` | string | SDK version under certification |
| `protocol_version` | string | `"1.0"` |
| `config_schema_version` | integer | `1` |
| `ffi_abi_version` | string | `"1.2.0"` |
| `engines` | object | certified engines |
| `platforms` | object | certified host platforms |
| `backend` | object | backend requirements |
| `certification` | object | totals and verdict of the producing run |
| `known_limitations` | array | non-blocking limitations |

### Engines

| Engine | Minimum | Certified versions | Artifact |
|---|---|---|---|
| Unity | `2020.3` | `2020.3`, `2021.3`, `2022.3`, `2023.1` | package `com.musterbox.sdk` |
| Godot | `4.2` | `4.2`, `4.3` | addon `musterbox` |
| Unreal | `5.3` | `5.3`, `5.4` | plugin `MusterBox` (24A/B/C, 25D re-certified) |
| Bevy | `0.19` | `0.19` | crate `musterbox-bevy` (25A/B, 26A foundation) |
| Defold | `1.6.5` | `1.6.5`, `1.7.x`, `1.8.x` | package `musterbox-defold-1.0.0` (27A foundation + 27B production runtime, ABI 1.2.0) |

### Host platforms

| Platform | Architectures |
|---|---|
| windows | `x86_64`, `aarch64` |
| macos | `x86_64`, `aarch64` |
| linux | `x86_64`, `aarch64` |
| android | `arm64-v8a`, `armeabi-v7a`, `x86_64` |
| ios | `arm64`, `x86_64-simulator` |

### Backend

- Minimum version: `1.0.0`
- Protocols: `["1.0"]`

### Known limitations

1. WebSocket connectivity requires a network connection and is not
   exercised by the offline certification suite.
2. Unity and Godot adapter packages are verified by contract; interactive
   engine runs require on-device validation.
3. The Unreal adapter (24A/B/C, 25D re-certified) is verified by
   structural/boundary gates and contract; full UBT compilation and
   interactive runs require an Unreal Engine install (same posture as
   Unity WebGL / Cocos editor-gated builds).
4. The Bevy adapter binds the native Rust core directly (ADR-091); it is
   verified by build/test/clippy, boundary gates, and the runnable headless
   example. Interactive runs inside a live Bevy game require on-device
   validation, and `bevy_ecs` requires rustc `1.95.0+`.
5. The Defold adapter (27A foundation + 27B production runtime, ADR-094/095)
   is verified by structural/boundary gates, contract checks, and the Lua
   harness (40 native + 16 HTML5 tests + perf harness under LuaJIT 2.1). Full
   C++ compilation requires the Defold SDK toolchain; HTML5 requires the
   certified `window.MusterBoxWeb` facade (ADR-085/086).
6. Backend-side behaviors are validated against the protocol contract
   rather than a live server.

## Regenerating the matrix

Standalone (documentation / CI, no suite run, `< 10 s`):

```bash
./scripts/generate-compatibility-matrix.sh
```

Certified (from a live green run, embeds the actual totals):

```bash
./scripts/run-certification.sh        # writes compatibility-matrix.json
musterbox certify --suite all --matrix
```

The certified matrix embeds the totals of the run that produced it, so a
shipped `compatibility-matrix.json` always reflects a real green run.

## Versioning

- Schema changes require bumping `matrix_version` (e.g. to `1.1`).
- `ffi_abi_version`, `protocol_version`, and `config_schema_version` are
  derived from crate constants and pinned by the release pipeline
  (ADR-071, ADR-073).
