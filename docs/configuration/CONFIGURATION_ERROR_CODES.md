# Configuration Error Codes

All configuration error codes follow the pattern `MBX-CONFIG-NNN` and are **stable once published**. They will not change between versions.

## Error Code Reference

| Code | Name | Description | Severity |
|------|------|-------------|----------|
| `MBX-CONFIG-001` | `FileNotFound` | Configuration file not found | Error |
| `MBX-CONFIG-002` | `UnreadableFile` | Configuration file is not readable | Error |
| `MBX-CONFIG-003` | `InvalidToml` | Invalid TOML syntax | Error |
| `MBX-CONFIG-004` | `InvalidJson` | Invalid JSON syntax | Error |
| `MBX-CONFIG-005` | `UnsupportedSchemaVersion` | Unsupported schema version | Error |
| `MBX-CONFIG-006` | `MissingGameSection` | Missing `[game]` section | Error |
| `MBX-CONFIG-007` | `InvalidGameIdentifier` | Invalid game identifier | Error |
| `MBX-CONFIG-008` | `InvalidEnvironment` | Invalid environment value | Error |
| `MBX-CONFIG-009` | `InvalidTimeout` | Invalid timeout value | Error |
| `MBX-CONFIG-010` | `InvalidQueueCapacity` | Invalid queue capacity | Error |
| `MBX-CONFIG-011` | `InvalidBatchSize` | Invalid batch size | Error |
| `MBX-CONFIG-012` | `InvalidRetryPolicy` | Invalid retry policy | Error |
| `MBX-CONFIG-013` | `InvalidEventSize` | Invalid event size limit | Error |
| `MBX-CONFIG-014` | `UnknownField` | Unknown configuration field | Warning/Error |
| `MBX-CONFIG-015` | `ContradictorySettings` | Contradictory configuration settings | Error |
| `MBX-CONFIG-016` | `SuspiciousSecret` | Suspicious secret material detected | Warning |
| `MBX-CONFIG-017` | `DeprecatedField` | Deprecated configuration field | Warning |
| `MBX-CONFIG-018` | `UnsafeProductionConfig` | Unsafe production configuration | Warning |

## Severity Levels

- **Error**: Blocks configuration loading. Must be fixed.
- **Warning**: Configuration loads but may cause issues. Should be reviewed.
- **Info**: Informational messages. No action required.

## Using Error Codes in CI

```bash
# Validate and check for specific error codes
musterbox config validate 2>&1 | grep "MBX-CONFIG-007"
```

## Diagnostic Format

Each diagnostic includes:
```
[MBX-CONFIG-007] game.game_id — invalid game identifier (error)
  Suggestion: Provide a non-empty game identifier.
```
