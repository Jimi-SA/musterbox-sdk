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
| `ffi_abi_version` | string | `"1.0.0"` |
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
3. Backend-side behaviors are validated against the protocol contract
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
