# ADR-007 — No Secrets in Distributed Clients

## Status

Accepted

## Context

Client applications run on user-controlled devices. Binaries can be reverse-engineered. Memory can be inspected. Storage can be accessed. Any permanent secret embedded in a client binary will eventually be extracted.

## Decision

The SDK must never embed:

- Backend administrative credentials
- Permanent API keys
- Database connection strings
- Payment provider secrets
- Solana private keys
- Keycloak administrative secrets

Authentication must eventually use short-lived, backend-issued credentials. The SDK must assume that everything it receives on a device can be read by an attacker.

## Consequences

- Backend authorization must not rely on SDK secrecy
- Short-lived tokens are mandatory for authentication
- Token refresh must go through the backend
- The SDK is designed for an adversarial environment
