# blockproto: prototype of the manual blocking editor, round 1 (2D)

A throwaway program to try the interaction of the planned Blocking editor
before anything is built into MurmelCraft (plan: "Manual mesh blocking
editor: requirements and plan", requirements BE-01 to BE-61; decision
card 17). None of this code goes into the product, and it is deleted when
the editor is built.

It is its own Cargo workspace: MurmelCraft's `Cargo.lock`, build and CI do
not see it. The block model, the file, the check and the edits are
KoflCraft's own crates (decision card 1), pinned to KoflCraft `main`
d349cf1. What it saves is a real `koflcraft.block-topology` 1.0 file that
`kofl mesh` grids.

## Run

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

## Tools and keys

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

## Checks

`./check.sh` runs format, clippy, the tests, the window tests (the window
driven by clicks, drags and keys; they need a GPU or Mesa lavapipe) and
builds both demo blockings. When `kofl` is found (`KOFL=/path/to/kofl`),
KoflCraft's block mesher grids them. `PICTURES=DIR ./check.sh` also writes
pictures of the window. CI does not run any of this: the prototype is
outside MurmelCraft's workspace on purpose.
