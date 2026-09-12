#!/usr/bin/env bash
# run-certification.sh — Execute the full production certification suite.
#
# Runs the certification CLI against the workspace, regenerates the
# compatibility matrix, and writes the Markdown certification report.
#
# Exit code:
#   0 — verdict is PRODUCTION READY (all 54 tests passed)
#   1 — verdict is NOT READY (any test failed or errored)
#   2 — tooling error (build failure, missing binary, etc.)

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(dirname "$SCRIPT_DIR")"
cd "$REPO_ROOT"

GREEN='\033[0;32m'
RED='\033[0;31m'
NC='\033[0m'

if ! command -v cargo >/dev/null 2>&1; then
    echo "run-certification.sh: cargo not found on PATH" >&2
    exit 2
fi

echo "run-certification.sh: building certification tooling..."
cargo build -q -p musterbox-cli -p musterbox-certification

echo "run-certification.sh: executing full certification suite..."
if ! ./target/debug/musterbox certify --suite all --matrix; then
    echo -e "${RED}run-certification.sh: certification FAILED — NOT PRODUCTION READY${NC}"
    exit 1
fi

echo -e "${GREEN}run-certification.sh: certification PASSED — PRODUCTION READY${NC}"
echo "run-certification.sh: report     -> reports/certification/CERTIFICATION_REPORT.md"
echo "run-certification.sh: matrix     -> compatibility-matrix.json"
