# Protocol Message Registry

## Overview

The `MessageRegistry` stores metadata about all known protocol message kinds. It serves as a single source of truth for message validation, documentation, and schema generation.

## Default Registry

`build_default_registry()` returns 27 message kinds:

### Commands (7)
| Kind | Description | Requires Response |
|------|-------------|-------------------|
| sdk.initialize | Initialize the SDK instance | Yes |
| session.open | Open a new session | Yes |
| session.close | Close an existing session | Yes |
| event.submit | Submit gameplay events | Yes |
| flush | Flush buffered events | Yes |
| health.check | Check SDK health status | Yes |
| compatibility.check | Check compatibility with remote | Yes |

### Events (20)
| Kind | Description |
|------|-------------|
| game.created | Game creation event |
| game.updated | Game update event |
| game.published | Game publication event |
| player.joined | Player join event |
| player.left | Player leave event |
| match.created | Match creation event |
| match.started | Match start event |
| match.completed | Match completion event |
| match.cancelled | Match cancellation event |
| tournament.created | Tournament creation event |
| tournament.started | Tournament start event |
| tournament.completed | Tournament completion event |
| squad.created | Squad creation event |
| squad.joined | Squad join event |
| squad.left | Squad leave event |
| sdk.initialized | SDK initialization complete |
| session.opened | Session opened |
| session.closed | Session closed |
| event.buffered | Event buffered locally |
| event.flushed | Events flushed to platform |

### Responses (7)
| Kind | Description |
|------|-------------|
| sdk.initialize.accepted | SDK init accepted |
| session.open.accepted | Session open accepted |
| session.close.accepted | Session close accepted |
| event.submit.accepted | Event submission accepted |
| flush.accepted | Flush accepted |
| health.check.ok | Health check passed |
| compatibility.check.result | Compatibility check result |

## Usage

```rust
use musterbox_protocol::registry::build_default_registry;

let registry = build_default_registry();
assert!(registry.is_registered("sdk.initialize"));
assert!(registry.is_registered("game.created"));

let kinds = registry.kinds();
assert_eq!(kinds.len(), 27);
```
