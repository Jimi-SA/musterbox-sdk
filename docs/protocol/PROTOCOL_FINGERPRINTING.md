# Protocol Fingerprinting and Canonicalization

## Content Fingerprint

A `ContentFingerprint` is a SHA-256 hash of canonicalized JSON content. It provides:
- Deterministic: same content always produces the same fingerprint
- Tamper-evident: any change produces a different fingerprint
- Compact: 64-character hex string

```rust
use musterbox_protocol::fingerprint::ContentFingerprint;

let fp = ContentFingerprint::from_bytes(b"hello world");
assert_eq!(fp.to_hex().len(), 64);

let fp2 = ContentFingerprint::from_hex(&fp.to_hex()).unwrap();
assert_eq!(fp, fp2);
```

## Envelope Fingerprint

An `EnvelopeFingerprint` combines a content fingerprint with a metadata hash, suitable for verifying both payload integrity and metadata consistency.

## Canonical JSON

The `canonical` module implements JCS-style JSON canonicalization:
- Re-parses JSON to normalize representation
- Deterministic key ordering
- Consistent number formatting

```rust
use musterbox_protocol::canonical::CanonicalMessage;
use serde_json::json;

let msg = CanonicalMessage::new(
    "1.0", "command", "sdk.initialize", "msg-1",
    1700000000000, json!({"version": "1.0"}),
);

let hash = msg.canonical_hash().unwrap();
assert_eq!(hash.len(), 64); // SHA-256 hex
```

## Maximum Sizes

| Item | Limit |
|------|-------|
| Max fingerprint input | 1 MB |
| Max canonical payload | 1 MB |
| Fingerprint output | 64 hex chars (SHA-256) |
