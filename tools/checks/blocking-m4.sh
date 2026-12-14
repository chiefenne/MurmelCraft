#!/usr/bin/env bash
# The one check of the Blocking editor's stage M4 (connect):
#   KOFL=/path/to/kofl tools/checks/blocking-m4.sh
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
step "engine: blocking (connect: corner fill, bridge, closed gap, face weld, previews; and M1-M3), session files, defaults" cargo test --locked -p murmel-engine --lib
step "tools: block.* (connect commands follow the selection) and the registry's checks (keys, docs)" cargo test --locked -p murmel-tools --lib
step "window: Blocking panel, Connect (B, two clicks, Esc, Shift weld, undo) and M1-M3; strings" cargo test --locked -p murmel-app --bin murmelcraft -- blocking every_key_is_translated every_string_has_its_glyphs f6_ the_rock
recipe() {
  local dir; dir=$(mktemp -d)
  cp test-fixtures/blocking/tee/tee.stl test-fixtures/blocking/tee/topo.json "$dir/"
  cat > "$dir/recipe.json" <<'JSON'
[
  {"tool": "block.open", "input": {"path": "topo.json"}},
  {"tool": "block.remove_block", "input": {"blocks": [2]}},
  {"tool": "block.connect", "input": {"faces": [[1, 3, 5, 7], [7, 5, 13, 15]]}},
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
connect = d["calls"][2]["result"]["connect"]
check = d["calls"][3]["result"]
print(bad, connect["action"], connect["built"]["corners"], check.get("passed"))
sys.exit(1 if bad or len(d["calls"]) != 5 or connect["action"] != "corner" or connect["built"]["corners"] or not check.get("passed") else 0)
' "$dir/out.json"
}
step "recipe: the tee's junction filled again from its two faces (murmel run)" recipe
if [ -n "${KOFL:-}" ]; then
  step "contract: kofl grids the editor's connected blockings (corner fill, bridge) and M2-M3's" env KOFL="$KOFL" cargo test --locked -p murmel-tools --lib kofl_ -- --ignored
else
  names+=("contract: kofl grids the editor's connected blockings (corner fill, bridge) and M2-M3's"); results+=("SKIPPED: set KOFL")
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
