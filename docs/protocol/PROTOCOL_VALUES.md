# Protocol Values

## Overview

`ProtocolValue` is a bounded, validated alternative to raw `serde_json::Value`. It enforces size, depth, and content constraints to prevent abuse.

## Variants

| Variant | JSON Type | Notes |
|---------|-----------|-------|
| Null | null | |
| Boolean | boolean | |
| Integer | number (signed) | i64 range |
| Unsigned | number (unsigned) | u64, only when > i64::MAX |
| Decimal | number (float) | Must be finite (no NaN/Infinity) |
| String | string | Max 8,192 characters |
| Array | array | Max 1,024 entries |
| Object | object | Max 128 properties, max 8,192-char keys |

## Constraints

| Constraint | Limit |
|-----------|-------|
| Max nesting depth | 10 |
| Max string length | 8,192 characters |
| Max array entries | 1,024 |
| Max object properties | 128 |
| Max serialized payload | 65,536 bytes |

## Serialization

- `Object(Vec<(String, ProtocolValue)>)` serializes as a JSON object `{ "key": value }`
- Uses custom `Serialize`/`Deserialize` implementations (not derived)
- `visit_u64` maps to `Integer` when value fits in i64

## Validation

```rust
use musterbox_protocol::value::ProtocolValue;

let v = ProtocolValue::Object(vec![
    ("key".into(), ProtocolValue::String("value".into())),
]);
assert!(v.validate().is_ok());
assert_eq!(v.depth(), 1);
```
