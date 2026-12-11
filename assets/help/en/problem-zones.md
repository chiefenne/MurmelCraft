+++
covers = ["zone.*"]
related = ["feature-lines", "prepare", "undo"]
chapter = "boundaries"
+++
Where KoflCraft will have trouble with the surface, and what to do at each place. Red: the mesh stops there. Yellow: poor cells are likely, because wall layers end or thin out. Teal: a dead-end gap closed at its mouth by a cap, with an outline where the cap takes the gap away.

<!-- more -->

## What a zone is

A zone is a small feature the Small features step found (same number), as the crate shared with KoflCraft sees it:

- **Red, stops the mesh:** a gap thinner than three cells of the min size. The zone says which cell size would resolve it.
- **Yellow, poor cells likely:** a narrow ring (a chamfer or a seat) resolved with cells of its width, where the wall layers thin to 5 % of it at its lines; a gap narrower than a cell that is resolved, open at both ends or at the min size.
- **Decided:** a cap, or a feature you let go.

The colour lies on the triangles around the zone's place, and between the lines of a ring. The switch **Problem zones** in the panel (and in the command palette) shows or hides it in every step.

## The options of a zone

- **Cap:** a dead-end gap narrower than a cell is closed at its mouth by a flat wall before meshing. The cap is drawn as a preview, the gap it removes as an outline. The surface file keeps only the action, and `kofl mesh` caps again every run. A gap the crate cannot cap says why: open at both ends, the mouth too wide, too many points, or the cap would fold.
- **Let the mesh go over it:** the mesh no longer stops there.
- **Allow smaller cells:** the min size of the whole surface becomes what resolves the gap, and the proposal runs again. Give `kofl mesh` the same min size (`advanced.thickness.min_size`).
- **Back to automatic:** the rule decides again.
- **Resolve with a size of your own** and **Close it in the CAD** are shown, not yet active.

Each option is one undo step of the panel. After it the proposal runs again, so zone numbers can change.
