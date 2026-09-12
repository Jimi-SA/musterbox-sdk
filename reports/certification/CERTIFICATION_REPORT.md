# MusterBox SDK — Production Certification

- Generated: `2026-08-05T16:43:08.518231+00:00`
- SDK version: `1.0.0`
- Suite: `all`
- Verdict: **PRODUCTION READY**

## Executive Summary

The certification suite executed 54 test(s) in 246 ms. 54 passed / 54 total

## Results by category

| Category | Pass | Fail | Error | Skip |
|---|---|---|---|---|
| installation | 4 | 0 | 0 | 0 |
| lifecycle | 5 | 0 | 0 | 0 |
| network | 5 | 0 | 0 | 0 |
| session | 6 | 0 | 0 | 0 |
| events | 7 | 0 | 0 | 0 |
| protocol | 6 | 0 | 0 | 0 |
| platform | 8 | 0 | 0 | 0 |
| config | 6 | 0 | 0 | 0 |
| security | 7 | 0 | 0 | 0 |

## Detailed results

| Test | Scenario | Status | Duration (ms) | Detail |
|---|---|---|---|---|
| `INST-001` | SDK identity constants and clean initialization | PASS | 17 | sdk 1.0.0 abi 1.2.0 protocol 1.0 |
| `INST-002` | All required internal crates present | PASS | 2 | sdk, config, testkit, diagnostics, event-plane, session, transport, protocol, ffi |
| `INST-003` | Version constants are aligned | PASS | 0 | sdk 1.0.0 protocol 1.0 schema 1 abi 1.2.0 |
| `INST-004` | Configuration contract completeness | PASS | 0 | game, sdk, events, websocket, session, transport, diagnostics present |
| `LIFE-001` | Full lifecycle transition sequence | PASS | 0 | 5 lifecycle events delivered |
| `LIFE-002` | Duplicate start rejected | PASS | 0 | rejected with MBX-SDK-003 |
| `LIFE-003` | Commands rejected before start | PASS | 0 | rejected with MBX-SDK-002 |
| `LIFE-004` | Graceful shutdown drains queued work | PASS | 0 | 5/5 queued commands drained before stop |
| `LIFE-005` | Immediate shutdown stops promptly | PASS | 0 | stopped without processing queued command |
| `NET-001` | Retryable vs non-retryable classification | PASS | 0 | retryable/non-retryable classification verified |
| `NET-002` | Retry attempts bounded by policy | PASS | 0 | 3 attempts: 2 retries then exhausted (code 1) |
| `NET-003` | Idempotency key stability and uniqueness | PASS | 0 | stable per-operation, unique across operations |
| `NET-004` | Rate-limit backoff applied | PASS | 0 | 429 mapped to >=1s backoff, bounded by max delay |
| `NET-005` | Endpoint resolution with safe overrides | PASS | 0 | overrides and base resolution verified |
| `SESS-001` | Session establishment and retrieval | PASS | 0 | authenticated and credentials retrievable |
| `SESS-002` | Refresh replaces expired credentials | PASS | 61 | credentials replaced by refreshed token |
| `SESS-003` | Refresh coordinator is single-flight | PASS | 0 | no concurrent refresh; lock released on completion |
| `SESS-004` | Logout and revocation clear session | PASS | 0 | logout and revocation both cleared the session |
| `SESS-005` | Expired tokens detected and rejected | PASS | 155 | expiry detected; refresh rejected with TokenExpired |
| `SESS-006` | Credential material redacted in debug output | PASS | 0 | debug output does not contain raw credentials |
| `EVT-001` | Event submission accepted with stable id | PASS | 0 | event accepted with id d87cf022-ff86-4b90-bd87-67095aefdb68 |
| `EVT-002` | Queued events delivered on tick | PASS | 0 | 3/3 events delivered |
| `EVT-003` | Event ordering preserved end-to-end | PASS | 0 | order.0 -> order.1 -> order.2 preserved |
| `EVT-004` | Invalid payloads rejected | PASS | 0 | MBX-SDK-010 and MBX-SDK-009 enforced |
| `EVT-005` | Pipeline backpressure enforced | PASS | 0 | MBX-SDK-005 returned once the queue reached capacity |
| `EVT-006` | Storage journal integrity and claiming | PASS | 0 | event persisted, fingerprint verified, claimed once |
| `EVT-007` | Diagnostic bundle serialization and save | PASS | 5 | bundle serialized and persisted |
| `PROT-001` | Capability negotiation yields compatibility | PASS | 0 | negotiated 1.0 with shared capabilities |
| `PROT-002` | Protocol version compatibility rules | PASS | 0 | 1.0 self-compatible; 0.9 and 2.0 rejected |
| `PROT-003` | Partial compatibility detected | PASS | 0 | partial fallback negotiated to 1.0 |
| `PROT-004` | Incompatible versions rejected | PASS | 0 | no common version -> rejected |
| `PROT-005` | Message ids and envelope metadata | PASS | 0 | envelope metadata and payload verified |
| `PROT-006` | Inbound message validation | PASS | 0 | valid messages accepted; malformed rejected |
| `PLAT-001` | Unity minimum version and package | PASS | 0 | unity min 2020.3, 4 versions certified |
| `PLAT-002` | Godot minimum version and addon | PASS | 0 | godot min 4.2, 2 versions certified |
| `PLAT-003` | SDK build metadata consistency | PASS | 0 | sdk 1.0.0 abi 1.2.0 protocol 1.0 schema 1 |
| `PLAT-004` | All five host platforms certified | PASS | 0 | windows, macos, linux, android, ios certified |
| `PLAT-005` | Backend minimum requirements | PASS | 0 | backend >= 1.0.0 with protocols ["1.0"] |
| `PLAT-006` | Artifact checksum integrity | PASS | 1 | sha256 ae901d3a2869669ed265c88c5852a67a6651f1047805614703124ad90b005aa8 verified |
| `PLAT-007` | Defold minimum version and package | PASS | 0 | defold min 1.6.5, 3 version lines certified |
| `PLAT-008` | Bevy minimum version and crate | PASS | 0 | bevy min 0.19, 1 versions certified |
| `CONF-001` | Default configuration is valid | PASS | 0 | no errors, no warnings, schema 1 |
| `CONF-002` | Warnings surface for risky settings | PASS | 0 | 2 warnings raised |
| `CONF-003` | Invalid configurations rejected | PASS | 0 | empty id, schema 999, and zero batch all rejected |
| `CONF-004` | All validation modes accept valid config | PASS | 0 | permissive, standard, and strict all accept the fixture |
| `CONF-005` | Secret values redacted in all outputs | PASS | 0 | secret detected and masked in config and display output |
| `CONF-006` | TOML and JSON parsing equivalence | PASS | 3 | toml and json round-trip and validate |
| `SEC-001` | Secret patterns detected and redacted | PASS | 0 | 6 secret patterns detected |
| `SEC-002` | Credentials redacted from logs | PASS | 0 | url credentials and sensitive headers redacted |
| `SEC-003` | No mandatory backend contact | PASS | 0 | full pipeline works with no server reachable |
| `SEC-004` | Boundary panics are contained | PASS | 2 | panic captured as ERROR, process continued |
| `SEC-005` | FFI boundary contract stable | PASS | 0 | ffi abi aligned; panic containment contract verified |
| `SEC-006` | Tokens redacted in debug output | PASS | 0 | token masked and diagnostics clean |
| `SEC-007` | SDK healthy after input rejection | PASS | 0 | 3 rejections, valid event accepted |

## Compatibility Matrix

| Contract | Value |
|---|---|
| SDK version | `1.0.0` |
| Protocol version | `1.0` |
| Configuration schema | `1` |
| FFI ABI version | `1.2.0` |
| Backend minimum | `1.0.0` |
| Backend protocols | `1.0` |

### Engines

| Engine | Minimum | Certified versions | Artifact |
|---|---|---|---|
| bevy | `0.19` | `0.19` | `musterbox-bevy` |
| cocos | `3.8` | `3.8` | `@musterbox/cocos` |
| defold | `1.6.5` | `1.6.5`, `1.7.x`, `1.8.x` | `musterbox-defold-1.0.0` |
| godot | `4.2` | `4.2`, `4.3` | `musterbox` |
| js | `ES2020` | `Chromium 89+`, `Firefox 108+`, `Safari 16.4+` | `@musterbox/sdk-js` |
| unity | `2020.3` | `2020.3`, `2021.3`, `2022.3`, `2023.1` | `com.musterbox.sdk` |
| unreal | `5.3` | `5.3`, `5.4` | `MusterBox` |

### Host platforms

| Platform | Architectures |
|---|---|
| android | `arm64-v8a`, `armeabi-v7a`, `x86_64` |
| ios | `arm64`, `x86_64-simulator` |
| linux | `x86_64`, `aarch64` |
| macos | `x86_64`, `aarch64` |
| windows | `x86_64`, `aarch64` |

### Known limitations

- WebSocket connectivity requires a network connection and is not exercised by the offline certification suite
- Unity and Godot adapter packages are verified by contract; interactive engine runs require on-device validation
- Web adapters (browser JS/TS/React/Vue, Godot HTML5, Cocos Creator web) are smoke-tested in Chromium via Playwright headless shell; Firefox/Safari import-map behavior is untested
- Unreal adapter (24A) is verified by structural/boundary gates and contract; full UBT compilation and interactive runs require an Unreal Engine install
- Defold adapter (27A/27D) is verified by structural/boundary gates, the Lua harness, and contract; full compilation requires the Defold build server (ADR-094/095)
- Backend-side behaviors are validated against the protocol contract rather than a live server

## Verdict

**PRODUCTION READY**

## Sign-off

- Approved by: Certification pipeline
- Date: 2026-08-05T16:43:08.518231+00:00
