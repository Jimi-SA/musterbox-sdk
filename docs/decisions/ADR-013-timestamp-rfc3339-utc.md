# ADR-013: Timestamp Serialization as RFC 3339 UTC

## Status
Accepted

## Context
Protocol messages require deterministic, unambiguous timestamp representation. JSON has no native datetime type. The SDK must choose a serialization format that is:
- Human-readable
- Unambiguous across time zones
- Deterministic (same instant always produces same string)
- Supported by standard JSON tooling

## Decision
- Timestamps serialize as RFC 3339 UTC strings ending in `Z`
- Format: `YYYY-MM-DDTHH:MM:SS.mmmZ` (millisecond precision)
- Internally stored as i64 Unix milliseconds for efficient comparison
- No timezone offsets allowed — only `Z` suffix accepted on parse
- The `ProtocolTimestamp` type provides `Display` (RFC 3339), `Debug`, and manual `Serialize`/`Deserialize`
- Date arithmetic uses Howard Hinnant's `civil_from_days` algorithm for correct year/month/day decomposition

## Consequences
- UTC-only simplifies all timestamp comparisons (no offset arithmetic)
- Millisecond precision is sufficient for game event timing
- Internal i64 representation enables O(1) comparison and arithmetic
- The Hinnant algorithm handles negative eras correctly (pre-1970 dates)
- JSON tooling (parsers, log viewers) can display timestamps readably
