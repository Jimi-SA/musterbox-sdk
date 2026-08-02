# Release Signing

## Overview

Every MusterBox SDK release artifact is checksummed and, when a signing key is available, cryptographically signed with GPG. This lets consumers verify that the binary they downloaded is exactly what MusterBox published and that it has not been tampered with in transit.

## Signing Policy

- **Checksums are mandatory** — every release artifact ships with SHA-256 and SHA-512 sums.
- **Signatures are required for public releases** — a detached ASCII-armored GPG signature (`.asc`) must accompany each artifact.
- **Signing never blocks checksums** — if GPG is unavailable, the script still generates checksums and reports signing as skipped.
- **One key, documented** — the public release signing key is published in the repository (see Verification below) and rotated on compromise.

## `scripts/sign-release.sh`

The script signs a single artifact and generates checksums next to it:

```bash
bash scripts/sign-release.sh path/to/musterbox-ffi.dylib
```

What it produces, in the artifact's directory:

| File | Contents |
|---|---|
| `<artifact>-SHA256SUMS` | SHA-256 digest of the artifact |
| `<artifact>-SHA512SUMS` | SHA-512 digest of the artifact |
| `<artifact>.asc` | Detached armored GPG signature (when GPG is available) |

Behavior:

1. Validates the artifact exists and reports its size.
2. Computes SHA-256 (mandatory) using `sha256sum`, `shasum -a 256`, or a Python fallback.
3. Computes SHA-512 when a tool is available (warns and skips otherwise).
4. Detach-signs the artifact with GPG:
   - Uses `MUSTERBOX_SIGNING_KEY` when set: `gpg --local-user "$MUSTERBOX_SIGNING_KEY" --detach-sign --armor`.
   - Otherwise signs with the default key.
5. Prints a summary with the signature file, checksum files, and GPG status.
6. Exits non-zero only when signing was explicitly attempted and failed.

## GPG Key Setup

```bash
# Generate a key (if you do not have one)
gpg --full-generate-key

# Export the public key for distribution
gpg --armor --export YOUR_KEY_ID > musterbox-release-pubkey.asc

# Set the signing key for non-interactive use
export MUSTERBOX_SIGNING_KEY=YOUR_KEY_ID
```

Recommendations:

- Use a dedicated release key, not a personal key.
- Protect the private key with a strong passphrase and store it in the CI secret store.
- Back up the key material; losing it makes future releases unverifiable.

## Checksum Generation

The script produces GNU-format checksum files:

```
9f2d...e3a1  musterbox-ffi.dylib
```

Supported tools, in order: `sha256sum`, `shasum -a 256`, Python `hashlib`. Verify sums with:

```bash
# With GNU coreutils
sha256sum -c musterbox-ffi.dylib-SHA256SUMS

# On macOS
shasum -a 256 -c musterbox-ffi.dylib-SHA256SUMS
```

## Verification Process

Consumers verify authenticity and integrity in three steps:

1. **Import the public key:**

   ```bash
   gpg --import musterbox-release-pubkey.asc
   ```

2. **Verify the signature:**

   ```bash
   gpg --verify musterbox-ffi.dylib.asc musterbox-ffi.dylib
   ```

   A `Good signature` from the release key authenticates the artifact.

3. **Verify the checksums:**

   ```bash
   sha256sum -c musterbox-ffi.dylib-SHA256SUMS
   sha512sum -c musterbox-ffi.dylib-SHA512SUMS
   ```

   Matching digests confirm the artifact is byte-for-byte identical to what was published.

## CI Release Workflow

The `release.yml` workflow runs on `v*` tags and integrates signing end to end:

1. **build** — builds `musterbox-ffi` for each target (`linux`, `macos` x86_64/aarch64, `windows`) and uploads artifacts.
2. **sign** — downloads artifacts, generates `musterbox-sdk-SHA256SUMS` and `musterbox-sdk-SHA512SUMS` across all artifacts, and signs each one when `MUSTERBOX_SIGNING_KEY` is set:

   ```yaml
   - name: Sign (if key available)
     if: env.MUSTERBOX_SIGNING_KEY != ''
     run: |
       for f in dist/*; do
         gpg --local-user "$MUSTERBOX_SIGNING_KEY" --detach-sign --armor "$f"
       done
   ```

3. **sbom** — generates the SPDX SBOM (see [`SBOM.md`](./SBOM.md)).
4. **gh-release** — creates the GitHub release and attaches all artifacts, checksums, signatures, and the SBOM.

The signing key is provided to CI as the `MUSTERBOX_SIGNING_KEY` repository secret; the workflow only signs when it is present.

## See Also

- [`SBOM.md`](./SBOM.md)
- [`DEPENDENCY_POLICY.md`](./DEPENDENCY_POLICY.md)
- Repository root `SECURITY.md` and `.github/workflows/release.yml`
