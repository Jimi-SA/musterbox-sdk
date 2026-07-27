# ADR-004 — Stable Boundary Contracts

## Status

Accepted

## Context

The backend uses Prisma models, NestJS DTOs, and TypeScript types. These are internal implementation details that change during refactoring. If the SDK imported or mirrored these types, every backend change would break the SDK.

## Decision

The SDK protocol layer defines its own independently versioned models:

- Request and response envelopes are versioned
- Serialization contracts are explicitly designed
- Prisma models and NestJS DTOs are never imported
- Compatibility negotiation ensures client-server agreement

## Consequences

- Protocol evolution is deliberate and reviewed
- Breaking changes require version bumps
- SDK and backend can evolve independently
- Integration testing validates contract compliance
