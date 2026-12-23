+++
covers = ["cutout.*"]
related = ["clip", "geometry", "slices"]
chapter = "display"
+++
Take a box, a sphere or a cylinder out of the geometry, so you look into the domain onto the results.

<!-- more -->

## Add a cutout

Geometry, Cutout, **Add a cutout** (**Alt + O**) puts a box about the middle of the mesh, half its size each way. Without a mesh it takes the middle of what is shown: a porous structure, added geometries, particles or parcels. Add a sphere or a cylinder from the same menu, or with the **Add cutout** button under the Geometry group in the tree. Up to eight cutouts cut together.

## What it cuts

A cutout takes away the geometries and leaves the results, so a slice or an iso-surface stays in view behind the hole. Right-click it in the tree and pick under **Cuts**: everything, the geometries, the results, or **Items…** to tick them one by one. **Keep only the inside** (invert) turns it around: what lies outside the shape goes.

The cut is open: the faces inside the shape are left out, with no cap, so you see into the cells. It is made on the GPU as the picture is drawn, so moving or resizing a cutout builds nothing again, and clicks pass through what it took away.

## Place it

The assistant tools set it exactly: `cutout.set` with `centre`, `size` (one number, or three: across, across and along the axis), `radius` and `length` for a sphere or a cylinder, and `axis` to turn a box or a cylinder. The Properties panel shows a selected cutout's centre, size and axis. Session files keep the cutouts.
