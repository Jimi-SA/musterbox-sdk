#!/usr/bin/env bash
# ts-certification.sh — compile the certified TypeScript API surface across a
# matrix of realistic consumer configurations.
#
# Compiles packages/sdk-ts/src/index.ts + the type-level test
# (packages/sdk-ts/typecheck/types.check.ts) under each target/lib/module
# combination below with `strict` always on. Fails (non-zero) if any cell
# fails to compile.
#
# Usage: scripts/ts-certification.sh

set -euo pipefail
REPO="$(cd "$(dirname "$0")/.." && pwd)"
cd "$REPO/packages/sdk-ts"

TS="${TS:-npx tsc}"
FILES=("src/index.ts" "typecheck/types.check.ts")
total=0
failed=0

# name; target; lib; module; moduleResolution
CELLS=(
  "ES2020 Bundler;ES2020;ES2020,DOM;ESNext;Bundler"
  "ES2022 NodeNext;ES2022;ES2022,DOM;NodeNext;NodeNext"
  "ESNext Bundler;ESNext;ESNext,DOM;ESNext;Bundler"
  "ES2020 Node-only;ES2020;ES2020;NodeNext;NodeNext"
  "ES2020 node16;ES2020;ES2020,DOM;node16;node16"
)

run() {
  local name="$1" target="$2" lib="$3" module="$4" resolution="$5"
  local output
  if output="$($TS --noEmit --strict --skipLibCheck --target "$target" \
    --lib "$lib" --module "$module" --moduleResolution "$resolution" \
    --esModuleInterop --forceConsistentCasingInFileNames \
    "${FILES[@]}" 2>&1)"; then
    printf '  [PASS] %-22s target=%-7s lib=%-11s module=%-9s resolution=%-9s\n' \
      "$name" "$target" "$lib" "$module" "$resolution"
    total=$((total + 1))
  else
    printf '  [FAIL] %-22s target=%-7s lib=%-11s module=%-9s resolution=%-9s\n%s\n' \
      "$name" "$target" "$lib" "$module" "$resolution" "$output"
    total=$((total + 1))
    failed=$((failed + 1))
  fi
}

echo "TypeScript certification matrix (strict on for every cell):"
for cell in "${CELLS[@]}"; do
  IFS=';' read -r name target lib module resolution <<< "$cell"
  run "$name" "$target" "$lib" "$module" "$resolution"
done

echo
if [ "$failed" -eq 0 ]; then
  echo "TYPESCRIPT CERTIFICATION: PASSED ($total/$total cells compile)"
  exit 0
fi
echo "TYPESCRIPT CERTIFICATION: FAILED ($failed/$total cells)"
exit 1
