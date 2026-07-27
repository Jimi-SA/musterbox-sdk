# ADR-015: Identifier Validation Rules

## Status
Accepted

## Context
Protocol identifiers (MessageId, SessionId, GameId, etc.) are opaque strings. They must be safe for:
- JSON serialization without escaping issues
- File system storage without path traversal
- Log output without control character injection
- Network transmission without null-byte problems

## Decision
All 16 identifier types share validation rules via the `define_identifier!` macro:
- **Minimum length**: 1 character (non-empty)
- **Maximum length**: 128 characters
- **Allowed characters**: Any printable UTF-8 character
- **Forbidden characters**: Control characters (U+0000..U+001F, U+007F), backslash (`\`), null (`\0`)
- **Path separators rejected**: Backslash and null prevent path traversal
- **Case preserved**: Identifiers are case-sensitive and case-preserving
- **No format assumption**: Identifiers do NOT assume UUID, ULID, or any specific format

## Consequences
- Identifiers are safe to embed in URLs, file paths, and log messages
- The 128-character limit accommodates UUIDs,ULIDs, and custom formats
- Rejecting control characters prevents log injection and protocol parsing errors
- The macro generates identical validation for all 16 types, ensuring consistency
- Clients can use any identifier format (UUID, sequential, random) as long as it passes validation
