# ADR-040: Sequence Tracking and Gap Detection Strategy

## Status

Accepted

## Date

2026-07-29

## Context

The MusterBox SDK's transport layer delivers messages over an unreliable
medium (WebSocket), where messages may arrive out of order or not at all.
The SDK must detect gaps in the message sequence to:

1. **Trigger recovery**: When a gap is detected, the client should request
   retransmission of the missing messages.
2. **Preserve ordering**: The SDK guarantees in-order delivery to application
   code. Messages that arrive out of order must be buffered until gaps are
   filled.
3. **Detect permanent loss**: If a gap cannot be filled (because the server
   has compacted the log), the SDK must inform the application.
4. **Avoid pathological reordering**: Under normal conditions, messages arrive
   in order. Gap detection must not trigger false positives due to minor
   network jitter.

## Decision

We use a **monotonically increasing sequence number** assigned by the server,
with a **sliding window gap tracker** on the client.

### Sequence Number Assignment

- The server assigns a `sequence: u64` to every message.
- Sequence numbers are monotonically increasing per session.
- There are no gaps in server-side assignment. Every message gets the next
  integer.
- Sequence numbers wrap only after `u64::MAX` (effectively never).

### Client-Side Gap Detection

```rust
pub struct SequenceTracker {
    /// The highest contiguous sequence number received.
    last_contiguous: AtomicU64,
    /// The highest sequence number received (may be non-contiguous).
    last_received: AtomicU64,
    /// Set of sequence numbers received beyond `last_contiguous`.
    pending: Mutex<BTreeSet<u64>>,
    /// Maximum gap size before triggering recovery.
    max_gap: usize,
}
```

### Gap Detection Algorithm

```
On receive(seq):
  if seq == last_contiguous + 1:
    last_contiguous = seq
    deliver any buffered messages that are now contiguous
  else if seq > last_contiguous + 1:
    add seq to pending set
    if pending.len() >= max_gap:
      emit GapDetected { from: last_contiguous + 1, to: seq - 1 }
      request recovery from server
  else if seq <= last_contiguous:
    // Duplicate — already delivered. Drop or ack.
  else if seq in pending:
    // Already received out of order. Drop duplicate.
```

### Gap Recovery

When a gap is detected:

1. The client sends a `RECOVER_GAPS` frame to the server with the range
   `[from, to]`.
2. The server re-sends each message in the range (if still available).
3. The client fills the gap as retransmissions arrive.
4. If the server reports some messages are unavailable (compacted), the
   client marks those sequence numbers as permanently lost and emits a
   `PermanentGap` event to the application.

### Gap Timeout

In addition to the count-based `max_gap` threshold, a **timeout-based**
gap detector runs:

```rust
pub struct GapTimeout {
    /// Maximum time to wait for a missing sequence before requesting recovery.
    timeout: Duration,
    /// Tracks the earliest unreceived sequence and its timestamp.
    earliest_gap: Mutex<Option<(u64, Instant)>>,
}
```

If a sequence number is missing for longer than `timeout` (default: 1 second),
the client proactively requests recovery even if `max_gap` has not been reached.
This prevents head-of-line blocking when a single message is delayed.

### Configuration

```rust
pub struct SequenceTrackingConfig {
    /// Maximum number of out-of-order messages before gap detection fires.
    /// Default: 32.
    pub max_gap_size: usize,
    /// Maximum time before a missing sequence triggers recovery.
    /// Default: 1 second.
    pub gap_timeout: Duration,
    /// Whether to deliver messages out of order if the application opts in.
    /// Default: false.
    pub strict_ordering: bool,
}
```

### Out-of-Order Delivery (Optional)

If `strict_ordering` is `false`, the SDK may deliver non-contiguous messages
to the application with a flag indicating they arrived ahead of their sequence
position. This is an opt-in escape hatch for latency-sensitive consumers.

## Consequences

### Positive

- **Deterministic gap detection**: The algorithm has clear, testable behavior
  for every sequence number arrival pattern.
- **Count-based + time-based coverage**: Short bursts of missing messages are
  caught by `max_gap`. A single dropped message is caught by `gap_timeout`.
- **Duplicate suppression**: Duplicate sequence numbers are detected and
  dropped without confusing the tracking state.
- **Permanent loss detection**: The SDK can differentiate between a transient
  gap (recoverable) and a permanent gap (data loss), and surface the latter
  to the application.
- **Bounded memory**: The `pending` set is bounded by `max_gap_size`. Beyond
  that, recovery is triggered and the set is drained.

### Negative

- **Server-side assignment required**: Sequence numbers must come from the
  server. This adds latency to message ingestion (the server must assign a
  sequence before acknowledging).
- **BTreeSet overhead**: The pending set uses a BTreeSet for ordered insertion
  and iteration. For very high throughput (>100K msg/s), this could be
  measurable. Mitigation: benchmark and consider a bitmap-based tracker.
- **Recovery traffic**: Gap recovery generates additional round trips. Under
  normal conditions this is zero, but under packet loss it could amplify
  traffic.

### Risks

- **Sequence number exhaustion**: With `u64`, exhaustion is not a practical
  concern (>1 billion messages per second for 500 years). Not a risk.
- **False gap detection on reconnect**: After reconnection, the initial
  sequence number may not be `last_contiguous + 1`. Mitigation: on reconnect,
  the resume token includes the expected next sequence, and the tracker is
  reset to match.
- **Recovery storm**: If many clients detect gaps simultaneously, the server
  may be overwhelmed with recovery requests. Mitigation: jittered recovery
  requests with exponential backoff.
