#!/usr/bin/env bash
# package-docs.sh — Assemble the release documentation bundle.
#
# Packs the canonical documentation tree (docs/), the ADRs, and the release
# metadata files (README, CHANGELOG, LICENSE, SECURITY, CONTRIBUTING,
# CODE_OF_CONDUCT) into a versioned tar.gz under dist/docs/.
#
# Usage: package-docs.sh <version>

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(dirname "$SCRIPT_DIR")"

RED='\033[0;31m'
GREEN='\033[0;32m'
NC='\033[0m'

VERSION="${1:-0.0.0}"

OUTPUT_DIR="$REPO_ROOT/dist/docs"
STAGE="$(mktemp -d "${TMPDIR:-/tmp}/musterbox-docs.XXXXXX")"

cleanup() {
    rm -rf "$STAGE"
}
trap cleanup EXIT

echo "=== Packaging Documentation v$VERSION ==="
echo

mkdir -p "$OUTPUT_DIR" "$STAGE/musterbox-sdk-$VERSION"

DEST="$STAGE/musterbox-sdk-$VERSION"
cp -R "$REPO_ROOT/docs/." "$DEST/docs/"
cp "$REPO_ROOT/README.md" "$DEST/README.md"
cp "$REPO_ROOT/CHANGELOG.md" "$DEST/CHANGELOG.md"
cp "$REPO_ROOT/LICENSE" "$DEST/LICENSE"
cp "$REPO_ROOT/SECURITY.md" "$DEST/SECURITY.md"
cp "$REPO_ROOT/CONTRIBUTING.md" "$DEST/CONTRIBUTING.md"
cp "$REPO_ROOT/CODE_OF_CONDUCT.md" "$DEST/CODE_OF_CONDUCT.md"

OUTPUT_FILE="$OUTPUT_DIR/musterbox-docs-$VERSION.tar.gz"
# Normalize mtimes and use gzip -n so the tar.gz is byte-reproducible
# (no gzip filename/mtime header). Same posture as package-bevy.sh.
find "$STAGE" -exec touch -h -t 202601010000 {} +
COPYFILE_DISABLE=1 tar --exclude='._*' --exclude='__MACOSX' --no-xattrs --no-acls -C "$STAGE" -cf - "musterbox-sdk-$VERSION" | gzip -n - > "$OUTPUT_FILE"

echo -e "${GREEN}OK${NC}: Documentation package created: $OUTPUT_FILE"
echo "Entries: $(tar -tzf "$OUTPUT_FILE" | wc -l | tr -d ' ') files"
