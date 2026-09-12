#!/usr/bin/env bash
# build-godot-html5.sh — export the Godot 4.x HTML5 demo and gate the output.
#
# Produces examples/godot-html5/index.html (+ .js/.wasm/.pck) using the custom
# web shell that embeds the certified JS SDK (importmap -> @musterbox/sdk-js +
# @musterbox/sdk-wasm) and exposes the window.MusterBoxWeb facade consumed by
# the GDScript adapter.
#
# Usage:
#   bash scripts/build-godot-html5.sh          # export + artifact gate
#   bash scripts/build-godot-html5.sh --smoke  # also run the browser smoke test
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
GODOT_BIN="${GODOT_BIN:-godot}"
DEMO_DIR="$REPO_ROOT/adapters/godot/html5/demo"
OUT_DIR="$REPO_ROOT/examples/godot-html5"

if ! command -v "$GODOT_BIN" >/dev/null 2>&1; then
  echo "build-godot-html5: GODOT_BIN '$GODOT_BIN' not found" >&2
  exit 1
fi

echo "build-godot-html5: exporting Web preset (release)"
"$GODOT_BIN" --headless --path "$DEMO_DIR" --export-release "Web"

echo "build-godot-html5: gating artifacts"
test -f "$OUT_DIR/index.html"
test -s "$OUT_DIR/index.html"
test -f "$OUT_DIR/index.wasm"
test -s "$OUT_DIR/index.wasm"

rg -q 'MusterBoxWeb' "$OUT_DIR/index.html"
rg -q 'packages/sdk-js' "$OUT_DIR/index.html"
rg -q 'packages/sdk-wasm' "$OUT_DIR/index.html"

# wasm magic header: \0asm
python3 - "$OUT_DIR/index.wasm" <<'PY'
import sys
with open(sys.argv[1], "rb") as f:
    assert f.read(4) == b"\x00asm", "index.wasm missing wasm magic header"
PY

echo "build-godot-html5: artifacts OK ($(du -sh "$OUT_DIR" | cut -f1))"

if [[ "${1:-}" == "--smoke" ]]; then
  echo "build-godot-html5: running browser smoke test"
  node "$REPO_ROOT/scripts/browser-smoke.mjs" /examples/godot-html5/index.html
fi
