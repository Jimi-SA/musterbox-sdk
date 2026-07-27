# ADR-017: JSON Canonicalization Scheme (JCS)

## Status
Accepted

## Context
Protocol messages need deterministic fingerprinting. Two implementations of the same message must produce the same fingerprint. JSON serialization is non-deterministic by default:
- Object key ordering may vary between serializers
- Number formatting may differ (1.0 vs 1)
- Whitespace is insignificant

## Decision
- The `canonical` module implements JCS-style canonicalization
- `CanonicalMessage` provides a structured canonical form with fields: version, category, kind, id, timestamp, payload, metadata
- `canonicalize_json()` re-parses JSON to a `serde_json::Value` then re-serializes, normalizing representation
- `jcs::canonicalize()` performs the same normalization for arbitrary values
- `ContentFingerprint::from_json()` computes SHA-256 of the canonical form
- Maximum canonical payload size: 1 MB (compile-time constant)

## Consequences
- Deterministic fingerprinting enables tamper detection
- Re-parsing to `serde_json::Value` normalizes number formatting and key ordering
- SHA-256 provides collision resistance for practical purposes
- The 1 MB limit prevents DoS via extremely large payloads
- Canonical form is suitable for audit logging and signature verification
