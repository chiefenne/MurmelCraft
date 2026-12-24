#!/usr/bin/env bash
# The one check of the Blocking editor's stage M3 (build):
#   KOFL=/path/to/kofl tools/checks/blocking-m3.sh
# KOFL is kofl of the pinned KoflCraft commit (Cargo.toml, mesh-blocking);
# without it the contract step is SKIPPED, never passed. The full test
# suite is left to CI. Prints ALL N STEPS PASSED, or which failed.
set -u
cd "$(dirname "$0")/../.."
names=(); results=()
step() {
  local name="$1"; shift
  local log; log=$(mktemp)
  local t0=$SECONDS
  if "$@" > "$log" 2>&1; then
    results+=("PASSED"); echo "PASSED  $name ($((SECONDS - t0)) s)"
  else
    results+=("FAILED"); echo "FAILED  $name ($((SECONDS - t0)) s)"; tail -40 "$log"
  fi
  names+=("$name"); rm -f "$log"
}
crates=(-p murmel-engine -p murmel-render -p murmel-tools -p murmel-app -p murmel-cli)
step "format" cargo fmt --all --check
step "clippy, warnings as errors" cargo clippy --locked "${crates[@]}" --all-targets -- -D warnings
step "engine: blocking (build: corners, section sweep, extrude, split, counts, delete; previews and pulls), session files, defaults" cargo test --locked -p murmel-engine --lib
step "tools: block.* (build commands follow the selection) and the registry's checks (keys, docs)" cargo test --locked -p murmel-tools --lib
step "render: blocking pictures (tee, corner marks by tie)" cargo test --locked -p murmel-render --test render -- blocking_
step "window: Blocking panel, corners and blocks built, swept, extruded, split, deleted, undone; strings" cargo test --locked -p murmel-app --bin murmelcraft -- blocking every_key_is_translated every_string_has_its_glyphs f6_ the_rock
recipe() {
  local dir; dir=$(mktemp -d)
  cp test-fixtures/blocking/tee/tee.stl "$dir/"
  cat > "$dir/recipe.json" <<'JSON'
[
  {"tool": "mesh.open", "input": {"path": "tee.stl"}},
  {"tool": "block.new", "input": {"path": "topo.json"}},
  {"tool": "block.section", "input": {"point": [-0.6, -0.25, 0.0]}},
  {"tool": "block.grow", "input": {"distance": -0.4}},
  {"tool": "block.extrude", "input": {"faces": [[0, 1, 2, 3]], "distance": 0.2}},
  {"tool": "block.set_count", "input": {"edge": [0, 1], "cells": 6}},
  {"tool": "block.check", "input": {}},
  {"tool": "block.save", "input": {}}
]
JSON
  local murmel="$PWD/target/debug/murmel"
  cargo build --locked -q -p murmel-cli && (cd "$dir" && "$murmel" run --script recipe.json > out.json) \
    && python3 -I -c '
import json, sys
d = json.load(open(sys.argv[1]))
bad = [c["tool"] for c in d["calls"] if c["status"] != "finished"]
check = d["calls"][6]["result"]
faces = check["koflcraft"]["boundary_block_faces"]
print(bad, faces, check.get("passed"))
sys.exit(1 if bad or len(d["calls"]) != 8 or not check.get("passed") or faces != {"open": 2, "wall": 8} else 0)
' "$dir/out.json"
}
step "recipe: block a duct (section swept, face extruded, cells set; murmel run)" recipe
if [ -n "${KOFL:-}" ]; then
  step "contract: kofl grids the editor's built, tied blockings (1.3)" env KOFL="$KOFL" cargo test --locked -p murmel-tools --lib kofl_ -- --ignored
else
  names+=("contract: kofl grids the editor's built, tied blockings (1.3)"); results+=("SKIPPED: set KOFL")
  echo "SKIPPED contract: set KOFL to kofl of the pinned KoflCraft commit"
fi
echo
fail=0; skip=0
for i in "${!names[@]}"; do
  echo "${results[$i]}  ${names[$i]}"
  case "${results[$i]}" in FAILED*) fail=1 ;; SKIPPED*) skip=1 ;; esac
done
n=${#names[@]}
if [ $fail = 0 ] && [ $skip = 0 ]; then echo "ALL $n STEPS PASSED"; exit 0; fi
[ $fail = 0 ] && { echo "NOT ALL STEPS RAN (skipped above)"; exit 2; }
echo "SOME STEPS FAILED"; exit 1
