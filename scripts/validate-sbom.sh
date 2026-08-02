#!/usr/bin/env bash
# validate-sbom.sh — Validate the generated SBOM is a well-formed SPDX 2.3
# document with consistent structure (unique IDs, referenced packages present,
# required SPDX fields, DEPENDS_ON relationships resolve).
#
# Usage: validate-sbom.sh [path-to-sbom]
#   Default path: target/musterbox-sdk-sbom.spdx.json

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(dirname "$SCRIPT_DIR")"

RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m'

SBOM="${1:-$REPO_ROOT/target/musterbox-sdk-sbom.spdx.json}"

echo "=== SBOM Validation ==="
echo "  File: $SBOM"
echo

if [ ! -f "$SBOM" ]; then
    echo -e "${RED}ERROR${NC}: SBOM not found at $SBOM"
    echo "Run ./scripts/generate-sbom.sh first."
    exit 1
fi

if ! command -v python3 &>/dev/null; then
    echo -e "${YELLOW}python3 not available; skipping deep validation${NC}"
    exit 0
fi

OUT=$(python3 - "$SBOM" <<'PY'
import json, sys

path = sys.argv[1]
errors = []

with open(path) as f:
    try:
        doc = json.load(f)
    except json.JSONDecodeError as e:
        print(f"FAIL: invalid JSON: {e}")
        sys.exit(1)

# 1. SPDX version
ver = doc.get("spdxVersion")
if ver is None:
    errors.append("missing spdxVersion")
elif not ver.startswith("SPDX-2.3"):
    errors.append(f"unsupported spdxVersion {ver!r} (expected SPDX-2.3)")

# 2. Required top-level fields
for field in ("dataLicense", "SPDXID", "name", "documentNamespace", "creationInfo", "packages", "relationships"):
    if field not in doc:
        errors.append(f"missing required top-level field {field!r}")

# 3. documentNamespace must be unique/absolute
ns = doc.get("documentNamespace", "")
if not ns.startswith("http"):
    errors.append("documentNamespace is not an absolute URL")

# 4. creationInfo
ci = doc.get("creationInfo", {})
if "created" not in ci:
    errors.append("creationInfo.created missing")
if not ci.get("creators"):
    errors.append("creationInfo.creators empty")

# 5. Packages: non-empty, unique SPDXIDs, required fields
packages = doc.get("packages", [])
if not packages:
    errors.append("packages list is empty")
ids = set()
for p in packages:
    pid = p.get("SPDXID")
    if not pid:
        errors.append("package missing SPDXID")
    elif pid in ids:
        errors.append(f"duplicate SPDXID {pid}")
    ids.add(pid)
    for field in ("name", "versionInfo", "supplier", "downloadLocation", "licenseConcluded", "copyrightText"):
        if field not in p:
            errors.append(f"package {pid} missing {field!r}")

# 6. Relationships: elements resolve to known SPDXIDs
rels = doc.get("relationships", [])
for r in rels:
    for elem in (r.get("spdxElementId"), r.get("relatedSpdxElement")):
        if elem not in ids:
            errors.append(f"relationship references unknown element {elem!r}")

# 7. Root package present
if not any(p.get("name") == "musterbox-sdk" or p.get("SPDXID") == "SPDXRef-RootPackage" for p in packages):
    errors.append("root package (musterbox-sdk / SPDXRef-RootPackage) not found")

if errors:
    print("FAIL:")
    for e in errors:
        print(f"  - {e}")
    sys.exit(1)

print(f"OK: valid SPDX-2.3 document with {len(packages)} packages and {len(rels)} relationships")
PY
)

echo "$OUT"
echo

if echo "$OUT" | grep -q "^OK:"; then
    echo -e "${GREEN}PASSED${NC}: SBOM validation succeeded"
    exit 0
else
    echo -e "${RED}FAILED${NC}: SBOM validation failed"
    exit 1
fi
