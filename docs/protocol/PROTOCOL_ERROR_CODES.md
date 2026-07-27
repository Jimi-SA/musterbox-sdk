# Protocol Error Codes

## Prefix Convention

All protocol error codes use the prefix `MBX-PROTOCOL-` followed by a 3-digit number.

## Error Code Table

| Code | Variant | Description | Severity | Retry |
|------|---------|-------------|----------|-------|
| MBX-PROTOCOL-001 | UnsupportedProtocolVersion | unsupported protocol version | critical | do-not-retry |
| MBX-PROTOCOL-002 | InvalidMessageCategory | invalid message category | error | do-not-retry |
| MBX-PROTOCOL-003 | MissingRequiredMetadata | missing required metadata | error | do-not-retry |
| MBX-PROTOCOL-004 | InvalidIdentifier | invalid identifier | error | do-not-retry |
| MBX-PROTOCOL-005 | InvalidTimestamp | invalid timestamp | error | do-not-retry |
| MBX-PROTOCOL-006 | InvalidSequenceNumber | invalid sequence number | error | do-not-retry |
| MBX-PROTOCOL-007 | InvalidCorrelationChain | invalid correlation chain | error | do-not-retry |
| MBX-PROTOCOL-008 | PayloadTooLarge | payload too large | error | do-not-retry |
| MBX-PROTOCOL-009 | PayloadNestingTooDeep | payload nesting too deep | error | do-not-retry |
| MBX-PROTOCOL-010 | UnsupportedMessageKind | unsupported message kind | error | do-not-retry |
| MBX-PROTOCOL-011 | DuplicateMessageIdentifier | duplicate message identifier | warning | do-not-retry |
| MBX-PROTOCOL-012 | InvalidBatch | invalid batch | error | do-not-retry |
| MBX-PROTOCOL-013 | ExpiredCommand | expired command | warning | do-not-retry |
| MBX-PROTOCOL-014 | InvalidIdempotencyKey | invalid idempotency key | error | do-not-retry |
| MBX-PROTOCOL-015 | InvalidExtensionNamespace | invalid extension namespace | error | do-not-retry |
| MBX-PROTOCOL-016 | ForbiddenReservedNamespace | forbidden reserved namespace | error | do-not-retry |
| MBX-PROTOCOL-017 | NonFiniteNumericValue | non-finite numeric value | error | do-not-retry |
| MBX-PROTOCOL-018 | InvalidAcknowledgement | invalid acknowledgement | error | retry-with-new-session |
| MBX-PROTOCOL-019 | IncompatibleCapabilities | incompatible capabilities | critical | retry-after-reconfiguration |
| MBX-PROTOCOL-020 | MalformedSerializedMessage | malformed serialized message | error | do-not-retry |
| MBX-PROTOCOL-021 | UnknownRequiredField | unknown required field | error | do-not-retry |
| MBX-PROTOCOL-022 | InvalidResponseOutcome | invalid response outcome | error | do-not-retry |
| MBX-PROTOCOL-023 | InconsistentEnvelopeMetadata | inconsistent envelope metadata | warning | do-not-retry |
| MBX-PROTOCOL-024 | UnsafeProtocolDetail | unsafe protocol detail | error | do-not-retry |
| MBX-PROTOCOL-025 | CanonicalizationFailure | canonicalization failure | error | do-not-retry |

## Stability

Once published, error codes are permanent. New codes may be added at the end of the sequence. Deprecated codes retain their numeric assignment.
