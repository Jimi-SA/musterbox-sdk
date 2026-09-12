# Versioning

## Three independent axes

| Axis | Format | Example | Bumped when |
|---|---|---|---|
| SDK | SemVer | 1.0.0 | Any crate change |
| ABI | packed u32 | 1.2.0 | C ABI surface changes |
| Protocol | two-part string | 1.0 | Wire format changes |

## ABI version

The ABI version is a packed `u32`:
- `major << 16 | minor << 8 | patch`

Query at runtime from C: `uint32_t abi = musterbox_abi_version();`

### Compatibility matrix

| SDK major same | ABI major same | Outcome |
|---|---|---|
| Yes | Yes | Compatible |
| Yes | No | Incompatible |
| No | Yes | Potentially incompatible |
| No | No | Incompatible |

## Protocol version

The protocol version is negotiated at connect time via the WebSocket handshake. A mismatch results in a connection rejection with a clear error.

## Version exposure

| Layer | How to query |
|---|---|
| Rust crate | `musterbox_sdk::SDK_VERSION` |
| C ABI | `musterbox_sdk_version()` |
| C ABI (packed) | `musterbox_abi_version()` |
| CLI | `musterbox sdk version` |
| CLI (ABI only) | `musterbox sdk abi-version` |
