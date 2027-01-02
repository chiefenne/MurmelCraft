# Gallery

What MurmelCraft shows, one picture per feature, each with the way to make
it. The full feature list is in [features.md](features.md), chats with an AI
assistant are in [chats.md](chats.md).

New here? The [quick start](quickstart.md) shows the window step by step;
the [recipes](recipes.md) have scripts to copy.

Scroll down for all pictures, or click a category to see only its own.

Every caption says what is computed and what is a made-up shape that only
shows the drawing. Liquids, ray tracing, fire and rides are on `main` since
1.1.0 and come with the next release; their entries say so.

| Page | What it shows | Pictures |
|---|---|---|
| **[Light and materials](gallery/rendering.md)** | ray-traced water, glass and metal, fire and smoke, a sky of your own, a cutout | 1 to 8 |
| **[Results](gallery/results.md)** | bands and contour lines, slices, arrows, iso-surfaces, streamlines, vortices, wall values, your own formulas, schlieren, probes | 9 to 22 |
| **[Sprays, particles and liquids](gallery/particles.md)** | SPH particles and their surface, spray drops, an injector, charts, thin liquid told apart | 23 to 28 |
| **[Rides and movies](gallery/movies.md)** | a flight through the pipe, the splash, a spray as it grows, the slideshow | 29 to 32 |
| **[Meshes](gallery/meshes.md)** | surface and section, prism layers, cell types, quality, inside and outside, blocks pulled apart | 33 to 38 |
| **[From CAD to mesh](gallery/cad.md)** | openings and flow space of a STEP part, broken and repaired surfaces, patches, blocks by hand, gyroids and honeycombs | 39 to 47 |
| **[The window, runs and chat](gallery/window.md)** | light theme, units, the Run monitor, the chat and Ratsch, the SpaceMouse | 48 to 53 |

<details>
<summary>How the pictures are made</summary>

Every picture was approved by the maintainer before it went public. The
scripts are in the repository:

- [tools/readme-gallery](../tools/readme-gallery/README.md): most pictures
  without a window around them, by `murmel run`.
- [tools/readme-tour](../tools/readme-tour/README.md): the slideshow and its
  stills, a laminar FoehnCraft run (Re = 167) on KoflCraft's Manifold mesh,
  229,615 polyhedra and prisms (only the slides in its `approved.txt`).
- [tools/readme-patches](../tools/readme-patches/README.md): patch picking
  and the SpaceMouse. [tools/readme-runs](../tools/readme-runs/README.md):
  the Run monitor. [tools/readme-spray](../tools/readme-spray/README.md):
  the sprays. [tools/readme-finned-pipe](../tools/readme-finned-pipe/README.md):
  the pipe with fins.
- The ignored tests `readme_chat` (`crates/murmel-app`) and `readme_picture`
  (`crates/ratsch`): the chat and Ratsch. The quick start's and the blocking
  guide's pictures are those of the two pages.

</details>

<!-- below: made by tools/readme-gallery/make_pages.py from docs/gallery/ -->

## Contents

| # | Picture | How |
|---|---|---|
| | **Light and materials** | |
| 1 | [Water, ray traced](#splash) | `particles.set` `form` `surface`, material `water`, `ray_traced` |
| 2 | [A heat exchanger in glass and copper](#glass-exchanger) | `geometry.add`, `render.material`, `ray_traced` |
| 3 | [Six materials](#materials) | `render.material` `preset` |
| 4 | [A water jet under a sky of your own](#water-jet) | `liquid.set`, `render.set` `sky` |
| 5 | [The live picture and the ray-traced one](#live-and-traced) | `export.image` `ray_traced` |
| 6 | [Fire and smoke](#fire) | `gas.set` |
| 7 | [The same fire in the window](#fire-window) | Alt + G |
| 8 | [A cutout into the housing](#cutout) | `cutout.set` (Alt + O) |
| | **Results** | |
| 9 | [Temperature in bands](#temperature-section) | `field.style` `mode` `banded` |
| 10 | [A slice with arrows](#a-slice-with-arrows) | `arrows.set` |
| 11 | [The surface of one temperature](#one-temperature) | `iso.set` |
| 12 | [Two sets of streamlines](#mixing-streamlines) | `stream.set` `seed` `patch` |
| 13 | [Streamlines](#streamlines) | `stream.set` |
| 14 | [Vorticity iso-surface and slices](#vorticity-iso-surface-and-slices) | `field.derive`, `iso.set`, `slice.set` |
| 15 | [Vortices by the Q-criterion](#vortices) | `field.derive`, `iso.set` |
| 16 | [Values on a wall](#wall-values) | `surface.set` |
| 17 | [A field on a cylinder](#datum-surface) | `datum.set` (Alt + D) |
| 18 | [A formula of your own](#calculator) | `field.calculate` |
| 19 | [Schlieren](#schlieren) | `schlieren.set` |
| 20 | [Pipe with fins](#pipe-with-fins) | the chat's starter case |
| 21 | [Region of interest](#region-of-interest) | `region.set` |
| 22 | [Measure and probe](#measure-and-probe) | M, Shift + P |
| | **Sprays, particles and liquids** | |
| 23 | [SPH particles](#sph-particles) | `particles.open` |
| 24 | [Spray parcels](#spray-parcels) | `parcels.open` |
| 25 | [Spray device](#spray-device) | `devices.open` |
| 26 | [Spray charts](#spray-charts) | `charts.open` |
| 27 | [Spray drops as water](#spray-as-water) | material `water` on `parcels`, `ray_traced` |
| 28 | [Liquid thinner than the cells](#thin-liquid) | `liquid.set` `thin` |
| | **Rides and movies** | |
| 29 | [A ride through the junction](#ride) | Shift + F, `ride.set`, `ride.object` |
| 30 | [The splash as a movie](#splash-movie) | `series.open`, `export.movie` `motion` `series` |
| 31 | [Spray series](#spray-series) | `series.open`, `export.movie` |
| 32 | [Slideshow](#slideshow) | the tour |
| | **Meshes** | |
| 33 | [Mesh](#mesh) | keys 1 to 4 |
| 34 | [Prism layers at a corner](#prism-layers) | `view.set_camera`, parallel projection |
| 35 | [Cell types under a clip plane](#cell-types-under-a-clip-plane) | `display.color_by`, `clip.set` |
| 36 | [Where are the worst cells?](#cell-quality) | `display.color_by` `quality` |
| 37 | [Grey outside, red inside](#inside-colour) | `display.sides`, `clip.set` |
| 38 | [Blocks pulled apart](#exploded-blocks) | `display.explode` |
| | **From CAD to mesh** | |
| 39 | [The openings of a CAD part](#flow-openings) | `flow.find`, `flow.mark` |
| 40 | [The flow space behind them](#flow-space) | `flow.use`, `flow.save` |
| 41 | [A broken surface](#heal-broken) | `heal.check`, `solid.set` |
| 42 | [The same surface repaired](#heal-repaired) | `heal.repair` |
| 43 | [Patch picking](#patch-picking) | Shift + B |
| 44 | [Blocking editor](#blocking-editor) | Prepare ▸ New blocking… |
| 45 | [A graded gyroid](#gyroid) | `porous.new`, `porous.grade` |
| 46 | [A gyroid joined into a housing](#gyroid-in-can) | `porous.house` |
| 47 | [A honeycomb](#honeycomb) | `porous.set` `shape` `hexagon` |
| | **The window, runs and chat** | |
| 48 | [Light theme](#light-theme) | View ▸ Theme |
| 49 | [Values in your units](#colour-bar-units) | `display.set_unit` |
| 50 | [Run monitor](#run-monitor) | Shift + L |
| 51 | [Chat in the window](#chat-in-the-window) | Shift + S |
| 52 | [Ratsch](#ratsch) | `ratsch` |
| 53 | [SpaceMouse](#spacemouse) | [docs](spacemouse.md) |

## Light and materials

<a id="splash"></a>
### 1. Water, ray traced

A column of water has run down a tank and hit a block. The flow is
computed: FoehnCraft's SPH module, 82,350 particles ([its
case](https://github.com/chiefenne/Foehncraft/blob/main/docs/gallery/particles.md)).
MurmelCraft draws one smooth surface round the particles and follows the
light through it, so the block shows through the water, bent as water
bends it ([how the surface is made](liquid.md#the-liquid-of-sph-particles),
[how the light is followed](ray-tracing.md)). On `main` since 1.1.0, so it comes with the next release.

<p align="center"><a href="../assets/readme/gallery/splash.jpg"><img src="../assets/readme/gallery/splash.jpg" width="880" alt="A sheet of clear blue water rushes over a pale floor from a tall column, hits a copper block and shoots up over it in a torn wall with drops above"></a></p>

<a id="glass-exchanger"></a>
### 2. A heat exchanger in glass and copper

Each part of the shell-and-tube heat exchanger of [test-fixtures](../test-fixtures/step/SHELL_TUBE_HX.step), a STEP file drawn in Fusion, is a geometry of its own with a
material of its own: the shell glass, the tubes copper, the plates steel.
Light goes through the glass and comes back from the metal behind it. The
shapes are CAD, nothing is computed here. On `main` since 1.1.0, so it comes with the next release.

<p align="center"><a href="../assets/readme/gallery/glass-exchanger.jpg"><img src="../assets/readme/gallery/glass-exchanger.jpg" width="880" alt="A shell-and-tube heat exchanger lying on a pale floor: through the clear glass shell with its four glass pipe ends one sees a bundle of shining copper tubes held by steel plates"></a></p>

<a id="materials"></a>
### 3. Six materials

One flanged elbow in chrome, gold, copper, brushed steel, ceramic and
glass, six of the 20 ready materials; each also takes its own colour,
roughness, clear coat and opacity. Ray traced in the studio light. The
materials and the live picture are in the release, the ray tracing comes
with the next one.

<p align="center"><a href="../assets/readme/gallery/materials.jpg"><img src="../assets/readme/gallery/materials.jpg" width="880" alt="Six copies of a flanged pipe elbow on a pale floor: chrome, gold and copper in front, brushed steel, white ceramic and clear glass behind, each with reflections of the studio lights"></a></p>

<a id="water-jet"></a>
### 4. A water jet under a sky of your own

The liquid of a two-phase (volume-of-fluid) file as one closed surface that
keeps its volume, lit by a photographed sky that also shows behind it. The
jet is a made-up shape, not a computed flow. The sky is by Poly Haven (CC0);
any panorama in the `.hdr` format works. On `main` since 1.1.0, so it comes with the next release.

<p align="center"><a href="../assets/readme/gallery/water-jet.jpg"><img src="../assets/readme/gallery/water-jet.jpg" width="880" alt="A jet of clear water breaks into ligaments and drops above a shallow pool; a park with trees shines through the water, upside down in the drops"></a></p>

<a id="live-and-traced"></a>
### 5. The live picture and the ray-traced one

Left what the window draws while you turn the model, right the same view
with the light followed ray by ray: water, oil and steel. The live picture
bends light once behind a clear body; the traced one follows it through all
of them, with soft shadows and light from every side. The liquid is the
made-up jet from above. On `main` since 1.1.0, so it comes with the next release.

<p align="center"><a href="../assets/readme/gallery/live-and-traced.jpg"><img src="../assets/readme/gallery/live-and-traced.jpg" width="880" alt="Three pairs of pictures, live at the left and ray traced at the right: a water jet over a pool, the same in golden oil, and a steel pipe elbow; the traced ones have soft shadows, darker oil and truer reflections"></a></p>

<a id="fire"></a>
### 6. Fire and smoke

Flames in the colour of a glowing body at their temperature (Planck's law)
and smoke that takes light away, from the temperature and the soot of a
result; the flames light the crates and the container round them. The
fields here are made up to show the drawing, no fire was computed. On `main` since 1.1.0, so it comes with the next release.

<p align="center"><a href="../assets/readme/gallery/fire.jpg"><img src="../assets/readme/gallery/fire.jpg" width="880" alt="A freight container cut open at the side, lit from inside by yellow and orange flames under its roof; crates stand on the floor and dark smoke rises through a hole in the roof"></a></p>

<a id="fire-window"></a>
### 7. The same fire in the window

The live picture, with the window that sets it: fire, glow, smoke and fog,
each from one field with its own start and end. On `main` since 1.1.0, so it comes with the next release.

<p align="center"><a href="../assets/readme/gallery/fire-window.jpg"><img src="../assets/readme/gallery/fire-window.jpg" width="880" alt="The MurmelCraft window with the burning container and the Fire, smoke and fog window over it, which has a section each for fire, glow, smoke and fog with field, range, brightness and density"></a></p>

<a id="cutout"></a>
### 8. A cutout into the housing

A box takes a corner out of the shell and leaves the tubes and plates
inside alone. What is cut shows red, so metal and hollow read at a glance.
Moving the box is instant: the cut is made on the graphics card. The part is
the shell-and-tube heat exchanger of [test-fixtures](../test-fixtures/step/SHELL_TUBE_HX.step), a STEP file drawn in Fusion.

<p align="center"><a href="../assets/readme/gallery/cutout.jpg"><img src="../assets/readme/gallery/cutout.jpg" width="880" alt="A grey heat exchanger with a corner of its shell cut away, the cut edge red; inside, rows of copper tubes run through plates"></a></p>

## Results

<a id="temperature-section"></a>
### 9. Temperature in bands

FoehnCraft's run of the [quick start](quickstart.md)'s pipe junction (a half model, hot water from the branch), seen on its symmetry plane: bands of one colour with contour lines
between them show where each temperature reaches. Values in K, as the file
has no unit.

<p align="center"><a href="../assets/readme/gallery/temperature-section.jpg"><img src="../assets/readme/gallery/temperature-section.jpg" width="880" alt="The symmetry plane of a pipe junction in colour bands: the red hot branch comes down, bends into the blue cold pipe and spreads downstream through yellow and green to light blue, with contour lines"></a></p>

<a id="a-slice-with-arrows"></a>
### 10. A slice with arrows

A slice across the pipe junction of the [quick start](quickstart.md#3-cut-through-the-pipe),
coloured by temperature, with velocity arrows in its plane: the water goes
up along the wall and down in the middle, which mixes hot and cold.

<p align="center"><a href="images/quickstart/swirl.jpg"><img src="images/quickstart/swirl.jpg" width="880" alt="The MurmelCraft window with a slice across the half pipe, warm in the middle and cold at the wall; arrows go up along the wall and down in the middle"></a></p>

<a id="one-temperature"></a>
### 11. The surface of one temperature

The iso-surface of 320 K in the same junction, inside the see-through pipe:
where the hot branch meets the cold pipe ([quick start, step 4](quickstart.md#4-where-is-it-hotter-than-)).

<p align="center"><a href="images/quickstart/hot-core.jpg"><img src="images/quickstart/hot-core.jpg" width="880" alt="A see-through pipe junction coloured by temperature, red branch, blue main pipe, and the orange surface of 320 K starting at the branch and reaching a little way downstream"></a></p>

<a id="mixing-streamlines"></a>
### 12. Two sets of streamlines

The same run with 60 tubes from the hot inlet and 40 from the cold one,
coloured by the temperature along the way: red turns yellow and green where
the two waters mix.

<p align="center"><a href="../assets/readme/gallery/mixing-streamlines.jpg"><img src="../assets/readme/gallery/mixing-streamlines.jpg" width="880" alt="Bundles of thin tubes: red ones come down the branch, blue ones along the pipe; behind the junction they wind round each other and turn yellow, green and light blue"></a></p>

<a id="streamlines"></a>
### 13. Streamlines

Streamline tubes from the inlet, coloured by speed, traced through the cells by fourth-order Runge-Kutta, with the feature edges of the mesh.

<p align="center"><a href="../assets/readme/tour/04-streamlines.png"><img src="../assets/readme/tour/04-streamlines.png" width="880" alt="Shaded streamline tubes coloured by speed run from the inlet pipe through the bend into the box, where they spread and turn, inside the feature edges of the Manifold"></a></p>

<a id="vorticity-iso-surface-and-slices"></a>
### 14. Vorticity iso-surface and slices

Three speed slices through the box and a smooth iso-surface of the vorticity magnitude, from least-squares cell gradients.

<p align="center"><a href="../assets/readme/tour/05-vorticity-iso-slices.png"><img src="../assets/readme/tour/05-vorticity-iso-slices.png" width="880" alt="Three slices across the box coloured by speed and an orange iso-surface of the vorticity magnitude wrapping the jet from the bend"></a></p>

<a id="vortices"></a>
### 15. Vortices by the Q-criterion

Q is derived from the velocity in MurmelCraft; its iso-surface shows where
the flow turns, coloured by the temperature: the vortex that carries the hot
water away from the branch. The same junction as above.

<p align="center"><a href="../assets/readme/gallery/vortices.jpg"><img src="../assets/readme/gallery/vortices.jpg" width="880" alt="A long tube-like surface starts red under the branch of the junction and reaches downstream, turning yellow, green and blue, inside the thin outline of the pipe"></a></p>

<a id="wall-values"></a>
### 16. Values on a wall

The wall shear stress on the pipe's wall alone, with the rest as an
outline: high where the hot jet meets the wall, low in the corner before it.

<p align="center"><a href="../assets/readme/gallery/wall-values.jpg"><img src="../assets/readme/gallery/wall-values.jpg" width="880" alt="The inside of the half pipe coloured by wall shear stress: dark blue before the junction, a yellow and red spot at the edge of the branch, green to light blue downstream"></a></p>

<a id="datum-surface"></a>
### 17. A field on a cylinder

A field can be read on a box, a sphere or a cylinder in the flow, or on a
part you add. Here the temperature on a cylinder 5 mm inside the
pipe's wall.

<p align="center"><a href="../assets/readme/gallery/datum-surface.jpg"><img src="../assets/readme/gallery/datum-surface.jpg" width="880" alt="A half cylinder inside the outline of the pipe junction, coloured by temperature: dark blue before the branch, a small red spot under it, then a green band that spreads downstream"></a></p>

<a id="calculator"></a>
### 18. A formula of your own

`mag(grad(temperature))` for the [pipe with fins](#pipe-with-fins): how
steeply the temperature changes. It glows along the tips of the fins, where the
air flows closest past cold metal, and is dark in the wake.

<p align="center"><a href="../assets/readme/gallery/calculator.jpg"><img src="../assets/readme/gallery/calculator.jpg" width="880" alt="A star of eight thin bright lines round a dark ring on black: the temperature gradient is white at the fins' edges, violet in the air layer round them and drawn out to the right in two faint wakes"></a></p>

<a id="schlieren"></a>
### 19. Schlieren

A shock of Mach 1.22 has run over a cylinder of hydrogen in air and dented
it from behind: dark where the density changes quickly, as in a schlieren
photograph. Computed by
FoehnCraft ([its case](https://github.com/chiefenne/Foehncraft/blob/main/docs/gallery/energy.md)),
the upper half of the channel. Knife edge, colour and shadowgraph are
further looks, also along a line of sight through a 3D result.

<p align="center"><a href="../assets/readme/gallery/schlieren.jpg"><img src="../assets/readme/gallery/schlieren.jpg" width="880" alt="A grey picture of a channel: the thick dark outline of a gas bubble, dented from the left like a bean, thin curved waves around it and a pair of dark shocks that run ahead at the right"></a></p>

<a id="pipe-with-fins"></a>
### 20. Pipe with fins

Water in an aluminium pipe with eight fins, warm air across it: the case the chat sets up from one message ([the steps](chat.md#an-example-a-pipe-with-fins)), meshed by KoflCraft (165,168 cells) and solved by FoehnCraft. First the local fin efficiency on the metal, which a Python script wrote as a field: how far each point of a fin keeps the temperature difference to the air that its root has. Below it the temperature in the middle section. Water at 20 °C and 0.5 m/s, air at 60 °C and 2 m/s; first-order convection, one mesh, not compared with a measurement. Made by [tools/readme-finned-pipe](../tools/readme-finned-pipe/README.md); the case is also in [KoflCraft's examples](https://github.com/chiefenne/KoflCraft/tree/main/examples/gallery/block/finned-pipe).

<p align="center"><a href="../assets/readme/finned-pipe-efficiency.png"><img src="../assets/readme/finned-pipe-efficiency.png" width="800" alt="A grey pipe standing upright with eight thin fins around it, coloured by the local fin efficiency: 1.00, red, where a fin meets the pipe, falling through yellow and green to about 0.95, dark blue, at most of the tips"></a></p>

<p align="center"><a href="../assets/readme/finned-pipe-temperature.png"><img src="../assets/readme/finned-pipe-temperature.png" width="800" alt="A section across the pipe coloured by temperature: the water, the pipe and the eight fins are cold and blue near 294 K, the air between the fins is green to orange, and the red air at 333 K flows past from the left and leaves a slightly cooler, darker wake to the right"></a></p>

<a id="region-of-interest"></a>
### 21. Region of interest

A sphere region of interest cut flat, coloured cell by cell by speed: only its cells are shown and computed.

<p align="center"><a href="../assets/readme/tour/06-region-of-interest.png"><img src="../assets/readme/tour/06-region-of-interest.png" width="880" alt="A sphere of cells cut flat on one side, coloured cell by cell by speed from blue to red, alone in the view"></a></p>

<a id="measure-and-probe"></a>
### 22. Measure and probe

Wall shear stress on the surface with two measurements (snapped distances) and a probe that reads every field at its point, shown in Properties.

<p align="center"><a href="../assets/readme/tour/07-measure-probe.png"><img src="../assets/readme/tour/07-measure-probe.png" width="880" alt="The Manifold coloured by wall shear stress magnitude, with two measurement lines labelled with their lengths and a probe whose field values fill the Properties panel"></a></p>

## Sprays, particles and liquids

<a id="sph-particles"></a>
### 23. SPH particles

About a million particles with no mesh, coloured by speed, and the same particles cut to a slab and coloured by pressure (`particles.open`, `particles.set`; [recipe](recipes/everyday.md#sph-particles)). The splash is a made-up shape from `murmel bench make --particles`, not a computed flow. Below them a computed one: a column of water that falls on a block, by FoehnCraft's SPH module, as the liquid's surface (`form`) and cut open at a section (`section`).

<p align="center"><a href="../assets/readme/sph-particles.png"><img src="../assets/readme/sph-particles.png" width="800" alt="A block of water made of about a million small spheres, seen from above and one side: seven tongues of a splash rise in a ring near its far end, green to yellow and fast at their tips, from a calm dark violet surface; no mesh, the colour bar at the upper left gives the speed up to 5 m/s"></a></p>

<p align="center"><a href="../assets/readme/sph-slab.png"><img src="../assets/readme/sph-slab.png" width="800" alt="A thin upright slab cut lengthwise through the same splash with two sharp crests, its particles coloured by pressure from dark blue at the free surface to orange at the bottom under the crests"></a></p>

<p align="center"><a href="../assets/readme/sph-surface.png"><img src="../assets/readme/sph-surface.png" width="800" alt="Water as one smooth surface, coloured by speed: a calm dark violet column at the left runs down into a fast green sheet, which hits a block, shoots up as a thin torn wall with threads and round drops above it, and flows on past both sides of the block"></a></p>

<p align="center"><a href="../assets/readme/sph-section.png"><img src="../assets/readme/sph-section.png" width="800" alt="The same water cut open lengthwise through its middle, coloured by pressure: dark at the free surface, orange along the floor and in the corner where the water meets the block"></a></p>

<a id="spray-parcels"></a>
### 24. Spray parcels

The droplets of a FoehnCraft spray as shaded spheres over a slice of the gas coloured by speed (`parcels.open`, `parcels.set`).

<p align="center"><a href="../assets/readme/spray-parcels.png"><img src="../assets/readme/spray-parcels.png" width="800" alt="Droplets of a FoehnCraft spray in a duct, seen from the top: a stream of small spheres enters at the upper left, slows from about 9 to 4 m/s (yellow to dark purple) and bends down towards the lower wall, over a slice of the gas coloured by speed"></a></p>

<a id="spray-device"></a>
### 25. Spray device

ECN Spray G at 0.4 ms: the injector tip, its hole axes and one plume of droplets (`devices.open`).

<p align="center"><a href="../assets/readme/spray-device.png"><img src="../assets/readme/spray-device.png" width="800" alt="ECN Spray G at 0.4 ms in MurmelCraft: a grey cylindrical injector tip at the left with the ring of eight holes on its domed end and short blue hole axes; from one hole a plume of droplets runs to the right inside the faint outline of the 22.5 degree sector mesh, yellow and fast near the tip, slowing through orange and red to dark purple at its wide head about 30 mm downstream"></a></p>

<a id="spray-charts"></a>
### 26. Spray charts

Charts and statistics of a spray run below the view: the liquid mass flow through six datums, with the statistics at the player's step (`charts.open`).

<p align="center"><a href="../assets/readme/spray-charts.png"><img src="../assets/readme/spray-charts.png" width="800" alt="The MurmelCraft window with a FoehnCraft spray in a duct seen from the top. Below the view, a chart of the liquid mass flow through six datums over time, each line rising as the spray reaches its datum and settling between 2 and 10 g/s, with a pink cursor at step 150; beside it the statistics at step 150: 7.50 g injected, 4.36 g in the flow, 2.25 g left the domain, 890 mg on walls, 1744 parcels, D32 in the flow 79.9 µm, penetration 760 mm"></a></p>

<a id="spray-as-water"></a>
### 27. Spray drops as water

Spray parcels drawn as true spheres of water, each bending the square
behind it. The cloud is made up to show the drawing. Sky by Poly Haven
(CC0). On `main` since 1.1.0, so it comes with the next release.

<p align="center"><a href="../assets/readme/gallery/spray-as-water.jpg"><img src="../assets/readme/gallery/spray-as-water.jpg" width="880" alt="About a hundred clear round drops of different sizes hang in the air over a city square; the buildings appear upside down in each"></a></p>

<a id="thin-liquid"></a>
### 28. Liquid thinner than the cells

The cells of a two-phase result do not say what shape a thread or a drop
thinner than about two cells has. MurmelCraft keeps its volume and, when
asked, paints it orange, so you know which part of the picture to trust.
The jet is a made-up shape. On `main` since 1.1.0, so it comes with the next release.

<p align="center"><a href="../assets/readme/gallery/thin-liquid.jpg"><img src="../assets/readme/gallery/thin-liquid.jpg" width="880" alt="A blue water jet breaks up over a blue pool inside a box outline; its smallest drops and threads are orange"></a></p>

## Rides and movies

<a id="ride"></a>
### 29. A ride through the junction

The view flies through the pipe along a streamline with a small jet ahead
of it, and you can stop and look around ([how it
works](streamline-ride.md)). The movie is made by `export.movie` with
`motion` `ride`. FoehnCraft's run of the [quick start](quickstart.md)'s pipe junction (a half model, hot water from the branch), coloured by temperature. On `main` since 1.1.0, so it comes with the next release.

<p align="center"><a href="../assets/readme/gallery/ride.webp"><img src="../assets/readme/gallery/ride.webp" width="880" alt="A movie from inside a pipe: a small jet plane flies ahead between coloured streamline tubes through a red pipe down into a blue and green one"></a></p>

<a id="splash-movie"></a>
### 30. The splash as a movie

The [water on a block](#splash), 21 stored steps from 0.24 to
1 s. Drawn live, as in the window, in about two minutes without a graphics
card. On `main` since 1.1.0, so it comes with the next release.

<p align="center"><a href="../assets/readme/gallery/splash.webp"><img src="../assets/readme/gallery/splash.webp" width="880" alt="A movie: a tall column of clear blue water runs down a tank, hits a copper block and shoots up over it in a torn sheet with hundreds of drops, which reach the wall at the far end"></a></p>

<a id="spray-series"></a>
### 31. Spray series

The steps of a FoehnCraft spray run played as a time series (`series.open`, `series.play`).

<p align="center"><a href="../assets/readme/spray-series.gif"><img src="../assets/readme/spray-series.gif" width="800" alt="A movie of the FoehnCraft spray in a duct, seen from the top: the stream of droplets grows from the injector at the upper left across the duct towards the lower wall, step by step, over a slice of the gas coloured by speed"></a></p>

<a id="slideshow"></a>
### 32. Slideshow

The seven tour pictures below as one animated WebP, four seconds each.

<p align="center"><a href="../assets/readme/tour.webp"><img src="../assets/readme/tour.webp" width="880" alt="A slideshow of the MurmelCraft window, seven slides that change every four seconds, on a FoehnCraft result for KoflCraft's Manifold mesh: the mesh shaded with edges; cell types under a flat clip plane with its drag handles; streamline tubes from the inlet coloured by speed; three speed slices through the box with a smooth vorticity iso-surface; a sphere region of interest cut flat and coloured cell by cell by speed; wall shear stress with two measurements and a probe; banded pressure with contour lines in the light theme"></a></p>

## Meshes

<a id="mesh"></a>
### 33. Mesh

The Manifold shaded with edges in one solid colour (green by default): the inlet pipe, its bend and the box. Keys 1 to 4 switch between shaded with edges, shaded, wireframe and feature edges.

<p align="center"><a href="../assets/readme/tour/01-mesh.png"><img src="../assets/readme/tour/01-mesh.png" width="880" alt="The MurmelCraft window with KoflCraft's Manifold mesh shaded green with its edges: the inlet pipe with its bend runs into the box; the model tree on the left, the Properties panel on the right, the view cube top right"></a></p>

<a id="prism-layers"></a>
### 34. Prism layers at a corner

KoflCraft's mesh of the quick start's junction, on its symmetry plane:
layers of thin cells follow the wall round the corner, polyhedra fill the
core.

<p align="center"><a href="../assets/readme/gallery/prism-layers.jpg"><img src="../assets/readme/gallery/prism-layers.jpg" width="880" alt="A green section through a mesh: irregular many-sided cells, and along the wall thin rows of cells that bend round the corner where the branch meets the pipe"></a></p>

<a id="cell-types-under-a-clip-plane"></a>
### 35. Cell types under a clip plane

The mesh coloured by cell type under a flat clip plane, with its drag handles: the slide arrow and the two tilt arcs. Prism layers along the walls, polyhedra in the core.

<p align="center"><a href="../assets/readme/tour/02-cell-types-clip.png"><img src="../assets/readme/tour/02-cell-types-clip.png" width="880" alt="The Manifold coloured by cell type and cut by a flat clip plane through the pipe and the box: prism layers along the walls and polyhedra in the core, the clip plane's slide arrow and tilt arcs in front"></a></p>

<a id="cell-quality"></a>
### 36. Where are the worst cells?

The same mesh coloured by non-orthogonality: pale cells are good, dark red
ones are the few a solver has to work on. Skewness, aspect ratio and others
work the same way, with a histogram and a threshold.

<p align="center"><a href="../assets/readme/gallery/cell-quality.jpg"><img src="../assets/readme/gallery/cell-quality.jpg" width="880" alt="The section of a pipe junction mesh in pale to dark orange, each cell by its non-orthogonality up to 80 degrees; a few dark red cells lie scattered in the core"></a></p>

<a id="inside-colour"></a>
### 37. Grey outside, red inside

A [flanged elbow](../test-fixtures/step/flanged_elbow.step) from a STEP
file, cut open: faces seen from behind are red, so you see at once what is
metal and what is the bore. Each geometry may have its own two colours.
On `main` since 1.1.0, so it comes with the next release.

<p align="center"><a href="../assets/readme/gallery/inside-colour.jpg"><img src="../assets/readme/gallery/inside-colour.jpg" width="880" alt="A grey pipe elbow with two flanges, cut through lengthwise; the inside of the metal shows brick red round the grey bore"></a></p>

<a id="exploded-blocks"></a>
### 38. Blocks pulled apart

KoflCraft's block mesh of a tetrahedron, its blocks moved away from each
other so each can be seen; from the [example chats](chats.md).

<p align="center"><a href="../assets/readme/chats/tetrahedron-exploded.jpg"><img src="../assets/readme/chats/tetrahedron-exploded.jpg" width="880" alt="A tetrahedron made of four hexahedral blocks pulled apart, each in its own colour with its mesh lines"></a></p>

## From CAD to mesh

<a id="flow-openings"></a>
### 39. The openings of a CAD part

Parts are drawn as metal, a solver needs the space inside. MurmelCraft
finds the openings of the shell-and-tube heat exchanger of [test-fixtures](../test-fixtures/step/SHELL_TUBE_HX.step), a STEP file drawn in Fusion, and names them; a click marks one it missed.

<p align="center"><a href="../assets/readme/gallery/flow-openings.jpg"><img src="../assets/readme/gallery/flow-openings.jpg" width="880" alt="The MurmelCraft window with a grey heat exchanger whose pipe ends are marked orange and blue and labelled inlet and outlet; the Flow space step on the right lists them"></a></p>

<a id="flow-space"></a>
### 40. The flow space behind them

The same part one click later: the space the water fills, with a patch for
each opening, ready for KoflCraft.

<p align="center"><a href="../assets/readme/gallery/flow-space.jpg"><img src="../assets/readme/gallery/flow-space.jpg" width="880" alt="The space inside the heat exchanger's shell as a violet body with three coloured ends, inlet and two outlets"></a></p>

<a id="heal-broken"></a>
### 41. A broken surface

A plane through a damaged STL (FoehnCraft's lumpy test ball, with a
hole and triangles turned round): blue is solid, orange is where nobody can
say. The list on the right names each fault and goes to it.

<p align="center"><a href="../assets/readme/gallery/heal-broken.jpg"><img src="../assets/readme/gallery/heal-broken.jpg" width="880" alt="The Heal step of Prepare for meshing: a section through a rounded body, mostly blue, with orange patches where a hole and turned triangles make the inside doubtful; the panel lists the faults in red"></a></p>

<a id="heal-repaired"></a>
### 42. The same surface repaired

After *Repair all as proposed* nothing on the plane is in doubt. MurmelCraft
uses KoflCraft's own code for both, so what passes here meshes there.

<p align="center"><a href="../assets/readme/gallery/heal-repaired.jpg"><img src="../assets/readme/gallery/heal-repaired.jpg" width="880" alt="The same section after the repair: the whole body is blue, no orange is left, and the panel says that nothing on this plane is in doubt"></a></p>

<a id="patch-picking"></a>
### 43. Patch picking

Naming the boundary patches of an STL before KoflCraft meshes it (Boundaries ▸ Define patches, Shift + B): the Smooth tool takes the whole inlet pipe wall in one click; see [patches.md](patches.md).

<p align="center"><a href="../assets/readme/patch-picking.png"><img src="../assets/readme/patch-picking.png" width="880" alt="The MurmelCraft window naming the patches of KoflCraft's Manifold STL: the inlet cap is blue and the outlet named; the Smooth tool has taken the whole inlet pipe wall with its bend in one click, shown in pink and stopping at the inlet cap and at the box; the name popup reads pipe_wall with the role Wall; the patch panel on the right lists the pick tools Flat, Smooth, Normal, Box and Brush, the edge angle of 30 degrees and the patches"></a></p>

<a id="blocking-editor"></a>
### 44. Blocking editor

Blocks for KoflCraft's block mesher, built by hand on an STL: sweep a
section of the duct, extrude faces, connect, split, set the cells. Here the
tee of the [blocking guide](blocking-tutorial.md), six blocks, checked and
saved; `kofl mesh` makes the grid. On `main` (from the release after 1.1.0
on) the editor also opens the blocks of a 2D part in a flat view.

<p align="center"><a href="images/blocking-tutorial/10-the-tee-built-by-hand.png"><img src="images/blocking-tutorial/10-the-tee-built-by-hand.png" width="880" alt="The MurmelCraft window with a see-through tee and six blocks drawn on it in violet, one edge picked in pink; the Blocking panel on the right lists the tools, the picked edge with its 9 cells, and the check: passed, 2816 cells"></a></p>

<a id="gyroid"></a>
### 45. A graded gyroid

A porous structure drawn live from its formula, in copper: walls grow
thicker along x and cells smaller along z. KoflCraft makes the exact surface
and the mesh from the same file.

<p align="center"><a href="../assets/readme/gallery/gyroid.jpg"><img src="../assets/readme/gallery/gyroid.jpg" width="880" alt="A block of copper lattice of smooth winding walls, airy and thin at one end, dense and thick at the other"></a></p>

<a id="gyroid-in-can"></a>
### 46. A gyroid joined into a housing

The structure fills the bore of a can and grows into its wall as one solid,
cut open here.

<p align="center"><a href="../assets/readme/gallery/gyroid-in-can.jpg"><img src="../assets/readme/gallery/gyroid-in-can.jpg" width="880" alt="A metal can cut in half lengthwise, filled with winding walls that run smoothly into its shell, all in shining aluminium"></a></p>

<a id="honeycomb"></a>
### 47. A honeycomb

Channels with six, four or three sides, by pitch or cells per square inch,
as in a catalyst carrier.

<p align="center"><a href="../assets/readme/gallery/honeycomb.jpg"><img src="../assets/readme/gallery/honeycomb.jpg" width="880" alt="A pale ceramic block of six-sided channels side by side, seen from above at an angle"></a></p>

## The window, runs and chat

<a id="light-theme"></a>
### 48. Light theme

Banded pressure with contour lines in the light theme; themes switch live.

<p align="center"><a href="../assets/readme/tour/08-light-theme-pressure.png"><img src="../assets/readme/tour/08-light-theme-pressure.png" width="880" alt="The Manifold in the light theme coloured by pressure in bands with contour lines and its colour bar"></a></p>

<a id="colour-bar-units"></a>
### 49. Values in your units

Click the quantity on a colour bar for its unit, colours, range and lines;
here a temperature in °F. On `main` since 1.1.0, so it comes with the next release.

<p align="center"><a href="../assets/readme/gallery/colour-bar-units.jpg"><img src="../assets/readme/gallery/colour-bar-units.jpg" width="880" alt="The MurmelCraft window with a small result and the menu of its colour bar open: unit K, °C or °F, flat, smooth or banded colours, contour lines, colour map and range"></a></p>

<a id="run-monitor"></a>
### 50. Run monitor

The Run monitor (Shift+L) comparing three FoehnCraft runs of the lid-driven cavity at Re = 100 on 32 × 32, 48 × 48 and 64 × 64 cells, read from their `flow.log`: the continuity residual on a log axis on the left and the largest velocity on the right, the velocity at a probe in the lower-left vortex and the lowest pressure below; the 64 × 64 velocity field beside the window. Made by [tools/readme-runs](../tools/readme-runs/README.md).

<p align="center"><a href="../assets/readme/run-monitor.png"><img src="../assets/readme/run-monitor.png" width="880" alt="The MurmelCraft Run monitor window with three runs of the lid-driven cavity, 32 by 32, 48 by 48 and 64 by 64 cells. The top plot shows the continuity residual falling on a log axis from 0.1 to below 1e-8, faster on the coarser meshes, and on the right axis the largest velocity settling at 0.90, 0.94 and 0.95; the lower plot shows the velocity at a probe in the corner vortex and the lowest pressure. Beside the window, the cavity's velocity magnitude from blue to red under the moving lid"></a></p>

<a id="chat-in-the-window"></a>
### 51. Chat in the window

The docked chat (Shift + S) with the offline typed commands on FoehnCraft's Manifold result: two typed lines hid the walls, cut the result at z, coloured the cut by speed, put arrows on it and turned to the top view, ten steps in two boxes. Made by the ignored test `readme_chat` in `crates/murmel-app/src/readme_pictures.rs`.

<p align="center"><a href="../assets/readme/chats/chat-in-murmelcraft.png"><img src="../assets/readme/chats/chat-in-murmelcraft.png" width="880" alt="MurmelCraft with the chat docked on the right: two typed lines hid the walls, cut the Manifold result at z, coloured the cut by speed, put arrows on it and turned to the top view; each step is listed as done"></a></p>

<a id="ratsch"></a>
### 52. Ratsch

Ratsch, the standalone chat window, meshing the Manifold with KoflCraft 0.6.0, running the laminar case with FoehnCraft 2.2.0 and opening the result in MurmelCraft, each long job allowed once on its card. The steps and their numbers are real; no assistant could sign in where the picture was made, so the answer's sentences were written from those results. Made by the ignored test `readme_picture` in `crates/ratsch/src/window_tests.rs`.

<p align="center"><a href="../assets/readme/chats/ratsch.png"><img src="../assets/readme/chats/ratsch.png" width="880" alt="Ratsch: the message asks to mesh manifold.stl, run the laminar case and report where the air goes and the pressure drop; three steps are done (mesh build 1 min 36 s, flow run 1 min 24 s, mesh open 2.6 s) and the answer gives 138,115 polyhedra, 148 iterations, a top speed of 0.088 m/s and a pressure drop of 0.017 Pa"></a></p>

<a id="spacemouse"></a>
### 53. SpaceMouse

A 3Dconnexion SpaceMouse turning the model about the point under the cursor, with its settings window and live axes; see [spacemouse.md](spacemouse.md).

<p align="center"><a href="../assets/readme/spacemouse.png"><img src="../assets/readme/spacemouse.png" width="880" alt="The MurmelCraft window with the Manifold coloured by patch, its blue inlet at the front, turned by a SpaceMouse; the SpaceMouse window shows the device through the 3Dconnexion driver, object mode, turning about the point under the cursor, the speed and dead zone, the six live axes with twist at plus 0.43 and tilt at plus 0.11, and the commands of the two side buttons, Home view and Fit view"></a></p>
