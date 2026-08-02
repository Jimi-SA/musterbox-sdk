# FFI Safety Guide

## Principles

1. **No undefined behavior across the boundary.** Rust panics must never propagate to C.
2. **All pointer parameters are validated.** Null checks on every handle, string, and buffer pointer.
3. **Memory is explicitly owned.** Every allocation has a corresponding free function.
4. **Thread safety is guaranteed.** The opaque handle uses an internal `Mutex` for synchronization.

## Panic containment

Every `extern "C" fn` wraps its body in `catch_unwind`:

```rust
let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
    // all work here
}));
```

If a Rust panic is caught:
- `MBX_FFI_PANIC_CAUGHT` is returned.
- The panic message is logged to stderr.
- The SDK handle remains usable (the Mutex is not poisoned).

## Null safety

All pointer parameters are checked at the top of each extern function:

```rust
if handle.is_null() {
    return MusterBoxFfiStatus::MBX_FFI_NULL_HANDLE;
}
```

Strings and buffers are similarly validated before dereference.

## Memory ownership

| Function | Ownership after call |
|---|---|
| `musterbox_create` | Caller owns handle |
| `musterbox_destroy` | Frees handle |
| `musterbox_string_free` | Frees string |
| `musterbox_buffer_free` | Frees buffer |
| All others | Caller retains ownership |

## Thread safety

- The handle stores `Mutex<MusterBoxSdk>`.
- Concurrent calls from multiple threads are safe (serialized by the Mutex).
- Data races are impossible at the ABI level.
- The SDK is `Send + Sync`.
