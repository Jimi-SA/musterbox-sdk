# ADR-005 — Command and Event Architecture

## Status

Accepted

## Context

Game engines typically run on a main thread with specific threading constraints. Unity's main thread owns all GameObject access. Godot's scene tree is single-threaded for most operations. Rust background threads cannot safely manipulate engine objects.

## Decision

The intended future architecture:

```
Engine sends commands to SDK →
SDK emits events to an engine-safe queue →
Engine polls or receives events on its main thread
```

Rust background threads must never directly manipulate Unity or Godot objects. All engine interaction goes through a thread-safe queue that the engine polls on its main thread.

## Consequences

- Engine thread safety is guaranteed by architecture
- No locking contention between SDK internals and engine
- Events are batched and delivered predictably
- Engine adapters own the thread-safety bridge
