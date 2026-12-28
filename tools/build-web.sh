#!/usr/bin/env bash
# Compiles the engine for the browser: target/web → platforms/web/src/wasm and public/wasm.
# Needs the wasm32 target, wasm-bindgen 0.2.130 and binaryen's wasm-opt (WASM_BINDGEN, WASM_OPT).
set -euo pipefail
cd "$(dirname "$0")/.."
BINDGEN=${WASM_BINDGEN:-wasm-bindgen}
OPT=${WASM_OPT:-wasm-opt}
FAST=${FAST:-}
PROFILE=${PROFILE:-web}
OUT=platforms/web/src/wasm
cargo build --locked --quiet --profile "$PROFILE" --target wasm32-unknown-unknown -p inf-web -p inf-worklet
DIR=target/wasm32-unknown-unknown/$PROFILE
mkdir -p "$OUT" platforms/web/public/wasm
"$BINDGEN" --target web --omit-default-module-path --no-typescript --out-dir "$OUT" --out-name infinity "$DIR/inf_web.wasm"
"$BINDGEN" --target web --omit-default-module-path --out-dir target/web-types --out-name infinity "$DIR/inf_web.wasm"
cp target/web-types/infinity.d.ts "$OUT/"
FLAGS=(--enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext --enable-mutable-globals --enable-reference-types --enable-multivalue --strip-debug --strip-producers)
if [ -n "$FAST" ]; then
  cp "$DIR/inf_worklet.wasm" platforms/web/public/wasm/audio.wasm
else
  "$OPT" -Oz "${FLAGS[@]}" "$OUT/infinity_bg.wasm" -o "$OUT/opt.wasm" && mv "$OUT/opt.wasm" "$OUT/infinity_bg.wasm"
  "$OPT" -O3 "${FLAGS[@]}" "$DIR/inf_worklet.wasm" -o platforms/web/public/wasm/audio.wasm
fi
for file in "$OUT/infinity_bg.wasm" platforms/web/public/wasm/audio.wasm; do
    printf '%s %s\n' "$(wc -c < "$file")" "$file"
done
