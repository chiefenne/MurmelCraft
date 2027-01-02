# Gallery

The MurmelCraft window, one picture per feature, each a real screenshot.
The tour pictures show a laminar FoehnCraft run (Re = 167) on KoflCraft's
Manifold mesh, 229,615 polyhedra and prisms; the full feature list is in
[features.md](features.md), the chats with an AI assistant are in
[chats.md](chats.md).

Every picture here was approved before it went public. The tour pictures
are made by [tools/readme-tour](../tools/readme-tour/README.md) (only the
slides in its `approved.txt`), the patch picking and SpaceMouse pictures by
[tools/readme-patches](../tools/readme-patches/README.md), the Run monitor
by [tools/readme-runs](../tools/readme-runs/README.md), the chat and Ratsch
pictures by the ignored tests `readme_chat` (`crates/murmel-app`) and
`readme_picture` (`crates/ratsch`); the quick start's and the blocking
guide's pictures are those of the two pages. The README's
picture grid uses the same pictures, scaled down
(`assets/readme/grid/`).

New here? The [quick start](quickstart.md) shows the window step by step;
the [recipes](recipes.md) have scripts to copy.

| Topic | Entries |
|---|---|
| The tour | [slideshow](#slideshow) · [light theme](#light-theme) |
| Meshes | [mesh](#mesh) · [cell types under a clip plane](#cell-types-under-a-clip-plane) · [region of interest](#region-of-interest) |
| Results | [streamlines](#streamlines) · [vorticity iso-surface and slices](#vorticity-iso-surface-and-slices) · [a slice with arrows](#a-slice-with-arrows) · [the surface of one temperature](#one-temperature) · [measure and probe](#measure-and-probe) · [pipe with fins](#pipe-with-fins) |
| Sprays and particles | [spray parcels](#spray-parcels) · [spray series](#spray-series) · [spray device](#spray-device) · [spray charts](#spray-charts) · [SPH particles](#sph-particles) |
| Before the mesh | [patch picking](#patch-picking) · [blocking editor](#blocking-editor) |
| Runs, chat and devices | [run monitor](#run-monitor) · [chat in the window](#chat-in-the-window) · [Ratsch](#ratsch) · [SpaceMouse](#spacemouse) |

## Slideshow

The seven tour pictures below as one animated WebP, four seconds each.


<p align="center"><a href="../assets/readme/tour.webp"><img src="../assets/readme/tour.webp" width="880" alt="A slideshow of the MurmelCraft window, seven slides that change every four seconds, on a FoehnCraft result for KoflCraft's Manifold mesh: the mesh shaded with edges; cell types under a flat clip plane with its drag handles; streamline tubes from the inlet coloured by speed; three speed slices through the box with a smooth vorticity iso-surface; a sphere region of interest cut flat and coloured cell by cell by speed; wall shear stress with two measurements and a probe; banded pressure with contour lines in the light theme"></a></p>

## Mesh

The Manifold shaded with edges in one solid colour (green by default): the inlet pipe, its bend and the box. Keys 1 to 4 switch between shaded with edges, shaded, wireframe and feature edges.


<p align="center"><a href="../assets/readme/tour/01-mesh.png"><img src="../assets/readme/tour/01-mesh.png" width="880" alt="The MurmelCraft window with KoflCraft's Manifold mesh shaded green with its edges: the inlet pipe with its bend runs into the box; the model tree on the left, the Properties panel on the right, the view cube top right"></a></p>

## Cell types under a clip plane

The mesh coloured by cell type under a flat clip plane, with its drag handles: the slide arrow and the two tilt arcs. Prism layers along the walls, polyhedra in the core.


<p align="center"><a href="../assets/readme/tour/02-cell-types-clip.png"><img src="../assets/readme/tour/02-cell-types-clip.png" width="880" alt="The Manifold coloured by cell type and cut by a flat clip plane through the pipe and the box: prism layers along the walls and polyhedra in the core, the clip plane's slide arrow and tilt arcs in front"></a></p>

## Streamlines

Streamline tubes from the inlet, coloured by speed, traced through the cells by fourth-order Runge-Kutta, with the feature edges of the mesh.


<p align="center"><a href="../assets/readme/tour/04-streamlines.png"><img src="../assets/readme/tour/04-streamlines.png" width="880" alt="Shaded streamline tubes coloured by speed run from the inlet pipe through the bend into the box, where they spread and turn, inside the feature edges of the Manifold"></a></p>

## Vorticity iso-surface and slices

Three speed slices through the box and a smooth iso-surface of the vorticity magnitude, from least-squares cell gradients.


<p align="center"><a href="../assets/readme/tour/05-vorticity-iso-slices.png"><img src="../assets/readme/tour/05-vorticity-iso-slices.png" width="880" alt="Three slices across the box coloured by speed and an orange iso-surface of the vorticity magnitude wrapping the jet from the bend"></a></p>

## A slice with arrows

A slice across the pipe junction of the [quick start](quickstart.md#3-cut-through-the-pipe),
coloured by temperature, with velocity arrows in its plane: the water goes
up along the wall and down in the middle, which mixes hot and cold.


<p align="center"><a href="images/quickstart/swirl.jpg"><img src="images/quickstart/swirl.jpg" width="880" alt="The MurmelCraft window with a slice across the half pipe, warm in the middle and cold at the wall; arrows go up along the wall and down in the middle"></a></p>

<a id="one-temperature"></a>
## The surface of one temperature

The iso-surface of 320 K in the same junction, inside the see-through pipe:
where the hot branch meets the cold pipe ([quick start, step 4](quickstart.md#4-where-is-it-hotter-than-)).


<p align="center"><a href="images/quickstart/hot-core.jpg"><img src="images/quickstart/hot-core.jpg" width="880" alt="A see-through pipe junction coloured by temperature, red branch, blue main pipe, and the orange surface of 320 K starting at the branch and reaching a little way downstream"></a></p>

## Region of interest

A sphere region of interest cut flat, coloured cell by cell by speed: only its cells are shown and computed.


<p align="center"><a href="../assets/readme/tour/06-region-of-interest.png"><img src="../assets/readme/tour/06-region-of-interest.png" width="880" alt="A sphere of cells cut flat on one side, coloured cell by cell by speed from blue to red, alone in the view"></a></p>

## Measure and probe

Wall shear stress on the surface with two measurements (snapped distances) and a probe that reads every field at its point, shown in Properties.


<p align="center"><a href="../assets/readme/tour/07-measure-probe.png"><img src="../assets/readme/tour/07-measure-probe.png" width="880" alt="The Manifold coloured by wall shear stress magnitude, with two measurement lines labelled with their lengths and a probe whose field values fill the Properties panel"></a></p>

## Light theme

Banded pressure with contour lines in the light theme; themes switch live.


<p align="center"><a href="../assets/readme/tour/08-light-theme-pressure.png"><img src="../assets/readme/tour/08-light-theme-pressure.png" width="880" alt="The Manifold in the light theme coloured by pressure in bands with contour lines and its colour bar"></a></p>

## Patch picking

Naming the boundary patches of an STL before KoflCraft meshes it (Boundaries ▸ Define patches, Shift + B): the Smooth tool takes the whole inlet pipe wall in one click; see [patches.md](patches.md).


<p align="center"><a href="../assets/readme/patch-picking.png"><img src="../assets/readme/patch-picking.png" width="880" alt="The MurmelCraft window naming the patches of KoflCraft's Manifold STL: the inlet cap is blue and the outlet named; the Smooth tool has taken the whole inlet pipe wall with its bend in one click, shown in pink and stopping at the inlet cap and at the box; the name popup reads pipe_wall with the role Wall; the patch panel on the right lists the pick tools Flat, Smooth, Normal, Box and Brush, the edge angle of 30 degrees and the patches"></a></p>

## Blocking editor

Blocks for KoflCraft's block mesher, built by hand on an STL: sweep a
section of the duct, extrude faces, connect, split, set the cells. Here the
tee of the [blocking guide](blocking-tutorial.md), six blocks, checked and
saved; `kofl mesh` makes the grid. On `main` (from the release after 1.1.0
on) the editor also opens the blocks of a 2D part in a flat view.


<p align="center"><a href="images/blocking-tutorial/10-the-tee-built-by-hand.png"><img src="images/blocking-tutorial/10-the-tee-built-by-hand.png" width="880" alt="The MurmelCraft window with a see-through tee and six blocks drawn on it in violet, one edge picked in pink; the Blocking panel on the right lists the tools, the picked edge with its 9 cells, and the check: passed, 2816 cells"></a></p>

## SpaceMouse

A 3Dconnexion SpaceMouse turning the model about the point under the cursor, with its settings window and live axes; see [spacemouse.md](spacemouse.md).


<p align="center"><a href="../assets/readme/spacemouse.png"><img src="../assets/readme/spacemouse.png" width="880" alt="The MurmelCraft window with the Manifold coloured by patch, its blue inlet at the front, turned by a SpaceMouse; the SpaceMouse window shows the device through the 3Dconnexion driver, object mode, turning about the point under the cursor, the speed and dead zone, the six live axes with twist at plus 0.43 and tilt at plus 0.11, and the commands of the two side buttons, Home view and Fit view"></a></p>

## Spray parcels

The droplets of a FoehnCraft spray as shaded spheres over a slice of the gas coloured by speed (`parcels.open`, `parcels.set`).


<p align="center"><a href="../assets/readme/spray-parcels.png"><img src="../assets/readme/spray-parcels.png" width="800" alt="Droplets of a FoehnCraft spray in a duct, seen from the top: a stream of small spheres enters at the upper left, slows from about 9 to 4 m/s (yellow to dark purple) and bends down towards the lower wall, over a slice of the gas coloured by speed"></a></p>

## Spray series

The steps of a FoehnCraft spray run played as a time series (`series.open`, `series.play`).


<p align="center"><a href="../assets/readme/spray-series.gif"><img src="../assets/readme/spray-series.gif" width="800" alt="A movie of the FoehnCraft spray in a duct, seen from the top: the stream of droplets grows from the injector at the upper left across the duct towards the lower wall, step by step, over a slice of the gas coloured by speed"></a></p>

## Spray device

ECN Spray G at 0.4 ms: the injector tip, its hole axes and one plume of droplets (`devices.open`).


<p align="center"><a href="../assets/readme/spray-device.png"><img src="../assets/readme/spray-device.png" width="800" alt="ECN Spray G at 0.4 ms in MurmelCraft: a grey cylindrical injector tip at the left with the ring of eight holes on its domed end and short blue hole axes; from one hole a plume of droplets runs to the right inside the faint outline of the 22.5 degree sector mesh, yellow and fast near the tip, slowing through orange and red to dark purple at its wide head about 30 mm downstream"></a></p>

## Spray charts

Charts and statistics of a spray run below the view: the liquid mass flow through six datums, with the statistics at the player's step (`charts.open`).


<p align="center"><a href="../assets/readme/spray-charts.png"><img src="../assets/readme/spray-charts.png" width="800" alt="The MurmelCraft window with a FoehnCraft spray in a duct seen from the top. Below the view, a chart of the liquid mass flow through six datums over time, each line rising as the spray reaches its datum and settling between 2 and 10 g/s, with a pink cursor at step 150; beside it the statistics at step 150: 7.50 g injected, 4.36 g in the flow, 2.25 g left the domain, 890 mg on walls, 1744 parcels, D32 in the flow 79.9 µm, penetration 760 mm"></a></p>

## SPH particles

About a million particles with no mesh, coloured by speed, and the same particles cut to a slab and coloured by pressure (`particles.open`, `particles.set`; [recipe](recipes/everyday.md#sph-particles)). The splash is a made-up shape from `murmel bench make --particles`, not a computed flow. Below them a computed one: a column of water that falls on a block, by FoehnCraft's SPH module, as the liquid's surface (`form`) and cut open at a section (`section`).

<p align="center"><a href="../assets/readme/sph-particles.png"><img src="../assets/readme/sph-particles.png" width="800" alt="A block of water made of about a million small spheres, seen from above and one side: seven tongues of a splash rise in a ring near its far end, green to yellow and fast at their tips, from a calm dark violet surface; no mesh, the colour bar at the upper left gives the speed up to 5 m/s"></a></p>

<p align="center"><a href="../assets/readme/sph-slab.png"><img src="../assets/readme/sph-slab.png" width="800" alt="A thin upright slab cut lengthwise through the same splash with two sharp crests, its particles coloured by pressure from dark blue at the free surface to orange at the bottom under the crests"></a></p>

<p align="center"><a href="../assets/readme/sph-surface.png"><img src="../assets/readme/sph-surface.png" width="800" alt="Water as one smooth surface, coloured by speed: a calm dark violet column at the left runs down into a fast green sheet, which hits a block, shoots up as a thin torn wall with threads and round drops above it, and flows on past both sides of the block"></a></p>

<p align="center"><a href="../assets/readme/sph-section.png"><img src="../assets/readme/sph-section.png" width="800" alt="The same water cut open lengthwise through its middle, coloured by pressure: dark at the free surface, orange along the floor and in the corner where the water meets the block"></a></p>

## Pipe with fins

Water in an aluminium pipe with eight fins, warm air across it: the case the chat sets up from one message ([the steps](chat.md#an-example-a-pipe-with-fins)), meshed by KoflCraft (165,168 cells) and solved by FoehnCraft. First the local fin efficiency on the metal, which a Python script wrote as a field: how far each point of a fin keeps the temperature difference to the air that its root has. Below it the temperature in the middle section. Water at 20 °C and 0.5 m/s, air at 60 °C and 2 m/s; first-order convection, one mesh, not compared with a measurement. Made by [tools/readme-finned-pipe](../tools/readme-finned-pipe/README.md); the case is also in [KoflCraft's examples](https://github.com/chiefenne/KoflCraft/tree/main/examples/gallery/block/finned-pipe).

<p align="center"><a href="../assets/readme/finned-pipe-efficiency.png"><img src="../assets/readme/finned-pipe-efficiency.png" width="800" alt="A grey pipe standing upright with eight thin fins around it, coloured by the local fin efficiency: 1.00, red, where a fin meets the pipe, falling through yellow and green to about 0.95, dark blue, at most of the tips"></a></p>

<p align="center"><a href="../assets/readme/finned-pipe-temperature.png"><img src="../assets/readme/finned-pipe-temperature.png" width="800" alt="A section across the pipe coloured by temperature: the water, the pipe and the eight fins are cold and blue near 294 K, the air between the fins is green to orange, and the red air at 333 K flows past from the left and leaves a slightly cooler, darker wake to the right"></a></p>

## Run monitor

The Run monitor (Shift+L) comparing three FoehnCraft runs of the lid-driven cavity at Re = 100 on 32 × 32, 48 × 48 and 64 × 64 cells, read from their `flow.log`: the continuity residual on a log axis on the left and the largest velocity on the right, the velocity at a probe in the lower-left vortex and the lowest pressure below; the 64 × 64 velocity field beside the window. Made by [tools/readme-runs](../tools/readme-runs/README.md).


<p align="center"><a href="../assets/readme/run-monitor.png"><img src="../assets/readme/run-monitor.png" width="880" alt="The MurmelCraft Run monitor window with three runs of the lid-driven cavity, 32 by 32, 48 by 48 and 64 by 64 cells. The top plot shows the continuity residual falling on a log axis from 0.1 to below 1e-8, faster on the coarser meshes, and on the right axis the largest velocity settling at 0.90, 0.94 and 0.95; the lower plot shows the velocity at a probe in the corner vortex and the lowest pressure. Beside the window, the cavity's velocity magnitude from blue to red under the moving lid"></a></p>

## Chat in the window

The docked chat (Shift + S) with the offline typed commands on FoehnCraft's Manifold result: two typed lines hid the walls, cut the result at z, coloured the cut by speed, put arrows on it and turned to the top view, ten steps in two boxes. Made by the ignored test `readme_chat` in `crates/murmel-app/src/readme_pictures.rs`.

<p align="center"><a href="../assets/readme/chats/chat-in-murmelcraft.png"><img src="../assets/readme/chats/chat-in-murmelcraft.png" width="880" alt="MurmelCraft with the chat docked on the right: two typed lines hid the walls, cut the Manifold result at z, coloured the cut by speed, put arrows on it and turned to the top view; each step is listed as done"></a></p>

## Ratsch

Ratsch, the standalone chat window, meshing the Manifold with KoflCraft 0.6.0, running the laminar case with FoehnCraft 2.2.0 and opening the result in MurmelCraft, each long job allowed once on its card. The steps and their numbers are real; no assistant could sign in where the picture was made, so the answer's sentences were written from those results. Made by the ignored test `readme_picture` in `crates/ratsch/src/window_tests.rs`.

<p align="center"><a href="../assets/readme/chats/ratsch.png"><img src="../assets/readme/chats/ratsch.png" width="880" alt="Ratsch: the message asks to mesh manifold.stl, run the laminar case and report where the air goes and the pressure drop; three steps are done (mesh build 1 min 36 s, flow run 1 min 24 s, mesh open 2.6 s) and the answer gives 138,115 polyhedra, 148 iterations, a top speed of 0.088 m/s and a pressure drop of 0.017 Pa"></a></p>
