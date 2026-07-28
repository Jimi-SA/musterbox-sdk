# ADR-019: Runtime Owns No Engine Objects

## Status

Accepted

## Context

The MusterBox SDK runtime operates as a bridging layer between a networked game server and a game engine (Unity, Godot, or similar). Engine objects — scenes, nodes, components, transforms — live exclusively within the engine's own thread and memory model. The runtime executes worker threads on a dedicated background thread pool, processing commands and events in a polling loop.

The critical constraint is thread affinity. In Unity, managed objects may only be touched from the main thread. In Godot, scene tree operations are main-thread-only. Any model where runtime workers directly create, mutate, or read engine objects introduces data races, undefined behavior, and crashes that are difficult to reproduce or diagnose.

The runtime must therefore maintain a strict boundary: it processes protocol-level commands and events (bytes, structured data) but never holds references to, or performs operations on, engine-side objects.

## Decision

The runtime will own **no engine objects**. The boundaries are defined as follows:

1. **Worker threads process only protocol data.** Workers deserialize incoming messages, apply business logic to protocol-level state (session state, pending commands, serialization buffers), and emit outgoing messages. They never touch engine APIs.

2. **The adapter is the sole bridge.** An adapter implementation provided by the engine integration layer is responsible for translating protocol-level events into engine operations and for translating engine inputs into protocol commands. The runtime calls the adapter at well-defined synchronization points on the main thread.

3. **Polling model enforces the boundary.** The runtime exposes a `poll()` method intended to be called from the engine's main thread each frame. During `poll()`, the runtime drains completed worker results and invokes adapter callbacks. No worker thread ever calls into the adapter directly.

4. **Main-thread safety is the adapter's contract.** The adapter implementation guarantees that all calls it receives are made from the main thread. The runtime guarantees that it only invokes adapter methods within `poll()`.

5. **No shared mutable state.** Communication between worker threads and the main thread occurs exclusively through lock-free bounded queues. Workers enqueue results; the main thread dequeues them during `poll()`. No mutex, cell, or shared reference is used for cross-thread communication.

## Consequences

**Positive:**

- Zero risk of engine object corruption from worker threads.
- The runtime is testable without any engine dependency — adapters can be stubbed or mocked.
- Engine integration becomes a clean adapter implementation rather than a pervasive dependency.
- Thread-safety reasoning is simplified: workers have no access to anything engine-related.

**Negative:**

- Every piece of data that must cross the boundary must be serialized into protocol messages and deserialized by the adapter, adding a small amount of overhead.
- Adapter implementations must be carefully written to avoid doing heavy work inside `poll()` (which blocks the main thread).
- Debugging requires understanding two distinct execution contexts (worker thread vs main thread).

**Mitigations:**

- The SDK provides reference adapter implementations for Unity and Godot that demonstrate correct patterns.
- Documentation clearly states the `poll()` contract and time budgets.
- Adapter violations (e.g., allocating large objects in callbacks) are the integration author's responsibility; the SDK provides lint-level guidance via examples.
