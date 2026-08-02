# SBOM Generation & Validation

The SDK produces a **SPDX 2.3** Software Bill of Materials describing every
dependency in `Cargo.lock`, so consumers and auditors can verify the exact
composition of a release.

## Generate

```bash
./scripts/generate-sbom.sh
```

- Uses `cargo-sbom` when installed.
- Otherwise falls back to a built-in generator that parses `Cargo.lock` and
  writes a SPDX 2.3 JSON document.
- Output: `target/musterbox-sdk-sbom.spdx.json`.

## Validate

```bash
./scripts/validate-sbom.sh [path-to-sbom]
```

The validator checks:

- the file is valid JSON
- `spdxVersion` is `SPDX-2.3`
- required top-level fields are present (`dataLicense`, `SPDXID`, `name`,
  `documentNamespace`, `creationInfo`, `packages`, `relationships`)
- `documentNamespace` is an absolute URL
- `creationInfo.created` and `creators` exist
- packages list is non-empty, with unique `SPDXID`s and all required package
  fields
- every relationship element resolves to a known `SPDXID`
- a root package (`musterbox-sdk`) is present

Passing output:

```
OK: valid SPDX-2.3 document with 315 packages and 314 relationships
PASSED: SBOM validation succeeded
```

## Release integration

In `.github/workflows/release.yml`, the `package-and-publish` job:

1. runs `./scripts/generate-sbom.sh`
2. copies the SBOM to `dist/sbom.spdx.json`
3. **validates** it with `./scripts/validate-sbom.sh`
4. (GPG-signed when keys are configured) attaches it to the GitHub Release

`security.yml` runs the same generate + validate pair on every push/PR and
uploads the artifact for audit.
