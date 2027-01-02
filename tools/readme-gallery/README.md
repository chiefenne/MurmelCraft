# The gallery's pictures without a window

`make_gallery.py` makes the pictures in `assets/readme/gallery/` that show
no window, each from a list of the tool calls the window makes too:

```sh
cargo build --release -p murmel-cli
python3 tools/readme-gallery/make_gallery.py --data DATA --out OUT          # all
python3 tools/readme-gallery/make_gallery.py --data DATA --small materials  # a quick look at one
```

The ray-traced ones take minutes each on a processor, seconds on a graphics
card. New pictures go to the maintainer for approval before they ship.

`DATA` holds what the recipes read:

| In `DATA` | What it is |
|---|---|
| `test-fixtures` | a link to this repository's folder |
| `t-junction` | the finished downloads of [FoehnCraft's quick start](https://github.com/chiefenne/Foehncraft/blob/main/docs/quickstart.md), edition 1 (`run_fine/fields.vtkhdf`) |
| `finned-pipe-result.vtkhdf` | the result of [the finned pipe](../readme-finned-pipe/README.md) |
| `h2_bubble` | `foehn flow examples/cases/flow/hydrogen_bubble_shock.toml --out DATA/h2_bubble` in FoehnCraft |
| `splash` | FoehnCraft's SPH case of a water column on a block (spacing 0.02 m, 82,350 particles, a particle file every 0.04 s), run with `foehn call sph.run` |
| `tank.stl`, `block.stl` | the floor and the block of that case: `box_stl.py tank.stl -0.06,-0.06,-0.06,3.28,1.06,0` and `box_stl.py block.stl 0.6635,0.2985,0,0.8245,0.7015,0.161` |
| `hx/housing.stl`, `hx/tubes.stl`, `hx/plates.stl` | `test-fixtures/step/SHELL_TUBE_HX.step` opened and written by `patch.export_stl`, its bodies sorted into three files by `split_stl.py` |
| `elbows/0.stl` to `5.stl` | `test-fixtures/step/flanged_elbow.step` written the same way and copied in two rows by `row_of.py` |

The movies become animated WebP files with ffmpeg:

```sh
ffmpeg -ss 2 -t 13 -i OUT/ride.mp4 -vf "fps=10,scale=720:-1" -c:v libwebp_anim -q:v 55 -loop 0 ride.webp
ffmpeg -i OUT/splash-movie.mp4 -vf "tpad=stop_mode=clone:stop_duration=1" -c:v libwebp_anim -q:v 78 -loop 0 splash.webp
```

Not made here: the window pictures (fire, flow space, broken and repaired
surface, colour bar), which the window tests of their features drew, and
the water jet, the spray drops and the fire, whose made-up fields and skies
(Poly Haven, CC0) are described in [docs/liquid.md](../../docs/liquid.md)
and [docs/ray-tracing.md](../../docs/ray-tracing.md).

## The gallery's pages

An entry is written once, on its category page in `docs/gallery/`. The
gallery page shows all of them below its contents; after a change run

```sh
python3 tools/readme-gallery/make_pages.py
```
