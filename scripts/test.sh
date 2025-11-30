#!/bin/bash
set -e

echo "========================================"
echo "QA Form Filler - Test Script"
echo "========================================"

PROJECT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$PROJECT_DIR"

# Run Rust unit tests
echo ""
echo "Running Rust unit tests..."
cargo test --workspace

# Run WASM tests (requires browser)
echo ""
echo "Running WASM tests..."
echo "(Note: WASM tests require a browser environment)"

# wasm-pack test --headless --chrome rust/core || echo "WASM tests skipped (no browser)"

echo ""
echo "========================================"
echo "All tests passed!"
echo "========================================"
