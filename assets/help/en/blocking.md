+++
covers = ["block.*", "window.blocking", "window.block_new", "window.block_open", "window.block_save"]
related = ["prepare", "selection", "geometry", "defaults"]
chapter = "boundaries"
+++
Open a block topology of KoflCraft's block mesher, or start a new one, and see its blocks inside the wall: edges in front drawn in full, edges behind the wall dimmed and dashed, the farthest edges faded, a halo about each edge so the front ones stand out. Place corners on the wall or the work plane, move and weld them, type their coordinates, pick corners, edges, faces and blocks, read the check, and save the file `kofl mesh` grids.

<!-- more -->

## Open and save

**Prepare ▸ New blocking…** starts an empty blocking on the open geometry and writes it at once to the file you name. **Prepare ▸ Open blocking…** opens a `topo.json` (KoflCraft's `koflcraft.block-topology` 1.0 or 1.1). Its STL wall, beside it under the name the file gives, opens as the mesh and turns see-through, so the blocks inside show. Without an STL wall the blocking needs a mesh that is open already. **Prepare ▸ Save blocking** (or Save in the panel's foot row, or Ctrl + S while the panel is open) writes it back; a session file remembers the open blocking with its look. `kofl mesh topo.json out` grids it.

A file is written as 1.1 while a corner is tied to the wall, a line or a point, else as 1.0, so older builds of KoflCraft read it. Building blocks from the corners comes with the next stage of the editor.

## Corners

The tool row at the top of the panel has three tools; their keys work while the panel is open and win there over the other keys of MurmelCraft.

- **Select** picks with a click (below).
- **Corners** (Q) places a corner where the click lands. A marker under the pointer names the place first: a corner within 8 pixels (the click picks it and places none), the **work plane**, else the **wall** under the pointer. On the wall a corner snaps, within 8 pixels, to a **corner of sharp lines**, a **triangle corner**, a **sharp line**, else it lies on the wall; it is tied to what it snapped to, so it stays there. Ctrl takes the wall only; Alt snaps to nothing and places a free corner where the pointer meets the wall. The work plane is the clip plane that cuts now: it cuts the geometry open and a click lands on it, so corners go inside the volume.
- **Move** (V) drags a corner. A tied corner slides on what it is tied to: on the wall under the pointer, along its line, or from one fixed point of its kind to the next; Alt lifts it off and frees it. A free corner stays in the work plane when it lies on it, else it moves in the plane across the view. Dropped on another corner it is welded to it: that corner takes its place in every block, edge and face, and faces the weld brings together become shared. The drag and the weld are one step.

Esc goes back to Select. **Inside the wall by** (under the tools) puts a corner clicked on the wall that far inside it, along the wall's normal to the side where the wall comes again (the inside of a duct); the corner is free there. 0 places corners on the wall. Right-click the value to keep it as your default.

The wall is KoflCraft's own: the curved surface its grid lies on, with its sharp lines numbered as KoflCraft's check lists them, from the crate both programs share. A new blocking on an STL names the STL as its surface `wall`.

**Corners** in the panel lists every corner with its coordinates and its tie, and says which are in no block yet; a click selects one. The selected corner's x, y and z can be typed or dragged, and a new corner can be placed at typed coordinates (Add corner). Remove takes away the selected corners that no block, edge or face uses; with two corners selected, Weld puts the first onto the second. A tied corner can be freed. Delete removes the selected corners from the keyboard.

Every edit is the shared crate's, and the check runs after each one: it warns and never takes an edit back. The check also lists every tied corner that lies off what it is tied to (moved by typed coordinates, say), and hints when a corner tied to the wall lies on a sharp line. **Undo** and **Redo** in the foot row (Ctrl + Z and Ctrl + Shift + Z while the panel is open) walk the blocking's own history: one drag is one step. Corner marks show the tie by their shape: a square is free, a dot on the wall, a diamond on a line, a triangle on a fixed point; a corner in no block yet is hollow.

## The Blocking panel

The panel opens on the right with the blocking.

- **Pick** limits what a click picks: Any (corners before edges before faces where they lie at one place), Corners, Edges, Faces or Blocks. What is in front wins the click. Shift + click adds to the selection or takes an item out of it; a click on nothing clears it.
- **Selection** shows what is picked: a corner's place, an edge's curve, cells and length, a face's blocks and patch, a block's corners, cells and issues.
- **Check** is KoflCraft's own check of the blocking, from the crate both programs share: the counts when it passes, else every issue, with the blocks it names; below it the tie check's warnings. It warns and never takes anything back.
- **Look** sets the depth cues: hidden edges dimmed and dashed, shown, or off; the depth fade; the halos; the rock view, which turns the view a few degrees to and fro while the pointer rests in it; the wall's opacity and the widths. Right-click a value to keep it as your default.
- **Blocks** lists the blocks with their cells; a click selects one.
- **Undo**, **Redo**, **Save** and **Close blocking** are in the foot row.

## For scripts and assistants

`block.open` and `block.save` read and write the topology; `block.info` lists it with the selection; `block.check` gives the list and KoflCraft's own `block.check` answer; `block.select` takes ids (`corner:<n>`, `edge:<a>-<b>`, `face:<a>-<b>-<c>-<d>`, `block:<n>`, numbered as in the file from 0); `block.pick` picks under a point of the view; `block.filter` and `block.look` set what a click picks and the depth cues. `block.new` starts an empty blocking; `block.add_vertex` (a typed point or a click), `block.move_vertex` (typed, by a vector or dragged), `block.remove_vertex`, `block.weld_vertices` and `block.set_tie` edit it through the crate KoflCraft shares, as KoflCraft's tools of the same names do; `block.undo` and `block.redo` walk its history, and `journal.group` makes the calls of one gesture one step. `block.tool` sets the tool the pointer works with and `block.hover` tells what a click at a point would land on. A click's `snap` is `all`, `wall` (Ctrl) or `none` (Alt); a drag's `lift` (Alt) frees the corner; `block.look` sets the `inset`.
