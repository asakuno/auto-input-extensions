#!/bin/bash
set -e

echo "========================================"
echo "QA Form Filler - Build Script"
echo "========================================"

PROJECT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$PROJECT_DIR"

# Output directory
WASM_OUTPUT="$PROJECT_DIR/extension/wasm"
mkdir -p "$WASM_OUTPUT"

# Build mode (debug or release)
BUILD_MODE="${BUILD_MODE:-release}"
WASM_PACK_ARGS="--target web"

if [ "$BUILD_MODE" = "release" ]; then
    WASM_PACK_ARGS="$WASM_PACK_ARGS --release"
    echo "Building in RELEASE mode..."
else
    WASM_PACK_ARGS="$WASM_PACK_ARGS --dev"
    echo "Building in DEBUG mode..."
fi

# Build each WASM module
echo ""
echo "Building popup-wasm..."
wasm-pack build $WASM_PACK_ARGS rust/popup-wasm --out-dir "$WASM_OUTPUT/popup_wasm_pkg" --out-name popup_wasm

echo ""
echo "Building content-wasm..."
wasm-pack build $WASM_PACK_ARGS rust/content-wasm --out-dir "$WASM_OUTPUT/content_wasm_pkg" --out-name content_wasm

echo ""
echo "Building worker-wasm..."
wasm-pack build $WASM_PACK_ARGS rust/worker-wasm --out-dir "$WASM_OUTPUT/worker_wasm_pkg" --out-name worker_wasm

# Copy WASM files to extension directory
echo ""
echo "Copying WASM files to extension directory..."

# Popup WASM
cp "$WASM_OUTPUT/popup_wasm_pkg/popup_wasm.js" "$WASM_OUTPUT/"
cp "$WASM_OUTPUT/popup_wasm_pkg/popup_wasm_bg.wasm" "$WASM_OUTPUT/"

# Content WASM
cp "$WASM_OUTPUT/content_wasm_pkg/content_wasm.js" "$WASM_OUTPUT/"
cp "$WASM_OUTPUT/content_wasm_pkg/content_wasm_bg.wasm" "$WASM_OUTPUT/"

# Worker WASM
cp "$WASM_OUTPUT/worker_wasm_pkg/worker_wasm.js" "$WASM_OUTPUT/"
cp "$WASM_OUTPUT/worker_wasm_pkg/worker_wasm_bg.wasm" "$WASM_OUTPUT/"

# Optimize WASM files in release mode
if [ "$BUILD_MODE" = "release" ]; then
    echo ""
    echo "Optimizing WASM files with wasm-opt..."

    if command -v wasm-opt &> /dev/null; then
        for wasm_file in "$WASM_OUTPUT"/*.wasm; do
            echo "Optimizing $(basename "$wasm_file")..."
            wasm-opt -Oz --strip-debug "$wasm_file" -o "$wasm_file.optimized"
            mv "$wasm_file.optimized" "$wasm_file"
        done
    else
        echo "Warning: wasm-opt not found, skipping optimization"
    fi
fi

# Clean up temporary package directories
rm -rf "$WASM_OUTPUT"/*_pkg

# Report file sizes
echo ""
echo "WASM file sizes:"
ls -lh "$WASM_OUTPUT"/*.wasm 2>/dev/null || echo "No WASM files found"

# Calculate total size
TOTAL_SIZE=$(du -cb "$WASM_OUTPUT"/*.wasm 2>/dev/null | tail -1 | cut -f1)
if [ -n "$TOTAL_SIZE" ]; then
    TOTAL_KB=$((TOTAL_SIZE / 1024))
    echo ""
    echo "Total WASM size: ${TOTAL_KB}KB"

    if [ $TOTAL_KB -gt 500 ]; then
        echo "Warning: Total WASM size exceeds 500KB target"
    else
        echo "✓ WASM size within 500KB target"
    fi
fi

echo ""
echo "========================================"
echo "Build complete!"
echo "========================================"
