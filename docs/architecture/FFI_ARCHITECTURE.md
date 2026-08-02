# FFI Architecture

## Design

The FFI crate (`musterbox-ffi`) provides a C ABI that wraps the Rust SDK. It is a thin translation layer:

```
C caller → extern "C" fn → catch_unwind → MusterBoxSdk method → catch_unwind return → C return code
```

## Function pattern

Every extern function follows the same structure:

```rust
#[unsafe(no_mangle)]
pub unsafe extern "C" fn musterbox_<name>(
    handle: *mut MusterBoxSdkHandle,
    ...params...,
) -> MusterBoxFfiStatus {
    // 1. Null check handle
    if handle.is_null() { return NULL_HANDLE; }

    // 2. Panic containment
    catch_unwind(AssertUnwindSafe(|| {
        let sdk = &mut *handle;
        // 3. Convert params (C → Rust)
        // 4. Call SDK method
        // 5. Convert result (Rust → C)
        OK
    })).unwrap_or(PANIC_CAUGHT)
}
```

## Handle management

- `musterbox_create`: Allocates `Box<Mutex<MusterBoxSdk>>`, returns raw pointer.
- `musterbox_destroy`: Takes ownership back, drops.
- All others: Lock mutex, call method, return status.

## Error mapping

| Rust error | FFI status |
|---|---|
| `SdkErrorCode::InvalidState` | `MBX_FFI_ERROR` |
| `SdkErrorCode::NotInitialized` | `MBX_FFI_ERROR` |
| `SdkErrorCode::AlreadyRunning` | `MBX_FFI_ERROR` |
| ... | `MBX_FFI_ERROR` |
| Null handle | `MBX_FFI_NULL_HANDLE` |
| Invalid argument | `MBX_FFI_INVALID_ARGUMENT` |
| Panic caught | `MBX_FFI_PANIC_CAUGHT` |
