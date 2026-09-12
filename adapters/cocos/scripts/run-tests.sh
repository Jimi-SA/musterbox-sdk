#!/usr/bin/env bash
# run-tests.sh — build + run the @musterbox/cocos adapter test suite.
#
# The adapter's engine-agnostic core (bridge, lifecycle, events, config,
# logging, boundary) is typechecked and tested in Node without a Cocos Creator
# install:
#   - `tsc -p tsconfig.json` builds the library to dist/;
#   - `tsc -p tsconfig.tests.json` compiles src + tests to build-tests/;
#   - `node --test` runs the compiled unit tests against a faithful mock of the
#     window.MusterBoxWeb facade.
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TSC="$HERE/../../node_modules/.bin/tsc"

echo "=== @musterbox/cocos: build library (dist/) ==="
"$TSC" -p "$HERE/tsconfig.json"

echo "=== @musterbox/cocos: build + run tests ==="
"$TSC" -p "$HERE/tsconfig.tests.json"
node --test "$HERE"/build-tests/tests/*.test.js

echo "=== @musterbox/cocos: real-browser integration gate (if Playwright available) ==="
if node -e "require('playwright')" 2>/dev/null; then
  node "$HERE/scripts/browser-smoke.mjs"
else
  echo "browser-smoke: SKIPPED (playwright not installed)"
fi

echo "=== @musterbox/cocos: all tests PASSED ==="
