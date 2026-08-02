# ADR-067: Health Check System

## Status

Accepted

## Context

Operations teams need a way to determine whether the MusterBox SDK is functioning correctly at runtime. The SDK touches the filesystem, manages a session with the backend, and runs internal state machines — any of which can degrade. We need a consistent, queryable health reporting mechanism rather than ad-hoc status probing scattered across the codebase.

## Decision

We implement a pluggable health check system with three status levels and a `HealthChecker` trait for registration.

### Status Levels

1. **Healthy** — The component is fully operational.
2. **Degraded** — The component works but with reduced capability (e.g., disk nearly full, backend slow).
3. **Unhealthy** — The component is failing and requires attention.

### Design

```rust
pub trait HealthChecker {
    fn check(&self) -> HealthStatus;
}

pub struct HealthReport {
    overall: HealthStatus,
    checks: Vec<ComponentHealth>,
}
```

- Checks are registered by name with a `HealthChecker` implementation.
- The `HealthChecker` aggregator runs all registered checks and produces a single `HealthReport`.
- Built-in checks include:
  - **Filesystem check** — Verifies writable space and directory access for SDK state.
  - **SDK check** — Verifies the SDK session, event pipeline, and internal state machines.
- `HealthReport` serializes to JSON for bundling (see ADR-068) and on-demand querying.

## Consequences

### Positive

- **Extensible checks** — New components register a `HealthChecker` without modifying the aggregator.
- **Consistent reporting** — Every component reports through the same status levels and schema.
- **JSON serializable** — Reports integrate directly with diagnostics bundles and monitoring tooling.
- **Actionable** — Degraded/unhealthy states are distinguishable at a glance.

### Negative

- **Additional surface** — Every health check is code that must be maintained.
- **Check overhead** — Running checks has a cost if invoked frequently.

### Risks

- A single hung check can block the whole report. Mitigation: run checks with timeouts and isolate failures per component.
- `Degraded` semantics may be interpreted inconsistently. Mitigation: document precise criteria for each level per check.
