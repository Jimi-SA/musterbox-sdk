#!/usr/bin/env bash
# sign-release.sh — Sign a release artifact with GPG and generate checksums

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(dirname "$SCRIPT_DIR")"

RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m'

if [ $# -lt 1 ]; then
    echo -e "${RED}ERROR${NC}: Usage: $0 <path-to-artifact>"
    exit 1
fi

ARTIFACT="$1"
ARTIFACT_NAME=$(basename "$ARTIFACT")
ARTIFACT_DIR=$(dirname "$ARTIFACT")

if [ ! -f "$ARTIFACT" ]; then
    echo -e "${RED}ERROR${NC}: Artifact not found: $ARTIFACT"
    exit 1
fi

SIGNING_KEY="${MUSTERBOX_SIGNING_KEY:-}"
GPG_PASSPHRASE="${GPG_PASSPHRASE:-}"
GPG_AVAILABLE=false
SIGNATURE_FILE=""
GPG_STATUS="not attempted"
HAS_GPG=false

if command -v gpg &>/dev/null; then
    HAS_GPG=true
    if gpg --list-keys &>/dev/null 2>&1; then
        GPG_AVAILABLE=true
    fi
fi

echo "=== MusterBox SDK Release Signing ==="
echo
echo "  Artifact: $ARTIFACT_NAME"
echo "  Size:     $(wc -c < "$ARTIFACT" | tr -d ' ') bytes"
echo

# Compute checksums
echo "--- Generating Checksums ---"
SHA256_FILE="$ARTIFACT_DIR/$ARTIFACT_NAME-SHA256SUMS"
SHA512_FILE="$ARTIFACT_DIR/$ARTIFACT_NAME-SHA512SUMS"

if command -v sha256sum &>/dev/null; then
    sha256sum "$ARTIFACT" | sed "s|$ARTIFACT_DIR/||" > "$SHA256_FILE"
elif command -v shasum &>/dev/null; then
    shasum -a 256 "$ARTIFACT" | sed "s|$ARTIFACT_DIR/||" > "$SHA256_FILE"
else
    python3 -c "
import hashlib
with open('$ARTIFACT', 'rb') as f:
    h = hashlib.sha256(f.read()).hexdigest()
with open('$SHA256_FILE', 'w') as out:
    out.write(f'{h}  $ARTIFACT_NAME\n')
" 2>/dev/null || {
    echo -e "${RED}ERROR${NC}: No tool available for SHA-256"
    exit 1
}
fi
echo -e "${GREEN}OK${NC}: SHA-256 checksum: $(cat "$SHA256_FILE" | awk '{print $1}')"

if command -v sha512sum &>/dev/null; then
    sha512sum "$ARTIFACT" | sed "s|$ARTIFACT_DIR/||" > "$SHA512_FILE"
elif command -v shasum &>/dev/null; then
    shasum -a 512 "$ARTIFACT" | sed "s|$ARTIFACT_DIR/||" > "$SHA512_FILE"
else
    python3 -c "
import hashlib
with open('$ARTIFACT', 'rb') as f:
    h = hashlib.sha512(f.read()).hexdigest()
with open('$SHA512_FILE', 'w') as out:
    out.write(f'{h}  $ARTIFACT_NAME\n')
" 2>/dev/null || {
    echo -e "${YELLOW}WARN${NC}: No SHA-512 tool available, skipping"
    rm -f "$SHA512_FILE"
}
fi
if [ -f "$SHA512_FILE" ]; then
    echo -e "${GREEN}OK${NC}: SHA-512 checksum: $(cat "$SHA512_FILE" | awk '{print $1}')"
fi

# GPG signing
echo
echo "--- GPG Signing ---"
if [ "$HAS_GPG" = true ] && [ "$GPG_AVAILABLE" = true ]; then
    SIGNATURE_FILE="$ARTIFACT.asc"

    GPG_OPTS=()
    if [ -n "$GPG_PASSPHRASE" ]; then
        GPG_OPTS+=(--batch --pinentry-mode loopback --passphrase "$GPG_PASSPHRASE")
    fi

    if [ -n "$SIGNING_KEY" ]; then
        echo "Signing with key: $SIGNING_KEY"
        if gpg "${GPG_OPTS[@]}" --local-user "$SIGNING_KEY" --detach-sign --armor --output "$SIGNATURE_FILE" "$ARTIFACT" 2>&1; then
            GPG_STATUS="signed with key $SIGNING_KEY"
            echo -e "${GREEN}OK${NC}: Signed with key $SIGNING_KEY"
        else
            GPG_STATUS="signing failed"
            echo -e "${RED}ERROR${NC}: GPG signing failed"
        fi
    else
        echo "No MUSTERBOX_SIGNING_KEY set; using default key"
        if gpg "${GPG_OPTS[@]}" --detach-sign --armor --output "$SIGNATURE_FILE" "$ARTIFACT" 2>&1; then
            GPG_STATUS="signed with default key"
            echo -e "${GREEN}OK${NC}: Signed with default GPG key"
        else
            GPG_STATUS="signing failed"
            echo -e "${RED}ERROR${NC}: GPG signing failed"
        fi
    fi
else
    echo -e "${YELLOW}SKIP${NC}: GPG not available — checksums generated only"
    GPG_STATUS="GPG not available"
    SIGNATURE_FILE="N/A"
fi

echo
echo "=== Signing Summary ==="
echo "  Artifact:           $ARTIFACT"
echo "  Signature:          ${SIGNATURE_FILE:-N/A}"
echo "  SHA-256 sums:       $SHA256_FILE"
if [ -f "$SHA512_FILE" ]; then
    echo "  SHA-512 sums:       $SHA512_FILE"
fi
echo "  GPG status:        $GPG_STATUS"
echo

if [ "$GPG_STATUS" = "signing failed" ]; then
    echo -e "${RED}FAILED${NC}: Signing failed (checksums still generated)"
    exit 1
else
    echo -e "${GREEN}SUCCESS${NC}: Release artifact signed and checksums generated"
    exit 0
fi
