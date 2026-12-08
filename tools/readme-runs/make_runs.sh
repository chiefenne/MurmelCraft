#!/usr/bin/env bash
# The three FoehnCraft runs of the Run monitor's README picture: the
# lid-driven cavity at Re = 100 (FoehnCraft's cavity_re100_columns.toml) on
# 32 x 32, 48 x 48 and 64 x 64 cells, a table row every iteration.
#
#   tools/readme-runs/make_runs.sh /path/to/Foehncraft /tmp/runs
#
# Writes OUT/output/cavity-N (the whole output) and OUT/log/cavity-N (only
# its flow.log, so the Run monitor reads the log's table with the probe and
# extremes columns instead of the CSV tables).
set -euo pipefail
FC=${1:?FoehnCraft checkout}
OUT=${2:?output folder}
mkdir -p "$OUT"
cd "$OUT"
(cd "$FC" && cargo build --release -p foehncraft-cli)
for n in 32 48 64; do
  sed -e "s/cells = \[64, 64, 1\]/cells = [$n, $n, 1]/" \
      -e 's/require_convergence = true/require_convergence = false/' \
      -e '/cell.2000.pressure/d' \
      "$FC/examples/cases/flow/cavity_re100_columns.toml" > "cavity-$n.toml"
  "$FC/target/release/foehn" flow "cavity-$n.toml" --quiet --threads 1 \
      --set solver.log_every=1 --set log.header_every=0
  mkdir -p "log/cavity-$n"
  cp "output/cavity-$n/flow.log" "log/cavity-$n/"
done
