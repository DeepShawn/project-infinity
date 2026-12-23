#!/usr/bin/env bash
# Fetches the exact tools the web build needs into target/tools, and prints how to use them:
# standard output is only NAME=VALUE lines, everything else goes to standard error.
set -euo pipefail
cd "$(dirname "$0")/.."
BINDGEN=0.2.130
BINARYEN=version_125
mkdir -p target/tools && cd target/tools
get() { curl -fsSL --retry 4 --retry-all-errors -o "$2" "$1"; }
if [ ! -x wasm-bindgen ]; then
  base=https://github.com/wasm-bindgen/wasm-bindgen/releases/download/$BINDGEN/wasm-bindgen-$BINDGEN-x86_64-unknown-linux-musl.tar.gz
  get "$base" wbg.tar.gz && get "$base.sha256sum" wbg.sum
  echo "$(cut -d' ' -f1 wbg.sum)  wbg.tar.gz" | sha256sum -c - >&2
  tar xzf wbg.tar.gz --strip-components=1 --wildcards '*/wasm-bindgen'
fi
if [ ! -x binaryen/bin/wasm-opt ]; then
  base=https://github.com/WebAssembly/binaryen/releases/download/$BINARYEN/binaryen-$BINARYEN-x86_64-linux.tar.gz
  get "$base" byn.tar.gz && get "$base.sha256" byn.sum
  echo "$(cut -d' ' -f1 byn.sum)  byn.tar.gz" | sha256sum -c - >&2
  mkdir -p binaryen && tar xzf byn.tar.gz -C binaryen --strip-components=1
fi
echo "WASM_BINDGEN=$PWD/wasm-bindgen"
echo "WASM_OPT=$PWD/binaryen/bin/wasm-opt"
