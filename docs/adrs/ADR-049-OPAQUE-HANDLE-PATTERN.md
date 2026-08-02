# ADR-049: Opaque Handle Pattern for FFI

## Status

Accepted

## Context

When exposing a Rust SDK across a C ABI, the SDK instance must be represented as an opaque pointer that C code can hold, pass to FFI functions, and eventually free — without ever inspecting its internals.

## Decision

The FFI layer uses an opaque handle pattern:

```c
typedef void* MusterBoxSdkHandle;
```

In Rust:

```rust
/// Opaque handle returned by musterbox_create.
/// Must be destroyed via musterbox_destroy.
pub struct MusterBoxSdkHandle {
    inner: Mutex<MusterBoxSdk>,
}
```

- `musterbox_create` allocates a `Box<Mutex<MusterBoxSdkHandle>>` and returns a raw `*mut MusterBoxSdkHandle`.
- All subsequent FFI functions receive the handle, lock the inner `Mutex`, and operate on the SDK.
- `musterbox_destroy` takes ownership of the `Box` back, drops it, and frees the memory.
- The handle is `Send` but not `Sync` (the `Mutex` provides thread safety).

### Thread safety

- The `Mutex` allows the handle to be shared across threads safely.
- FFI functions are not `unsafe` from the C side (they take a handle), but Rust marks them `unsafe extern "C" fn` because raw pointer parameters are inherently unsafe.
- Only one FFI call per handle executes at a time (due to `Mutex`).

### Memory ownership rules

1. `musterbox_create` → caller owns the handle; must call `musterbox_destroy`.
2. `musterbox_string_free` → caller passes a string returned by the FFI; the FFI frees it.
3. `musterbox_buffer_free` → same for binary buffers.
4. Strings/buffers returned from other functions must be freed with the corresponding free function.

## Consequences

- C callers never see Rust internals; ABI stability is preserved.
- Thread safety is guaranteed without requiring the caller to manage synchronization.
- `Mutex` introduces a minor contention point (acceptable given SDK operations are not hot-path).
- If a handle is leaked, the SDK and all its resources are leaked (same as any resource handle in C).

## Alternatives Considered

- **Integer index into a global slab**: More complex; requires global state and lookup; handle is simpler.
- **Arc without Mutex**: Would require all SDK methods to be internally thread-safe; Mutex is simpler.
- **Raw struct pointer (not opaque)**: Breaks ABI if struct layout changes.
