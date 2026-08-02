# ADR-055: P/Invoke Strategy for Unity

## Status

Accepted

## Context

The Unity SDK must call the Rust SDK through the C ABI via P/Invoke. C# marshaling, memory management, and platform-specific library loading must be handled correctly.

## Decision

### DllImport declarations

All C ABI functions are declared in `NativeBindings.cs` using `[DllImport("musterbox_ffi")]`:

```csharp
[DllImport("musterbox_ffi", CallingConvention = CallingConvention.Cdecl)]
public static extern int musterbox_create(
    [MarshalAs(UnmanagedType.LPStr)] string configJson,
    UIntPtr configLen,
    out IntPtr outHandle
);
```

### Memory management

1. **Handle ownership**: `musterbox_create` returns an `IntPtr` handle. `musterbox_destroy` frees it. The C# wrapper ensures `musterbox_destroy` is called on shutdown.
2. **Returned strings**: Functions returning `MusterBoxString` or `MusterBoxBuffer` are freed via `musterbox_string_free` or `musterbox_buffer_free` after the C# caller copies the data.
3. **No GC pressure**: Marshal.PtrToStringAnsi creates managed strings; native memory is freed immediately after.

### Platform support

- **Windows**: `musterbox_ffi.dll` in `Plugins/Windows/`
- **macOS**: `libmusterbox_ffi.dylib` in `Plugins/macOS/`
- **Linux**: `libmusterbox_ffi.so` in `Plugins/Linux/`
- **Android**: `libmusterbox_ffi.so` in `Plugins/Android/`
- **iOS**: `libmusterbox_ffi.a` statically linked

### Thread safety

- All SDK calls are marshaled to the native thread pool internally.
- The C# `ThreadDispatcher` utility handles main-thread callbacks.
- Unity `MonoBehaviour` methods (`Update`, `OnDestroy`) run on the main thread.

## Consequences

- C# callers have a clean, type-safe API without manual marshaling.
- Memory leaks are prevented by deterministic free calls.
- Platform-specific library loading is handled by Unity's plugin system.

## Alternatives Considered

- **C++/CLI wrapper**: Unity does not support C++/CLI on all platforms.
- **COM interop**: Overkill for a simple C ABI.
- **Manual LoadLibrary**: Unity's DllImport handles platform resolution.
