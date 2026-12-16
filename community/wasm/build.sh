#!/usr/bin/env bash
# build.sh — lend::house::decide, the lean group engine and canon's own calls for wasm32, then plain JavaScript through
# wasm2js, for a page that may run no WebAssembly (svrngs scripts/trust_floor.txt, a carried app's policy); then every conformance vector
# through both.
#
#   community/wasm/build.sh            build into community/wasm/target/decide/: decide.wasm, decide.js, call.mjs
#
# Needs Rust 1.95.0 with wasm32-unknown-unknown, binaryen 133 (wasm-opt, wasm2js) and node 24 or later.
set -euo pipefail
cd "$(dirname "$0")"
OUT=target/decide
for t in wasm-opt wasm2js node; do command -v "$t" >/dev/null || { echo "build.sh: $t is not on PATH" >&2; exit 3; }; done
# The same bytes from any checkout. Cargo names a path dependency outside this workspace (the community crate, the
# kernel) by its absolute path, and that name reaches every symbol and so the module's layout; rustc writes source
# paths into panic locations. So the build reads this checkout through one fixed path, a link held for the build's
# length, and every path is written from its root, never from where the checkout, Cargo's home or Rust happen to be.
ROOT=$(cd ../.. && pwd -P)
LINK=${EUDOXIA_BUILD_LINK:-/tmp/eudoxia-decide-build}
until mkdir "$LINK.lock" 2>/dev/null; do sleep 1; done
trap 'rm -f "$LINK"; rmdir "$LINK.lock"' EXIT
ln -sfn "$ROOT" "$LINK"
CARGO_ROOT=$(cd "${CARGO_HOME:-$HOME/.cargo}" && pwd -P)
SYSROOT=$(rustc --print sysroot)
export RUSTFLAGS="--remap-path-prefix=$LINK=/eudoxia --remap-path-prefix=$CARGO_ROOT=/cargo --remap-path-prefix=$SYSROOT=/rust"
export CARGO_TARGET_DIR="$ROOT/community/wasm/target"
cargo build --quiet --locked --release --target wasm32-unknown-unknown --manifest-path "$LINK/community/wasm/Cargo.toml"
mkdir -p "$OUT"
WASM=$CARGO_TARGET_DIR/wasm32-unknown-unknown/release/eudoxia_decide.wasm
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
(cd "$OUT" && shasum -a 256 decide.wasm decide.js call.mjs)
