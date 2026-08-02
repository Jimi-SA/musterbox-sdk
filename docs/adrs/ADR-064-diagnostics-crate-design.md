# ADR-064: Dedicated Diagnostics Crate Design

## Status

Accepted

## Context

The MusterBox SDK currently scatters observability functionality across multiple crates. Logging calls, health checks, metrics, and diagnostic helpers live in different modules with no shared foundation, making it difficult to:

- Enforce consistent behavior across the SDK
- Apply redaction uniformly before data leaves the process
- Expose a single, coherent API surface for diagnostics
- Maintain and extend observability without touching unrelated code

## Decision

We create a dedicated `musterbox-diagnostics` crate as the single home for all SDK observability.

### Architecture

```
musterbox-diagnostics/
├── logging/    — Structured log records and sinks
├── metrics/    — In-process metrics registry
├── health/     — Pluggable health check system
├── bundle/     — Diagnostic bundle generation
├── doctor/     — Diagnostic validation and checks
└── redaction/  — Sensitive data redaction engine
```

The crate exposes a single public entry point (`Diagnostics`) that owns and coordinates all six modules, so consumers interact with one dependency rather than six separate ones.

## Consequences

### Positive

- **Centralized observability** — All diagnostics live in one crate with one version and one API.
- **Single dependency point** — The rest of the SDK depends on `musterbox-diagnostics` instead of ad-hoc observability code.
- **Redaction built-in** — Every logging, bundling, and export path passes through the redaction layer by default.
- **Focused ownership** — Diagnostics can evolve independently of SDK feature crates.

### Negative

- **Migration effort** — Existing scattered diagnostics code must be moved and re-exported.
- **Indirect coupling** — Feature crates no longer own their diagnostics, so changes to the diagnostics crate affect all consumers.

### Risks

- The diagnostics crate may become a dumping ground for unrelated utilities. Mitigation: enforce module boundaries and review scope at code review time.
- A single crate creates a natural dependency bottleneck. Mitigation: keep the crate dependency-free and behind a feature flag where possible.
