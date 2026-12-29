#!/bin/sh
# Build the browser version into web/dist. Needs the wasm-bindgen CLI at the version pinned in Cargo.toml.
set -eu
cd "$(dirname "$0")/.."
cargo build --profile web --target wasm32-unknown-unknown -p gnostic --lib
rm -rf web/dist
wasm-bindgen --target web --no-typescript --remove-name-section --remove-producers-section --out-dir web/dist --out-name gnostic \
  target/wasm32-unknown-unknown/web/gnostic.wasm
cp apps/gnostic/web/index.html assets/icon.svg web/dist/
echo "Built web/dist. Serve it with: python3 -m http.server 8787 -d web/dist"
