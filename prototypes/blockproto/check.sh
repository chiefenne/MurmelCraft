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
# other files), and with them the 3D blockings the tests build by hand.
pics="${PICTURES:-$out/pictures}"
step "window tests" env BLOCKPROTO_PICTURES="$pics" cargo test --locked -- --ignored --test-threads 1
step "demo blocking: airfoil" cargo run --locked --quiet -- demo airfoil "$out/airfoil/topo.json"
step "demo blocking: elbow" cargo run --locked --quiet -- demo elbow "$out/elbow/topo.json"
step "demo blocking 3D: duct" cargo run --locked --quiet -- demo3 duct "$out/duct/topo.json"
step "demo blocking 3D: pipe" cargo run --locked --quiet -- demo3 pipe "$out/pipe/topo.json"
step "demo blocking 3D: tee" cargo run --locked --quiet -- demo3 tee "$out/tee/topo.json"
# Round 4: an O-grid put into the duct, the pipe and the tee, and the tee
# built from one leg by a mirror.
for name in duct-ogrid pipe-ogrid tee-ogrid tee-mirror; do
  step "demo blocking 3D: $name" cargo run --locked --quiet -- demo3 "$name" "$out/$name/topo.json"
done
# Round 4, real size: every step timed on a made-up pipe of a million
# triangles; the table of times is $out/finepipe/timings.txt.
step "a million triangles, timed" cargo run --locked --quiet -- bench3 "$out/finepipe"
kofl="${KOFL:-$(command -v kofl)}"
# KoflCraft grids a blocking, then its report is read: a mesh with tangled
# cells, a grid that did not settle or a scaled Jacobian under 0.2 fails
# (KoflCraft writes such a mesh without an error).
mesh() {
  local name="$1" topo="$2" dir="$3" start=$SECONDS q r
  if "$kofl" mesh "$topo" "$dir" > "$out/step.log" 2>&1 \
    && q=$(cargo run --locked --quiet -- quality "$dir/report.json" 2>&1); then
    r="PASS $((SECONDS - start)) s   $q"
  else
    r="FAIL $((SECONDS - start)) s   $q"; tail -25 "$out/step.log"
  fi
  names+=("kofl mesh: $name"); results+=("$r")
}
if [ -n "$kofl" ]; then
  for name in airfoil elbow duct pipe tee duct-ogrid pipe-ogrid tee-ogrid tee-mirror finepipe; do
    mesh "$name" "$out/$name/topo.json" "$out/$name/mesh"
  done
  for name in duct-by-hand pipe-by-hand tee-by-hand pipe-ogrid-by-hand tee-ogrid-by-hand; do
    mesh "$name" "$pics/$name/topo.json" "$out/$name-mesh"
  done
else
  names+=("kofl mesh (all fifteen)"); results+=("SKIPPED: no kofl found, set KOFL")
fi
echo
fail=0
for i in "${!names[@]}"; do
  printf '%-32s %s\n' "${names[$i]}" "${results[$i]}"
  case "${results[$i]}" in FAIL*|SKIPPED*) fail=1 ;; esac
done
if [ "$fail" = 0 ]; then echo "ALL ${#names[@]} STEPS PASSED"; else echo "NOT ALL STEPS PASSED"; fi
[ -f "$out/finepipe/timings.txt" ] && { echo; cat "$out/finepipe/timings.txt"; }
[ -f "$pics/4-times-in-the-window.txt" ] && { echo; cat "$pics/4-times-in-the-window.txt"; }
echo "files: $out"
exit "$fail"
