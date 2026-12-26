+++
covers = ["surface.*"]
related = ["geometry", "slices", "iso"]
chapter = "results"
+++
Surface values paint the field shown on the domain's surface: every boundary patch, or the ones you choose, whatever the geometry's look.

<!-- more -->

## Add surface values

**Alt + U**, Results, Surface values, or Add surface values under the results in the model tree. The field shown goes on every patch; while another colour mode shows, the field shown last (or the file's first) comes back. Remove them, and the geometry has its earlier colours again.

## Which patches

Right-click the surface values in the tree and tick the patches to paint, or All patches. Each set of surface values keeps its patches; up to 8 sets.

## Wall values

Where the file has the field on the boundary itself (FoehnCraft writes wall temperature, y+, wall shear stress and heat flux there), each face shows that value. Elsewhere a face shows its wall cell's value, and the nodes' values between, in the field's style (flat, smooth, banded, contour lines) and on its colour bar.

## With the geometry

Surface values are a result: they stay while the geometry is see-through, its faint outline or hidden (G), and lie a hair outside its faces so the two never flicker. Flat clip planes and regions cut them as they cut slices. Right-click for their opacity.

## Large meshes

A mesh open as an overview holds its whole boundary and its fields, so surface values draw at once with nothing more to read.
