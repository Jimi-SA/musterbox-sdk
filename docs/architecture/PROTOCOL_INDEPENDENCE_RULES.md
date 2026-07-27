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

Until an explicit integration contract exists:

- All protocol types are placeholders or minimal definitions
- No endpoint paths are defined
- No authentication payloads are invented
- No backend DTOs are mirrored
- Backend controller structure is not referenced

## Future Process

When backend integration begins:

1. An integration contract is drafted and reviewed
2. Protocol versions are bumped accordingly
3. SDK types are updated to match the contract
4. Integration tests validate compliance
5. Both SDK and backend maintain independent versioning
