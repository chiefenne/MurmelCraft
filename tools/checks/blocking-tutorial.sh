#!/usr/bin/env bash
# The one check of the blocking tutorial (docs/blocking-tutorial.md):
#   KOFL=/path/to/kofl tools/checks/blocking-tutorial.sh
# Walks the tutorial in the window test, draws its pictures (needs a GPU
# or lavapipe) and grids the tee built by hand in lesson 3 with kofl of
# the pinned KoflCraft commit (Cargo.toml, mesh-blocking); without KOFL
# that step is SKIPPED, never passed. Prints ALL N STEPS PASSED.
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
out=$(mktemp -d)
step "format" cargo fmt --all --check
step "clippy, warnings as errors (tools, app)" cargo clippy --locked -p murmel-tools -p murmel-app --all-targets -- -D warnings
step "tools: the command table (Backspace deletes in the editor), keys.md, menus" cargo test --locked -p murmel-tools --lib commands
step "window: the tutorial walked as written, and the editor's other window tests" cargo test --locked -p murmel-app --bin murmelcraft -- blocking every_key_is_translated
step "window: the tutorial's pictures" env MURMEL_TUTORIAL_OUT="$out" cargo test --locked -p murmel-app --bin murmelcraft blocking_tutorial_pictures -- --ignored
step "every picture the tutorial names exists" bash -c '
  for f in $(grep -o "images/blocking-tutorial/[a-z0-9-]*\.png" docs/blocking-tutorial.md); do
    test -s "docs/$f" || { echo "missing docs/$f"; exit 1; }
  done'
if [ -n "${KOFL:-}" ]; then
  step "contract: kofl grids the tee built by hand in lesson 3" bash -c '
    d=$(mktemp -d) && cp "$1/tee-by-hand.json" "$d/topo.json" && cp test-fixtures/blocking/tee/tee.stl "$d/" \
    && "$KOFL" mesh "$d/topo.json" "$d/mesh"' _ "$out"
else
  names+=("contract: kofl grids the tee built by hand in lesson 3"); results+=("SKIPPED: set KOFL")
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
