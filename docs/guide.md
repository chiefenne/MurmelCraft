# MurmelCraft guide: which tool, how, and what works with what

One page to find your way. MurmelCraft looks at KoflCraft meshes and
FoehnCraft results: you open a file, colour it, cut it open, draw slices,
iso-surfaces, arrows and streamlines, read values, and export pictures and
movies. Every action is one **tool** with a dotted id (such as
`slice.set`), and there are three ways to call it:

| Way in | How | Good for |
|---|---|---|
| **Window** | `murmelcraft`; the menus, keys, model tree and the search (S or Ctrl + K) | looking and deciding |
| **`murmel` command** | `murmel call TOOL --input JSON` for one call, `murmel run --script FILE` for a list of calls in one session | repeatable pictures, batch work, CI |
| **MCP server** | `murmel mcp --root DIR` (a session of its own), `murmel mcp --live --root DIR` (drives your open window) | an AI assistant doing the steps for you |

The tool ids are the same in all three: a click in the window, a
`murmel call` and an MCP call of `slice.set` run the same code. The inputs
of every tool are in [tools.md](tools.md), every key in [keys.md](keys.md),
every menu entry in [menus.md](menus.md). Step-by-step post-processing is in
[post-processing.md](post-processing.md), a first tour of the window with
a small result in the [quick start](quickstart.md), short command sequences in the
[recipes](recipes.md), pictures in the [gallery](gallery.md), and the full
feature list in [features.md](features.md).

**Keep this page current.** A pull request that adds, changes or removes a
feature, a tool, a setting or a combination updates this page and its
matrices in the same pull request ([AGENTS.md](../AGENTS.md)).

Contents: [Which tool for what](#which-tool-for-what) ·
[How to do each kind of work](#how-to-do-each-kind-of-work) ·
[What works with what](#what-works-with-what) ·
[Typical workflows](#typical-workflows) ·
[Does not work yet](#does-not-work-yet) ·
[Coming next](#coming-next) ·
[Command card](#command-card)

## Which tool for what

Window: where to click or which key. Tool: the id `murmel call` and an
assistant use (inputs in [tools.md](tools.md)).

| I want to… | Window | Tool |
|---|---|---|
| open a KoflCraft mesh or a FoehnCraft result | File ▸ Open (Ctrl + O), or drop the file | `mesh.open` |
| bring in a CAD model (STEP) or an OpenFOAM, Fluent, VTK or STL file | Import (toolbar, next to Open): one dialog for every format; or File ▸ Import ▸ … | `mesh.open` |
| set how finely the faces of a STEP model are cut | Prepare for meshing ▸ Flow space | `step.set_resolution` |
| take the flow space out of a part drawn as metal | Prepare for meshing ▸ Flow space ▸ Auto or Mark openings, then Use the flow space | `flow.propose`, `flow.mark`, `flow.use`, `flow.save` |
| take the water side and the air side out of an assembly | Prepare for meshing ▸ Flow space ▸ Auto, name the spaces, Close or Keep each gap | `flow.propose`, `flow.gap`, `flow.space`, `flow.save` |
| say what the parts of an assembly are made of | Prepare for meshing ▸ Flow space ▸ Parts | `flow.parts`, `flow.solid` |
| colour by patch, role, cell type, zone or quality | toolbar, Colour by | `display.color_by` |
| see only the worst cells | quality colouring, threshold | `display.threshold`, `inspect.quality` |
| cut the model open | X, Y, Z; Alt + C for another plane (up to 8) | `clip.set`, `clip.rotate` |
| colour by a result field (the velocity when a result opens) | Colour by, Field: … | `display.color_by` `field`, `field.style` |
| draw a slice | Shift + X/Y/Z; Alt + S | `slice.set` |
| draw an iso-surface | Alt + I, or click the colour bar | `iso.set` |
| draw vector arrows | Alt + V | `arrows.set` |
| trace streamlines | Alt + L | `stream.set` |
| fly through the mesh along a streamline, stop and look around | Shift + F, or right-click a line or a point | `ride.set`, `ride.go`, `ride.stop`, `ride.keep` |
| fly along a path of your own instead | Flight path (Alt + F): click the points, or press A where you are | `route.point`, `ride.set` `route` |
| fly round the model, or straight from an inlet to an outlet | Flight path (Alt + F): Shape, then Fly along it | `route.shape`, `ride.set` `route` |
| fly the same way through several designs, or along a curve drawn in CAD | Flight path (Alt + F): File, Save as CSV and From a file | `route.save`, `route.load` |
| fly it by hand once, and have it smooth in the movie | Shift + R, move the view, Shift + R; then Fly along it in the Flight path window | `route.record`, `ride.set` `route` |
| make a movie of that ride, with its stops | Ride settings, Movie of the ride… | `export.movie` `motion: ride` |
| change what flies in front of that ride, or use an STL or STEP file of your own | Object, in the ride's bar; O shows or hides it | `ride.object` |
| show the field on the walls | Alt + U | `surface.set` |
| compute vorticity, Q, λ₂, Cp, … | Derived fields… (search or Colour by) | `field.derive`, `field.foehn_derive` |
| compute my own formula | Field calculator… | `field.calculate` |
| see the liquid of a two-phase (VOF) result, threads and drops included | Alt + W | `liquid.set` |
| see flames, smoke, fog or a flame front as they would look | Alt + G; Add fire, smoke or fog… in the tree | `gas.set` |
| see a compressible flow as a schlieren image | Alt + K (Alt + Shift + K: line of sight) | `schlieren.set` |
| look inside the domain | Alt + T (see-through), Alt + O (cutout), G (hide geometry) | `geometry.set`, `cutout.set` |
| work on part of a large mesh | Alt + R | `region.set` |
| click a cell or a face and read it | click; the i button in the toolbar (or P) shows Properties, hidden at first | `select.pick`, `inspect.item` |
| measure a distance or an angle | M; Shift + M | `measure.add` |
| read every field at a point | Shift + P, then click | `probe.add`, `probe.history` |
| play a time series | File ▸ Open time series…; Space | `series.open`, `series.play` |
| show spray droplets and injectors | File ▸ Open spray parcels… / injector devices… | `parcels.open`, `devices.open` |
| show the particles of an SPH run (no mesh needed) | File ▸ Open SPH particles… | `particles.open`, `particles.set` |
| see the liquid of an SPH run, threads and drops included | the SPH particles panel, Fluid as Liquid surface | `particles.set` `form` `surface` |
| chart a spray run | File ▸ Open the charts of a run… | `charts.open`, `charts.show`, `stats.at` |
| follow and compare solver runs | File ▸ Open run…; Shift + L | `runs.open`, `runs.plot`, `runs.export` |
| name the patches of an STL for KoflCraft | Prepare for meshing panel, Patches step (Shift + B) | `patch.*`, `prepare.*` |
| decide which feature lines the mesh keeps, and the small features | Prepare for meshing panel, Edges and Small features steps | `edge.*`, `feature.small` |
| find and repair what keeps KoflCraft from meshing an STL (holes, crossings, winding, loose pieces) | Prepare for meshing panel, Heal step (step 1): Auto, a repair per item, J to walk them | `heal.check`, `heal.go`, `heal.repair` |
| see what FoehnCraft takes as solid in an STL, also while it is broken, and how far each place is from the wall | Prepare for meshing panel, Heal step: *What the solver takes as solid*, inside or distance | `solid.set`, `solid.clear` |
| see where KoflCraft will stop or make poor cells, and decide each place | Prepare for meshing panel, Check step, Problem zones | `zone.list`, `zone.set`, `zone.show`, `zone.go` |
| show a TPMS lattice or a honeycomb (KoflCraft's porous file) and change it live | Geometry ▸ Porous structure ▸ … | `porous.new`, `porous.open`, `porous.set`, `porous.save`, `porous.surface` |
| let the walls or cells of a TPMS lattice or a honeycomb change in size across the part, or one type turn into another | the Porous structure panel, Grading (Geometry ▸ Porous structure ▸ Walls and cells that change across the part…) | `porous.grade` |
| put a TPMS lattice or a honeycomb into a housing (STL or STEP) and join it to the wall | open the housing, then Geometry ▸ Porous structure ▸ Put into the open surface, or Put into a housing file… | `porous.house`, `porous.set`, `porous.surface`, `porous.unhouse` |
| make a liquid look like water, oil, fuel, syrup, milk or metal, or a part like glass that bends what lies behind it | the Render settings panel with a light other than the Head light; Material… in the liquid's menu or the SPH particles panel | `render.set` `environment`, `render.material` `preset`, `refraction`, `tint_depth` ([how](liquid.md#the-look-water-oil-and-glass)) |
| make surfaces look like chrome, gold, plastic or glass, and light them like a studio | View ▸ Render settings ▸ Render settings…; Material… in an item's menu | `render.set`, `render.material`, `render.status` |
| light the model with a sky, a room or clouds from a panorama file (`.hdr`), shown behind it if you like | Render settings panel, Your own sky… | `render.set` `sky`, `sky_behind`, `azimuth` ([how](ray-tracing.md#a-sky-of-your-own)) |
| shade curved surfaces smoothly, or see each face of the mesh | Render settings panel, Smooth shading | `render.set` `smooth`, `crease_deg` |
| move the sun; shadows between the parts, on the ground, ambient occlusion | Render settings panel, Sun and shadows | `render.set` `azimuth`, `elevation`, `sun`, `ground`, `occlusion` |
| put a floor under the model, in its own material, and say which way is up | Render settings panel, Floor and Up direction | `render.set` `floor`, `floor_height`, `up`; `render.material` item `floor` |
| see and check a block topology of KoflCraft's block mesher | Prepare ▸ Open blocking…, the Blocking panel | `block.open`, `block.check`, `block.select`, `block.pick`, `block.look`, `block.save` |
| see the 2D blocks of a section flat, with their cells and numbers | Prepare ▸ Open blocking… on a `blocks.json`, or drop it on the window | `block.open`, `block.info`, `block.select`, `block.pick` |
| move a corner of 2D blocks, set the cells of a block | the flat view: drag the corner; select the block and set its two counts in the Blocking panel; Undo, Redo, Save | `block.change`, `block.undo`, `block.redo`, `block.save` |
| split a 2D block or its whole row, delete one | the flat view: right-click the block; Delete for the selected blocks | `block.change`, `block.delete` |
| place, move, weld and tie the corners of a blocking | Prepare ▸ New blocking…, the Blocking panel: Corners (Q), Move (V) | `block.new`, `block.add_vertex`, `block.move_vertex`, `block.weld_vertices`, `block.remove_vertex`, `block.set_tie`, `block.undo`, `block.redo` |
| build, split and delete blocks, set the cells along a chain | the Blocking panel: Corners (Q, eight clicks or a pull), Section (X), Extrude (E), Split (S), Delete, Cells along the chain | `block.ring`, `block.add_block`, `block.section`, `block.grow`, `block.extrude`, `block.split_block`, `block.remove_block`, `block.delete`, `block.set_count` |
| connect blocks: a bridge, a corner fill, a closed gap filled, a face welded onto another | the Blocking panel: Connect (B; two clicks, the same face twice, Shift + click) | `block.connect`, `block.fill_gap`, `block.weld_faces` |
| make a large mesh fast to open | the window offers it; or the command | `blocks.make`, `murmel blocks make` |
| save a picture | Ctrl + Shift + E | `export.image` (`view.screenshot` for a quick one) |
| save a movie | Ctrl + Shift + M | `export.movie` |
| print or save a PDF page | Ctrl + P; File ▸ Export ▸ Export PDF page… | `export.pdf` |
| read values in the units I think in (°C, bar, km/h), and keep that as my default | click the quantity on the colour bar, Unit; Settings ▸ Units | `display.set_unit`, `settings.set_units` |
| keep my work | Ctrl + S | `session.save`, `session.load` |
| type what I want and let an assistant do it ([chat.md](chat.md); no mesh needed) | Window ▸ Chat (Shift + S) | `chat.send` |
| have a script, a FoehnCraft case or a table written into my project ([chat.md](chat.md#folders-and-files); no mesh needed) | ask in the chat; the project folder is the first row of *Folders and files* | `chat.set_project`, then `chat.send` |
| keep chatting while a mesh or a case runs, and be told when it is done ([chat.md](chat.md#long-runs-in-the-background)) | the job rows above the message box | `chat.list`, `chat.stop` with `job` |
| have the assistant compute something with a Python script, fenced in and asked first ([chat.md](chat.md#python-scripts)) | ask in the chat; Chat settings ▸ *Python for scripts* | `settings.set_chat` with `python`, then `chat.send` |
| go from a few numbers to a result: mesh, case, run and a field of my own ([a pipe with fins](chat.md#an-example-a-pipe-with-fins)) | ask in the chat, with a project folder and all three programs | `chat.send` |
| let the assistant look something up online, with its sources ([chat.md](chat.md#search-the-web)) | the globe in the chat's message box | `settings.set_chat` with `web` |
| choose how the mouse turns the view: free, by the screen's axes at each press, by the nearest model axis, trackball or turntable, and about which point ([orbit.md](orbit.md)) | toolbar, the list beside the projection | `settings.set_bindings` with `orbit`, `orbit_pivot` |
| let an assistant outside the window do it | Settings ▸ Agents | `murmel mcp`, `murmel mcp --live` |

Not sure which entry it is? Press **S** (or Ctrl + K) and type: the search
finds every command, tree item, setting and help page, and runs typed
commands such as `slice z 0.3`.

## How to do each kind of work

Each part says what to do in the window, the tools behind it, and a
`murmel` line where it helps. Only the everyday options are named; the
reference pages linked in each heading have the rest.

### 1. Open and import meshes ([post-processing § 1](post-processing.md#1-open-a-result), [surface-file.md](surface-file.md))

The toolbar's **Import** (also File ▸ Import ▸ Import a file…) opens one
dialog for every format of other tools; the rows below name the entry for
one format alone. An OpenFOAM folder can be picked in it on macOS; on Linux
and Windows pick the case's `.foam` file there, or use the OpenFOAM entry.

| File | Window | What you get |
|---|---|---|
| KoflCraft `foehncraft.vtu`, `foehncraft.vtkhdf` (+ `mesh-evidence.json`) | File ▸ Open | the mesh, zones, patches and roles, the evidence badge |
| FoehnCraft `fields.vtkhdf`, `fields_<step>.vtkhdf`, `derived.vtkhdf`, `statistics.vtkhdf` | File ▸ Open | the mesh and its cell, point and boundary fields |
| MurmelCraft session (`.murmel`), blocked mesh, surface file (`.vtkhdf`) | File ▸ Open | as saved |
| STEP `.step` / `.stp` (AP203, AP214, AP242) | File ▸ Import ▸ STEP model… | a surface model in metres: bodies become patches with their CAD names and colours, at the resolution you choose |
| flow space file `.flow.toml` (the openings of CAD parts, kept beside their STEP file) | File ▸ Open | the spaces the fluids fill in those parts: openings, ducts and walls as patches |
| STL (ASCII or binary) | File ▸ Import ▸ STL surface… | a surface model in millimetres (say another unit in Prepare for meshing): named solids become patches |
| VTK `.vtu` / `.vtkhdf` of ParaView, VTK or others | File ▸ Import ▸ VTK file… | the mesh with its cell and point data |
| Fluent `.msh` (ASCII or binary, 3D, polyhedra too) | File ▸ Import ▸ Fluent mesh… | the mesh, face zones as patches, cell zones; no fields |
| OpenFOAM case, `constant` or `polyMesh` folder, `.foam` file | File ▸ Import ▸ OpenFOAM polyMesh… | the mesh with cell zones; no fields (time folders are not read) |

All of them are one tool, `mesh.open`; files of other tools are tagged
"imported" in the title bar. A file that needs more memory than the
budget opens as an **overview** when it is a blocked VTKHDF file
([part 7](#7-large-meshes-and-blocked-vtkhdf-performancemd-blocked-vtkhdfmd)).

```sh
murmel call mesh.open --input '{"path": "case/fields.vtkhdf"}'   # prints counts, fields, patches
murmel call view.screenshot --input '{"mesh": "foehncraft.vtu", "view": "iso", "path": "shot.png"}'
```

### 2. Colouring and clip planes ([post-processing § 2–3](post-processing.md#2-colour-the-mesh-by-a-field))

| What | Window | Tool |
|---|---|---|
| render mode: shaded with edges, shaded, wireframe, feature edges | keys 1 to 4 | `display.render_mode` |
| colour by patch (default without results), role, cell type, zone, quality, solid | toolbar, Colour by | `display.color_by` `by` |
| colour by block (KoflCraft block meshes, `BlockId`) and pull blocks apart | Colour by: category; explode | `display.color_by` `category`, `display.explode` |
| values in °C, bar, km/h …: another unit for now, or as your default | click the quantity on the colour bar, Unit; Settings, Units | `display.set_unit`, `settings.set_units` |
| quality histogram, only the worst cells | quality colouring; threshold slider | `inspect.quality`, `display.threshold` |
| a patch's colour off and on, or a new colour | click or double-click its swatch | `display.color_switch`, `display.set_color` |
| another colour from inside than from outside: STL and STEP geometries at once (grey, red), the volume mesh when asked; own colours, sides swapped | right-click the geometry, the mesh or a patch; Geometry, Inside colour; Settings, Colours | `display.sides`, `settings.set_colors` `field` `geometry`, `geometry_inside` |
| only the surface of a volume mesh, in one colour outside and another inside, hollow when cut; outer shell only; no lines, feature lines or mesh lines | Shift + T; the eye and the right-click menu of **Mesh surface** in the tree | `geometry.surface` |
| clip normal to X, Y or Z, the same key again turns it off; another plane | X, Y, Z; Alt + C | `clip.set` |
| move, tilt, flip | drag the arrow or the arcs; Alt + arrows; Shift + C | `clip.set` `offset`, `clip.rotate`, `clip.set` `flip` |
| whole cells or cut cells | toolbar, Clip mode | `clip.set` `mode` `crinkle` / `flat` |
| what a plane cuts (all, geometry, results, items) | right-click its row, Cuts | `clip.set` `targets` |
| hide or show a plane's dashed outline and drag handles | Shift + H; the handle icon on its tree row (lit on the plane that has them; click another to move them); right-click the row or inside the outline, Show handles | `display.handles` |

Quality metrics: non-orthogonality (as OpenFOAM's checkMesh), skewness,
volume ratio, face count. Field colouring: flat (the solver's cell
values), smooth (the default) or banded, contour lines, nine colour maps
(Rainbow Desaturated by default, the same as FoehnCraft and KoflCraft).

**Units of the values shown.** Temperatures show in **°C**; everything
else shows in the unit of the file (SI). Click the quantity's name on top
of a colour bar: *Unit* lists the common units of that quantity (K, °C,
°F; Pa, hPa, kPa, MPa, bar, atm, psi; m/s, km/h, mph, ft/s, kn; …) and
switches at once (`display.set_unit`); *Keep … as my default* makes it
your default, which Settings ▸ *Units* lists for every quantity
(`settings.set_units`). The unit holds wherever the window or a picture
shows the value: colour bar, Min and Max, iso values, probes, Properties,
the ride's readout, plots and exported pictures. Files, CSV, formulas and
the numbers of the tools stay in the file's unit. A unit chosen on the bar
is undone with Ctrl + Z and kept in the session file. A field whose file
states no unit is shown as it is; a temperature difference (a rise, an
RMS) is converted by size only, never shifted by 273.15.

### 3. Results: slices, iso-surfaces, arrows, streamlines, derived fields, calculator ([post-processing § 4–9](post-processing.md#4-slices))

| What | Window | Tool | Good to know |
|---|---|---|---|
| slice (up to 8; a series of up to 64 planes) | Shift + X/Y/Z, Alt + S | `slice.set` | in the field's style; clip planes cut it |
| a slice's exact place, normal, series; duplicate; show only it | right-click its row or inside its outline | `slice.set` (`offset`, `normal`, `count`, `spacing`, `new`), `display.visibility` isolate | isolating results switches the other results off |
| arrows on one slice only; streamlines seeded across a slice; a slice's values as CSV | right-click the slice: Arrows on this slice, Streamlines from this slice, Export values to CSV… | `slice.set` `arrows`, `stream.set` seed plane, `slice.export` | the CSV has a line per cell section: plane, cell, centroid, area, each field |
| iso-surface (up to 8) | Alt + I, click the colour bar | `iso.set` | smooth (least-squares gradients), solid or coloured |
| vector arrows | Alt + V | `arrows.set` | stand on slices (or `surface`); at most 10 000 |
| streamlines (up to 8 sets) | Alt + L | `stream.set` | seeds on a line, ball, patch or plane; lines or tubes |
| a ride along a streamline, with stops to look around | Shift + F; right-click a line or a point; X stop here, K keep this view, V behind or nose, B level or leaning, O the object in front, N the readout (speed, distance, a field's value), Esc leave | `ride.set`, `ride.play`, `ride.go`, `ride.look`, `ride.stop`, `ride.keep`, `ride.object`, `ride.end` | as fast as the flow, stretched to the seconds set; the view stays off the walls ([how](streamline-ride.md)) |
| a flight path of your own: a smooth curve through your points, open or a closed loop | Alt + F: click to add a point, click the line to add one between, drag to move, right-click to remove, type the coordinates; A adds one where you look from | `route.set`, `route.point`, `route.clear`; `ride.set` `route` flies it | up to 16 paths; one may go through a wall, the places are marked |
| a ready-made shape for it: a line from opening to opening or along an axis, a circle or a spiral round the model | Shape in the Flight path window; drag its two handles or set its values; Turn into points; Look at keeps one place in the middle of the view | `route.shape`, `route.set` `look` | a circle and a spiral look at their centre by themselves |
| a flight path from a file: a list of points (CSV) or a curve drawn in CAD (STEP) | File in the Flight path window: From a file…, Save as CSV…; Numbers in and Curve for the one just read | `route.load`, `route.save` | read back to the last bit; of a STEP file the longest curve that belongs to no face |
| a recorded flight as a path: fly the view yourself, it is smoothed and flown again, looking where you looked | Shift + R, or Record a flight in the Flight path window; fly by mouse, keys or SpaceMouse; Shift + R, Esc or Stop; then Smoothing, Look at: As you flew | `route.record`, `look` `flown` | within 0.1 % of its length and 3 degrees of the smoothed flight; the pace is the ride's, not the recording's |
| surface values (field on the walls) | Alt + U | `surface.set` | the file's own wall values (y+, wall shear) where written |
| datum surface (box, sphere, cylinder, added geometry) | Alt + D | `datum.set` | cut like a slice |
| derived fields | Derived fields… | `field.derive` | vorticity, Q, λ₂, helicity, total pressure, Cp, density gradient, turbomachinery, turbulence, wall distance, statistics |
| FoehnCraft's own quantities (y+, wall shear, heat flux, …) | Derived fields…, rows marked FoehnCraft | `field.foehn_derive` | runs the installed `foehn post derive` |
| your own formula | Field calculator… | `field.calculate`, `settings.keep_formula` | `mag(U)`, `p - 101325`, `grad`, `curl`, `div` |
| the liquid of a two-phase result, one closed surface that keeps its volume | Alt + W; right-click its row for its colour and the thin liquid | `liquid.set` | Properties: volume, pieces, bubbles, share thinner than the cells ([how](liquid.md)) |
| flames, smoke and fog from the result's fields: fire in the colour of its temperature, a glow in your own colour, smoke, fog | Alt + G; its window has each part's field, range, steepness, brightness or density | `gas.set` | Properties: the fields, and how far light gets in smoke and fog ([how and its limits](ray-tracing.md#flames-smoke-and-fog)) |
| schlieren, shadowgraph | Alt + K; Alt + Shift + K | `schlieren.set` | on planes, or along the line of sight (3-D) |
| the volume mesh's surface alone, hollow, beside STL and STEP geometries | Shift + T | `geometry.surface` | in the mesh's place, not together with it |
| see-through geometry, cutouts, added geometries (up to 16, several files at once) | Alt + T, Alt + O, Shift + G | `geometry.set`, `cutout.set`, `geometry.add` | |
| scenery round the model (a room, a table, a duct) | + in the tree, Scenery… | `geometry.add` `scenery: true` | drawn and shadowed; not picked, not cut, not part of Fit |
| a STEP file beside the mesh | Shift + G or Scenery… | `geometry.add` `path` (.step), `scale` | comes in at its true size: a STEP file is in metres, an STL in millimetres; right-click, Size for another factor |

A derived or calculated field joins the file's fields: you colour by it,
slice it, draw iso-surfaces, arrows and streamlines of it, and a session
file keeps how it was made.

### 4. Sprays and the run monitor ([post-processing § 11–12](post-processing.md#11-time-series))

| What | Window | Tool |
|---|---|---|
| a time series (FoehnCraft `series.json` or an output folder) | File ▸ Open time series…; Space plays, comma and full stop step | `series.open`, `series.play`, `series.go` |
| colour range over every step | the colour bar's Range: steps | `series.range`, `field.style` `range: steps` |
| spray parcels (`spray/parcels_<step>.vtkhdf`) | File ▸ Open spray parcels… | `parcels.open`, `parcels.set` |
| SPH particles (`sph/particles_<step>.vtkhdf`), with or without a mesh: spheres, or one surface that keeps their volume; one fluid of several | File ▸ Open SPH particles…; Results ▸ SPH particles; its panel gives the volumes, pieces and thin share, and saves the look as your default | `particles.open`, `particles.set`, `particles.clear`, `settings.set_default` kind `particles` ([how](liquid.md#the-liquid-of-sph-particles)) |
| injector devices (`spray/devices.vtu`) | File ▸ Open injector devices… | `devices.open`, `devices.set` |
| spray charts and statistics (`datums.csv`, `spray.csv`, histograms) | File ▸ Open the charts of a run… | `charts.open`, `charts.show`, `stats.at`, `charts.export` |
| run monitor: residuals, forces, monitors of up to six runs, live | File ▸ Open run…; Shift + L | `runs.open`, `runs.plot`, `runs.set`, `runs.refresh`, `runs.export` |

`series.open` opens the parcels, devices and charts of its folder too. The
run monitor needs no mesh: it reads FoehnCraft's CSV tables (with their
TOML header), `run.jsonl` or `flow.log`, follows running files every
second in the window, and writes PNG, SVG or CSV.

```sh
murmel run --script compare.json   # runs.open x2, runs.plot, runs.export
```

### 5. Picking, measuring, probes ([post-processing § 10](post-processing.md#10-probes-and-measurements))

| What | Window | Tool |
|---|---|---|
| pick a cell or a face, read it | click; Shift + click adds; the i button (or P) shows Properties | `select.pick`, `inspect.at`, `inspect.item` |
| distance, angle | M; Shift + M (point, vertex, point) | `measure.add`, `measure.snap` |
| probe: every field at a point | Shift + P, then click | `probe.add`, `probe.at` |
| a probe over the time series, as CSV | Probes, History…; Export CSV… | `probe.history`, `probe.export` |

Clicks snap to nodes, edge midpoints and face centres (hold Alt, Option on
macOS, for none). Typed points work too (`{"point": [x, y, z]}`, a node, a
face, a cell). A probe reads the cell holding the point: the cell's value
plus its gradient times the offset, as a finite-volume solver does.

### 6. Name the patches of an STL and write the surface file for KoflCraft ([patches.md](patches.md))

1. File ▸ Import ▸ STL surface… (`mesh.open`); holes, winding and volume
   are reported as warnings.
2. The Prepare for meshing panel opens at its Heal step when the checks
   found something to heal, else at Patches
   ([prepare-for-meshing.md](prepare-for-meshing.md),
   [heal-and-problem-zones.md](heal-and-problem-zones.md)). Heal lists
   what keeps KoflCraft from meshing, each item with **Go to** (J and
   Shift + J walk through them) and its repairs. **Auto** does only what
   cannot change the shape: near points joined, duplicate and zero-area
   triangles out, wound outwards. For the rest press the repair you want,
   or **Repair all as proposed**: a flat hole closes as a patch of its own,
   `opening`, which then needs a role; a curved one is filled smooth.
   Every repair is one step of Undo, and the STL is not touched: Save
   writes the healed surface. *What the solver takes as solid* draws a
   plane through the surface: blue is solid, light grey open, orange in
   doubt (a hole, shells over each other or a wrong winding is near);
   *distance* colours it by the distance to the wall. It is made again
   after every repair. Define patches (or Shift + B) starts picking. Pick tools: **Flat** (one flat
   face), **Smooth** (grows over edges flatter than 30°: a whole pipe wall
   in one click), **Normal**, **Box**, **Brush**. A name like `inlet`,
   `outlet_2`, `wall_x`, `symmetry` sets the role.
3. Auto in the Patches step: all the rest becomes walls (`prepare.auto`
   with step patches, which runs `patch.rest`). Undo and Redo in the foot
   row walk the panel's edits (`prepare.undo`, `prepare.redo`).
4. Look at *Numbers are* at the top of the panel: an STL says no unit and
   counts as millimetres. Choose centimetres, metres or inches when the
   size beside it is wrong (`prepare.set_unit`); KoflCraft makes the mesh
   in metres from it.
5. Save in the foot row, or Ctrl + S while the panel is open
   (`prepare.save`, the surface file `.vtkhdf`), and Export STL with named
   solids… (`patch.export_stl`, also writes KoflCraft's patch map
   `<name>.patches.json`). The Check step shows what is left.
6. Edges ([feature lines](../assets/help/en/feature-lines.md)): type the
   cell size the mesh will have and press Propose (or Auto): every line
   turning more than the slider's angle (40° unless saved otherwise) is
   kept (thick amber) or relaxed (dashed grey) with a reason. Click a
   line or drag a box, then K, R or U (back to automatic). Patch borders
   are always kept. Same in KoflCraft: the crate `mesh-features` is shared.
6. Small features: the list shows those that stop the mesh first, with
   the cell size that would resolve them; Go to (J), Let the mesh go over
   it, Back to automatic. A dead-end gap narrower than a cell is capped,
   a narrow ring at least the min size wide is resolved with cells of its
   width. Save writes surface file 1.1 with the lines.
7. Problem zones ([help](../assets/help/en/problem-zones.md)): red where
   KoflCraft stops, yellow where poor cells are likely, teal for a cap's
   preview with the removed gap outlined. The Check step lists them with
   their options: Cap, Let the mesh go over it, Allow smaller cells (the
   min size of the whole surface; give `kofl mesh` the same), Close it in
   the CAD (Save then writes `<surface>.cad-todo.toml`), Back to
   automatic.

Line tools: `edge.detect`, `edge.propose` (`cell_size`), `edge.set`
(`lines`, `class` keep / relax / auto), `edge.list`, `feature.small`
(`relax`, `auto`). Zone tools: `zone.list`, `zone.set` (`number`,
`option` cap / relax / smaller_cells / cad / auto), `zone.show`,
`zone.go`. Heal tools: `heal.check`, `heal.go` (`number`),
`heal.repair` (`repairs` safe / all, or `items` and `repair`),
`solid.set` (`axis`, `at`, `show` inside / distance), `solid.clear`; `kofl heal`
runs the same code.

Tools: `patch.select_plane`, `patch.grow`, `patch.select_normal`,
`patch.select_box`, `patch.brush`, `patch.rename`, `patch.set_role`,
`patch.merge`, `patch.clear`, `patch.rest`, `patch.undo`, `patch.load`,
`patch.save`, `patch.export_stl`, `patch.list`. Without a mouse, each pick
takes a seed point (`{"seed": {"point": [x, y, z]}}`): see the
[recipe](recipes/everyday.md#name-stl-patches). The patch colours stay
with the names, so the volume mesh KoflCraft makes keeps them.

### 6b. See and check a block topology for KoflCraft ([help](../assets/help/en/blocking.md), [requirements](requirements.md#3-blocking-editor))

The first MurmelCraft stage of the Blocking editor (M1; 18 stages in all): it shows a blocking,
picks its parts and checks it; building and changing blocks follow.

New to the editor? [The Blocking editor guide](blocking-tutorial.md) walks
through stages M1 to M4 on the tee of `test-fixtures/blocking/tee`, click
by click, with the keys of a Mac, and lists what is not built yet; a
window test walks it as written.

1. Prepare ▸ Open blocking… (`block.open`) opens a `topo.json`
   (`koflcraft.block-topology` 1.0). Its STL wall opens as the mesh and
   turns 35 % see-through; without one, a mesh must be open already
   (BLOCKING006). A STEP wall or an STL with a patch map is not read yet
   (BLOCKING003 says which).
2. The Blocking panel opens on the right. Block edges in front of the
   wall are drawn in full, those behind it dimmed and dashed, far ones
   faded, each with a halo; corners are marks. Resting the pointer
   2.5 s rocks the view a few degrees.
3. A click picks what is in front (corners before edges before faces);
   Pick sets one kind; Shift adds. The panel shows what is picked.
4. Check lists KoflCraft's check of the crate both tools share: counts
   when it passes, else each issue with its blocks. It warns only.
5. Look sets the cues and the wall's opacity; right-click keeps a value
   as your default. Save (Ctrl + S while the panel is open) writes the
   file; a session file keeps the blocking and its look.

Tools: `block.open`, `block.save`, `block.close`, `block.info`,
`block.check`, `block.select`, `block.pick`, `block.filter`,
`block.look`. Ids: `corner:<n>`, `edge:<a>-<b>`, `face:<a>-<b>-<c>-<d>`,
`block:<n>`, numbered as in the file from 0.

#### 2D blocks of a section (flat view)

1. `kofl mesh PART PLAN --cells quads --plan` writes `blocks.json` and
   `settings.json` into PLAN. Prepare ▸ Open blocking… (`block.open`)
   opens the `blocks.json`, or drop it on the window; `settings.json`
   must lie beside it (cell sizes and wall layers), else BLOCKING001.
2. An open mesh closes and the view turns straight to the section: block
   edges thick, cells thin, a round mark for a corner on a wall or on its
   wall layers and a square one for a corner inside. The view stays flat
   while the panel is open: a drag moves it, the wheel zooms.
3. The numbers are those of KoflCraft's `blocks.svg` and of `kofl section
   set-blocks`, from 1. Crowded numbers show when you zoom in.
4. Click a block or a corner, or a row of the panel; Shift adds. The
   panel gives a block's cells, corners and cell quality (the least
   scaled Jacobian) and a corner's place; a block with poor cells says so
   in the list.
5. Drag a corner to move it. Yellow lines show where the edges go; the
   cells are made again when you let go, Esc leaves the corner where it
   was. A corner on a wall slides along the wall. For exact places select
   the corner and set x and y in the panel.
6. Select one block and set its cells in the panel, each count named by
   the two corners it runs between. Counts are even: an odd one goes up
   by one. Blocks that share an edge share its cells, so others change
   along; *Last change* names them.
7. Right-click a block to split it where you clicked: by an upright or a
   level line, this block only or its whole row. The line shows in the
   view while the pointer is on the entry, and the entry of a row names
   how many blocks it cuts. The line lies on every second line of the
   cells, so the cells stay the same; a block needs 4 cells that way. A
   row ends at a wall, at free quads or at a corner where a line of the
   blocks goes on. *Split or delete* in the panel splits the selected
   block in the middle.
8. *Delete block* in the same menu, or the Delete key for the selected
   blocks: free quads take their place. After a split or a deletion
   corners, and after a deletion blocks too, have new numbers.
9. A change that would fold a block is refused with the reason
   (BLOCKING011), and the blocks stay as they were. A block with poor
   cells is allowed and marked in the list: Undo (Ctrl + Z) takes it
   back, Redo (Ctrl + Shift + Z) makes it again.
10. Save (Ctrl + S) writes `blocks.json` and its picture `blocks.svg`.
    `kofl mesh PLAN/blocks.json OUT` then makes the mesh of these blocks.
    `block.save` with a path in another folder writes `settings.json` too,
    and refuses when other settings lie there (BLOCKING005).

KoflCraft makes every change, with the code of `kofl section set-blocks`,
so both give the same blocks.

#### Corners (stage M2)

1. Prepare ▸ New blocking… (`block.new`) starts an empty blocking on the
   open mesh and writes it at once; an open STL becomes its surface
   `wall`. Open blocking… goes on with one.
2. Corners (Q) places a corner where a click lands: on a corner within
   8 pixels (it is picked), the work plane (the clip plane that cuts),
   else KoflCraft's curved wall, snapped to a corner of sharp lines, a
   triangle corner or a sharp line within 8 pixels, else on the wall,
   and tied there (file 1.3). Ctrl: the wall only. Alt: a free corner.
   Inside the wall by (`block.look` `inset`) puts it inside the duct,
   free. The panel takes typed coordinates too.
3. Move (V) drags a corner: tied, it slides on its wall or line; Alt
   frees it; free, it stays in the work plane or moves across the view.
   Dropped on a corner it is welded (one step with the drag).
4. Delete removes the selected corners nothing uses; the palette welds
   two selected corners or frees a tied one. Undo and Redo (Ctrl + Z,
   Ctrl + Shift + Z while the panel is open) walk the blocking's own
   history. Check warns about tied corners off their target.

Tools: `block.new`, `block.add_vertex`, `block.move_vertex`,
`block.remove_vertex`, `block.weld_vertices`, `block.set_tie`,
`block.undo`, `block.redo`, `block.tool`, `block.hover`.

#### Build (stage M3)

1. Corners (Q): click the four corners of one face, then the four
   across, in any order; the eighth click builds the block (the panel
   counts them, Esc clears). With four picked, a drag pulls the face
   into a block, read against its normal in space.
2. Section (X): the squared section of the duct under the pointer
   shows. A click places its four corners, tied to the duct's lines; a
   drag sweeps it along the duct into a block, stopping where the duct
   ends or branches.
3. Extrude (E): drag an outside face of a block; across a duct it is
   swept, corners kept on the lines and the wall. Shift: the whole
   front; Alt: straight along the normal.
4. Split (S): the cut through the chain under the pointer shows at the
   nearest cell border; a click cuts. Delete removes the selected
   blocks (the last too), else corners; Cells along the chain (with an
   edge selected) sets the cells of every block on it.
5. Faces of new blocks on the wall go to the wall's patch, the others
   to `open`. A drag is one step; every build is the shared crate's
   (KoflCraft stage K4's part for M3).

Tools: `block.ring`, `block.add_block`, `block.section`, `block.grow`,
`block.extrude`, `block.split_block`, `block.remove_block`,
`block.delete`, `block.set_count`; `block.hover` answers a `preview`.

#### Connect (stage M4)

1. Connect (B): click an outside face of a block (the panel names it;
   Esc forgets it), then a second one. What the second click would
   build shows under the pointer first.
2. Faces apart get a bridge between them (least twist, right-handed);
   faces that share an edge get the block in their corner, its two far
   corners settled on a corner within reach, else on a sharp line or
   the wall, tied.
3. A closed gap (all twelve edges already block edges) behind the first
   face: the panel says so, and a click on the same face again fills it.
4. Shift + click on the second face welds the first face onto it in one
   step: the blocks share the face, the cells keep the second block's
   counts.
5. Refusals (faces that share one corner, a weld that would flatten a
   block) show under the pointer and in the status bar. Every way is
   the shared crate's (KoflCraft BS-41).

Tools: `block.connect` (two faces, a click, or the two selected faces;
`weld`), `block.fill_gap`, `block.weld_faces`; `block.hover` answers a
`preview` with what a click would do.

### 7. Large meshes and blocked VTKHDF ([performance.md](performance.md), [blocked-vtkhdf.md](blocked-vtkhdf.md))

- Reading, surfaces, edges and cuts run on all threads; files are checked
  with BLAKE3 after the mesh shows.
- **Memory budget**: half the computer's memory unless set (Settings,
  Memory; `settings.set_memory`).
- A mesh beyond the budget that is a **blocked VTKHDF** file opens as an
  **overview**: its boundary with every cell field on it, no volume cells.
  Slices, iso-surfaces and arrows draw at once on a preview grid; the
  exact slices and iso-surfaces are then cut through the blocks of the
  file. Probes read the block holding them; streamlines are traced
  through the blocks they reach.
- A **box, sphere or slab region** (Alt + R, `region.set`) reads the cells
  of the blocks it touches; inside it everything works as on a small mesh.
- A large `.vtu` or OpenFOAM mesh is offered for conversion once to a
  blocked copy beside it. By hand:

```sh
murmel blocks make big/foehncraft.vtu --out big/foehncraft.blocked.vtkhdf
murmel bench run big/foehncraft.blocked.vtkhdf          # time each stage
```

KoflCraft and FoehnCraft write blocked VTKHDF themselves, so their large
files open as an overview without a conversion.

### 8. Pictures and movies ([export.md](export.md))

| What | Window | Tool |
|---|---|---|
| a picture, up to 32768 px (tiles past 8192), legend and axes optional, dpi; background the theme's gradient, transparent, a solid colour or your own gradient | File ▸ Export image… (Ctrl + Shift + E) | `export.image` `background` |
| a title, texts with fields ({file}, {field}, {step}, {sim_time}, {date}), the export's date and time; legend, triad and time at any of eight places, the colour bar lying, overlays larger or smaller | Export image or Export movie, Texts and layout | `export.image` `title`, `texts`, `timestamp`, `legend_at`, `legend_orientation`, `axes_at`, `time_at`, `overlay_scale` |
| a logo (PNG or SVG) at any place, a watermark (text or the logo) across the picture or in a corner | Export image or Export movie, Logo and watermark | `export.image` `logo`, `logo_at`, `logo_size`, `watermark`, `watermark_logo`, `watermark_mode` |
| a picture at a print size (A5 to A2, Letter, Tabloid, one or two journal columns, or your own in mm or inches) at its dpi; sharper edges by 2x or 3x supersampling | Export image, Print size and Supersampling (Export movie: Supersampling) | `export.image` `paper`, `landscape`, `print_width`, `print_height`, `print_unit`, `dpi`, `supersample` |
| a ray-traced picture: light from all sides, reflections, liquids and glass as light goes through them | Export image, Ray traced and Rays per pixel; its progress and Stop are in the window | `export.image` `ray_traced`, `rays` ([how and its limits](ray-tracing.md)) |
| a ray-traced movie; a stopped one goes on where it stopped, a series shows its stored steps only | Export movie, Ray traced and Rays per pixel | `export.movie` `ray_traced`, `rays` ([how](ray-tracing.md#movies)) |
| a picture as PNG, JPEG (quality), TIFF or WebP; the view and look kept in the file and brought back later | Export image, File type; File ▸ Export ▸ Restore view from picture… | `export.image` path extension, `format`, `jpeg_quality`, `recipe`; `export.restore_view` |
| see the picture before exporting; export the last picture again; copy the view with the export look | Export image (thumbnail, frame guide in the viewport); File ▸ Export ▸ Export again (Ctrl + Alt + E); Edit ▸ Copy the view with the export look (Ctrl + Alt + C) | `export.preview`; `export.image` |
| keep an export look: your default, named presets | right-click a value in Export image or Export movie: Save as default; Preset, Save preset | `settings.set_default` kind `export`, `export.preset_save`, `export.preset_list`, `export.preset_delete`, `export.image` `preset` |
| a quick screenshot of a file | | `view.screenshot` (`mesh`, `view`, `path`) |
| a movie: orbit, clip sweep, flight through saved views, the time series, a ride along a streamline with its stops | File ▸ Export movie… (Ctrl + Shift + M) | `export.movie` `motion` |
| a printed page, a PDF page | Ctrl + P; File ▸ Export ▸ Export PDF page… | `export.pdf`, `settings.set_page` |
| a chart, the run monitor's plots | Save… in the panel | `charts.export`, `runs.export` |

MP4 needs `ffmpeg` on the computer (`brew install ffmpeg`); GIF and PNG
frames need nothing. Headless pictures need a GPU, or Mesa lavapipe on a
Linux server.

### 9. Sessions ([sessions.md](sessions.md))

Ctrl + S (`session.save`) writes a `.murmel` file (readable JSON): the mesh
(and its digest), camera, display, clip planes, slices, iso-surfaces,
arrows, streamlines, surface values, datum surfaces, cutouts, added
geometries, schlieren, the liquid, flames and smoke, parcels, SPH particles, devices, the time series and its step,
regions, measurements, probes, saved views, each field's style, and how
each derived and calculated field was made. File ▸ Open loads it
(`session.load`); a changed mesh gives the warning SESS003.

Your **defaults** are separate: right-click a value (arrow density, slice
look, colour map, …) and save it as your default (`settings.set_default`);
they live in `settings.toml`.

**A new version keeps your settings, if you want.** The settings are not
part of the program, so a new or fresh install finds those of the version
before. At the first start of another version MurmelCraft asks once: *Keep
my settings*, or *Start with the built-in settings*
(`settings.carry_over`). Either way a copy of the old files stays beside
them (`settings-1.1.0.toml`, `navigation-1.1.0.toml`). Chats and the list
of recent files are not touched.

**While you wait.** Work that takes longer than half a second beside the
window (opening, converting, reading blocks, cutting, a movie, a range
over all steps, `foehn post derive`) shows a **ring** beside the pointer,
and a large one in the empty view while a mesh opens. Where the progress
is known, it closes as far as the work is done; otherwise it turns. A mesh
in our formats, OpenFOAM or Fluent, a conversion and a block read have a
known progress (the status bar says the percentage); a STEP file, an STL,
an overview and `foehn` do not. Work that failed or was cancelled turns it
red, and then the message shows. The status bar says the same in words,
with **Cancel**. Settings ▸ *Busy
indicator* (or the search, a right-click on the large ring,
`settings.set_busy`) changes it to a **beer glass** that fills with the
work, gets a crown of foam when it is done, and empties and turns red when
it failed; both can be kept still. Neither is ever in an exported picture
or movie.

**Tips and tricks.** When the window starts empty, a small window shows
one trick, a new one each time, with *Try it* where a click can show it
(a line says what it did, then the next trick comes); it leaves when you
open something. Its box, or the one in Settings ▸
*Tips*, turns that off (`settings.set_help`), and Help ▸ *Tips and tricks*
brings it back.

**Slow actions on a large mesh** (from about 200,000 cells and faces:
colouring, derived fields, slices, iso-surfaces, arrows, streamlines,
regions, adding a geometry, the lines and the flow space of a surface, undo
and redo) run beside the window. The scene stays as it was until the action
is done, you turn and zoom meanwhile, and **Cancel** (or Esc) leaves
everything as it was. What you ask for next waits behind it, in the order
you asked; the status bar says how many wait. An agent and the chat get
their answer when their action is done (`TOOL003` when you cancelled it).

### 10. Agents, MCP and `--live` ([agents.md](agents.md), [mcp.md](mcp.md))

| | `murmel mcp --root DIR` | `murmel mcp --live --root DIR` |
|---|---|---|
| What the assistant drives | a session of its own, no window | your open window |
| You see | the screenshots it returns | every step as it happens |
| Undo | within its session | Ctrl + Z in the window |
| Stop | end the assistant | **Stop** in the status bar |
| Paths | only below the roots (MCP001) | the same |
| Settings | for that session only (SET001) | for that window run only (SET001) |
| Platforms | macOS, Linux, Windows | macOS and Linux (no Windows bridge yet) |

```sh
claude mcp add --scope user murmelcraft-live -- "$PWD/target/release/murmel" mcp --live --root ~/murmel-work
```

The window listens while Settings ▸ Agents ▸ *Let agents drive this
window* is on (the default). [chats.md](chats.md) shows four recorded
chats with every call.

### 11. Porous structures ([KoflCraft's porous.md](https://github.com/chiefenne/KoflCraft/blob/main/docs/porous.md))

1. Geometry ▸ Porous structure ▸ New TPMS lattice, New honeycomb, or
   Open porous structure… (`porous.new`, `porous.open`): KoflCraft's
   `koflcraft.porous` file, checked as KoflCraft checks it. A mesh need
   not be open; without one the view frames the structure.
2. The Porous structure panel (docked at the right edge; Detach puts
   it in a window of its own, Dock or closing that window brings it
   back) changes the type (nine TPMS or your
   formula) or the honeycomb's shape, the form (sheet, network, surface
   only), the cell size (one or each axis), the wall, the level, cpsi or
   pitch, the fillet, and the cells shown (`porous.set`). The preview is
   a ray cast of KoflCraft's own field on the GPU (the WGSL its crate
   `mesh-porous` writes), so each change shows on the next frame; a
   change KoflCraft refuses leaves the structure as it was and says why
   (PORO001).
3. Exact surface… (`porous.surface`) makes the triangles KoflCraft's
   `kofl porous cell` makes, writes an STL with KoflCraft's report
   (porosity, wetted area, hydraulic diameter), and shows it beside the
   open mesh as a geometry, or opens it as the mesh.
4. Save porous structure as… (`porous.save`) writes the file
   `kofl porous inspect` and `kofl porous cell` read.
5. **In a housing.** With the housing's STL or STEP file open, Put into
   the open surface (or Put into a housing file…; `porous.house`) fills
   its inside with the structure, cut to the wall and joined to it. An
   STL is taken in millimetres unless you choose cm, m or in; a STEP
   file brings its own unit. The surface may be the housing's metal,
   open at its ports, or the space inside it, closed at the ports
   (Surface is Metal or Space inside; found by itself), the latter with
   a wall of your thickness round it if you want one. The panel's
   Housing rows then hold:
   - **Draw**: the structure alone in the see-through housing, or With
     its housing: the one solid they become. Clip it to look inside.
   - **Ports**, found from the openings: a name, inlet or outlet, free
     space between the port and the structure, and which passage it
     feeds. A and B are the two sides of a TPMS sheet, or two sets of
     channels in a checkerboard; a port that feeds only one closes the
     other with a seal, so two fluids can share the structure.
   - **Join**: a fillet where the walls meet, walls that grow thicker
     towards the housing, a closed layer on the housing's wall, and for
     honeycombs which cut channels are filled. A new lattice starts
     with fillet and thickening, a honeycomb with the closed layer;
     Usual join brings that back.
   - **Cells start at** and **Along** move and turn the pattern.

   Exact surface… then writes housing and structure as one closed solid
   (what `kofl porous body` writes) with its report: whether it is
   closed and in one piece, the passages with the ports each reaches,
   and closed pockets. It takes some seconds, up to about a minute for
   fine walls. Take out of the housing (`porous.unhouse`) shows the
   plain cells again.

6. **Grading.** Geometry ▸ Porous structure ▸ Walls and cells that
   change across the part… opens the panel at its Grading section
   (`porous.grade`). Choose what changes:
   - **Walls**: the wall of a sheet or a honeycomb. A network has no
     wall; there you set the length by which its struts grow.
   - **Cells**: the cell size, along each axis on its own. *Whole cells
     round the z axis* bends the lattice into rings, as for a pipe; its
     cells then change along r and z.
   - **Second type** (TPMS): a type the first one turns into, by its
     share from 0 to 1.

   For each of them pick a curve along x, y, z or r (the distance from
   the structure's z axis): constant, linear, power, smooth step, or
   points. Drag the points in the picture; double-click adds one,
   right-click takes one away, and the same numbers stand below as
   boxes. The dashed line is the size set above. Values are factors on
   that size, or lengths added to it; the switch turns the curves into
   the other kind.

   A **formula** goes where curves cannot: thicker towards the housing
   (`1 + 2 * exp(-d_housing / 3)`), smaller cells near a port
   (`mix(0.6, 1, smoothstep(0, 20, d_inlet))`) or near a point, an axis
   or a plane you add under *Measure from*. The panel lists the names
   you can use.

   The lines below the curves say what came of it: the thinnest and
   thickest wall and the smallest and largest cells, with their places
   as tips. Nothing is limited silently: a wall that vanishes or closes
   its passages is named in red with its place, and drawn as it is.
   Walls stay as thick as asked however the cells change. A curve of
   the cells is met exactly; a formula of the cells is met as nearly as
   cells can without tearing, and the panel names the largest
   difference (KoflCraft's
   [porous.md](https://github.com/chiefenne/KoflCraft/blob/main/docs/porous.md)
   has the method). Such a formula is solved in the whole part, which
   takes a fraction of a second, so a curve dragged beside one follows
   when you let go. *Even everywhere* takes the grading away.

The structure is drawn in the numbers of its file (a 5 mm cell spans 5
units); in a housing opened as the mesh, in the housing's. Several zones
come in a later stage of the porous plan.

### 12. Materials and light ([render.md](../assets/help/en/render.md))

1. View ▸ Render settings ▸ Render settings… opens the Render settings
   panel (docked at the right edge; Detach puts it in a window of its
   own, Dock brings it back, Hide closes it; `window.render`).
2. **Light** (`render.set`): Head light (the flat look of earlier
   versions, for reading meshes and results), Studio (a key, a fill, a
   rim and a strip light over a grey surround), Soft box (one large
   soft light) or Outdoor (sun and sky). The exposure brightens or
   darkens by stops (−3 to +3); *Lights follow the view* keeps them
   where they are on the screen while you orbit, off fixes them to the
   model (Z up).
3. **Material** (`render.material`): for every surface, the porous
   structure or one item (the mesh, an added geometry, a slice, an
   iso-surface, streamlines, surface values, a datum surface, arrows,
   parcels, devices, the liquid of a two-phase result or of SPH
   particles). Twenty presets (matte, satin, plastic, rubber,
   ceramic, glass, water, oil, fuel, syrup, milk, liquid metal, chrome, steel, brushed steel, aluminium, titanium,
   gold, copper, brass), then your own colour, metal, roughness, clear
   coat and its roughness, and opacity. An item's menu in the model
   tree has Material… for it. *Back to every surface's* takes an item's
   own material away; the 15 items with their own are the most a
   picture draws (LOOK002).
   **Clear: bends the light** makes a clear body (water, oil, fuel,
   syrup and glass are): with a light other than the head light, what
   lies behind is seen bent through it by its index of refraction, its
   rim mirrors, and its colour deepens with the way through, over
   *Colour depth* (`tint_depth`) in model units. Four clear bodies
   behind one another are told apart; no caustics
   ([how and its limits](liquid.md#the-look-water-oil-and-glass)).
   **Smooth shading** (on unless switched off, with every light)
   blends the normal at each point from the faces meeting there
   (Phong 1975), so a curved surface looks curved while its outline
   stays as meshed; faces meeting at more than *Sharp edges from*
   (30°) keep their edge. Switch it off to see each face of the mesh.
4. **Sun and shadows** (`render.set`, not with the head light): the
   main light of each environment (the studio's key, the soft box, the
   sun outdoors) is a sun you move by azimuth (round the up axis,
   negative to the left) and elevation (above the horizon). It casts
   shadows between the parts with soft edges as wide as the light is
   large, and a shadow on a ground under the model's lowest point.
   Ambient occlusion darkens the surround's light where something
   near hides it (from 24 directions, fading with distance). All of
   these take in everything drawn, added geometries reaching past the
   mesh too. Its maps are drawn again only when what
   is shown changes (not while a clip plane is dragged), so orbiting
   costs nothing extra. The sun's map is drawn again when the sun moves
   against the model: every frame of an orbit while the lights follow
   the view, never while they stay with the model.
5. **Your own sky** (`render.set` `sky`; *Your own sky…* in the panel,
   View ▸ Render settings ▸ Open a sky…): a panorama from a Radiance
   file (`.hdr`) lights the model and is mirrored in it, live and ray
   traced. The sun azimuth turns it; *Show the sky behind the model*
   (`sky_behind`) puts it in place of the background. Only its path is
   kept in session files and defaults
   ([how and its limits](ray-tracing.md#a-sky-of-your-own)).
6. **Floor** (`render.set` `floor`, off unless switched on, with every
   light): a visible plane under the model's lowest point that takes
   its shadows in place of the ground's darkening. *Floor height*
   (`floor_height`, model units) raises or lowers it; its material is
   the *Floor* entry of the material list (`render.material` item
   `floor`). Seen from below it fades away. It is scenery only: not
   picked, not cut, not part of Fit. **Up direction** (`up`, Z unless
   changed) says where the floor, the ground and the sun's height are
   measured from, for a model that stands on another axis; it does not
   turn the view.
7. *Save as my default* keeps the light, your own sky, the sun, the floor, the up
   direction and the material for new sessions (`settings.set_default` kind `view`).

The shading is the metal and roughness model of Burley (2012) and
Karis (2013), lit by the environment with Karis's split sum and the
Khronos PBR Neutral tone mapping; the shadows a shadow map (Williams
1978) filtered by percentage-closer soft shadows (Fernando 2005), the
occlusion the depth-map method of Pharr and Green (GPU Gems, 2004).
Faces coloured by a field always stay matte and take no shadow, so their colours read against the colour bar (the
maintainer's card); a material still changes their opacity. The head
light shows a material's colour and opacity only. Undo takes back each
change, and session files keep the light and the items' materials
(format 1.34), the sun and its shadows (format 1.35) and smooth
shading (format 1.36) the floor and up direction (format 1.37), which added geometries are scenery and their size factors (format 1.38). SPH
particles are kept since format 1.39, their surface and section since 1.40,
clear materials and the particles' own since 1.58, your own sky since 1.59, flames and smoke since 1.60.

## What works with what

**yes**: works and is tested. **limited**: works with the limit in the
note. **no**: refused or not built. **?**: not refused, but not tested
(try it). **–**: does not apply. The "no" and "limited" cells were checked
by running the tools on the test fixtures (`murmel run --script`), not
only in these docs.

### A. Where the mesh comes from

KC poly: KoflCraft polyhedral mesh. KC block: KoflCraft block-structured
(hexahedral) mesh. FC result: FoehnCraft `fields.vtkhdf` (on either kind of
mesh). OF / Fluent / VTK: imported. STL: an STL or a surface file.
Overview: a blocked VTKHDF file beyond the memory budget, no region read.

| Feature | KC poly | KC block | FC result | OF | Fluent | VTK | STL | Overview | Note |
|---|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|---|
| colour by patch, role | yes | yes | yes | yes | yes | yes | yes | yes | |
| colour by cell type, zone | yes | yes | yes | yes | yes | yes | – | ? | an STL has no cells; overview: the boundary's cells |
| quality, threshold | yes | yes | yes | yes | yes | yes | – | no | overview: no cells read (a region gives them) |
| colour by block, explode | limited | yes | limited | limited | limited | limited | – | ? | category needs a whole-number cell field (`BlockId`); explode by zone works everywhere |
| clip planes | yes | yes | yes | yes | yes | yes | yes | yes | |
| result fields (colour, slices, iso, arrows, streamlines) | limited | limited | yes | no | no | yes | no | limited | KoflCraft meshes: only the data in the file; OF and Fluent: mesh only; overview: see matrix B |
| derived fields, calculator | limited | limited | yes | no | no | yes | no | limited | needs the input fields; overview: see matrix B |
| liquid of a two-phase result | – | – | yes | no | no | yes | no | no | needs the liquid's share in the cells (LIQUID001, LIQUID002) |
| flames, smoke and fog | – | – | yes | no | no | yes | no | no | needs a field in the cells or at the nodes (GAS001, GAS002) |
| schlieren on planes / line of sight | – | – | yes | no | no | yes | no | no | needs a density or temperature in the cells (SCHL001, SCHL004) |
| picking, measuring | yes | yes | yes | yes | yes | yes | yes | limited | overview: faces only until a region reads cells |
| probes | yes | yes | yes | yes | yes | yes | no | yes | STL: no cells (MEAS002); overview: reads the block |
| regions of interest | yes | yes | yes | yes | yes | yes | – | limited | overview: box, sphere, slab only (REGION004) |
| patch naming (`patch.*` edits) | no | no | no | no | no | no | yes | no | surface models only (PATCH005); `patch.list` reads every mesh |
| feature lines, small features (`edge.*`, `feature.small`) | no | no | no | no | no | no | limited | no | surface models only (PATCH005); triangles only and manifold (PREP004) |
| convert to blocked (`blocks.make`) | yes | yes | yes | yes | limited | yes | no | no | Fluent: open it first, then convert the open mesh; STL: no volume cells (BLOCK003) |
| sessions | yes | yes | yes | yes | yes | yes | limited | yes | STL: patch edits are not in the session; save the surface file |
| pictures, movies | yes | yes | yes | yes | yes | yes | yes | yes | needs a GPU (or lavapipe) |

### B. Large meshes: whole, overview, overview with a region

| Feature | Whole mesh | Overview | Overview + box/sphere/slab region | Note |
|---|:-:|:-:|:-:|---|
| field colouring | yes | yes | yes | overview: each cell field on the boundary face of its cell |
| slices, iso-surfaces | yes | limited | yes | overview: preview grid at once, the exact cut through the blocks follows |
| arrows | yes | limited | yes | overview: they stay on the preview grid |
| streamlines | yes | limited | yes | overview: traced through the blocks, at most a quarter of the budget (BLOCK006) |
| ride along a streamline | yes | limited | yes | overview: along a line of a set, at an even pace when the set is not coloured by the speed; a line through a point needs a region's cells (RIDE003) |
| flight path of your own | yes | yes | yes | also on a surface, and without a mesh round an added geometry; on an overview at an even pace, without the flow's speed |
| surface values | yes | yes | yes | |
| datum surfaces | yes | no | yes | overview: accepted but not drawn yet |
| derived fields (`field.derive`) | yes | no | yes | overview: refused (FIELD005, no cell velocity or pressure) |
| field calculator | yes | limited | yes | overview: boundary fields only, no `grad`, `curl`, `div` (FIELD013) |
| liquid of a two-phase result | yes | no | ? | overview: LIQUID002; with a region untested |
| flames, smoke and fog | yes | no | yes | overview: GAS002; with a region: its cells only |
| schlieren on planes | yes | no | yes | overview: SCHL001 |
| schlieren along the line of sight | yes | no | no | SCHL004, also with a region |
| quality colouring, threshold | yes | no | yes | |
| picking | yes | limited | yes | overview: faces, no cell |
| probes | yes | yes | yes | overview: reads the block holding the point |
| zone, patch or picked-cell regions | yes | no | no | REGION004: box, sphere, slab only |
| clip planes, cutouts | yes | yes | yes | |
| sessions, pictures | yes | yes | yes | |

### C. Clip planes, regions and cutouts with the other tools

| Tool | Clip, crinkle | Clip, flat | Region | Cutout | Note |
|---|:-:|:-:|:-:|:-:|---|
| picking | yes | yes | yes | yes | picks what is drawn; a flat section picks its cell; clicks pass through a cutout |
| measuring | yes | yes | ? | yes | snaps to what is drawn; typed points always work |
| probes | yes | yes | yes | yes | a typed point is found in the whole mesh, also in the cut-away part or outside the region |
| slices, iso-surfaces, arrows | yes | yes | yes | yes | arrows are cut as their slice; region: only its cells |
| surface values, datum surfaces | ? | yes | yes | yes | documented for flat planes; crinkle untested |
| liquid of a two-phase result | yes | yes | yes | yes | cut open, not capped; its volume stays that of the whole |
| flames, smoke and fog | yes | yes | yes | yes | cut flat at the plane also with crinkle; region: only its cells |
| streamlines | yes | yes | yes | yes | region: lines stop at its border |
| ride along a streamline | yes | yes | yes | yes | it flies along the whole line, also where a clip plane or cutout cut the mesh away |
| spray parcels, devices | yes | yes | ? | yes | parcels on the cut-away side are left out |
| SPH particles | yes | yes | no | yes | planes and cutouts that cut results leave out the particles whose centre is cut away, each drawn whole or not at all; their own slab works without a mesh; the liquid's surface and section are cut smoothly at a plane; a region does not cut them |
| schlieren along the line of sight | no | no | yes | ? | the image sums the whole volume; clip planes do not cut it |
| movie, clip sweep | yes | yes | ? | ? | `export.movie` `motion: clip` |
| movie of a ride along a streamline | yes | yes | yes | yes | `export.movie` `motion: ride`; as the ride itself |
| porous structure preview | cut flat | cut flat | no | yes | planes and cutouts that cut geometries show the walls' section; a region does not cut it; its exact surface is a geometry, cut as one |

A plane or cutout cuts everything unless its targets say otherwise
(`targets: geometry`, `results` or a list of item ids).

### D. Sprays and time series

| Feature | One result | Time series | Note |
|---|:-:|:-:|---|
| spray parcels | yes | yes | each step's parcel file, settings kept |
| SPH particles | yes | yes | each step's particle file, settings kept; needs no mesh and no fields file |
| injector devices | yes | yes | stay at every step |
| spray charts and statistics | yes | yes | the chart's cursor follows the step |
| derived and calculated fields | yes | yes | made again from each step's values |
| slices, iso-surfaces, arrows, streamlines | yes | yes | the display stays, the values change |
| ride along a streamline | yes | yes | along the line of the step shown, not a particle's path through time |
| liquid of a two-phase result | yes | yes | made again at every step, its look kept |
| flames, smoke and fog | yes | yes | made again from each step's values; give From and To yourself, so that the steps compare |
| schlieren | yes | yes | made again at every step |
| units of the values shown (°C, bar, …) | yes | yes | also the parcels', the particles' and the probe history's |
| colour range over all steps | – | yes | `range: steps` |
| probe history and CSV | limited | yes | one result: the step shown only |
| movie of the steps | – | yes | `export.movie` `motion: series` |
| sessions | yes | yes | the series and its step are kept |
| parcels or devices without a mesh | yes | yes | shown alone; streamlines and the domain around them need the mesh |
| OpenFOAM time folders | no | no | not read as fields |
| overview of a large mesh | yes | ? | |
| run monitor | yes | yes | needs no mesh; separate from the series |

### E. Window, `murmel` and MCP

| | Window | `murmel call` | `murmel run --script` | `murmel mcp` | `murmel mcp --live` |
|---|:-:|:-:|:-:|:-:|:-:|
| every tool of the registry | yes | yes | yes | yes | yes |
| state from one call to the next | yes | no | yes | yes | yes |
| undo and redo | yes | no | yes | yes | yes |
| mouse work: drag handles, rubber band, brush, SpaceMouse | yes | limited | limited | limited | limited |
| pictures and screenshots | yes | yes | yes | yes | yes |
| movies | yes | yes | yes | yes | limited |
| long jobs with Cancel (movie, `foehn`, probe history, block reads) | yes | limited | limited | limited | yes |
| settings saved to `settings.toml` | yes | yes | yes | no | no |
| any path | yes | yes | yes | no | no |
| Windows | yes | yes | yes | yes | no |

Notes: `murmel call` runs each call in a session of its own (use `mesh`
and `view` inputs for one-shot screenshots, or a script). Mouse work
without a window takes typed values instead: offsets and angles for
planes, `ndc` screen points, `from_ndc` and `to_ndc` for a box, seed
points for patch picks. Without a window a long job runs to its end and
the call waits. `--live` waits at most two minutes for a call (LIVE002),
so long movies belong to the headless server. MCP and `--live` confine
paths to `--read-root` and `--write-root` (MCP001) and never write your
settings (SET001). `--live` has no bridge on Windows yet (LIVE001).

### F. Without a mesh

A porous structure, SPH particles, added geometries (a housing from an
STL or STEP file), spray parcels and injector devices can each stand
alone. Only what reads the mesh's own cells, faces or fields waits for a
mesh; the list with its reasons is
[`needs.rs`](../crates/murmel-tools/src/needs.rs), the menus grey out by
that list alone, and a test holds every command against it.

| Works without a mesh | Needs a mesh, and why |
|---|---|
| view, fit, zoom to box, saved views, SpaceMouse | – |
| clip planes, cutouts | regions, threshold, exploded view: they pick from its cells |
| add, show, hide, colour and fade geometries and scenery | patches, feature lines, problem zones, Prepare for meshing: they work on its faces |
| porous structures, SPH particles, parcels, devices, time series of them | slices, iso-surfaces, datum surfaces, the liquid, flames and smoke: made from its cells |
| render settings, materials, light | field colouring, derived fields, calculator, arrows, streamlines, schlieren, surface values: they read its fields |
| pictures, movies, print, PDF, sessions | measurements and probes: their points snap to it |
| Run monitor, spray charts, chat, settings | – |

## Typical workflows

| Goal | Chain |
|---|---|
| check a KoflCraft mesh | `mesh.open` → `display.color_by` quality → `inspect.quality` → `display.threshold` → `clip.set` flat → `select.pick` the worst cells |
| first look at a result | `mesh.open fields.vtkhdf` → `display.color_by` field → `slice.set` → `arrows.set` → `export.image` |
| vortex picture | `field.derive q-criterion` → `iso.set q_criterion` above 0 → `display.color_by` speed → `geometry.set see_through` → `export.image` |
| inside a closed duct | `slice.set` series → `cutout.set` → `stream.set` seed patch inlet, tubes → `export.movie` orbit |
| the same flight along your own way | `route.set` with `points` → `ride.set` with `route` → `ride.stop`, `ride.keep` → `export.movie` ride |
| two designs on the same flight | `route.save` → `mesh.open` the other → `route.load` → `ride.set` with `route` → `export.movie` ride |
| a flight you know the places of, seen as you say | `route.record` with `places`, `aims`, `seconds` → `ride.set` with `route` → `export.movie` ride |
| flight through a passage | `stream.set` → `ride.set` → `ride.stop`, `ride.keep` per place to look around → `export.movie` ride |
| wall values | `surface.set` → `display.color_by` `y_plus` or `wall_shear_stress` (`field.foehn_derive` when the file has none) |
| two-phase (VOF) run | `series.open` folder → `liquid.set` → `inspect.item` `liquid` for its volume → `export.movie` series |
| fire or explosion | `mesh.open` → `geometry.add` what stands round it → `gas.set` fire, then smoke → `render.set` a light, exposure below 0 → `export.image` `ray_traced` |
| compressible flow | `mesh.open` → `schlieren.set` look knife_edge → (3-D) `line_of_sight` → `export.image` |
| spray run | `series.open` folder → `parcels.set` colour by diameter → `charts.show` → `export.movie` series |
| SPH run | `series.open` folder → `particles.set` form surface, colour, section or slab and a fixed range → `export.movie` series |
| solver convergence | `runs.open` (two runs) → `runs.plot` → `runs.export` csv |
| a part drawn as metal to KoflCraft | `mesh.open part.step` → `flow.propose` (or `flow.find`, `flow.mark` per opening) → `flow.edit` name, role, duct → `flow.use` → `flow.save` → `kofl mesh part.flow.toml out` |
| an assembly to KoflCraft, one mesh per fluid | `mesh.open exchanger.step` → `flow.propose` → `flow.gap` close or keep → `flow.space` name each → `flow.solid` materials → `flow.save` → `kofl mesh exchanger.flow.toml water --space water`, `… air --space air` |
| STEP model of the fluid itself to KoflCraft | `mesh.open part.step` with `resolution` → `patch.select_plane` per opening → `prepare.auto` `{"step": "patches"}` → `patch.save part.json` → `kofl mesh part.step out --patches part.json` |
| STL to KoflCraft | `mesh.open part.stl` → `patch.select_plane` / `patch.grow` per opening → `prepare.auto` `{"step": "patches"}` → `edge.propose` `{"cell_size": …}` → `edge.set` / `feature.small` where needed → `prepare.save` `{"path": …}` + `patch.export_stl` → `kofl mesh` |
| see the 2D blocks of a section | `kofl mesh PART PLAN --cells quads --plan` → `block.open PLAN/blocks.json` → `block.select` → `export.image` |
| change the 2D blocks of a section and mesh them | `block.open PLAN/blocks.json` → `block.change` → `block.save` → `kofl mesh PLAN/blocks.json OUT` |
| check a blocking for KoflCraft | `block.open topo.json` → `block.check` → `block.select` / `block.pick` → `export.image` → `block.save` → `kofl mesh` |
| block a duct for KoflCraft | `mesh.open wall.stl` → `block.new` → `block.section` `{"point": …}` → `block.grow` `{"distance": …}` → `block.extrude` → `block.set_count` → `block.save` → `kofl mesh` |
| a 50 M cell result | `blocks.make` (if not blocked) → `mesh.open` (overview) → `slice.set` → `region.set` box → `field.derive` → `probe.add` |
| the same picture every run | a `murmel run --script` file of the calls above, run after each FoehnCraft run |

## Does not work yet

| Combination | Status | Way around today |
|---|---|---|
| OpenFOAM time folders as fields | not built | write the time step as a `.vtu` from OpenFOAM and bring it in with File ▸ Import ▸ VTK file… |
| Fluent results (`.dat`, `.cas.h5`, `.msh.h5`) | not built | export VTK from the solver; Fluent's HDF5 format needs a sample file |
| derived fields, schlieren and grad formulas on an overview | refused | draw a box, sphere or slab region first |
| schlieren along the line of sight on an overview, also with a region | refused (SCHL004) | open the mesh whole, or use schlieren on planes in a region |
| the liquid of a two-phase result on an overview | refused (LIQUID002) | open the mesh whole |
| flames, smoke and fog on an overview | refused (GAS002) | a region |
| light of the flames on what stands round them in the live picture | not drawn | Ray traced in the Export image window |
| a ray-traced picture of the porous structure, a blocking's lines or the line-of-sight image | the first two left out, the last drawn as always | leave Ray traced off |
| datum surfaces on an overview | accepted, not drawn | a region, or a slice |
| zone, patch or picked-cell regions on an overview | refused (REGION004) | a box, sphere or slab around them |
| patch edits on a volume mesh | refused (PATCH005) | name the patches on the STL before meshing |
| STL patch names in a session file | not kept | save the surface file (`prepare.save`) and open that |
| feature lines on a surface with a non-manifold edge or a facet that is not a triangle | refused (PREP004) | repair the STL first; KoflCraft refuses such a surface too |
| a double-click selecting a chain of lines; filter chips by kind in Small features | not built | select with Shift + click or a box; the "only those that stop the mesh" switch |
| Heal repairs on the triangles of a STEP file | refused (PREP011): they are cut from the CAD faces | mend the CAD model, or save it as a surface file and heal that |
| an edge of more than two triangles that no fin explains, several closed pieces | listed, no repair | mend it in the CAD tool; KoflCraft meshes one closed shell |
| a problem zone resolved with a cell size of your own | greyed: `kofl mesh` does not read it from the file yet | Allow smaller cells (the min size), and the same `advanced.thickness.min_size` for `kofl mesh` |
| a click on a zone in the view | not built | the zone list in the Check step, Go to |
| the flow space of an STL housing, or around a body; the metal as a region | not built: stages 4 to 6 of the [plan](requirements.md) | the spaces inside the solid parts of a STEP file, one mesh per fluid |
| a gap between two parts whose sides are not parallel | listed, but only to keep (FLOW006) | keep it, or close it in the CAD tool |
| an opening in a part cut in half, or one whose edges do not close | refused (FLOW002) | close it in the CAD tool |
| a flow space file after the STEP file changed | refused (MESH035, FLOW005): its edges may have other numbers | mark the openings again |
| kept, relaxed and allowed places (Edges, Small features) in a flow space file | not kept there | `patch.save` a surface file; `kofl mesh` finds the lines of the CAD faces itself |
| spacing the cells along an edge of 2D blocks | not built yet: they are spread by the cell sizes of `settings.json` | a finer size there, or a split and other counts |
| edge shapes, paths, O-grids, mirror and copy | not built: stages M5 to M10 of the Blocking editor | build and connect block by block (Corners, Section, Extrude, Connect), or edit the `topo.json` in KoflCraft and open it again |
| naming the patch of new faces off the wall | not built: they go to `open` | KoflCraft's `block.set_faces`, then open the file again |
| a blocking's STEP wall; the patch map of an STL wall | not read yet (BLOCKING003): waits for KoflCraft's stage K3 | open an STL of the same wall as the mesh first, then the blocking; an STL wall itself opens |
| hover highlight, box selection and chain by double-click of block items | not built | click, Shift + click, the Blocks list |
| the rock view while a key is held | not built (comes with the editor's own keys) | rest the pointer 2.5 s |
| `--live` on Windows | not built (LIVE001) | `murmel mcp` headless |
| units in the numbers tools return, in CSV files and in formulas | as in the file, on purpose: scripts and files stay in SI | read them in the window or a picture |
| several windows for one `--live` agent | not built (LIVE003) | one window listens |
| a derived quantity of a calculated field found by name | not found (FIELD005) | name it: `field.derive` `{"velocity": "U2"}` |
| SpaceMouse on Windows and Linux | not built | macOS through the 3Dconnexion driver |
| MCP cancellation | not built | keep calls short; long movies headless |
| a porous structure in a session file | not kept | save it (`porous.save`) and open it again (`porous.open`) |
| clicks and probes on SPH particles | not built: they pass through them | read values from the colour bar and `particles.set` `slab`, `body` |
| the surface or a section of a two-dimensional SPH run | refused (SPH004): a flat layer of particles has no surface | the particles at size 1 to 1.5 (`particles.set` `scale`) |
| the surface of SPH walls | not built: walls stay spheres | open the geometry with the particles |
| shadows cast by SPH particles | not built | — |
| clicks, measurements and probes on the porous preview | not built: they pass through it | make the exact surface (`porous.surface`): clicks land on it |
| several zones shown at once | a later stage of the porous plan | the first zone of the file is shown |
| cells of any size everywhere at once | limited: neighbouring cells share their walls, so a size by formula is met as nearly as they can (`porous.status` `graded` `farthest_from_asked`) | curves along the axes are met exactly; change the size over more cells |
| undo of a change of the porous structure | not built: the structure is a file's content | save a version first (`porous.save`) |
| a housing whose inside is not closed off by its ports, or whose surface has holes | refused with the place (PORO001) | mark the missing opening as a port (Add a port), or close the surface (File ▸ Prepare for meshing) |
| very thin walls in a large housing (a 400 cpsi monolith wider than about 1 cm) as an exact solid | refused: the grid would be too large (PORO003) | the live preview shows it; a part of the housing, or larger cells, as the exact solid |
| shadows cast by the porous preview onto the mesh or the ground | not built: the preview is not in the shadow maps (its own walls shade each other) | make the exact surface (`porous.surface`) as a geometry: it casts |
| a clear body inside another, caustics, the model mirrored in glass | not built | an opacity for the outer one; the lit surround is mirrored |
| shadows and occlusion of see-through faces (glass) | not built: see-through faces cast none | — |
| shadows finer than the maps (2048 texels across the scene for the sun, 512 for the occlusion) | limited: small parts in a large scene throw soft or no shadows | frame the part (the maps cover what is drawn) or hide the rest |
| a material of their own for picked patches or zones | not built: the mesh takes one material | split the patches into a geometry (`patch.save`, `geometry.add`) and give it its own |
| brushed steel with a direction (anisotropic) | not built: brushed steel is a rougher steel | — |
| an inside colour on slices, sections, datum surfaces and the porous preview | not built: they have one colour | cut a geometry or the mesh hollow with a cutout to see its inside |
| a see-through material on the porous preview | not built: the preview is opaque | the exact surface (`porous.surface`) as a geometry takes opacity |

## Coming next

**Still to come in Prepare for meshing** ([requirements](requirements.md)
PM-01 to PM-23, design in [prepare-for-meshing.md](prepare-for-meshing.md)
and [heal-and-problem-zones.md](heal-and-problem-zones.md)): the
gap-width map, the mesh run report, and the flow space of STL housings and around a
body, with the metal as a region (FS-17, FS-19, FS-21, FS-22).

## Command card

```sh
# open and look
murmel call mesh.open --input '{"path": "fields.vtkhdf"}'
murmel call view.screenshot --input '{"mesh": "foehncraft.vtu", "view": "iso", "path": "shot.png"}'
murmel run --script steps.json            # [{"tool": "...", "input": {...}}, ...] in one session

# porous structures (no mesh needed)
murmel call porous.new --input '{"family": "tpms"}'
murmel run --script porous.json          # docs/recipes/everyday.md#porous-structure
murmel run --script graded.json          # docs/recipes/everyday.md#porous-grading

# materials and light
murmel run --script chrome.json          # docs/recipes/everyday.md#chrome-picture

# values in your units (pictures; results stay in SI)
murmel call settings.set_units --input '{"units": {"temperature": "°C", "pressure": "bar"}}'

# large meshes
murmel blocks make MESH --out FILE.vtkhdf [--block-cells N]
murmel bench make --cells N --out DIR [--formats vtu,polymesh,blocked]
murmel bench run MESH [--repeat N] [--json]

# agents
murmel mcp --root DIR                     # headless session for an assistant
murmel mcp --live --root DIR              # drive the open window
murmel mcp --read-root IN --write-root OUT

# discover
murmel commands [--markdown]              # every tool with its schema (docs/tools.md)
murmel keys [--markdown]                  # every command and key (docs/keys.md)
murmel menus --markdown                   # the menus (docs/menus.md)
murmel diag codes                         # what each code means
murmel info                               # version and platform (JSON)
murmel --version                          # the version in one line
```

| Window key | Does | Window key | Does |
|---|---|---|---|
| Ctrl + O | Open | S, Ctrl + K | search and run |
| 1 – 4 | render mode | T | model tree |
| X, Y, Z | clip plane; same key again: off | P | Properties |
| Alt + C | another clip plane | M, Shift + M | distance, angle |
| Shift + X/Y/Z, Alt + S | slice | Shift + P | probe |
| Alt + I | iso-surface | Alt + R | region |
| Alt + V | arrows | Alt + O | cutout |
| Alt + L | streamlines | Alt + T, G | see-through, hide geometry |
| Alt + F | flight path of your own | A | add a point where you look from |
| Shift + F | ride along a streamline | Space, comma, full stop (on a ride) | fly or stand, previous stop, next stop |
| Alt + U | surface values | Shift + B | Prepare for meshing (STL patches) |
| Ctrl + S (Blocking panel open) | save the blocking | Q, X, E, B, S, V (Blocking panel open) | Corners, Section, Extrude, Connect, Split, Move |
| Delete or Backspace (Blocking panel open; the Mac's delete key) | delete the selected blocks or corners | Esc (Blocking panel open) | clear the next block's corners or the first face, else Select |
| Alt + K | schlieren | Shift + L | run monitor |
| Alt + W | liquid of a two-phase result | | |
| Alt + G | flames, smoke and fog | | |
| B, L | field colouring, contour lines | Space | play the series |
| Ctrl + Shift + E | export image | Ctrl + Shift + M | export movie |
| Ctrl + S | save session | Ctrl + Z, Ctrl + Shift + Z | undo, redo |
| W | zoom to box | Ctrl + / | all shortcuts |
| Shift + H | plane handles on or off | H, Alt + H | hide selection, show all |

On macOS, Cmd takes the place of Ctrl. Every key can be changed in the
Shortcuts window ([keys.md](keys.md)).
