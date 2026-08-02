# Diagnostic Bundles

## Overview

A diagnostic bundle is a point-in-time, self-contained JSON export of the SDK's operational state. It combines health checks, metrics, logs, environment details, and optional file contents into a single artifact that can be attached to a support ticket or inspected offline.

Bundles are generated locally by the `musterbox-diagnostics` crate and never leave the machine unless explicitly shared.

## When to Generate

Generate a bundle when:

- A customer or QA engineer reports an SDK failure and you need context.
- Health checks report `degraded` or `unhealthy` and you need a snapshot.
- A release must be validated against a specific environment.
- You want to capture baseline state before enabling a new feature or config.

Do **not** generate bundles continuously — they are expensive snapshots, not a stream. Use `musterbox diagnostics health --watch` for continuous monitoring instead.

## Bundle Schema

A `DiagnosticBundle` serializes to the following JSON structure:

```json
{
  "id": "gen-20260731120000",
  "created_at": "1785500000.000",
  "sdk_version": "0.1.0",
  "system_info": {
    "os": "macos",
    "os_version": "unix",
    "kernel": "",
    "architecture": "aarch64",
    "hostname": "build-machine",
    "cpus": 8,
    "memory_total_mb": 0,
    "memory_used_mb": 0,
    "rust_version": "",
    "cargo_version": ""
  },
  "health": {
    "overall": "healthy",
    "checks": [
      {
        "name": "filesystem",
        "status": "healthy",
        "message": null,
        "checked_at": "2026-07-31T12:00:00.000Z",
        "duration_ms": 1
      }
    ],
    "timestamp": "1785500000.000"
  },
  "metrics": {
    "counters": { "events.forwarded": 42 },
    "gauges": { "pipeline.depth": 3.0 },
    "histograms": {
      "transport.handshake_ms": { "count": 10, "min": 1.0, "max": 90.0, "mean": 40.0, "p50": 38.0, "p95": 85.0, "p99": 90.0 }
    },
    "timestamp": "1785500000.000"
  },
  "logs": [
    {
      "timestamp": "1785500000.000",
      "level": "info",
      "target": "musterbox-cli",
      "message": "Diagnostic bundle generated via CLI",
      "fields": {},
      "thread_id": null,
      "file": null,
      "line": null
    }
  ],
  "environment": {
    "PATH": "/usr/bin:/bin",
    "API_TOKEN": "***REDACTED***"
  },
  "files": {
    "musterbox.toml": "[contents]"
  }
}
```

### Field Reference

| Field | Type | Description |
|---|---|---|
| `id` | string | Bundle identifier (CLI uses `gen-<timestamp>`) |
| `created_at` | string | Unix epoch seconds with millisecond precision |
| `sdk_version` | string | SDK crate version that produced the bundle |
| `system_info` | object | OS family, architecture, hostname, CPU count |
| `health` | object (optional) | `HealthReport` when health data is included |
| `metrics` | object (optional) | `MetricSnapshot` when metrics are included |
| `logs` | array | Log records from the `LogSink` |
| `environment` | object | Process environment variables |
| `files` | object | Embedded file contents, keyed by path |

The `DiagnosticBundle` builder API (`with_health`, `with_metrics`, `with_logs`, `with_file`) constructs the bundle, and `save(output_dir)` writes `diagnostic-bundle-<id>.json`.

## Redaction Guarantees

- Environment variables whose names contain `token`, `secret`, `password`, `key`, `credential`, or `auth` are replaced with `***REDACTED***`.
- Sensitive log fields are masked by the `RedactionEngine` before capture (see `docs/security/REDACTION_POLICY.md`).
- Embedded files are captured verbatim — only include files you are authorized to share.
- No data is uploaded; distribution is the operator's responsibility.

## CLI Usage

```bash
# Minimal bundle (health + environment + system info)
musterbox diagnostics generate

# Bundle with logs, metrics, and config capture
musterbox diagnostics generate \
  --output target/diagnostics \
  --include-logs \
  --include-metrics \
  --include-files musterbox.toml

# List the result
ls target/diagnostics/
```

Options:

- `-o, --output <DIR>` — output directory (default: `target/diagnostics`)
- `--include-logs` — include log records
- `--include-metrics` — include a metrics snapshot
- `--include-files <PATH>` — embed a file (repeatable)

## Lifecycle and Retention

1. **Generation** — bundles are created on demand via the CLI or `DiagnosticBundle::new`.
2. **Storage** — each bundle is a single JSON file under the output directory, named `diagnostic-bundle-<id>.json`.
3. **Transfer** — attach the bundle to a support ticket or share via a secure channel when requested.
4. **Retention** — delete bundles after the related issue is resolved. Bundles may embed environment details and file contents, so treat them as sensitive:
   - Local dev: delete on cleanup or rotate with the `target/` directory.
   - Support workflows: retain until the ticket closes, then purge.
   - Never commit bundles to source control or public artifact stores.

## See Also

- [`OBSERVABILITY_GUIDE.md`](./OBSERVABILITY_GUIDE.md)
- [`DOCTOR_COMMAND.md`](./DOCTOR_COMMAND.md)
- [`../security/REDACTION_POLICY.md`](../security/REDACTION_POLICY.md)
