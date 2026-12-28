#!/bin/sh
# Builds the module for the page twice, with and without SIMD, into dist/. Needs only Rust with wasm32-unknown-unknown.
set -e
cd "$(dirname "$0")"
export PATH="$HOME/.cargo/bin:$PATH"
here=$(pwd)
one() { # name, more flags
  RUSTFLAGS="--remap-path-prefix=$here=core --remap-path-prefix=$HOME=home -C link-arg=--compress-relocations -C link-arg=--strip-all -C link-arg=-O3 $2" cargo rustc --lib --crate-type cdylib --offline -q --profile page --target wasm32-unknown-unknown --target-dir "target/$1"
  mkdir -p dist
  cp "target/$1/wasm32-unknown-unknown/page/knownfile_core.wasm" "dist/$1.wasm"
}
one simd "-C target-feature=+simd128"
one plain ""
wc -c dist/*.wasm
