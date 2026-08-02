# WebSocket Event Plane Integration Guide

## Overview

The `musterbox-websocket` crate provides the WebSocket event-plane client for the MusterBox SDK. It handles real-time bidirectional communication with the MusterBox backend for game events, state synchronization, and streaming operations.

## Core Components

### `EventPlaneClient`

The main client struct managing a WebSocket connection with automatic reconnection, heartbeat, and protocol negotiation.

```rust
use musterbox_config::{Environment, WebSocketConfig};
use musterbox_websocket::{EventPlaneClient, EventPlaneHandler};

let config = WebSocketConfig {
    url: "wss://events.musterbox.dev/v1".to_string(),
    heartbeat_interval_ms: 15000,
    reconnect_delay_ms: 1000,
    max_reconnect_attempts: 5,
    message_timeout_ms: 30000,
};
let client = EventPlaneClient::new(config);
```

### Connecting

```rust
use musterbox_websocket::SessionToken;

let token = SessionToken::new("my-session-token");
client.connect(&token).await?;
```

### Subscribing to Events

```rust
client.subscribe("game:state").await?;
client.subscribe("player:*").await?;  // Wildcard pattern
```

### Receiving Messages

```rust
use musterbox_websocket::EventPlaneMessage;

while let Some(message) = client.next().await {
    match message {
        EventPlaneMessage::Event { channel, payload } => {
            // Handle event
        }
        EventPlaneMessage::HeartbeatAck => {
            // Heartbeat acknowledged
        }
        EventPlaneMessage::Error { code, message } => {
            // Handle protocol error
        }
        EventPlaneMessage::Disconnected { reason } => {
            // Handle disconnection
        }
    }
}
```

### Sending Messages

```rust
use musterbox_websocket::OutboundMessage;

let msg = OutboundMessage::new("player:move", serde_json::json!({
    "x": 10.0,
    "y": 20.0,
    "z": 30.0,
}));
client.send(msg).await?;
```

## Reconnection

The client automatically attempts reconnection on disconnect using exponential backoff. The reconnection strategy is configurable through `WebSocketConfig`.

## Heartbeat

Heartbeat messages are sent at the configured interval. If no heartbeat acknowledgment is received within `message_timeout_ms`, the connection is considered dead and a reconnection cycle begins.

## Thread Safety

`EventPlaneClient` is `Send + Sync`. All methods can be called from any thread. Incoming messages are buffered internally and drained via `next()`.

## Error Handling

See [`WEBSOCKET_ERROR_CODES.md`](./WEBSOCKET_ERROR_CODES.md) for the complete list of WebSocket error codes and remediation steps.
