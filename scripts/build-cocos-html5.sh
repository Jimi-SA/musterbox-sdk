#!/usr/bin/env bash
# build-cocos-html5.sh — build the Cocos Creator 3.8 web-desktop demo and gate
# the output.
#
# Runs the Cocos Creator editor headless to build the demo project into
# adapters/cocos/demo/build/web-desktop/ using the custom template that embeds
# the certified JS SDK (importmap -> @musterbox/sdk-js + @musterbox/sdk-wasm)
# and exposes the window.MusterBoxWeb facade consumed by the TypeScript adapter.
#
# Requires a Cocos Creator 3.8.x install; point COCOS_APP at the .app directory
# (defaults to the standard macOS install location). This must run on the same
# machine that has the editor installed — it cannot run in CI without one.
#
# Usage:
#   bash scripts/build-cocos-html5.sh          # build + artifact gate
#   bash scripts/build-cocos-html5.sh --smoke  # also run the browser smoke test
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
DEMO_DIR="$REPO_ROOT/adapters/cocos/demo"
OUT_DIR="$DEMO_DIR/build/web-desktop"
SCENE_UUID="8ef98118-678c-4bf1-b8bc-48643a876871"

if [[ -n "${COCOS_APP:-}" ]]; then
  COCOS_BIN="$COCOS_APP/Contents/MacOS/CocosCreator"
elif [[ -d "/Applications/Cocos/Creator/3.8.8/CocosCreator.app" ]]; then
  COCOS_BIN="/Applications/Cocos/Creator/3.8.8/CocosCreator.app/Contents/MacOS/CocosCreator"
else
  echo "build-cocos-html5: Cocos Creator not found (set COCOS_APP)" >&2
  exit 1
fi

if [[ ! -x "$COCOS_BIN" ]]; then
  echo "build-cocos-html5: '$COCOS_BIN' not executable" >&2
  exit 1
fi

echo "build-cocos-html5: building web-desktop (startScene=$SCENE_UUID)"
# The editor is a GUI app; run it and wait. The headless CLI reports a non-zero
# exit code after a *successful* build (its shutdown metric post fails), so the
# build result is asserted below via the artifact gates, not the exit code.
set +e
"$COCOS_BIN" --project "$DEMO_DIR" \
  --build "platform=web-desktop;startScene=$SCENE_UUID;buildPath=project://build;outputName=web-desktop"
COCOS_EXIT=$?
set -e
echo "build-cocos-html5: editor exited with code $COCOS_EXIT (gating artifacts)"

echo "build-cocos-html5: gating artifacts"
test -f "$OUT_DIR/index.html"
test -s "$OUT_DIR/index.html"
test -f "$OUT_DIR/index.js"
test -s "$OUT_DIR/index.js"

# Scene serialization must stay clean of custom components in headless builds.
# The demo attaches its component at runtime (see Demo.ts ensureDemoRuns).
if rg -q 'Missing class: MusterBoxDemo' "$DEMO_DIR/temp/logs/project.log" 2>/dev/null; then
  echo "build-cocos-html5: headless scene serialization dropped MusterBoxDemo" >&2
  exit 1
fi

rg -q 'MusterBoxWeb' "$OUT_DIR/index.html"
rg -q 'packages/sdk-js' "$OUT_DIR/index.html"
rg -q 'packages/sdk-wasm' "$OUT_DIR/index.html"
# Runtime self-bootstrap marker (survives minification as a string literal).
rg -q 'director_after_scene_launch' "$OUT_DIR/assets/main/index.js"

echo "build-cocos-html5: artifacts OK ($(du -sh "$OUT_DIR" | cut -f1))"

if [[ "${1:-}" == "--smoke" ]]; then
  echo "build-cocos-html5: running browser smoke test"
  node "$REPO_ROOT/scripts/browser-smoke.mjs" /adapters/cocos/demo/build/web-desktop/index.html
fi
