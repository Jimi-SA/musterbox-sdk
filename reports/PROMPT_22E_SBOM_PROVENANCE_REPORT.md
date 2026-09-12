# PROMPT 22E — SBOM Provenance Report

**Repo:** `/Users/mac/App_Projects/musterbox-sdk`
**Verdict:** **PASS** — a valid SPDX-2.3 SBOM documents full dependency
provenance and survives structural validation.

## 1. File

`dist/manifests/sbom.spdx.json`

## 2. Key facts

| Attribute | Value |
|---|---|
| SPDX version | `2.3` |
| Document name | `musterbox-sdk-1.0.0-sbom` (fixed: now read from `[workspace.package]`) |
| Packages | **329** |
| Relationships | **328** |
| Generator | `scripts/generate-sbom.sh` (via `cargo about`/cargo metadata) |

## 3. Validation

```
$ bash scripts/validate-sbom.sh dist/manifests/sbom.spdx.json
OK: valid SPDX-2.3 document with 329 packages and 328 relationships
PASSED: SBOM validation succeeded
```

The validator checks structural correctness (mandatory fields, package/version
presence, relationship integrity, document ID consistency).

## 4. License compliance (`cargo deny check licenses`)

```
licenses ok
```

- The allowlist (`deny.toml`) now includes **`MPL-2.0`** (OSI-approved weak
  copyleft), required by **godot-rust 0.5.4**, a dependency of the Godot
  adapter. Remaining `cargo deny` warnings are benign "license not
  encountered" notices.
- `scripts/check-licenses.sh` passes; the SBOM therefore reflects a
  distributable, license-clean dependency set.

## 5. Why it matters for distribution integrity

- The SBOM ties every packaged binary to its exact upstream versions and
  licenses, so a downstream security review can map CVEs/licenses without
  re-deriving the graph.
- Because it is generated *before* the manifest and checksums, it is itself
  covered by `SHA256SUMS` (19 entries) and by the manifest's `artifact_hashes`
  (18 entries) — the provenance document is part of the verified release.
