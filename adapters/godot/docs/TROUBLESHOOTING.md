# MusterBox SDK — Troubleshooting Guide

## GDExtension Not Loading

If Godot doesn't load the extension, check the **Output** panel for error messages.

**Verify the `.gdextension` file** — Ensure `musterbox.gdextension` is in your project's `addons/musterbox/` directory and the library paths point to existing binaries.

**Check the entry symbol** — The `entry_symbol` must be `gdextension_init`. If you renamed the Rust crate, rebuild with the correct symbol.

## Library Not Found Errors

```
ERROR: Can't open dynamic library: res://bin/libmusterbox_godot.macos.debug.framework/...
```

**Cause**: The library file doesn't exist at the specified path.

**Solutions**:
- Build the Rust crate: `cd adapters/godot/rust && cargo build`
- Copy the output to `res://bin/` with the expected filename convention
- Or edit `musterbox.gdextension` to point at the build output directly:
  ```
  macos.debug = "res://../rust/target/debug/libmusterbox_godot.dylib"
  ```

**Library naming convention**:

| Platform | Debug | Release |
|----------|-------|---------|
| macOS | `libmusterbox_godot.macos.debug.framework/libmusterbox_godot.macos.debug` | `libmusterbox_godot.macos.release.framework/libmusterbox_godot.macos.release` |
| Windows | `libmusterbox_godot.windows.debug.x86_64.dll` | `libmusterbox_godot.windows.release.x86_64.dll` |
| Linux | `libmusterbox_godot.linux.debug.x86_64.so` | `libmusterbox_godot.linux.release.x86_64.so` |
| Android | `libmusterbox_godot.android.debug.arm64.so` | `libmusterbox_godot.android.release.arm64.so` |
| iOS | `libmusterbox_godot.ios.debug.a` | `libmusterbox_godot.ios.release.a` |

## Entry Point Not Found

```
ERROR: GDExtension entry point 'gdextension_init' not found.
```

**Cause**: The Rust crate did not export the `gdextension_init` function, or the library is from a different build.

**Solutions**:
- Rebuild the crate with `cargo clean && cargo build`
- Verify that `godot::init` is called in `lib.rs`
- Check for mismatched Godot/GDExtension API versions

## Missing Symbols

```
ERROR: get_class_constructor() returned nullptr for class 'MusterBoxNode'
```

**Cause**: The GDExtension registered classes but the Godot project doesn't have a matching `.gdextension` configuration, or an older version of the binary is loaded.

**Solutions**:
- Delete `.godot/` in your project to clear the extension cache, then restart Godot
- Ensure the `.gdextension` file is up to date
- Rebuild the Rust crate

## Godot Version Compatibility

This extension targets **Godot 4.2+**. Older 4.x versions may work but are not officially tested.

If you encounter crashes at startup, check the Godot version:

```gdscript
print(Engine.get_version_info())
```

The `compatibility_minimum = "4.2"` in the `.gdextension` file prevents loading on Godot 3.x or early 4.0 builds.

## macOS Code Signing Issues

When building locally, macOS may quarantine the `.dylib`:

```
xattr: com.apple.quarantine
```

Remove the quarantine attribute:

```bash
xattr -dr com.apple.quarantine libmusterbox_godot.macos.debug.framework
```

Or if using a standalone dylib:

```bash
xattr -dr com.apple.quarantine libmusterbox_godot.dylib
```

For release builds, sign the library with a valid Apple Developer certificate.

## Thread Safety Warnings

**Important**: Never access internal SDK state from threads other than the main (Godot) thread.

- The Rust GDExtension dispatches SDK work to a background thread, but all GDScript → Rust calls are marshalled to the Godot main thread.
- Signals emitted by the Rust side are also marshalled to the main thread.
- Do not call `MusterBox.*` methods inside `_thread()` or `Thread` instances — use `call_deferred()` instead.

## Performance Considerations

- **Event polling** happens every frame by default. For high-throughput scenarios, set `_auto_poll = false` and call `poll_events()` at your own cadence.
- **Tick budget** — The `tick()` method accepts a `budget_usec` parameter. Keep it under 5000 µs per frame to avoid frame drops.
- **Frequent status queries** — Avoid calling `get_status()` or `get_diagnostics()` every frame; cache the result and refresh periodically.
- **Payload sizes** — Keep event payloads under 64 KB for best performance. Larger payloads may be rejected.

## Common `initialize()` Errors

| Return Code | Meaning | Fix |
|-------------|---------|-----|
| 0 | Success | — |
| 1 | Not initialized | Call `initialize()` first. |
| 2 | Already initialized | Call `shutdown()` first. |
| 3 | Network error | Check API endpoint and connectivity. |
| 4 | Authentication failed | Provide valid credentials. |
| 5 | Invalid configuration | Set `config_resource` before `initialize()`. |
| 6 | Event submission failed | Check payload size and format. |
| 7 | Session expired | Re-authenticate. |

## Getting Help

If issues persist, check:

1. The **Output** panel in Godot for error messages
2. The system console (Console.app on macOS, Event Viewer on Windows)
3. Run the demo project at `adapters/godot/demo/` to isolate environment issues
