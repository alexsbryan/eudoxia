#!/usr/bin/env bash
# run.sh — house-review's probes on the lean engine, from a build of build.sh (target/decide/): close-tabs against the
# native engine, the wasm and the wasm2js JavaScript; access-model against both builds. Writes only under target/.
set -euo pipefail
cd "$(dirname "$0")/.."
OUT=target/decide
NATIVE=target/probes
[ -f "$OUT/decide.wasm" ] && [ -f "$OUT/decide.js" ] || { echo "run.sh: build first (build.sh)" >&2; exit 3; }
mkdir -p "$NATIVE"
cargo build --quiet --locked --manifest-path ../Cargo.toml --features canon --target-dir "$NATIVE"
rustc --edition=2024 --extern eudoxia_community="$NATIVE/debug/libeudoxia_community.rlib" \
  -L "dependency=$NATIVE/debug/deps" -o "$NATIVE/group-json" - <<'RUST'
use std::io::{self, BufRead};

fn main() -> io::Result<()> {
    for line in io::stdin().lock().lines() {
        println!("{}", eudoxia_community::group::group_json(&line?));
    }
    Ok(())
}
RUST
node probes/close-tabs.mjs "$NATIVE/group-json" "$OUT/decide.wasm" "$OUT/decide.js"
for build in "$OUT/decide.wasm" "$OUT/decide.js"; do
  node probes/access-model.mjs "$build"
done
