#!/usr/bin/env bash
# Build the browser version of Grove into one static folder.
# Usage: tools/build-web.sh [out-dir]   (default: dist-web)
set -euo pipefail
cd "$(dirname "$0")/.."

out="${1:-dist-web}"
if ! command -v wasm-bindgen >/dev/null 2>&1; then
  echo "wasm-bindgen 0.2.130 is required in PATH" >&2
  exit 1
fi

export CARGO_PROFILE_DEV_DEBUG=0
# `--no-default-features` skips the desktop helper binaries in tools/.
cargo build --locked --release --target wasm32-unknown-unknown \
  --no-default-features --bin grove

rm -rf "$out"
mkdir -p "$out"
wasm-bindgen --target web --out-dir "$out" --out-name grove \
  target/wasm32-unknown-unknown/release/grove.wasm
cp index.html "$out/index.html"
echo "Browser build ready in $out"
