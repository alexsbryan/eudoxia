#!/usr/bin/env bash
# build.sh — lend::house::decide and canon's own calls for wasm32, then plain JavaScript through wasm2js, for a page
# that may run no WebAssembly (svrngs scripts/trust_floor.txt, a carried app's policy); then every conformance vector
# through both.
#
#   community/wasm/build.sh            build into community/wasm/target/decide/: decide.wasm, decide.js, call.mjs
#
# Needs Rust 1.95.0 with wasm32-unknown-unknown, binaryen 133 (wasm-opt, wasm2js) and node 24 or later.
set -euo pipefail
cd "$(dirname "$0")"
OUT=target/decide
for t in wasm-opt wasm2js node; do command -v "$t" >/dev/null || { echo "build.sh: $t is not on PATH" >&2; exit 3; }; done
cargo build --quiet --locked --release --target wasm32-unknown-unknown
mkdir -p "$OUT"
WASM=target/wasm32-unknown-unknown/release/eudoxia_decide.wasm
# wasm2js reads MVP wasm; Rust 1.95 writes bulk memory, sign extension and saturating float-to-int: lowered first.
wasm-opt "$WASM" --enable-bulk-memory --enable-sign-ext --enable-nontrapping-float-to-int \
  --enable-mutable-globals --enable-multivalue --enable-reference-types \
  --llvm-memory-copy-fill-lowering --signext-lowering --llvm-nontrapping-fptoint-lowering \
  -o "$OUT/decide.wasm"
wasm-opt "$OUT/decide.wasm" --mvp-features -o /dev/null
wasm2js -O "$OUT/decide.wasm" -o "$OUT/decide.js"
if grep -q 'WebAssembly\|eval(\|new Function' "$OUT/decide.js"; then
  echo "build.sh: decide.js names WebAssembly or eval; a page that may run none could not run it" >&2; exit 1
fi
cp call.mjs "$OUT/call.mjs"
node conformance.mjs "$OUT/decide.wasm"
node conformance.mjs "$OUT/decide.js"
(cd "$OUT" && shasum -a 256 decide.js call.mjs)
