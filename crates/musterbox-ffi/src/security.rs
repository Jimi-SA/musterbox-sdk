//! Environment integrity checks (secure purchase pre-flight).
//!
//! The implementation lives in the SDK core (`musterbox_sdk::security`) so the
//! FFI layer contains no business logic of its own; this module only re-exports
//! the SDK surface so existing callers (`musterbox_godot`, the C ABI entry
//! `musterbox_check_environment_integrity`) keep a stable path. The FFI layer
//! performs no networking itself — every backend communication is owned by the
//! SDK core.

pub use musterbox_sdk::security::*;
