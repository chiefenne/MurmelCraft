#!/usr/bin/env bash
# The one check of the Blocking editor's stage M1 (see a blocking):
#   KOFL=/path/to/kofl tools/checks/blocking-m1.sh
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
step "engine: blocking, session files, defaults" cargo test --locked -p murmel-engine --lib
step "tools: block.* and the registry's checks" cargo test --locked -p murmel-tools --lib
step "render: blocking-tee picture" cargo test --locked -p murmel-render --test render -- blocking_tee
step "window: Blocking panel, F6, rock view" cargo test --locked -p murmel-app --bin murmelcraft -- blocking_panel f6_ the_rock
recipe() {
  local dir; dir=$(mktemp -d)
  cp test-fixtures/blocking/tee/* "$dir/"
  cat > "$dir/recipe.json" <<'JSON'
[
  {"tool": "block.open", "input": {"path": "topo.json"}},
  {"tool": "block.check", "input": {}},
  {"tool": "block.select", "input": {"items": ["block:1"]}},
  {"tool": "view.standard", "input": {"view": "iso"}},
  {"tool": "export.image", "input": {"path": "blocking.png", "scale": 2}},
  {"tool": "block.save", "input": {"path": "checked.json"}}
]
JSON
  local murmel="$PWD/target/debug/murmel"
  cargo build --locked -q -p murmel-cli && (cd "$dir" && "$murmel" run --script recipe.json > out.json) \
    && python3 -I -c 'import json,sys; d=json.load(open(sys.argv[1])); bad=[c["tool"] for c in d["calls"] if c["status"]!="finished"]; sys.exit(1 if bad or len(d["calls"])!=6 else 0)' "$dir/out.json" \
    && test -s "$dir/blocking.png" && test -s "$dir/checked.json"
}
step "recipe: check a block topology (murmel run)" recipe
if [ -n "${KOFL:-}" ]; then
  step "contract: kofl mesh grids a saved blocking" env KOFL="$KOFL" cargo test --locked -p murmel-tools --lib kofl_grids -- --ignored
else
  names+=("contract: kofl mesh grids a saved blocking"); results+=("SKIPPED: set KOFL")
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
