# ADR-014: ProtocolValue Custom Serialization

## Status
Accepted

## Context
The `ProtocolValue` enum represents bounded protocol data. It has an `Object(Vec<(String, ProtocolValue)>)` variant that stores key-value pairs. The default `serde` derive would serialize `Object` as a JSON array of `[[key, value], ...]` tuples, not as a JSON object `{key: value, ...}`.

This is because `Vec<(K, V)>` serializes as an array of 2-element arrays in JSON.

## Decision
- `ProtocolValue` uses manual `Serialize` and `Deserialize` implementations
- `Object(Vec<(String, ProtocolValue)>)` serializes as a JSON object `{ "key": value, ... }`
- `Array`, `Null`, `Boolean`, `Integer`, `Unsigned`, `Decimal`, and `String` serialize as their natural JSON types
- During deserialization, `visit_u64` maps to `Integer(i64)` when the value fits in `i64`, preserving integer semantics
- Non-finite floats (NaN, Infinity) are rejected during validation, not during deserialization

## Consequences
- Protocol messages look like natural JSON in logs and fixtures
- Key ordering is preserved in serialization (insertion order)
- Deserialization accepts both signed and unsigned JSON integers
- The custom impl adds ~50 lines but eliminates user confusion about serialization format
- No derive macro can produce the desired Object-as-map behavior for `Vec<(String, V)>`
