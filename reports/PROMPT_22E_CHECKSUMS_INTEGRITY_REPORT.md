# PROMPT 22E — Checksum Integrity Report

**Repo:** `/Users/mac/App_Projects/musterbox-sdk`
**Verdict:** **PASS** — `SHA256SUMS` covers every distributable, regenerates in
the correct order, and verifies cleanly.

## 1. File

`dist/checksums/SHA256SUMS` — **19 entries** (SHA-256, `shasum` format).

## 2. Coverage (19 = 13 native + unity + godot + cli + docs + sbom + manifest)

Every file in `dist/` except the checksum file itself is hashed. The
compatibility manifest is included as a *distributed* artifact (so consumers
can verify the manifest they downloaded), while the manifest's own
`artifact_hashes` map excludes itself and `SHA256SUMS` as self-referential.

## 3. Generation order (dependency-ordered, `xtask release` steps 6–7)

1. Package all four deliverables (Unity, Godot, CLI, docs) from final content.
2. Generate SBOM → copy to `dist/manifests/`.
3. Generate compatibility manifest (hashes of all finalized files incl. SBOM).
4. Generate `SHA256SUMS` **last**, hashing the finalized set.

This guarantees the checksums describe exactly what is shipped, and that the
manifest's hashes match what `shasum -c` independently confirms.

## 4. Verification

```
$ shasum -a 256 -c dist/checksums/SHA256SUMS
...19 lines all ": OK"...
OK-lines: 19      (0 FAILED)
Duplicate hashes: 0
```

- **19/19 OK** after the final regeneration.
- **0 duplicate hashes** → every artifact is content-distinct.
- `verify_artifacts` in `xtask release` runs `shasum -c` as a **hard gate**:
  the pipeline fails if any file mismatches.

## 5. Integrity properties

- The CLI archive, engine archives and native binaries are all covered, so a
  downloader can reproduce the exact release with one command.
- The manifest (`compatibility-manifest.json`) independently re-derives the
  same hashes (18 entries, 0 mismatches) — a belt-and-suspenders cross-check
  between the two trust anchors.
- Checksums are regenerated on every pipeline run (last step), so no stale
  hash survives a repackaging (as happened when the Unity tgz was re-created
  without AppleDouble metadata — `SHA256SUMS` and the manifest were
  regenerated and re-verified).
