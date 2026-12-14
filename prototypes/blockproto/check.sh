#!/usr/bin/env bash
# One script, one PASS/FAIL table for the prototype (run in the cloud).
# KOFL=/path/to/kofl adds the runs of KoflCraft's block mesher.
cd "$(dirname "$0")" || exit 1
out="${TMPDIR:-/tmp}/blockproto-check-$$"
mkdir -p "$out"
names=(); results=()
step() {
  local name="$1"; shift
  local start=$SECONDS
  if "$@" > "$out/step.log" 2>&1; then r=PASS; else r=FAIL; tail -25 "$out/step.log"; fi
  names+=("$name"); results+=("$r $((SECONDS - start)) s")
}
step "format" cargo fmt --check
step "clippy, warnings as errors" cargo clippy --all-targets --locked -- -D warnings
step "tests" cargo test --locked
# The windows (2D and 3D) driven by clicks, drags and keys; needs a GPU or
# Mesa lavapipe. Pictures of the windows go to PICTURES (else beside the
# other files), and with them the three 3D blockings the tests build by hand.
pics="${PICTURES:-$out/pictures}"
step "window tests" env BLOCKPROTO_PICTURES="$pics" cargo test --locked -- --ignored --test-threads 1
step "demo blocking: airfoil" cargo run --locked --quiet -- demo airfoil "$out/airfoil/topo.json"
step "demo blocking: elbow" cargo run --locked --quiet -- demo elbow "$out/elbow/topo.json"
step "demo blocking 3D: duct" cargo run --locked --quiet -- demo3 duct "$out/duct/topo.json"
step "demo blocking 3D: pipe" cargo run --locked --quiet -- demo3 pipe "$out/pipe/topo.json"
step "demo blocking 3D: tee" cargo run --locked --quiet -- demo3 tee "$out/tee/topo.json"
kofl="${KOFL:-$(command -v kofl)}"
if [ -n "$kofl" ]; then
  for name in airfoil elbow duct pipe tee; do
    step "kofl mesh: $name" "$kofl" mesh "$out/$name/topo.json" "$out/$name/mesh"
  done
  for name in duct-by-hand pipe-by-hand tee-by-hand; do
    step "kofl mesh: $name" "$kofl" mesh "$pics/$name/topo.json" "$out/$name-mesh"
  done
else
  names+=("kofl mesh (all eight)"); results+=("SKIPPED: no kofl found, set KOFL")
fi
echo
fail=0
for i in "${!names[@]}"; do
  printf '%-32s %s\n' "${names[$i]}" "${results[$i]}"
  case "${results[$i]}" in FAIL*|SKIPPED*) fail=1 ;; esac
done
if [ "$fail" = 0 ]; then echo "ALL ${#names[@]} STEPS PASSED"; else echo "NOT ALL STEPS PASSED"; fi
echo "files: $out"
exit "$fail"
