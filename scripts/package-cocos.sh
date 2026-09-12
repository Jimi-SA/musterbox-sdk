#!/usr/bin/env bash
# package-cocos.sh — Assemble the @musterbox/cocos npm tarball for distribution.
#
# Produces dist/cocos/musterbox-cocos-<version>.tgz containing the compiled
# adapter (dist/ + .d.ts + source maps), the sync-copyable sources, the cc-shim,
# and the MusterBox web build template (the Layer-2 facade seam, ADR-090).
#
# The Cocos Creator project does NOT resolve npm at compile time — projects
# either sync-copy `assets/musterbox/` from `src/` (see
# adapters/cocos/scripts/sync-demo-lib.sh) or vendor the package's `dist/`
# output into `assets/`. Both paths ship in this tarball.
#
# Usage: package-cocos.sh <version>
#   <version>  Release version, e.g. 1.0.0 (must match adapters/cocos/package.json)

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(dirname "$SCRIPT_DIR")"

RED='\033[0;31m'
GREEN='\033[0;32m'
NC='\033[0m'

VERSION="${1:-0.0.0}"

ADAPTER_DIR="$REPO_ROOT/adapters/cocos"
OUTPUT_DIR="$REPO_ROOT/dist/cocos"
PKG_JSON="$ADAPTER_DIR/package.json"

echo "=== Packaging @musterbox/cocos v$VERSION ==="
echo

# 1. Version must match package.json.
PKG_NAME="$(node -p "require('$PKG_JSON').name")"
PKG_VER="$(node -p "require('$PKG_JSON').version")"
if [ "$PKG_VER" != "$VERSION" ]; then
    echo -e "  ${RED}MISMATCH${NC}: $PKG_NAME version $PKG_VER != requested $VERSION"
    exit 1
fi

# 2. The adapter must be green before packaging: build + full test suite
#    (unit + real-browser integration gate).
echo "--- Running @musterbox/cocos test suite ---"
bash "$ADAPTER_DIR/scripts/run-tests.sh"

# 3. Sync the canonical sources so the published tarball carries the exact
#    assets/musterbox/ content a project would copy.
echo "--- Syncing demo library copy ---"
bash "$ADAPTER_DIR/scripts/sync-demo-lib.sh"

# 4. Pack. npm pack honours the `files` allowlist in package.json.
mkdir -p "$OUTPUT_DIR"
echo "--- npm pack $PKG_NAME@$PKG_VER ---"
npm pack "$ADAPTER_DIR" --pack-destination "$OUTPUT_DIR"

# 5. Verify the tarball carries the full distribution surface.
TARBALL="$OUTPUT_DIR/musterbox-cocos-$VERSION.tgz"
FAILED=0
if [ ! -f "$TARBALL" ]; then
    echo -e "  ${RED}MISSING${NC}: $TARBALL"
    exit 1
fi

FILES="$(tar -tzf "$TARBALL" | grep -v '/$')"
for needle in \
    "package.json" \
    "dist/index.js" "dist/index.d.ts" \
    "dist/lifecycle.js" "dist/lifecycle.d.ts" \
    "dist/events.js" "dist/events.d.ts" \
    "src/index.ts" "src/MusterBox.ts" "src/events.ts" \
    "cc-shim.d.ts" \
    "demo/build-templates/web-desktop/index.html"; do
    if ! echo "$FILES" | grep -q "package/$needle$"; then
        echo -e "  ${RED}INVALID${NC}: tarball is missing $needle"
        FAILED=1
    fi
done
if echo "$FILES" | grep -Eq '/(\.git|node_modules|build-tests|dist/javascript)/'; then
    echo -e "  ${RED}INVALID${NC}: tarball contains unwanted content"
    FAILED=1
fi

if [ "$FAILED" -ne 0 ]; then
    echo
    echo -e "${RED}FAILED${NC}: @musterbox/cocos tarball verification failed."
    exit 1
fi

echo
echo -e "${GREEN}OK${NC}: @musterbox/cocos created in dist/cocos/:"
ls -la "$OUTPUT_DIR"
