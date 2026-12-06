#!/usr/bin/env bash
# Rebuild the WebAssembly module that index.html loads from pkg/.
set -euo pipefail
cd "$(dirname "$0")"

if ! command -v wasm-pack >/dev/null 2>&1; then
  echo "wasm-pack is required: https://rustwasm.github.io/wasm-pack/installer/" >&2
  exit 1
fi

rustup target add wasm32-unknown-unknown
wasm-pack build --release --target web --no-typescript --out-dir pkg
# wasm-pack writes a pkg/.gitignore that would drop the .wasm file from git.
rm -f pkg/.gitignore pkg/README.md pkg/package.json
echo "Built pkg/countryside.js and pkg/countryside_bg.wasm"
