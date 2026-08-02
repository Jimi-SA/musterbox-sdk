# ADR-051: Version Negotiation (ABI & Protocol)

## Status

Accepted

## Context

The SDK, FFI ABI, and wire protocol evolve independently. A game client built against SDK v1.0 may link with an SDK v1.1 DLL at runtime, or vice versa. The system must detect incompatible versions at initialization time and report them clearly.

## Decision

Three independent version axes are tracked:

### SDK version (SemVer)

- Defined in `Cargo.toml` (workspace).
- Exposed as `SDK_VERSION` constant in `musterbox-sdk`.
- Exposed as `musterbox_sdk_version()` (returns `*const c_char`) in the FFI.
- Represents the Rust crate release.

### ABI version (packed u32)

- Defined manually in `musterbox-ffi` as `ABI_VERSION_MAJOR`, `ABI_VERSION_MINOR`, `ABI_VERSION_PATCH`.
- Exposed as `musterbox_abi_version() -> u32` (`major << 16 | minor << 8 | patch`).
- Bumped when the C ABI surface changes (new functions, changed signatures, new error codes).
- Consumed by engine plugins to check compatibility at load time.

### Protocol version

- Defined in `musterbox-protocol` as `ProtocolVersion::CURRENT`.
- Exposed as `musterbox_protocol_version()` (returns `*const c_char`) in the FFI.
- Bumped when the WebSocket JSON message format changes.

### Compatibility rules

| Scenario | Outcome |
|---|---|
| SDK major differs | Hard incompatibility — SDK must refuse to link/load |
| SDK minor/patch differs | Compatible — expected, runtime checks forward-compatible |
| Protocol version mismatch | Compatible — protocol negotiation happens at connect time |
| Unknown ABI version | FFI consumer should check `musterbox_abi_version()` at init |

## Consequences

- Version information is available at both the Rust and C levels.
- Engine plugin authors can gate features on ABI version.
- Semantic versioning is maintained throughout; breaking changes bump the major.
- The packed u32 ABI version is trivially comparable in C.

## Alternatives Considered

- **Single version number**: Mixes SDK and ABI concerns; a hotfix SDK release shouldn't bump the ABI.
- **No versioning**: Unsupportable in a heterogeneous deployment.
- **String comparison**: Over-engineered for a packed u32; SemVer strings are available for human consumption.
