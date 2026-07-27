# ADR-002 — Rust Core with Thin Engine Adapters

## Status

Accepted

## Context

MusterBox targets multiple game engines (Unity, Godot 4, future: Unreal, native). Each engine has its own runtime model, language, and memory management. Duplicating business logic across engines is unsustainable.

## Decision

The SDK core is written in Rust and exposes a stable C ABI. Each engine gets a thin adapter that:

- Translates engine-native types to/from C ABI types
- Handles engine lifecycle callbacks
- Routes events between the engine main thread and the SDK

Engine adapters must not contain:

- Authentication workflows
- Retry logic
- Event sequencing
- Protocol parsing
- Business rules

## Consequences

- New engines require only a thin adapter, not a full SDK rewrite
- Core logic is shared and tested once
- FFI safety is concentrated in `musterbox-ffi`
- Each engine retains full control over its own threading model
