#!/usr/bin/env bash
# generate-checksums.sh — Generate SHA-256 checksums for every file in dist/.
#
# Output: dist/checksums/SHA256SUMS in the standard `<hash>  <path>` format
# understood by `shasum -a 256 -c`. Paths are relative to dist/, so
# verification runs from dist/:
#
#     cd dist && shasum -a 256 -c checksums/SHA256SUMS
#
# Usage: generate-checksums.sh

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(dirname "$SCRIPT_DIR")"

OUTPUT_DIR="$REPO_ROOT/dist"
CHECKSUM_DIR="$OUTPUT_DIR/checksums"
mkdir -p "$OUTPUT_DIR" "$CHECKSUM_DIR"

cd "$OUTPUT_DIR"
rm -f checksums/SHA256SUMS

FILES="$(find . -type f -not -path './checksums/*' | sort)"
if [ -n "$FILES" ]; then
    echo "$FILES" | xargs shasum -a 256 > checksums/SHA256SUMS
fi

echo "=== SHA-256 Checksums (dist/checksums/SHA256SUMS) ==="
cat checksums/SHA256SUMS
echo
echo "OK: checksums generated for $(wc -l < checksums/SHA256SUMS | tr -d ' ') file(s)"
