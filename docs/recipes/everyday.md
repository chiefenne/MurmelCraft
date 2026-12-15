# Everyday work

Part of the [Recipes](../recipes.md). Each recipe is a script: save it as
a `.json` file and run

```sh
murmel run --script recipe.json
```

The calls run in one headless session, in order, and stop at the first
failure; each prints its result. The same list works from an assistant
over MCP, one call at a time ([mcp.md](../mcp.md)). Change the paths to
your files. Each script was run on the test fixtures of this repository
when it was written.

| Recipe |
|---|
| [A picture of a result, the same every run](#result-picture) |
| [Name the patches of an STL for KoflCraft](#name-stl-patches) |
| [Look into a large result through a region](#large-result) |
| [Compare two solver runs and keep the numbers](#compare-runs) |
| [Check a block topology for KoflCraft and see it](#check-blocking) |
| [Start a blocking on an STL: corners tied to the wall](#blocking-corners) |
| [Block a duct: a section swept along it, a face extruded](#blocking-build) |
| [Connect blocks: a corner filled, arms bridged, a face welded](#blocking-connect) |

---

<a id="result-picture"></a>
## A picture of a result, the same every run

Speed on a mid slice with in-plane arrows, and the vortex cores as a Q
iso-surface, written as a PNG at twice the viewport size.

```json
[
  {"tool": "mesh.open", "input": {"path": "run/fields.vtkhdf"}},
  {"tool": "field.derive", "input": {"quantity": "q-criterion"}},
  {"tool": "display.color_by", "input": {"by": "field", "field": "speed"}},
  {"tool": "iso.set", "input": {"field": "q_criterion", "value": 0.0}},
  {"tool": "slice.set", "input": {"axis": "z"}},
  {"tool": "arrows.set", "input": {"in_plane": true}},
  {"tool": "view.standard", "input": {"view": "iso"}},
  {"tool": "export.image", "input": {"path": "speed-and-vortices.png", "scale": 2}}
]
```

`export.image` needs a GPU, or Mesa lavapipe on a Linux server
(`mesa-vulkan-drivers`). Use a positive Q value to show only the stronger
vortices; `field.style` sets the colour map and range. Add
`{"tool": "export.movie", "input": {"motion": "orbit", "path": "turn.mp4"}}`
for a turning movie (MP4 needs `ffmpeg`, a `.gif` does not).

<a id="name-stl-patches"></a>
## Name the patches of an STL for KoflCraft

An STL of a pipe: the two caps become inlet and outlet, the rest the wall.
The result is the surface file and an STL with one named solid per patch
plus KoflCraft's patch map beside it.

```json
[
  {"tool": "mesh.open", "input": {"path": "pipe.stl"}},
  {"tool": "patch.clear", "input": {"all": true}},
  {"tool": "patch.select_plane", "input": {"seed": {"point": [0, 0, 0]}, "name": "inlet", "role": "inlet"}},
  {"tool": "patch.select_plane", "input": {"seed": {"point": [2, 0, 0]}, "name": "outlet", "role": "outlet"}},
  {"tool": "patch.rest", "input": {"name": "wall", "role": "wall"}},
  {"tool": "patch.list", "input": {}},
  {"tool": "patch.save", "input": {"path": "pipe.vtkhdf"}},
  {"tool": "patch.export_stl", "input": {"path": "pipe_named.stl"}}
]
```

A seed point is any point on or near the face you mean (the nearest facet
counts). `patch.clear` starts from nothing; leave it out to keep the named
solids of the STL. For a curved wall in one go use `patch.grow` (the
window's Smooth tool) with a seed on the wall. Then mesh it:
`kofl mesh pipe_named.stl out --patches pipe_named.patches.json`. In the
window the same is Boundaries ▸ Define patches (Shift + B)
([patches.md](../patches.md)).

<a id="large-result"></a>
## Look into a large result through a region

Convert once to a blocked file, open it as an overview, slice the whole
domain, then read only the cells of a box and work there.

```json
[
  {"tool": "blocks.make", "input": {"mesh": "big/fields.vtkhdf", "out": "big/fields.blocked.vtkhdf"}},
  {"tool": "mesh.open", "input": {"path": "big/fields.blocked.vtkhdf", "mode": "overview"}},
  {"tool": "display.color_by", "input": {"by": "field", "field": "pressure"}},
  {"tool": "slice.set", "input": {"axis": "z"}},
  {"tool": "region.set", "input": {"new": true, "shape": "box", "center": [1.0, 1.0, 0.5], "size": [1.0, 1.0, 1.0]}},
  {"tool": "field.derive", "input": {"quantity": "q-criterion"}},
  {"tool": "probe.add", "input": {"at": {"point": [1.0, 1.0, 0.5]}}},
  {"tool": "session.save", "input": {"path": "big/look.murmel"}}
]
```

Skip `blocks.make` for KoflCraft and FoehnCraft files, which are blocked
already. `mode: overview` asks for the overview whatever the memory;
leave it out to let the memory budget decide. On the overview, derived
fields are refused until the region has read its cells (see the
[guide's matrix B](../guide.md#b-large-meshes-whole-overview-overview-with-a-region)).
The session file opens the same view in the window.

<a id="compare-runs"></a>
## Compare two solver runs and keep the numbers

Two FoehnCraft runs of the same case on different meshes, their residuals
in one plot, written as CSV for a spreadsheet and as SVG for a report.

```json
[
  {"tool": "runs.open", "input": {"path": "cavity-32"}},
  {"tool": "runs.open", "input": {"path": "cavity-48"}},
  {"tool": "runs.export", "input": {"path": "residuals.csv"}},
  {"tool": "runs.export", "input": {"path": "residuals.svg"}}
]
```

A run is an output folder, one of its CSV tables or its `flow.log`; no
mesh is needed. `runs.plot` chooses the columns, axes and log scales;
`runs.open`'s result lists every table and column. In the window: File ▸
Open run… and Shift + L.

<a id="check-blocking"></a>
## Check a block topology for KoflCraft and see it

A `topo.json` of KoflCraft's block mesher with its STL wall beside it:
the check of the crate both programs share, one block lit, a picture,
and the file saved for `kofl mesh`.

```json
[
  {"tool": "block.open", "input": {"path": "topo.json"}},
  {"tool": "block.check", "input": {}},
  {"tool": "block.select", "input": {"items": ["block:1"]}},
  {"tool": "view.standard", "input": {"view": "iso"}},
  {"tool": "export.image", "input": {"path": "blocking.png", "scale": 2}},
  {"tool": "block.save", "input": {"path": "checked.json"}}
]
```

Paths are read from the folder `murmel run` starts in. `block.check`
answers with the panel's list and KoflCraft's own `block.check` answer
(cells, chains, boundary faces). The picture shows the block edges over
the see-through wall: those behind it dimmed and dashed. Then grid it:
`kofl mesh checked.json out`. In the window the same is Prepare ▸ Open
blocking… ([help](../../assets/help/en/blocking.md)).

<a id="blocking-corners"></a>
## Start a blocking on an STL: corners tied to the wall

An empty blocking on the open STL, written at once: one corner snapped
and tied where a click lands on the wall (the point of the view, -1..1
each way), one free corner typed, a corner moved, then saved as format
1.1 for `kofl mesh`.

```json
[
  {"tool": "mesh.open", "input": {"path": "duct.stl"}},
  {"tool": "view.standard", "input": {"view": "iso"}},
  {"tool": "block.new", "input": {"path": "topo.json"}},
  {"tool": "block.add_vertex", "input": {"ndc": [0.1, 0.2]}},
  {"tool": "block.add_vertex", "input": {"point": [0.0, 0.0, 0.0]}},
  {"tool": "block.move_vertex", "input": {"vertex": 1, "by": [0.0, 0.0, 0.1]}},
  {"tool": "block.info", "input": {}},
  {"tool": "block.save", "input": {}}
]
```

`block.hover` with the same `ndc` tells first what the click would land
on. `"snap": "wall"` ties to the wall only, `"snap": "none"` places a
free corner; `block.look` with `inset` puts clicked corners inside the
wall. `block.undo` takes the last edit back.

<a id="blocking-build"></a>
## Block a duct: a section swept along it, a face extruded

On the STL of a duct: the squared section at a point of its wall (four
corners tied to the duct's sharp lines), swept along the duct into a
block, its first face extruded the other way, the cells across set, then
checked and saved for `kofl mesh`.

```json
[
  {"tool": "mesh.open", "input": {"path": "duct.stl"}},
  {"tool": "block.new", "input": {"path": "topo.json"}},
  {"tool": "block.section", "input": {"point": [-0.6, -0.25, 0.0]}},
  {"tool": "block.grow", "input": {"distance": -0.4}},
  {"tool": "block.extrude", "input": {"faces": [[0, 1, 2, 3]], "distance": 0.2}},
  {"tool": "block.set_count", "input": {"edge": [0, 1], "cells": 6}},
  {"tool": "block.check", "input": {}},
  {"tool": "block.save", "input": {}}
]
```

`block.section` places the four corners (numbered 0 to 3 in a new
blocking) and makes them the next block's face; `block.grow` without a
face takes them. The face grows along its normal by the order of its
corners: a negative distance grows it the other way, and a sweep stops
where the duct ends or branches (`built.stop`). Each call answers what it
`built`: the new blocks, corners, the way (`pull`, `sweep`, `straight`)
and the distance. `block.split_block` `{"edge": [a, b], "at": 0.5}` cuts
the chain through an edge, `block.remove_block` takes blocks away. New
faces on the wall get the wall's patch, the rest `open`.

<a id="blocking-connect"></a>
## Connect blocks: a corner filled, arms bridged, a face welded

On the made-up tee of the blocking fixture (`test-fixtures/blocking/tee`):
the junction block taken out and built again from the faces around it.
The left arm's end face and the branch's bottom face share an edge, so
they get the block in their corner; its two far corners settle on the
right arm's corners, so the junction is whole again.

```json
[
  {"tool": "block.open", "input": {"path": "topo.json"}},
  {"tool": "block.remove_block", "input": {"blocks": [2]}},
  {"tool": "block.connect", "input": {"faces": [[1, 3, 5, 7], [7, 5, 13, 15]]}},
  {"tool": "block.check", "input": {}},
  {"tool": "block.save", "input": {}}
]
```

`block.connect` answers what it did (`connect.action`: `corner`; a
`bridge` for faces apart, such as `[[1, 3, 5, 7], [9, 11, 13, 15]]`, the
two arms' end faces; `gap` when the gap between them is closed on all
sides) and what it `built`. Faces are given by their four corners in any
order. With no faces it takes the two selected outside faces, or a click
of the Connect tool (`ndc`). `block.fill_gap` `{"face": [...]}` fills the
closed gap behind one face. `block.weld_faces` `{"from": [...], "onto":
[...]}` (or `block.connect` with `"weld": true`) welds one face onto
another in one step; a weld that would flatten a block is refused
(BLOCKING007).
