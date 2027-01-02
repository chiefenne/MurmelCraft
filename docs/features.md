# What works today

The full list of what MurmelCraft does on `main` now. The
[README](../README.md#what-works-today) has the short version; the
[gallery](gallery.md) shows the window with pictures, and the
[example chats](chats.md) show an AI assistant using the same tools. The
[guide](guide.md) says which tool fits which job and which features work
together (combination matrices, workflows, a command card).

Everything below is in release 1.1.0 (tag `v1.1.0`) or on `main` since
then: the V1.0 milestone of the UI spec is done. [CHANGELOG.md](../CHANGELOG.md) lists every change, and
[changelog.d](../changelog.d) the changes since the release. Every action
below is a tool of the registry ([tools.md](tools.md)), the same for the
window, `murmel` and the MCP server.

- Opens KoflCraft's `foehncraft.vtu` and `foehncraft.vtkhdf` (VTK polyhedra,
  boundary polygons, zone and patch names and roles) and the
  `mesh-evidence.json` beside them.
- Opens FoehnCraft results (`fields.vtkhdf`, read by our own HDF5 reader)
  and the cell or point data of a `.vtu`, and colours the mesh by a field
  (`display.color_by` with `field`, `field.style`): flat (one colour per
  cell), smooth (node values rebuilt from the cells' gradients, so a
  linear field stays exactly linear) or banded, contour lines
  on or off with their own count, nine colour maps (Rainbow
  Desaturated by default, the same as in FoehnCraft and KoflCraft,
  Inferno second, Rainbow Uniform for ranges symmetric about zero), each reversible, and a
  colour bar with its settings menu. Properties and probes show the
  values.
- Units of the values shown: temperatures in °C, everything else in the
  file's (SI) unit until you choose another on the colour bar's menu
  (`display.set_unit`) or as your default in Settings ▸ Units
  (`settings.set_units`): 16 quantities from pressure to heat flux. Files,
  CSV and tool results stay in SI.
- Settings outlive a version: the first start of another one asks whether
  to keep them or start from the built-in ones, with a copy of the old
  files either way (`settings.carry_over`).
- File ▸ Open takes the files of our three tools (KoflCraft meshes,
  FoehnCraft results, MurmelCraft sessions and blocked meshes) and names
  the tool that wrote each one. Files of other tools come in through
  Import, a toolbar button whose one dialog lists every format and greys
  out the rest (File ▸ Import has one entry per format too): OpenFOAM meshes (a case, `constant` or `polyMesh` folder,
  or a `.foam` file in the case; ascii, binary and gzip files,
  `cellZones`, KoflCraft's `export … openfoam` too, whose evidence is
  checked file by file), Fluent meshes (`.msh`, ASCII or binary, 3D,
  polyhedra too: the files FoehnCraft reads, face zones as patches, cell
  zones as zones) and VTK files (`.vtu`, `.vtkhdf`) written by ParaView,
  VTK or others. All are tagged "imported".
- Slices and iso-surfaces of the results (`slice.set`, `slice.rotate`,
  `iso.set`): slices placed and moved like clip planes (handles, X/Y/Z,
  typed origin and normal), single or as a series with count and
  spacing, in the mesh's field style; iso-surfaces at one value each
  (typed, or clicked on the colour bar), solid or coloured by the field
  shown, by marching tetrahedra, smooth: values between cells come from
  least-squares cell gradients and the shading follows the field's
  slope. The geometry turns see-through (25 %, order-independent
  transparency) when the first results show, its faces or faint outline
  one click away (Alt + T); every result has an opacity of its own
  (`display.opacity`); the geometry's own eye (G) hides it while the
  results stay (`geometry.set`), the model tree keeping the geometry and
  the results in groups of their own.
- Surface values (`surface.set`, Alt + U): the field shown on every
  boundary patch, or the ones you tick, drawn whatever the geometry's
  look, with the file's own wall values (wall temperature, y+, wall
  shear, heat flux) where FoehnCraft wrote them.
- More geometries (`geometry.add`, Shift + G): up to 16 STL, STEP or
  surface files or other meshes drawn beside the case for display only,
  several picked at once, each with its own eye, look, opacity and
  colour, cut by the clip planes and kept in sessions.
- An inside colour (`display.sides`): STL and STEP geometries are grey
  from outside and red from inside, so an open or cut one reads at a
  glance and faces wound the wrong way stand out; the faces of a volume
  mesh too when switched on, their inside taken from the cells. Both
  colours, one item's own, swapped sides and the switches are yours to
  set and to keep as defaults.
- The surface of a volume mesh (`geometry.surface`, Shift + T): its outer
  faces as one surface in the mesh's place, grey outside and red inside,
  hollow where a clip plane cuts it, as if its STL were loaded; with or
  without what stands inside the mesh, no lines, feature lines or mesh
  lines, one colour or the patches', its own look, opacity and material,
  beside any STL and STEP geometries. A view default opens every mesh
  that way.
- Clip targets and cutouts (`clip.set` `targets`, `cutout.set`, Alt + O):
  each clip plane cuts everything, the geometries, the results or the
  items you tick; a box, sphere or cylinder cutout takes the geometry
  away (or, inverted, all but its inside) so you look into the domain
  onto the slices, cut open on the GPU so moving it is instant.
- Datum surfaces (`datum.set`, Alt + D): the field shown on a box,
  sphere or cylinder, cut through the cells as slices are, or on an
  added geometry (a sensor or a car body inside the domain).
- The liquid of a two-phase result (`liquid.set`, Alt + W) as one closed
  surface that keeps its volume, down to threads and drops one cell thick,
  on any cell shape; its volume, pieces and bubbles stated, and liquid
  thinner than the cells told apart on request ([liquid.md](liquid.md)).
- Flames, smoke and fog from the fields of a result (`gas.set`, Alt + G):
  fire in the colour of its temperature by Planck's law, a glow in a colour
  of your own, smoke and fog that take and scatter light; in the window and
  ray traced, where flames light what stands round them
  ([ray-tracing.md](ray-tracing.md#flames-smoke-and-fog)).
- Schlieren and shadowgraph (`schlieren.set`, Alt + K): a compressible
  result as a schlieren system sees it, on the walls, slices and 2-D
  results: exponential (Quirk and Karni), knife edge at any angle, colour
  schlieren with a colour wheel, or shadowgraph, from the density by
  Gladstone–Dale (with FoehnCraft's species), else the temperature or a
  scalar you name; the sensitivity scaled to the 99th percentile of the
  gradient, savable as your default.
- Vector arrows (`arrows.set`, Alt + V): shaded 3D arrows of the velocity
  (or another vector field) on every slice, on an even grid of 40 across
  each slice (a density setting), and on the mesh surface on request; as
  long as the magnitude with a floor so slow flow still shows, strictly
  as long as the magnitude, or all the same length (with a length
  factor); the full vector or only its part in the slice; coloured by
  their own magnitude with their own colour bar, by the field shown, or
  solid.
- Streamlines (`stream.set`, Alt + L): up to 8 sets traced through the
  cells (fourth-order Runge-Kutta) from seeds on a line, in a ball, on a
  patch or on a plane, placed by drag handles that snap to the mesh or
  by typed points; downstream, upstream or both ways, stopping where the
  flow leaves the mesh, slows below 0.1 % of its top speed or reaches a
  length limit; thin lines, or shaded tubes with a radius setting and
  arrowheads on request; a solid colour, or any field with its own
  colour bar beside the mesh's, in exported pictures too.
- A ride along a streamline (`ride.*`, Shift + F): the view flies through
  the mesh along a line of a set or through any point clicked, from
  behind or from the nose, with a level horizon or leaning into the
  bends, as fast as the flow or at an even pace; it stops where you say
  and shows the views you kept there or turns once all round, and you
  look around yourself at any time; a jet, a propeller plane, a paper
  plane, a dart, a submarine or an STL or STEP file of your own flies in
  front (`ride.object`), sized to the passage; a readout tells the
  speed, the distance and a field's value on the way, and the whole ride
  with its stops becomes a movie ([how](streamline-ride.md)).
- A flight path of your own (`route.*`, Alt + F) for the same ride: points
  clicked on slices, openings and walls, added where the view is looked at
  from or typed, with a smooth curve through them, open or a closed loop;
  points are dragged, added between and removed in the view, and the
  places where the path goes through a wall are marked. Ready-made shapes
  (`route.shape`): a line from opening to opening or along an axis, a
  circle or a spiral round the model, with one place kept in the middle of
  the view all the way. From a file (`route.load`, `route.save`): a list
  of points or a curve drawn in CAD (STEP), so the same flight goes
  through one design after another. Recorded (`route.record`, Shift + R):
  fly the view yourself by mouse or SpaceMouse; the way is smoothed, and
  the ride looks where you looked.
- Spray parcels (`parcels.open`, `parcels.set`): the droplets of a
  FoehnCraft spray (`spray/parcels_<step>.vtkhdf`, or any VTKHDF PolyData
  of points) shown with the mesh and its fields as small shaded spheres,
  all the same size or sized by droplet diameter, coloured by any parcel
  field (diameter, a velocity component, age, …) with their own colour
  bar, map and range, or in one solid colour; filtered by a diameter
  range, an injector and the clip planes; a row in the model tree with
  eye and settings, kept in session files.

  [Picture in the gallery](gallery/particles.md#spray-parcels)

- SPH particles (`particles.open`, `particles.set`): the particles of a
  smoothed particle hydrodynamics run (FoehnCraft's
  `sph/particles_<step>.vtkhdf`), millions of them as shaded spheres of
  the particle spacing, with or without a mesh. Coloured by any field
  with their own colour bar; the fluid, the walls or all, one body, a
  slab between two planes; one fluid of several; or the liquid as one smooth
  surface that keeps the particles' volume ([how](liquid.md)), and a section through it with the values between the
  particles; the clip planes of a coupled run's mesh cut
  them too. They play as a time series, become movies and are kept in
  session files.

  [Picture in the gallery](gallery/particles.md#sph-particles)

- Time series (`series.open`, `series.go`, `series.play`): the steps of
  one run, from FoehnCraft's `series.json` or an output folder of
  `fields_<step>.vtkhdf`, `spray/parcels_<step>.vtkhdf` and
  `sph/particles_<step>.vtkhdf`. Each step
  shows its fields and parcels with the slices, colouring, parcel
  settings and camera kept; a player bar below the view (first, back,
  play or pause, on, last, a step slider, speed and loop; Space, comma
  and full stop) and the time in the status bar; `export.movie` with
  motion `series` makes a movie of the steps; session files keep the
  series and the step.

  [Picture in the gallery](gallery/movies.md#spray-series)

- Injector devices (`devices.open`, `devices.set`): FoehnCraft's
  `spray/devices.vtu`, the injector a run places (its tip as a shaded
  surface, a line along each hole, the outline of each injector's cone),
  drawn under the parcels. `series.open` opens the devices `series.json`
  lists under `static.devices` and keeps them at every step; the tip, the
  hole axes and the cones show and hide apart; kept in session files.

  [Picture in the gallery](gallery/particles.md#spray-device)

- Charts and statistics of a run (`charts.open`, `charts.show`,
  `charts.data`, `charts.export`, `stats.at`): FoehnCraft's `datums.csv`,
  `spray.csv` and size histograms `spray_hist_<datum>.csv`, read without
  the solver. Time-series charts of the liquid mass flow through the
  datums, the liquid through them so far, the spray penetration per
  injector, the Sauter diameter D32 through each datum and in the flow,
  or any columns of one unit; the droplet size histogram of a datum by
  mass or by number, up to the step or of its interval. A panel below
  the view draws the chart with a cursor at the player's step and the
  statistics at that step beside it: the spray's mass book, penetration,
  and per datum the liquid through it, its rate, D10, D32, Dv50 and
  Dv10/Dv90 from the bins. `series.open` opens the charts of its folder;
  `charts.export` writes any chart as PNG or SVG; six series hues of our
  own, checked for colour-vision deficiencies.

  [Picture in the gallery](gallery/particles.md#spray-charts)

- Derived fields (`field.derive`, the Derived fields window): vorticity,
  Q criterion, λ₂, total pressure and pressure coefficient computed from
  the result's velocity and pressure (the velocity gradient by least
  squares in each cell), with FoehnCraft's names and units. They join the
  file's fields for colouring, slices, iso-surfaces, arrows and
  streamlines, and sessions save how each was made. The reference values
  come from FoehnCraft's case beside the result, else your defaults.
  FoehnCraft's own fields (y⁺, wall shear stress, u_τ, the turbulence
  features, …) are computed by the `foehn` installed on the machine
  (`field.foehn_derive`, in the background with Cancel) and read in as the
  next step of the same result.
- Field calculator (`field.calculate`, the Derived fields window's Your
  formulas tab, palette "Field calculator…"): your own formulas of the
  result's fields, such as `mag(velocity)`, `p - 101325`,
  `dot(U, curl(U))` or `if(x > 0, p, 0)`: arithmetic, components (`U.x`),
  vectors, the coordinates, 27 functions, and `grad`, `curl` and `div`
  by the same least-squares gradients. Keep a formula to have it for
  every result (settings.toml); a field made from another is computed
  again when that one changes.
- Shaded with edges, shaded, wireframe or feature edges (keys 1 to 4);
  colours by patch (the default), patch role, cell type, cell zone or
  cell quality (non-orthogonality over the interior faces as in
  OpenFOAM's checkMesh, skewness, volume ratio, face count) with a
  histogram and a threshold that shows only the worst cells, or one
  solid colour (green by default). Every colour is configurable, dark
  and light themes switch live.
- Patch colours on every mesh: a click on a patch's swatch in the model
  tree switches its colour off (handy for large walls) and on again, a
  double-click opens the colour picker, and Colour off for all walls is
  one menu entry (`display.color_switch`). Each patch keeps its colour by
  name across restarts, so the patches named on an STL keep their
  colours on the volume mesh KoflCraft makes of it
  ([help page](../assets/help/en/patch-colors.md)).
- Your defaults: right-click a value or an item (arrows, slices,
  iso-surfaces, streamlines, clip planes, regions, field colouring, the
  render mode and projection, the reference values of derived fields) to
  save it as your default
  (`settings.set_default`); new items start from it, items already open
  keep theirs, and Settings lists each default with a Forget button.
- Model tree (T): the mesh with its evidence badge, cell zones, cell
  types, patches with their colour swatches, saved views (Ctrl + B), clip planes, slices,
  iso-surfaces, arrows, streamlines, regions, measurements and probes,
  each with an
  eye, a context menu and double click to fit; H hides, I isolates.
- Picking of cells and faces and a Properties panel for the mesh,
  any item, a cell, a face or a probe, with the field values of results.
  The panel is hidden until you click the i button in the toolbar (or
  press P).
- Orbit about the point under the cursor, pan, zoom to the cursor, zoom
  to box (rubber band: W or the toolbar, then drag), fit, home, the three projection modes (default: perspective with orthographic
  faces), cursor coordinates, and a view cube with all 26 views and roll
  arrows, placed in any corner, floating, hidden or shown on approach.
- Up to 8 clip planes, crinkle (whole cells) or flat (cut cells), moved
  by drag handles (slide arrow and tilt arcs), X/Y/Z, keys or typed
  values; on large meshes the GPU cuts at once while dragging and the
  exact cut follows.
- Regions of interest (Alt + R): a box, sphere, slab, cell zone, layers
  along a patch or picked cells, whole cells or cut flat; only their cells
  are shown and computed. On a mesh beyond the memory budget, open as an
  overview, a box, sphere or slab reads the cells of the blocks it
  touches.
- Measuring (M) with snapping to nodes, edge midpoints and face or cell
  centres (distances and angles), and probes (Shift + P) that read every
  field at a point; both stay in the tree.
- Undo and redo of the camera and the display (Ctrl + Z, Ctrl + Shift + Z),
  a search (S or Ctrl + K) that finds every command, tree item, setting
  and help page and runs typed commands like `slice z 0.3`, and a
  shortcut sheet (Ctrl + /,
  [keys.md](keys.md)).
- Session files (`.murmel`, Ctrl + S): mesh, camera, display, clip planes,
  saved views, regions, measurements ([sessions.md](sessions.md)).
- Large meshes: files read, surfaces built and edges found on all threads,
  files checked with BLAKE3 after the mesh shows, edges hidden while orbiting only
  when frames get slow ([performance.md](performance.md),
  `murmel bench`). A blocked VTKHDF file that needs more than the memory
  budget (half the computer's memory unless set in Settings) opens as an
  overview: its boundary with the cell fields on it, without reading the
  cells, and slices, iso-surfaces and arrows across the whole volume on a
  preview grid of the cell fields at once, the exact slices and
  iso-surfaces then cut through the blocks of the file in the
  background, with the boxes of its blocks on request; a probe there
  reads the block holding it and gives the whole mesh's values, and
  streamlines are traced through the blocks they reach. A large `.vtu` or OpenFOAM mesh is offered for conversion
  once to a blocked copy beside it
  ([blocked-vtkhdf.md](blocked-vtkhdf.md)).
- STEP models (File, Import, "STEP model…"): bodies as patches with their
  CAD names and colours, the CAD faces cut at a coarse, normal or fine
  resolution or your own values, the same triangles as in KoflCraft;
  patches stay on their faces when the resolution changes.
- The flow space of a CAD part drawn as metal: its openings found by
  themselves or marked with a click on an edge, closed, extended by
  straight ducts, holes left open shown, and the space behind them as the
  model; kept in a readable file (`.flow.toml`) beside the STEP file that
  KoflCraft meshes from. Of an assembly the parts are taken together: each
  fluid (the water side and the air side of a heat exchanger) is a space
  with its own name, every gap between two parts is listed to close or to
  keep, and each part keeps its name, kind and material.
- The Blocking editor (Prepare, "New blocking…" and "Open blocking…",
  `block.*`): a block topology of KoflCraft's block mesher built by hand
  inside its wall. Corners snap and tie to the wall and its sharp lines;
  blocks are made of eight corners, by sweeping a duct's section, by
  extruding a face or by connecting two faces, and split along a chain;
  KoflCraft's own check runs after every edit, and the editor has its own
  undo ([guide](blocking-tutorial.md)). The 2D blocks of a section
  (`blocks.json`) open flat, with their cells and numbers: drag a corner,
  set the cells of a block, split a block or its whole row by a right
  click, delete one, undo, save.
- Porous structures (Geometry, "Porous structure", `porous.*`): TPMS
  lattices (nine types or your own formula) and honeycombs of straight
  channels, drawn live on the GPU from KoflCraft's own field; walls and
  cells that change across the part, by curves you drag or by formulas
  (`porous.grade`); put into an STL or STEP housing and joined to its
  wall, with ports and seals for two fluids; saved for KoflCraft, or as an
  exact surface.
- Shows a ring while work goes on beside the window: beside the pointer,
  large in the empty view while a mesh opens, and in the chat; closed as
  far as the real progress where that is known, red when the work failed
  or was cancelled. Or a beer glass, which fills, gets a crown of foam,
  and empties in red: Settings ▸ Busy indicator (`settings.set_busy`).
- Tips and tricks: one trick when the window starts empty, and in the Help
  menu; `settings.set_help` turns the one at the start off.
- Runs slow actions on a large mesh (streamlines, iso-surfaces, derived
  fields, colouring, undo and more) beside the window, one after the other
  in the order asked, each with Cancel; the view turns meanwhile.
- Render settings (View, "Render settings…", `render.set`,
  `render.material`): materials for every surface (twenty presets or
  your own), among them water, oil and glass that bend what lies behind them
  ([how](liquid.md#the-look-water-oil-and-glass)), studio, soft box and outdoor light or a sky of
  your own from a `.hdr` panorama, a sun with shadows,
  ambient occlusion, smooth shading, a floor, and scenery from STL or STEP
  files round the model.
- STL surfaces (File, Import, "STL surface…"): ASCII and binary, in
  millimetres unless you say another unit (`prepare.set_unit`), named
  solids as patches, checks for holes, winding and volume as warnings;
  MurmelCraft's surface file of a surface and its patches (`.vtkhdf`,
  [surface-file.md](surface-file.md)) opens with Open.
- Naming the boundary patches of an STL before KoflCraft meshes it
  (the Patches step of Prepare for meshing, Shift + B): the face under the pointer
  is outlined with its patch, a click shows what it takes and opens a
  name popup (a name such as `inlet` or `wall_2` sets the role). Five
  pick tools: Flat takes the flat face around the click, Smooth grows
  across every edge flatter than an edge angle (30° by default), so one
  click takes a whole pipe wall and stops at its rims, Normal takes the
  connected faces facing the same way, Box the faces in a dragged
  rectangle and Brush the faces along a stroke. The Patches step renames,
  sets roles, merges, clears, undoes and redoes, makes all the rest walls (Auto), and saves
  the surface file or an STL with one named solid per patch and the
  KoflCraft patch map; every step is a `patch.*` tool
  ([patches.md](patches.md)).

  [Picture in the gallery](gallery/cad.md#patch-picking)

- What the solver takes as solid (`solid.set`, in the Heal step of Prepare
  for meshing): a plane through an STL, also a broken one, with solid, open
  and doubtful places, or the signed distance to the wall with contour
  lines, by the code FoehnCraft uses; made again after every repair.
- Mouse presets (three-button, Apple, Fusion, ParaView). Every mouse
  binding and every keyboard shortcut can be changed in the Shortcuts
  window (record a key by pressing it; a key that is taken warns with
  Replace or Cancel), through `settings.set_keys` and
  `settings.set_bindings`, or by hand in settings.toml (`[keys]`) and
  `navigation.toml`. A built-in key a later version adds joins your saved
  list when no other command has it.
- A 3Dconnexion SpaceMouse moves the model the way you push the cap
  (object mode; camera mode moves the eye), one undo step per gesture.
  As with the mouse, it turns about the point under the cursor and
  zooms towards it (or about the centre, a setting). Speeds, dead zone,
  dominant axis and each axis's switch, direction and speed are in
  Settings, SpaceMouse settings… (`settings.set_spacemouse`), with the
  live axes; the side buttons are keys of the shortcut table
  (`SpaceMouse1` Home view, `SpaceMouse2` Fit view) with a command
  picker each. macOS for now, through the installed 3Dconnexion driver
  ([spacemouse.md](spacemouse.md)).

  [Picture in the gallery](gallery/window.md#spacemouse)

- Title bar, toolbar, viewport with view note and axis triad, status bar.
- Headless screenshots with `murmel call view.screenshot`, checked by
  render tests in CI.
- Picture export for reports and posters (`export.image`, File, "Export
  image…", Ctrl + Shift + E): any size up to 32768 pixels or a scale of the
  viewport, lines and legend scaled to match, colour legend and axis triad
  each optional, transparent background, dpi for print
  ([export.md](export.md)).
- Ray-traced pictures (`export.image` `ray_traced`, *Ray traced* in the
  Export image window): light from all sides, soft shadows, true
  reflections, and water, oil and glass however many lie behind one
  another; results keep the colours of their legend. Made beside the
  window with progress and Stop. Movies too: a stopped one goes on where
  it stopped ([ray-tracing.md](ray-tracing.md)).
- Movies (`export.movie`, "Export movie…", Ctrl + Shift + M): the camera
  turning around, a clip plane sweeping through the mesh, a flight
  through saved views, the steps of a time series, or a ride along a
  streamline with its stops, as an MP4 (with the ffmpeg installed on the
  machine), a GIF or PNG frames, made in the background with a progress
  bar and Cancel.
- A chat in the window (Shift + S, Window ▸ Chat, [chat.md](chat.md)):
  type what you want done and an assistant does it with these tools,
  each call one row that opens on a click. Looks and new files in the
  project's `exports/`, `meshes/` or `runs/` run; overwriting, closing,
  settings and long jobs ask on a card; outside the project is refused
  (`murmel-agents.toml`). Assistants: the offline *Typed commands*
  (the search's short commands), Claude Code and OpenAI Codex on this
  computer with your own sign-in, local
  models (Ollama, LM Studio, any compatible server), and the Claude API
  or the OpenAI API with your key in the system's keychain, with tokens,
  cost and an optional cost cap. The same chat drives KoflCraft and
  FoehnCraft through their MCP servers, builds and runs in the
  background with progress and Stop. Chats are kept in the session.
  The assistant can search the web, write text files and cases in the
  project, and run Python scripts with your own Python, fenced in and
  shown on a card first; long runs leave the chat free.
- *Ratsch*, the same chat in a small window of its own (`ratsch`,
  [chat.md](chat.md#ratsch-the-standalone-chat-window)), with the logos of
  all three programs: it drives the open MurmelCraft window (or
  MurmelCraft headless), KoflCraft and FoehnCraft, by the same rules.
- An MCP server for agents (`murmel mcp`, [mcp.md](mcp.md)): every
  tool of the registry on one headless session, paths confined to read and
  write roots, screenshots returned as images; with `--live` the agent
  drives the open window instead, its steps undoable, with a Stop button.
- Keyboard and screen-reader use ([accessibility.md](accessibility.md)):
  F6 between the regions, a visible focus ring, AccessKit names for every
  pane and control, palettes checked for WCAG AA contrast.
- Run monitor (Shift + L, File ▸ Open run…, `runs.*`): FoehnCraft runs
  plotted without a mesh, from the residual, history, force and monitor
  tables (CSV with a readable TOML header) or `flow.log`. Up to six runs
  compared with legends, up to four plots stacked, lines on a left or
  right y axis with log scale each, x by iteration, step or time, drag to
  zoom, running files followed every second, export as PNG, SVG or CSV.
