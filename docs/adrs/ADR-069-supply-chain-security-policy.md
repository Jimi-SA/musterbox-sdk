# ADR-069: Supply Chain Security Policy

## Status

Accepted

## Context

The MusterBox SDK depends on third-party crates. Every dependency is a potential attack surface: a compromised dependency can inject malicious code, a license violation can create legal exposure, and a known vulnerable version can be exploited in production. With no enforced policy, dependencies can be added or updated without review, and releases cannot be verified as authentic.

## Decision

We enforce a dependency and supply-chain hardening policy across the SDK.

### Policy Elements

1. **cargo-deny** — CI blocks any dependency that violates the policy:
   - Strict license allowlist (only approved permissive and compatible licenses)
   - Bans on conflicting or unapproved licenses
   - Duplicate-version and advisories enforcement

2. **cargo-audit** — CI runs vulnerability scanning against the RustSec advisory database on every build.

3. **SBOM generation** — Releases produce a Software Bill of Materials (CycloneDX) listing every dependency and its version.

4. **Release signing** — Published artifacts are signed so consumers can verify authenticity and integrity.

5. **Secret detection** — CI scans the repository for accidentally committed tokens, keys, and credentials.

All checks run in CI as mandatory gates: they must pass before a merge or release is allowed.

## Consequences

### Positive

- **Unapproved licenses blocked** — No legal exposure from incompatible or unapproved licenses.
- **Vulnerabilities caught early** — Known CVEs are surfaced at build time, not in production.
- **Verifiable artifacts** — Signed releases and SBOMs let consumers trust what they ship.
- **Reproducible builds** — Version pinning and SBOMs make dependency sets auditable.

### Negative

- **Friction for contributors** — Adding a dependency requires policy review and approval.
- **Maintenance burden** — Cargo.lock, allowlist updates, and SBOM generation add release overhead.

### Risks

- A strict allowlist may block legitimate licenses, delaying development. Mitigation: a documented review process for allowlist exceptions.
- Secret detection may miss novel patterns. Mitigation: pair it with mandatory secret-rotation procedures and pre-commit hooks.
- CI scanning does not protect against freshly published supply-chain attacks. Mitigation: pin dependencies, review lockfile changes, and monitor the RustSec feed.
