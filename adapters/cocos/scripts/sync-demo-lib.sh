#!/usr/bin/env bash
# sync-demo-lib.sh — copy the canonical @musterbox/cocos library into the Cocos
# demo project.
#
# Cocos Creator compiles only a project's `assets/` directory and cannot resolve
# npm packages at compile time, so the demo embeds the library as plain sources
# under `demo/assets/musterbox/`. The library is fully self-contained (no imports
# beyond the engine `cc` module), so the copy is verbatim except for one
# transformation: relative specifiers use `.js` in the canonical tree (required
# by NodeNext/tsc for the Node test suite) but must be extensionless inside Cocos
# Creator, which resolves them to `.ts` files.
#
# Run this after editing adapters/cocos/src/ and re-run scripts/run-tests.sh to
# confirm the library still builds green.

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SRC="$ROOT/src"
DEST="$ROOT/demo/assets/musterbox"

if [[ ! -d "$SRC" ]]; then
  echo "sync-demo-lib: source tree not found: $SRC" >&2
  exit 1
fi

rm -rf "$DEST"
mkdir -p "$DEST"

for file in "$SRC"/*.ts; do
  base="$(basename "$file")"
  sed -E "s|from '\./([A-Za-z0-9_]+)\.js'|from './\1'|g" "$file" > "$DEST/$base"
done

echo "sync-demo-lib: copied $(ls "$DEST" | wc -l | tr -d ' ') library files to demo/assets/musterbox/"
