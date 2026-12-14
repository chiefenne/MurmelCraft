# blockproto: prototype of the manual blocking editor (round 1: 2D, rounds 2 and 3: 3D)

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

Connecting separate blocks by a filling block and welding faces (round
3, below), O-grid insert, patches other than `wall`, STEP, spacing other
than even. The path of an edge on the wall is a stand-in (midpoints projected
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

## Round 3 (3D): connecting blocks

```sh
cd prototypes/blockproto
cargo run --release -- 3d --shape tee        # the built-in tee: a duct with a branch
cargo run --release -- demo3 tee out/tee/topo.json   # the tee blocked by the program
cargo run --release -- 3d --shape tee --open out/tee/topo.json
```

Round 3 is the same window with one more tool and four more helps. The
tee is its test case: three legs that meet in a junction, so blocks built
apart have to be joined.

| Key | What |
|---|---|
| B | Connect: click an outside face, then a second one. Two faces apart: a block bridges them, the corners paired with the least twist. Two faces that share an edge: a block fills the corner between them, and its two new corners settle on a sharp line, a line corner or the wall when one is near. The block shows while you point at the second face |
| Shift + click (Connect) | Weld: the first face is moved onto the second, and the two blocks share it |
| H | Shrink every block towards its middle, so that blocks that share a face stand apart and a missing block shows as a hole (slider in the panel) |
| G | Focus: all blocks but the selected one and the ones that share a face with it are drawn as thin ghosts |

In the panel:

- "inside the wall by": a new corner that lands on the wall is set inside
  the geometry by this distance, along the wall's normal. It is a free
  corner (ring mark). 0 puts it on the wall as before.
- "Selected corner at": the x, y and z of the selected corner as numbers
  to type or drag. The corner is tied to what lies exactly at the typed
  place (a line corner, a sharp line, the wall), else it is free.
- The work plane has its place along its normal as a number too.

A swept face (Section tool or Extrude across a duct) now stops where the
duct ends or branches: on the tee a sweep from either end of the main
duct stops at the junction, with its corners on the four corners of the
junction, and Connect bridges the junction.

## What round 3 leaves out

O-grid insert, copy and mirror, patches other than `wall`, STEP. Where
the cell counts of two connected faces differ, the first face's counts
are taken without asking. The wall tint is by face (a face whose corners and
middle lie on the wall), not yet by flood fill over the wall. The typed
coordinates have no window test: the test harness cannot type into a
number field by name yet, so only the model call behind them is tested.

## What round 3 found

- A sweep must know where a duct ends or branches. Marching the section
  on into a junction gives a skewed last face. The sweep now stops when
  the section opens or its size jumps by more than a fifth, and the
  bridge is the tool that crosses the junction.
- When some corners of a swept face snap to line corners, the whole face
  has to move with them. Snapping two of four corners alone leaves a
  twisted face.
- The default edge rule must not take a path on the wall that crosses a
  sharp line or runs round a branch mouth: such an edge between a corner
  on the top wall and one on the bottom wall folded a block, and
  KoflCraft's check refused it. Such an edge is straight by default now.
- The corner fill finds its two new corners by completing the
  parallelogram of the two faces, and they then settle on the nearest
  line or wall. On the tee that puts them on the sharp lines without a
  click.
- Welding a face is one edit on four corner pairs. Four single welds one
  after the other renumber the corners in between and weld the wrong
  ones.
- An edge hidden behind a face still wins a click over that face. In a
  full blocking the editor needs a filter (corners, edges, faces, blocks)
  or it has to prefer what is in front.
- Shrunk blocks need the hidden test of the real edge: drawn in towards
  the block's middle every edge lies behind the wall and would be dashed.
- Every number field needs a name for screen readers; the window tests
  refuse a field without one.

## Checks

`./check.sh` runs format, clippy, the tests, the window tests (both
windows driven by clicks, drags and keys; they need a GPU or Mesa
lavapipe) and builds the five demo blockings. When `kofl` is found
(`KOFL=/path/to/kofl`), KoflCraft's block mesher grids them and the three
3D blockings the window tests build by hand (17 steps in all). `PICTURES=DIR ./check.sh` keeps
the pictures of the windows there. CI does not run any of this: the
prototype is outside MurmelCraft's workspace on purpose.
