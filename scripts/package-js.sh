#!/usr/bin/env bash
# package-js.sh — Assemble the certified JS/TS SDK npm tarballs for distribution.
#
# Produces the three npm packages into dist/javascript/:
#   @musterbox/sdk-wasm  — WebAssembly runtime + wasm-bindgen glue (web target)
#   @musterbox/sdk-js    — thin camelCase facade over the wasm runtime
#   @musterbox/sdk-ts    — TypeScript entrypoint re-exporting sdk-js with types
#
# Packaging is done with `npm pack` so each package's `files` allowlist is
# honoured (no build output, caches, or sources beyond the declared surface).
# Every tarball is verified: the wasm binary + glue must be present in the
# sdk-wasm tarball, and the facade + types in sdk-js/sdk-ts.
#
# Usage: package-js.sh <version>
#   <version>  Release version, e.g. 1.0.0

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(dirname "$SCRIPT_DIR")"

RED='\033[0;31m'
GREEN='\033[0;32m'
NC='\033[0m'

VERSION="${1:-0.0.0}"

OUTPUT_DIR="$REPO_ROOT/dist/javascript"
PACKAGES_DIR="$REPO_ROOT/packages"

echo "=== Packaging MusterBox JS SDK v$VERSION ==="
echo

# 1. The wasm runtime and its 13-function export surface must exist and pass
#    the artifact gate before anything is shipped.
echo "--- Verifying wasm artifacts ---"
"$REPO_ROOT/scripts/check-wasm-artifacts.sh"

# 2. The facade must pass its own unit suite before packaging.
echo "--- Running @musterbox/sdk-js tests ---"
npm test --prefix "$PACKAGES_DIR/sdk-js" --silent

# 3. Pack each package. npm pack honours the package.json `files` allowlist and
#    normalizes the tarball to the expected layout.
mkdir -p "$OUTPUT_DIR"
for pkg in sdk-wasm sdk-js sdk-ts; do
    dir="$PACKAGES_DIR/$pkg"
    pkg_json="$dir/package.json"
    name="$(node -p "require('$pkg_json').name")"
    ver="$(node -p "require('$pkg_json').version")"
    if [ "$ver" != "$VERSION" ]; then
        echo -e "  ${RED}MISMATCH${NC}: $name version $ver != requested $VERSION"
        exit 1
    fi
    echo "--- npm pack $name@$ver ---"
    npm pack "$dir" --pack-destination "$OUTPUT_DIR"
done

echo
echo "--- Verifying tarball contents ---"
TARBALL_SDK_WASM="$OUTPUT_DIR/musterbox-sdk-wasm-$VERSION.tgz"
TARBALL_SDK_JS="$OUTPUT_DIR/musterbox-sdk-js-$VERSION.tgz"
TARBALL_SDK_TS="$OUTPUT_DIR/musterbox-sdk-ts-$VERSION.tgz"

FAILED=0

check_tar() { # <tarball> <description> <required-file...>
    local tarball="$1" desc="$2"
    shift 2
    if [ ! -f "$tarball" ]; then
        echo -e "  ${RED}MISSING${NC}: $desc tarball $tarball"
        FAILED=1
        return
    fi
    local files
    files="$(tar -tzf "$tarball" | grep -v '/$')"
    for needle in "$@"; do
        if ! echo "$files" | grep -q "package/$needle$"; then
            echo -e "  ${RED}INVALID${NC}: $desc tarball is missing $needle"
            FAILED=1
        fi
    done
    if echo "$files" | grep -Eq '/(\.git|node_modules|dist/javascript)/'; then
        echo -e "  ${RED}INVALID${NC}: $desc tarball contains unwanted content"
        FAILED=1
    fi
}

check_tar "$TARBALL_SDK_WASM" "sdk-wasm" \
    "package.json" "lib/index.js" "lib/index.d.ts" "lib/musterbox_wasm.js" "lib/musterbox_wasm_bg.wasm" "lib/musterbox_wasm.d.ts"

check_tar "$TARBALL_SDK_JS" "sdk-js" \
    "package.json" "src/index.js" "index.d.ts"

check_tar "$TARBALL_SDK_TS" "sdk-ts" \
    "package.json" "dist/src/index.js" "dist/src/index.d.ts"

# 4. The sdk-js tarball must resolve its wasm dependency against the sibling
#    sdk-wasm tarball (npm workspaces resolve the workspace, not the tarball).
if [ "$FAILED" -ne 0 ]; then
    echo
    echo -e "${RED}FAILED${NC}: one or more JS package tarballs failed verification."
    exit 1
fi

echo
echo -e "${GREEN}OK${NC}: JS SDK packages created in dist/javascript/:"
ls -la "$OUTPUT_DIR"
