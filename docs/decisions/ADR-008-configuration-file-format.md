# ADR-008: Configuration File Format

## Status

Accepted

## Context

The MusterBox SDK needs a configuration file format for declaring game identity, runtime settings, transport policy, event pipeline, and diagnostics. The format must be:
- Human-readable and editable
- Wide ecosystem support (editors, linters, CI)
- Supports comments for documentation
- Easy to validate programmatically
- No security footguns (no executable content)

## Decision

**TOML is the primary format.** JSON is supported as an alternative.

Rationale:
- TOML is the Rust ecosystem standard (Cargo.toml, rust-toolchain.toml)
- Native comment support (`#`) enables inline documentation
- Clear section structure maps naturally to our config schema
- JSON is available for programmatic generation and CI pipelines
- Format auto-detection by file extension (`.toml` → TOML, `.json` → JSON)

## Consequences

- All documentation examples use TOML
- JSON support is maintained but secondary
- No YAML support (security/ambiguity concerns)
- Format detection is deterministic by extension

## Alternatives Considered

- **YAML**: Rejected due to security concerns (arbitrary object deserialization), ambiguity (indentation sensitivity), and inconsistent ecosystem tooling
- **JSON5**: Insufficient ecosystem support, no standard spec
- **HCL**: Terraform-specific, unnecessary complexity
