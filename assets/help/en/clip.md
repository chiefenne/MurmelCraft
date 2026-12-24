+++
covers = ["clip.*", "select.item:next_clip", "ui.clip_handle", "ui.clip"]
related = ["regions", "slices", "quality"]
chapter = "display"
picture = "clip.png"
shot = "shots/clip.json"
+++
Cut the mesh open with clip planes to see inside. Clip along X, Y or Z, along the view direction, or anywhere with the handles: drag the arrow to slide the plane and the arcs to tilt it.

<!-- more -->

## Clip planes

- **Clip normal to X, Y or Z**, or **along the view direction**. The same axis again turns the plane off (press X, then X again); another axis switches to it.
- **Add a clip plane** adds another; several planes cut together.
- **Flip the clip side** swaps the half that is cut away.
- **Crinkle cut** shows whole cells along the cut, so cell shapes stay visible. **Flat cut** cuts the cells in the plane.
- Drag the **arrow** to slide the plane, the **arcs** to tilt it. Alt with the arrow keys tilts it in 5° steps.
- **Turn the clip plane on or off**, **Remove the current clip plane**, **Remove all clip planes**.

Clip planes need no mesh: they also cut a porous structure, added geometries, particles and parcels shown alone.

While you drag, the GPU shows the cut at once, and the exact cut follows.

## What a plane cuts

Each plane cuts everything unless you say otherwise. Right-click it in the tree and pick under **Cuts**: everything, the geometries (the case's and those added), the results (slices, iso-surfaces, surface values, arrows, streamlines, parcels and devices), or **Items…** to tick them one by one. The small tag beside a plane that does not cut everything names what it cuts; click it to go on to the next. A plane that cuts only the geometries lets you look into the domain while the slices stay whole. Arrows on a slice are cut as the slice they stand on.
