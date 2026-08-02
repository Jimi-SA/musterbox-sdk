#!/usr/bin/env bash
# generate-compatibility-matrix.sh — Standalone compatibility matrix generation.
#
# Prints the declared compatibility matrix as JSON at the repository root
# without executing the certification suite. Completes in well under ten
# seconds and is safe to run in CI or during documentation builds.
#
# Exit code: 0 on success, 2 on tooling error.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(dirname "$SCRIPT_DIR")"
cd "$REPO_ROOT"

if ! command -v cargo >/dev/null 2>&1; then
    echo "generate-compatibility-matrix.sh: cargo not found on PATH" >&2
    exit 2
fi

echo "generate-compatibility-matrix.sh: generating compatibility matrix..."
if ! cargo run -q -p musterbox-certification --example compatibility_matrix > compatibility-matrix.json; then
    echo "generate-compatibility-matrix.sh: matrix generation failed" >&2
    exit 2
fi

echo "generate-compatibility-matrix.sh: wrote compatibility-matrix.json"
