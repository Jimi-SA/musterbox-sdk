# WebSocket Event Plane Integration Guide

## Overview

Real-time communication with the MusterBox backend is provided by the
`musterbox-event-plane` crate. It owns the WebSocket client, the connection
state machine, sequence tracking, resume tokens, and heartbeat supervision.

From the application's point of view, the primary surface is the high-level
SDK wallet stream (`MusterBoxSdk::start_wallet_stream` / `poll_wallet_updates`),
which is built on this crate. Use `EventPlane` directly when you need
lower-level control of the event connection.

> The crate is named `musterbox-event-plane` (not `musterbox-websocket`).
> There is no `EventPlaneClient`, `EventPlaneHandler`, or `OutboundMessage`
> type. Event delivery is **polling-based**; there are no callback or
> subscribe APIs on the SDK.

## Configuration

WebSocket tuning lives in `WebSocketConfig` (from `musterbox-config`), nested
under `MusterBoxConfig.websocket`:

| Field | Default | Purpose |
|---|---|---|
| `url_override` | `None` | Override the default WebSocket URL |
| `wallet_url_override` | `None` | Override the wallet balance stream URL (same host, backend port + 1 by default) |
| `connect_timeout_ms` | 10,000 | Connection establishment timeout |
| `heartbeat_interval_ms` | 15,000 | Interval between heartbeat pings |
| `heartbeat_timeout_ms` | 5,000 | Timeout awaiting a heartbeat response |
| `max_missed_heartbeats` | 3 | Missed heartbeats before disconnect |
| `reconnect_delay_ms` | 1,000 | Delay between reconnection attempts |
| `max_reconnect_attempts` | 5 | Maximum attempts before giving up |
| `resume_lifetime_secs` | 86,400 | Resume-token validity window |

## Core Types

```rust
use musterbox_event_plane::{
    EventPlane, PlaneEvent, SessionProvider, SequenceTracker,
    HeartbeatMonitor, ResumeToken, ResumeState, ConnectionState, StateMachine,
};
use musterbox_config::WebSocketConfig;
```

### `EventPlane`

```rust
pub struct EventPlane { /* opaque */ }

impl EventPlane {
    pub fn new(config: WebSocketConfig, url: String, session: Arc<dyn SessionProvider>) -> Self;
    pub async fn connect(&self) -> Result<(), WsError>;
    pub fn is_shutdown_requested(&self) -> bool;
    pub fn build_auth_message(&self) -> Result<String, WsError>;
    pub fn cancel_token(&self) -> &CancellationToken;
}
```

`connect()` runs the connection loop: it authenticates over the socket,
maintains heartbeats, tracks message sequencing, and reconnects with a resume
token on transient failure.

### `SessionProvider`

The event plane reads credentials through this trait. `SessionManager`
implements it, so a session-backed plane always uses current tokens:

```rust
pub trait SessionProvider: Send + Sync {
    fn access_token(&self) -> Option<String>;
    fn has_valid_token(&self) -> bool;
    fn game_id(&self) -> &str;
}
```

### `PlaneEvent`

Lifecycle events emitted by the plane:

```rust
pub enum PlaneEvent {
    Connected,
    Disconnected { reason: String },
    Degraded { reason: String },
    Reconnecting { attempt: u32 },
    MessageReceived { size: usize },
    MessageSent { size: usize },
    ShutdownComplete,
}
```

### Supporting Types

- `SequenceTracker` — monotonic per-session sequence numbers
- `HeartbeatMonitor` — tracks missed heartbeats against the config thresholds
- `ResumeToken` / `ResumeState` — resume protocol state for seamless reconnect
- `ConnectionState` / `StateMachine` — the connection lifecycle
  (`Disconnected`, `Connecting`, `Authenticating`, `Connected`, `Degraded`,
  `Reconnecting`, `Shutdown`)
- `WsError` / `WsErrorCode` — WebSocket error types (see
  `WEBSOCKET_ERROR_CODES.md`)

## High-Level SDK API

For most games the SDK wallet stream is the only WebSocket surface needed:

```rust
use musterbox_sdk::{MusterBoxSdk, UnvalidatedConfig, ValidationMode};

let sdk = MusterBoxSdk::initialize(validated)?;

// Opens the real-time balance stream (returns false if no wallet URL is
// derivable from config).
sdk.start_wallet_stream(Some(access_token));

// Poll for balance updates each frame.
for update in sdk.poll_wallet_updates(64) {
    println!("wallet update: {update:?}");
}

let state = sdk.wallet_stream_state(); // WalletStreamState::Connected | ... | Disconnected
sdk.stop_wallet_stream();
```

Because delivery is polling-based, engine adapters drain `poll_wallet_updates`
once per frame and republish via engine events (e.g. the Godot
`wallet_balance_updated` signal).

## Error Handling

See `WEBSOCKET_ERROR_CODES.md` for the full `WsErrorCode` list. The common
failure modes are auth failure (`WsAuth`), connect timeout (`WsTimeout`),
heartbeat loss (`HeartbeatTimeout`), and resume failure (`ResumeInvalid`).

## Related Documents

- `docs/integration/SESSION_SECURITY_GUIDE.md` — session credentials used by
  `SessionProvider`
- `docs/integration/TRANSPORT_API_GUIDE.md` — control-plane HTTP transport
- `docs/architecture/OUTBOUND_PIPELINE_ARCHITECTURE.md` — how events flow to
  the plane
- ADR-036 (HTTP vs WebSocket), ADR-037 (WebSocket library choice),
  ADR-038 (connection state machine), ADR-039 (resume token protocol),
  ADR-040 (sequence tracking)
