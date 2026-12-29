#!/usr/bin/env bash
set -e

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
TARGET_DIR="${1:-"$SCRIPT_DIR/web"}"

mkdir -p "$TARGET_DIR"
ABS_TARGET_DIR="$(cd "$TARGET_DIR" && pwd)"

echo "[*] Building WASM with wasm-bindgen..."
cd "$SCRIPT_DIR"
cargo build --locked --target wasm32-unknown-unknown --lib --features wasm,linguistic --release

echo "[*] Generating Web bindings in $ABS_TARGET_DIR/pkg..."
mkdir -p "$ABS_TARGET_DIR/pkg"
wasm-bindgen "$SCRIPT_DIR/target/wasm32-unknown-unknown/release/anagram_rs.wasm" --out-dir "$ABS_TARGET_DIR/pkg" --target web

echo "[*] Ensuring dictionary directory exists in $ABS_TARGET_DIR/dict..."
mkdir -p "$ABS_TARGET_DIR/dict"

# If target directory is different from web/, copy static web UI files
if [ "$ABS_TARGET_DIR" != "$SCRIPT_DIR/web" ]; then
    echo "[*] Copying web UI assets to $ABS_TARGET_DIR..."
    cp "$SCRIPT_DIR/web/index.html" "$ABS_TARGET_DIR/"
    cp "$SCRIPT_DIR/web/style.css" "$ABS_TARGET_DIR/"
    cp "$SCRIPT_DIR/web/app.js" "$ABS_TARGET_DIR/"
    cp "$SCRIPT_DIR/web/worker.js" "$ABS_TARGET_DIR/"
    cp "$SCRIPT_DIR/web/dict/"top_english_*.txt "$SCRIPT_DIR/web/dict/top-english-wordlists-ATTRIBUTION.md" "$ABS_TARGET_DIR/dict/"
fi

echo "[✓] Build complete! Target directory: $ABS_TARGET_DIR"
