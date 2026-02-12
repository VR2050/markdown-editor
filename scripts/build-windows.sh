#!/usr/bin/env bash
set -euo pipefail

# Cross-build portable Windows executable on Linux.
# Requires: rust target x86_64-pc-windows-gnu, mingw toolchain.

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT_DIR"

echo "[1/2] Building frontend..."
npm run build

echo "[2/2] Building Windows executable..."
npm run tauri:build:win-exe

OUT_DIR="src-tauri/target/x86_64-pc-windows-gnu/release"
if [[ -f "$OUT_DIR/markdown-editor.exe" ]]; then
  echo "Built: $OUT_DIR/markdown-editor.exe"
  (cd "$OUT_DIR" && zip -9 -r markdown-editor-windows-x64.zip markdown-editor.exe >/dev/null)
  echo "Packed: $OUT_DIR/markdown-editor-windows-x64.zip"
else
  echo "Build finished but executable not found at $OUT_DIR/markdown-editor.exe" >&2
  exit 1
fi
