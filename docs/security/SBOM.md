# SBOM

## Overview

A Software Bill of Materials (SBOM) is a machine-readable inventory of every component that makes up a software release — packages, versions, and licenses. The MusterBox SDK generates an SPDX 2.3 SBOM from its locked dependency graph so that consumers can track vulnerabilities, audit licenses, and comply with supply-chain regulations.

## What an SBOM Is

An SBOM answers the question "what is in this software?" It lists:

- Every package and its exact version
- The license of each package (declared/concluded)
- Download locations and provenance
- Relationships between packages (e.g., `DEPENDS_ON`)

SBOMs enable automated vulnerability scanning (correlating CVEs to components), license compliance review, and reproducible supply-chain analysis.

## SPDX 2.3 Format

The SDK emits SBOMs in the **SPDX 2.3** format as JSON. Key document fields:

| Field | Value |
|---|---|
| `spdxVersion` | `SPDX-2.3` |
| `dataLicense` | `CC0-1.0` |
| `name` | `musterbox-sdk-sbom` |
| `creationInfo.creators` | `Tool: musterbox-cli` or `Tool: musterbox-sdk-sbom-generator` |

Each package is identified by an `SPDXRef-Package-<n>` SPDX ID and includes `name`, `versionInfo`, `supplier`, `downloadLocation`, `licenseConcluded`, `licenseDeclared`, and `copyrightText`. Packages whose license could not be concluded are marked `NOASSERTION`.

## How `scripts/generate-sbom.sh` Works

The script generates the SBOM from `Cargo.lock` (and workspace metadata in `Cargo.toml`):

1. Fails fast if `Cargo.lock` is missing.
2. Uses `cargo-sbom` when installed (`cargo sbom --output ...`).
3. Otherwise parses `Cargo.lock` with Python: extracts every `[[package]]` entry (name, version, source), builds SPDX package entries, adds the root workspace package, and wires `DEPENDS_ON` relationships from the root to each dependency.
4. Writes the result to `target/musterbox-sdk-sbom.spdx.json` and prints a summary with the package count and file size.

```bash
bash scripts/generate-sbom.sh
```

## SBOM Contents

The generated document contains:

- **Root package** — the workspace (`musterbox-sdk`) and its version.
- **Dependencies** — every package in the lockfile with name and exact version.
- **Licenses** — concluded/declared license fields (via `cargo-sbom` when available; `NOASSERTION` in the manual fallback).
- **Relationships** — `DEPENDS_ON` edges from the root package to all dependencies.

Since it is generated from the lockfile, the SBOM is deterministic and matches the exact dependency graph that CI builds.

## Generating via CLI

The `musterbox security sbom` command wraps the script and provides a programmatic entry point:

```bash
# Generate to the default location
musterbox security sbom

# Specify an output path
musterbox security sbom --output target/sbom/musterbox-sdk-sbom.spdx.json

# Explicitly select the SPDX format
musterbox security sbom --format spdx
```

Options:

- `-o, --output <PATH>` — output path (default: `target/musterbox-sdk-sbom.spdx.json`)
- `-f, --format <FMT>` — output format; only `spdx` is currently supported

If the generation script is unavailable, the CLI falls back to an inline generator that parses `Cargo.lock` and emits the same SPDX 2.3 structure.

## CI Integration

The Security workflow generates and uploads the SBOM on every push and pull request to `main`:

```yaml
sbom:
  name: SBOM Generation
  runs-on: ubuntu-latest
  steps:
    - uses: actions/checkout@v4
    - uses: dtolnay/rust-toolchain@stable
    - name: Generate SBOM
      run: bash scripts/generate-sbom.sh
    - name: Upload SBOM
      uses: actions/upload-artifact@v4
      with:
        name: sbom
        path: target/musterbox-sdk-sbom.spdx.json
```

The Release workflow (`release.yml`) regenerates the SBOM for each `v*` tag and attaches it to the GitHub release alongside checksums and signatures.

## SBOM Consumers

The SBOM is intended for:

- **Security tooling** — vulnerability scanners match package versions against CVE databases.
- **License compliance** — legal reviews compare declared licenses against the policy in [`DEPENDENCY_POLICY.md`](./DEPENDENCY_POLICY.md).
- **Customers and auditors** — organizations that must document their supply chain.
- **Reproducible builds** — the locked version graph is captured exactly as built.

Keep the SBOM in sync with the lockfile: regenerate it whenever dependencies change (see the checklist in `DEPENDENCY_POLICY.md`).

## See Also

- [`DEPENDENCY_POLICY.md`](./DEPENDENCY_POLICY.md)
- [`RELEASE_SIGNING.md`](./RELEASE_SIGNING.md)
- [`SECRET_DETECTION.md`](./SECRET_DETECTION.md)
- `.github/workflows/security.yml` and `.github/workflows/release.yml`
