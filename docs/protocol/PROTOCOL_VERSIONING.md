# Protocol Versioning

## Version Format

`MAJOR.MINOR` — Two integers, no patch level.

- **Major** (u16): Incremented for breaking changes. Messages with different major versions are incompatible.
- **Minor** (u16): Incremented for backward-compatible additions. Higher minor versions are always compatible with lower minor versions of the same major.

## Current Version

Protocol version **1.0** (`ProtocolVersion::CURRENT`).

## Compatibility Check

```rust
let v1_0 = ProtocolVersion::new(1, 0);
let v1_1 = ProtocolVersion::new(1, 1);
let v2_0 = ProtocolVersion::new(2, 0);

assert!(v1_1.is_compatible_with(v1_0));   // same major, higher minor
assert!(!v1_0.is_compatible_with(v1_1));  // same major, lower minor
assert!(!v2_0.is_compatible_with(v1_0));  // different major
```

## Independence

The protocol version is independent of:
- SDK crate version (semver)
- Configuration schema version
- FFI ABI version
- Unity adapter version
- Godot adapter version

This allows the protocol to evolve without requiring coordinated releases across all components.
