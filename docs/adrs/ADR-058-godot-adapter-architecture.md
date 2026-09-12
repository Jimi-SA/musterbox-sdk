# ADR-058: Godot 4 Adapter Architecture

## Status

Accepted

## Context

The MusterBox SDK must support Godot 4 as a first-class game engine integration. Unlike Unity's P/Invoke approach (see ADR-055), Godot 4 uses the GDExtension API for native code integration. The Rust ecosystem has mature bindings via the `gdext` crate (formerly godot-rust), which provides direct Rust-to-Godot binding without an intermediate C wrapper.

Key considerations:
- Godot 4 uses GDExtension (not GDNative from Godot 3)
- The adapter must expose the same SDK functionality as the Unity adapter
- GDScript developers need a natural Godot-style API (nodes, signals, resources)
- Thread safety must be maintained across the Rust–Godot boundary
- The adapter must work in the editor (tool scripts) and at runtime

## Decision

We adopt the `gdext` crate as the sole bridge between Rust and Godot 4. The adapter is structured as a Rust crate that compiles to a `.gdextension` shared library, loaded by the Godot editor and runtime.

### Architecture Layers

1. **Rust GDExtension Crate** (`adapters/godot/rust/`)
   - Depends on `gdext` for Godot bindings
   - Implements Godot classes (Node, Resource) exposed to GDScript
   - Links to `musterbox-ffi` for SDK operations
   - Compiled per-platform via Cargo

2. **Godot Addon** (`adapters/godot/addons/musterbox/`)
   - `.gdextension` manifest file referencing the native library
   - GDScript wrapper classes (optional convenience layer)
   - Editor plugin configuration
   - Demo project and example scripts

3. **GDScript-Facing API** (see ADR-059)
   - `MusterBoxNode` — primary SDK node
   - `MusterBoxConfigResource` — configuration resource
   - `MusterBox` autoload — global singleton for convenience

### Thread Safety

- Godot's main thread is the "scene thread". SDK operations that may block are dispatched via `gdext`'s `std`-compatible thread pool.
- Callbacks and signals from the SDK (e.g., connection status, event received) are marshalled back to the Godot main thread using `godot::engine::call_deferred` or `gdext`'s `ToGodot` conversions.
- `musterbox-ffi` opaque handles are thread-safe by design (see ADR-049).

## Consequences

### Positive

- **Native performance**: No C wrapper overhead; direct Rust FFI to Godot.
- **Type-safe bindings**: `gdext` provides compile-time checked Godot API calls.
- **Lifecycle integration**: Godot signals (ready, process, exit) map naturally to SDK lifecycle (initialize, tick, shutdown).
- **Editor support**: Tool scripts can use the SDK for editor-time validation.
- **Code reuse**: Shared SDK core (`musterbox-core`, `musterbox-ffi`) is identical between Unity and Godot adapters.

### Negative

- **Build complexity**: GDExtension libraries must be compiled per-platform and per-Godot version.
- **`gdext` version coupling**: The adapter is tied to a specific `gdext` version, which must match the Godot 4 minor version.
- **Limited Godot 3 support**: Godot 3 is not supported (GDNative is deprecated).
- **Editor restart**: Changes to the `.gdextension` library require a Godot editor restart.
- **Unsafe boundary**: `gdext` requires `unsafe impl ExtensionLibrary` at the extension entry
  point. The godot crate is therefore a sanctioned `unsafe_code` exception, mirroring the
  `musterbox-ffi` / `musterbox-native` / `musterbox-wasm` interop surfaces (declared via
  `[lints.rust] unsafe_code = "allow"` in `adapters/godot/rust/Cargo.toml`). All SDK calls
  remain safe; unsafe is confined to the gdext glue.

### Risks

- `gdext` API instability across Godot 4 minor releases may require adapter updates.
- Godot's thread model requires careful marshalling of SDK callbacks to avoid crashes.
- GDScript error handling is less structured than C#; errors must be surfaced as signals or return codes.

## Alternatives Considered

- **GDNative (Godot 3)**: Rejected — Godot 3 is end-of-life; GDNative is replaced by GDExtension.
- **C API via GDExtension**: Writing raw C extensions is more flexible but loses `gdext`'s type safety and ergonomics.
- **GDScript-only wrapper**: Wrapping the C ABI in pure GDScript using `NativeExtension` is possible but would miss Rust's performance and safety guarantees.
- **C# via Godot Mono**: Godot 4 has first-class C# support, but the SDK core is Rust; adding a C# intermediate layer duplicates the Unity adapter pattern.
