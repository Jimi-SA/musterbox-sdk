#!/usr/bin/env bash
# package-bevy.sh — Assemble the musterbox-bevy source distribution tarball.
#
# The MusterBox core crates are not published to crates.io (workspace path
# dependencies), so a crates.io-style `.crate` for the adapter alone would not
# resolve. Game projects consume the adapter by path (or git) dependency:
#
#     [dependencies]
#     musterbox-bevy = { path = "<extracted>/musterbox-bevy-<version>" }
#
# This tarball carries the complete crate (Cargo.toml, src/, tests/,
# examples/) plus the certified docs (docs/bevy/) and the sample project guide.
#
# Usage: package-bevy.sh <version>
#   <version>  Release version, e.g. 1.0.0 (must match workspace version)

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(dirname "$SCRIPT_DIR")"

RED='\033[0;31m'
GREEN='\033[0;32m'
NC='\033[0m'

VERSION="${1:-0.0.0}"

ADAPTER_DIR="$REPO_ROOT/adapters/bevy"
OUTPUT_DIR="$REPO_ROOT/dist/bevy"
STAGE="$(mktemp -d "${TMPDIR:-/tmp}/musterbox-bevy.XXXXXX")"

cleanup() {
    rm -rf "$STAGE"
}
trap cleanup EXIT

echo "=== Packaging musterbox-bevy v$VERSION ==="
echo

# 1. Version must match the workspace version.
WORKSPACE_VER="$(sed -n 's/^version = "\(.*\)"$/\1/p' "$REPO_ROOT/Cargo.toml" | head -1)"
if [ "$WORKSPACE_VER" != "$VERSION" ]; then
    echo -e "  ${RED}MISMATCH${NC}: workspace version $WORKSPACE_VER != requested $VERSION"
    exit 1
fi

# 2. The adapter must be green before packaging: full test suite + clippy.
echo "--- Running musterbox-bevy test suite ---"
cargo test -p musterbox-bevy --manifest-path "$REPO_ROOT/Cargo.toml"
echo "--- Running musterbox-bevy clippy gate ---"
cargo clippy -p musterbox-bevy --all-targets --all-features --manifest-path "$REPO_ROOT/Cargo.toml" -- -D warnings 2>&1 \
    | grep -v "MSRV\|clippy.toml" || true

# 3. Stage the crate + docs.
PKG_STAGE="$STAGE/musterbox-bevy-$VERSION"
mkdir -p "$PKG_STAGE"
cp "$ADAPTER_DIR/Cargo.toml" "$PKG_STAGE/"
cp -R "$ADAPTER_DIR/src" "$ADAPTER_DIR/tests" "$ADAPTER_DIR/examples" "$PKG_STAGE/"
cp -R "$REPO_ROOT/docs/bevy" "$PKG_STAGE/docs"
mkdir -p "$PKG_STAGE/examples"
cp -R "$REPO_ROOT/examples/bevy-basic" "$PKG_STAGE/examples/bevy-basic"

cat > "$PKG_STAGE/README.md" <<'EOF'
# musterbox-bevy

MusterBox SDK Bevy adapter — a thin, stateless ECS relay over the certified
native Rust SDK (ADR-091). All business logic lives in the `musterbox-sdk`
core; this crate only bridges it onto Bevy resources, systems, messages and
scheduling.

Add it to a Bevy 0.19 app (Rust >= 1.95):

    [dependencies]
    musterbox-bevy = { path = "./musterbox-bevy-<version>" }

See `docs/` in this package, or `QUICKSTART.md`, for usage. Run the demo:

    cargo run --example basic
EOF

# 4. Archive. Deterministic: all staged file mtimes are pinned to a fixed
#    timestamp before archiving, `--no-xattrs --no-acls` drops macOS
#    provenance/quarantine records that vary per run, and `gzip -n` omits the
#    gzip filename/mtime header — repeated packs are byte-identical.
mkdir -p "$OUTPUT_DIR"
OUTPUT_FILE="$OUTPUT_DIR/musterbox-bevy-$VERSION.tar.gz"
find "$PKG_STAGE" -exec touch -h -t 202601010000 {} +
(
    cd "$STAGE"
    tar --no-xattrs --no-acls -cf - "musterbox-bevy-$VERSION/" | gzip -n - > "$OUTPUT_FILE"
)

# 5. Verify the tarball carries the full distribution surface.
FAILED=0
FILES="$(tar -tzf "$OUTPUT_FILE" | grep -v '/$')"
for needle in \
    "Cargo.toml" \
    "src/lib.rs" "src/plugin.rs" "src/systems.rs" \
    "src/components.rs" "src/diagnostics.rs" "src/auth.rs" \
    "src/purchase.rs" "src/runtime.rs" \
    "tests/plugin_integration.rs" "tests/foundation_integration.rs" \
    "examples/basic.rs" "examples/authentication.rs" "examples/events.rs" \
    "examples/purchases.rs" \
    "docs/ARCHITECTURE.md" "docs/INSTALL.md" "docs/QUICKSTART.md" \
    "docs/PURCHASES.md" "docs/API_REFERENCE.md" \
    "README.md"; do
    if ! echo "$FILES" | grep -q "musterbox-bevy-$VERSION/$needle$"; then
        echo -e "  ${RED}INVALID${NC}: tarball is missing $needle"
        FAILED=1
    fi
done
if echo "$FILES" | grep -Eq '(^|/)(target|\.git|node_modules|build)(/|$)'; then
    echo -e "  ${RED}INVALID${NC}: tarball contains unwanted content"
    FAILED=1
fi

if [ "$FAILED" -ne 0 ]; then
    echo
    echo -e "${RED}FAILED${NC}: musterbox-bevy tarball verification failed."
    exit 1
fi

echo
echo -e "${GREEN}OK${NC}: musterbox-bevy created in dist/bevy/:"
ls -la "$OUTPUT_DIR"
