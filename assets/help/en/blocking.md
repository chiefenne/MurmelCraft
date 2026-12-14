+++
covers = ["block.*", "window.blocking", "window.block_open", "window.block_save"]
related = ["prepare", "selection", "geometry", "defaults"]
chapter = "boundaries"
+++
Open a block topology of KoflCraft's block mesher and see its blocks inside the wall: edges in front drawn in full, edges behind the wall dimmed and dashed, the farthest edges faded, a halo about each edge so the front ones stand out. Pick corners, edges, faces and blocks, read the check, and save the file `kofl mesh` grids.

<!-- more -->

## Open and save

**Prepare ▸ Open blocking…** opens a `topo.json` (KoflCraft's `koflcraft.block-topology` 1.0). Its STL wall, beside it under the name the file gives, opens as the mesh and turns see-through, so the blocks inside show. Without an STL wall the blocking needs a mesh that is open already. **Prepare ▸ Save blocking** (or Save in the panel's foot row, or Ctrl + S while the panel is open) writes it back; a session file remembers the open blocking with its look. `kofl mesh topo.json out` grids it.

Building and changing blocks come in the next stages of the editor. This stage shows a blocking, lets you pick its parts and checks it.

## The Blocking panel

The panel opens on the right with the blocking.

- **Pick** limits what a click picks: Any (corners before edges before faces where they lie at one place), Corners, Edges, Faces or Blocks. What is in front wins the click. Shift + click adds to the selection or takes an item out of it; a click on nothing clears it.
- **Selection** shows what is picked: a corner's place, an edge's curve, cells and length, a face's blocks and patch, a block's corners, cells and issues.
- **Check** is KoflCraft's own check of the blocking, from the crate both programs share: the counts when it passes, else every issue, with the blocks it names. It warns and never takes anything back.
- **Look** sets the depth cues: hidden edges dimmed and dashed, shown, or off; the depth fade; the halos; the rock view, which turns the view a few degrees to and fro while the pointer rests in it; the wall's opacity and the widths. Right-click a value to keep it as your default.
- **Blocks** lists the blocks with their cells; a click selects one.
- **Save** and **Close blocking** are in the foot row.

## For scripts and assistants

`block.open` and `block.save` read and write the topology; `block.info` lists it with the selection; `block.check` gives the list and KoflCraft's own `block.check` answer; `block.select` takes ids (`corner:<n>`, `edge:<a>-<b>`, `face:<a>-<b>-<c>-<d>`, `block:<n>`, numbered as in the file from 0); `block.pick` picks under a point of the view; `block.filter` and `block.look` set what a click picks and the depth cues.
