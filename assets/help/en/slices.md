+++
covers = ["slice.*", "window.slice_export"]
related = ["iso", "arrows", "clip"]
chapter = "results"
picture = "slices.png"
shot = "shots/slices.json"
+++
Slices cut through the mesh and show a field on the cut. Slice along X, Y or Z, along the view, as a single plane or a series of planes, and drag the handle to move it.

<!-- more -->

## Slices

- **Slice normal to X, Y or Z**, or **along the view direction**.
- **Add a slice** adds another.
- **A series of 5 through the mesh** spreads planes across it; **One plane instead of a series** goes back.
- **Show or hide**, **Remove the slice**, **Remove all slices**.

Right-click a slice's row (anywhere on it) or inside its dashed outline in the viewport for its menu:

- **Show handles** puts the drag handles on it, or hides them.
- Type or drag its **offset from the centre**, its **normal** (x, y, z) and, for a series, the **planes in the series** and their **spacing**.
- **Duplicate the slice** adds one on the same plane; **Show only this slice** switches the other results off.
- **Arrows on this slice** puts the vector arrows on it, or takes them off this slice only.
- **Streamlines from this slice** seeds a new set of streamlines on an even grid across it.
- **Export values to CSV…** writes a line per cell the slice cuts: the plane, the cell, the centre and area of its section, and every field's value in that cell.

A slice is coloured by the field shown. While you drag it, a preview grid shows the slice at once, and the exact cut follows.
