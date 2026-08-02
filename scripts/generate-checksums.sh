#!/usr/bin/env bash
# generate-checksums.sh — Generate SHA-256 checksums for every file in dist/.
#
# Output: dist/SHA256SUMS in the standard `<hash>  <path>` format understood by
# `shasum -a 256 -c`. Paths are relative to dist/, so verification runs from
# inside dist/.
#
# Usage: generate-checksums.sh

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(dirname "$SCRIPT_DIR")"

OUTPUT_DIR="$REPO_ROOT/dist"
mkdir -p "$OUTPUT_DIR"

cd "$OUTPUT_DIR"
rm -f SHA256SUMS

FILES="$(find . -type f -not -name SHA256SUMS | sort)"
if [ -n "$FILES" ]; then
    echo "$FILES" | xargs shasum -a 256 > SHA256SUMS
fi

echo "=== SHA-256 Checksums (dist/SHA256SUMS) ==="
cat SHA256SUMS
echo
echo "OK: checksums generated for $(wc -l < SHA256SUMS | tr -d ' ') file(s)"
