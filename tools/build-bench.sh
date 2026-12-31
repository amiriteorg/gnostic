#!/bin/sh
# Build the engine's page into web/bench. Needs the wasm-bindgen CLI at the version pinned in apps/engine/Cargo.toml.
# Everything but the page itself goes into v/<hash>/, so that files of two versions never mix.
set -eu
cd "$(dirname "$0")/.."
# Error messages name source files. Without this they would carry the builder's own folders into a public file.
export RUSTFLAGS="--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=cargo --remap-path-prefix=$PWD=. --remap-path-prefix=$HOME=home -C target-feature=+simd128"
cargo build --profile web --target wasm32-unknown-unknown -p gnostic-bench --lib
out=web/bench
rm -rf "$out" && mkdir -p "$out/new"
wasm-bindgen --target web --no-typescript --remove-name-section --remove-producers-section --out-dir "$out/new" --out-name gnostic_bench \
  target/wasm32-unknown-unknown/web/gnostic_bench.wasm
cp -R apps/engine/web/page.js apps/engine/web/page.css apps/engine/web/scenes.js apps/engine/web/fonts "$out/new/"
v=$(cd "$out/new" && find . -type f | LC_ALL=C sort | xargs shasum -a 256 | shasum -a 256 | cut -c1-10)
mkdir "$out/v" && mv "$out/new" "$out/v/$v"
sed -E "s#(href|src)=\"(page\.|fonts/)#\1=\"v/$v/\2#g" apps/engine/web/index.html > "$out/index.html"
if grep -aq "$HOME" "$out/v/$v/gnostic_bench_bg.wasm"; then echo "The program still names $HOME."; exit 1; fi
echo "Built $out, version $v."
