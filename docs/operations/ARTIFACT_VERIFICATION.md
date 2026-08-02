# Artifact Verification

This document explains how game developers verify that a downloaded MusterBox
SDK artifact is intact and authentic.

## What is shipped

Every release publishes, inside the `dist/` bundle attached to the GitHub
Release:

- `musterbox-unity-<version>.tgz` — Unity UPM package
- `musterbox-godot-<version>.zip` — Godot addon
- `SHA256SUMS` — SHA-256 checksums for every file in `dist/`
- `sbom.spdx.json` — SPDX 2.3 software bill of materials
- `compatibility-manifest.json` — version/compatibility contract
- `*.asc` — armored GPG detached signatures (when signing is configured)

## 1. Verify integrity with SHA-256 checksums

Download the whole `dist/` bundle (or at least the artifact plus
`SHA256SUMS`), then verify from inside the same directory as `SHA256SUMS`:

```bash
cd dist
shasum -a 256 -c SHA256SUMS
```

Every line prints `OK`. A `FAILED` or `WARNING: no properly formatted
checksum lines found` output means the file was corrupted or does not match.

If you only downloaded a single artifact, verify it against the listed hash:

```bash
# macOS / BSD
shasum -a 256 musterbox-unity-1.0.0.tgz
# Linux
sha256sum musterbox-unity-1.0.0.tgz
```

Compare the output with the entry in `SHA256SUMS`.

## 2. Verify authenticity with GPG signatures

Checksums prove integrity (the file matches what was uploaded) but not
authenticity (that MusterBox uploaded it). For authenticity, use the GPG
detached signatures.

### Obtain the public key

The MusterBox release signing public key is published out-of-band (e.g. on the
MusterBox website and key server). Import it:

```bash
gpg --import musterbox-release.asc
```

### Verify a signature

For each artifact there is a matching `artifact.asc`:

```bash
gpg --verify musterbox-unity-1.0.0.tgz.asc musterbox-unity-1.0.0.tgz
gpg --verify SHA256SUMS.asc SHA256SUMS
gpg --verify sbom.spdx.json.asc sbom.spdx.json
gpg --verify compatibility-manifest.json.asc compatibility-manifest.json
```

A valid signature prints `Good signature from "MusterBox ..."`. Check the
fingerprint shown against the published fingerprint. A `BADSIG` or `NODATA`
result means the artifact or signature is not authentic — do not use it.

### Verify checksums first, then the checksum file's signature

The recommended order is:

1. Verify `SHA256SUMS` integrity against its `.asc` signature.
2. Verify every artifact with `shasum -a 256 -c SHA256SUMS`.
3. (Optional) Verify each artifact's own `.asc`.

This binds the per-file hashes to MusterBox's signing key.

## 3. Inspect the SBOM

`sbom.spdx.json` lists every dependency in the release. Inspect it for any
unexpected package before integration:

```bash
python3 -c "import json; d=json.load(open('sbom.spdx.json')); print(len(d['packages']), 'packages')"
```

Verify the SBOM hash matches `SHA256SUMS`, and verify its signature as above.

## 4. Check the compatibility manifest

`compatibility-manifest.json` records the exact SDK, protocol,
configuration-schema, and FFI ABI versions, plus the platforms and minimum
engine versions supported. Compare `sdk_version`, `protocol_version`,
`config_schema_version`, and `ffi_abi_version` with what your game or engine
adapter requires before upgrading.

## Troubleshooting

| Symptom | Likely cause | Action |
|---|---|---|
| `shasum -c` reports `FAILED` | Corrupted or truncated download | Re-download the artifact |
| `gpg` reports `BADSIG` | Tampered artifact or wrong key | Stop; obtain artifacts from the official release page |
| `gpg` reports `NO_PUBKEY` | Signing public key not imported | Import the out-of-band public key |
| No `.asc` files present | Signing secrets not configured for that release | Rely on checksums; treat authenticity as unverified |

## Policy reference

See ADR-069 (supply-chain security policy), ADR-073 (release artifact signing
and verification), and `docs/security/RELEASE_SIGNING.md`.
