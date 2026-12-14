# blockproto: prototype of the manual blocking editor (round 1: 2D, round 2: 3D)

A throwaway program to try the interaction of the planned Blocking editor
before anything is built into MurmelCraft (plan: "Manual mesh blocking
editor: requirements and plan", requirements BE-01 to BE-61; decision
card 17). None of this code goes into the product, and it is deleted when
the editor is built.

It is its own Cargo workspace: MurmelCraft's `Cargo.lock`, build and CI do
not see it. The block model, the file, the check and the edits are
KoflCraft's own crates (decision card 1), pinned to KoflCraft `main`
d349cf1. The 3D window stands on MurmelCraft's engine and renderer
(decision card 17). What it saves is a real `koflcraft.block-topology` 1.0 file that
`kofl mesh` grids.

## Round 1 (2D): run

```sh
cd prototypes/blockproto
cargo run --release                      # the built-in airfoil
cargo run --release -- --shape elbow     # the built-in duct bend
cargo run --release -- shapes shapes     # write the made-up shapes as files
cargo run --release -- shapes/naca2412.dat
cargo run --release -- shapes/elbow-flat.stl            # outline of a flat STL
cargo run --release -- shapes/elbow-duct.stl --cut z=0.25   # cut of an STL
cargo run --release -- --open blockproto-out/topo.json --shape airfoil
```

Save writes `blockproto-out/topo.json` (or `--out FILE`) and, beside it,
`topo.ties.json` with what the file format 1.0 cannot hold yet: the tie of
every corner and the way of every edge. Then:

```sh
kofl mesh blockproto-out/topo.json blockproto-out/mesh
```

## Round 1: tools and keys

| Key | What |
|---|---|
| Q | Quad: click four corners in any order; a click on a block's corner shares it, so four such clicks fill a gap between blocks |
| V | Select and move: click a corner, an edge or a block; drag a corner (one on a curve slides on it); drop it on another corner to weld |
| E | Extrude: drag an outer edge away from its block; ends on a curve stay on it, so a block grows along its walls, square to them at the pointer |
| S | Split: point at an edge, the cut runs through its chain; click |
| Tab | The way of the edge under the pointer: other way round the curve, straight, default rule; a way that would fold a block is passed over |
| + and - | Cell count of the selected edge's chain |
| Delete | Remove the selected block; in the quad tool, take back the last corner |
| Alt | No snapping while held; a dragged corner leaves its curve |
| C, H, B, G | Edge colour mode, shrink blocks, tint blocks, grid picture |
| F | Fit the view |
| Cmd/Ctrl + Z, Shift + Z, S | Undo, redo, save |
| Scroll, drag | Zoom about the pointer; drag on empty space (or right drag) pans |

A marker under the pointer names what a click would snap to. The shape of
a corner tells its tie: square fixed on a corner of a curve, diamond
sliding on the curve, dot on a point of the curve, ring free.

## What round 1 leaves out

Cell counts only per chain, even spacing; the grid picture is a quick
transfinite interpolation, not KoflCraft's grid; patches are named by rule
(`wall` where an edge follows a curve, `open` elsewhere); no must-pass
points yet (they come with the 3D rounds); no O-grid insert.

## Round 2 (3D): run

```sh
cd prototypes/blockproto
cargo run --release -- 3d                    # the built-in duct bend (sharp lines)
cargo run --release -- 3d --shape pipe       # the built-in round pipe bend
cargo run --release -- 3d some-walls.stl     # your own STL (walls only, open ends)
cargo run --release -- demo3 duct out/duct/topo.json   # the duct blocked by the program
cargo run --release -- demo3 pipe out/pipe/topo.json   # the pipe with a core and four blocks
cargo run --release -- 3d --shape pipe --open out/pipe/topo.json
```

The geometry is drawn by MurmelCraft's own engine and renderer (see-through
at 35 %, decision card 13), the view is MurmelCraft's camera with your
mouse bindings (on a Mac: Cmd + drag orbits, a plain drag pans, scroll
zooms). A drag that starts on a corner or a face belongs to the tool,
every other drag to the view. Save (Cmd/Ctrl + S) writes `topo.json`, the
STL and `topo.ties.json` to `blockproto-out/` (or `--out FILE`), and
`kofl mesh blockproto-out/topo.json blockproto-out/mesh` grids it.

## Round 2: the four ways to build a block (decision card 9)

| Way | How |
|---|---|
| Corner by corner | Corners tool (Q): click four corners of a face, then four more; any order, the view may be turned in between |
| Wall quad and pull | Corners tool: click four corners on the wall, then drag the face: it is pulled off the wall along the wall's normals |
| Extrude a face | Extrude tool (E): drag an outside face of a block. Across a duct the face is swept along it and its corners stay on their lines and on the wall. Shift: the whole front of faces at once. Alt: moved straight, as it is |
| Section and sweep | Section tool (X): point at the wall of a duct, the section through that point shows; click takes it as a face, a drag sweeps it along the duct |

## Round 2: tools and keys

| Key | What |
|---|---|
| Q, X, E | Corners, Section, Extrude (above) |
| V | Move: drag a corner; one on a sharp line slides on it, one on the wall slides on the wall; Alt lifts it off (or ties a free one); drop it on another corner to weld |
| S | Split: click an edge, its chain of blocks is split at the nearest cell border |
| Tab | The way of the edge under the pointer: straight, on the wall, along the line, default rule; a way that would fold a block is passed over |
| Shift + click on an edge | A must-pass point of that edge (Move tool); Delete removes it from the selected edge |
| P | Work plane through the point under the pointer; it cuts the geometry open (MurmelCraft's clip plane) and a click inside the cut lands on the plane, a click by its outline on the wall. X, Y, Z and Flip in the panel, arrow up and down step it (Shift: fine) |
| Ctrl + click | The wall only, no snapping to lines and corners |
| + and - | Cell count of the selected edge's chain |
| Delete | Take back the last clicked corner; remove the selected block |
| C | Edge colours: by what the edge is tied to, per block, one colour, by chain with cell counts |
| R | Rock the view while held; it also rocks when the pointer rests (switch in the panel) |
| F | Fit the view |
| Esc | Drop the clicked corners and the selection |
| Cmd/Ctrl + Z, Shift + Z, S | Undo, redo, save |

A new corner snaps, in this order, to a corner of a sharp line, a corner
of a block, a corner of a triangle (decision card 7), a sharp line, else
it lies on the wall. Of two targets at one place of the screen the one in
front wins. The mark of a corner tells its tie: square on a corner of a
line, diamond sliding on a line, triangle on a triangle's corner, dot on
the wall, ring free.

Depth cues (decision card 14), each with a switch in the panel: an edge
behind a wall is dimmed and dashed, far edges are fainter and thinner, a
near edge keeps a dark halo clear of far ones, and the rock view.

## What round 2 leaves out

Connecting separate blocks by a filling block and welding fronts (round
3), O-grid insert, patches other than `wall`, STEP, spacing other than
even. The path of an edge on the wall is a stand-in (midpoints projected
and shortened), not yet the edge-flip method of Sharp and Crane. The saved
file is format 1.0: ties and ways are in the file beside it.

## What round 2 found

- KoflCraft does not take an STL wall as flat triangles: it curves them
  (Phong tessellation, creases above 30 degrees as arcs). A corner on the
  flat triangle is off KoflCraft's wall by the sag and is refused. The
  prototype puts corners on KoflCraft's own surface model when it saves;
  the editor must use that model from the start (shared crate).
- On a crease between a curved and a flat side KoflCraft's corner check
  takes one of two equally near triangles and can refuse a corner that
  lies on its own crease arc. The prototype steps aside by a hair; the
  check needs to know creases.
- Two snap targets at one place of the screen (the near and the far arc of
  a rim seen edge-on) need the depth to tell them apart: the front one
  wins, and a sharp line in front beats a triangle corner behind it.
- A corner on the far side cannot be clicked through the wall: turn the
  view or use the work plane.
- The pointer is read against the face's normal in space, not against its
  picture: the picture of a normal that runs past the eye is useless.
- A swept face needs the section of the duct at every step, and snapping
  to rims at the end, or the last block misses the outlet by a little.

## Checks

`./check.sh` runs format, clippy, the tests, the window tests (both
windows driven by clicks, drags and keys; they need a GPU or Mesa
lavapipe) and builds the four demo blockings. When `kofl` is found
(`KOFL=/path/to/kofl`), KoflCraft's block mesher grids them and the two 3D
blockings the window tests build by hand. `PICTURES=DIR ./check.sh` keeps
the pictures of the windows there. CI does not run any of this: the
prototype is outside MurmelCraft's workspace on purpose.
