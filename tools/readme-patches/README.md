# The patch picking and SpaceMouse pictures of the README

`assets/readme/patch-picking.png` and `assets/readme/spacemouse.png` are
the whole window drawn with wgpu (lavapipe on Linux) by the window tests
`readme_patch_picking` and `readme_spacemouse`
(`crates/murmel-app/src/readme_pictures.rs`), at 1440 × 900 and
1440 × 960 points and two pixels per point, so the text stays sharp on a
Retina screen. The surface is KoflCraft's Manifold,
`test-fixtures/manifold/manifold.stl` in KoflCraft:

    export MURMEL_README_STL=/path/to/KoflCraft/test-fixtures/manifold/manifold.stl
    export MURMEL_README_OUT=$PWD/pictures      # an existing folder
    MURMEL_README_AT=0.33,0.51 \
      cargo test -p murmel-app readme_patch_picking -- --ignored
    MURMEL_README_RAW=0,0,0,40,0,-150 MURMEL_README_STEPS=4 \
      cargo test -p murmel-app readme_spacemouse -- --ignored

On Linux without a GPU: `sudo apt-get install mesa-vulkan-drivers`.

- **Patch picking**: Define patches, the inlet and outlet caps named with
  the Flat tool (`patch.select_plane`), the front-right-top view zoomed
  by `MURMEL_README_ZOOM` (0.7), then the Smooth tool and a click at
  `MURMEL_README_AT` (fractions of the viewport) on the inlet pipe; the
  name popup gets `MURMEL_README_NAME` (`pipe_wall`, so its role is
  Wall).
- **SpaceMouse**: the caps named, all the rest walls, coloured by patch,
  the SpaceMouse window moved below the menu bar, a device connected
  through the driver and `MURMEL_README_STEPS` states of the raw axes
  `MURMEL_README_RAW` sent by hand (no device is needed), the pointer
  over the model at `MURMEL_README_AT` (0.62, 0.55).

Each picture goes into the README only after the maintainer approved it
(as the slides of tools/readme-tour).
