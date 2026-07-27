# Godot Adapter

## Status: NOT IMPLEMENTED

This directory will contain the Godot adapter for the MusterBox SDK.

The Godot adapter will be a thin wrapper that:

- Translates Godot Variant types to/from C ABI types
- Handles Godot lifecycle callbacks (Node)
- Routes events between Godot's main thread and the SDK
- Provides Godot-friendly API surface

## Requirements

- Must not duplicate core SDK logic
- Must not contain authentication, retry, or protocol logic
- Must handle Godot's single-threaded scene tree model
- Must provide thread-safe event queue for main thread polling

See `docs/architecture/SDK_ARCHITECTURE_CONTRACT.md` for adapter responsibilities.
