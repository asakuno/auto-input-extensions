#!/bin/bash
set -e

echo "========================================"
echo "QA Form Filler - Package Script"
echo "========================================"

PROJECT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$PROJECT_DIR"

# Read version from manifest.json
VERSION=$(grep -o '"version": "[^"]*"' extension/manifest.json | cut -d'"' -f4)
echo "Version: $VERSION"

# Output directory
DIST_DIR="$PROJECT_DIR/dist"
mkdir -p "$DIST_DIR"

# Package name
PACKAGE_NAME="qa-form-filler-v${VERSION}"
PACKAGE_ZIP="$DIST_DIR/${PACKAGE_NAME}.zip"

# Clean up previous package
rm -f "$PACKAGE_ZIP"

# Create temporary directory for packaging
TEMP_DIR=$(mktemp -d)
trap "rm -rf $TEMP_DIR" EXIT

# Copy extension files
echo ""
echo "Copying extension files..."
cp -r extension/* "$TEMP_DIR/"

# Remove development files
echo "Removing development files..."
rm -f "$TEMP_DIR"/*.map 2>/dev/null || true
rm -f "$TEMP_DIR"/**/*.map 2>/dev/null || true
rm -rf "$TEMP_DIR"/.git 2>/dev/null || true
rm -f "$TEMP_DIR"/.gitignore 2>/dev/null || true
rm -f "$TEMP_DIR"/.DS_Store 2>/dev/null || true
find "$TEMP_DIR" -name "*.test.js" -delete 2>/dev/null || true
find "$TEMP_DIR" -name "*.spec.js" -delete 2>/dev/null || true

# Verify required files exist
echo ""
echo "Verifying required files..."
REQUIRED_FILES=(
    "manifest.json"
    "popup/popup.html"
    "popup/popup.js"
    "popup/popup.css"
    "background/service-worker.js"
    "content/content.js"
    "wasm/popup_wasm.js"
    "wasm/popup_wasm_bg.wasm"
    "wasm/content_wasm.js"
    "wasm/content_wasm_bg.wasm"
    "wasm/worker_wasm.js"
    "wasm/worker_wasm_bg.wasm"
    "icons/icon16.png"
    "icons/icon32.png"
    "icons/icon48.png"
    "icons/icon128.png"
    "_locales/ja/messages.json"
    "_locales/en/messages.json"
)

MISSING_FILES=()
for file in "${REQUIRED_FILES[@]}"; do
    if [ ! -f "$TEMP_DIR/$file" ]; then
        MISSING_FILES+=("$file")
    fi
done

if [ ${#MISSING_FILES[@]} -gt 0 ]; then
    echo "ERROR: Missing required files:"
    for file in "${MISSING_FILES[@]}"; do
        echo "  - $file"
    done
    exit 1
fi
echo "All required files present."

# Validate manifest.json
echo ""
echo "Validating manifest.json..."
if ! python3 -c "import json; json.load(open('$TEMP_DIR/manifest.json'))" 2>/dev/null; then
    echo "ERROR: manifest.json is not valid JSON"
    exit 1
fi
echo "manifest.json is valid."

# Check manifest version
MANIFEST_VERSION=$(grep -o '"manifest_version": [0-9]*' "$TEMP_DIR/manifest.json" | grep -o '[0-9]*')
if [ "$MANIFEST_VERSION" != "3" ]; then
    echo "ERROR: Expected Manifest V3, got V$MANIFEST_VERSION"
    exit 1
fi
echo "Manifest V3 confirmed."

# Create zip package
echo ""
echo "Creating package: $PACKAGE_ZIP"
cd "$TEMP_DIR"
zip -r "$PACKAGE_ZIP" . -x "*.DS_Store" -x "__MACOSX/*"

# Report package details
echo ""
echo "========================================"
echo "Package created successfully!"
echo "========================================"
echo ""
echo "Package: $PACKAGE_ZIP"
echo "Size: $(ls -lh "$PACKAGE_ZIP" | awk '{print $5}')"
echo ""

# List package contents
echo "Package contents:"
unzip -l "$PACKAGE_ZIP" | head -30
echo "..."
echo ""
echo "Total files: $(unzip -l "$PACKAGE_ZIP" | tail -1 | awk '{print $2}')"

# Calculate total WASM size
cd "$PROJECT_DIR"
WASM_SIZE=$(du -cb extension/wasm/*.wasm 2>/dev/null | tail -1 | cut -f1)
if [ -n "$WASM_SIZE" ]; then
    WASM_KB=$((WASM_SIZE / 1024))
    echo ""
    echo "WASM total size: ${WASM_KB}KB"
fi

echo ""
echo "Ready for Chrome Web Store upload!"
echo ""
echo "Next steps:"
echo "  1. Go to https://chrome.google.com/webstore/devconsole"
echo "  2. Upload $PACKAGE_ZIP"
echo "  3. Fill in store listing details"
echo "  4. Submit for review"
