# The Run monitor picture of the README

`assets/readme/run-monitor.png` is the whole window drawn with wgpu
(lavapipe on Linux) by the ignored window test `readme_run_monitor`
(`crates/murmel-app/src/readme_pictures.rs`), at 1440 × 900 points and
two pixels per point, so the text stays sharp on a Retina screen.

The runs are real FoehnCraft output: the lid-driven cavity at Re = 100 on
32 × 32, 48 × 48 and 64 × 64 cells, each converged to 1e-8, made by
`make_runs.sh` (FoehnCraft 1.7.0). The Run monitor reads each run's
`flow.log`, whose table has the probe and extremes columns of the case's
`[log] columns`; the field behind the window is the 64 × 64 run's
`fields.vtkhdf`, coloured by the velocity magnitude.

    tools/readme-runs/make_runs.sh /path/to/Foehncraft /tmp/runs
    R=/tmp/runs/log
    export MURMEL_README_OUT=$PWD/pictures          # an existing folder
    export MURMEL_README_RUNS="$R/cavity-32=32 × 32 cells;$R/cavity-48=48 × 48 cells;$R/cavity-64=64 × 64 cells"
    export MURMEL_README_PLOT='{"plots":[{"traces":[{"column":"ResM","side":"left"},{"column":"Umax","side":"right"}],"left":{"log":true}},{"traces":[{"column":"Ux","side":"left"},{"column":"Pmin","side":"right"}]}],"x":"index"}'
    export MURMEL_README_MESH=/tmp/runs/output/cavity-64/fields.vtkhdf
    export MURMEL_README_FIELD=velocity MURMEL_README_MODE=shaded
    export MURMEL_README_ZOOM=2.6 MURMEL_README_PAN=396,0
    export MURMEL_README_RECT=20,112,960,884
    cargo test -p murmel-app readme_run_monitor -- --ignored

On Linux without a GPU: `sudo apt-get install mesa-vulkan-drivers`.

The other settings: `MURMEL_README_THEME=light` for the light theme,
`MURMEL_README_AT=x,y` (points) puts the pointer over the plots for the
crosshair and the values under it, `MURMEL_README_NAME` names the PNG
(`run-monitor.png`), `MURMEL_README_VIEW` the standard view (`top`).

The picture goes into the README only after the maintainer approved it
(as the slides of tools/readme-tour).
