# Dependency Policy

## Overview

This policy governs third-party dependencies in the MusterBox SDK. It applies to all Rust crates in the workspace (`crates/*`), the CLI, and build tooling. The policy is enforced mechanically by `cargo-deny` using `deny.toml` at the repository root, and by `scripts/check-licenses.sh` in CI.

## Allowed Licenses

Dependencies must be licensed under one of the following SPDX identifiers:

- `MIT`
- `Apache-2.0`
- `Unicode-3.0`
- `Unicode-DFS-2016`
- `Zlib`
- `ISC`
- `BSD-2-Clause`
- `BSD-3-Clause`
- `CC0-1.0`
- `BlueOak-1.0.0`
- `CDLA-Permissive-2.0` (used by `webpki-roots` for the Mozilla CA bundle)

These licenses are permissive, allow redistribution in closed-source SDK consumers, and place no copyleft obligations on MusterBox or its licensees.

## Denied Licenses

The following licenses are explicitly denied:

- `AGPL-3.0`
- `GPL-2.0`
- `GPL-3.0`
- `LGPL-3.0`

Copyleft licenses are denied by default in `cargo-deny` 0.20+: any license that is not explicitly on the allow list is rejected, so unapproved and unlicensed dependencies fail the check. Dependencies from unknown registries or git sources are also rejected:

```toml
[sources]
unknown-registry = "deny"
unknown-git = "deny"
allow-registry = ["https://github.com/rust-lang/crates.io-index"]
allow-git = []
```

## Advisory Handling

The advisory policy in `deny.toml` determines how known vulnerabilities and maintenance issues are treated:

| Advisory type | Setting | Action |
|---|---|---|
| `vulnerability` | removed (default) | `deny` — always blocks the build |
| `unsound` | `all` | `deny` — any unsound crate fails |
| `unmaintained` | `all` | `deny` — any unmaintained crate fails |
| `yanked` | `warn` | `warn` — reported, non-blocking |

Vulnerabilities and unmaintained packages are denied so that a known CVE or abandoned dependency can never be shipped. Yanked packages are flagged for review but do not block CI, giving maintainers time to migrate.

The advisory set is checked with `cargo audit` in the Security workflow, complementing `cargo-deny`.

## Enforcement

`deny.toml` at the repository root is the single source of truth:

```toml
[licenses]
allow = [ "MIT", "Apache-2.0", "Unicode-3.0", "Unicode-DFS-2016", "Zlib", "ISC", "BSD-2-Clause", "BSD-3-Clause", "CC0-1.0", "BlueOak-1.0.0", "CDLA-Permissive-2.0" ]

[bans]
multiple-versions = "warn"
wildcards = "deny"
```

Enforcement happens in two places:

1. **Local** — `cargo deny check` (licenses, advisories, bans, sources).
2. **CI** — the `audit` job in `.github/workflows/security.yml` runs `cargo deny check` and `cargo audit` on every push and pull request to `main`.

`scripts/check-licenses.sh` provides a fallback when `cargo-deny` is unavailable: it parses `Cargo.lock`, counts allowed/disallowed/unknown dependencies, and fails on any disallowed or unknown license.

## Adding a New Dependency

Before adding a dependency, complete this checklist:

1. **License** — confirm the crate is licensed under an allowed SPDX identifier. If not, do not add it.
2. **Source** — the crate must resolve from `https://github.com/rust-lang/crates.io-index`. No git dependencies unless approved via `allow-git`.
3. **Version pinning** — add it to `Cargo.toml` with a conservative version requirement; never use a `*` (wildcard) dependency (`wildcards = "deny"`).
4. **Advisories** — check the advisory database (`cargo audit`) and crates.io for known vulnerabilities or unmaintained status.
5. **Verification** — run locally:

   ```bash
   cargo add <crate>@<version>
   cargo deny check
   cargo audit
   bash scripts/check-licenses.sh
   ```

6. **`Cargo.lock`** — commit the updated `Cargo.lock` so builds are reproducible and CI has a stable dependency graph to scan.
7. **SBOM** — regenerate the SBOM so the dependency inventory stays current:

   ```bash
   bash scripts/generate-sbom.sh
   ```

8. **Multiple versions** — if `cargo deny check` reports `multiple-versions`, prefer a version aligned with existing dependencies or add an approved exception.

## See Also

- [`SECRET_DETECTION.md`](./SECRET_DETECTION.md)
- [`SBOM.md`](./SBOM.md)
- [`../integration/DOCTOR_COMMAND.md`](../integration/DOCTOR_COMMAND.md)
- Repository root `SECURITY.md` and `deny.toml`
