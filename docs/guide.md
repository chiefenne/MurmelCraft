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
[post-processing.md](post-processing.md), short command sequences in the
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
| bring in an OpenFOAM, Fluent, VTK or STL file | File ▸ Import ▸ … | `mesh.open` |
| colour by patch, role, cell type, zone or quality | toolbar, Colour by | `display.color_by` |
| see only the worst cells | quality colouring, threshold | `display.threshold`, `inspect.quality` |
| cut the model open | X, Y, Z; Alt + C for another plane (up to 8) | `clip.set`, `clip.rotate` |
| colour by a result field | Colour by, Field: … | `display.color_by` `field`, `field.style` |
| draw a slice | Shift + X/Y/Z; Alt + S | `slice.set` |
| draw an iso-surface | Alt + I, or click the colour bar | `iso.set` |
| draw vector arrows | Alt + V | `arrows.set` |
| trace streamlines | Alt + L | `stream.set` |
| show the field on the walls | Alt + U | `surface.set` |
| compute vorticity, Q, λ₂, Cp, … | Derived fields… (search or Colour by) | `field.derive`, `field.foehn_derive` |
| compute my own formula | Field calculator… | `field.calculate` |
| see a compressible flow as a schlieren image | Alt + K (Alt + Shift + K: line of sight) | `schlieren.set` |
| look inside the domain | Alt + T (see-through), Alt + O (cutout), G (hide geometry) | `geometry.set`, `cutout.set` |
| work on part of a large mesh | Alt + R | `region.set` |
| click a cell or a face and read it | click; P for Properties | `select.pick`, `inspect.item` |
| measure a distance or an angle | M; Shift + M | `measure.add` |
| read every field at a point | Shift + P, then click | `probe.add`, `probe.history` |
| play a time series | File ▸ Open time series…; Space | `series.open`, `series.play` |
| show spray droplets and injectors | File ▸ Open spray parcels… / injector devices… | `parcels.open`, `devices.open` |
| chart a spray run | File ▸ Open the charts of a run… | `charts.open`, `charts.show`, `stats.at` |
| follow and compare solver runs | File ▸ Open run…; Shift + L | `runs.open`, `runs.plot`, `runs.export` |
| name the patches of an STL for KoflCraft | Prepare for meshing panel, Patches step (Shift + B) | `patch.*`, `prepare.*` |
| decide which feature lines the mesh keeps, and the small features | Prepare for meshing panel, Edges and Small features steps | `edge.*`, `feature.small` |
| see what an STL needs healing before KoflCraft can mesh it | Prepare for meshing panel, Heal step (step 1) | `heal.check` |
| see where KoflCraft will stop or make poor cells, and decide each place | Prepare for meshing panel, Check step, Problem zones | `zone.list`, `zone.set`, `zone.show`, `zone.go` |
| see and check a block topology of KoflCraft's block mesher | Prepare ▸ Open blocking…, the Blocking panel | `block.open`, `block.check`, `block.select`, `block.pick`, `block.look`, `block.save` |
| place, move, weld and tie the corners of a blocking | Prepare ▸ New blocking…, the Blocking panel: Corners (Q), Move (V) | `block.new`, `block.add_vertex`, `block.move_vertex`, `block.weld_vertices`, `block.remove_vertex`, `block.set_tie`, `block.undo`, `block.redo` |
| build, split and delete blocks, set the cells along a chain | the Blocking panel: Corners (Q, eight clicks or a pull), Section (X), Extrude (E), Split (S), Delete, Cells along the chain | `block.ring`, `block.add_block`, `block.section`, `block.grow`, `block.extrude`, `block.split_block`, `block.remove_block`, `block.delete`, `block.set_count` |
| connect blocks: a bridge, a corner fill, a closed gap filled, a face welded onto another | the Blocking panel: Connect (B; two clicks, the same face twice, Shift + click) | `block.connect`, `block.fill_gap`, `block.weld_faces` |
| make a large mesh fast to open | the window offers it; or the command | `blocks.make`, `murmel blocks make` |
| save a picture | Ctrl + Shift + E | `export.image` (`view.screenshot` for a quick one) |
| save a movie | Ctrl + Shift + M | `export.movie` |
| print or save a PDF page | Ctrl + P; File ▸ Export ▸ Export PDF page… | `export.pdf` |
| keep my work | Ctrl + S | `session.save`, `session.load` |
| let an assistant do it | Settings ▸ Agents | `murmel mcp`, `murmel mcp --live` |

Not sure which entry it is? Press **S** (or Ctrl + K) and type: the search
finds every command, tree item, setting and help page, and runs typed
commands such as `slice z 0.3`.

## How to do each kind of work

Each part says what to do in the window, the tools behind it, and a
`murmel` line where it helps. Only the everyday options are named; the
reference pages linked in each heading have the rest.

### 1. Open and import meshes ([post-processing § 1](post-processing.md#1-open-a-result), [surface-file.md](surface-file.md))

| File | Window | What you get |
|---|---|---|
| KoflCraft `foehncraft.vtu`, `foehncraft.vtkhdf` (+ `mesh-evidence.json`) | File ▸ Open | the mesh, zones, patches and roles, the evidence badge |
| FoehnCraft `fields.vtkhdf`, `fields_<step>.vtkhdf`, `derived.vtkhdf`, `statistics.vtkhdf` | File ▸ Open | the mesh and its cell, point and boundary fields |
| MurmelCraft session (`.murmel`), blocked mesh, surface file (`.vtkhdf`) | File ▸ Open | as saved |
| OpenFOAM case, `constant` or `polyMesh` folder, `.foam` file | File ▸ Import ▸ OpenFOAM polyMesh… | the mesh with cell zones; no fields (time folders are not read) |
| Fluent `.msh` (ASCII or binary, 3D, polyhedra too) | File ▸ Import ▸ Fluent mesh… | the mesh, face zones as patches, cell zones; no fields |
| VTK `.vtu` / `.vtkhdf` of ParaView, VTK or others | File ▸ Import ▸ VTK file… | the mesh with its cell and point data |
| STL (ASCII or binary) | File ▸ Import ▸ STL surface… | a surface model: named solids become patches |

All of them are one tool, `mesh.open`; files of other tools are tagged
"imported" in the title bar. A file that needs more memory than the
budget opens as an **overview** when it is a blocked VTKHDF file
([part 7](#7-large-meshes-and-blocked-vtkhdf)).

```sh
murmel call mesh.open --input '{"path": "case/fields.vtkhdf"}'   # prints counts, fields, patches
murmel call view.screenshot --input '{"mesh": "foehncraft.vtu", "view": "iso", "path": "shot.png"}'
```

### 2. Colouring and clip planes ([post-processing § 2–3](post-processing.md#2-colour-the-mesh-by-a-field))

| What | Window | Tool |
|---|---|---|
| render mode: shaded with edges, shaded, wireframe, feature edges | keys 1 to 4 | `display.render_mode` |
| colour by patch (default), role, cell type, zone, quality, solid | toolbar, Colour by | `display.color_by` `by` |
| colour by block (KoflCraft block meshes, `BlockId`) and pull blocks apart | Colour by: category; explode | `display.color_by` `category`, `display.explode` |
| quality histogram, only the worst cells | quality colouring; threshold slider | `inspect.quality`, `display.threshold` |
| a patch's colour off and on, or a new colour | click or double-click its swatch | `display.color_switch`, `display.set_color` |
| clip normal to X, Y or Z; another plane | X, Y, Z; Alt + C | `clip.set` |
| move, tilt, flip | drag the arrow or the arcs; Alt + arrows; Shift + C | `clip.set` `offset`, `clip.rotate`, `clip.set` `flip` |
| whole cells or cut cells | toolbar, Clip mode | `clip.set` `mode` `crinkle` / `flat` |
| what a plane cuts (all, geometry, results, items) | right-click its row, Cuts | `clip.set` `targets` |
| hide or show a plane's dashed outline and drag handles | Shift + H; the handle icon on its tree row (lit on the plane that has them; click another to move them); right-click the row or inside the outline, Show handles | `display.handles` |

Quality metrics: non-orthogonality (as OpenFOAM's checkMesh), skewness,
volume ratio, face count. Field colouring: flat (the solver's cell
values), smooth (the default) or banded, contour lines, nine colour maps
(Rainbow Desaturated by default, the same as FoehnCraft and KoflCraft).

### 3. Results: slices, iso-surfaces, arrows, streamlines, derived fields, calculator ([post-processing § 4–9](post-processing.md#4-slices))

| What | Window | Tool | Good to know |
|---|---|---|---|
| slice (up to 8; a series of up to 64 planes) | Shift + X/Y/Z, Alt + S | `slice.set` | in the field's style; clip planes cut it |
| a slice's exact place, normal, series; duplicate; show only it | right-click its row or inside its outline | `slice.set` (`offset`, `normal`, `count`, `spacing`, `new`), `display.visibility` isolate | isolating results switches the other results off |
| arrows on one slice only; streamlines seeded across a slice; a slice's values as CSV | right-click the slice: Arrows on this slice, Streamlines from this slice, Export values to CSV… | `slice.set` `arrows`, `stream.set` seed plane, `slice.export` | the CSV has a line per cell section: plane, cell, centroid, area, each field |
| iso-surface (up to 8) | Alt + I, click the colour bar | `iso.set` | smooth (least-squares gradients), solid or coloured |
| vector arrows | Alt + V | `arrows.set` | stand on slices (or `surface`); at most 10 000 |
| streamlines (up to 8 sets) | Alt + L | `stream.set` | seeds on a line, ball, patch or plane; lines or tubes |
| surface values (field on the walls) | Alt + U | `surface.set` | the file's own wall values (y+, wall shear) where written |
| datum surface (box, sphere, cylinder, added geometry) | Alt + D | `datum.set` | cut like a slice |
| derived fields | Derived fields… | `field.derive` | vorticity, Q, λ₂, helicity, total pressure, Cp, density gradient, turbomachinery, turbulence, wall distance, statistics |
| FoehnCraft's own quantities (y+, wall shear, heat flux, …) | Derived fields…, rows marked FoehnCraft | `field.foehn_derive` | runs the installed `foehn post derive` |
| your own formula | Field calculator… | `field.calculate`, `settings.keep_formula` | `mag(U)`, `p - 101325`, `grad`, `curl`, `div` |
| schlieren, shadowgraph | Alt + K; Alt + Shift + K | `schlieren.set` | on planes, or along the line of sight (3-D) |
| see-through geometry, cutouts, added geometries | Alt + T, Alt + O, Shift + G | `geometry.set`, `cutout.set`, `geometry.add` | |

A derived or calculated field joins the file's fields: you colour by it,
slice it, draw iso-surfaces, arrows and streamlines of it, and a session
file keeps how it was made.

### 4. Sprays and the run monitor ([post-processing § 11–12](post-processing.md#11-time-series))

| What | Window | Tool |
|---|---|---|
| a time series (FoehnCraft `series.json` or an output folder) | File ▸ Open time series…; Space plays, comma and full stop step | `series.open`, `series.play`, `series.go` |
| colour range over every step | the colour bar's Range: steps | `series.range`, `field.style` `range: steps` |
| spray parcels (`spray/parcels_<step>.vtkhdf`) | File ▸ Open spray parcels… | `parcels.open`, `parcels.set` |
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
| pick a cell or a face, read it | click; Shift + click adds; P shows Properties | `select.pick`, `inspect.at`, `inspect.item` |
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
2. The Prepare for meshing panel opens at its Heal step when the import
   found something to heal, else at Patches
   ([prepare-for-meshing.md](prepare-for-meshing.md),
   [heal-and-problem-zones.md](heal-and-problem-zones.md)). Heal lists its
   checks with what the import found; the checks and repairs arrive with
   KoflCraft's heal module (`heal.check` reads them). Define patches (or
   Shift + B) starts picking. Pick tools: **Flat** (one flat
   face), **Smooth** (grows over edges flatter than 30°: a whole pipe wall
   in one click), **Normal**, **Box**, **Brush**. A name like `inlet`,
   `outlet_2`, `wall_x`, `symmetry` sets the role.
3. Auto in the Patches step: all the rest becomes walls (`prepare.auto`
   with step patches, which runs `patch.rest`). Undo and Redo in the foot
   row walk the panel's edits (`prepare.undo`, `prepare.redo`).
4. Save in the foot row, or Ctrl + S while the panel is open
   (`prepare.save`, the surface file `.vtkhdf`), and Export STL with named
   solids… (`patch.export_stl`, also writes KoflCraft's patch map
   `<name>.patches.json`). The Check step shows what is left.
5. Edges ([feature lines](../assets/help/en/feature-lines.md)): type the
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
`zone.go`; `heal.check`.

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

New to the editor? [The blocking tutorial](blocking-tutorial.md) walks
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

#### Corners (stage M2)

1. Prepare ▸ New blocking… (`block.new`) starts an empty blocking on the
   open mesh and writes it at once; an open STL becomes its surface
   `wall`. Open blocking… goes on with one.
2. Corners (Q) places a corner where a click lands: on a corner within
   8 pixels (it is picked), the work plane (the clip plane that cuts),
   else KoflCraft's curved wall, snapped to a corner of sharp lines, a
   triangle corner or a sharp line within 8 pixels, else on the wall,
   and tied there (file 1.1). Ctrl: the wall only. Alt: a free corner.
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
| a picture as PNG, JPEG (quality), TIFF or WebP; the view and look kept in the file and brought back later | Export image, File type; File ▸ Export ▸ Restore view from picture… | `export.image` path extension, `format`, `jpeg_quality`, `recipe`; `export.restore_view` |
| see the picture before exporting; export the last picture again; copy the view with the export look | Export image (thumbnail, frame guide in the viewport); File ▸ Export ▸ Export again (Ctrl + Alt + E); Edit ▸ Copy the view with the export look (Ctrl + Alt + C) | `export.preview`; `export.image` |
| keep an export look: your default, named presets | right-click a value in Export image or Export movie: Save as default; Preset, Save preset | `settings.set_default` kind `export`, `export.preset_save`, `export.preset_list`, `export.preset_delete`, `export.image` `preset` |
| a quick screenshot of a file | | `view.screenshot` (`mesh`, `view`, `path`) |
| a movie: orbit, clip sweep, flight through saved views, the time series | File ▸ Export movie… (Ctrl + Shift + M) | `export.movie` `motion` |
| a printed page, a PDF page | Ctrl + P; File ▸ Export ▸ Export PDF page… | `export.pdf`, `settings.set_page` |
| a chart, the run monitor's plots | Save… in the panel | `charts.export`, `runs.export` |

MP4 needs `ffmpeg` on the computer (`brew install ffmpeg`); GIF and PNG
frames need nothing. Headless pictures need a GPU, or Mesa lavapipe on a
Linux server.

### 9. Sessions ([sessions.md](sessions.md))

Ctrl + S (`session.save`) writes a `.murmel` file (readable JSON): the mesh
(and its digest), camera, display, clip planes, slices, iso-surfaces,
arrows, streamlines, surface values, datum surfaces, cutouts, added
geometries, schlieren, parcels, devices, the time series and its step,
regions, measurements, probes, saved views, each field's style, and how
each derived and calculated field was made. File ▸ Open loads it
(`session.load`); a changed mesh gives the warning SESS003.

Your **defaults** are separate: right-click a value (arrow density, slice
look, colour map, …) and save it as your default (`settings.set_default`);
they live in `settings.toml`.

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
| surface values | yes | yes | yes | |
| datum surfaces | yes | no | yes | overview: accepted but not drawn yet |
| derived fields (`field.derive`) | yes | no | yes | overview: refused (FIELD005, no cell velocity or pressure) |
| field calculator | yes | limited | yes | overview: boundary fields only, no `grad`, `curl`, `div` (FIELD013) |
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
| streamlines | yes | yes | yes | yes | region: lines stop at its border |
| spray parcels, devices | yes | yes | ? | yes | parcels on the cut-away side are left out |
| schlieren along the line of sight | no | no | yes | ? | the image sums the whole volume; clip planes do not cut it |
| movie, clip sweep | yes | yes | ? | ? | `export.movie` `motion: clip` |

A plane or cutout cuts everything unless its targets say otherwise
(`targets: geometry`, `results` or a list of item ids).

### D. Sprays and time series

| Feature | One result | Time series | Note |
|---|:-:|:-:|---|
| spray parcels | yes | yes | each step's parcel file, settings kept |
| injector devices | yes | yes | stay at every step |
| spray charts and statistics | yes | yes | the chart's cursor follows the step |
| derived and calculated fields | yes | yes | made again from each step's values |
| slices, iso-surfaces, arrows, streamlines | yes | yes | the display stays, the values change |
| schlieren | yes | yes | made again at every step |
| colour range over all steps | – | yes | `range: steps` |
| probe history and CSV | limited | yes | one result: the step shown only |
| movie of the steps | – | yes | `export.movie` `motion: series` |
| sessions | yes | yes | the series and its step are kept |
| parcels without a fields file | limited | limited | open the mesh first (VIEW001) |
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

## Typical workflows

| Goal | Chain |
|---|---|
| check a KoflCraft mesh | `mesh.open` → `display.color_by` quality → `inspect.quality` → `display.threshold` → `clip.set` flat → `select.pick` the worst cells |
| first look at a result | `mesh.open fields.vtkhdf` → `display.color_by` field → `slice.set` → `arrows.set` → `export.image` |
| vortex picture | `field.derive q-criterion` → `iso.set q_criterion` above 0 → `display.color_by` speed → `geometry.set see_through` → `export.image` |
| inside a closed duct | `slice.set` series → `cutout.set` → `stream.set` seed patch inlet, tubes → `export.movie` orbit |
| wall values | `surface.set` → `display.color_by` `y_plus` or `wall_shear_stress` (`field.foehn_derive` when the file has none) |
| compressible flow | `mesh.open` → `schlieren.set` look knife_edge → (3-D) `line_of_sight` → `export.image` |
| spray run | `series.open` folder → `parcels.set` colour by diameter → `charts.show` → `export.movie` series |
| solver convergence | `runs.open` (two runs) → `runs.plot` → `runs.export` csv |
| STL to KoflCraft | `mesh.open part.stl` → `patch.select_plane` / `patch.grow` per opening → `prepare.auto` `{"step": "patches"}` → `edge.propose` `{"cell_size": …}` → `edge.set` / `feature.small` where needed → `prepare.save` `{"path": …}` + `patch.export_stl` → `kofl mesh` |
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
| datum surfaces on an overview | accepted, not drawn | a region, or a slice |
| zone, patch or picked-cell regions on an overview | refused (REGION004) | a box, sphere or slab around them |
| patch edits on a volume mesh | refused (PATCH005) | name the patches on the STL before meshing |
| STL patch names in a session file | not kept | save the surface file (`prepare.save`) and open that |
| feature lines on a surface with a non-manifold edge or a facet that is not a triangle | refused (PREP004) | repair the STL first; KoflCraft refuses such a surface too |
| a double-click selecting a chain of lines; filter chips by kind in Small features | not built | select with Shift + click or a box; the "only those that stop the mesh" switch |
| Heal checks and repairs (weld, remove, flip, fill holes, split non-manifold edges, self-intersections) | shown, not active (PREP011): wait for KoflCraft's heal module | the Heal step shows what the STL import found; repair in the CAD tool |
| a problem zone resolved with a cell size of your own | greyed: `kofl mesh` does not read it from the file yet | Allow smaller cells (the min size), and the same `advanced.thickness.min_size` for `kofl mesh` |
| a click on a zone in the view | not built | the zone list in the Check step, Go to |
| STEP files | not built (MurmelCraft will open them itself, through a crate shared with KoflCraft) | export an STL from the CAD tool |
| edge shapes, paths, O-grids, mirror and copy | not built: stages M5 to M10 of the Blocking editor | build and connect block by block (Corners, Section, Extrude, Connect), or edit the `topo.json` in KoflCraft and open it again |
| naming the patch of new faces off the wall | not built: they go to `open` | KoflCraft's `block.set_faces`, then open the file again |
| a blocking's STEP wall; the patch map of an STL wall | not read yet (BLOCKING003): waits for KoflCraft's stage K3 | open an STL of the same wall as the mesh first, then the blocking; an STL wall itself opens |
| hover highlight, box selection and chain by double-click of block items | not built | click, Shift + click, the Blocks list |
| the rock view while a key is held | not built (comes with the editor's own keys) | rest the pointer 2.5 s |
| `--live` on Windows | not built (LIVE001) | `murmel mcp` headless |
| several windows for one `--live` agent | not built (LIVE003) | one window listens |
| a derived quantity of a calculated field found by name | not found (FIELD005) | name it: `field.derive` `{"velocity": "U2"}` |
| SpaceMouse on Windows and Linux | not built | macOS through the 3Dconnexion driver |
| MCP cancellation | not built | keep calls short; long movies headless |

## Coming next

Not on `main` yet, so not in the matrices: a chat panel in the window
(talk to Claude Code, Codex or a local model that drives MurmelCraft,
KoflCraft and FoehnCraft through the same tools) is being built on a
branch. This page will list it when it is merged.

**Still to come in Prepare for meshing** ([requirements](requirements.md)
PM-01 to PM-21, design in [prepare-for-meshing.md](prepare-for-meshing.md)
and [heal-and-problem-zones.md](heal-and-problem-zones.md)): the Heal
checks and repairs (they wait for KoflCraft's heal module), the gap-width
map, the mesh run report, and opening STEP files with the crate both
tools share ([step-without-tessellation.md](step-without-tessellation.md)).

## Command card

```sh
# open and look
murmel call mesh.open --input '{"path": "fields.vtkhdf"}'
murmel call view.screenshot --input '{"mesh": "foehncraft.vtu", "view": "iso", "path": "shot.png"}'
murmel run --script steps.json            # [{"tool": "...", "input": {...}}, ...] in one session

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
murmel info                               # version and platform
```

| Window key | Does | Window key | Does |
|---|---|---|---|
| Ctrl + O | Open | S, Ctrl + K | search and run |
| 1 – 4 | render mode | T | model tree |
| X, Y, Z | clip plane | P | Properties |
| Alt + C | another clip plane | M, Shift + M | distance, angle |
| Shift + X/Y/Z, Alt + S | slice | Shift + P | probe |
| Alt + I | iso-surface | Alt + R | region |
| Alt + V | arrows | Alt + O | cutout |
| Alt + L | streamlines | Alt + T, G | see-through, hide geometry |
| Alt + U | surface values | Shift + B | Prepare for meshing (STL patches) |
| Ctrl + S (Blocking panel open) | save the blocking | Q, X, E, B, S, V (Blocking panel open) | Corners, Section, Extrude, Connect, Split, Move |
| Delete or Backspace (Blocking panel open; the Mac's delete key) | delete the selected blocks or corners | Esc (Blocking panel open) | clear the next block's corners or the first face, else Select |
| Alt + K | schlieren | Shift + L | run monitor |
| B, L | field colouring, contour lines | Space | play the series |
| Ctrl + Shift + E | export image | Ctrl + Shift + M | export movie |
| Ctrl + S | save session | Ctrl + Z, Ctrl + Shift + Z | undo, redo |
| W | zoom to box | Ctrl + / | all shortcuts |
| Shift + H | plane handles on or off | H, Alt + H | hide selection, show all |

On macOS, Cmd takes the place of Ctrl. Every key can be changed in the
Shortcuts window ([keys.md](keys.md)).
