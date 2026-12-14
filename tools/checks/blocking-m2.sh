#!/usr/bin/env bash
# The one check of the Blocking editor's stage M2 (corners):
#   KOFL=/path/to/kofl tools/checks/blocking-m2.sh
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
step "engine: blocking (corners, snaps, ties, inset, history), session files, defaults" cargo test --locked -p murmel-engine --lib
step "tools: block.* and the registry's checks (keys, docs)" cargo test --locked -p murmel-tools --lib
step "render: blocking pictures (tee, corner marks by tie)" cargo test --locked -p murmel-render --test render -- blocking_
step "window: Blocking panel, corners placed, dragged, welded, undone; strings" cargo test --locked -p murmel-app --bin murmelcraft -- blocking every_key_is_translated every_string_has_its_glyphs f6_ the_rock
recipe() {
  local dir; dir=$(mktemp -d)
  cp test-fixtures/blocking/tee/tee.stl "$dir/"
  cat > "$dir/recipe.json" <<'JSON'
[
  {"tool": "mesh.open", "input": {"path": "tee.stl"}},
  {"tool": "view.standard", "input": {"view": "iso"}},
  {"tool": "block.new", "input": {"path": "topo.json"}},
  {"tool": "block.add_vertex", "input": {"ndc": [0.0, 0.0]}},
  {"tool": "block.add_vertex", "input": {"point": [0.0, 0.0, 0.0]}},
  {"tool": "block.move_vertex", "input": {"vertex": 1, "by": [0.0, 0.0, 0.1]}},
  {"tool": "block.info", "input": {}},
  {"tool": "block.save", "input": {}}
]
JSON
  local murmel="$PWD/target/debug/murmel"
  cargo build --locked -q -p murmel-cli && (cd "$dir" && "$murmel" run --script recipe.json > out.json) \
    && python3 -I -c 'import json,sys; d=json.load(open(sys.argv[1])); bad=[c["tool"] for c in d["calls"] if c["status"]!="finished"]; print(bad); sys.exit(1 if bad or len(d["calls"])!=8 else 0)' "$dir/out.json" \
    && grep -q '"format_version": "1.1"' "$dir/topo.json" && grep -q '"ties"' "$dir/topo.json"
}
step "recipe: start a blocking on an STL, a corner tied by a click (murmel run)" recipe
if [ -n "${KOFL:-}" ]; then
  step "contract: kofl reads the editor's ties (1.1) and grids the file" env KOFL="$KOFL" cargo test --locked -p murmel-tools --lib kofl_ -- --ignored
else
  names+=("contract: kofl reads the editor's ties (1.1) and grids the file"); results+=("SKIPPED: set KOFL")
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
