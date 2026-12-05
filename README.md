<p align="center"><img src="assets/logo/murmelcraft-256.png" width="128" alt="MurmelCraft logo: an engraved marmot on a magenta rounded square"></p>

# MurmelCraft

The shared desktop viewer of [KoflCraft](https://github.com/chiefenne/KoflCraft)
(polyhedral CFD mesher) and [FoehnCraft](https://github.com/chiefenne/Foehncraft)
(CFD solver), named after the Murmeltier, the Alpine lookout. Rust, egui and
eframe on wgpu; one engine with thin front ends, every action a registered
tool that the window, the command line and the MCP server share.

<p align="center">
  <a href="assets/readme/tour"><img src="assets/readme/tour.webp" width="880" alt="A slideshow of the MurmelCraft window, seven slides that change every four seconds, on a FoehnCraft result for KoflCraft's Manifold mesh: the mesh shaded with edges; cell types under a flat clip plane with its drag handles; streamline tubes from the inlet coloured by speed; three speed slices through the box with a smooth vorticity iso-surface; a sphere region of interest cut flat and coloured cell by cell by speed; wall shear stress with two measurements and a probe; banded pressure with contour lines in the light theme"></a>
</p>

<sub>Screenshots of the window: a laminar FoehnCraft run (Re = 167) on
KoflCraft's Manifold mesh, 229,615 polyhedra and prisms. The slides are
also [full-size stills](assets/readme/tour); how they were made is in
[tools/readme-tour](tools/readme-tour/README.md).</sub>

[![CI](https://github.com/chiefenne/MurmelCraft/actions/workflows/ci.yml/badge.svg)](https://github.com/chiefenne/MurmelCraft/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/chiefenne/MurmelCraft)](https://github.com/chiefenne/MurmelCraft/releases)
[![Rust 1.98+](https://img.shields.io/badge/rust-1.98%2B-orange.svg)](#install)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

## Ask in a chat

> *"Open the FoehnCraft result of the Manifold and show me how the air
> moves through the box. Is there a recirculation?"*

An AI assistant connected to MurmelCraft's MCP server (`murmel mcp`)
opened the result, cut it through the middle, coloured it by speed, put
arrows on the cut and probed two points, then answered: *"Yes, two. The
bend delivers a jet that crosses the box and reaches the far wall; there
it splits and turns back along both sides at about 0.01 m/s, a fifth of
the inlet speed."* Eleven tool calls, the same ones the window's buttons
make; nobody clicked.

<p align="center">
  <a href="docs/chats.md#2-where-does-the-air-go"><img src="assets/readme/chats/manifold-box-flow.jpg" width="800" alt="Top view of the Manifold cut through its middle, coloured by speed with white arrows: the air comes up the inlet pipe, turns through the bend, crosses the box as a jet to the far wall and turns back along both sides to the outlet pipe"></a>
</p>

<sub>FoehnCraft's laminar run (Re = 167) on KoflCraft's Manifold mesh,
137,682 polyhedra. Four recorded chats, with every call and what came
back: check a mesh, see the flow, read the pressure drop, pull the blocks
of a block mesh apart, in [docs/chats.md](docs/chats.md). Connect your
own assistant: [below](#connect-an-ai-assistant-claude-chatgpt-others).</sub>

## What works today

Release 0.9.2 (tag `v0.9.2`): the V0.1 to V0.6 milestones of the UI spec
are done and V1.0 is in progress; [CHANGELOG.md](CHANGELOG.md) lists every
change, and [changelog.d](changelog.d) the changes since the release.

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
- File ▸ Open takes the files of our three tools (KoflCraft meshes,
  FoehnCraft results, MurmelCraft sessions and blocked meshes) and names
  the tool that wrote each one. Files of other tools come in through
  File ▸ Import: OpenFOAM meshes (a case, `constant` or `polyMesh` folder,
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
- More geometries (`geometry.add`, Shift + G): an STL, a surface file or
  another mesh drawn beside the case for display only, each with its own
  eye, look, opacity and colour, cut by the clip planes and kept in
  sessions.
- Clip targets and cutouts (`clip.set` `targets`, `cutout.set`, Alt + O):
  each clip plane cuts everything, the geometries, the results or the
  items you tick; a box, sphere or cylinder cutout takes the geometry
  away (or, inverted, all but its inside) so you look into the domain
  onto the slices, cut open on the GPU so moving it is instant.
- Datum surfaces (`datum.set`, Alt + D): the field shown on a box,
  sphere or cylinder, cut through the cells as slices are, or on an
  added geometry (a sensor or a car body inside the domain).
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
- Spray parcels (`parcels.open`, `parcels.set`): the droplets of a
  FoehnCraft spray (`spray/parcels_<step>.vtkhdf`, or any VTKHDF PolyData
  of points) shown with the mesh and its fields as small shaded spheres,
  all the same size or sized by droplet diameter, coloured by any parcel
  field (diameter, a velocity component, age, …) with their own colour
  bar, map and range, or in one solid colour; filtered by a diameter
  range, an injector and the clip planes; a row in the model tree with
  eye and settings, kept in session files.

  <img src="assets/readme/spray-parcels.png" width="700" alt="Droplets of a FoehnCraft spray in a duct, seen from the top: a stream of small spheres enters at the upper left, slows from about 9 to 4 m/s (yellow to dark purple) and bends down towards the lower wall, over a slice of the gas coloured by speed">

- Time series (`series.open`, `series.go`, `series.play`): the steps of
  one run, from FoehnCraft's `series.json` or an output folder of
  `fields_<step>.vtkhdf` and `spray/parcels_<step>.vtkhdf`. Each step
  shows its fields and parcels with the slices, colouring, parcel
  settings and camera kept; a player bar below the view (first, back,
  play or pause, on, last, a step slider, speed and loop; Space, comma
  and full stop) and the time in the status bar; `export.movie` with
  motion `series` makes a movie of the steps; session files keep the
  series and the step.

  <img src="assets/readme/spray-series.gif" width="700" alt="A movie of the FoehnCraft spray in a duct, seen from the top: the stream of droplets grows from the injector at the upper left across the duct towards the lower wall, step by step, over a slice of the gas coloured by speed">

- Injector devices (`devices.open`, `devices.set`): FoehnCraft's
  `spray/devices.vtu`, the injector a run places (its tip as a shaded
  surface, a line along each hole, the outline of each injector's cone),
  drawn under the parcels. `series.open` opens the devices `series.json`
  lists under `static.devices` and keeps them at every step; the tip, the
  hole axes and the cones show and hide apart; kept in session files.

  <img src="assets/readme/spray-device.png" width="700" alt="ECN Spray G at 0.4 ms in MurmelCraft: a grey cylindrical injector tip at the left with the ring of eight holes on its domed end and short blue hole axes; from one hole a plume of droplets runs to the right inside the faint outline of the 22.5 degree sector mesh, yellow and fast near the tip, slowing through orange and red to dark purple at its wide head about 30 mm downstream">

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

  <img src="assets/readme/spray-charts.png" width="700" alt="The MurmelCraft window with a FoehnCraft spray in a duct seen from the top. Below the view, a chart of the liquid mass flow through six datums over time, each line rising as the spray reaches its datum and settling between 2 and 10 g/s, with a pink cursor at step 150; beside it the statistics at step 150: 7.50 g injected, 4.36 g in the flow, 2.25 g left the domain, 890 mg on walls, 1744 parcels, D32 in the flow 79.9 µm, penetration 760 mm">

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
  ([help page](assets/help/en/patch-colors.md)).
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
- Picking of cells and faces and a Properties panel (P) for the mesh,
  any item, a cell, a face or a probe, with the field values of results.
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
  [docs/keys.md](docs/keys.md)).
- Session files (`.murmel`, Ctrl + S): mesh, camera, display, clip planes,
  saved views, regions, measurements ([docs/sessions.md](docs/sessions.md)).
- Large meshes: files read, surfaces built and edges found on all threads,
  files checked with BLAKE3 after the mesh shows, edges hidden while orbiting only
  when frames get slow ([docs/performance.md](docs/performance.md),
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
  ([docs/blocked-vtkhdf.md](docs/blocked-vtkhdf.md)).
- STL surfaces (File, Import, "STL surface…"): ASCII and binary, named
  solids as patches, checks for holes, winding and volume as warnings;
  MurmelCraft's surface file of a surface and its patches (`.vtkhdf`,
  [docs/surface-file.md](docs/surface-file.md)) opens with Open.
- Naming the boundary patches of an STL before KoflCraft meshes it
  (Boundaries ▸ Define patches, Shift + B): the face under the pointer
  is outlined with its patch, a click shows what it takes and opens a
  name popup (a name such as `inlet` or `wall_2` sets the role). Five
  pick tools: Flat takes the flat face around the click, Smooth grows
  across every edge flatter than an edge angle (30° by default), so one
  click takes a whole pipe wall and stops at its rims, Normal takes the
  connected faces facing the same way, Box the faces in a dragged
  rectangle and Brush the faces along a stroke. The patch panel renames,
  sets roles, merges, clears, undoes, makes all the rest walls, and saves
  the surface file or an STL with one named solid per patch and the
  KoflCraft patch map; every step is a `patch.*` tool
  ([docs/patches.md](docs/patches.md)).

  <img src="assets/readme/patch-picking.png" width="800" alt="The MurmelCraft window naming the patches of KoflCraft's Manifold STL: the inlet cap is blue and the outlet named; the Smooth tool has taken the whole inlet pipe wall with its bend in one click, shown in pink and stopping at the inlet cap and at the box; the name popup reads pipe_wall with the role Wall; the patch panel on the right lists the pick tools Flat, Smooth, Normal, Box and Brush, the edge angle of 30 degrees and the patches">

- Mouse presets (three-button, Apple, Fusion, ParaView). Every mouse
  binding and every keyboard shortcut can be changed in the Shortcuts
  window (record a key by pressing it; a key that is taken warns with
  Replace or Cancel), through `settings.set_keys` and
  `settings.set_bindings`, or by hand in settings.toml (`[keys]`) and
  `navigation.toml`.
- A 3Dconnexion SpaceMouse moves the model the way you push the cap
  (object mode; camera mode moves the eye), one undo step per gesture.
  As with the mouse, it turns about the point under the cursor and
  zooms towards it (or about the centre, a setting). Speeds, dead zone,
  dominant axis and each axis's switch, direction and speed are in
  Settings, SpaceMouse settings… (`settings.set_spacemouse`), with the
  live axes; the side buttons are keys of the shortcut table
  (`SpaceMouse1` Home view, `SpaceMouse2` Fit view) with a command
  picker each. macOS for now, through the installed 3Dconnexion driver
  ([docs/spacemouse.md](docs/spacemouse.md)).

  <img src="assets/readme/spacemouse.png" width="800" alt="The MurmelCraft window with the Manifold coloured by patch, its blue inlet at the front, turned by a SpaceMouse; the SpaceMouse window shows the device through the 3Dconnexion driver, object mode, turning about the point under the cursor, the speed and dead zone, the six live axes with twist at plus 0.43 and tilt at plus 0.11, and the commands of the two side buttons, Home view and Fit view">

- Title bar, toolbar, viewport with view note and axis triad, status bar.
- Headless screenshots with `murmel call view.screenshot`, checked by
  render tests in CI.
- Picture export for reports and posters (`export.image`, File, "Export
  image…", Ctrl + Shift + E): any size up to 8192 pixels or a scale of the
  viewport, lines and legend scaled to match, colour legend and axis triad
  each optional, transparent background, dpi for print
  ([docs/export.md](docs/export.md)).
- Movies (`export.movie`, "Export movie…", Ctrl + Shift + M): the camera
  turning around, a clip plane sweeping through the mesh, or a flight
  through saved views, as an MP4 (with the ffmpeg installed on the
  machine), a GIF or PNG frames, made in the background with a progress
  bar and Cancel.
- An MCP server for agents (`murmel mcp`, [docs/mcp.md](docs/mcp.md)): every
  tool of the registry on one headless session, paths confined to read and
  write roots, screenshots returned as images; with `--live` the agent
  drives the open window instead, its steps undoable, with a Stop button.
- Keyboard and screen-reader use ([docs/accessibility.md](docs/accessibility.md)):
  F6 between the regions, a visible focus ring, AccessKit names for every
  pane and control, palettes checked for WCAG AA contrast.

## Install

### Quick install with Kraxn

> **Download Kraxn, latest release:** [macOS](https://github.com/chiefenne/MurmelCraft/releases/latest/download/kraxn-macos-universal.dmg) · [Windows](https://github.com/chiefenne/MurmelCraft/releases/latest/download/kraxn-windows-x86_64.exe) · [Linux x86-64](https://github.com/chiefenne/MurmelCraft/releases/latest/download/kraxn-linux-x86_64.tar.gz) · [Linux ARM](https://github.com/chiefenne/MurmelCraft/releases/latest/download/kraxn-linux-aarch64.tar.gz)  
> macOS 11 or newer (Apple silicon and Intel), Windows 10 or 11, Linux with glibc 2.28 or newer. All files and checksums: [releases](https://github.com/chiefenne/MurmelCraft/releases/latest).

**Kraxn** is the installer of MurmelCraft, KoflCraft and FoehnCraft: one
file for your system that needs nothing else on the computer (no Rust, no
Python, no package manager). It downloads the programs from the releases,
checks them against `SHA256SUMS.txt` and installs them for you or for
every user, with versions side by side and the PATH set. If you want, it
also sets up FoehnCraft's Python with Gmsh, ffmpeg for MP4 movies, the
examples, the MCP servers of your AI assistants, and the build environment
for building from source (Rust, a C compiler, CMake, on the Mac Apple's
Command Line Tools).

1. Download Kraxn with the links above, or from the
   [latest release](https://github.com/chiefenne/MurmelCraft/releases/latest)
   (the files there carry the version, `kraxn-<v>-…`; the links use the same
   files without it):

   | System | File |
   |---|---|
   | macOS 11 or newer, Apple silicon and Intel | `kraxn-<v>-macos-universal.dmg` |
   | Windows 10 or 11, x86-64 | `kraxn-<v>-windows-x86_64.exe` |
   | Linux x86-64 or 64-bit ARM (glibc 2.28 or newer) | `kraxn-<v>-linux-x86_64.tar.gz` or `kraxn-<v>-linux-aarch64.tar.gz` |

2. Start it:
   - **macOS:** open the `.dmg` and drag Kraxn into Applications, then
     open it. From v0.9.2 on, Kraxn is signed with an
     Apple Developer ID and notarized by Apple, so it opens with a
     normal double click. Kraxn 0.2.0 from v0.9.1 and older is not
     signed, so macOS refuses it the first time ("cannot be opened" or
     "cannot verify the developer"). Allow it in System Settings, the
     way Apple describes it ([Open a Mac app from an unknown developer](https://support.apple.com/guide/mac-help/mh40616/mac)):
     open **System Settings ▸ Privacy & Security**, scroll down to
     **Security**, click **Open Anyway** beside Kraxn (the button stays
     for about an hour after the refused start) and enter your login
     password. On macOS 14 and older a right-click on Kraxn ▸ **Open** ▸
     **Open** also works. The second option is the Terminal:
     `xattr -dr com.apple.quarantine /Applications/Kraxn.app`.
   - **Windows:** double-click the `.exe`. When SmartScreen says
     "Windows protected your PC", click **More info** ▸ **Run anyway**.
   - **Linux:** in a terminal,
     `tar xzf kraxn-*linux*.tar.gz && ./kraxn-*/kraxn`. On a desktop
     the window opens; over SSH or on a server Kraxn asks the same
     questions in the terminal.

3. Choose the programs, for you or for every user, and the extras, then
   **Install**. To build from source yourself, tick **Set up the build
   environment** too (or only that). Kraxn asks for administrator rights only for the steps
   that need them, checks every download and starts each program once at
   the end. The programs it installs start without the macOS question
   above, because Kraxn downloads them itself.

Kraxn also updates, switches the default version and uninstalls (**Manage
what is installed**), installs from a folder of downloaded files without
internet, and repeats an install from a plan file (`kraxn apply
plan.toml`, for scripts and clusters). Everything is in
[Kraxn's guide](docs/kraxn.md).

### Download a release

To install by hand instead: the ready-to-run programs are attached to
each [release](https://github.com/chiefenne/MurmelCraft/releases/latest),
with `SHA256SUMS.txt` to check them:

| System | File | Then |
|---|---|---|
| macOS 11 or newer, Apple silicon and Intel | `murmelcraft-<version>-macos-universal.dmg` | drag MurmelCraft into Applications |
| Linux x86-64 (glibc 2.28 or newer: RHEL/Rocky/Alma 8 and 9, Debian 11-13, Ubuntu 20.04 and newer; v0.6.0 needs 2.39) | `murmelcraft-<version>-linux-x86_64.tar.gz` | unpack, run `./murmelcraft` |
| Linux aarch64, 64-bit ARM (glibc 2.28 or newer; from v0.7.2 on) | `murmelcraft-<version>-linux-aarch64.tar.gz` | unpack, run `./murmelcraft` |
| Windows 10 or 11, x86-64 | `murmelcraft-<version>-windows-x86_64.zip` | unpack, run `murmelcraft.exe` |

Each one holds the three programs: `murmelcraft` (the window), `murmel`
(the command line; `murmel mcp` is the MCP server) and `murmel-mcp`. On the
Mac they are inside the app, in `MurmelCraft.app/Contents/MacOS/`; the
same three without the app are in `murmelcraft-<version>-macos-universal.tar.gz`.

From v0.9.2 on, the Mac app and the programs in it are
signed with an Apple Developer ID and notarized by Apple, so the app opens
with a normal double click. v0.9.1 and older are not signed, and macOS
stops them the first time ("cannot be opened" or "cannot verify the
developer"). Allow such a release once in System Settings, the way Apple
describes it ([Open a Mac app from an unknown developer](https://support.apple.com/guide/mac-help/mh40616/mac)):
open the app (macOS refuses), then **System Settings ▸ Privacy &
Security**, scroll down to **Security**, click **Open Anyway** (the
button stays for about an hour after the refused start) and enter your
login password. On macOS 14 and older a right-click on MurmelCraft in
Applications ▸ **Open** ▸ **Open** also works. The second option is the
Terminal:

```sh
xattr -dr com.apple.quarantine /Applications/MurmelCraft.app
```

Windows SmartScreen may warn the same way: **More info** ▸ **Run anyway**.
Linux needs an X11 or Wayland desktop and a Vulkan driver
(`mesa-vulkan-drivers`). If the window opens empty in a virtual machine,
start it with `WGPU_BACKEND=vulkan murmelcraft` (details in
[docs/install.md](docs/install.md)). To check a download: `shasum -a 256 -c
SHA256SUMS.txt --ignore-missing` (macOS), `sha256sum -c SHA256SUMS.txt
--ignore-missing` (Linux), `certutil -hashfile <file> SHA256` (Windows).

### Build from source

You need Rust 1.98 or newer ([rustup](https://rustup.rs)), a C compiler
and linker, Git and a GPU driver (Metal on macOS, Vulkan on Linux,
DirectX 12 on Windows); no CMake, HDF5 or Gmsh. The repository's
`rust-toolchain.toml` selects the stable channel, but rustup does not
update a stable it already has: if `rustc --version` shows an older one,
run `rustup update stable` first (older versions stop with
`use of unstable library feature atomic_from_mut`).

| System | Commands |
|---|---|
| macOS | `xcode-select --install`, then rustup |
| Ubuntu, Debian | `sudo apt install build-essential git curl mesa-vulkan-drivers`, then rustup |
| Fedora | `sudo dnf install gcc make git curl mesa-vulkan-drivers`, then rustup |
| Windows | Visual Studio C++ Build Tools, rustup and Git with `winget install --id ...` (the commands are in the guide) |

The rustup command on macOS and Linux is
`curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`.
On Linux you need an X11 or Wayland desktop. Optional: `ffmpeg` on the
`PATH` for MP4 movies, and [FoehnCraft](https://github.com/chiefenne/Foehncraft)'s
`foehn` for the fields only its models give. The step-by-step guide for
each system is [docs/install.md](docs/install.md).

Then, in a terminal:

```sh
git clone https://github.com/chiefenne/MurmelCraft.git
cd MurmelCraft
cargo build --release --locked
target/release/murmelcraft test-fixtures/channel/foehncraft.vtu
```

The first build takes a few minutes. It builds three programs into
`target/release/`: `murmelcraft` (the window), `murmel` (the command line;
`murmel mcp` is the MCP server) and `murmel-mcp` (the same server on its
own). Fonts, icons, help pages and translations are built into the
programs, so they run from any folder. To call them by name, install them
into `~/.cargo/bin`, which rustup puts on your `PATH`:

```sh
cargo install --locked --path crates/murmel-app   # murmelcraft
cargo install --locked --path crates/murmel-cli   # murmel
murmelcraft
```

To update, pull and build again:

```sh
git checkout main && git pull --ff-only
cargo build --release --locked   # and cargo install ... again if you installed them
```

CI builds and tests on Linux (Ubuntu, with Mesa's software Vulkan); macOS
is tested by hand, and Windows is not checked yet.

## Build and run

```sh
cargo run --release -p murmel-app -- test-fixtures/channel/foehncraft.vtu
cargo run --release -p murmel-app -- test-fixtures/openfoam/dual_polyhedra
cargo run --release -p murmel-cli -- call view.screenshot \
  --input '{"mesh": "test-fixtures/channel/foehncraft.vtu", "view": "iso", "path": "shot.png"}'
cargo run -p murmel-cli -- commands --markdown   # docs/tools.md
cargo run --release -p murmel-cli -- mcp --root .  # the MCP server on stdio
```

## Connect an AI assistant (Claude, ChatGPT, others)

The chat mode is an AI assistant on your own computer that starts
MurmelCraft's MCP server and calls its tools, the same ones the window's
buttons call. Any assistant that can start a local MCP server (a "stdio"
server) can do it; the server is the same for all of them. It has been
tested with Claude Code; the other entries below start the same command
and have not been tested yet. ChatGPT and Claude in a web browser or on a
phone cannot start a program on your computer, so they cannot connect.

The server runs in one of two ways:

| Command | What the assistant drives |
|---|---|
| `murmel mcp --live --root DIR` | your open window: you watch every step, Undo works, **Stop** in the status bar ends it (macOS and Linux; Windows has no bridge yet) |
| `murmel mcp --root DIR` | a session of its own without a window; screenshots come back to the assistant as pictures |

`DIR` is the folder the assistant may read and write; it must exist
(`--read-root DIR` adds a folder it may only read). Details:
[docs/mcp.md](docs/mcp.md).

### 1. The program and a work folder

`murmel` is one of the three programs of [Install](#install): after a
build from source it is `target/release/murmel` in the MurmelCraft folder;
from a release it is `/Applications/MurmelCraft.app/Contents/MacOS/murmel`
on the Mac and `murmel` (`murmel.exe`) in the unpacked folder on Linux and
Windows. The assistant needs its full path. In a terminal **in the
MurmelCraft folder** (`$PWD` fills the path in for you):

```sh
cargo build --release
MURMEL="$PWD/target/release/murmel"          # or the release path above
mkdir -p ~/murmel-work                       # the folder the agent may read and write
```

### 2. Register it with your assistant

**Claude Code** (the `claude` command):

```sh
claude mcp add --scope user murmelcraft-live -- "$MURMEL" mcp --live --root ~/murmel-work
claude mcp list                              # murmelcraft-live: ... ✓ Connected
```

For a session of its own without a window, add the server without
`--live` under another name:

```sh
claude mcp add --scope user murmelcraft -- "$MURMEL" mcp --root ~/murmel-work
```

**Claude Desktop** (the Claude app on macOS or Windows): Settings ▸
Developer ▸ **Edit Config** opens `claude_desktop_config.json`. Add the
server with full paths (no `~`; `echo "$MURMEL" ~/murmel-work` prints
them), save and restart the app:

```json
{
  "mcpServers": {
    "murmelcraft-live": {
      "command": "/Users/me/MurmelCraft/target/release/murmel",
      "args": ["mcp", "--live", "--root", "/Users/me/murmel-work"]
    }
  }
}
```

On Windows the paths look like `"C:\\Users\\me\\MurmelCraft\\target\\release\\murmel.exe"`,
and the args are `["mcp", "--root", "C:\\Users\\me\\murmel-work"]`
(no `--live` on Windows yet).

**ChatGPT** (OpenAI's Codex: the `codex` command, the ChatGPT desktop app
and the Codex IDE extension share one list of servers):

```sh
codex mcp add murmelcraft-live -- "$MURMEL" mcp --live --root ~/murmel-work
codex mcp list
```

or by hand in `~/.codex/config.toml`:

```toml
[mcp_servers.murmelcraft-live]
command = "/Users/me/MurmelCraft/target/release/murmel"
args = ["mcp", "--live", "--root", "/Users/me/murmel-work"]
```

**Gemini CLI** (the `gemini` command):

```sh
gemini mcp add --scope user murmelcraft-live "$MURMEL" -- mcp --live --root ~/murmel-work
gemini mcp list
```

**Other assistants** (Cursor, VS Code, LM Studio and others) take the same
entry in their own MCP settings: the command is the full path of `murmel`,
the arguments are `mcp --live --root /full/path/to/murmel-work` (or
without `--live`). Most use the `"mcpServers"` JSON of Claude Desktop
above.

Then start the window (`target/release/murmelcraft`, or with a mesh:
`target/release/murmelcraft test-fixtures/channel/foehncraft.vtu`),
start the assistant in any folder and ask. Meshes the agent opens must lie
in `~/murmel-work` (or give it more folders with `--read-root DIR`).

### 3. Things to ask

Copy two of the test meshes into the work folder:

```sh
cp test-fixtures/channel/foehncraft.vtu ~/murmel-work/channel.vtu
cp test-fixtures/vtkhdf/channel_fields.vtkhdf ~/murmel-work/
```

and ask, for example:

> *"Use murmelcraft-live: open channel.vtu. Is the mesh good enough for
> FoehnCraft, and where are the worst cells? Show me a screenshot."*

> *"Open channel_fields.vtkhdf, cut it along the channel, colour the cut
> by speed, put arrows on it and tell me the pressure drop from the inlet
> to the outlet."*

The assistant picks the tools (open, quality, slice, colour, arrows,
probes, screenshot), reads what comes back and answers in a few lines.
Four recorded chats, with every call and what came back, are in
[docs/chats.md](docs/chats.md).

### If it does not work

- *`claude: command not found`* (or `codex`, `gemini`): the assistant is
  not installed in this shell; install it, or open a new terminal after
  installing.
- *`MCP server murmelcraft-live already exists`*: remove the old entry
  first, `claude mcp remove murmelcraft-live --scope user` (or
  `--scope local` if it was added without `--scope`), and add it again.
- *Not listed in another folder*: without `--scope user` the server is
  added for the current folder only.
- *`✗ Failed to connect`*, or the tools do not show up: the path is wrong
  or the program is not built; `ls "$MURMEL"` must show the file, and
  `"$MURMEL" mcp --live --root ~/murmel-work` must print nothing and wait
  (Ctrl + C ends it). A root that does not exist stops it with a message.
  Claude Desktop needs full paths and a restart after each change.
- *`LIVE001`* in a call: no MurmelCraft window is open; *`LIVE003`* in
  Settings: a second window is open. Settings > Agents must be on.

Post-processing, step by step: [docs/post-processing.md](docs/post-processing.md).
Boundary patches of an STL (the window, the engine and the tools): [docs/patches.md](docs/patches.md).
Rules for contributors and agents: [AGENTS.md](AGENTS.md). Tools:
[docs/tools.md](docs/tools.md). MCP server: [docs/mcp.md](docs/mcp.md). Lessons: [docs/pitfalls.md](docs/pitfalls.md).

MIT licence. Fonts Inter and JetBrains Mono (SIL OFL 1.1), icons Lucide
(ISC); see [assets/PROVENANCE.md](assets/PROVENANCE.md).
