# Blocking editor tutorial

A hands-on walk through everything the Blocking editor can do today
(stages M1 to M4: see, corners, build, connect), on the made-up tee in
`test-fixtures/blocking/tee`. It takes about half an hour. Keys are given
for a Mac first; on Linux and Windows read Ctrl for Cmd and Alt for
Option.

Every step below is checked as written by the window test
`blocking_tutorial_works_as_written` (`crates/murmel-app/src/a11y_tests.rs`):
the menu entries, the keys, the clicks and drags, the messages quoted and
the counts of blocks and corners. The pictures come from the same walk
(`blocking_tutorial_pictures`, see [Making the pictures](#making-the-pictures)).
The reference of every tool is the help page
[Blocking editor](../assets/help/en/blocking.md); section 6b of
[the guide](guide.md) lists the tools for scripts.

## 0. Start the right program

The window titled **Blocking prototype, rounds 2 to 4 (3D)**, with a tool
list (Corners, Section, Extrude, Connect, Blocks, Split, Move) on the
right and no menu bar, is the throwaway prototype in
`prototypes/blockproto`. It is not the editor and has no Prepare menu.
Close it.

The editor is part of MurmelCraft itself. Until it goes to main it lives
on the branch `dev-integration`:

```sh
cd ~/path/to/MurmelCraft          # the repository root, not prototypes/blockproto
git fetch origin
git checkout dev-integration
git pull --ff-only
cargo build --release
./target/release/murmelcraft
```

`cargo run --release -p murmel-app` does the same in one line. The window
has a menu bar: File, Edit, View, Display, Geometry, Results, **Prepare**,
Tools, Window, Help.

Copy the tee to a folder of your own, so the repository's copy stays as
it is:

```sh
mkdir -p ~/blocking-tutorial/tee ~/blocking-tutorial/new
cp test-fixtures/blocking/tee/tee.stl test-fixtures/blocking/tee/topo.json ~/blocking-tutorial/tee/
cp test-fixtures/blocking/tee/tee.stl ~/blocking-tutorial/new/
```

`tee/` gets the finished blocking of five blocks; `new/` gets only the
wall, for building from scratch in lessons 2 and 3.

**The tee.** A square duct (0.5 × 0.5) along x from −1 to 1, with a
branch along +y up to 1.25. Its three ends are open. Its walls meet in
sharp lines, which the editor snaps to.

### Keys and mouse on a Mac

| What | Mac | Linux, Windows |
|---|---|---|
| Turn the view | Cmd + drag | drag (three-button preset) |
| Move the view | drag where no tool takes it (empty space, or the Select tool) | middle drag, Shift + drag |
| Zoom | scroll or pinch; Cmd + right drag | scroll |
| Fit the view | F | F |
| Home view (the iso view of the pictures) | Home (fn + ← on a laptop keyboard) | Home |
| Undo, redo in the blocking | Cmd + Z, Cmd + Shift + Z | Ctrl + Z, Ctrl + Shift + Z |
| Delete the selected blocks or corners | delete | Delete |
| Save the blocking | Cmd + S | Ctrl + S |
| Corner on the wall only (no lines) | Cmd + click | Ctrl + click |
| Free corner (no snap), or lift a dragged corner off | Option + click / drag | Alt + click / drag |
| Add to the selection, weld (Connect) | Shift + click | Shift + click |

The mouse bindings are the Apple preset, the default on a Mac
(Settings, the gear at the top right, ▸ Mouse navigation changes them). The editor's own keys work only while
the Blocking panel is open, and there they win over MurmelCraft's other
keys:

| Key | Tool |
|---|---|
| Q | Corners: place corners, pick the corners of the next block |
| X | Section: the section of the duct under the pointer; drag sweeps it |
| E | Extrude: drag an outside face into a block |
| B | Connect: two faces, a bridge, a corner fill, a gap fill or a weld |
| S | Split: cut a chain of blocks |
| V | Move: drag a corner; drop it on another to weld |
| Esc | forget the corners or the face picked so far; again: back to Select |

With the panel open, X is the Section tool, not the clip plane along x;
Y, Z and Option + C still set a clip plane.

## Lesson 1. Open a blocking and look at it (M1)

1. Click **Prepare** in the menu bar. Its last five entries are the
   editor's: **New blocking…**, **Open blocking…**, **Blocking panel**,
   **Save blocking**, **Close blocking**. The last three are grey until a
   blocking is open.

   ![The Prepare menu](images/blocking-tutorial/01-prepare-menu.png)

2. Choose **Open blocking…** and pick `~/blocking-tutorial/tee/topo.json`.
   Its wall `tee.stl` (named in the file) opens as the mesh and turns see-through,
   and the **Blocking** panel opens on the right. Its first line reads
   **topo.json · 5 blocks · 24 corners**; **Check** reads **Passed: …**.
3. Press Home, then F. Edges in front of the wall are drawn in full,
   those behind it dimmed and dashed, far ones fainter, each with a halo.
   Leave the pointer still in the view for 2.5 s: the view rocks a few
   degrees to and fro, so you see what lies in front. Move the pointer and
   it stops.

   ![The tee opened](images/blocking-tutorial/02-the-tee-opened.png)

4. Under **Pick**, click **Blocks**, then click the middle of the tee:
   the block under the pointer is selected and **Selection** shows its
   corners and cells. Shift + click adds another; a click on empty space clears. With
   **Any**, a click picks corners before edges before faces.

   ![A block picked](images/blocking-tutorial/03-a-block-picked.png)

5. Try **Look**: Hidden edges (Dimmed and dashed, Shown, Off), Depth fade,
   Halos, Rock view, Wall opacity, Edge width, Corner size. Right-click a
   value to keep it as your default.
6. Click **Close blocking** in the panel's foot row.

## Lesson 2. Place, move and weld corners (M2)

1. **File ▸ Import ▸ STL surface…** and pick `~/blocking-tutorial/new/tee.stl`.
2. **Prepare ▸ New blocking…** and save as `~/blocking-tutorial/new/topo.json`
   (the dialog starts in the STL's folder). The file is written at once,
   with the STL as its surface `wall`; the panel opens with no blocks.
   Press Home and F.
3. Press **Q** (Corners). Move the pointer over the wall: a marker shows
   where a click would land and names it (**Wall: tied to it**, **Sharp
   line 3: tied to it**, **Corner of sharp lines: fixed there**,
   **Triangle corner: fixed there**, **Corner 0** for an existing
   corner). Snapping reaches 8 pixels.

   ![The corner marker](images/blocking-tutorial/04-the-corner-marker.png)

4. Click on the wall: a corner is placed and tied to what the marker
   named. Its mark shows the tie: a dot on the wall, a diamond on a line,
   a triangle on a fixed point, a square when free; hollow while it is in
   no block.
5. Option + click elsewhere on the wall: a second corner, free (no
   snap). Cmd + click would tie it to the wall only, never to a line.
6. Press **V** (Move). Drag the second corner onto the first and let go:
   it is welded to it, so one corner is left. The drag and the weld are
   one step. A tied corner slides along what it is tied to while dragged;
   Option lifts it off.
7. Press Cmd + Z three times: the weld, the free corner and the first
   corner go again, and the blocking is empty. Cmd + Shift + Z would walk
   forward. The view's own undo is not touched.

Also in the panel: **Corners** lists every corner with its tie; with one
selected you can type x, y and z, **Add corner** places one at typed
coordinates, **Free it** unties it, **Weld** puts the first of two selected
onto the second. **Inside the wall by** places clicked corners that far
inside the duct instead of on the wall. A clip plane that cuts (Y, Z or
Option + C) is the **work plane**: clicks land on it, inside the volume.

## Lesson 3. Build the tee from scratch (M3)

Go on in the empty blocking of lesson 2, in the Home view (Home, then F).
A face can be clicked only where it looks at you: where a step needs a
face on the far side, the step turns the view first.

1. **Sweep a section.** Press **X** (Section). Point at the front wall of
   the left arm, about halfway between the junction and the open end:
   the squared section of the duct under the pointer shows, its four
   corners on the duct's sharp lines.

   ![The section under the pointer](images/blocking-tutorial/05-the-section-under-the-pointer.png)

   Press, drag left to the open end and let go there (not past it, see
   [Known issues](#known-issues)). The section is swept along the duct
   into a block. A click without a drag only places the four corners.
2. **Extrude to the junction.** Press **E** (Extrude). Press on the
   block's inner end face (the one towards the junction) and drag right,
   past the junction. The face grows along the duct into a block, and
   the sweep stops where the branch begins.

   ![The left arm grown to the junction](images/blocking-tutorial/06-the-left-arm-grown-to-the-junction.png)

3. **Extrude straight across the junction.** Still with **E**, hold
   Option, press on the new block's inner end face and drag right to the
   far side of the branch. With Option the face moves straight along its
   normal instead of along the duct: the junction block.
4. **Extrude along the right arm.** Without Option, press on the
   junction's right face and drag right to the open end: the right arm.

   ![The junction and the right arm](images/blocking-tutorial/07-the-junction-and-the-right-arm.png)

5. **Extrude up the branch.** The junction's back face (where the branch
   starts) looks away from you: choose **View ▸ Standard views ▸ Back left
   top**. With **E**, press on that face and drag up the branch to its
   open end.

   ![The branch extruded](images/blocking-tutorial/08-the-branch-extruded.png)

6. **Split.** Press Home, then **S** (Split). Point at the top front edge
   of the left arm's end block: the cut through its whole chain of blocks
   shows at the nearest cell border. Click: the block is cut in two.

   ![A cut shown before the click](images/blocking-tutorial/09-a-cut-shown-before-the-click.png)

7. **Delete and undo.** Press Esc (back to Select), click the branch block
   (Pick ▸ Blocks, or its row in the panel's **Blocks** list) and press
   delete: the block goes, its corners stay. Cmd + Z brings it back.
8. **Cells.** Click an edge along the left arm (Pick ▸ Edges helps). The
   panel shows **Cells along the chain** with − and +: click **+** and
   every block on that chain gets one cell more along it. A new block
   takes its cells from its neighbours, else from **Cells of a new
   block** (8).
9. **Save.** Press Home. **Check** reads **Passed: 2816 cells, 8 chains
   of edges.** Press Cmd + S (or Save in the foot row, or Prepare ▸ Save
   blocking).

   ![The tee built by hand](images/blocking-tutorial/10-the-tee-built-by-hand.png)

Faces of new blocks on the wall go to the wall's patch (`wall`), the
others (the three open ends) to the patch `open`.

**Grid it** with KoflCraft's mesher, built from KoflCraft's `integration`
branch (the shared crate is not on its main yet):

```sh
kofl mesh ~/blocking-tutorial/new/topo.json ~/blocking-tutorial/new/mesh
```

In the cloud check this blocking gridded in under a second: 2816
hexahedra, least scaled Jacobian 1.0. `mesh/foehncraft.vtkhdf` opens in
MurmelCraft with File ▸ Open….

## Lesson 4. Connect, weld and build from corners (M3, M4)

1. **Prepare ▸ Open blocking…** `~/blocking-tutorial/tee/topo.json`
   again. Home, F.
2. In the panel's **Blocks** list click **Block 2: 6 × 6 × 6 cells** (the
   junction) and press delete. Four blocks are left around the gap.
3. **First face.** Press **B** (Connect). Click the left arm's end face
   at the gap: it is outlined and the panel says **First face: …**. Esc
   would forget it. (This gap is open at its front and bottom, where the
   wall is, so the panel does not offer to fill it; see Gap fill below.)

   ![The first face picked](images/blocking-tutorial/11-the-first-face-picked.png)

4. **Corner fill.** Point at the branch's bottom face (it shares an edge
   with the first face): the block in their corner shows before the
   click. Click: it is built, its two far corners settled on the wall's
   lines. Cmd + Z.

   ![A corner fill shown before the click](images/blocking-tutorial/12-a-corner-fill-shown-before-the-click.png)

5. **Weld.** Click the left arm's end face again, then Shift + click the
   branch's bottom face: the first face is welded onto the second, the
   two blocks share it, and the status line says **Welded: 2 corners
   went.** Cmd + Z.

   ![The face welded](images/blocking-tutorial/13-the-face-welded.png)

6. **Bridge.** Press Esc, click the left arm's end face, then choose
   **View ▸ Standard views ▸ Front left top**: now the right arm's end
   face looks at you (the first face stays picked). Point at it: the
   block between the two faces shows. Click: the junction is bridged on
   the corners that were there. Cmd + Z.

   ![A bridge shown before the click](images/blocking-tutorial/14-a-bridge-shown-before-the-click.png)

7. **A block from eight corners.** Press Home, then turn the view a
   little with Cmd + drag: in the Home view two corners of the gap lie
   exactly behind each other. Press **Q** (Corners). Click the four
   corners of the left arm's end face: a click within 8 pixels of a
   corner picks it (it is numbered, and the panel reads **Next block: 4
   of 8 corners**), wherever it lies.

   ![Four corners picked](images/blocking-tutorial/15-four-corners-picked.png)

   Click the four corners of the right arm's end face: the eighth click
   builds the junction again, and the check passes. A click on the wall
   instead of a corner places a new corner there (lesson 2), so a block
   can also be built on new corners; with four corners picked, a drag
   pulls their face into a block.

**Gap fill** needs a gap closed on all sides: all twelve of its edges
are already edges of blocks, as when a block is missing from the middle
of a 3 × 3 layer of blocks. Then the first click on a face of it says
**A closed gap lies behind it: click it again to fill it.**, and a second
click on the same face fills it. The tee has no such gap.

A connection the crate cannot build (faces that share only a corner, a
weld that would flatten a block) shows its reason under the pointer
before the click, and nothing happens.

## Known issues

Found while checking this tutorial (15 December 2026); the steps above
go around them.

- **A sweep dragged past an open end runs past it.** Let go at the end.
  Dragged past it, the block reaches beyond the wall (by up to a fifth of
  the duct's length here); Cmd + Z and drag again.
- **Extrude grows some faces backwards.** Dragging an arm's inner end
  face towards the junction from the right arm's side built a block
  inside its own block. Use the steps above (extrude away from the
  blocks you have), or Cmd + Z.
- **A drag never says where its sweep stopped.** The status line's "The
  sweep stopped where the duct ends." comes only from the typed tools,
  not from a drag.
- **The panel says Ctrl and Alt on a Mac** ("Ctrl: the wall only. Alt:
  no snap, a free corner."): there they are Cmd and Option.
- **The wall's own tip** (Face 36 · tee) shows over a preview when the
  pointer rests for half a second; move the pointer a little.
- **A face that looks away cannot be clicked.** Turn the view (Cmd +
  drag, or View ▸ Standard views) until it looks at you. A corner can be
  clicked wherever it lies.

## What is not built yet

These parts of the design come with the next stages (plan
*Manual mesh blocking editor*, tab *Final design*; the requirements are
in [requirements.md](requirements.md#3-blocking-editor), column Stage).
Some of them are in the prototype window, which is why they are missing
from the editor.

| Stage | What it brings | In the prototype as |
|---|---|---|
| M5 Edges | edges find their way on the wall by the rule; a way per edge with Tab; must-pass points | Tab on an edge, "Edges" |
| M6 Overview | six edge colour modes (C), face panes, the wall coloured by block, focus (G), shrink (H), the held rock key (R), the section view, block quality | "Display" |
| M7 Counts and grid | spacing laws and a target cell size, grid preview with quality numbers, patch names taken from the surface | |
| M8 2D | blocking a plane cut, an outline or a curve file with quads | the 2D round (`blockproto` without `3d`) |
| M9 Snap all again | a saved blocking put on a changed geometry | |
| M10 Blocks | O-grid insert, mirror at the work plane, copy by a vector or turned (O) | "Blocks (O)" |

Not planned for version 1: a STEP wall (it waits for the shared STEP
crate; BLOCKING003 says so), an STL's patch map, running `kofl mesh`
from the window, a second view.

## Making the pictures

```sh
MURMEL_TUTORIAL_OUT=/tmp/tutorial cargo test -p murmel-app --bin murmelcraft \
  blocking_tutorial_pictures -- --ignored
cp /tmp/tutorial/*.png docs/images/blocking-tutorial/
```

It needs a GPU or Mesa's lavapipe (`mesa-vulkan-drivers`). The pictures
are drawn on Linux, so the status line names the three-button mouse. The same run
writes `tee-by-hand.json`, the blocking of lesson 3, which
`tools/checks/blocking-tutorial.sh` grids with `kofl mesh` when `KOFL`
names kofl of the pinned KoflCraft commit.
