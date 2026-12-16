#!/usr/bin/env bash
# run.sh — house-review's probes on the lean engine, from a build of build.sh (target/decide/): close-tabs against the
# native engine, the wasm and the wasm2js JavaScript; access-model against both builds. Each act is minted natively by
# canon-core (the build carries the engine alone). Writes only under target/.
set -euo pipefail
cd "$(dirname "$0")/.."
OUT=target/decide
NATIVE=target/probes
[ -f "$OUT/decide.wasm" ] && [ -f "$OUT/decide.js" ] || { echo "run.sh: build first (build.sh)" >&2; exit 3; }
mkdir -p "$NATIVE"
cargo build --quiet --locked --manifest-path ../Cargo.toml --features canon --target-dir "$NATIVE"
# The newest of each dependency this build wrote (one per crate here).
dep() { ls -t "$NATIVE"/debug/deps/lib"$1"-*.rlib | head -1; }
rustc --edition=2024 --extern eudoxia_community="$NATIVE/debug/libeudoxia_community.rlib" \
  --extern canon_core="$(dep canon_core)" --extern serde_json="$(dep serde_json)" \
  -L "dependency=$NATIVE/debug/deps" -o "$NATIVE/group-json" - <<'RUST'
use std::io::{self, BufRead};

/// Each line a group request (`group_json`), or `{"mint": {kind, ts_unix, actor}}`: that act as canon-core mints it.
fn main() -> io::Result<()> {
    for line in io::stdin().lock().lines() {
        let line = line?;
        let asked: serde_json::Value = serde_json::from_str(&line).unwrap_or_default();
        match asked.get("mint") {
            Some(m) => {
                let kind = serde_json::from_value(m["kind"].clone()).expect("a canon act");
                let actor = m["actor"].as_str().expect("an actor");
                let act = canon_core::Act::new(kind, m["ts_unix"].as_i64().expect("a time"), actor);
                println!("{}", serde_json::to_string(&act).expect("an act serializes"));
            }
            None => println!("{}", eudoxia_community::group::group_json(&line)),
        }
    }
    Ok(())
}
RUST
node probes/close-tabs.mjs "$NATIVE/group-json" "$OUT/decide.wasm" "$OUT/decide.js"
for build in "$OUT/decide.wasm" "$OUT/decide.js"; do
  node probes/access-model.mjs "$NATIVE/group-json" "$build"
done
