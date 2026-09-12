#!/usr/bin/env bash
# run-web-certification.sh — Certification gate for the JS/TS SDK + web adapters.
#
# Executes every machine-verifiable gate for the certified web surface
# (ADR-086), all without invoking cargo (the native certification suite is
# covered by run-certification.sh):
#
#   1. wasm artifact surface        scripts/check-wasm-artifacts.sh
#   2. sdk-js unit suite            npm test -w @musterbox/sdk-js
#   3. tarball packaging            scripts/package-js.sh 1.0.0
#   4. browser smoke (6 targets)    node scripts/browser-smoke.mjs --all
#   5. npm install + Node lifecycle scripts/verify-node-tarball.mjs
#   6. SBOM + checksum integrity    validate-sbom.sh, shasum -c
#   7. secret scan                  scripts/check-secrets.sh
#
# Exit code:
#   0 — all web certification gates passed
#   1 — a gate failed

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(dirname "$SCRIPT_DIR")"
cd "$REPO_ROOT"

RED='\033[0;31m'
GREEN='\033[0;32m'
NC='\033[0m'

step() { echo -e "\n${GREEN}==>${NC} $1"; }

echo "=== MusterBox Web Certification Gate (ADR-086) ==="

step "[1/7] wasm artifact surface (13-function export contract)"
bash scripts/check-wasm-artifacts.sh

step "[2/7] @musterbox/sdk-js unit suite"
npm test -w @musterbox/sdk-js --silent

step "[3/7] package tarballs (dist/javascript/)"
bash scripts/package-js.sh 1.0.0 >/dev/null

step "[4/7] browser smoke suite (6 targets: browser, ts, react, vue, godot-html5, cocos-web)"
node scripts/browser-smoke.mjs --all

step "[5/7] npm tarball install + Node >= 20 lifecycle smoke"
node scripts/verify-node-tarball.mjs

step "[6/7] SBOM validity + dist checksum integrity"
bash scripts/validate-sbom.sh dist/manifests/sbom.spdx.json >/dev/null
if ! (cd dist && shasum -a 256 -c checksums/SHA256SUMS >/dev/null); then
    echo -e "${RED}FAIL${NC}: dist checksum verification failed"
    exit 1
fi

step "[7/7] secret scan"
bash scripts/check-secrets.sh

echo
echo -e "${GREEN}WEB CERTIFICATION: PASSED — all ADR-086 gates hold.${NC}"
