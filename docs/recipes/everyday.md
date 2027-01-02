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
| [Take the flow space out of a part drawn as metal](#flow-space) |
| [Take the water and the air side out of an assembly](#assembly) |
| [Look into a large result through a region](#large-result) |
| [Compare two solver runs and keep the numbers](#compare-runs) |
| [A porous structure for KoflCraft, its picture and its unit cell](#porous-structure) |
| [A gyroid joined into a housing](#porous-housing) |
| [A gyroid whose walls and cells change across the part](#porous-grading) |
| [A chrome picture in studio light](#chrome-picture) |
| [The particles of an SPH run: a picture, a slab, the liquid's surface, a movie](#sph-particles) |
| [The liquid of a two-phase run: a picture, its volume, a movie](#two-phase-liquid) |
| [A fire with its smoke, and the light it throws](#fire-and-smoke) |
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

<a id="heal"></a>
## Heal a broken STL

An STL with a hole, crossing pieces or triangles wound the wrong way.
`heal.check` lists what keeps KoflCraft from meshing it, with each item's
repairs; `safe` does what cannot change the shape, `all` the rest as
proposed. The healed surface goes into a surface file, the STL stays.

```json
[
  {"tool": "mesh.open", "input": {"path": "part.stl"}},
  {"tool": "heal.check", "input": {}},
  {"tool": "solid.set", "input": {"axis": "y", "show": "inside"}},
  {"tool": "heal.repair", "input": {"repairs": "safe"}},
  {"tool": "heal.repair", "input": {"repairs": "all"}},
  {"tool": "prepare.save", "input": {"path": "part.vtkhdf"}}
]
```

`solid.set` draws a plane through the surface with what FoehnCraft takes as
solid; what is in doubt is orange, and gone once the repairs are done
(`doubtful` in its answer is the share of the plane). `"show": "distance"`
colours it by the distance to the wall.

To choose for one item, give its number: `{"items": [3], "repair":
{"repair": "fill_hole", "fill": "smooth"}}`; `heal.go` frames it first. A
flat hole became the patch `opening`: give it a role (`patch.set_role`).
Then mesh it: `kofl mesh part.vtkhdf out`. In the window the same is the
Heal step of Prepare for meshing.

<a id="flow-space"></a>
## Take the flow space out of a part drawn as metal

A pipe bend with two flanges, a solid in a STEP file. The fluid inside is
not drawn. MurmelCraft finds the two ends (and not the bolt holes), gives
the outlet a straight duct of 40 mm, makes the space the model and writes
`flanged_elbow.flow.toml` beside the STEP file. All lengths are metres.

```json
[
  {"tool": "mesh.open", "input": {"path": "flanged_elbow.step"}},
  {"tool": "flow.find", "input": {}},
  {"tool": "flow.propose", "input": {}},
  {"tool": "flow.edit", "input": {"opening": "outlet", "extend": 0.04}},
  {"tool": "flow.use", "input": {"on": true}},
  {"tool": "flow.save", "input": {}},
  {"tool": "view.screenshot", "input": {"view": "iso", "path": "flow-space.png"}}
]
```

`flow.find` lists every hole with its CAD edges, how likely it is an
opening and why. To mark one by hand use `flow.mark` with
`{"at": {"edge": 12}}`; `flow.status` says whether the space is closed,
and names the hole when it is not. Several solid parts are taken
together, see the next recipe. Then mesh it: `kofl mesh flanged_elbow.flow.toml out`. In the
window the same is the Flow space step of Prepare for meshing.

<a id="assembly"></a>
## Take the water and the air side out of an assembly

A pipe in two halves runs through a tank with two ports, with 0.1 mm of
play where it goes through the walls. Water flows in the pipe, air in the
tank round it. MurmelCraft takes the solids together, finds the two spaces
and lists the gaps between the parts; here all of them are closed. The
file then holds both spaces, and KoflCraft meshes one at a time.

```json
[
  {"tool": "mesh.open", "input": {"path": "loose_pipe.step"}},
  {"tool": "flow.propose", "input": {}},
  {"tool": "flow.gap", "input": {"state": "close"}},
  {"tool": "flow.space", "input": {"space": "fluid_1", "name": "air"}},
  {"tool": "flow.space", "input": {"space": "fluid_2", "name": "water"}},
  {"tool": "flow.solid", "input": {"material": "steel"}},
  {"tool": "flow.use", "input": {"on": true}},
  {"tool": "flow.save", "input": {}},
  {"tool": "view.screenshot", "input": {"view": "iso", "path": "assembly.png"}}
]
```

`flow.status` gives each space with its volume on the exact CAD faces and
each gap with its two parts, its width and its place. To decide on one gap
alone give its number, `{"gaps": [0], "state": "keep"}`: the fluid then
goes into it. Then mesh the fluids one after the other:
`kofl mesh loose_pipe.flow.toml water --space water` and
`kofl mesh loose_pipe.flow.toml air --space air`.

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

---

<a id="porous-structure"></a>
## A porous structure for KoflCraft, its picture and its unit cell

A Schwarz D (diamond) sheet of 4 mm cells with a 0.5 mm wall: a picture
of 3 × 3 × 2 cells, the file KoflCraft meshes, and the exact surface of
one cell with KoflCraft's numbers. No mesh is needed.

```json
[
  {"tool": "porous.new", "input": {"family": "tpms"}},
  {"tool": "porous.set", "input": {"type": "schwarz_d", "cell": 4.0, "wall": 0.5, "cells": [3, 3, 2]}},
  {"tool": "view.standard", "input": {"view": "iso"}},
  {"tool": "view.fit", "input": {}},
  {"tool": "export.image", "input": {"path": "diamond.png", "width": 1200, "height": 800}},
  {"tool": "porous.save", "input": {"path": "diamond.toml"}},
  {"tool": "porous.set", "input": {"cells": [1, 1, 1]}},
  {"tool": "porous.surface", "input": {"path": "diamond-cell.stl", "show": false}}
]
```

`porous.surface`'s report gives the porosity (0.571 here), the wetted
area per volume and the hydraulic diameter, as `kofl porous cell` does.
A honeycomb starts with `{"family": "honeycomb"}` and takes `shape`,
`cpsi` or `pitch`, `wall_mil` or `wall`, and `fillet`. In the window:
Geometry ▸ Porous structure.

---

<a id="porous-housing"></a>
## A gyroid joined into a housing

A gyroid of 8 mm cells in `housing.stl`, an STL in millimetres with one
opening at each end: 5 mm free space at both, a picture of the cut
solid, and the solid itself as one closed STL.

```json
[
  {"tool": "mesh.open", "input": {"path": "housing.stl"}},
  {"tool": "porous.new", "input": {"family": "tpms"}},
  {"tool": "porous.set", "input": {"cell": 8.0, "wall": 0.8}},
  {"tool": "porous.house", "input": {}},
  {"tool": "porous.set", "input": {"port": {"name": "inlet", "clear": 5.0}}},
  {"tool": "porous.set", "input": {"port": {"name": "outlet", "clear": 5.0}, "show": "solid"}},
  {"tool": "clip.set", "input": {"axis": "y"}},
  {"tool": "export.image", "input": {"path": "housed.png", "width": 1200, "height": 800}},
  {"tool": "porous.save", "input": {"path": "housed.toml"}},
  {"tool": "porous.surface", "input": {"path": "housed.stl", "show": false}}
]
```

`porous.house` lists the ports it found with their places. The report of
`porous.surface` says whether the solid is closed and in one piece and
which ports each passage joins. `"kind": "flow"` in `porous.house` takes
the file as the space inside the housing, and `"wall": 2.0` puts a 2 mm
wall round it.

---

<a id="porous-grading"></a>
## A gyroid whose walls and cells change across the part

A block of 8 × 4 × 4 gyroid cells of 5 mm: walls twice as thick at the
far end in x, cells that get smaller towards the top, and thicker walls
round a bolt that runs along y.

```json
[
  {"tool": "porous.new", "input": {"family": "tpms"}},
  {"tool": "porous.set", "input": {"cell": 5.0, "wall": 0.5, "cells": [8, 4, 4]}},
  {"tool": "porous.grade", "input": {
    "datums": [{"name": "bolt", "axis": {"through": [20, 0, 10], "along": [0, 1, 0]}}],
    "thickness": {
      "x": {"kind": "linear", "over": [0, 40], "from": 1, "to": 2},
      "formula": "1 + 0.8 * exp(-d_bolt / 3)"},
    "cell": {"z": {"kind": "smooth", "over": [0, 20], "from": 1, "to": 0.6}}}},
  {"tool": "view.standard", "input": {"view": "iso"}},
  {"tool": "view.fit", "input": {}},
  {"tool": "export.image", "input": {"path": "graded.png", "width": 1200, "height": 800}},
  {"tool": "porous.save", "input": {"path": "graded.toml"}},
  {"tool": "porous.surface", "input": {"path": "graded.stl", "resolution": 8, "show": false}}
]
```

What `porous.grade` leaves out stays, and `null` takes it away; walls and
cells are factors on the sizes of `porous.set`, or lengths added to them
with `"combine": "sum"`. `porous.graded` in the result says how thick and
how large they became and where, and lists what is wrong, such as a wall
that closes its passages. In a housing (`porous.house`) formulas also
know `d_housing` and the distance to each port, `d_inlet`. In the window:
the Porous structure panel, Grading, where the curves are dragged.

---

<a id="streamline-ride"></a>
## Fly along a streamline and look around at a stop

Along the longest line from a seed line across the inlet, with a stop
half way: two seconds to the left, then once all round. The two pictures
show the way ahead and the view at the stop, the movie the whole ride.

```json
[
  {"tool": "mesh.open", "input": {"path": "fields.vtkhdf"}},
  {"tool": "stream.set", "input": {"seed": "line", "count": 25}},
  {"tool": "geometry.set", "input": {"look": "faces"}},
  {"tool": "ride.set", "input": {"seconds": 20, "horizon": "level"}},
  {"tool": "ride.object", "input": {"shape": "propeller_plane"}},
  {"tool": "ride.stop", "input": {"at": 0.5}},
  {"tool": "ride.keep", "input": {"stop": 1, "yaw_deg": 80, "seconds": 2}},
  {"tool": "ride.keep", "input": {"stop": 1, "turn": true}},
  {"tool": "ride.go", "input": {"share": 0.25}},
  {"tool": "view.screenshot", "input": {"path": "ahead.png"}},
  {"tool": "ride.go", "input": {"stop": 1}},
  {"tool": "ride.go", "input": {"by": 2}},
  {"tool": "view.screenshot", "input": {"path": "stop.png"}},
  {"tool": "export.movie", "input": {"path": "ride.mp4", "motion": "ride", "width": 1280, "height": 720}}
]
```

The last call writes the whole ride with its stop as a movie, with the
speed, the distance and the pressure on the way (`"readout": false` leaves
them out; `value` of `ride.set` names another field). An MP4 needs ffmpeg;
a path that ends in `.gif` does not. `ride.set` with `stream` and `line`, or with a `point`, rides another
line. `ride.object` puts another object in front, or with `path` an STL or
STEP file of your own (`nose` and `top` say how it lies in the file);
`{"shown": false}` flies without one. Each call answers with the ride's
length, its seconds and the times of its stops, and where it is now;
`ride.end` brings the view before it back. In the window press Shift + F
([how it works](../streamline-ride.md)).

<a id="flight-path"></a>
## Fly along a path of your own

A path through four points, a fifth added between the second and the
third, and the flight along it from the nose. The coordinates are those of
your mesh; here a duct from x = 0 to 6 and y, z = 0 to 1.

```json
[
  {"tool": "mesh.open", "input": {"path": "fields.vtkhdf"}},
  {"tool": "route.set", "input": {"name": "Through the duct", "points": [[0.1, 0.5, 0.5], [1.5, 0.3, 0.6], [4, 0.7, 0.4], [5.9, 0.5, 0.5]]}},
  {"tool": "route.point", "input": {"at": [2.8, 0.5, 0.7], "after": 2}},
  {"tool": "ride.set", "input": {"route": 1, "seconds": 15, "view": "nose"}},
  {"tool": "ride.go", "input": {"share": 0.5}},
  {"tool": "view.screenshot", "input": {"path": "half-way.png"}},
  {"tool": "export.movie", "input": {"path": "path.gif", "motion": "ride", "width": 640, "height": 360, "fps": 10}}
]
```

`route.point` with `ndc` puts a point on what is drawn there in the view,
and with `eye` where the view is looked at from. `through_walls` in the
result lists the places where the path goes through a wall. `closed` makes
a loop. In the window press Alt + F
([how it works](../streamline-ride.md#a-path-of-your-own)).

<a id="fly-round"></a>
## Fly once round the model

A circle round everything that is there, looking at its centre all the way,
as a movie. It needs no result; an STL or STEP geometry alone will do.

```json
[
  {"tool": "mesh.open", "input": {"path": "fields.vtkhdf"}},
  {"tool": "route.shape", "input": {"shape": "circle"}},
  {"tool": "ride.set", "input": {"route": 1, "seconds": 12, "view": "nose", "readout": false}},
  {"tool": "export.movie", "input": {"path": "round.gif", "motion": "ride", "width": 640, "height": 360, "fps": 10}}
]
```

`shape` can also be `spiral`, which goes up as well, or `line`, from the
first inlet to the first outlet; `from` and `to` take the names of other
patches or coordinates. `radius`, `center`, `axis` and `turns` change the
shape, and `route.set` with `look` the place it looks at. In the window:
Alt + F, *Shape*
([how it works](../streamline-ride.md#ready-made-shapes)).

<a id="fly-designs"></a>
## Fly the same way through two designs

The path is saved from the first result and read beside the second, so both
movies show the same places at the same moments.

```json
[
  {"tool": "mesh.open", "input": {"path": "design-a/fields.vtkhdf"}},
  {"tool": "route.shape", "input": {"shape": "line"}},
  {"tool": "route.save", "input": {"path": "tour.csv"}},
  {"tool": "ride.set", "input": {"route": 1, "seconds": 8, "pace": "constant", "readout": false}},
  {"tool": "export.movie", "input": {"path": "tour-a.gif", "motion": "ride", "width": 640, "height": 360, "fps": 10}},
  {"tool": "mesh.open", "input": {"path": "design-b/fields.vtkhdf"}},
  {"tool": "route.load", "input": {"path": "tour.csv"}},
  {"tool": "ride.set", "input": {"route": 1, "seconds": 8, "pace": "constant", "readout": false}},
  {"tool": "export.movie", "input": {"path": "tour-b.gif", "motion": "ride", "width": 640, "height": 360, "fps": 10}}
]
```

An even pace keeps the two in step; with the flow's own pace the faster
design would be ahead. `route.load` also reads a list of points of another
program (`unit` when its numbers are not in the mesh's) and a curve drawn
in CAD (`.step`; `curve` when the file has several). In the window:
Alt + F, *File*
([how it works](../streamline-ride.md#a-path-from-a-file)).

<a id="fly-recorded"></a>
## Fly along a recorded flight

Places the view was at one after another, with the way it looked at each:
from a flight of your own in the window, or from another program. The path
is smoothed over half a second and the ride looks as recorded.

```json
[
  {"tool": "mesh.open", "input": {"path": "fields.vtkhdf"}},
  {"tool": "route.record", "input": {
    "places": [[0.1, 0.1, 0.05], [0.5, 0.12, 0.05], [1.0, 0.09, 0.05], [1.5, 0.1, 0.05], [1.9, 0.1, 0.05]],
    "aims": [[1, 0, 0], [1, 0.3, 0], [1, 0, 0], [1, -0.3, 0], [1, 0, 0]],
    "seconds": [0, 2, 4, 6, 8],
    "smooth_s": 0.5}},
  {"tool": "ride.set", "input": {"route": 1, "seconds": 8, "view": "nose", "pace": "constant", "readout": false}},
  {"tool": "export.movie", "input": {"path": "flown.gif", "motion": "ride", "width": 640, "height": 360, "fps": 10}}
]
```

The places are in the mesh's coordinates. In the window nothing is typed:
Shift + R, fly, Shift + R
([how it works](../streamline-ride.md#a-recorded-flight)).

<a id="sph-particles"></a>
## The particles of an SPH run: a picture, a slab, the liquid's surface, a movie

A run's folder with `sph/particles_<step>.vtkhdf` (and `series.json`). To
try it without a run, make a splash of a million particles first (a
made-up shape, not a computed flow):

```sh
murmel bench make --particles 1_000_000 --steps 10 --out splash
murmel run --script sph.json
```

```json
[
  {"tool": "series.open", "input": {"path": "splash", "step": 100}},
  {"tool": "particles.set", "input": {"color": "velocity", "map": "viridis"}},
  {"tool": "view.standard", "input": {"view": "iso"}},
  {"tool": "view.fit", "input": {}},
  {"tool": "export.image", "input": {"path": "sph-particles.png", "width": 1600, "height": 900}},
  {"tool": "particles.set", "input": {"color": "pressure", "map": "plasma", "show": "all", "slab": {"axis": "y", "thickness": 0.1}}},
  {"tool": "export.image", "input": {"path": "sph-slab.png", "width": 1600, "height": 900}},
  {"tool": "particles.set", "input": {"color": "velocity", "show": "fluid", "slab": null, "form": "surface", "map": "viridis"}},
  {"tool": "export.image", "input": {"path": "sph-surface.png", "width": 1600, "height": 900}},
  {"tool": "particles.set", "input": {"section": {"axis": "y"}}},
  {"tool": "export.image", "input": {"path": "sph-section.png", "width": 1600, "height": 900}},
  {"tool": "particles.set", "input": {"section": null, "min": 0.0, "max": 4.0}},
  {"tool": "export.movie", "input": {"motion": "series", "path": "splash.gif", "width": 640, "height": 360}}
]
```

`form` `surface` shows the liquid as one closed surface and `section` the
field on a plane through it, with the side you look from taken away (`cut`
`none`, `above` or `below` to choose). A liquid of a million particles
takes about 1.4 s a step on four threads; `"detail": 1` is faster for a
long movie but may tear the thinnest threads, `"detail": 4` finer for one
picture. The surface keeps the particles' volume: the result's `liquid`
states both volumes, the pieces and the share thinner than two particles,
which `"thin": true` colours.

`min` and `max` keep a colour's meaning over the steps. In the window: File
▸ Open time series… and the SPH particles panel. Coupled runs list a mesh
beside the particles; the script stays the same.

---

<a id="chrome-picture"></a>
## A chrome picture in studio light

The T-junction's surface in chrome under the studio light, a third of a
stop brighter, written as a PNG. A result coloured by a field beside it
would stay matte, so its colours match the colour bar.

```json
[
  {"tool": "mesh.open", "input": {"path": "test-fixtures/surface/tjunction.vtkhdf"}},
  {"tool": "display.render_mode", "input": {"mode": "shaded"}},
  {"tool": "render.set", "input": {"environment": "studio", "exposure": 0.3}},
  {"tool": "render.material", "input": {"preset": "chrome"}},
  {"tool": "view.standard", "input": {"view": "iso"}},
  {"tool": "view.fit", "input": {}},
  {"tool": "export.image", "input": {"path": "chrome.png", "width": 1200, "height": 800}}
]
```

`render.material` with `"item": "slice:1"` (or `geometry:1`, `iso:1`,
`porous`) gives one item its own material on top; `"reset": true` takes
it away. `render.status` lists the presets and the environments. In
the window: View ▸ Render settings.

---

<a id="scenery"></a>
## A part on a table: scenery from an STL or STEP

Surroundings for a picture: an STL or STEP file (a table, a room, a test stand) added
as scenery takes shadows and its own material. Clicks, clip planes,
cutouts and Fit leave it alone. Put your own file names in.

```json
[
  {"tool": "mesh.open", "input": {"path": "part.stl"}},
  {"tool": "geometry.add", "input": {"path": "table.stl", "scenery": true}},
  {"tool": "render.set", "input": {"environment": "studio"}},
  {"tool": "render.material", "input": {"item": "geometry:1", "preset": "matte"}},
  {"tool": "view.standard", "input": {"view": "iso"}},
  {"tool": "view.fit", "input": {}},
  {"tool": "export.image", "input": {"path": "on-table.png", "width": 1600, "height": 1000}}
]
```

The files are used where they stand: nothing is moved, so draw the
surroundings in the part's coordinates. Each comes in at its true size: a
STEP file is in metres and an STL in millimetres, whatever the part is in.
For an STL in metres add `"scale": 1000` to its `geometry.add` beside a
part in millimetres (1 beside a part in metres). In the window:
+ in the model tree, Scenery….

<a id="inside-colour"></a>
## Look into a housing: grey outside, red inside

An STL cut open, its walls hollow and the inside in its own colour.

```json
[
  {"tool": "mesh.open", "input": {"path": "housing.stl"}},
  {"tool": "display.color_by", "input": {"by": "solid"}},
  {"tool": "clip.set", "input": {"normal": [0, 0, 1], "mode": "flat"}},
  {"tool": "view.standard", "input": {"view": "iso"}},
  {"tool": "view.fit", "input": {}},
  {"tool": "export.image", "input": {"path": "housing.png", "width": 1600, "height": 1000}}
]
```

A file wound inwards is red outside: `{"tool": "display.sides", "input":
{"item": "mesh", "swap": true}}` turns it. The walls of a volume mesh take
the inside colour with `{"volume": true}`. In the window: right-click the
name in the model tree, Inside colour.

<a id="mesh-surface"></a>
## Show only the surface of a volume mesh

No STL at hand: the mesh's outer faces as a hollow shell, grey outside and
red inside, cut open.

```json
[
  {"tool": "mesh.open", "input": {"path": "case.vtkhdf"}},
  {"tool": "geometry.surface", "input": {"shown": true}},
  {"tool": "clip.set", "input": {"normal": [0, 0, 1], "mode": "flat"}},
  {"tool": "view.standard", "input": {"view": "iso"}},
  {"tool": "view.fit", "input": {}},
  {"tool": "export.image", "input": {"path": "surface.png", "width": 1600, "height": 1000}}
]
```

`{"outer_only": true}` leaves out bodies inside the mesh, `{"lines":
"features"}` adds the creases, and `{"look": "see_through"}` lets a slice
inside show through. In the window: Shift + T, or the eye of Mesh surface
in the model tree.

<a id="two-phase-liquid"></a>
## The liquid of a two-phase run: a picture, its volume, a movie

A run's folder with a `fields_<step>.vtkhdf` per step that holds
`volume_fraction`. Alt + W shows the liquid in the window; the same from a
script:

```json
[
  {"tool": "series.open", "input": {"path": "run"}},
  {"tool": "geometry.set", "input": {"look": "outline"}},
  {"tool": "liquid.set", "input": {"thin": true}},
  {"tool": "inspect.item", "input": {"item": "liquid"}},
  {"tool": "export.image", "input": {"path": "liquid.png", "width": 1600, "height": 900}},
  {"tool": "liquid.set", "input": {"thin": false, "color": "field"}},
  {"tool": "export.movie", "input": {"motion": "series", "path": "liquid.mp4"}}
]
```

`inspect.item` lists the volume in the cells, the volume drawn, the pieces
and the share thinner than the cells, which `thin` colours orange: trust
its volume, not its exact shape. To try it without a run, open
`test-fixtures/two-phase/jet.vtu` with `mesh.open` in place of
`series.open` and leave the movie out.

As water in a studio, for a picture that shows the shape and not a field:

```json
[
  {"tool": "mesh.open", "input": {"path": "test-fixtures/two-phase/jet.vtu"}},
  {"tool": "geometry.set", "input": {"look": "outline"}},
  {"tool": "liquid.set", "input": {"color": "solid"}},
  {"tool": "render.set", "input": {"environment": "studio"}},
  {"tool": "render.material", "input": {"item": "liquid", "preset": "water"}},
  {"tool": "export.image", "input": {"path": "water.png", "width": 1600, "height": 900, "legend": false, "axes": false}}
]
```

`oil`, `fuel`, `syrup`, `milk`, `liquid_metal` and `glass` are the others.
For SPH particles set `form` `surface` and `color` `solid` with
`particles.set`, and take `particles` as the item.

The same picture with the light followed ray by ray
([ray-tracing.md](../ray-tracing.md)): add `"ray_traced": true` to
`export.image`, and `"rays": 16` for a first look (128 unless set). With
`render.set` `environment` `outdoor` and `floor` true the liquid stands on a
floor under a sky. In the window it is *Ray traced* in Export image.

A real sky round it, and the steps of a series as a movie that goes on where
it stopped if you start it again:

```json
[
  {"tool": "render.set", "input": {"sky": "harbour.hdr", "sky_behind": true, "azimuth": 40}},
  {"tool": "export.movie", "input": {"path": "jet.mp4", "motion": "series", "width": 1280, "height": 720, "ray_traced": true, "rays": 32}}
]
```

<a id="fire-and-smoke"></a>
## A fire with its smoke, and the light it throws

A result with `temperature` (K) and a smoke field, and the STL of what
stands round it. Alt + G shows the fire in the window; the same from a
script, with a ray-traced picture at the end:

```json
[
  {"tool": "mesh.open", "input": {"path": "fire.vtkhdf"}},
  {"tool": "geometry.set", "input": {"shown": false}},
  {"tool": "geometry.add", "input": {"path": "room.stl", "look": "faces"}},
  {"tool": "gas.set", "input": {"part": "fire", "from": 900, "to": 2200, "brightness": 5}},
  {"tool": "gas.set", "input": {"part": "smoke", "field": "soot", "density": 3}},
  {"tool": "render.set", "input": {"environment": "studio", "exposure": -1.3}},
  {"tool": "export.image", "input": {"path": "fire.png", "width": 1600, "height": 900, "ray_traced": true, "rays": 500}}
]
```

A darker exposure lets the flames stand out. Try it live first (leave
`ray_traced` out): it takes a second. For a movie of a series keep `from`
and `to` as given, so that every step is drawn on the same scale.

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

<a id="blocks-2d"></a>
## See the 2D blocks of a section

The blocks `kofl mesh part.step plan --cells quads --plan` proposes for a
2D part, flat, with their cells; one block lit and a picture.
`settings.json` stays beside `blocks.json`.

```json
[
  {"tool": "block.open", "input": {"path": "blocks.json"}},
  {"tool": "block.info", "input": {}},
  {"tool": "block.select", "input": {"items": ["block:3"]}},
  {"tool": "export.image", "input": {"path": "blocks.png", "scale": 2}}
]
```

`block.info` lists every block with its cells and quality and every
corner with its place. The numbers are those of `blocks.svg`, from 1. In
the window the same is Prepare ▸ Open blocking…, with the numbers on the
blocks ([help](../../assets/help/en/blocking.md)).

<a id="blocks-2d-change"></a>
## Change the 2D blocks of a section

Block 1 gets 12 cells from its second corner to its third, corner 4 goes
1 to the right and 0.5 up (in the file's unit, here mm), and the changed
blocks are saved in the folder `plan2`.

```json
[
  {"tool": "block.open", "input": {"path": "blocks.json"}},
  {"tool": "block.change", "input": {"changes": [{"cells": {"block": 1, "cells": [8, 12]}}]}},
  {"tool": "block.change", "input": {"changes": [{"move": {"corner": 4, "by": [1.0, 0.5]}}]}},
  {"tool": "block.save", "input": {"path": "plan2/blocks.json"}}
]
```

`cells_changed` lists the blocks that changed along, as they share an edge
with block 1, and `block.undo` takes one call back. A split is
`{"split": {"block": 1, "line": "across", "at": 0.5, "row": true}}`
(`row` for all blocks of the row), a deletion `{"delete": {"block": 1}}`. The save writes the
picture and `settings.json` beside the blocks; `kofl mesh plan2/blocks.json
out` makes the mesh. In the window: drag the corner, and set the cells in
the Blocking panel; a right click on a block splits or deletes it ([help](../../assets/help/en/blocking.md)).

<a id="blocking-corners"></a>
## Start a blocking on an STL: corners tied to the wall

An empty blocking on the open STL, written at once: one corner snapped
and tied where a click lands on the wall (the point of the view, -1..1
each way), one free corner typed, a corner moved, then saved as format
1.3 for `kofl mesh`.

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
