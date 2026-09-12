# Protocol Independence Rules

## Purpose

These rules prevent the SDK from becoming coupled to backend implementation details.

## Prohibited Practices

1. **No importing backend-generated TypeScript types.** The SDK defines its own types.

2. **No translating Prisma models directly into Rust structs.** Prisma models are internal backend schema; the SDK protocol is independently designed.

3. **No using database table names as public SDK concepts.** Table names are implementation details.

4. **No treating internal backend enums as permanent public contracts.** Backend enums may change without notice during hardening.

5. **No depending on backend folder structure.** Folder organization is an internal concern.

6. **No depending on backend controller names.** Controller naming is an implementation choice.

7. **No depending on backend implementation errors.** Bugs are not specifications.

8. **No interpreting temporary backend behaviour as product specification.** Workarounds are not features.

## Required Practices

1. **Protocol models are independently designed and reviewed.** Each change goes through a formal process.

2. **Integration contracts are explicit and versioned.** The SDK and backend agree on wire formats through documented contracts.

3. **Placeholders are used until contracts are established.** The SDK uses trait abstractions and placeholder types rather than assumptions.

4. **Compatibility is tested through integration tests.** Contract compliance is verified, not assumed.

## Current Status

The SDK has an explicit, independently designed integration contract:

- The protocol is defined in the `musterbox-protocol` crate with a real
  registry of message kinds, versioned as `1.0`
  (`CURRENT_PROTOCOL_VERSION`), an envelope size limit, and a schema
  (`musterbox protocol schema`).
- Wire format and message contracts are documented under `docs/protocol/`.
- The SDK defines its own types; no backend DTOs, Prisma models, database
  table names, controller names, or backend folder structure are mirrored.
- Compatibility is verified through the contract suite
  (`musterbox testkit run-contracts`) and the certification gate
  (`musterbox certify`), not assumed.
- No endpoint paths or auth payloads are hard-coded against backend
  internals; the SDK talks to the backend through its own negotiated,
  versioned protocol.

## Future Process

When the backend contract evolves:

1. Protocol changes are drafted, reviewed, and versioned in
   `musterbox-protocol` (`docs/protocol/PROTOCOL_VERSIONING.md`).
2. The SDK maintains independent versioning; compatibility is negotiated
   and tested (see `docs/compatibility/`).
3. SDK types are updated only where the versioned contract requires it.
4. The contract suite and certification gate validate compliance.
