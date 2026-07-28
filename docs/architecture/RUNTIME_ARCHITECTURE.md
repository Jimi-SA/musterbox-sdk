# MusterBox SDK Runtime Architecture

## System Overview

The MusterBox SDK runtime is a threaded bridging layer between a networked game server and a game engine (Unity, Godot, Unreal, or custom). It processes network protocol messages on background worker threads, manages session state, and exposes results to the engine through a thread-safe polling interface.

The runtime enforces strict separation of concerns: engine objects live on the main thread, protocol processing lives on worker threads, and the adapter bridges the two at defined synchronization points.

## Component Diagram

```
┌─────────────────────────────────────────────────────────┐
│                     Game Engine                         │
│                   (Main Thread)                         │
│                                                         │
│   ┌──────────────┐    ┌──────────────────────────────┐ │
│   │  Engine Loop │───▶│  Adapter (User-Provided)      │ │
│   │  poll()      │    │  on_player_joined()           │ │
│   └──────┬───────┘    │  on_state_update()            │ │
│          │            └──────────────────────────────┘ │
└──────────┼─────────────────────────────────────────────┘
           │
           │  Main Thread Boundary
           │
┌──────────┼─────────────────────────────────────────────┐
│          ▼           Runtime (MusterBox SDK)            │
│                                                         │
│   ┌──────────────────────────────────────────────────┐ │
│   │              Event Queue (Bounded)                │ │
│   │   Workers enqueue results, poll() drains          │ │
│   └──────────────────────┬───────────────────────────┘ │
│                          │                              │
│   ┌──────────────────────┴───────────────────────────┐ │
│   │              Worker Pool                          │ │
│   │   ┌──────────┐ ┌──────────┐ ┌──────────┐        │ │
│   │   │ Critical │ │Restartable│ │ Optional │  ...   │ │
│   │   │ Workers  │ │ Workers  │ │ Workers  │        │ │
│   │   └──────────┘ └──────────┘ └──────────┘        │ │
│   └──────────────────────┬───────────────────────────┘ │
│                          │                              │
│   ┌──────────────────────┴───────────────────────────┐ │
│   │              Command Queue (Bounded)               │ │
│   │   poll() enqueues commands, workers dequeue        │ │
│   └──────────────────────┬───────────────────────────┘ │
│                          │                              │
└──────────────────────────┼─────────────────────────────┘
                           │
                           │  Worker Thread Boundary
                           │
┌──────────────────────────┼─────────────────────────────┐
│                          ▼                              │
│                 Transport Layer                         │
│   ┌──────────────────────────────────────────────────┐ │
│   │  TCP / WebSocket / UDP                            │ │
│   │  Parses raw bytes → Validated Messages            │ │
│   └──────────────────────┬───────────────────────────┘ │
│                          │                              │
│                    ┌─────┴─────┐                       │
│                    │ Game Server│                       │
│                    └───────────┘                       │
└─────────────────────────────────────────────────────────┘
```

## Core Components

### 1. Runtime

The top-level orchestrator. Manages the lifecycle state machine (Constructed → Running → Stopping → Stopped), owns the worker pool, and provides the public API for engine integration. The runtime never owns engine objects.

**Key files:** `src/runtime/mod.rs`, `src/runtime/config.rs`

### 2. Worker Pool

A collection of supervised worker threads that process commands and produce events. Workers are classified by criticality (Critical, Restartable, Optional) and are subject to bounded restart policies.

**Key files:** `src/workers/pool.rs`, `src/workers/worker.rs`

### 3. Command Queue

A bounded, lock-free queue that carries commands from the main thread to worker threads. Commands are protocol-level operations (e.g., "send message", "update state"). Full queues produce explicit `Overloaded` errors — commands are never silently dropped.

**Key files:** `src/queues/command_queue.rs`

### 4. Event Queue

A bounded, lock-free queue that carries events from worker threads to the main thread. Events include completed operations, server messages, and error notifications. The main thread drains this queue during `poll()`.

**Key files:** `src/queues/event_queue.rs`

### 5. Adapter

A trait implemented by the engine integration layer. The adapter translates protocol-level events into engine operations. Adapter methods are only called during `poll()` on the main thread. The runtime never calls adapter methods from worker threads.

**Key files:** `src/adapter/mod.rs`

### 6. Transport

A pluggable layer that handles network I/O and message serialization. The transport receives raw bytes from the network, validates and deserializes them into typed protocol messages, and passes them to the runtime. Invalid messages are rejected at the transport level — the runtime only receives validated messages.

**Key files:** `src/transport/mod.rs`

### 7. Supervisor

Monitors worker health, manages restart budgets, and handles failure escalation. The supervisor tracks restart counts, applies cooldown periods, and escalates failures up the criticality hierarchy when restart budgets are exhausted.

**Key files:** `src/supervisor/mod.rs`

## Data Flow

### Inbound (Server → Engine)

```
1. Network receives raw bytes
2. Transport parses and validates into ValidatedEvent
3. Transport enqueues event into Event Queue
4. Worker pool picks up event for processing (if needed)
5. Processed result enqueued into Event Queue
6. Engine calls poll()
7. poll() drains Event Queue
8. Adapter methods invoked for each event
9. Engine updates state based on adapter calls
```

### Outbound (Engine → Server)

```
1. Engine calls runtime method (e.g., send_message())
2. Runtime creates ValidatedCommand
3. Command enqueued into Command Queue
4. Worker dequeues command
5. Worker processes command, produces protocol message
6. Transport serializes message into bytes
7. Network sends bytes to server
```

## Thread Model

| Thread | Responsibilities |
|---|---|
| Main Thread | Engine loop, `poll()`, adapter calls, command enqueue |
| Worker Threads | Command processing, event generation, protocol logic |
| Transport Thread | Network I/O, message parsing, validation |
| Background Thread | Queue monitoring, metrics collection, health checks |

All cross-thread communication occurs through bounded lock-free queues. No shared mutable state is accessed directly.

## Error Handling

Errors are categorized by severity:

- **Recoverable:** Worker failure within restart budget → worker restarted.
- **Degraded:** Non-critical worker failure, budget exhausted → feature degraded.
- **Fatal:** Critical worker failure, budget exhausted → runtime stops.

All errors are surfaced through the adapter's error callback and available via diagnostic APIs.
