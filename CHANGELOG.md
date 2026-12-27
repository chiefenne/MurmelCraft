# Changelog

## Summary

| Version | Milestone | Highlights |
|---|---|---|
| 1.1.0 (2026-12-27) | V1.0 of the UI spec done | Released with KoflCraft 1.1.0 and FoehnCraft 2.4.0. The Heal step finds and repairs broken STL surfaces with KoflCraft's own checks; a plane shows what the solver takes as solid; an STL is in millimetres in all three programs; slow actions run beside the window with real progress and Cancel; a quick start from an STL to a picture of the flow; tips and tricks. Session format 1.46. |
| 1.0.0 (2026-12-24) | V1.0 of the UI spec done | The way from CAD to mesh in the window: STEP models open, the flow space of a part or an assembly is taken out (air side, water side), a manual Blocking editor builds hexahedral block topologies for KoflCraft, and porous structures (TPMS lattices, honeycombs) are shown live, graded and joined into housings; materials, sun, shadows, smooth shading, a floor and scenery; streamlines that run through polyhedral meshes; SPH particles and their liquid surface; the chat searches the web, writes files, runs Python and keeps long runs in the background; nothing is greyed out for want of a mesh unless it reads one; Kraxn 0.3.0 and bills of materials with every download. Session format 1.44. |
| 0.12.0 (2026-12-21) | V0.1 to V0.6 done, V1.0 in progress | A chat in the window (Shift + S) and Ratsch, the standalone chat window, where Claude Code, OpenAI Codex, the Claude or OpenAI API with your key, local models or typed commands drive MurmelCraft, KoflCraft and FoehnCraft, every call judged by your rules; richer image export (backgrounds, presets, texts, logo, watermark, tiles up to 32768 px, supersampling, print size, JPEG/TIFF/WebP, preview, Export again); slice and clip plane handles on Shift + H and right-click menus with numbers, arrows, streamlines and CSV export; new FoehnCraft logo. Session format 1.31. |
| 0.11.0 (2026-12-11) | V0.1 to V0.6 done, V1.0 in progress | Prepare for meshing (Heal, Patches, Edges, Small features, Check) on the crate shared with KoflCraft, surface file 1.1; schlieren and shadowgraph images on surfaces and along the line of sight; Kraxn 0.2.1 asks for administrator rights on Windows again (KRX008); the MurmelCraft guide. Session format 1.27. |
| 0.10.1 (2026-12-08) | V0.1 to V0.6 done, V1.0 in progress | A patch on 0.10.0: the Run monitor draws every run opened, also steady runs beside a transient `run.jsonl`, instead of only the first. No change to the file formats. |
| 0.10.0 (2026-12-08) | V0.1 to V0.6 done, V1.0 in progress | The Run monitor plots and compares FoehnCraft runs without a mesh (run.jsonl, CSV tables or flow.log, up to six runs on two y axes, live while they run); Fluent `.msh` meshes by File ▸ Import; the mouse orbit turns past the poles with the turntable as a switch; a model tree redesigned for reading (groups, + menus, row icons, row height); VTKHDF files written by h5py open; a README with a picture grid and a gallery page. Session format 1.27, `mesh.open` 8. |
| 0.9.2 (2026-12-05) | V0.1 to V0.6 done, V1.0 in progress | The Mac programs, `MurmelCraft.app` and `Kraxn.app`, are signed with an Apple Developer ID and notarized by Apple, so they open with a normal double click; for the first start of an older release the README gives System Settings ▸ Open Anyway first; a note for Linux virtual machines whose window opens empty. No change to the programs or the file formats. |
| 0.9.1 (2026-12-04) | V0.1 to V0.6 done, V1.0 in progress | Search on S (or Ctrl + K) finds every command, tree item, saved view, setting and help page, with typos forgiven, and short typed commands such as `slice z 0.3` run at once; Kraxn 0.2.0, the installer with the Linux fix, is on the release; the install docs match the download files. No change to the file formats. |
| 0.9.0 (2026-12-01) | V0.1 to V0.6 done, V1.0 in progress | The geometry apart from the results (Geometry and Results groups, see-through geometry, more geometries beside the case, clip targets and cutouts), the field on boundary patches and on box, sphere, cylinder or geometry surfaces, colour bars with every range mode in view, the SpaceMouse reconnecting by itself, and Kraxn on Linux: the system install from the window into `/opt/foehncraft` with permissions you choose, and direct download links. Session format 1.27. |
| 0.8.0 (2026-11-30) | V0.1 to V0.6 done, V1.0 in progress | Naming the boundary patches of an STL in the window (Define patches, Shift + B) with five pick tools (Flat, Smooth, Normal, Box, Brush), a patch panel, its own undo, the surface file and an STL with named solids plus KoflCraft's patch map; every mesh coloured by patch, colours switched off per patch and kept by name; native SpaceMouse support on macOS, turning about the cursor; non-orthogonality over interior faces as in checkMesh. Session format 1.21, `mesh.open` 7. |
| 0.7.2 (2026-11-28) | V0.1 to V0.6 done, V1.0 in progress | Kraxn, the installer of MurmelCraft, KoflCraft and FoehnCraft, on the release: one file per system that needs nothing else, with a window and a text mode, versions side by side, PATH, menu entry, Python and Gmsh, ffmpeg, examples, the AI assistants' MCP servers, source builds and the build environment; "Quick install with Kraxn" in the README; Linux ARM downloads. No change to the viewer or its file formats. |
| 0.7.1 (2026-11-28) | V0.1 to V0.6 done, V1.0 in progress | A patch on 0.7.0: the README shows how to connect an AI assistant (Claude Code, Claude Desktop, ChatGPT through Codex, Gemini CLI and other MCP hosts) to `murmel mcp`, with two example prompts and troubleshooting. No change to the programs or the file formats. |
| 0.7.0 (2026-11-28) | V0.1 to V0.6 done, V1.0 in progress | Foehncraft's injector devices drawn with the spray at every step; statistics, helicity, swirling strength, turbulence intensities, mean-flow and wall heat quantities of Foehncraft; exploded view and colour by block of KoflCraft's block meshes; ready-to-run programs for macOS (.app in a .dmg), Linux (glibc 2.28 or newer) and Windows; shared install on Linux; example chats of an assistant driving MurmelCraft; **slices through a 10 M cell file on a NAS in 48 s instead of 56 s.** Released with Foehncraft 1.3.0 and KoflCraft 0.3.0 at 10:00 Vienna. |
| 0.6.0 (2026-11-26) | V0.1 to V0.6 of the UI spec done, V1.0 in progress | First release. The desktop viewer of KoflCraft meshes and FoehnCraft results: model tree, picking, properties, view cube, clip planes with handles, regions of interest, cell quality, measurements and probes; fields with slices, smooth iso-surfaces, vector arrows, streamlines, derived fields and a field calculator; spray parcels, time series and run charts; OpenFOAM and VTK import, an own HDF5 reader for VTKHDF, blocked files and overviews of meshes larger than memory; sessions, undo, pictures, movies, print and PDF; one tool registry for the window, the command line and an MCP server that can also drive the open window. **A 1 million cell ascii `.vtu` opens in 3.3 s instead of 12.8 s; at 4 million cells a flat clip cut builds in 0.66 s and the cell quality in 2.1 s on 4 threads.** |

## 1.1.0 (2026-12-27) – Broken surfaces healed, millimetre STL files, and a window that never waits

**In one paragraph.** MurmelCraft 1.1.0 comes out together with KoflCraft
1.1.0 and FoehnCraft 2.4.0, and the three now agree on what a surface is.
The **Heal step** finds what is wrong with an STL, shows each place and
repairs it, with the same checks and repairs as `kofl heal`. A plane through
the model shows **what the solver takes as solid**, also where the surface
is broken. An **STL is in millimetres** in all three programs. Slow actions
run **beside the window**, can be cancelled, and a ring or a beer glass
shows how far they are. A **quick start** leads from an STL to a picture of
the flow. Session files go to format 1.46; older files open as before.

### Highlights

- **Heal** (Prepare for meshing): near points, duplicate and flat triangles, winding, holes, fins, loose pieces and crossings, each with *Go to* and its repairs. *Auto* does only what cannot change the shape; every repair can be undone and the STL is never touched.
- **Inside and distance**: a plane through an STL shows solid, open and doubtful regions, or the distance to the wall.
- **Millimetres**: an STL is read in millimetres, with *Numbers are* to say otherwise; a geometry added beside a mesh in metres comes in at its true size.
- **Nothing holds the window**: colouring, slices, iso-surfaces, streamlines, clip planes and more run beside it on large meshes, with *Cancel* (Esc).
- **Real progress** while a mesh opens, as a ring or as a German Maß that fills up (Settings ▸ Busy indicator).
- **[Quick start](docs/quickstart.md)** through all three programs, by hand and with an AI assistant, and **Tips and tricks** in the empty window.
- **Wall distance** of a result about three times as fast.

### Upgrading from 1.0

- An STL whose numbers are metres now needs *Numbers are ▸ metres* in Prepare for meshing. Saved sessions keep the size they had.
- *Export STL with named solids* writes millimetres, whatever unit the model is in.
- A binary STL with a coordinate that is not a finite number is refused (MESH021).
- Use KoflCraft 1.1.0 and FoehnCraft 2.4.0 with this version: the older releases take the numbers of an STL as metres.

### Known limits

- The time left is not known for a STEP file, an STL and an overview; there the ring or the glass turns without a share.
- Flow spaces come from solid parts of STEP files. STL housings and a STEP file that changed after its openings were marked are not covered yet.
- The Blocking editor has its stages M1 to M4; edge shapes, spacing laws, a grid preview, 2D blockings and O-grids come later.
- Python scripts of the chat have no fence on Windows; every script asks there.
- The SpaceMouse works on macOS only.

### All changes

### Heal, inside view and units

- **The Heal step works.** Prepare for meshing finds what keeps KoflCraft from meshing an STL or a surface file (near points, duplicate and flat triangles, winding, holes, fins, loose pieces, crossings, almost flat openings) and lists every place with **Go to** (J and Shift + J walk through them) and its repairs. **Auto** does only the repairs that cannot change the shape; a button per item, or **Repair all as proposed**, does the rest: a flat hole closes as a patch of its own, `opening`, a curved one is filled smooth, crossings are cut. Each repair is one step of Undo, the STL is never touched, and the saved surface file keeps the list of repairs.
- The checks and repairs are KoflCraft's, the ones `kofl heal` and `kofl mesh` run, so both programs find the same and make the same surface. New tools `heal.go` and `heal.repair`; `heal.check` now gives the items.
- **See what the solver takes as solid.** In the Heal step of Prepare for meshing, *inside* draws a plane through an STL or a surface file, also a broken one: blue is solid, light grey is open, orange is in doubt, because a hole, shells over each other or a wrong winding is near. *distance* colours the plane by the distance to the wall, with contour lines. After a repair or an undo the plane is made again. New tools `solid.set` and `solid.clear`.
- Inside and distance come from the crate `mesh-query` that FoehnCraft cuts its bodies with. All KoflCraft crates are pinned to KoflCraft `cef7746`.
- **An STL is in millimetres.** An STL says no unit, so MurmelCraft takes its numbers as millimetres, as KoflCraft and FoehnCraft do now. *Numbers are* at the top of Prepare for meshing shows the unit and the size of the model; choose centimetres, metres or inches when it is wrong (`prepare.set_unit`, Prepare ▸ Unit of the model). The numbers never change with it. Measurements, areas and volumes are named in the unit, and the surface file and the session keep it, so KoflCraft makes its mesh in metres.
- **An added geometry comes in at its true size.** A millimetre STL beside a mesh in metres is scaled by itself; before it was a thousand times too large. Saved sessions keep the size they had.
- *Export STL with named solids* writes millimetres, whatever unit the model is in.
- All KoflCraft crates are pinned to KoflCraft `52d8968`.
- **One STL reader for all three programs.** MurmelCraft reads STL files with the crate it shares with KoflCraft and FoehnCraft, so the three take the same files: words of the format may now share a line, `end solid` ends a solid too, and a binary file with a coordinate that is not a finite number is refused (MESH021).
- The wall distance of a result uses the shared search tree: the same values, about three times as fast on a part of 91,000 wall triangles.

### Work that takes time

- **You see that MurmelCraft works.** Work that takes longer than half a
  second beside the window (opening, converting, reading blocks, cutting,
  tracing, a movie, a range over all steps, the history of the probes,
  `foehn post derive`) shows a ring beside the pointer, and a large one in
  the empty view while a mesh opens; the chat shows it while the assistant
  works. Where the progress is known, it closes as far as the work is done,
  otherwise it turns. Work that fails or is cancelled turns it red, and then
  the message shows.
- **Or a beer glass while you wait.** **Settings ▸ Busy indicator** (or the
  search, a right-click on the large ring, or the tool `settings.set_busy`)
  changes the ring to a German Maß: it fills with the work, done work gets a
  crown of foam, and failed work empties a full glass while the beer turns
  red. Both can be kept still.
- The status bar now also names the movie being made, the range over all
  steps, the history of the probes, the cutting of the CAD faces and
  `foehn post derive`, with how far they are.
- **The ring (or the glass) shows how far the work really is** while a mesh opens (`.vtu`,
  VTKHDF, OpenFOAM, Fluent), is converted to a blocked file, or its blocks
  or its preview grid are read. The readers count the bytes, blocks and
  sections they have done; the shares of reading, linking and building the
  surface are measured on a honeycomb of 300,000 to 1 M cells. The status
  bar says the percentage too ("matching the faces, 62 %"). A STEP file, an
  STL and an overview still turn (or fill) again and again: nobody knows
  how long those take.
- **Slow actions no longer hold the window.** On a large mesh (from about
  200,000 cells and faces) colouring, derived fields, new slices,
  iso-surfaces, arrows and streamlines, regions, clip planes, hiding parts,
  explode, adding a geometry, the lines and the flow space of a surface,
  undo and redo run beside the window: you turn and zoom meanwhile, the
  status bar names the action, the ring (or the glass) shows that it goes
  on, and **Cancel** (or Esc) leaves everything as it was. What you ask for
  next waits behind it in the same order. Agents and the chat get their
  answer when their action is done; a cancelled one gets the new code
  `TOOL003`.

### Results and pictures

- **Removed surface values take their colours with them.** Adding surface values switches the geometry to the field shown; removing them left the field and its colour bar on the geometry. The colour mode from before now comes back, once no slice, datum surface or iso-surface shows the field either. A colour mode you chose yourself stays. Session files keep it (format 1.46).
- **A new slice starts afresh after "Remove all slices".** It took over the opacity and the material of the removed one. Arrows, parcels and injector devices left their material behind in the same way.
- **A slice shows whole in the plane of a clip plane that cuts only the geometry.** With a flat clip plane and a slice in the same place, the geometry's cut face showed through the slice in patches; now the slice always lies in front of it.

### Quick start, tips and the marmot

- **Quick start: from an STL to a picture of the flow** ([docs/quickstart.md](docs/quickstart.md)).
  Name the openings of a pipe junction, mesh it with KoflCraft, compute it
  with FoehnCraft and look at the result here: hot water from a branch mixes
  into cold water. Once by hand in the window and once with an AI assistant
  (the calls are recorded in `tools/agent/chats/quickstart/`), with help for
  the usual setup problems.
- **Checks with Rust 1.101.** Four files of the engine are adjusted to the
  new rules of its clippy; nothing changes in the program.
- **Tips and tricks.** When the window starts empty, a small window shows one
  trick, a new one each time, with *Try it* where a click can show it. It
  leaves by itself when you open something; *Show a trick when MurmelCraft
  starts* turns it off, there or in Settings, and **Help ▸ Tips and tricks**
  brings it back (`settings.set_help`: `tricks`, `next_trick`).
- **The marmot has dug itself a burrow.** That is all it wants to say here.
- The marmot has been seen near Innsbruck, with something long and red under its arm.
- Rangers report whistling behind some models. The weather above the window is their next guess.
- Somebody on the farm has made a bold assumption, and somebody in the bathtub is all ears.

## 1.0.0 (2026-12-24) – From CAD to mesh: STEP, flow spaces, blocking and porous structures

**In one paragraph.** MurmelCraft 1.0.0 completes the V1.0 milestone and
takes the window a step ahead of the mesh. **STEP models** open as the model
to work on, and the **flow space** of a part or of a whole assembly is taken
out of the metal, each fluid as a space with its own name. The **Blocking
editor** builds a block topology by hand inside its wall (corners tied to
the wall, sections swept along a duct, faces extruded, blocks split and
connected) for KoflCraft's block mesher. **Porous structures**, TPMS
lattices and honeycombs, are drawn live from KoflCraft's own field,
with walls and cells that change across the part, and joined into STL or
STEP housings. Pictures gain **materials, a sun with
shadows, smooth shading, a floor and scenery**. **SPH particles** show by
the million, or as the liquid's surface. The **chat** searches the web,
writes files in the project, runs Python in a fence and leaves long runs in
the background. Nothing is greyed out for want of a mesh unless it reads
one. Session files go to format 1.44; older files open as before.

### Highlights

- **STEP models** (File ▸ Import): one patch per body with its CAD name and colour, cut at the resolution you choose, the same triangles as in KoflCraft.
- **Flow spaces**: openings found or marked, the space of each fluid taken out of a part or an assembly, gaps between parts closed or kept, saved as a readable file KoflCraft meshes on the exact CAD faces.
- **Blocking editor** (Prepare ▸ New blocking…, Open blocking…): see, place, build, split and connect blocks, checked by KoflCraft's own check after every edit, with a [tutorial](docs/blocking-tutorial.md).
- **Porous structures** (Geometry ▸ Porous structure): gyroids and eight more TPMS lattices, your own formula, honeycombs; walls and cells graded by curves you drag or by formulas; live on the GPU, alone or joined to a housing.
- **Render settings**: materials from chrome to glass, studio, soft box and outdoor light, sun and shadows, ambient occlusion, smooth shading, a floor, scenery from STL or STEP.
- **Streamlines** run through KoflCraft's polyhedral meshes to the outlet instead of stopping partway.
- **SPH particles** with or without a mesh, as spheres or as one smooth liquid surface with its volume and sections.
- **Chat**: web search, project files, Python scripts shown on a card and fenced in, long runs in the background, and starters for a finned pipe from one message to its efficiency.
- **Works without a mesh**: clip planes, saved views, pictures, movies, sessions and the SpaceMouse need only something to look at.
- **Kraxn 0.3.0** gives Ratsch its menu entry; every download comes with its bill of materials.

### Known limits

- The files that go to KoflCraft from this version (flow space `.flow.toml`, porous structures, blockings with ties) need a KoflCraft newer than its release 0.6.0: until KoflCraft's next release, build it from its `main` of 24 December 2026 or newer.
- The Blocking editor has its stages M1 to M4. Edge shapes and paths, edge colours and focus, spacing laws and a grid preview, 2D blockings, O-grids, mirror and copy come later; what else is known is in the tutorial's *Known issues*.
- Flow spaces come from solid parts of STEP files. STL housings and a STEP file that changed after its openings were marked are not covered yet.
- Python scripts of the chat have no fence on Windows; every script asks there.
- The SpaceMouse works on macOS only.

### All changes

### Blocking editor

- **The Blocking editor is part of the program.** Stages M1 to M4 (see, corners, build, connect) and the tutorial come from their development branch to `main`. They now use KoflCraft's crates of one commit with everything else (3d1fb57): blockings with ties are written as `koflcraft.block-topology` 1.3, and files with periodic pairs or zones (1.1, 1.2) open too. Session files are format 1.44 and keep the open blocking; those of development builds (1.32 to 1.34) open as well. New blocking… is greyed out until a geometry is open, which it is built on; Open blocking… needs none. While the Blocking panel is open its own keys win: X takes the Section tool instead of switching the X clip plane.
- **Blocking editor, stage M1: see a blocking.** Prepare ▸ Open blocking… opens a block topology of KoflCraft's block mesher (`topo.json`, `koflcraft.block-topology` 1.0) with its STL wall, which turns 35 % see-through. The renderer draws the block edges over the wall's depth: in front in full, behind it dimmed and dashed, far ones faded, each with a halo; corners are marks; the selection is lit over everything, also in pictures and exports. Resting the pointer 2.5 s rocks the view a few degrees. The Blocking panel (its own F6 region) picks corners, edges, faces and blocks (what is in front wins; a filter per kind; Shift adds), lists KoflCraft's check of the blocking (it warns, it takes nothing back) and the blocks, sets the look (each value can be your default, kind `blocking`), and saves (also Ctrl + S while it is open). Nine tools `block.open`, `block.save`, `block.close`, `block.info`, `block.check`, `block.select`, `block.pick`, `block.filter`, `block.look`; codes BLOCKING001 to BLOCKING006. Session files (format 1.44) keep the open blocking with its look. The block model and its check come from KoflCraft's crate `mesh-blocking` (its stage K1), pinned by commit; MurmelCraft writes no block maths of its own. Building and changing blocks follow in stages M2 to M10. The requirements BE-01 to BE-65 are in `docs/requirements.md` section 3.
- **Blocking editor, stage M2: corners.** Prepare ▸ New blocking… starts an empty blocking on the open mesh (an STL becomes its surface `wall`) and writes it at once. In the Blocking panel the Corners tool (Q) places a corner where a click lands: on a corner (it is picked), the work plane (the clip plane that cuts), else KoflCraft's curved wall, snapped within 8 pixels to a corner of sharp lines, a triangle corner or a sharp line, else on the wall, and tied to what it snapped to; a marker names the target first. Ctrl takes the wall only, Alt places a free corner; "Inside the wall by" puts a clicked corner inside the duct, free (your default too). The Move tool (V) drags a corner: a tied one slides on its wall or line, Alt lifts it off; dropped on another corner it is welded, in one step with the drag. Delete removes the selected corners, the palette welds two or frees a tied one, the panel lists every corner with typed coordinates. Undo and Redo (Ctrl + Z, Ctrl + Shift + Z while the panel is open) walk the blocking's own history, one drag one step; the editor's keys act only while its panel is open. Corner marks are shaded, shrink with distance, take the shape of their tie and are hollow while in no block. The check runs after every edit and warns (it never takes one back), with KoflCraft's tie check below it. Files with ties are written as `koflcraft.block-topology` 1.3 (1.1 from a development build opens too), else 1.0. Ten tools `block.new`, `block.add_vertex`, `block.move_vertex`, `block.remove_vertex`, `block.weld_vertices`, `block.set_tie`, `block.undo`, `block.redo`, `block.tool`, `block.hover`; codes BLOCKING007 to BLOCKING009. Session files keep the inset in the blocking's look. Every edit, snap and tie is KoflCraft's crate `mesh-blocking` (stages K2 and K3 with the editor's edits of KoflCraft PR #188).
- **Blocking editor, stage M3: build.** Blocks are built four ways in the Blocking panel. Corners (Q): click the four corners of one face, then the four across, in any order; the eighth click builds the block (the panel counts them, marks are numbered, Esc clears), and with four picked a drag pulls the face into a block. Section (X): the squared section of the duct under the pointer shows; a click places its four corners tied to the duct's lines, a drag sweeps it along the duct into a block and stops where the duct ends or branches. Extrude (E): a drag of an outside face grows a block on it, swept across a duct with its corners kept on the lines and the wall; Shift takes the whole front, Alt moves it straight. Every drag is read against the face's normal (or the duct's line) in space, so it works from any view, and is one step. Split (S) shows the cut through the edge's whole chain at the nearest cell border and cuts on a click; new corners on the wall stay on it, tied. Delete removes the selected blocks (the last one too), else the selected corners; "Cells along the chain" sets the cells of every block on a selected edge's chain, and a new block takes its cells from its neighbours, else "Cells of a new block" (8, your default too). Faces of new blocks that lie on the wall get its patch, the others go to `open`. Nine tools `block.ring`, `block.add_block`, `block.section`, `block.grow`, `block.extrude`, `block.split_block`, `block.remove_block`, `block.delete`, `block.set_count`; `block.hover` answers a `preview`. Session files keep the cells of a new block in the blocking's look. Every build is KoflCraft's crate `mesh-blocking` (stage K4's part for M3, KoflCraft PR #193).
- **Blocking editor, stage M4: connect.** The Connect tool (B) joins blocks that are there already. Click an outside face of a block (the panel names it; Esc forgets it), then a second one: faces apart get a bridge between them, paired with the least twist and kept right-handed; faces that share an edge get the block in their corner, whose two far corners complete the parallelograms and settle on a corner within reach, else on the wall's sharp line or the wall, tied. When the gap behind the first face is closed on all sides (its twelve edges are block edges), the panel says so and a second click on the same face fills it. Shift + click welds the first face onto the second in one step (one WeldVertices edit): the blocks share the face and keep the second block's counts. What a click would build, or why the crate refuses it, shows under the pointer first. Three tools `block.connect`, `block.fill_gap`, `block.weld_faces`; `block.hover` answers the Connect preview. Every way is KoflCraft's crate `mesh-blocking` (stage K4's rest, KoflCraft PR #196, BS-41).
- **Blocking editor tutorial.** `docs/blocking-tutorial.md` walks through everything stages M1 to M4 can do, on the made-up tee of `test-fixtures/blocking/tee`: open and look; place, move and weld corners; build the tee from scratch (section sweep, extrude along the duct and straight, split, delete and undo, cells along a chain, save, and `kofl mesh`, which grids it: 2816 hexahedra, least scaled Jacobian 1.0); and corner fill, face weld, bridge and a block from eight corners. Keys are given for a Mac first. It lists what is not built yet (M5 to M10), and the known issues found while checking it. The window test `blocking_tutorial_works_as_written` walks it as written; `blocking_tutorial_pictures` makes its 15 pictures. Linked from the guide and the Blocking editor's help page.
- **The Mac's delete key deletes in the Blocking editor.** `block.delete` was bound to Delete only, which on a Mac keyboard is fn + delete; the big delete key (Backspace) did nothing. It now takes Backspace too, as deleting measurements does.

### STEP models and flow spaces

- **STEP files open as the model to work on** (stage 1 of the flow space plan, requirements FS-01 to FS-08): File ▸ Import ▸ STEP model… reads a CAD model (AP203, AP214, AP242) as a surface in metres, one patch per body with its CAD name and colour. *Prepare for meshing* starts it at the new step **Flow space**, which says what the file holds and sets how finely its CAD faces are cut: Coarse, Normal, Fine, or own values for the distance, the angle and the longest edge, with a default you can save. Patches, roles, colours and hand marks stay on their CAD faces when the resolution changes, as one undo step. KoflCraft cuts the same triangles at the same setting. A broken file is refused with the reason, and what could not be read is listed. New tools `step.status` and `step.set_resolution`; `mesh.open` and `geometry.add` take `resolution`; codes MESH031 to MESH034; session format 1.41.
- **Patch map for KoflCraft**: Boundaries ▸ Save surface file as… (`patch.save` with a `.json` path) writes the patch map of the open STEP or STL file, so `kofl mesh part.step --patches part.json` meshes on the exact CAD faces with your patches.
- Files saved from the Boundaries menu are named in the status bar again.
- **Take the flow space out of a part drawn as metal** (stage 2 of the flow space plan, requirements FS-09 to FS-14 and FS-18). In *Prepare for meshing*, step **Flow space**, **Auto** marks the likely openings of a solid part of a STEP file, each with its reason, and leaves bolt holes out; **Mark openings** marks one with a click on an edge or its end face. Each opening has a name, a role (*Closed* fills the hole) and, if wanted, a straight duct in front of it. A hole left open is drawn and named, with a button to mark or close it. **Use the flow space** makes the space inside the model, its openings and walls as patches, and **Show the part** goes back; every change is one undo step. The search and the caps are KoflCraft's, so both programs make the same space.
- **Flow space file** `part.flow.toml`: the choices as readable text beside the STEP file. File ▸ Open brings everything back, and `kofl mesh part.flow.toml out` meshes the space on the exact CAD faces. New tools `flow.status`, `flow.find`, `flow.at`, `flow.propose`, `flow.mark`, `flow.edit`, `flow.remove`, `flow.inside`, `flow.use`, `flow.save` and `flow.load`; codes FLOW001 to FLOW005, MESH035 and MESH036; session format 1.42 keeps the openings.
- **Take the air side and the water side out of an assembly** (stage 3 of the flow space plan, requirements FS-15 and FS-16). In *Prepare for meshing*, step **Flow space**, the solid parts of a STEP file are now taken together, cut along their contact, so each fluid between them is a space of its own with a name, to take or to leave out. **Parts** chooses the solids and keeps a kind and a material for each. **Gaps between the parts** lists every place where two parts run along each other without touching, to **Close** or to **Keep** one by one or all at once, with the place in the picture. Of a shell-and-tube heat exchanger both sides come out with one press of **Auto**.
- An opening carries the name of its space, so a leak from the water into the air is named with its place, not meshed. The walls of each part are a patch of their own (`PART_wall`); the switch for it can be saved as your default. Volumes are measured in the background.
- The flow space file (`koflcraft.flow-space` 1.1) holds the parts, gaps, spaces and materials, and `kofl mesh NAME.flow.toml OUT --space water` meshes one of the spaces. New tools `flow.parts`, `flow.gap`, `flow.space` and `flow.solid`, code FLOW006; `flow.find` and `flow.propose` take `parts` (a list) in place of `part`; session format 1.43.
- Flow space files (`.flow.toml`) that KoflCraft writes now, with a mesher and a reason per part and whether a part is meshed with the fluid (format 1.3), open here, and MurmelCraft keeps those rows when it saves. It writes 1.3 itself: KoflCraft needs its version of 24 December or newer to read them.

### Porous structures

- **Porous structures, shown live** (plan "Porous structures in a housing", stage 2): Geometry ▸ Porous structure starts a TPMS lattice (gyroid, Schwarz P and D, IWP, Neovius, Fischer–Koch S, F-RD, Lidinoid, Split P, or your own formula; sheet, network or surface only) or a honeycomb of straight channels (square, rectangle, hexagon, triangle; cpsi or pitch, wall in mm or mil, fillet), or opens KoflCraft's `koflcraft.porous` file. It is drawn by a ray cast of KoflCraft's own field on the GPU, from the WGSL its crate `mesh-porous` writes, so every change in the Porous structure window shows on the next frame and the picture is the field KoflCraft meshes; a test compares the GPU's field with the CPU's at 1500 points for every type, form and shape. A mesh need not be open. Exact surface… writes the triangles of `kofl porous cell` as an STL with KoflCraft's report and shows them; Save as… writes the file KoflCraft reads. Tools `porous.new`, `porous.open`, `porous.set`, `porous.status`, `porous.save`, `porous.surface`, `porous.close`; codes PORO001 to PORO004; colour token `porous`. `view.fit` and `export.image` work on a porous structure alone.
- **Porous structure panel docked, menus without a mesh** (the maintainer's Mac test of 2026-12-21): the Porous structure panel now docks at the right edge like the Prepare and Blocking panels, with Detach to move it into a window of its own (Dock, or closing that window, puts it back; command `window.porous_window`) and Hide; F6 reaches it as its own region. Geometry ▸ Porous structure ▸ New TPMS lattice, New honeycomb and the other porous entries no longer wait for a mesh, and while a porous structure is shown the View menu, Fit and Export image work without one. The "Open a mesh" hint no longer covers a porous structure in an empty viewport.
- **Porous structures go into housings** (stage 4 of the porous plan): Geometry ▸ Porous structure ▸ Put into the open surface, or Put into a housing file…, fills the inside of an STL or STEP housing with the TPMS lattice or honeycomb shown, cut to the wall and joined to it with a fillet, walls that thicken towards the housing, or a closed layer on its wall. The housing's openings are found and become ports with free space, inlet or outlet, and the passage they feed: a port can close one side of the walls with a seal, for two fluids. All of it is drawn live on the GPU, as the structure alone in the see-through housing or as the one solid both become, and Exact surface… writes that solid as one closed STL with a report of its passages, loose parts and pockets. An STL counts as millimetres unless you choose another unit. New tools `porous.house` and `porous.unhouse`; `porous.set` changes ports, join and place; code PORO005.
- STEP parts with holes in a full cylinder open right at every fineness, and dark specks in the porous preview are gone.
- **Walls and cells of porous structures change across the part** (stage 3 of the porous plan): the Porous structure panel has a Grading section. Drag the points of a curve along x, y, z or r and the walls get thicker or the cells smaller while you drag; or type a formula with the distance to the housing, to a port, or to a point, axis or plane of your own. Cells may also go round the z axis in whole numbers, as in a pipe, and one TPMS type may turn into another. The walls stay as thick as asked where the cells change. Cell sizes along one axis are met exactly; sizes by formula are met as nearly as neighbouring cells can without tearing, and the panel names the largest difference. The panel says how thick and how large walls and cells became and where, and names a wall that vanishes or closes its passages instead of limiting it silently. All of it works in a housing and in Exact surface…. New tool `porous.grade`; structure files with a grading are `koflcraft.porous` 1.2.
- The Porous structure panel no longer changes values of an opened file that lie beyond its sliders and number boxes; they stay until you change them.

### Materials, light and scenery

- **Render settings: materials and studio light** (the maintainer's cards of 2026-12-21): View ▸ Render settings opens a new panel (docked at the right, Detach, Dock, Hide) with four lights (the head light as before, Studio, Soft box, Outdoor), an exposure in stops and a switch for lights that follow the view or stay with the model. Every surface takes a material: fourteen presets (matte, satin, plastic, rubber, ceramic, glass, chrome, steel, brushed steel, aluminium, titanium, gold, copper, brass) or your own colour, metal, roughness, clear coat and opacity, for all surfaces at once, the porous structure, or one item (Material… in its menu). Shaded with the metal and roughness model of Burley and Karis and the Khronos PBR Neutral tone mapping; faces coloured by a field stay matte so their colours match the colour bar. Tools `render.set`, `render.material`, `render.status` (codes LOOK001, LOOK002); undo, defaults and session files (format 1.34) keep them.
- **Render settings: sun, shadows and ambient occlusion** (the maintainer's card of 2026-12-21, "also real shadows"): with the Studio, Soft box or Outdoor light, the main light is a sun you move by azimuth and elevation (Render settings, Sun and shadows; `render.set` `azimuth`, `elevation`). It casts soft shadows between the parts (a shadow map with percentage-closer soft shadows) and onto a ground under the model, and ambient occlusion from 24 directions darkens the light where other parts hide it; each can be turned off. The porous structure shades its own walls. The head light and faces coloured by a field are unchanged. Session format 1.35 keeps the sun and its shadows.
- **Material… in every geometry menu** (the maintainer's Mac test of 2026-12-22): the entry that opens the Render settings panel on an item showed only while that geometry was see-through. It is now in the menu of the case's name and look button and of each added geometry, whatever their look.
- **Smooth shading** (the maintainer's cards of 2026-12-22): surfaces are shaded smoothly, a normal at each point blended from the faces meeting there (Phong shading), so curved parts look curved instead of one tone per face; edges sharper than *Sharp edges from* (30°) stay sharp, and the outline stays as meshed. On with every light, the head light too; Render settings, Smooth shading switches it off (`render.set` `smooth`, `crease_deg`; command "Smooth shading on or off"). Session format 1.36.
- **Shadows reach everything drawn**: an added geometry larger than the mesh or standing beside it (a floor, a wall) now casts and receives shadows and is no longer cut off at the far edge of the picture. The ambient occlusion is soft: it fades with distance and no longer leaves stepped copies of the parts on flat surfaces.
- **A floor under the model** (the maintainer's card of 2026-12-22): Render settings, Floor shows a plane under the model's lowest point that takes its shadows, under every light; its height is adjustable and it has its own material (the Floor entry of the material list). **Up direction** says which axis the floor, the ground and the sun's height are measured from, for models that do not stand on Z. `render.set` `floor`, `floor_height`, `up`; `render.material` item `floor`; command "Floor on or off". Session format 1.37.
- Scenery round the model: add an STL (or mesh) as surroundings with **Geometry ▸ Add scenery…** or **+ ▸ Scenery…** in the model tree (`geometry.add` with `scenery: true`). It is drawn with its own material and casts and takes shadows, but clicks go through it, clip planes and cutouts do not cut it and Fit does not count it. Session format 1.38.
- STEP files as geometry and scenery: **Add geometry…** and **Add scenery…** read .step and .stp, tessellated by the crate KoflCraft meshes from (`mesh-step`), in metres. A **Size** menu (right-click the row; `scale` of `geometry.add` and `geometry.set`) multiplies a file by 0.001 or 1000 when its unit differs from the model's. New codes GEOM005 to GEOM007.

### Results

- **Streamlines run through polyhedral meshes.** They stopped partway inside KoflCraft's polyhedral meshes, because the search for the next cell took the faces of polyhedra for flat. In a flow through the heat exchanger's housing (92,905 polyhedra), 68 of 75 lines stopped inside before; now none does: 74 reach an outlet and one ends at the wall.

### SPH particles

- **SPH particles** (the maintainer's card of 2026-12-22): File ▸ Open SPH particles… shows the particles of a smoothed particle hydrodynamics run (FoehnCraft's `sph/particles_<step>.vtkhdf`) as shaded spheres, all of them and with no mesh needed, or inside the mesh of a run coupled to the finite volume solver. A docked panel picks the fluid, the walls or one body, the colour by any field with its own colour bar, the size, a slab between two planes and the range; the mesh's clip planes cut the particles too. Time series, movies, undo and session files (format 1.39) keep them. Tools `particles.open`, `particles.set`, `particles.clear`; codes SPH001 to SPH003. `murmel bench make --particles N` writes a made-up splash to try it, and `murmel bench run` times it: 9 million particles open in about half a second on four threads.
- **SPH liquid as a surface, and sections through it**: the SPH particles panel (Fluid as, Detail, Section) and `particles.set` (`form`, `detail`, `section`) show the liquid of a particle run as one closed, smooth surface coloured by any field, with the volume inside it, and a plane through the liquid with the field between the particles, one side taken away. Lone drops stay. It works step by step in time series and movies, and is kept in undo and session files (format 1.40). A million particles take about 0.6 s a step on four threads. A two-dimensional run is refused (SPH004).

### Chat and Ratsch

- **Chat without a mesh** (the maintainer's report of 2026-12-22): Window ▸ Chat, Chat in a window of its own, New chat and Stop the chat's answer no longer wait for a mesh, so the chat can be opened right after the start to open a file or to work with KoflCraft and FoehnCraft.
- **The chat searches the web** (the maintainer's choice of 2026-12-23): Claude Code, OpenAI Codex, the Claude API and the OpenAI API use their own web search in MurmelCraft's chat and in Ratsch. Each search and each page read is a step whose pages open as links, and the pages an answer rests on are links in the answer. A globe beside the assistant shows whether the search is on and switches it (also *Search the web* in *Chat settings*, `web` in `settings.set_chat`); it is dimmed for local models and typed commands, which have none. With an API key the chat's cost counts the searches.
- **No message without a reaction**: an answer that arrives in one piece instead of a stream is shown, and a turn that ends without an answer says so and what to do. Once there is text in the message box, the key that sends it (Cmd + Enter or Ctrl + Enter) stands out beside the assistant.
- Links to web pages in the chat's answers can be clicked.
- **The chat writes and reads text files in your project** (the maintainer's choice of 2026-12-23): scripts, FoehnCraft case files, tables and notes, with every assistant, in MurmelCraft's chat and in Ratsch. Two more folders of the project are written in, `scripts/` and `cases/`. A file that is replaced keeps its earlier version in a folder `earlier` beside it, so nothing asks and nothing gets lost; click such a step for the text and *Copy*. Hidden files stay hidden, and a link out of the project is not followed.
- **Choose the chat's project folder in MurmelCraft too**, by a click on the first row of *Folders and files* or in an empty chat (`chat.set_project`); no mesh needs to be open. Until you choose, the project stays the folder of the mesh that was open when the chat began, also when the assistant opens a result from a run's folder.
- **The chat runs Python scripts** (the maintainer's choices of 2026-12-23): the assistant writes a script into the project and runs it with your own Python, with every assistant, in MurmelCraft's chat and in Ratsch. A card shows the script first, with *Run once*, *Allow scripts in this chat* and *Refuse*; errors go back to the assistant, *Stop* ends the script and all it started.
- **Scripts are fenced in** by the system on macOS and, with Bubblewrap, on Linux: they read the project and the folders you added, write only in the project's folders for the chat, and have no network and none of your environment variables. Windows has no such fence, so there every script asks and the card says so.
- **Missing Python packages** are named, and the assistant can install them from PyPI; that asks every time and shows the command. *Python for scripts* in *Chat settings* (`python` in `settings.set_chat`) names the Python to use.
- **Long runs go on in the background of the chat** (the maintainer's choice of 2026-12-23): a mesh build, a solver run or a script that takes longer than 20 seconds no longer blocks the conversation. A row above the message box shows each job with its progress and a cross that ends it; you keep writing, and when a job ends the assistant is told and goes on by itself. `chat.list` names the jobs, `chat.stop` with `job` ends one.
- *Stop* now also ends the call under way of the answer it stops, and nothing the chat started outlives the window.
- **Starters in the chat**: tested files the assistant can begin from (`files.starter`): a pipe with fins in build123d, its FoehnCraft case with water, metal and air, and a script that writes the fin efficiency of a result as a 3D field. With KoflCraft's finned pipe template one message goes from a few numbers to the coloured result; [docs/chat.md](docs/chat.md#an-example-a-pipe-with-fins) shows it step by step.
- In the chat, KoflCraft and FoehnCraft can write into a new folder below `meshes/` and `runs/`; before, the call failed because the folder was not there. A Python environment below `/tmp` is found on Linux too.
- **Gallery**: [a pipe with fins](docs/gallery.md#pipe-with-fins), the case the chat sets up from one message: the local fin efficiency on the metal and the temperature around it.

### Window, keys and SpaceMouse

- **R zooms home** (the maintainer's request of 2026-12-22): R now runs Home view beside the Home key, next to F (Fit) for a full view reset. In Prepare for meshing, Edges step, Relax moves from R to Shift + K (K keeps). Both can be changed in the Shortcuts window.
- A built-in key added in a later version now joins your saved shortcuts, unless another command has it; keys you took away stay away. This brings **R** (home view) to shortcut lists saved before it existed, and **Shift + K** (relax lines) likewise.
- **Properties stay out of the way.** The Properties panel is hidden when MurmelCraft starts and when a file opens. The i button in the toolbar (or P) shows and hides it.
- **Nothing is greyed out for want of a mesh unless it reads the mesh.** With only a porous structure, SPH particles, an added geometry, spray parcels or injector devices open, clip planes, cutouts, Add geometry… and Add scenery…, the geometry's look, saved views, zoom to box, pictures, movies, print and sessions now work, in the menus, the search, the toolbar, the model tree and the tools. What still needs a mesh reads its cells, faces or fields: slices, iso-surfaces, field colouring, streamlines, regions, patches, measurements and probes. The list with its reasons is in one place, and a test runs every command without a mesh against it. A geometry, parcels or devices opened first stay when a mesh opens beside them.
- **The SpaceMouse moves everything that is shown.** Without a mesh the window dropped the cap's movements, so a porous structure, particles or a geometry alone stood still and reconnecting did not help; only loading a mesh did.
- A time series of parcels alone plays without a mesh.
- **X, Y and Z switch the clip plane on and off.** Press X to clip along X, press X again to turn the clip off; another axis key switches to that axis as before. The Clip entries in the menus and the command palette do the same, as the toolbar's buttons already did.

### Kraxn and downloads

- **Kraxn: the right hint under a failed request.** A failed request got the hint about GitHub's limit of 60 requests an hour whenever the digits 403 or 429 stood anywhere in the message, also in the URL (a port, a version, the id of a release file). A page that was not there or a dead line was then explained as the request limit. The hint now goes by the answer's status alone. This also ends a window test that failed in about one run in fifty (`wizard_builds_from_source`: its stand-in server's random port could hold those digits, and the longer hint pushed the next control out of view).
- **Kraxn 0.3.0 gives Ratsch a menu entry**: installing MurmelCraft 0.12.0 or later also makes Ratsch's own menu entry (`io.github.chiefenne.ratsch.desktop` on Linux, `Ratsch.app` in Applications on macOS, `Ratsch.lnk` in the Start menu on Windows), starting `current/bin/ratsch`, and removing MurmelCraft removes it. The catalogue lists `ratsch` among MurmelCraft's programs and names such windows under `[[product.apps]]`; an older MurmelCraft without `ratsch` gets no entry.
- **Bills of materials with every release.** `tools/sbom.sh` writes a
  CycloneDX 1.6 file for each program and release target; Executables
  attaches them to the release and lists them in `SHA256SUMS.txt`.
- **Known vulnerabilities stop a release.** `tools/vulncheck.sh` checks the
  lock file against the RustSec advisories, in CI on every push and pull
  request, once a day, and before each release.
- **Updated dependencies:** `serde_json` 1.0.157 (RUSTSEC-2026-0649, -0650,
  -0659: deeply nested JSON could end the MCP server) and
  `pin-project-lite` 0.2.19 (0.2.18 was withdrawn).
- **The Windows programs build again:** the compiler ran out of stack on
  the STEP reader (`step-io`); it gets 64 MiB now.
- **The Mac disk images get a size of their own**, with 200 MB to spare:
  after a build stopped because the image had no space left.

### Tests and docs

- The chat relay's test of a wrong token no longer fails now and then: the listener may hang up before the refused client's second line, which the test took for an error.
- The window test of Cancel on a FoehnCraft derive no longer fails by chance: its stand-in program writes its file itself, and the test cancels only once there is a file to remove.
- The requirements list names the stages of the flow space plan as the plan does (FS-17, FS-19, FS-20, FS-21).
- The checks on GitHub take a current Mesa for the picture tests again: the cache kept the first one, whose software renderer shaded graded porous structures wrongly.

## 0.12.0 (2026-12-21) – Chat panel, Ratsch and richer image export

**In one paragraph.** MurmelCraft 0.12.0 adds a **chat**: a panel in the
window (Shift + S) where you write what you want done and an assistant does
it with MurmelCraft's tools, and with KoflCraft's and FoehnCraft's beside
them, each call shown as a step and judged by your rules (looks run, writes,
closes and long jobs ask on a card, anything outside your folders asks or is
refused). The assistant is Claude Code or OpenAI Codex with your own
sign-in, the Claude or OpenAI API with a key kept in the system's keychain,
a local model of Ollama or LM Studio, or the offline typed commands.
**Ratsch** is the same chat as a window and program of its own, which drives
all three programs and an open MurmelCraft window. **Image export** grows
up: four backgrounds, presets and defaults, titles, texts and a timestamp,
a logo and a watermark, pictures up to 32768 pixels a side in tiles,
supersampling and print sizes, JPEG, TIFF and WebP, a preview with a frame
guide and Export again. Slices and clip planes get a handle switch
(Shift + H) and a right-click menu with numbers, arrows, streamlines and a
CSV export. Session files go to format 1.31 (chats, slice arrows); older
files open as before.

### Highlights

- **Chat in the window** (Shift + S, Window ▸ Chat) with Claude Code, OpenAI Codex, the Claude or OpenAI API with your key, local models or typed commands, driving MurmelCraft, KoflCraft and FoehnCraft.
- **Ratsch**, the standalone chat window, a new program in every download, and `Ratsch.app` (signed and notarized) beside `MurmelCraft.app` in the Mac `.dmg`.
- **Richer image export**: backgrounds, presets, texts, logo, watermark, tiles up to 32768 px, supersampling, print size, four file types, preview.
- **Slice and clip plane menus**: handles on and off (Shift + H), offset and normal as numbers, Duplicate, Show only, arrows and streamlines per slice, CSV export.
- **New FoehnCraft logo** in Kraxn and the chat panels.

### Known limits

- Kraxn does not install Ratsch yet; take it from the MurmelCraft download (`Ratsch.app` in the Mac `.dmg`, `ratsch` in every archive).
- `Ratsch.app` uses MurmelCraft's icon, as its window does.
- Whether the docked chat sits in its own window is not remembered across restarts.
- A folder taken out of *Folders and files* stays readable to programs already running until they start again (the chat's own rules still ask).
- The manual blocking editor is not in this release.
- STEP files are read through the tessellation; the SpaceMouse works on macOS only.

### All changes

### Chat and Ratsch

- **Chat** (Shift + S, Window ▸ Chat): a panel where you type what you want done and an assistant does it with MurmelCraft's tools. Each call is one compact row that opens on a click; looks and new files in the project's `exports/`, `meshes/` or `runs/` run, overwriting, closing, settings and long jobs ask on a card (Allow once, Always allow, Refuse), and anything outside the project folder is refused. Rules per project in `murmel-agents.toml`. The first assistant, *Typed commands*, works offline with the search's short commands; Claude Code, local models, API keys and Codex follow. Guide: [docs/chat.md](docs/chat.md).
- New tools `chat.send`, `chat.stop`, `chat.new`, `chat.select`, `chat.answer`, `chat.list`, `chat.show` and `settings.set_chat` (`[chat]` in settings.toml); codes `CHAT001`–`CHAT005`.
- Session files 1.31 keep the chats (never keys or pictures).
- New crate `murmel-chat`: the conversation, approval rules and panel shared with Ratsch.
- **Claude Code in the chat**: choose *Claude Code* as the assistant and write in sentences. It runs on your computer with your own sign-in (no key stored), with its own tools off and only MurmelCraft's tools, through the chat's MCP relay (`murmelcraft --chat-relay`), so each call is judged, shown and undoable like the others. The chat keeps Claude Code's session to go on after Stop or a reload. `MURMEL_CLAUDE` names the program if it is not found.
- **Local models in the chat**: choose *Local model* and a model of Ollama or LM Studio, found on this computer by themselves, or of any OpenAI-compatible server you name (`local_url`). The model gets a core set of tools and finds the others with tool search. New tool `chat.models`, code `CHAT006`; `[chat]` keeps `models` and `local_url`.
- **The Claude API and the OpenAI API in the chat, with your own key**: choose *Claude API (your key)* or *OpenAI API (your key)*, paste the key once into the panel's *API key* field and it is kept in the system's keychain (macOS Keychain, Windows Credential Manager, the Secret Service on Linux); `ANTHROPIC_API_KEY` / `OPENAI_API_KEY` win when set. Keys never go into a file, a chat or a result (only their last four characters). The chat shows tokens and cost at list prices, and `cost_cap_usd` (`[chat]`, `settings.set_chat`) stops a chat that passes it. Claude Sonnet, Opus, Haiku 5.5 and Fable 5.2 (Messages API, streamed, prompt cache); GPT-6.2 Sol and Astra (Responses API). New tools `chat.set_key`, `chat.forget_key`, code `CHAT007`; new dependency `keyring` (MIT OR Apache-2.0).
- **OpenAI Codex in the chat**: choose *OpenAI Codex* and write in sentences. It runs on your computer with your ChatGPT sign-in (no key stored), as `codex app-server` with its shell, apps and web search off, a read-only sandbox, your own MCP servers off for the run, and MurmelCraft's chat relay as its only tools, so each call is judged, shown and undoable. The chat keeps Codex's thread to go on after Stop or a reload. `MURMEL_CODEX` names the program if it is not found.
- **KoflCraft and FoehnCraft in the chat**: with any assistant but *Typed commands*, MurmelCraft starts `kofl mcp` and `foehn mcp` for the chat's project (meshes in `meshes/`, runs in `runs/`) and offers their tools as `kofl.*` and `foehn.*` beside its own, judged by the same rules. Builds and runs are long jobs: they ask, then run in the background with their progress in the call's row, and Stop cancels them. A program's own questions are answered yes only for calls you allowed. `MURMEL_KOFL` / `MURMEL_FOEHN` name the programs if they are not found; `chat.list` shows which run.
- **Ratsch, the standalone chat window**: new program `ratsch` (crate `ratsch`, no viewer crates) with the logos of MurmelCraft, KoflCraft and FoehnCraft across the top and what each can do now, a project folder row and the shared chat panel. MurmelCraft joins the hub as a third program through `murmel mcp --root PROJECT`, with `--live` while a MurmelCraft window is open (so the assistant drives that window), its tools offered as `murmel.*` with MurmelCraft's kinds and core set. Same assistants, rules (`murmel-agents.toml`) and keychain keys as the window; its settings in `ratsch.toml` and its chats per project folder in `ratsch-chats.json` in MurmelCraft's settings folder. `MURMEL_CLI` names `murmel` if it is not beside Ratsch or on the PATH. The assistants' setup, MurmelCraft's approval kinds and core tool set moved into `murmel-chat` (`providers`, `policy::murmel_kind`, `policy::MURMEL_CORE`) so both windows share them.
- **Ratsch.app on the Mac**: the `.dmg` holds `Ratsch.app` beside `MurmelCraft.app`, signed with the Developer ID and notarized, with `murmel` inside it so the chat window starts on a double click and drives MurmelCraft with nothing else installed.
- **No size limit on files in the chat**: the chat hands a program a file's name and the program reads it from the disk, so nothing is copied through the chat. KoflCraft's server limits for unknown assistants (8 MiB per file, 200,000 patch facets, 20,000 sites; STLs above 8 MiB were refused with IO003) are lifted with a policy file (`programs/kofl-mcp.toml`, written when missing; yours is kept). A build over KoflCraft's size estimate still asks first.
- **Folders and files the programs may read**: the project's `murmel-agents.toml` keeps a `[read]` list of folders (with all below them) and single files beside the project folder. MurmelCraft, KoflCraft and FoehnCraft get them as read roots, never as write roots. Tools `chat.allow_read` and `chat.forget_read`; `murmel mcp --read-root` now takes a single file too.
- **The chat window, reworked** (the maintainer's cards of 2026-12-09): a side panel in the model tree's look with the bands *Chats*, *Folders and files* and *Programs* (it folds away below 640 points), the conversation with your messages as bubbles, the assistant's text laid out (headings, lists, bold, code), and the calls of one answer gathered in one box of steps in plain words with the program's logo, a progress bar for long jobs and input and result on a click. A question is a card pinned above the message box. The message box keeps its place: a long message scrolls inside it (4 to 12 lines), and you can write the next message while the assistant answers. The assistant and its model are one chip in the box; pictures, the API key and Ratsch's theme are under *Chat settings*.
- **Drop files and folders on the chat**, or add them with the paper clip or **+**: they join the project's *Folders and files* (read only, a folder with everything in it) and are named in the message as chips. In MurmelCraft's window a drop on the chat goes to the chat, a drop elsewhere opens the file as before. Programs write only in the project's `exports/`, `meshes/` and `runs/`.
- Icons: 20 more Lucide glyphs in `assets/icons/lucide-subset.ttf`; `murmel-chat`'s panel now decodes the three logos itself (`png`, already in the workspace).
- **A path outside your folders asks** instead of being refused (the maintainer's card of 2026-12-09): *Allow once*, *Add its folder for good* (it joins `[read]` in `murmel-agents.toml`) or *Refuse*; one card covers a call that is also a long job. `outside = "refuse"` keeps the old refusal; writing outside the project stays refused. A running program now starts again only for a call that names a path in a folder added since, so adding a folder never ends a build or run under way.
- **Cmd/Ctrl + Enter sends a message, Enter starts a new line** (the maintainer's card of 2026-12-09).
- **The chat in a window of its own**: a button in the chat's title row and Window ▸ *Chat in a window of its own* (`window.chat_window`) move MurmelCraft's docked chat into a second window and back.
- **Text size of the chat**: Small, Normal, Large in *Chat settings* (`text_size` in `[chat]`, `settings.set_chat`, and in `ratsch.toml`).
- **Paths of KoflCraft and FoehnCraft calls are the project's**: a relative path the assistant gives a KoflCraft or FoehnCraft tool (`manifold.stl`, `meshes/manifold`, a case's `manifold.toml`) is made absolute in the project folder before the call. KoflCraft looked for it below `meshes/` (IO003) and FoehnCraft below its own working folder (outside the read roots). Both programs now run in the project folder, so a case's relative `[output] directory` lands in the project's `runs/` instead of being refused (MCP003); their action tables and journals stay where they were. Found while making the Ratsch picture.
- The message box shrinks back once a question above it is answered; it kept the question's height.
- **Long chats**: past about 120,000 characters of history, tool results older than your last three messages go to the model as one-line summaries (API keys and local models); the chat itself keeps everything.
- **New FoehnCraft logo** in Kraxn's window and the chat panels (`assets/logo/foehncraft-256.png`).

### Image export

- **Export backgrounds.** Exported pictures and movies take the theme's gradient, a transparent background, a solid colour of your choice (white unless picked) or your own two-colour gradient with an angle (`export.image` and `export.movie` `background`, `color`, `top`, `bottom`, `angle`), and the picture's theme in the window (the maintainer's card of 2026-12-13, "All four modes").
- **Export defaults and presets.** Every value of an export's look can be your default (right-click any value in the Export image or Export movie window, or `settings.set_default` kind `export`), and named presets keep whole looks in settings.toml (`export.preset_save`, `export.preset_list`, `export.preset_delete`, `export.image` `preset`); a picture lays the call over the preset over your defaults (card "Defaults + named presets").
- **Export texts and timestamp.** Exported pictures and movies take a title, up to 16 texts of your own (several lines, size, colour, opacity, with or without a panel) with fields filled in for each picture (`{file}`, `{field}`, `{step}`, `{sim_time}`, `{date}`, `{time}`, `{datetime}`), and the date and time of the export in four formats or your own strftime pattern (`export.image` and `export.movie` `title`, `texts`, `timestamp`, `timestamp_format`, `timestamp_pattern`; the maintainer's cards of 2026-12-13, "Title + text with fields" and "Export time, formats"). The local time comes from jiff (Unlicense OR MIT).
- **Export overlay places.** The legend, the axis triad, the series' time, the title, each text and the timestamp go at any of eight places, overlays at one place stack, the colour bar can lie under the picture, and `overlay_scale` makes all overlays larger or smaller (`legend_at`, `legend_orientation`, `axes_at`, `time_at`, `overlay_scale`; card "Anchors, legend turn, size"). The Export image and Export movie windows have a "Texts and layout" section with a timestamp preview. Without these values pictures look as before.
- **Export logo and watermark.** Exported pictures and movies take a logo from a PNG or SVG file at any of the eight places, its width a share of the picture's, with its opacity (`export.image` and `export.movie` `logo`, `logo_at`, `logo_size`, `logo_opacity`; the maintainer's card of 2026-12-13, "PNG and SVG"), and a watermark of text (with fields) or the logo, repeated across the picture turned 30 degrees or once at a place (`watermark`, `watermark_logo`, `watermark_mode`, `watermark_at`, `watermark_size`, `watermark_opacity`, `watermark_color`; card "Corner, diagonal choice"). SVGs are drawn by resvg (Apache-2.0 OR MIT). The export windows have a "Logo and watermark" section. Over MCP a logo comes from the call alone, inside the read roots; a missing or unreadable logo says EXPORT010.
- **Large, sharp and print-size pictures.** `export.image` draws pictures up to 32768 pixels a side in seamless tiles (off-axis projections, overlays laid out for the whole picture), streamed into the PNG band by band so memory stays small (the maintainer's card of 2026-12-13, "Tiles up to 32768 px"); `supersample` 2 or 3 makes each pixel the mean of 4 or 9 rendered ones in linear light, in pictures and movies (card "1x, 2x, 3x choice"); `paper` (A5 to A2, Letter, Tabloid, one or two journal columns) or `print_width` / `print_height` in mm or inches set the pixels at the dpi, 300 by default, and a point then prints a point (card "Print size plus presets"). The Export image window has Print size and Supersampling, the Export movie window Supersampling.
- **Picture file types and the recipe.** `export.image` writes PNG, JPEG, TIFF or WebP by the file's extension (the maintainer's card of 2026-12-13, "PNG, JPEG, TIFF, WebP"): PNG and TIFF up to 32768 pixels a side, streamed band by band (TIFF strips compressed with Deflate), JPEG (`jpeg_quality`, never transparent) and lossless WebP up to 16383; `format` adds an extension to a path without one. Every picture keeps its recipe (look, camera and the mesh's file name, never folders) unless `recipe` is false, and `export.restore_view` or File ▸ Export ▸ Restore view from picture… brings that view back and fills the Export image window with the look (card "Recipe + restore view"; `EXPORT011` when a file holds none). The Export image window has File type, JPEG quality and the recipe box.
- **Export preview and quick commands.** The Export image window shows a thumbnail of the picture (background, overlays, texts and logo scaled with it), and the viewport outlines the part of the view the picture shows (the maintainer's card of 2026-12-13, "Frame guide + thumbnail"); agents get the same with `export.preview`. **Export again** (Ctrl + Alt + E) writes the last picture once more beside the last file, never over it, and **Copy the view with the export look** (Ctrl + Alt + C) puts the window's picture on the clipboard (card "Both commands"); both keys can be changed in Shortcuts.

### Slices, clip planes and menus

- **Plane handles on and off** (Shift + H, Display ▸ Show or hide plane handles, `display.handles`): the dashed outline and the drag handles of the slice or clip plane you move now hide and show together. Each slice and clip plane row in the model tree has a handle icon, lit on the plane that has the handles: click the lit one to hide them, or another plane's to move them there. The switch is kept in session files (format 1.30) and can be saved as your default.
- **Right-click menus of slices and clip planes** open anywhere on the row, not only on the name, and inside the plane's dashed outline in the viewport. They start with **Show handles**.
- **Slice menu with numbers**: the right-click menu of a slice now takes its offset from the mesh's centre, its normal (x, y, z) and, for a series, the number of planes and their spacing as typed or dragged values. **Duplicate the slice** adds one on the same plane with the same series, and **Show only this slice** switches the other results off.
- **Isolate on results** (`display.visibility` isolate with slices, iso-surfaces, streamlines, surface values, datum surfaces, arrows, parcels or devices) now shows only those results and switches the others off. The geometry stays as it is. Before, it only switched them on.
- **Slice menu results**: right-click a slice for **Arrows on this slice** (the vector arrows on this slice or off it, the others unchanged; `slice.set` `arrows`, session format 1.30), **Streamlines from this slice** (a new set seeded on an even grid across it) and **Export values to CSV…** (`slice.export`). The CSV has a line per cell the slice cuts, with the plane, the cell, the centroid and area of its section, and each field's cell value, vectors as _x, _y, _z.
- **File ▸ Import** lists STL, VTK, Fluent and OpenFOAM in that order; labels, keys and behaviour are unchanged (#226).

## 0.11.0 (2026-12-11) – Schlieren images, Prepare for meshing, Kraxn on Windows

**In one paragraph.** MurmelCraft 0.11.0 adds **Prepare for meshing**, one
guided panel that takes an STL to a surface KoflCraft can mesh in the steps
Heal, Patches, Edges, Small features and Check, on the feature-edge and heal
crate shared with KoflCraft, so both programs find the same lines, small
features and problems. Compressible results show as **schlieren and
shadowgraph images**, on surfaces and, for 3-D results, along the line of
sight through the whole volume. **Kraxn 0.2.1** asks for administrator
rights on Windows again (KRX008, Foehncraft #408). The surface file goes to
1.1 (feature lines); 1.0 files open as before. Session files stay at format
1.27.

### Highlights

- **Prepare for meshing**: Heal, Patches, Edges, Small features and Check in one panel, shared with KoflCraft; surface file 1.1.
- **Schlieren and shadowgraph images**: four looks, on planes and along the line of sight.
- **Kraxn 0.2.1**: the Windows system install shows the UAC prompt again instead of KRX008.
- **MurmelCraft guide**: which tool fits which job, with matrices of what works with what.

### Known limits

- Kraxn's Windows fix was built from the cause in the code; it was not yet run on a Windows machine before this release.
- STEP files are read through the tessellation; meshing on the exact CAD faces is planned (PM-21).
- The SpaceMouse works on macOS only; Windows and Linux follow.

### All changes

### Prepare for meshing

- **Prepare for meshing.** One guided panel on the right takes an STL to a surface KoflCraft can mesh, in four steps: Patches, Edges, Small features and Check. It opens by itself at Patches when an STL or a surface file opens (Shift + B opens or closes it, the new Prepare menu replaces Boundaries). The step bar shows each step's state and any step opens with a click; each step has an Auto button (in Patches: all the rest becomes walls); the foot row has Undo, Redo (new: the patch editor now redoes), Save (Ctrl + S while the panel is open; a dot marks unsaved changes) and Next. The Patches step is the patch editor. Edges and Small features are visible but wait for the feature-edge crate shared with KoflCraft. New tools `prepare.status`, `prepare.auto`, `prepare.undo`, `prepare.redo`, `prepare.save`; codes PATCH009, PREP001, PREP002.
- **Requirements and design.** `docs/requirements.md` records the feature-edge requirements decided on 2026-12-10 for KoflCraft and MurmelCraft (PM-01 to PM-13), with the parts that wait for the shared crate marked; `docs/prepare-for-meshing.md` holds the panel's design, the maintainer's twelve choices and what MurmelCraft needs from the crate.
- **Prepare for meshing: Edges and Small features.** The two steps now work, on the feature-edge crate `mesh-features` shared with KoflCraft, so both programs find the same lines and the same small features. Edges: a slider finds the lines turning more than an angle (live while it moves, proposed again when let go, savable as your default), a cell size the proposal is made for, lines drawn keep (thick amber), relax (dashed grey) and unmarked (blue) with red rings at loose ends, each class with an eye; click, Shift / Ctrl (Cmd) click or drag a box to select lines, a tip names the line's class, length and the rule's reason, and Keep (K), Relax (R) and Automatic (U) mark them. Small features: one list, those that stop the mesh first with "The mesh will stop here" and the cell size that would resolve it, Go to (J, Shift + J), Let the mesh go over it and Back to automatic. Every edit is one step of the panel's undo history, and the step bar goes to the step of the edit.
- **Surface file 1.1.** The surface file now holds the feature lines (VTK line cells), their class, origin and reason, the settings and the small features, in the layout agreed with KoflCraft; a file without lines is still written as 1.0, and 1.0 files open as before. A contract test checks both directions on KoflCraft-written files of the public T-junction.
- **New tools** named as KoflCraft's: `edge.detect`, `edge.propose`, `edge.set`, `edge.list`, `feature.small`, and for the window `edge.preview`, `edge.hover`, `edge.select`, `edge.show`, `feature.go`; codes PREP003 to PREP008; `prepare.auto` now runs Edges and Small features too (PREP001 when no cell size is known yet). New help page "Feature lines and small features".
- **Kept feature lines are drawn thick.** In Prepare for meshing, lines the mesh keeps are 3 px wide (scaled in exported pictures), relaxed lines stay thin and dashed and unmarked ones thin, so the classes read apart in grey-scale prints too (the maintainer's card 3 of 2026-12-10). The renderer gained a thick-line pass for them.
- **A surface file's feature lines show as it opens**, before any edit (they showed only after the first edit).
- **Heal step and problem zones in Prepare for meshing** (requirements PM-14 to PM-20, the maintainer's eleven cards of 2026-12-11). Heal is step 1: its checks (near-equal points, duplicate and needle triangles, winding, holes, non-manifold edges, loose pieces, self-intersections, almost planar openings) show what the STL import found and arrive working with the heal module of KoflCraft's shared crate (`heal.check`). Problem zones colour the surface red where KoflCraft stops the mesh and yellow where poor cells are likely, and the Check step lists them with their options (`zone.list`, `zone.set`, `zone.show`, `zone.go`): cap a dead-end gap (a preview from the crate's `cap_gaps` and `apply_caps`, the gap outlined; never written into the file), let the mesh go over it, allow smaller cells, close it in the CAD (Save writes `<surface>.cad-todo.toml`), back to automatic.
- **Shared crate at KoflCraft d7517e8:** narrow rings at least the min size wide are resolved with cells of their width, and dead-end gaps narrower than a cell get the action `cap`, as in KoflCraft. A new contract fixture (a made-up slotted box with a chamfered edge, written by `kofl`) checks both.
- Docs: STEP is read and tessellated by one crate that MurmelCraft and
  KoflCraft use unchanged (PM-19); PM-21 (decided on a card) and the note
  `docs/step-without-tessellation.md` on meshing a STEP file on its exact
  CAD faces, with the tessellation only as picture and start mesh.

### Schlieren and shadowgraph

- **Schlieren and shadowgraph images** (Results ▸ Schlieren, Alt + K, `schlieren.set`, `schlieren.clear`): a compressible result as a schlieren system or a shadowgraph sees it, on the walls, slices, iso-surfaces and datum surfaces and on 2-D results. Four looks: exponential (Quirk and Karni), knife edge at an angle, colour schlieren with a colour-wheel legend, and shadowgraph. The refractive index comes from the density by Gladstone–Dale, with FoehnCraft's species mixed in, else from the temperature at constant pressure or a scalar you name; the light is parallel, along the view (across the plane of a 2-D result). The sensitivity k (default 3) is scaled to the 99th percentile of the gradient and can be saved as your default. The image is a field of the result (`schlieren`), so it follows time steps, exports and session files (format 1.28).
- **Density quantities in Derived fields:** the density gradient, its magnitude and the density Laplacian, under a new Density group.
- A test file of an oblique shock, `test-fixtures/vtkhdf/shock_fields.vtkhdf`, written by the fixture script.
- **Schlieren and shadowgraph images along the line of sight** (stage 2; tree row **Line of sight**, Results ▸ Schlieren, Alt + Shift + K, `schlieren.set` `line_of_sight`): on a 3-D result the image is now made through the whole volume, as an optical schlieren system or shadowgraph sees the flow: parallel light along the view, which turns orthographic while it shows. While the view moves, the graphics card draws a preview from a grid of the cells' values; once it rests, the exact image follows, each ray summed through every cell it crosses with the cell's value and gradient (found from the cells' faces, on all processor cores); exports always use the exact image. Bodies in the flow block the light and show as black shadows, while the walls the light enters and leaves by (windows) let it through. The exposure is fixed by the whole flow seen from that direction, so zooming keeps it. Alt + K on a 3-D result now starts along the line of sight; 2-D results stay on their plane. Saving it as your default works as for the other settings. Session format 1.29.
- A test file of a blast wave about a cube, `test-fixtures/vtkhdf/blast_fields.vtkhdf`, written by the fixture script.

### Kraxn and releases

- **Kraxn on Windows asks for administrator rights again** (Foehncraft
  #408): started by a double click, Kraxn could not start any helper
  program (os error 50), so it thought it had no rights even when run as
  administrator and then could not show the UAC prompt (KRX008). Kraxn now
  checks its rights from its own process token and shows the UAC prompt
  itself (ShellExecuteEx), with no PowerShell in between. When the prompt
  is refused or cannot open, the message says why and points to "Only for
  you", which installs into your own folder without administrator rights.
- **Kraxn files once, without the version in the name.** Each release now carries `kraxn-macos-universal.dmg`, `kraxn-windows-x86_64.exe`, `kraxn-linux-x86_64.tar.gz` and `kraxn-linux-aarch64.tar.gz` once, instead of a second, identical copy named `kraxn-<v>-…`. The download links (`releases/latest/download/…`) stay the same; `kraxn --version` tells which Kraxn it is. The Linux archive now unpacks to `kraxn-linux-<arch>/kraxn`.

### Docs

- **MurmelCraft guide.** `docs/guide.md` shows which tool fits which job and how to do each kind of work in the window, with `murmel` and through an assistant (MCP), with five combination matrices of what works with what (checked by running the tools), typical workflows, what does not work yet and a command card. `docs/recipes.md` adds four everyday scripts. The README and `docs/features.md` link the guide, and AGENTS.md now asks every feature pull request to keep it current.
- **READMEs use neutral hardware names.** CPU and GPU instead of vendor brand names; vendor names remain only in build flags, crate names, macOS signing steps and other places where an instruction needs them.

## 0.10.1 (2026-12-08) – Run monitor compares every run

**In one paragraph.** MurmelCraft 0.10.1 is a patch on 0.10.0. The Run
monitor listed every run opened after a transient `run.jsonl` but drew
only the first; now each run draws its residuals from its own table
(`residuals.csv` or `flow.log`), so steady and transient runs compare in
one plot. The file formats do not change.

### Highlights

- **Comparing runs works** whatever tables each run has.

### All changes

- **Run monitor compares runs whatever their tables:** a run opened after a transient `run.jsonl` (its residuals in the step history) now draws its residuals too, from its own `residuals.csv` or `flow.log`; before, only the first run was drawn although every run was listed. A trace's table is a preference: a run without that table uses its first table with the column.

## 0.10.0 (2026-12-08) – Run monitor, Fluent import, free orbit, redesigned model tree

**In one paragraph.** MurmelCraft 0.10.0 adds the Run monitor, which plots
and compares FoehnCraft runs without a mesh: residuals, histories, forces
and monitors from `run.jsonl`, the CSV tables or `flow.log`, up to six
runs side by side on two y axes, followed while they run (Shift + L, File ▸
Open run…). Fluent `.msh` meshes, ASCII and binary, open by File ▸ Import
(`mesh.open` 8). The mouse orbit now turns past the poles, with the
turntable as a switch. The model tree is redesigned for reading: Model,
Results and Inspect under tinted bands, a **+** per section, an icon per
row and a row height to choose. VTKHDF files written by h5py open,
including those with newer HDF5 chunk indexes. The README has a picture
grid and a gallery page. Session files stay at format 1.27.

### Highlights

- **Run monitor**: compare FoehnCraft runs with two y axes and log scales,
  live while they run, export PNG, SVG or CSV; one Open run… for any file
  of a run.
- **Fluent meshes by import**: `.msh` ASCII and binary, polyhedra too,
  face zones as patches and cell zones as zones.
- **Free orbit** past the poles by default, turntable one click away.
- **Redesigned model tree**: groups, **+** menus, row icons, row height.
- **h5py-written VTKHDF files** open.

### Known limits

- The Run monitor reads finished and running files; FoehnCraft's live
  port (stage 2) follows.
- Fluent: 2D meshes and Gmsh `.msh` files are refused; baffles and
  periodic zones open with a warning.
- The SpaceMouse works on macOS only; Windows and Linux follow.
- Windows SmartScreen still asks once (More info ▸ Run anyway).

### All changes

### Run monitor

- **Run monitor** (Shift+L, File, Open run…): plots FoehnCraft runs without a mesh. Reads the residual, history, force and monitor tables (CSV with the readable TOML header, old preamble too) and falls back to `flow.log`. Compare up to six runs with legends, stack up to four plots, put lines on a left or right y axis with log scale each, x by iteration/step or time, drag to zoom, follow running files every second, export PNG/SVG/CSV (`runs.*` tools, RUNS001-003). The plot layout can be saved as your default.
- **Run monitor reads run.jsonl**: FoehnCraft's run record gives the residuals, steps and energy balance of every iteration, followed while the run goes on; the CSV tables give the rest and `flow.log` is read only when neither is there. Each solve of a grid study is a run of its own.
- **One Open run…**: pick any file of a run (`run.jsonl`, `flow.log`, a CSV) and the whole run opens; dropping a run file or folder on the window opens it too. Open run and the Run monitor no longer need an open mesh (they were greyed out).
- **Run monitor:** a `-` in a row of a FoehnCraft `flow.log` table (the
  s/iter column of the first row) is a gap in the line; such a log showed
  no table at all before.
- **README:** a picture of the Run monitor comparing three FoehnCraft runs
  of the lid-driven cavity, made by `tools/readme-runs`.

### Meshes and files

- **Fluent meshes import** (File, Import, "Fluent mesh…", drop, `mesh.open` v8): `.msh` files, ASCII and binary, 3D, any cells including polyhedra, the same files FoehnCraft reads. Face zones become patches with roles from their type or name, cell zones become zones; tagged imported. A broken, 2D or Gmsh `.msh` is refused (MESH029); baffles and periodic zones open with a warning (MESH030).
- **VTKHDF files written by h5py open**: datasets with the chunk indexes of HDF5 1.10 to 2.0 (extensible array for `maxshape=None`, version 2 B-tree, paged fixed array, from `libver="latest"` too), attributes with a committed (shared) datatype and attributes too big for the heap now read. A missing or non-text `/VTKHDF` `Type` gives `MESH018` naming how the attribute is stored, instead of `MESH017` with an empty type. Checked on 25 h5py-written files in `test-fixtures/vtkhdf/h5py/` (every string form of `Type`; fixed-length strings, null- or space-padded, always read).

### Navigation

- **Mouse orbit past the poles (free orbit).** A mouse orbit drag no longer stops at the top and bottom: it turns about the world up axis and tilts about the screen's right axis with no limit, so the view goes over the top and all the way round; upside down the turn is reversed so the model keeps following the mouse, and the turn direction is fixed at the start of each drag so crossing a pole mid-drag does not flicker. Upright it moves exactly like the turntable. Orbit about the cursor and the undo steps are unchanged.
- **Turntable as a switch.** `orbit = free | turntable` in `navigation.toml` (default free), set by `settings.set_bindings`; a toolbar button beside the projection, a row in Settings and in the Shortcuts window, and three search commands switch it. `view.orbit` takes an optional `style` and `upside_down`. Help page "Views".

### Model tree

- **Model tree redesigned for readability**: three groups (Model, Results, Inspect) under faintly tinted bands, sections with an icon, a count and a **+** that holds their adds (the "Add …" rows are gone), a type icon on every row, the selection across the whole row, and a row height to choose in Settings (compact, normal, roomy; `settings.set_tree`). A new iso-surface in a range about zero reads 0 instead of rounding noise.

### Docs

- **README tidied** to match KoflCraft and FoehnCraft: a picture grid of the window at the top, a short feature list (the full one in [docs/features.md](docs/features.md)), a [gallery page](docs/gallery.md) with the slideshow and every README picture, the assistant setup for other hosts in [docs/agents.md](docs/agents.md), and a documentation table.

## 0.9.2 (2026-12-05) – signed Mac programs

**In one paragraph.** MurmelCraft 0.9.2 is a patch for the Mac downloads.
`MurmelCraft.app`, `Kraxn.app`, the programs in them and the `.dmg` files
are now signed with an Apple Developer ID and notarized by Apple, so macOS
opens them with a normal double click, without *Open Anyway* and without
the Terminal. KoflCraft and Foehncraft are signed the same way from their
next releases. The README and the Kraxn page give System Settings ▸ Privacy &
Security ▸ Open Anyway as the first way to start the older, unsigned
releases, and a note says how to start the window in a Linux virtual
machine that opens it empty. The programs and the file formats do not
change.

### Highlights

- **Signed and notarized Mac programs**, checked by Apple's notary service
  and by `spctl` in the release build.
- **Linux virtual machines**: `WGPU_BACKEND=vulkan murmelcraft` for a
  window that opens without content (Debian 13 in a Parallels VM).

### Known limits

- Releases up to 0.9.1 stay unsigned; macOS asks once before the first
  start of those (System Settings ▸ Privacy & Security ▸ Open Anyway).
- Windows SmartScreen still asks once (More info ▸ Run anyway).

### All changes

- Docs: for the first start on macOS the README now gives System Settings ▸ Privacy & Security ▸ Security ▸ **Open Anyway** (the way Apple describes it) as the first option and the `xattr` command in the Terminal as the second. The Kraxn screenshot in `docs/kraxn.md` shows Kraxn 0.2.0.
- Release files: the Mac builds (`MurmelCraft.app`, `Kraxn.app`, the programs in them and the `.dmg` files) are now signed with an Apple Developer ID and notarized by Apple, so they open with a normal double click, without **Open Anyway** and without the Terminal. The steps and the repository secrets are in `docs/release.md`, "Signing the Mac programs".
- Docs: in a Linux virtual machine the window can open without content; `WGPU_BACKEND=vulkan murmelcraft` fixes it (Debian 13 in Parallels). Noted in `docs/install.md` and the README.

## 0.9.1 (2026-12-04) – search and typed commands, Kraxn 0.2.0

**In one paragraph.** MurmelCraft 0.9.1 adds a search to the window: S (or
Ctrl + K, or the *Search or ask* box at the top) finds every command, the
items of the model tree, the saved views, the sections of Settings and the
help pages, forgives typos and puts what you chose lately first, and a
short verb with its values (`slice z 0.3`, `view top`, `hide outlet`) runs
at once. The release also carries Kraxn 0.2.0, the installer with the
Linux system install from the window (`/opt/foehncraft`, permissions you
choose, clear messages when the administrator step fails), so the direct
download links now give it. The install guides match the download file
names. The file formats do not change.

### Highlights

- **Search on S**, with typed commands and a history of the lines you typed.
- **Kraxn 0.2.0** on the release (the files `kraxn-0.2.0-…`).

### Known limits

- The programs are not signed: macOS asks once before the first start
  (System Settings ▸ Privacy & Security ▸ Open Anyway), Windows
  SmartScreen under More info ▸ Run anyway.

### All changes

- **Search on S** (also Ctrl + K, and the *Search or ask* box at the top): finds every command, the patches, zones and other items of the model tree, the saved views, the sections of Settings and the help pages, with typos forgiven (`slcie` finds *Slice*) and what you chose lately first. A patch or zone found offers select, fit, hide and show only; a command that does not apply now shows grey; F1 opens a row's help.
- **Typed commands**: a short verb with its values runs at once, `slice z 0.3`, `threshold 70`, `view top`, `hide outlet`, `open ~/case/foehncraft.vtkhdf`, or any tool by its id with `name=value` (`slice.set axis=y count=3`); Tab opens a form of the tool's fields, filled with the values used last time.
- Arrow up brings back the lines typed before; the last 200 lines and choices are kept in `search-history.toml` (tools `search.history`, `search.clear_history`).
- **Kraxn 0.2.0** (the installer's own version, files `kraxn-0.2.0-…`): the Linux system install from the window, `/opt/foehncraft`, chosen permissions and clear pkexec messages, and the direct download links.
- Install docs: the Linux start command for Kraxn matches the version-free download file, the Linux ARM wording is no longer "from the next release", and `docs/install.md` points to the Kraxn quick install.

## 0.9.0 (2026-12-01) – geometry beside the results, surface and datum values, Kraxn on Linux

**In one paragraph.** MurmelCraft 0.9.0 separates the geometry from the
results. The case's mesh, its zones, patches and cut planes sit in a
Geometry group of the model tree with an eye and a look of their own
(faces, see-through, outline), the first result makes the geometry
see-through, and results are blended without sorting. More geometries
(an STL, a surface, another mesh) can be drawn beside the case, clip
planes choose what they cut, and box, sphere and cylinder cutouts open
the geometry. The field can be shown on the boundary patches (surface
values) and on a box, sphere, cylinder or added geometry (datum
surfaces). The range of every colour bar can be set by hand, and the
SpaceMouse reconnects by itself on macOS. Kraxn, the installer, runs the
Linux system install from the window (umask-proof, into
`/opt/foehncraft`, with permissions you choose) and has direct download
links. Session files are format 1.27.

### Highlights

- **Geometry and results apart**: a Geometry group and a Results group,
  the geometry see-through once the first result appears (Alt + T), more
  geometries beside the case, cutouts and clip targets.
- **Surface values and datum surfaces**: the field on chosen boundary
  patches, and on a box, sphere, cylinder or geometry.
- **Colour bars with every range mode in view**, Min and Max always typed.
- **Kraxn on Linux**: the system install from the window, permissions of
  your choice (every user, one group, own modes), direct links to the
  latest download.

### Known limits

- The SpaceMouse works on macOS only; Windows and Linux follow.
- The Kraxn download links work from this release on; older releases
  have only the file names with a version.
- The programs are not signed: macOS asks once before the first start
  (System Settings ▸ Privacy & Security ▸ Open Anyway), Windows
  SmartScreen under More info ▸ Run anyway.

### All changes

### Geometry and results

- **Geometry apart from the results.** The model tree has a Geometry group (the case's mesh with its zones, cell types, patches and clip planes) and a Results group (slices, iso-surfaces, arrows, streamlines, parcels, devices). The geometry has an eye of its own: G, the eye beside the mesh's name, or Geometry, Show or hide the geometry hides its faces and edges while the slices and iso-surfaces stay (hiding a zone or a cell type still leaves its cells out of the results). Its look, faces or the faint outline, sits beside its name and in the new Geometry menu, which also holds the clip planes now.
- **The outline comes once.** The first results shown still turn the geometry into its faint outline, but only once: afterwards it keeps the look you give it, also when the results go away. Geometry, Look when results first show (`display.mesh_look`, a view default) sets that look. The "Show the mesh faces" tick under the slices is gone.
- **Tools** `geometry.set` (`geometry`, `shown`, `look`) and `geometry.list`; `display.visibility` on `mesh` (also `geometry:case`) now hides the geometry only. Code GEOM001. Session format 1.22 keeps the geometry's eye and look; a 1.21 file's hidden `mesh` hides the geometry, not its slices.
- **See-through geometry.** The first slice, iso-surface or other result now turns the geometry see-through once: its faces at 25 % with its feature edges, so what is inside shows. Its look (see-through, faces, faint outline) is beside its name, in Geometry, Look, and on Alt + T; right-click the look for the opacity slider and to keep it as your default (`view.geometry_opacity`).
- **Results see-through.** Every slice, iso-surface, the arrows, each streamline set (tubes and arrowheads), the parcels and the devices take an opacity of their own: right-click the result in the tree, Opacity.
- **Order-independent transparency.** See-through faces are blended without sorting by weighted blended order-independent transparency (McGuire and Bavoil, JCGT 2013) in the renderer, so any number may overlap; changing an opacity builds nothing again.
- **Tools** `display.opacity` (`item`, `opacity` 0.05 to 1), `geometry.set` `look: see_through` and `opacity`, `display.mesh_look` `see_through`. Session format 1.23 keeps the look, the geometry's opacity and the results' opacities.
- **More geometries.** Draw an STL, a surface file or another mesh beside the case, for display only (the plan's card 1): Shift + G, Geometry, Add geometry…, or the tree's Add geometry…. Each is drawn by its boundary faces, lit in its own colour (the new field colour `geometry`, or one you give it), with its feature edges while it is see-through or an outline; it has its own eye, look (faces, see-through, outline) and opacity, a row under the case's name, and is cut by the clip planes. A click selects it and measurements land on it; up to 8.
- **Tools** `geometry.add` (`path`, `look`, `opacity`) and `geometry.remove` (`geometry`, `all`); `geometry.set` and `display.opacity` take `geometry:<n>`; `geometry.list` lists them; `inspect.at` names the geometry hit. Codes GEOM002 to GEOM004. Session format 1.25 keeps them by their files.
- Removing a slice, iso-surface, streamline set or surface values now moves the colours set on the ones after it with them, as the selection and opacity already did.
- **Clip plane targets.** Each clip plane cuts everything, only the geometries, only the results, or the items you tick (the plan's card 5): right-click a plane in the tree, Cuts, or click the tag beside it; `clip.set` takes `targets` (`all`, `geometry`, `results` or a list of ids). Results are built in groups, one per set of planes that cut them, so a plane through the duct can open the geometry while the slice stays whole.
- **Cutouts.** A box, sphere or cylinder that takes the geometry away so you look into the domain onto the results (card 6): Alt + O, Geometry, Cutout, or the tree's Add cutout. It can cut the results too, or be inverted to keep only its inside; up to 8. The cut is open and made on the GPU, so moving one builds nothing again, and clicks pass through what it took away.
- **Tools** `cutout.set` (`shape`, `centre`, `size`, `radius`, `length`, `axis`, `invert`, `targets`, `enabled`), `cutout.clear` and `cutout.list`; codes CUT001 to CUT004. Session format 1.26 keeps the cutouts and the planes' targets. Help page "Cutouts".

### Surface and datum values

- **Surface values.** A result of its own: the field shown on the domain's surface, on every boundary patch or the ones you tick (right-click its row). It draws whatever the geometry's look (see-through, outline, hidden), a hair outside its faces, with the file's own wall values (wall temperature, y+, wall shear, heat flux) where FoehnCraft wrote them and the wall cell's value elsewhere, in the field's style and on its colour bar. Alt + U, Results, Surface values, or the tree's Add surface values; up to 8, each with its own opacity. Works on overviews from the boundary they hold.
- **Tools** `surface.set` (`surface`, `new`, `patches`, `enabled`, `field`, `component`) and `surface.clear`; tree id `surface:<n>`; codes SURF001 and SURF002. Session format 1.24 keeps them.
- **Datum surfaces.** The field shown on a box, a sphere or a cylinder, the way a slice draws it on a plane, or on a geometry added beside the case (the plan's card 7, the "datum cut"): Alt + D, Results, Datum surface, or the tree's Add datum surface. A shape is cut through the cells' tetrahedra where its signed distance is zero, then split finely and put on the shape so it stays round in coarse cells; on a geometry each point takes the field of the case's cell holding it. Each has its eye, opacity and colour; flat clip planes cut it; up to 8.
- **Tools** `datum.set` (`shape`, `centre`, `size`, `radius`, `length`, `axis`, `geometry`, `enabled`), `datum.clear` and `datum.list`; codes DATUM001 to DATUM004. Session format 1.27 keeps them. Help page "Datum surfaces". New field colour `datum`.

### Fixed

- Opening another mesh now also clears the cutouts.

### Colour bars

- **Colour range you can set by hand.** The settings menus of the colour bars (field, arrows, streamlines, parcels) list every range mode at once (whole field, shown cells, symmetric about zero, fixed, all time steps) and always show Min and Max of the range drawn; typing or dragging either fixes the range there. Before, the Range and Colour map pulldowns closed their menu when clicked, so only the current entry was ever seen. The colour map and field choices in these menus now open as submenus.

### SpaceMouse

- SpaceMouse (macOS): the window connects to the 3Dconnexion driver once
  it first has the focus, asks the driver for its device after
  connecting, and connects again by itself (up to three times, further
  apart each time, and whenever the window gets the focus back) while the
  puck has not answered. New tool `spacemouse.reconnect` and command
  Settings ▸ Reconnect SpaceMouse (Option+M, configurable), and a
  Reconnect button in the SpaceMouse settings; `spacemouse.status` gives
  `link` (attempts, source, heard, problem).

### Kraxn

- Kraxn, Linux system install: the default folder is the suite folder
  `/opt/foehncraft/<Title>/<version>` (earlier installs below
  `/opt/<Title>` are still found); the root step runs with umask 022 so a
  user umask such as 0007 no longer breaks the result file or the folders;
  a missing polkit agent or a refused request is explained, with
  `sudo kraxn text` as the way out. Who may read the install is set by
  Kraxn, not by the umask: every user (755/644, default), one group
  (750/640) or modes of your own, in the window, in text mode and in the
  plan (`permissions`, `group`, `dir_mode`, `file_mode`); macOS and Linux.
- Kraxn download: the README ("Quick install with Kraxn") and `docs/kraxn.md` start with one line of direct links to the latest release for macOS, Windows, Linux x86-64 and Linux ARM. Every release carries each Kraxn file a second time without the version in its name (`kraxn-macos-universal.dmg`, `kraxn-windows-x86_64.exe`, `kraxn-linux-x86_64.tar.gz`, `kraxn-linux-aarch64.tar.gz`), so the links never go stale; the links work from the next release on.

## 0.8.0 (2026-11-30) – patch picking, SpaceMouse, patch colours

**In one paragraph.** MurmelCraft 0.8.0 names the boundary patches of an
STL before KoflCraft meshes it, and is the first release that a
3Dconnexion SpaceMouse drives. An STL opens through File ▸ Import; in
Boundaries ▸ Define patches (Shift + B) a click shows what it takes and
names it, with five pick tools (Flat, Smooth, Normal, Box, Brush), a
patch panel and an own undo, and the result is saved as MurmelCraft's
surface file or as an STL with one named solid per patch and KoflCraft's
patch map. Every mesh now starts coloured by patch: a click on a swatch
switches a patch's colour off, and each patch keeps its colour by name,
from the STL to the volume mesh KoflCraft makes of it. On macOS a
SpaceMouse moves the model the way you push the cap, turning about the
point under the cursor. Non-orthogonality now counts interior faces
only, as OpenFOAM's checkMesh does. Session files are format 1.21 and
`mesh.open` is version 7.

### Highlights

- **Patch picking on an STL** (Shift + B): Smooth takes a whole pipe
  wall with one click and stops at its rims; Box and Brush pick by
  dragging; Save writes the surface file, Export STL the named solids
  and the KoflCraft patch map.
- **SpaceMouse on macOS** through the installed 3Dconnexion driver:
  object or camera mode, one undo step per gesture, speed per axis,
  commands on the side buttons.
- **Patch colours on every mesh**, switched off and on per patch, kept by
  name across restarts and in the surface file.

### Known limits

- The SpaceMouse works on macOS only; Windows and Linux follow.
- The programs are not signed: macOS asks once before the first start
  (System Settings ▸ Privacy & Security ▸ Open Anyway), Windows
  SmartScreen under More info ▸ Run anyway.

### All changes

### Surfaces and boundary patches

- **STL surfaces open** (File, Import, "STL surface…", or `mesh.open`
  with an `.stl`): ASCII and binary, corners at the same point welded,
  every named solid a patch (names made FoehnCraft boundary names, the
  solid's name kept as its source name, roles guessed from the names as
  KoflCraft does), the facets in the file's order. A surface that is not
  closed, not manifold, wound both ways, of no positive volume, in
  several pieces or with degenerate facets opens anyway, with the
  warnings MESH022 to MESH027 in `mesh.open` and the status bar
  (MESH021 for a broken file). `mesh.open` is version 7: format and
  origin `stl`, imported. (#151)
- **The surface file**: MurmelCraft's own `.vtkhdf` PolyData holding the
  points, the facets, the patch of each facet and the patch names,
  roles, source names and the source STL's SHA-256
  ([docs/surface-file.md](docs/surface-file.md)); it opens through File,
  Open as the same surface, and ParaView reads it too. Saving it from
  the window and from `patch.save` comes with the patch editor. (#151)
- The HDF5 reader now reads datasets of variable-length strings (VTK
  writes field-data strings that way); the HDF5 writer can write them. (#151)
- **Boundary patches of a surface model, engine and tools** (plan phase P2): `murmel_engine::patches` and twelve `patch.*` tools name the inlets, outlets, symmetry planes and walls of an STL. `patch.select_plane` takes the flat face around a facet (a seed facet, the facet nearest a point, or the one under a screen point), compared with the seed's normal and plane as KoflCraft's `detect_ports`, so a fine cylinder wall stays out of its cap. `patch.rename`, `patch.set_role`, `patch.merge`, `patch.clear`, `patch.rest` (all the rest becomes walls) edit the table; `patch.undo` steps back the patch editor's own history; `patch.list` and `patch.preview` only read. `patch.load` reads a KoflCraft patch map or a surface file of the same STL, `patch.save` writes the `.vtkhdf` surface file, and `patch.export_stl` writes an STL with one named solid per patch and the KoflCraft patch map 1.0 of it. Codes PATCH001 to PATCH008, help page Boundary patches, [docs/patches.md](docs/patches.md). (#150)
- **Name boundary patches in the window** (plan phase P3): a Boundaries menu with Define patches (Shift + B; B still cycles the field colouring). Over the surface the facet under the pointer is outlined with its patch (new tool `patch.at`); when the pointer rests, the flat face a click takes shows faintly (`patch.preview`). A click opens the name popup: the next free name selected, the role from the name or the list, the facets and area found; Enter makes the patch (`patch.select_plane`), Esc drops the pick. The patch panel (its own F6 region) lists the patches with colour, role and facets, renames, sets roles, merges the selected patches, clears, and holds All the rest becomes walls, Undo, Clear all, Load, Save and Export STL. The model tree's patch menu has Clear, the PATCHES heading Clear all. Ctrl + Z steps back the last patch edit while the pick mode or the panel is open. [docs/patches.md](docs/patches.md). (#154)
- **Pick tools for curved and painted patches** (the maintainer's cards of 2026-11-29): the patch panel's buttons Flat, Smooth, Normal, Box and Brush (also Boundaries ▸ Pick tool) set what the pointer does; while picking, a right-click in the view offers them too, with Stop picking. Smooth (`patch.grow`) grows from the clicked facet across every edge flatter than the edge angle (default 30°), so one click takes a whole pipe wall and stops at its rims, and it leaves patches with a role alone. Normal (`patch.select_normal`) takes the connected facets facing the same way within a spread (default 10°); Box (`patch.select_box`) takes the visible facets in a dragged rectangle or a box of the model; Brush (`patch.brush`) paints them along a stroke. The edge angle, spread and brush radius are sliders, kept as defaults with a right-click (`[defaults.patches]`). `patch.preview` previews any of them. (#154)
- **Patch colours on every mesh** (the maintainer's cards of 2026-11-30): the window starts coloured by patch (right-click Colour by to start in another colouring, kept as the default `view.color_by`), so a volume mesh shows each patch in its own colour as a surface model does. A click on a patch's swatch in the model tree or the patch panel switches its colour off (a hollow swatch; the patch is drawn in the plain mesh colour and leaves the legend), handy for large walls, and on again; a double-click opens the colour picker. Display ▸ Patch colours and the PATCHES heading's menu have Colour off for all walls and All patch colours on. New tool `display.color_switch` (`items`, `role` or `all`; `on`, or left out to flip). (#155)
- **Patch colours keep by name**: when a mesh opens, each patch takes the colour its surface file gives it, else the one remembered for its name, else the next palette colour no other patch took. The patches of every surface model opened or edited, and every colour set on a patch, are remembered in `patch-colors.toml` in the settings folder, so the patches named on an STL keep their colours on the volume mesh KoflCraft makes of it. The surface file carries the colours (`FieldData/patch_colors`); `settings.patch_colors` lists and forgets the names. Session files keep the colours and the switched-off patches (format 1.21). (#155)

### Navigation

- **SpaceMouse probe** (native SpaceMouse support, step 1): the new crate `murmel-input` reads a 3Dconnexion SpaceMouse, through the installed 3Dconnexion driver on macOS (its client library, loaded at run time; nothing of 3Dconnexion ships) or directly as a HID device where no driver holds it. `murmel spacemouse list` shows what the system offers, `murmel spacemouse probe` and the window `murmelcraft --spacemouse-probe` ask for six moves of the cap and the side buttons and report which raw axis each drives, so the default axis map is checked on real hardware. Unsafe code is allowed in `crates/murmel-input/src/mac_driver.rs` only (maintainer's card), and a test keeps it there. (#152)
- **SpaceMouse navigation** (step 2): a 3Dconnexion SpaceMouse moves the model the way you push the cap (object mode; camera mode moves the eye), each gesture one undo step. New tools `view.move6` (one step of the puck), `spacemouse.status` and `settings.set_spacemouse` (`[spacemouse]` in settings.toml: speeds, dead zone, dominant axis, each axis on and reversed). The side buttons are keys of the command table, `SpaceMouse1` (Home view) and `SpaceMouse2` (Fit view), recorded in the Shortcuts window by pressing them. Settings, SpaceMouse settings… shows the device, the live axes and the buttons; a status bar badge shows while one is connected. Help page SpaceMouse, [docs/spacemouse.md](docs/spacemouse.md). (#152)
- **SpaceMouse speed per axis and button pickers**: each of the six axes has its own speed (`settings.set_spacemouse` `axes.<axis>.speed`, 0.1 to 10), so tilting can be slower than twisting, and the SpaceMouse window has a command picker for each button. (#152)
- **SpaceMouse turns about the cursor**: as with a mouse orbit, the SpaceMouse turns about the point of the model under the cursor (picked as the gesture starts and kept to its end; the centre of what is shown over empty space), and a pull or push zooms towards the cursor while Zoom to cursor is on. **Turn about** in the SpaceMouse window (`pivot = "cursor" | "centre"` in `[spacemouse]`, `settings.set_spacemouse` `pivot`) switches back to the centre; `view.move6` takes `cursor_ndc`. (#153)

### Quality

- **Non-orthogonality counts interior faces only**, as in OpenFOAM's checkMesh. Boundary faces no longer reach a cell's value, the colour, the threshold, `inspect.quality`, probes or the Properties panel: a thin wall layer whose wall side is split into small triangles (KoflCraft's polyhedral meshes) showed almost 90° on every wall cell although its cells are good (T-junction: 99,171 of 100,080 wall triangles above 70°, none once a cell's triangles are taken together). (#156)

### Documents

- **README**: patch picking and the SpaceMouse with a picture each,
  patch colours, the default colouring by patch. (#157)

## 0.7.2 (2026-11-28) – Kraxn, the installer

**In one paragraph.** MurmelCraft 0.7.2 is a patch on 0.7.1 of the same
day. Its release carries Kraxn, the installer of MurmelCraft, KoflCraft
and FoehnCraft: one file per system that needs nothing else on the
computer, with a window and a text mode. Kraxn installs the programs for
you or for every user with versions side by side, the PATH, a menu entry
and file types, FoehnCraft's Python with Gmsh, ffmpeg, the examples and
the AI assistants' MCP servers, builds a release from its source when
there is no file for the computer, and sets up the build environment on
its own if you want. The README's Install section starts with "Quick
install with Kraxn". Releases now also carry MurmelCraft for 64-bit ARM
Linux. The viewer, its tools and its file formats are those of 0.7.1.

### Highlights

- **Quick install with Kraxn**: download `Kraxn.app` (macOS), one `.exe`
  (Windows) or one `kraxn` (Linux x86-64 and ARM), start it, choose.
- **Nothing preinstalled**: no Rust, no Python, no package manager; on a
  bare Mac Kraxn starts Apple's Command Line Tools installer itself and
  fetches CMake from Kitware when a build needs it.
- **Linux ARM** downloads (`murmelcraft-0.7.2-linux-aarch64.tar.gz`).

### Known limits

- Kraxn and the programs are not signed: macOS asks once before the first
  start (System Settings ▸ Privacy & Security ▸ Open Anyway), Windows
  SmartScreen under More info ▸ Run anyway.
- On macOS a double-clicked `.murmel` file does not open in MurmelCraft
  yet (MurmelCraft does not read Apple Events).

### All changes

### Kraxn, the installer

- **Kraxn, the installer (core and text mode).** `kraxn` installs
  MurmelCraft, KoflCraft and FoehnCraft for you or for every user, from the
  GitHub releases or a folder of downloads, checks every file against
  `SHA256SUMS.txt`, keeps several versions side by side with a default,
  puts the programs on the PATH and removes them again. The text mode asks
  in a terminal, `kraxn apply plan.toml` repeats an install, and only the
  steps that write into system folders ask for administrator rights
  ([docs/kraxn.md](docs/kraxn.md)). (#137)
- **Kraxn window.** `kraxn` now opens a window that walks through the
  install one page at a time (for whom, where from, which programs and
  versions, PATH, every step with the administrator steps marked), shows
  each step's result and the checks, saves the answers as a plan file, and
  manages installed versions (default, remove). Dark and light theme from
  MurmelCraft's design tokens, every control named for screen readers
  ([docs/kraxn.md](docs/kraxn.md)). (#138)
- **Kraxn builds from the source.** When a release has no file for your
  computer, or for FoehnCraft's MPI and GPU backends, Kraxn builds the
  release from its source: it checks Rust, the compilers, CMake and MPI,
  installs the missing ones (rustup, apt or dnf, Homebrew, winget) as
  steps you see first, downloads the tag's source, runs cargo with its
  output shown and installs the programs like a release's
  ([docs/kraxn.md](docs/kraxn.md), "Build from the source"). (#139)
- **Kraxn adds MurmelCraft to the menu.** An install of MurmelCraft gets a
  menu entry (Linux desktop file, `MurmelCraft.app` in Applications, a
  Start menu shortcut) and, on Linux and Windows, opens `.murmel` files
  by default and offers itself for `.vtu` and `.vtkhdf` under "Open
  with"; removing MurmelCraft takes them away
  ([docs/kraxn.md](docs/kraxn.md)). (#140)
- **Kraxn's window, redesigned.** A side bar with Kraxn's logo and the
  install's steps, a first page with MurmelCraft, KoflCraft and FoehnCraft
  side by side (their logos and what each does), choices as cards, the
  programs with their logos, the main button in the accent, and Kraxn's
  logo as the window's icon ([docs/kraxn.md](docs/kraxn.md)). (#141)
- **Kraxn: Python, ffmpeg and examples.** FoehnCraft gets its own Python
  venv with Gmsh, NumPy, Matplotlib and h5py (or the distribution's
  packages, or none), with Python and the libraries Gmsh loads installed
  first when missing, and a Gmsh start check at the end. MurmelCraft gets
  ffmpeg for MP4 movies when it is missing. KoflCraft and FoehnCraft get
  their examples from the release's source. Offline, a `wheels` folder
  and the release's "Source code" archive take the internet's place
  ([docs/kraxn.md](docs/kraxn.md)). (#142)
- **Kraxn sets up the AI assistants.** It finds Claude Code, Claude
  Desktop, ChatGPT's Codex and Gemini CLI, registers each installed
  program's MCP server under its README name (`murmelcraft-live`,
  `koflcraft`, `foehn`) with the ones you choose, copies every settings
  file first, starts each server once at the end, and takes the servers
  out again when a program is removed ([docs/kraxn.md](docs/kraxn.md)). (#143)
- **Kraxn and Linux ARM in the release downloads.** Every release now
  carries Kraxn (`Kraxn.app` in a `.dmg`, a `.exe`, and a `.tar.gz` for
  each Linux) and MurmelCraft for 64-bit ARM Linux
  (`murmelcraft-<v>-linux-aarch64.tar.gz`) ([docs/release.md](docs/release.md)). (#144)
- **Kraxn's logo.** The logo is an engraved K on the family's green square, in the same engraved ink-and-cream style as the marmot, the deer and the falcon. Three tiles in the programs' colours step down its leg. It appears in the window, on the window's icon and on the Mac app. (#146)
- **Kraxn on a computer with nothing installed.** On a Mac, Kraxn now starts Apple's installer of the Command Line Tools itself and waits for it, instead of asking you to run `xcode-select --install`. When no package manager can install CMake (a Mac without Homebrew, Windows without winget, a Linux without apt or dnf), Kraxn fetches Kitware's CMake 3.31.6, checked against its SHA-256, into its own tools folder. On Windows a double click opens only Kraxn's window (no console window beside it, none for the package managers or cargo), and when the window cannot open in a terminal Kraxn asks its questions there. (#147)
- **Quick install.** The README's Install section starts with "Quick install with Kraxn": download, start (with the macOS and Windows first-start steps for unsigned programs), install. (#147)
- **Kraxn sets up the build environment.** A new choice "Set up the build environment" (the window's programs page, the last number in the text mode, `build_env = true` in a plan) installs, for you, what building MurmelCraft, KoflCraft and FoehnCraft from their source needs: Rust, a C and C++ compiler and CMake (on a Mac Apple's Command Line Tools), with or without installing a program; `build_env_mpi = true` adds Open MPI and libclang. rustup puts Rust on your PATH, and a CMake Kraxn fetched is linked into `~/.local/bin` (on Windows its folder goes on your Path). (#148)
### Install and documents

- **Shared Linux install: ARM archives and a safer PATH switch.** `tools/install-shared.sh` now downloads the archive for the machine it runs on: `linux-x86_64`, or `linux-aarch64` on 64-bit ARM. The `env.sh` it writes takes the other versions off PATH with a loop over PATH's parts, as Kraxn's does. Before, it used a glob, which zsh stopped at when a version had no venv. It also read a PATH folder with `*`, `?` or `[` in its name as a pattern. (#145)

## 0.7.1 (2026-11-28) – connect an AI assistant

**In one paragraph.** MurmelCraft 0.7.1 is a patch on 0.7.0 of the same
day. Its README now shows how to connect an AI assistant to `murmel mcp`.
The programs, the tools and the file formats are those of 0.7.0, so there
is nothing to do when upgrading.

### All changes

### Documents

- **Connect an AI assistant in the README.** How to connect Claude Code,
  Claude Desktop, ChatGPT (through Codex), Gemini CLI and other MCP hosts
  to `murmel mcp` (live window or headless), where `murmel` is in each
  release, two example prompts on the test fixtures, and troubleshooting. (#135)

## 0.7.0 (2026-11-28) – injector devices, exploded block meshes, release downloads

**In one paragraph.** MurmelCraft 0.7.0 follows Foehncraft 1.3.0 and
KoflCraft 0.3.0, released with them at the same minute. It draws
Foehncraft's new injector devices (the placed tip, a line along each hole
and each injector's cone) under the spray parcels of every step, derives
Foehncraft's statistics, helicity, swirling strength, turbulence
intensities, mean-flow quantities and wall heat fields, and pulls the
blocks of KoflCraft's block meshes apart in an exploded view coloured by
block. Each release now carries ready-to-run programs for macOS (an app in
a `.dmg`), Linux and Windows, with an install guide per system and a shared
install for Linux. The version is a minor step by the maintainer's choice;
the UI spec's V1.0 milestone is still in progress.

### Highlights

- **Injector devices with the spray.** Foehncraft's `spray/devices.vtu`
  from `series.json` (`static.devices`) at every step; tools `devices.open`,
  `devices.set`, `devices.clear`.
- **More of Foehncraft's quantities.** The statistics group, helicity,
  swirling strength, both turbulence intensities, a mean switch for the
  mean flow, the solid fraction, and the wall heat flux, heat transfer
  coefficient and Nusselt number in the `foehn post derive` runner.
- **Block meshes apart.** `display.explode` and colour by `category`
  (KoflCraft's `BlockId`).
- **Release downloads** for macOS, Linux (glibc 2.28 or newer) and
  Windows, and a release published at a set second (`publish_at`).

### Upgrading from 0.6

- Session files of 0.6.0 (format 1.17) load unchanged; this release writes
  format 1.20 (category and exploded view 1.18, the new derived quantities
  1.19, injector devices 1.20); open such a file with 0.7.0, since 0.6.0
  does not know the new parts.
- Mesh and result files are read as before.

### Known limits

- Not yet in the window: the rest of the V1.0 milestone of the UI spec and
  everything of V2.
- The Mac programs are signed ad hoc only: macOS asks once before the first
  start (README, "Download a release").
- Movies through MP4 need the system `ffmpeg`; render tests run on Mesa
  lavapipe in CI, the picture export needs a GPU or lavapipe.

### All changes

### Results and sprays

- **Injector devices.** FoehnCraft's `spray/devices.vtu` (its injector and
  nozzle devices, D343 to D345) draws with the mesh and under the parcels:
  the placed tip shaded like the mesh (a 35° crease angle keeps its rims
  sharp), a line along each hole and the outline of each injector's cone.
  `series.open` takes the devices that `series.json` lists under
  `static.devices` (or the folder's `spray/devices.vtu`) and keeps them at
  every step of the player. Tools `devices.open`, `devices.set` (tip,
  hole axes, cones), `devices.clear`; a model-tree row, palette and menu
  entries, help page; sessions keep them (format 1.20).
- **Statistics, helicity, swirling strength, intensities and the mean
  flow** (#126). Derived fields of Foehncraft's `statistics.vtkhdf`
  (resolved and total kinetic energy, the resolved Reynolds stresses, the
  anisotropy invariants η and ξ of Pope § 11.3.2, the turbulent heat
  flux), helicity and normalized helicity, the swirling strength λ_ci, the
  turbulence intensity against U_ref and the local one against |u|, a
  *Mean* switch in Derived fields (a savable default) that derives a
  quantity of the mean flow as `mean_<field>`, and Foehncraft's solid
  fraction under Wall; sessions keep them (format 1.19).
- **Wall heat fields in the `foehn post derive` runner** (#127):
  `wall_heat_flux`, `wall_temperature`, `heat_transfer_coefficient` and
  `nusselt_number` of Foehncraft 1.3 under Wall, drawn on the walls.

### Meshes

- **Exploded view and colour by category.** `display.explode` draws the
  blocks of a block mesh (the whole-number cell field `BlockId` that
  KoflCraft writes) or the cell zones apart, each as a closed piece, in
  2-D and 3-D; `display.color_by` `category` gives every block its own
  colour with a legend. Toolbar toggle with the factor, palette entries,
  help page; sessions keep both (format 1.18).

### Large meshes

- **Three blocks read at once while a slice is cut.** Exact slices and iso-surfaces on an overview read three blocks at once while
  one is being cut, and still cut them in the order of the blocks, so the
  faces are the same as before. A file on a network share is read with
  several requests on the way instead of one, which keeps the link busy: over
  a stand-in for a gigabit NAS a slice through a 10 M cell file takes 48 s
  instead of 56 s, and the link is full. It holds up to two blocks more than
  before (about 0.4 GB at 10 M).

### Releases and install

- **Release downloads**: the new workflow Executables builds MurmelCraft
  for macOS (one universal build for Apple silicon and Intel:
  `MurmelCraft.app` in a `.dmg`, and the programs in a `.tar.gz`), Linux
  x86-64 and Windows x86-64, and attaches them with `SHA256SUMS.txt` to the
  release; the Release workflow starts it after each release, and it can be
  run by hand for an existing one (docs/release.md). The README's
  "Download a release" says which file to take and how to open the
  unsigned Mac app the first time.
- The Windows release build of `murmelcraft` is a window program: started
  from the Explorer it opens no console window beside it.
- **Shared install on Linux**: `tools/install-shared.sh` installs a release (or, with `--build`, a source build, optionally with a system-wide Rust under `/opt/MurmelCraft/rust` and `--native`) once for all users under `/opt/MurmelCraft/<version>/`, with `env.sh`/`env.csh`, a module file for Environment Modules and Lmod, and the `current` default. Several versions stay side by side: users switch with `murmelcraft-use <version>` or `module load`, the administrator moves the default with `--activate`. The install guide has the new section "Shared install on Linux".
- **Linux release programs on older systems**: the Linux release build runs in the manylinux_2_28 container and checks the glibc floor, so the programs run on glibc 2.28 or newer (RHEL, Rocky and Alma 8 and 9, Debian 11 to 13, Ubuntu 20.04 and newer).
- **A release published at a set time** (#131). The Release workflow takes
  `publish_at` (UTC, up to 8.5 hours ahead): the release is a draft with
  its programs attached until that second, then the tag is pushed and the
  release published (docs/release.md). 0.7.0 was published this way at
  10:00 Vienna, with Foehncraft 1.3.0 and KoflCraft 0.3.0.
- **Install section in the README.** How to build MurmelCraft from source
  (prerequisites on macOS and Linux, clone, build, the three programs in
  `target/release/`, `cargo install`, update), with a placeholder for
  release downloads. The minimum Rust in the badge is corrected from 1.85
  to 1.98 (`AtomicU32::from_mut_slice` is stable since 1.98).
- **Install guide for macOS, Linux and Windows.** `docs/install.md` lists
  the tools with the install commands per system (Xcode tools; apt and dnf;
  winget and Chocolatey), the GPU driver each system needs (Metal, Vulkan
  with `mesa-vulkan-drivers`, DirectX 12), ffmpeg per system and how to
  check the Vulkan driver. MurmelCraft needs no CMake, HDF5 or Gmsh. The
  README's install section gives the short version per system, now also
  for Windows.

### Documents

- **Example chats.** [docs/chats.md](docs/chats.md): four recorded chats
  of an assistant driving MurmelCraft through `murmel mcp` (check a
  KoflCraft mesh, see the flow of a FoehnCraft result, read the pressure
  drop, explode a block mesh), each with the prompt, every call and what
  came back, the answer and its picture; a short chat section in the
  README. `tools/agent/mcp_host.py` replays them from
  `tools/agent/chats/`.

## 0.6.0 (2026-11-26) – first release: the viewer of KoflCraft and FoehnCraft

**In one paragraph.** MurmelCraft 0.6.0 is the first tagged release of the
shared viewer of KoflCraft (meshes) and FoehnCraft (results). The version
follows the milestones of the UI spec: V0.1 to V0.6 are done, and parts of
V1.0 (OpenFOAM meshes, the MCP server, sessions, export, the menu bar) are
already in. Every action of the window is a registered tool that the
command line and the MCP server share, so an agent can do what a user can.

### Highlights

- **Look at a mesh.** KoflCraft's `foehncraft.vtu` and `foehncraft.vtkhdf`
  with their `mesh-evidence.json` (validity badge, BLAKE3 or SHA-256 file
  checks), OpenFOAM `polyMesh` cases and VTK files through File ▸ Import;
  model tree with zones, cell types and patches; picking of cells and faces
  with their properties; colour by patch, role, cell type, zone or cell
  quality with a threshold for the worst cells; up to eight clip planes with
  drag handles, crinkle or flat cuts; regions of interest; view cube, saved
  views, undo and redo.
- **Look at results.** FoehnCraft's `fields.vtkhdf` (read by MurmelCraft's
  own HDF5 reader) and the data of a `.vtu`: flat, smooth or banded colours
  with contour lines and nine colour maps (Rainbow Desaturated by default,
  shared with FoehnCraft and KoflCraft); slices, smooth iso-surfaces,
  vector arrows and streamlines (also as tubes); derived fields (vorticity,
  Q, λ₂, total pressure, c_p, turbomachinery, turbulence and wall
  quantities with FoehnCraft's names) and a field calculator with `grad`,
  `curl` and `div`; FoehnCraft's own wall and turbulence fields (y⁺, wall
  shear stress, u_τ, …) computed by the `foehn` installed on the machine. A
  [post-processing guide](docs/post-processing.md) shows every step.
- **Sprays and transient runs.** Spray parcels as shaded spheres sized and
  coloured by any parcel field, time series with a player bar and movies of
  the steps, and charts and statistics of a run (datum mass flows,
  penetration, D32, size histograms) read without the solver.
- **Large meshes.** A memory budget: a mesh beyond it opens as an overview
  of its boundary, regions, slices, iso-surfaces, probes and streamlines
  read only the blocks of a blocked VTKHDF file they touch, previews come
  from the file's preview grid or from the GPU at once, and a large `.vtu`
  or OpenFOAM mesh is offered for conversion to a blocked copy. Opening,
  topology, quality, cuts and surfaces run on all threads (a 1 M cell ascii
  `.vtu` in 3.3 s instead of 12.8 s, about 27 % less memory per cell).
- **Agents, sessions and export.** `murmel mcp` (read and write roots) and
  `murmel mcp --live`, which drives the open window; session files;
  pictures, movies (GIF, MP4), print and PDF with the time of a series;
  configurable shortcuts, a menu bar, open recent, tips and a help with
  pictures; keyboard focus regions (F6) for accessibility.

### Known limits

- No prebuilt binaries yet: build from source with `cargo build --release`.
- Not yet in the window: the rest of the V1.0 milestone of the UI spec and
  everything of V2.
- Movies through MP4 need the system `ffmpeg`; render tests run on Mesa
  lavapipe in CI, the picture export needs a GPU or lavapipe.

### All changes

### Viewer, navigation and window

- First viewer (V0.1): open KoflCraft's foehncraft.vtu, shaded with edges in
  patch colours, orbit, pan, zoom to the cursor, fit and home, three projection
  modes, dark and light themes, mouse presets (three-button, Apple, Fusion,
  ParaView) saved in navigation.toml, and headless screenshots with
  `murmel call view.screenshot`.
- The window, the title bar and the README show the MurmelCraft logo (an engraved marmot on magenta) instead of the placeholder.
- The accent colour follows the logo's magenta: #AD3285 in the light theme, #DE74B6 in the dark theme (contrast 5.2:1 and 6.2:1 against the app background).
- Model tree on the left (T): the mesh with a validity badge from its mesh-evidence.json, then zones, cell types and patches with counts, colour swatches and eye toggles. Click selects, double click fits, the context menu isolates, shows all, fits or copies the name; Ctrl + F filters by name.
- Properties on the right (P): read-only rows for the mesh (file, KoflCraft version, cells, interior and boundary faces, volume, relative volume error, inverted faces, SHA-256) and for a patch, zone or cell type (role, FoehnCraft type, faces, area, mean normal and spread, bounds). Click a value to copy it.
- Colour by patch, patch role or cell type, from the toolbar, with a legend in the viewport. The role and cell-type palettes stay apart under simulated protanopia, deuteranopia and tritanopia.
- Keys: H hides the selection, I isolates it, Alt + H shows all, Esc clears it.
- Tools `display.color_by`, `display.visibility`, `select.item`, `select.clear` and `inspect.item`; `view.fit` takes an item.
- The patch palette is reordered so the first patches differ most, also for colour-blind viewers.
- Keys work again after clicking a toolbar button.
- Colour mode **Solid colour**, now the default: every boundary face in one green (#6EC64A, sampled from the maintainer's reference screenshot), edges darkened as before.
- Every mesh colour is configurable. `display.set_color` colours one item of the open mesh (mesh, zone, cell type or patch; also from the tree's context menu), and `settings.set_colors` saves the user's default colours (solid, patch palette, role and cell-type colours, edge darkening) in settings.toml (also from Settings, Colours).
- `settings.set_theme` keeps the saved colours; settings.toml holds both.
- View cube, top right of the viewport: faces, edges and corners fly to all 26 views in 250 ms, a drag orbits, the face or edge looked along is tinted. Above it Home and the projection menu (Fusion's three modes), beside it two arrows that roll the view by 90 degrees, below it rotation by any angle about the screen X, Y or Z axis.
- `view.standard` takes all 26 cube views (`front`, `front_top`, `front_right_top`, …); `view.rotate` turns the scene about a screen axis; the camera has a roll (`roll_deg`).
- Render modes (keys 1 to 4, toolbar): shaded with edges, shaded, wireframe, feature edges (creases over 30 degrees, patch borders, open borders); tool `display.render_mode`.
- Command palette (Ctrl + K, or the search button in the title bar): every command by name with its key, fuzzy search, arrows and Enter. C opens it on Colour by.
- Keyboard map from one command table (`docs/keys.md`, `murmel keys`): Alt + 1, 3, 7 front, right and top (Ctrl + Alt for the opposite views), 5 cycles the projection, F1 shows the shortcut sheet, Shift + arrows pan, Ctrl + left drag rolls (three-button preset).
- "Save a screenshot…" in the palette writes the current view as a PNG through `view.screenshot`.
- View cube: the face labels keep a 3 px gap to the grid lines (each label takes the largest size, up to its old one, that fits the face's centre patch with that gap, and none if even 8 px does not), and the cube is 124 px instead of 96 px so the labels stay readable in the iso view.
- View cube: the cube's edges are drawn 2 px wide and the grid lines between a face's patches 0.6 px, so edges and corners read as targets.
- Orbiting in the viewport turns about the point of the mesh under the cursor where the drag starts, or about the centre of the shown faces when the drag starts over empty space (UI spec, Viewport), so the part you grab stays under the pointer. `view.orbit` (version 2) takes `pivot`, a world point; without it the camera turns about its target as before (the view cube's drag and the arrow keys).
- The toolbar no longer hides its last group (Select, Faces) when the window is narrow or a label is long (for example colour by quality at 1280 px): when the full toolbar does not fit, it leaves out the group names and the "Colour by:" prefix (the full name stays in the tooltip and the accessible name).
- The Properties panel keeps its width: labels and values take fixed shares of it and are cut with an ellipsis, with the full text on hover, so a long value (a centroid, a neighbour list) no longer widens the panel.
- View cube placement (`settings.set_view_cube`, saved in settings.toml): any corner of the viewport (top right by default), a floating panel that you drag anywhere over the viewport by its grip, or hidden. With auto-hide on, the cube fades out while the pointer is farther from it than a set distance (120 px by default, 0 to 2000 px) and comes back as the pointer nears; it stays while you drag it or a menu of it is open.
- The placement is set from a new pull-down beside the cube's Home and projection buttons, from the View cube section of the Settings window, from the viewport's context menu (so a hidden cube can come back) and from the command palette.
- A cube in a left corner moves the view note and legend below it (top left) or the axis triad beside it (bottom left), so nothing is covered.
- Undo and redo of the camera and the display (UI spec: "Undo is the tool journal"): Ctrl+Z and Ctrl+Shift+Z (Cmd on macOS), and Undo and Redo in the command palette. Every call of a tool that changes the camera or the display (`view.*` moves, `display.*`, `clip.*`) is a step; one mouse gesture (all calls while a button is held) and one run of wheel or pinch steps make one step, so undo steps are gestures, not frames. Undoing a camera step flies back in 250 ms.
- The selection, the pick filter and the settings are not undone; opening or closing a mesh starts a new journal; 200 steps are kept.
- New tools `journal.undo`, `journal.redo`, `journal.group` (calls inside one group undo as one step, for scripts and the window) and `journal.list`.
- F6 and Shift + F6 move the keyboard focus between the regions of the window: title bar, toolbar, model tree, viewport, properties and status bar (hidden panels are skipped). Tab then moves from control to control, left to right in the title bar and the toolbar.
- A 2 px focus ring in the accent colour shows which control has the focus after keyboard use; a mouse press hides it.
- Screen readers (AccessKit): the panes have names, drop-downs and toggles name their setting and value, tree rows read with their count and whether they are hidden, property values with their label, and the status bar is a status node. No name holds an icon glyph any more (the Open button, the filter and the status bar's alert had one). See docs/accessibility.md.
- The arrow keys and Esc belong to a control the keyboard reached (tree rows, buttons, sliders); in the viewport and after a mouse click they orbit and clear the selection as before.
- The light theme's error colour is a little darker (#C03D2D, was #C7402F), so the status bar's error text reaches WCAG AA contrast (4.66:1).
- A message in the status bar goes away ten seconds after it first shows, or as soon as your next action works (a view or display change, yours or an agent's). Before, it stayed until the next error, so an agent's SET001 stayed red for the whole session.
- Zoom to box (rubber band): press W or the new toolbar button, drag a box over the part you want, and it fills the view. One box per press; Esc cancels. In perspective it zooms at the depth of the mesh inside the box, so that part really fills the view. The same zoom is the tool `view.zoom_box` for `murmel call` and MCP, and `zoom_box` is a new mouse action you can bind to a drag in `navigation.toml`.
- Every keyboard shortcut and mouse binding can be changed in the new Shortcuts window (Settings → Edit shortcuts…, the F1 sheet, or the palette: "Edit keyboard and mouse shortcuts"). On the Keyboard tab, find a command, click Add key and press the keys. On the Mouse tab, pick a preset or change each binding's action, button, gesture and the keys held.
- A key or mouse input that another command already has shows a warning that names it, with Replace (move it here) and Cancel. Nothing changes until you choose.
- Your keys are saved under `[keys]` in settings.toml, holding only the commands you changed, so new built-in keys of later versions still arrive. You can edit them there by hand: `"view.fit" = ["F", "Shift+F"]`. A clash or a mistyped key in the file is reported at start. Mouse bindings stay in navigation.toml.
- The same is the tool `settings.set_keys` for `murmel call` and MCP. It refuses a taken key (SET004) unless `replace` is true.
- Tooltips, menus and tree rows name the keys you set, not the built-in ones.
- `murmel call` and the MCP server kept the "offer to convert large meshes" setting when they rewrote settings.toml.
- A menu bar in the title row (File, Edit, View, Display, Results, Tools, Window, Help) holds the
  common commands; every command stays in the palette and keeps its keys. Items show your keys,
  items that cannot work now are greyed out and say why, and Undo and Redo name the step they walk.
  New: Quit (Ctrl + Q), Close mesh on Ctrl + W, Minimise (Ctrl + M), Full screen (F11), Edit ▸
  Undo history, Copy the view as an image (Ctrl + Shift + C), Help ▸ About and links to the tool
  reference, the agent setup and the issue tracker. Copying values now reaches the system clipboard.
- File ▸ Open recent lists the last ten meshes, sessions, time series, spray parcels and chart
  folders you opened, the latest first, each named by its file and folder; a file that is gone is
  greyed out. The list lives in recent.toml beside settings.toml and only the window adds to it, so
  scripts and agents leave it as it is. New tools: recent.list and recent.clear (also in the menu).
- Tips grow with the rest: after a moment (250 ms) a control's tip names it, says what it does and
  shows your key; after a longer rest (one more second), or at once while you hold Shift, it shows
  the first part of the control's help page. A control the keyboard reached shows the same tip.
  Settings ▸ Tips sets both delays, and Settings scrolls when it is taller than the screen. Behind
  the tips are 34 help pages (assets/help/en), one per topic, so every command has one; agents read
  them with the new help.get tool, and settings.set_help sets the delays.

  The manual opens in a Help panel at the right of the window: its pages by chapter, a search, Back,
  links between pages, and at the end of each page the commands it explains with your keys, each
  running from there. F1 opens the page of the tip you are looking at (or the tip's "More in the
  manual" link does), and F1 with no tip opens or closes the contents. The shortcut sheet moves from
  F1 to Ctrl + / (both keys can be changed in the Shortcuts window). Help ▸ Manual opens the panel.
- Ten help pages have a picture: render mode, colour by, quality, clip planes, slices, iso-surfaces,
  arrows, streamlines, field style and regions. It shows in the rich tip and on the page in the Help
  panel. Each picture is rendered from a recipe of tool calls (`assets/help/shots`) by
  `murmel help shots`, so the pictures show what the program draws and can be made again when it
  changes; a test notices a recipe edited without its picture made again.

### Mesh inspection: clip planes, picking, quality, regions

- Clip plane (`clip.set`, `clip.clear`): X, Y and Z clip normal to an axis through the centre, cutting away the half towards the camera; the palette also clips along the view direction. Crinkle cut keeps whole cells, flat cut slices them and shows each cell's section. Shift + C flips the side. The toolbar's Clip group has the axis buttons, the cut mode, Flip and a position slider; the model tree has a Clip planes row (eye, flip, cut, remove); a dashed outline and an arrow in the viewport show the plane, and dragging the arrow slides it.
- The mesh's face topology (owner and neighbour of every face). The viewport now draws the outside of the cells shown, so hiding a zone or a cell type lays open the cells behind it: hide the prisms to see the polyhedral core, isolate them to see the layers.
- `display.*` results carry the clip plane (`clip`: mode, origin, normal, offset, range).
- Picking (`select.pick`): a click in the viewport picks the cell under the cursor, or the face with the toolbar's Faces filter (`select.filter`); Shift + click adds to the selection or takes an item out again. A click on a clip section picks its cell. The selection is drawn as an outline on top of the mesh.
- Cells and faces as items (`cell:N`, `face:N`): they can be selected, hidden, isolated and framed like zones and patches (context menu: Hide, Isolate, Fit selection, Show all).
- Cell properties: type, zone, faces, vertices, volume, centroid, neighbours, maximum non-orthogonality and skewness. Face properties: owner, neighbour, patch, role, area, normal, centre, non-orthogonality and skewness (after Jasak 1996 and Ferziger and Perić).
- Hover: resting the cursor for 0.4 s shows the cell or face under it (`inspect.at`); the status bar shows the cursor's coordinates on the mesh.
- `select.item` (version 2) takes `add`; the selection is a list, and `display.*` results carry it with the isolated items and the pick filter.
- Colour by quality (V0.5): each cell's worst face non-orthogonality (degrees) or skewness (after Jasak 1996 and Ferziger and Perić), its largest volume ratio to a neighbour, or its face count, on a sequential ramp of our own (pale yellow, good, to deep red, bad; token `mesh.quality`, configurable through `settings.set_colors`). `display.color_by` (version 2) takes `metric`.
- Quality legend in the viewport: the metric, a histogram of the cells over the metric's range on the ramp, the range, a threshold slider that hides the cells better than it (`display.threshold`) and a "Worst 10 %" button. The surface is rebuilt when a slider drag ends.
- `inspect.quality`: min, max, mean and a histogram of a metric over all cells, and the number of cells at or above a value.
- Palette: colour by each quality metric, "show only the worst 10 % of cells" and "show all cells again".
- The clip plane can be moved and tilted in the viewport: drag the shaded
  arrow to slide it along its normal, drag one of the two arcs to tilt it
  about its centre (Shift for fine steps). Alt + arrows tilt it by 5°, and
  Alt + Shift + Up and Down slide it. Each drag is one undo step. Agents
  and scripts tilt it with the new tool `clip.rotate`.
- Several clip planes (up to 8): "Add clip plane" in the tree's Clip planes group, Alt + C or the palette adds one. Every plane that is on cuts; flat planes slice in the order they were added, so two flat planes take a corner out of the mesh with both sections shown.
- Each plane has its own row ("Clip 1: X · Crinkle"): the eye turns it on or off, a click makes it the current plane (the toolbar, the drag handles and the clip keys act on it), double-click fits it, and the context menu flips it, switches crinkle or flat, aligns it to the view or removes it. The Properties panel shows its cut, origin, normal and offset.
- Palette: "Next clip plane", "Remove the current clip plane", "Remove all clip planes".
- Session files keep every plane (format 1.2, `clips`); 1.0 and 1.1 files load their single plane as `clip:1`.
- The same from the CLI and MCP: `clip.set` with `plane` or `new`, `clip.clear` with `plane` or `all`, `clip.rotate` with `plane`, items `clip:1`, `clip:2` in `select.item`, `display.visibility`, `view.fit` and `inspect.item`.
- The clip plane's tilt arcs have their own colour, a little more violet than the slide arrow, in both themes; `settings.set_colors` sets either with `gizmo.dark` and `gizmo.light` (`slide`, `tilt`).
- While a tilt arc is hovered or dragged, its rotation plane shows as a faint disc through the plane's centre with ticks every 15 degrees (longer every 45), the tilt axis as a dashed line and, while dragging, a wedge of the angle turned so far.
- On macOS, tooltips, menus, the shortcut sheet (F1) and the palette name the keys Cmd and Option instead of Ctrl and Alt; `docs/keys.md` says so.
- Option + 1, 3 and 7 (and Cmd + Option for the opposite views) now work on Mac keyboard layouts where Option + digit types a character (Option + 7 is `|` on a German layout): shortcuts with Alt match the key's place on the keyboard too.
- The model tree's right-click "Colour…" opens a colour window (hue, saturation and brightness sliders, hex code, the patch palette, Reset colour, Done); the colour button inside the menu closed with the menu and seemed to do nothing.
- README: a copy-paste setup of the MCP server for Claude Code on macOS (`claude mcp add --scope user …` with the full path to `target/release/murmel`), and what to do when it fails.
- Regions of interest (`region.set`, `region.clear`, `region.list`, Alt + R): a box, a sphere, a slab, a cell zone, cell layers along a patch, or picked cells grown by rings of neighbours limit what the viewer shows and what slices, iso-surfaces and arrows compute. A cell belongs when its bounding box touches the shape; several regions on show their union.
- The model tree has a Regions group (eye, select, double-click to fit, Fit and Remove in the context menu) with buttons that add a box, a sphere, a slab or a region of the picked cells; the palette has a command for every shape. Properties show the shape, the cells it takes, the halo of neighbours that a mesh read in pieces will load, and the memory both need.
- Session files (format 1.7) keep the regions; a region whose zone, patch or cells the mesh lacks is skipped as `region:<n>`. New codes REGION001 (no such region), REGION002 (broken shape) and REGION003 (more than 16 regions).
- A box, sphere or slab region can cut flat along its border (`region.set` with `cut: flat`, the tree's context menu, Alt + Shift + R): its border cells are clipped to the shape and closed by their sections, as a flat clip plane cuts, and slices, iso-surfaces and arrows follow the cut. A box's and a slab's cut is exact, even when thinner than a cell; a sphere's follows it to within a cell, and a sphere with no mesh node inside shows whole cells instead. Where a whole-cell region and flat regions meet, each cell keeps one way of cutting and the surface stays closed.
- Session files (format 1.8) keep the cut.
- A wedge (VTK cell type 13) in VTK's node order, its base (0, 1, 2) pointing towards the top (3, 4, 5) as VTK 9, FoehnCraft and KoflCraft write it, opens with its faces outward from a `.vtu` file too; it opened inside out before. `.vtkhdf` files no longer turn linear cells by their volume, so a cell given inside out stays visible to the quality check.
- Probes show the value of the field colouring the mesh on their label in the view and on their row in the model tree (`|velocity| 12.3 m/s`, `velocity_x …`, `pressure … Pa`), following the field and component you switch to. Properties still lists every field, derived and formula fields included, and a probe on a wall also lists the boundary fields there (y+, wall shear). `probe.add`, `probe.at` and `measure.list` give it as `shown`.
- The Probe history window (the Probes group's "History…" button, or the palette): every probe's value of a field over all time steps of the open series, read in the background with progress and Cancel, derived and calculated fields made again for each step. The step shown is marked, hovering lists a step's values, and "Export CSV…" writes them. The tools `probe.history` and `probe.export` do the same from the command line and for agents (PROBE001 to PROBE003).
- A probe reads a cell field as the cell's value plus its least-squares gradient to the probe's point, as a finite-volume solver reconstructs it, and a node field through the cell's linear fit to its nodes. Both are exact for fields linear in space and keep a cell's peak, which the inverse-distance mean of node values flattened.

### Results: fields, slices, iso-surfaces, arrows, streamlines

- Opens FoehnCraft results (`fields.vtkhdf`, VTKHDF 2.x) with MurmelCraft's own HDF5 reader (superblocks 0 to 3, compact, contiguous and chunked datasets, deflate and shuffle, fractal heaps and B-trees), and the cell and point data of a `.vtu`. `mesh.open` lists the fields; `field.list` gives each field's components, unit, location and ranges, and the colour maps.
- Colour by field (`display.color_by` with `"by": "field"`, a field and for vectors a component or the magnitude). Three looks with `field.style`: smooth (the first look; node values by inverse distance to the cell centres, boundary faces with values of their own keep them), flat (one colour per cell, the solver's values) and banded (12 bands); contour lines on or off with their own count (12), anti-aliased and as wide on HiDPI screens and in scaled exports.
- Eight colour maps (viridis by default, cool-warm when the range is symmetric about zero, plasma, magma, inferno, turbo, rainbow, grey), each reversible; the range spans the whole field, or what is shown now, symmetric about zero, or fixed numbers. Each field keeps its own style; changes are undo steps.
- A colour bar at the right edge below the view cube with the field's name, unit, ticks, bands and line marks; clicking its title opens the field settings (field, component, look, bands, lines, map, range, reset). Exported pictures and movies draw the same bar.
- Properties show the field values of a cell or boundary face; probes show the values interpolated at their point. Session files (format 1.4) keep the field shown and every field's style.
- Slices of the results (`slice.set`, `slice.rotate`, `slice.clear`): up to 8 planes placed and moved like clip planes (the same slide arrow and tilt arcs in the viewport, Shift + X/Y/Z, a typed origin, normal or offset), each with an eye, a context menu and Properties in the model tree's "Slices and iso-surfaces". A slice can be a series of up to 64 parallel planes with a count and spacing; a count alone spreads them through the mesh. Slices use the mesh's field style and its colour bar (or the colour mode's cell colours without a field), and show a cell's own value inside it: they cut the same tetrahedra as iso-surfaces, so the core of a coarse mesh keeps its peak.
- Iso-surfaces (`iso.set`, `iso.clear`): up to 8, each where one field (any component) takes one value, typed, or placed by a click on the colour bar (a click with an iso-surface of that field selected moves it). Solid in a colour of their own (Colour… in the tree) or coloured by the field shown; marks on the colour bar show their values. Built by marching tetrahedra (Doi and Koide 1991) on the cells' tetrahedra, closed across cells.
- While slices or iso-surfaces show, the mesh draws as a faint outline of its feature edges (`display.mesh_look`, token `mesh.field.outline`); "Show the mesh faces" in the tree brings the faces back.
- Session files (format 1.5) keep slices, series, iso-surfaces, their colours and the mesh's look.
- Vector arrows of the results (`arrows.set`, `arrows.clear`, Alt + V): shaded 3D arrows (a shaft and a cone, eight sides, lit like the mesh) of a vector field, the field shown when it is a vector, else the result's first. They sit on every slice shown, on an even square grid anchored at the mesh's centre (density: arrows across the mesh's largest extent, 4 to 200, 25 by default), so they do not crowd in fine boundary layers; the vector there is the one the slice's tetrahedra interpolate. On request they also go on the mesh surface shown, one boundary face per cube of the same grid, outside the mesh (starting at an outlet, ending at an inlet).
- The length follows the magnitude: the field's largest is 0.9 of a grid spacing, times a length factor (above 0, up to 100). "Only the part in the slice" draws the vector's part in each slice's plane, its longest arrow then 0.9 of a spacing. At most 10 000 arrows are drawn; the result says when more were wanted.
- Arrows are solid in a colour of their own (token `mesh.field.arrow`, Colour… in the tree) or coloured by the field on the colour bar. The model tree has a row for them (eye, swatch, context menu) with their density and length boxes below it, and Properties rows; the palette has show or hide, surface, in-plane, more, fewer, longer, shorter, solid, field and remove.
- Session files (format 1.6) keep the arrows and their colour; arrows of a missing or scalar field are skipped as `field:<name>`. New codes ARROW001 (no vector field) and ARROW002 (density or scale out of range).
- Streamlines of the results (`stream.set`, `stream.clear`, Alt + L), stage 4 of field results: up to 8 sets traced through the cells by fourth-order Runge-Kutta from seeds on a line, in a ball, on a patch or on a plane. Seeds are placed by drag handles in the viewport (the line's ends and middle, the ball's centre and rim, the plane's centre) that snap to a node, an edge's middle or a face's centre (Alt moves them freely), or by typed points. Lines run downstream, upstream or both ways (the default) and stop where the flow leaves the mesh, slows below 0.1 % of its top speed or reaches a length limit. They draw as thin lines, or as shaded tubes with a radius setting and arrowheads on request, in a solid colour or coloured by any field with their own colour bar beside the mesh's legend, in the window and in exported pictures. The model tree has a row per set with its seeds, length and radius, and the Properties panel says how many seeds lay inside the mesh and how each line ended. Session files keep the sets (format 1.9).
- Vector arrows are denser and smoother: 40 across each slice's own extent by default (was 25 across the whole mesh, so a cross-section of a long duct got only a few), with twelve sides instead of eight. The density counts across each slice, so every slice gets a full grid of arrows whatever its size.
- Arrows have a floor on their length by default: as long as the magnitude, but at least a quarter of the longest, so the direction still shows where the flow is slow.
- Arrows are coloured by their own magnitude by default, with a colour bar of their own beside the mesh's legend (in the window and in exported pictures), in their field's style; its title opens their colouring, colour map and range. Solid and "by the field shown" remain.
- `arrows.set` takes `length`: `magnitude` (strictly as long as the magnitude), `floor` (the default) or `equal` (all the same length, the magnitude in the colour only), and `color` `magnitude`; the result reports each slice's spacing and the colour range. The arrows' context menu in the model tree has Length and Colour submenus, the palette has a command for each, and the Properties panel shows the length mode. Session files keep the length (format 1.10); files before 1.10 open with the new defaults.
- Field colours default to Rainbow Desaturated (ParaView's eight control points), the colour map now shared by MurmelCraft, FoehnCraft and KoflCraft; Inferno is second in the list and cool-to-warm stays for ranges symmetric about zero. Fields saved with the automatic map open in the new default; a map chosen by name stays as it was.
- Iso-surfaces are smooth. Values between cells are now rebuilt from each cell's least-squares gradient (fitted to the cells that share a node with it), instead of the inverse-distance mean of the cell values, which waved even on a straight-line field. A cell predicts the value at a node or a face centre from its own value and gradient, the predictions are averaged, and the result stays within the values of the cells around it, so no new extremes appear. A field linear in space is now exact: its iso-surface is a flat plane (it had 2.3 % too much area). On uneven cells the shading normals of a round iso-surface are about 9 times closer to the true ones (1.0° instead of 9.2° on average).
- Iso-surface normals follow the field's slope, interpolated from the cell gradients, so the shading is smooth across the facets.
- Smooth colouring, slices, streamlines and probes use the same rebuilt values, so every view still shows the same field. Pictures of results change slightly: banded colours of a linear field are now straight.
- An iso-surface could have holes where a face centre crossed the value but the cell's own corners did not. That cell is no longer passed over.
- An iso-surface could cap a tube at a large inlet or outlet face, because that face's centre took the mean of its rim. A boundary face's centre now follows its cell.
- Derived fields: vorticity, Q criterion, λ₂, total pressure and pressure coefficient, computed from the result's velocity and pressure (`field.derive`; `field.catalogue` lists what can be derived). The velocity gradient of each cell comes from the same least-squares fit as smooth colouring, so a velocity linear in space gives its exact vorticity, Q and λ₂ in every cell. The names and units are FoehnCraft's, and a field the file already has is not computed again. A derived field joins the file's fields for colouring, slices, iso-surfaces, arrows, streamlines and probes; session files (format 1.11) keep how each was made and compute it again on loading.
- The Derived fields window (palette "Derived fields…", the colour-by menu and the field legend's menu): the quantities by group with formula, unit and inputs, the ones whose inputs are missing greyed, and Compute (which also shows the field), Show and Remove.
- Reference values of the pressure quantities (density, pressure, velocity) come from FoehnCraft's `case.resolved.toml` beside the result, else your defaults, else air at sea level, 0 and the largest speed; each says where it came from, and a right-click keeps one as your default (`settings.set_default` kind `reference`).
- A kinematic pressure (m²/s²) takes no density, and a density field of the file wins over the reference density.
- The window draws Greek letters and sub- and superscripts (a subset of Inter of their own); a test checks that every string of the window has its glyphs.
- Ranges centred on zero (the automatic map with a symmetric range) now take Rainbow Uniform, Colin Ware's map from ParaView, the same as FoehnCraft's signed-field plots: blue through green to a bright yellow at zero, then orange, red and magenta. Cool to warm stays in the list.
- The field calculator (`field.calculate`): a field of your own formula of the result's fields, for colouring, slices, iso-surfaces, arrows, streamlines and probes like the file's. Formulas take numbers and `pi`, the coordinates `x`, `y`, `z` and `pos`, field names bare or quoted (`"p rgh"`), `+ - * / ^`, the comparisons `< <= > >=`, components (`U.x`), vectors (`[a, b, c]`) and the functions sqrt, abs, exp, log, log10, the trigonometric and hyperbolic ones, atan2, sign, floor, ceil, min, max, if, mag, dot, cross, grad, curl and div. The derivatives are the least-squares gradients of the derived quantities, exact for linear fields. A result is a scalar or a vector and sits wherever every field it reads is (cells, nodes, boundary faces). Refusals say the column (FIELD011 to FIELD015).
- Your formulas (`settings.keep_formula`, `settings.forget_formula`): kept in settings.toml and offered for every result; `field.calculate` computes one by its name alone.
- The Derived fields window has two tabs, Quantities and Your formulas; the second has the formula editor with the result's fields and the functions to click into it, why a formula was refused, and your formulas and calculated fields with Compute, Show, Remove, Edit, Keep and Forget. The palette's "Field calculator…" opens it there.
- A field made from another (a formula of a derived field, a formula of a formula) is computed again when that one changes, and cannot be removed before it; a formula that would read itself is refused. Session files (format 1.14) keep the formulas beside the derived recipes, in order.
- The Derived fields window computes FoehnCraft's turbomachinery, turbulence and wall quantities itself, with FoehnCraft's names and units: enstrophy and strain rate; relative and frame velocity, the radial, circumferential, axial and meridional velocity, the relative circumferential velocity, the flow angles α and β, the relative total pressure and rothalpy; ε, ω, the turbulence time and length scales, the viscosity ratio ν_t/ν and the six Boussinesq Reynolds stresses; and the exact wall distance.
- Turning zones for the turbomachinery quantities come from FoehnCraft's `case.resolved.toml` beside the result (`[[mrf]]`, `[[sliding]]`, `[output] frame`), else you type them in the window: cell zone, axis point, axis and rpm, several zones, and the frame every cell is seen in. A right-click keeps the speed or the axis as your default (`[defaults.rotation]`).
- The wall distance measures to the case's walls (`type = "wall"`), else to the patches whose role is wall; the window lets you tick others.
- The kinematic viscosity ν and C_μ come from the case too (`[fluid]`, `[turbulence.constants]`), else your default, else air at sea level and 0.09.
- The window shows one group at a time (Vortices, Pressure, Turbomachinery, Turbulence, Wall), the values its quantities take above the rows.
- `field.derive` takes `k`, `dissipation` (ω or ε), `nu_t`, `rotation` and `walls`; `field.catalogue` lists the rotation, the walls, the mesh's zones and patches. New refusals FIELD016 (turning zones) and FIELD017 (walls). Session files are format 1.17.
- Colour range "All time steps" (`field.style` range `steps`): while a time series is open, the mesh's colours span the smallest to the largest value of the field over every step, so a colour means the same value at each step of a playing series and in a movie of it. It is the default while a series is open (fields coloured over their whole range at one step take it; shown, symmetric and fixed ranges stay); "Whole field" gives each step's own range back. The window reads the other steps in the background and the player bar shows how far it is; the legend widens as it reads. `series.range` reads it from the command line and for agents, and pictures and movies read it before their first frame (SERIES004). Session files keep it (format 1.17).
- The Derived fields window lists FoehnCraft's own fields under Wall and Turbulence: y⁺, wall shear stress, the wall treatment's u_τ, y* and blending, the turbulence features, the wall normal and the curvature correction. One the result lacks is computed by the `foehn` installed on your machine (`foehn post derive`, in the background, with Cancel and Esc) and read in as the next step of the same result, so the view and your derived fields stay. The row is greyed with the reason when foehn, the restart file or the case is not found.
- `field.foehn_derive` does the same for scripts and agents (over MCP it needs `output` or `file`). New codes FIELD018 to FIELD020.

### Sprays, time series and charts

- Spray parcels (`parcels.open`, `parcels.set`, `parcels.clear`; D268, first part): the droplets of a FoehnCraft spray (`spray/parcels_<step>.vtkhdf`, or any VTKHDF PolyData of points) show with the mesh and its fields as small shaded spheres, all the same size or sized by droplet diameter, coloured by any parcel field (diameter, a velocity component, age, …) with a colour bar, colour map and range of their own, or in one solid colour. Filters keep a diameter range or one injector, and clip planes cut the parcels away with the cells. The model tree has a row with eye, settings and size factor, the Properties panel shows the file's time, step and counts, and session files keep the parcels (format 1.12).
- Time series (`series.open`, `series.go`, `series.play`; D268, second part): the steps of one run from FoehnCraft's `series.json` or an output folder of `fields_<step>.vtkhdf` and `spray/parcels_<step>.vtkhdf`. Each step shows its fields and parcels with the slices, colouring, parcel settings, derived fields, camera and undo steps kept. A player bar below the view (first, back, play or pause, on, last, a step slider, speed and loop; Space, comma and full stop) and the time in the status bar; `export.movie` with motion `series` makes a movie of the steps; session files keep the series and the step (format 1.13).
- The time series player's speed and loop can be your defaults: right-click the speed or the Loop box in the player bar and save it; series opened later start with it (paused). Settings lists them under "Time series player" and forgets each; `settings.set_default` with kind `player` (keys `rate`, `loop`) does the same from the command line.
- A playing time series reads its next step ahead on a thread of its own, with its derived fields and, while the view is unchanged, its surface, so the window stays free and steps follow each other at the speed set. A step that takes longer to read than the speed allows keeps the step shown until it is ready, instead of holding the window. A step is read ahead only when two steps fit the memory budget.
- Exported pictures and movies can show the time and step of the open time series in a panel at the bottom right (`t = 0.25 s · step 50`, or `Step 50` without a time): `time` in `export.image` and `export.movie`, on by default for series movies, and a "Time and step" box in both export windows while a series is open.
- Charts and statistics of a FoehnCraft run (`charts.open`, `charts.show`, `charts.data`, `charts.export`, `stats.at`; D268, third part): `datums.csv`, `spray.csv` and the size histograms `spray_hist_<datum>.csv` read without the solver. Charts of the liquid mass flow through the datums, the liquid through them so far, the penetration per injector, D32 through each datum and in the flow, any columns of one unit, and the droplet size histogram of a datum (by mass or number, cumulative or per interval). A panel below the view draws the chart with a cursor at the player's step and the statistics at that step beside it; `series.open` opens the charts of its folder; charts export as PNG or SVG; six chart hues of our own in the tokens.

### Large meshes: memory budget, overviews and blocked files

- A memory budget: a mesh opens whole up to half the computer's memory, or the budget set in Settings → Memory (`settings.set_memory`, `[memory] budget_gib` in settings.toml). A blocked VTKHDF file whose whole read needs more opens as an overview: its boundary, with each cell field shown as the value of the cell behind each face, and its block index, without reading the volume cells. A 4 M cell blocked file reads as an overview in 0.25 s within 134 MB instead of 4.2 s and 3.9 GB. The model tree says when a mesh is an overview and offers "Read the cells anyway"; `mesh.open` takes `mode` (`fit`, `whole` or `overview`).
- A mesh opened as an overview colours its boundary on the scale of the whole volume: each field's colour range and legend come from the file's block ranges, so they match what reading the whole mesh would show (range mode "shown" still takes the values drawn). Properties count the file's cells and its blocks.
- The VTKHDF reader can read the cells of some blocks of a blocked file (`vtkhdf::read_blocks`): each block's own rows, with the halo of ghost cells around it when asked, the fields at those cells and the boundary faces they own. One block of 65,536 cells of a 4 M cell file reads in about 0.2 s. This is the base for regions of a mesh beyond the memory budget. A block the file does not have is BLOCK005.
- A box, sphere or slab region drawn on a mesh open as an overview (beyond the memory budget) now reads the cells of the blocks it touches, with a hidden halo for the values at its border, and shows what it shows on the mesh read whole. Turn the regions off and the overview shows again. The window reads the blocks in the background: the status bar says how many blocks and cells, and Cancel or Esc stops the read. The model tree's note and Properties tell the blocks shown, and Properties gives a picked cell's number in the file. A region whose blocks need more memory than the budget is refused (BLOCK006). Zone, patch and picked-cell regions need the cells read whole, so an overview refuses them (REGION004).
- The blocks a region reads on an overview are read on all threads: the points and ids of each block, the join of the points the blocks share (in shards) and the cells. On the 4 M blocked file 14 blocks read in 1.5 s rather than 2.6 s and 33 blocks in 3.2 s rather than 6.1 s, on 4 threads. The status bar says "reading the cells of the blocks" through every step of the read.
- The VTKHDF reader can read the preview grid of a blocked file (`vtkhdf::read_preview`): each cell field of the volume on a regular grid of about 128 cells along the longest side, each grid cell showing the cell its centre lies in, read from the cells' points alone and the fields at those cells. A 4 M cell file gives its 128³ grid in about 1.2 s. This is the base for slices and iso-surfaces across the whole volume of a mesh opened as an overview.
- Slices, iso-surfaces and arrows on a mesh opened as an overview (beyond the memory budget) now draw across the whole volume on its preview grid: the cell fields on a grid of about 128 cells along the longest side, each grid cell with the values of the cell at its centre. The grid is read the first time one of them shows (the window reads it in the background, the status bar says so, Cancel or Esc stops it); a region still reads the exact cells of its blocks. The model tree's note and `mesh.info` tell the grid.
- On a mesh opened as an overview, the model tree has a "Block boxes" row: its eye draws the box of each block of the file, and the blocks your regions read take a colour of their own, so you see what a region will read before it reads it. The mesh draws as its faint outline while they show (tick the mesh's faces to keep them). Right-click for their colour, or to keep them on as your default; session files keep the setting (format 1.16), and `mesh.info` tells the boxes.
- The preview grid of a mesh opened as an overview is kept in the cache folder (`MURMEL_CACHE_DIR`, else `~/Library/Caches/MurmelCraft` on macOS, `%LOCALAPPDATA%\MurmelCraft\cache` on Windows, `~/.cache/murmelcraft` elsewhere), so the file opened again unchanged shows its slices, iso-surfaces and arrows without sampling its volume again: about half a second whatever the size of the file. The 16 grids used last stay, within 2 GiB.
- On a mesh opened as an overview, a probe reads the block of the file that holds its point and shows the cell, its quality and the field values the whole mesh shows there (Properties give the block and the cell's number in the file). The last four blocks read stay, so the next probes nearby read at once; in the window the block is read in the background and the probe's label says "reading its block" meanwhile. `probe.add` and `probe.at` do the same.
- A probe in a halo cell of the blocks a region read on an overview took that cell, whose neighbours are partly missing, so its gradient and values were off; it now reads the block that owns the cell.
- On a mesh opened as an overview, streamlines are traced through the blocks of the file: each block is read with its halo the first time a line reaches it, and the lines are the ones the whole mesh gives. The blocks gone through stay, so moving or changing a set reads only new blocks; a trace reads at most as many blocks as a quarter of the memory budget holds, and a line that needs another ends there (Properties: "Reached a block not read", BLOCK006). In the window the lines are traced in the background; the status bar counts the blocks read, with Cancel or Esc. `stream.set` traces before it answers and gives `traced.blocks`.
- The streamlines of an overview draw beside the slices on its preview grid (they did not draw on an overview before).
- Opening a `.vtu`, an OpenFOAM mesh or an unblocked VTKHDF file that needs more than the memory budget now asks first: convert it once to a blocked copy beside it (`NAME.blocked.vtkhdf`), which opens as an overview, or open it whole. The conversion runs in the background with Cancel or Esc, and next time the up-to-date copy opens at once. "Convert large meshes without asking" (in the question, in Settings, or `settings.set_memory` with `convert_large`) skips the question.
- `mesh.open` warns (BLOCK007) when it opens such a mesh whole, and names its blocked copy.
- A new iso value (clicked on the colour bar or typed), or a new iso-surface, shows at once in the window: the GPU casts rays through a grid of the field, and the exact iso-surface takes its place a moment after the value rests (`murmel bench run` times it as `iso.preview`).
- The preview grids of slices and iso-surfaces are built on threads of their own as soon as a slice or iso-surface exists, so the first drag on a large mesh no longer stalls the window; the smooth values of a dragged slice now match the exact slice (linear on each cell's tetrahedra).
- On a mesh opened as an overview, slices and iso-surfaces show on the preview grid at once, and their exact faces are then cut through the blocks of the file and take its place. A slice reads only the blocks its planes cross; an iso-surface reads only the blocks whose ranges, with those of the blocks beside them, hold its value. Selecting one reads nothing again, and a slice moved a little cuts the blocks kept from the last cut again without reading them. In the window the cut starts once the items have rested and runs in the background; the status bar counts the blocks, with Cancel or Esc. Properties tells how many blocks a cut went through ("Blocks cut through"), or that it is being cut. `slice.set` and `iso.set` cut before they answer. Faces that would take more than a quarter of the memory budget stop with BLOCK006, and the item stays on the grid.
- The window no longer ends when it opens a very large mesh: the boundary of a
  100 M cell overview (1.6 GB of face vertices, 349 MB at 10 M) is drawn in
  pieces of at most 256 MiB, the most one GPU buffer may hold. Any other error
  the GPU reports while drawing now shows in the status bar (RENDER006) instead
  of ending the window.
- Slices, iso-surfaces, probes, streamlines and regions on an overview read
  far less of the file. Each block used to read every boundary patch whole
  (about 550 MB for the 100 M cell test file); it now reads only the rows of
  its own boundary faces, and the file is opened once. Exact slices also read
  the next blocks while one is being cut. A slice through a 10 M cell file
  reads 3.7 times fewer bytes and takes 13 s instead of 23 s; over a network
  share, where every byte counts, the gain is larger.
- Dragging a clip plane on a large mesh no longer waits for the cut to be built: the GPU cuts the surface at once (the cut faces look hollow for a moment) and the exact cut follows about a second after the plane stops (it took 1.1 s per step at 4 M cells). Screenshots, exports, picks and agents always see the exact cut. `murmel bench` reports `clip.step` and `clip.exact`.
- Moving the view on a large mesh hides the edges while it moves, only when a frame with edges takes longer than 33 ms; they come back as soon as the view rests, and nothing else is simplified. Meshes that draw fast enough look as before, and pictures and movies always draw the edges. `murmel bench` reports `render.next.faces`, a frame without the edges.
- Dragging a slice in the window draws it at once from a grid of the field on the GPU, whatever the mesh's size; the exact slice takes its place a moment after the slice stops (`murmel bench run` times it as `slice.preview`).

### Files and formats

- OpenFOAM meshes open like a `.vtu` (UI spec V1.0): `mesh.open` (version 2) takes a case folder, its `constant` folder, the `polyMesh` folder, a `.foam` file in the case or one of the polyMesh files. The reader (`murmel-mesh` `polymesh`, written from the format documentation) reads `points`, `faces` (`faceList` or `faceCompactList`), `owner`, `neighbour`, `boundary` and `cellZones`, in ascii or binary (32 or 64 bit labels and scalars, either byte order) and gzip-compressed (`faces.gz`). Cell and face ids are OpenFOAM's own labels.
- Cells, cell types, patches, zones, the clip plane, picking and quality colouring work on OpenFOAM meshes unchanged. Patch roles come from the OpenFOAM type (`wall`, `symmetry`, `symmetryPlane`), else from the name as KoflCraft names patches; the roles in `mesh-evidence.json` win. Cells in no cell zone join a zone `cells`.
- The validity badge checks every file KoflCraft lists in the evidence of its OpenFOAM export (`kofl export … openfoam`); `mesh.open` and `mesh.info` return the files read with their SHA-256. The mesh properties show the format, the patch properties the OpenFOAM patch type.
- The window opens a case folder with "Open OpenFOAM case folder…" (Ctrl+Shift+O, in the palette) or by dropping it; the Open dialog also offers `.foam` files.
- New diagnostic codes MESH013 (no polyMesh in the folder), MESH014 (malformed OpenFOAM file) and MESH015 (patches do not cover the boundary faces).
- `murmel blocks make MESH --out FILE` (the tool `blocks.make`) writes a mesh and its fields as a blocked VTKHDF file (`docs/blocked-vtkhdf.md`): the cells sorted along a 3-D Hilbert curve and cut into blocks of 65,536 cells, each with its own points and one layer of ghost cells, global ids, the bounds and field ranges of every block, and the patches with their owner cells. It is the layout from which MurmelCraft will read a region of a mesh too large for memory; ParaView 5.13 and later open it as it is. A `.vtu`, an OpenFOAM `polyMesh` or a VTKHDF file converts; 1 million polyhedra take about 11 seconds.
- Blocked VTKHDF files open whole, from MurmelCraft, KoflCraft or FoehnCraft: ghost cells are left out, the blocks join at their shared points, and zone names, patch roles and the file's digests are kept.
- `murmel bench make --formats blocked` writes the synthetic honeycomb of polyhedra straight into a blocked VTKHDF file, block by block, without the mesh in memory, with two cell fields (`velocity`, a vortex array in a uniform stream, and its `pressure`): a test file of up to 684 M cells. 100 M cells take 94 GB on disk and about 3 to 4 GB of memory while written (docs/performance.md, "A 100 M cell test file"). The command line shows each step as it goes.
- The blocked layout (docs/blocked-vtkhdf.md § 5) allows 32-bit ids within a block (`Offsets`, `Connectivity` and the four polyhedron arrays, all six alike); the ids of the whole mesh stay 64-bit. A file of polyhedra then takes about 940 bytes a cell instead of 1,500. MurmelCraft reads either; the synthetic file uses them.
- Blocked VTKHDF files mark their text ASCII when it is (other text stays UTF-8): VTK 9.4's reader refused every blocked file MurmelCraft wrote, because their `Type` attribute was marked UTF-8. The layout doc, `blocks.make` and the blocks module said ParaView 5.13 opens these files; they now say VTK 9.6 and later, as checked with VTK 9.4 to 9.7: 9.4 and 9.5 (ParaView 6.0 and earlier) crash on their polyhedra and open only a file of linear cells.
- `mesh.open` (version 6) says where a file comes from: `origin` names the tool
  that wrote it (koflcraft, foehncraft, murmelcraft, openfoam, vtk), read from
  the marks in the file, and `imported` is true for an OpenFOAM polyMesh and for
  a VTK file none of our tools wrote. Properties names the file the same way
  ("KoflCraft mesh (.vtu)", "OpenFOAM polyMesh (binary), imported"), and
  `recent.list` (version 2) keeps the origin of each mesh for the tags in
  File ▸ Open recent. The MCP server introduces MurmelCraft as the viewer for
  KoflCraft meshes and FoehnCraft results that also imports OpenFOAM and VTK.
- File ▸ Open is for the files of our three tools: MurmelCraft sessions, KoflCraft
  meshes and FoehnCraft results. Its dialog lists only `.murmel`, `.vtu` and
  `.vtkhdf`, with no "All files", so other files are greyed out. Files of other
  tools come in through the new File ▸ Import: OpenFOAM polyMesh… (a case,
  `constant` or `polyMesh` folder) and VTK file…; neither has a default key, so
  Ctrl+Shift+O is free (a key you gave the old "Open OpenFOAM case folder" stays
  on the import). The title bar names the tool that wrote the open file, a drop
  of another tool's file opens at once with "Imported …" in the status bar, and
  each entry of Open recent carries a tag (KoflCraft, FoehnCraft, Session,
  OpenFOAM, imported). Load session… leaves the File menu, since Open… loads
  sessions; it stays in the palette. New help page: Import from other tools.
- The window shows a mesh as soon as it is read and checks the SHA-256 of its files afterwards; the validity badge says Checking until the digest is in place. Without SHA instructions (as on a 2019 Core i9) a 4 M cell ascii `.vtu` shows after 9.4 s instead of 16.6 s. `murmel bench` times the wait for the digest (`open.digest`).
- The window and the command line remember the SHA-256 of each mesh file they check (`checked-files.json` in the settings folder). A file opened again unchanged (same size, modification time and, on Unix, change time and file id) is not hashed again: on the iMac a 4 M cell `.vtu` shows its badge at once instead of 17 s later, and `murmel call mesh.open` takes about 5 s instead of 20 s.
- Mesh files are checked with BLAKE3 instead of SHA-256 (the user's choice, 2026-11-24, "BLAKE3 only, still check old"): many times faster on the iMac, which has no SHA instructions. KoflCraft's evidence 1.1 names its hash (`file_hash`); evidence 1.0, older session files and older `checked-files.json` lists are still checked with SHA-256. Session files are format 1.15 (`mesh.blake3`), and `mesh.open` returns `hash` with each file's digest under it.
- A VTKHDF file of boundary patches only (no volume cells) lost its first face, and the points two patches share appeared twice; every face is now read and shared points are one point.

### Speed

- `murmel bench make --cells N --out DIR` writes a synthetic polyhedral mesh of any size (14-face cells like a Voronoi core) as ascii or binary `.vtu` and OpenFOAM `polyMesh`; `murmel bench run MESH` times reading, opening, the surface of several displays, quality, picking and drawing, with the peak memory. The baseline at 1 M cells is in `docs/performance.md`.
- Opening a mesh is 2 to 4 times faster and needs less memory: a 1 M cell ascii `.vtu` opens in 3.3 s instead of 12.8 s, a binary polyMesh in 1.5 s instead of 2.2 s. The file is read once, numbers are parsed on all cores, and faces are matched without hashing.
- A mesh of 32 MiB or more opens in the background: the window keeps working, the status bar shows what is being read and for how long, and Cancel (or Esc) stops it.
- The mesh model stores each face once instead of once per cell: a mesh takes about 27% less memory (476 MiB per million polyhedral cells instead of 655), and an OpenFOAM polyMesh opens faster with a lower peak.
- The `.vtu` reader streams the file instead of holding its text: reading a 4 M cell ascii `.vtu` peaks at 4.0 GB instead of 9.2 GB and is a little faster. `murmel bench` reports the peak memory of reading.
- Ascii `.vtu` files open faster: the numbers are parsed into memory the parsing threads fill, sized from the counts the file declares, and counted with vector compares. At 4 M cells opening takes 7.5 s instead of 9.3 s on 4 threads, with the same peak memory. Points are read straight into points (`.vtu` and ascii polyMesh), without a copy.
- Opening a mesh links the faces of its cells on all threads (the sort of the faces, their numbering and the matching): at 4 M cells that step takes 1.4 s instead of 2.2 s on 4 threads, and divides further on more. The faces, owners and neighbours found are the same.
- A `.vtu` file's cells are built on all threads, and a file of polyhedra and polygons (as KoflCraft writes) leaves their faces where the file put them instead of moving them. At 4 M polyhedra on 4 threads building the cells takes 306 ms instead of 674 ms; the mesh is the same bit for bit.
- Linking the cell faces of a mesh (matching each face with its twin) sorts and copies the faces faster: the `.vtu` reader notes each face's smallest point as it reads it, and the distinct faces are sized on all threads. At 4 M polyhedra on 4 threads, linking takes 1.2 s instead of 1.65 s and the open about 0.35 s less; the mesh is the same bit for bit.
- Blocked VTKHDF files open several times faster and with less memory: the reader reads the datasets where they lie in the file instead of copying them, joins the points of the blocks on all threads and builds the cells on all threads. At 1 M cells on 4 threads a blocked file opens in 1.6 to 1.9 s instead of 6.2 s, with a peak of 2.0 GB instead of 3.4 GB; the 4 M cell file, which ran out of memory in 15 GB before, opens in 7 s. The mesh and fields are the same bit for bit.
- A blocked VTKHDF file with ghost cells and a field the reader does not convert (half floats) no longer crashes the reader; the field has no values, as in a file without ghosts.
- VTKHDF and parcel files are no longer read into memory whole: the reader reads the file's structure when it opens, and each dataset from the file when it needs it, on all threads; datasets it does not need are never read. A 4 M cell blocked file opens in 5.1 s instead of 7.9 s, with a peak of 7.2 GB instead of 8.3 GB while reading; the mesh and fields are the same bit for bit.
- VTKHDF cells are built from their datasets a few thousand cells at a time, each reading only the rows it needs, instead of from whole datasets: a 4 M cell blocked file peaks at 4.0 GB while reading instead of 7.2 GB (5.9 GB instead of 9.1 GB for the whole open), and opens in 4.2 s instead of 4.8 s; the mesh and fields are the same bit for bit.
- Colour by quality computes the cell quality on all threads: 4 M cells take 2.1 s instead of 8.0 s on 4 threads. Surface builds (every hide, colour or clip change) are 30 to 55 % faster, and `murmel bench` reports the surface's phases.
- The model tree and the legend no longer count the cells on every frame (49 ms a frame at 4 M cells), and picking tests boxes around runs of triangles before the triangles: a pick at 4 M cells takes 0.3 ms instead of 37 ms, so hover and measure snapping keep up on large meshes. `murmel bench` reports `tree.frame` and `surface.boxes`.
- Building the drawn surface fills its buffers and finds its edges on all threads: at 4 M cells the default surface takes 0.3 s instead of 0.6 s, a colour change by cell type 0.34 s instead of 0.53 s, and the exact cut after a clip drag 0.93 s instead of 1.28 s. The picture is the same, bit for bit. `murmel bench` reports the phases of every surface stage.
- Clipped surfaces are built on all threads: at 4 M cells a crinkle cut takes 0.42 s instead of 0.73 s and a flat cut 0.66 s instead of 1.29 s, so the exact cut after a clip drag follows sooner. The picture is the same, bit for bit.
- Feature edges (render mode 4, and the outline of the mesh while slices or iso-surfaces show) are found on all threads: at 4 M cells that surface takes 0.44 s instead of 0.65 s. The edges found are the same.
- A flat clip cut is built on all threads, except the numbering of its cut points: at 4 M cells the cut surface takes 0.51 s instead of 0.61 s on 4 threads, and divides further on more. The cut looks exactly as before.
- `murmel bench run` times the field stages too: colouring by a field the first time and again, a change of the colour range, a slice and a step of its drag, an iso-surface and a step of its value, and arrows on the slice, with the phases inside them (the field's topology, gradients and node values; the section, the outlines, the iso-surface, the vector). Every mesh gets two cell fields for it, a scalar and a swirling vector. `--no-fields` leaves them out.
- Slices and iso-surfaces are cut on all threads and test only the cells near them: the cells sit in bins of a regular grid (made once per mesh), a slice tests the cells of the bins it passes and an iso value those of the bins whose values can reach it. At 1 M cells a step of a slice drag takes 0.42 s instead of 1.06 s, and a step of an iso value 0.97 s instead of 2.9 s. What is drawn is the same, bit for bit.
- Colouring by a field the first time, and arrows the first time, take about half and a third of the time: the field's topology is made on all threads, a vector's component is made alone (not with the other two), its magnitude in one pass with them, and the arrows read their largest magnitude from the cells.
- Moving a slice, changing an iso value or the arrows now builds only those again, not the mesh's own faces, and the renderer uploads only them (a slice step on 1 M cells: 421 to 230 ms).
- `murmel bench run` lists the steps of linking the faces (`topology.buckets`, `topology.twins`, `topology.number`, `topology.flip`, `topology.distinct`, `topology.boundary`, `topology.rest`) and reports the peak memory on macOS as well as Linux.

### Agents, sessions and export

- An MCP server for agents (UI spec V1.0): `murmel mcp --read-root DIR --write-root DIR` (or `--root DIR`, or the program `murmel-mcp`) offers every tool of the registry by its dotted id over stdio (MCP 2025-11-25, also 2025-06-18), the same tools the window and `murmel call` use. One headless session lasts the whole connection, so the mesh, camera, display, clip plane, selection and undo journal carry from call to call. See docs/mcp.md for the setup in Claude Code and Claude Desktop.
- `view.screenshot` over MCP returns the PNG as an image the agent sees; `path` may be left out, and the server writes `screenshots/shot-NNNN.png` below the first write root.
- Paths in tool inputs are confined: reads below a read or write root, writes below a write root, links followed, relative paths from the first write root. New diagnostic codes MCP001 (outside the roots) and MCP002 (path does not resolve). The settings tools change the MCP session only and never write the person's config files.
- The tool catalogue (`system.commands`) lists the input fields each tool reads as paths (`reads`), beside the files it writes (`outputs`).
- Agents can drive the open window: `murmel mcp --live --root DIR` runs the same MCP server with the same roots check, but each call runs in your open MurmelCraft window. You watch the agent work, its steps are undo steps (Cmd + Z or Ctrl + Z), and screenshots come back at the viewport's size. See docs/mcp.md, "Drive the open window".
- While an agent is connected, the status bar says "Agent connected" with a Stop button. Settings > Agents has the switch "Let agents drive this window" (on by default, saved in settings.toml) and shows the socket the window listens on. The window listens on a socket only your user account can open (macOS and Linux).
- Session files: Cmd + S or Ctrl + S saves what you see as a `.murmel` file. That covers the mesh, camera, colouring, quality threshold, hidden and isolated items, selection, item colours, clip plane, mesh colours and view cube placement. Cmd + Shift + S or Ctrl + Shift + S saves it under a new name.
- Opening a `.murmel` file (Cmd + O or Ctrl + O, the palette's "Load session…", drag and drop, or `murmelcraft view.murmel`) brings the view back.
- The mesh is found relative to the session file first, so a case folder can move.
- A mesh written again since the save, or items it no longer has, give an amber warning in the status bar, and the rest still loads.
- The saved palette and view cube apply to that session only; your settings are not changed.
- The same works from the CLI and MCP (`session.save`, `session.load`). Over MCP, the mesh a session file names must lie within the server's roots. See docs/sessions.md.
- Saved views: Cmd + B or Ctrl + B saves the current camera as a named view ("View 1", "View 2" …) under "Saved views" in the model tree. Click a view to fly there, double-click to rename it; its context menu also updates it to the current camera or deletes it. V and Shift + V step through the saved views.
- Saved views are undo steps and go into session files (`.murmel` format 1.1; 1.0 files still load). Opening another mesh starts with none.
- Colour by cell zone: the toolbar's "Colour by" and the palette have "Cell zone", which gives each OpenFOAM `cellZone` (or VTU region) its own colour; a zone's context menu in the tree has "Colour by cell zone", and a colour set on a zone wins.
- The tree's "Zones" group is now called "Cell zones".
- The same works from the CLI and MCP: `views.save`, `views.go`, `views.rename`, `views.delete`, `views.list`, and `display.color_by` with `by: zone`.
- Your defaults: right-click a value in the Properties panel (such as Arrows across), an item in the model tree (arrows, slices, iso-surfaces, streamlines, clip planes, regions), the colour bar's settings or the toolbar's render mode and projection, and choose "Save … as your default". New items of that kind start from it, a field shown for the first time takes your field colouring, and the window starts in your view; items already open keep their values. Settings lists every default with a Forget button, and "Forget them all" goes back to the built-in values. The defaults are kept in `settings.toml` (`[defaults]`).
- `settings.set_default` keeps values as defaults: given directly (`kind` with `values`), taken from an item (`item` with `keys`, or all its values), or from the view or a field's style. `settings.reset_default` forgets one value, a kind or all. `settings.get` lists the defaults and which values each kind can keep. The palette has four Defaults commands: save the selected item's settings, start with this view, colour new fields like the field shown, and forget them all.
- Only an item's look, density, count and modes can be defaults, never where it is or which field it shows; a value saved at its built-in value forgets the default.
- The translations (the Fluent bundle of `assets/i18n/en/murmel.ftl`) now live
  in the engine crate, so tools can translate the legends of exported pictures.
  Nothing changes for users.
- The colour legend now comes from one model in the engine (`murmel_engine::legend`),
  which exported pictures will draw too. Ramp legends get nice tick values
  (1, 2 or 5 times a power of ten). The window's legend looks the same as before.
- Export pictures for reports and posters: File, "Export image…" (Ctrl + Shift + E)
  and the tool `export.image` write a PNG of the view at any size up to 8192 pixels
  or a scale of the viewport, with lines, legend and text scaled to match, the
  colour legend and the axis triad each optional, a transparent background and
  the dpi for print. See docs/export.md.
- Movies: `export.movie` and the "Export movie…" window (Ctrl + Shift + M)
  make the camera turn about its target, sweep a clip plane through the
  mesh, or fly through saved views (easing into each, with an optional
  hold), with the look of exported pictures (size, scale, legend, axes,
  lines). Written as an MP4 (H.264, by the ffmpeg installed on the
  machine), a looping GIF or PNG frames. The window makes the movie in the
  background with a progress bar and Cancel; an agent's movie over the live
  bridge runs the same way. New codes EXPORT002 to EXPORT007.
- File ▸ Print… (Ctrl + P) puts the view on a page and opens the system's print dialog (Preview's
  on macOS); File ▸ Export ▸ Export PDF page… writes the same page as a PDF, and File ▸ Page setup…
  chooses paper (A4, A3, Letter), orientation, margins, resolution, colours (light by default) and
  the header with the title, the date and the file. The page is kept in `[page]` of settings.toml;
  agents use export.pdf and settings.set_page. The PDF writer is MurmelCraft's own.

### README, docs, tests and CI

- The README opens with a slideshow of the window: eight screenshots of a FoehnCraft result on KoflCraft's Manifold mesh that change every four seconds. The same pictures, with captions, are in docs/gallery.md.
- tools/readme-tour makes the slideshow again from any result, on Linux without a screen.
- The README lists what works on main today (model tree, picking, quality colouring, view cube, clip planes with handles, regions, measuring and probes, undo, sessions, large meshes, the live MCP bridge) instead of the old V0.1 status and its "Not yet" list.
- The README slideshow and its gallery page are taken off until each slide is approved; the recipe in tools/readme-tour stays.
- The README slideshow recipe (tools/readme-tour) renders frames at twice the width they are shown (1760 x 1100, WebP q82) and keeps the stills as lossless PNG, so text stays sharp on Retina screens.
- The README slideshow is back near the top with the five approved slides (mesh, cell types under a clip plane, region of interest, measurements and a probe, light-theme pressure), sharp on Retina screens; its stills are lossless PNG. Only slides named in tools/readme-tour/approved.txt are published.
- The README slideshow has two new slides: streamline tubes from the inlet coloured by speed, and three speed slices with a smooth vorticity iso-surface. The arrows shot in tools/readme-tour now draws equal-length arrows on a speed slice, and the vorticity shots use MurmelCraft's own least-squares vorticity, which gives a much smoother iso-surface than the solver's.
- Window tests now click the spray parcels' tree row, eye, size box and
  menus, the arrows' own colour bar menu, and the quality legend's
  threshold, so a control that stops calling its tool fails in CI.
- The fast CI run takes a fraction of the time: cargo-nextest runs every test binary at once, the mesh and engine crates build with `opt-level = 1` for the tests (locally too), CI builds without debug info, and the Mesa packages come from a cache. It still runs the same checks and tests.
- F6 now reaches the player bar while a series shows its first step; it did nothing there, because the disabled "First step" button was the one it tried to focus.
- A post-processing guide ([docs/post-processing.md](docs/post-processing.md)): fields, slices,
  iso-surfaces, arrows, streamlines, derived fields, the calculator,
  probes, time series, spray parcels and charts, regions, export and
  sessions, each step with where to click and the tool it calls. A test
  runs its example script.
