#!/usr/bin/env bash
# generate-sbom.sh — Generate SPDX 2.3 SBOM from Cargo.lock

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(dirname "$SCRIPT_DIR")"

RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m'

CARGO_LOCK="$REPO_ROOT/Cargo.lock"
CARGO_TOML="$REPO_ROOT/Cargo.toml"
OUTPUT_DIR="$REPO_ROOT/target"
OUTPUT_FILE="$OUTPUT_DIR/musterbox-sdk-sbom.spdx.json"
PACKAGE_COUNT=0
CREATED=""
SPDX_ID="SPDXRef-DOCUMENT"

echo "=== MusterBox SDK SBOM Generation ==="
echo

if [ ! -f "$CARGO_LOCK" ]; then
    echo -e "${RED}ERROR${NC}: Cargo.lock not found at $CARGO_LOCK"
    exit 1
fi

if command -v cargo-sbom &>/dev/null; then
    echo "Using cargo-sbom..."
    mkdir -p "$OUTPUT_DIR"
    cargo sbom --output "$OUTPUT_FILE" 2>&1
    PACKAGE_COUNT=$(python3 -c "import json; d=json.load(open('$OUTPUT_FILE')); print(len(d.get('packages',[])))" 2>/dev/null || echo "unknown")
    echo -e "${GREEN}OK${NC}: SBOM generated via cargo-sbom"
else
    echo -e "${YELLOW}cargo-sbom not available; generating manually from Cargo.lock${NC}"

    mkdir -p "$OUTPUT_DIR"
    CREATED=$(date -u +"%Y-%m-%dT%H:%M:%SZ")

    WORKSPACE_NAME="musterbox-sdk"
    WORKSPACE_VERSION="0.1.0"
    if [ -f "$CARGO_TOML" ]; then
        if command -v python3 &>/dev/null; then
            WS_DATA=$(python3 -c "
import tomllib
with open('$CARGO_TOML', 'rb') as f:
    d = tomllib.load(f)
ws = d.get('workspace', {}).get('package', {})
pkg = d.get('package', {})
name = pkg.get('name') or ws.get('name') or 'musterbox-sdk'
version = pkg.get('version') or ws.get('version') or '0.0.0'
print(name)
print(version)
" 2>/dev/null || echo -e "musterbox-sdk\n0.0.0")
            WORKSPACE_NAME=$(echo "$WS_DATA" | head -1)
            WORKSPACE_VERSION=$(echo "$WS_DATA" | tail -1)
        fi
    fi

    echo "Workspace: $WORKSPACE_NAME v$WORKSPACE_VERSION"

    SBOM_JSON=$(python3 -c "
import json, re, uuid

lock_file = '$CARGO_LOCK'
doc = {
    '@context': 'https://spdx.org/rdf/terms',
    'spdxVersion': 'SPDX-2.3',
    'dataLicense': 'CC0-1.0',
    'SPDXID': 'SPDXRef-DOCUMENT',
    'name': '$WORKSPACE_NAME-$WORKSPACE_VERSION-sbom',
    'documentNamespace': 'https://musterbox.ai/sbom/' + str(uuid.uuid4()),
    'creationInfo': {
        'created': '$CREATED',
        'creators': ['Tool: musterbox-sdk-sbom-generator']
    },
    'packages': [],
    'relationships': []
}

with open(lock_file) as f:
    content = f.read()

# Parse [[package]] entries
packages = []
current = {}
for line in content.split('\n'):
    if line.startswith('[[package]]'):
        if current:
            packages.append(current)
        current = {}
    elif line.startswith('name = '):
        current['name'] = line.split('=')[1].strip().strip('\"')
    elif line.startswith('version = '):
        current['version'] = line.split('=')[1].strip().strip('\"')
    elif line.startswith('source = '):
        current['source'] = line.split('=')[1].strip().strip('\"')
if current:
    packages.append(current)

doc_packages = []
pkg_index = {}
for i, pkg in enumerate(packages):
    spdx_id = f'SPDXRef-Package-{i}'
    pkg_name = pkg.get('name', 'unknown')
    pkg_ver = pkg.get('version', '0.0.0')
    pkg_index[f'{pkg_name}-{pkg_ver}'] = spdx_id
    doc_packages.append({
        'SPDXID': spdx_id,
        'name': pkg_name,
        'versionInfo': pkg_ver,
        'supplier': 'NOASSERTION',
        'downloadLocation': pkg.get('source', 'NOASSERTION'),
        'licenseConcluded': 'NOASSERTION',
        'licenseDeclared': 'NOASSERTION',
        'copyrightText': 'NOASSERTION',
        'filesAnalyzed': False
    })

# Add root package
root_spdx_id = 'SPDXRef-RootPackage'
doc_packages.append({
    'SPDXID': root_spdx_id,
    'name': '$WORKSPACE_NAME',
    'versionInfo': '$WORKSPACE_VERSION',
    'supplier': 'NOASSERTION',
    'downloadLocation': 'NOASSERTION',
    'licenseConcluded': 'NOASSERTION',
    'licenseDeclared': 'NOASSERTION',
    'copyrightText': 'NOASSERTION',
    'filesAnalyzed': False
})

doc['packages'] = doc_packages
doc['relationships'] = [{
    'spdxElementId': root_spdx_id,
    'relatedSpdxElement': p['SPDXID'],
    'relationshipType': 'DEPENDS_ON'
} for p in doc_packages if p['SPDXID'] != root_spdx_id]

print(json.dumps(doc, indent=2))
print('PACKAGE_COUNT: %d' % len(packages))
")

    PACKAGE_COUNT=$(echo "$SBOM_JSON" | grep "PACKAGE_COUNT:" | sed 's/.*PACKAGE_COUNT://')
    SBOM_JSON_CLEAN=$(echo "$SBOM_JSON" | sed '/PACKAGE_COUNT:/d')
    echo "$SBOM_JSON_CLEAN" > "$OUTPUT_FILE"

    echo -e "${GREEN}OK${NC}: Manually generated SBOM from $PACKAGE_COUNT packages"
fi

echo
echo "=== SBOM Summary ==="
echo "  Packages counted: $PACKAGE_COUNT"
echo "  Output file:      $OUTPUT_FILE"

if [ -f "$OUTPUT_FILE" ]; then
    FILE_SIZE=$(wc -c < "$OUTPUT_FILE" | tr -d ' ')
    echo "  File size:       ${FILE_SIZE} bytes"
    echo -e "${GREEN}SUCCESS${NC}: SBOM generated"
    exit 0
else
    echo -e "${RED}FAILED${NC}: SBOM file not created"
    exit 1
fi
