# ADR-001 — Standalone Repository Isolation

## Status

Accepted

## Context

The MusterBox backend is undergoing production hardening. Creating the SDK inside or coupled to the backend repository would:

- Introduce unstable dependencies during SDK development
- Risk SDK changes destabilizing backend hardening
- Make independent versioning and CI impossible
- Create temptation to import backend types directly
- Mix release lifecycles and deployment concerns

## Decision

The SDK lives in a completely separate Git repository (`musterbox-sdk`) with:

- Independent `Cargo.toml` and `Cargo.lock`
- Independent CI configuration
- Independent versioning policy
- No path or Git dependencies on the backend
- No copied Prisma models or NestJS DTOs
- No backend environment files or secrets

An automated isolation checker enforces these boundaries.

## Consequences

- SDK can compile and test without the backend present
- Backend hardening proceeds independently
- Protocol contracts must be explicitly designed rather than inferred
- Integration requires deliberate effort, preventing accidental coupling
