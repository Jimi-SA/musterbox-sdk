#!/usr/bin/env bash
# build-wasm.sh — Build the certified wasm32 runtime and emit npm-ready JS glue.
#
# Produces the SDK's single WebAssembly artifact set (ADR-085 / ADR-086):
#
#   packages/sdk-wasm/lib/musterbox_wasm.js        — ES module glue (web target)
#   packages/sdk-wasm/lib/musterbox_wasm_bg.wasm   — compiled runtime binary
#   packages/sdk-wasm/lib/musterbox_wasm.d.ts      — generated TS declarations
#
# The glue is generated with `wasm-bindgen --target web` so the same artifact
# works in a plain <script type="module"> page, a Vite/Rollup/Webpack bundle,
# and the engine web targets that host a standard ES module.
#
# Prerequisites:
#   - rustup target wasm32-unknown-unknown installed
#   - wasm-bindgen-cli matching Cargo.lock (e.g. `cargo install
#     wasm-bindgen-cli --version 0.2.126 --locked`)
#
# Exit codes:
#   0 — build + glue generation succeeded
#   2 — missing prerequisite or build failure

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(dirname "$SCRIPT_DIR")"
cd "$REPO_ROOT"

WASM_CRATE="musterbox-wasm"
TARGET="wasm32-unknown-unknown"
PROFILE="release"
BIN_NAME="musterbox_wasm"
OUT_LIB="packages/sdk-wasm/lib"
STAGING="packages/sdk-wasm/generated"

if ! command -v cargo >/dev/null 2>&1; then
    echo "build-wasm.sh: cargo not found on PATH" >&2
    exit 2
fi

if ! command -v wasm-bindgen >/dev/null 2>&1; then
    echo "build-wasm.sh: wasm-bindgen CLI not found on PATH" >&2
    echo "install it with: cargo install wasm-bindgen-cli --version 0.2.126 --locked" >&2
    exit 2
fi

WASM_BINDGEN_VERSION="$(rg -n '^name = "wasm-bindgen"' -A1 Cargo.lock \
    | sed -nE 's/.*version = "([^"]+)".*/\1/p' | head -1)"
INSTALLED_BINDGEN="$(wasm-bindgen --version 2>/dev/null | sed -E 's/^[^ ]+[ ]+//')"
if [ "$INSTALLED_BINDGEN" != "$WASM_BINDGEN_VERSION" ]; then
    echo "build-wasm.sh: wasm-bindgen CLI version $INSTALLED_BINDGEN != Cargo.lock $WASM_BINDGEN_VERSION" >&2
    exit 2
fi

mkdir -p "$OUT_LIB" "$STAGING"

echo "build-wasm.sh: building $WASM_CRATE for $TARGET ($PROFILE)..."
cargo build -p "$WASM_CRATE" --target "$TARGET" --profile "$PROFILE"

WASM_FILE="target/$TARGET/$PROFILE/${BIN_NAME}.wasm"
if [ ! -f "$WASM_FILE" ]; then
    echo "build-wasm.sh: missing built artifact $WASM_FILE" >&2
    exit 2
fi

echo "build-wasm.sh: generating JS glue (wasm-bindgen $WASM_BINDGEN_VERSION, target web)..."
rm -rf "$STAGING"
wasm-bindgen --target web --out-dir "$STAGING" --out-name "$BIN_NAME" "$WASM_FILE"

cp "$STAGING"/* "$OUT_LIB"/

echo "build-wasm.sh: artifacts -> $OUT_LIB"
ls -l "$OUT_LIB"
