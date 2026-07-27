# Protocol Timestamps

## Format

RFC 3339 UTC: `YYYY-MM-DDTHH:MM:SS.mmmZ`

Examples:
- `2026-07-27T12:34:56.789Z`
- `2026-01-01T00:00:00.000Z`

## Internal Representation

Unix milliseconds (i64). Enables O(1) comparison and arithmetic.

## Constraints

- Must end with `Z` (UTC only, no timezone offsets)
- Millisecond precision
- Valid date range: supported by i64 milliseconds

## Implementation

- Uses Howard Hinnant's `civil_from_days` algorithm for date decomposition
- `floor_div` handles negative eras correctly (pre-1970 dates)
- Manual `Serialize`/`Deserialize` (not derived)

## Usage

```rust
use musterbox_protocol::timestamp::ProtocolTimestamp;

let ts = ProtocolTimestamp::now();
println!("{}", ts); // "2026-07-27T12:34:56.789Z"

let epoch = ProtocolTimestamp::EPOCH;
assert_eq!(epoch.as_millis(), 0);

let t1 = ProtocolTimestamp::from_millis(1000);
let t2 = ProtocolTimestamp::from_millis(3500);
assert_eq!(t1.duration_millis(t2), 2500);
```
