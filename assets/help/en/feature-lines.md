+++
covers = ["edge.*", "feature.*", "window.feature_*"]
related = ["prepare", "patches", "undo"]
chapter = "boundaries"
+++
The lines where the surface turns sharply, and the places smaller than the cells there. Keep a line and the mesh follows it; relax it and the mesh may cross it. A small feature either stops the mesh, is resolved with smaller cells, or the mesh goes over it.

<!-- more -->

## The Edges step

- **Find lines turning more than** (10 to 90°, right-click to save it as your default). While the slider moves the lines follow it; when you let go the lines are found again at that angle and proposed again, as one undo step.
- **Cell size** and **Min size**: the proposal depends on the cell size the mesh will have. The min size is the smallest cell in gaps; left empty it is a sixth of the cell size. **Propose for this cell size** (or Auto) marks every line keep or relax; **Find lines only** finds them without a proposal.
- **The classes**: keep (thick, amber), relax (thin, grey, dashed), unmarked (thin, blue) and loose ends (red rings where a line stops on a smooth surface). Each has an eye.
- **Picking**: click a line, Shift + click adds, Ctrl (Cmd) + click takes away, a drag draws a box of lines (Shift adds, Ctrl or Cmd takes away). The line under the pointer is outlined and its tip says its class, length, how much the surface turns there, and why the rule chose it.
- **Keep** (K), **Relax** (Shift + K) and **Automatic** (U) mark the selected lines. A mark you set stays when the proposal runs again; Automatic gives the line back to the rule. Borders of the surface and between two patches are always kept.

After a mark the proposal runs again, so the numbers of the lines can change.

## The Small features step

One list: the features that stop the mesh first, then the smallest against the cell size. Each row has the number, kind, size and the cell size there, and what happens to it:

- **The mesh will stop here.** The warning names the cell size that would resolve it (a third of its size).
- **Resolved with cells of …**, or **The mesh goes over it**.

**Go to** flies the view to it (J and Shift + J go to the next and the previous). **Let the mesh go over it** relaxes it by hand; **Back to automatic** gives it back to the rule. A feature relaxed by hand stays relaxed when the proposal runs again, as long as one of the same kind is found at the same place.

## Saved in the surface file

**Save** writes the lines, their marks and reasons, the cell size and the small features into the surface file (version 1.1), which KoflCraft reads.

## For scripts and assistants

`edge.detect` finds the lines (`strong_deg`); `edge.propose` proposes for `cell_size` (and `min_size`); `edge.set` marks `lines` (or the `selected` ones) `keep`, `relax` or `auto`; `edge.list` lists every line with its reason and the small features; `feature.small` takes `relax` or `auto` lists of feature numbers; `feature.go` frames a feature. `edge.preview`, `edge.hover`, `edge.select` and `edge.show` are what the window uses for the slider, the tip, the picking and the eyes.
