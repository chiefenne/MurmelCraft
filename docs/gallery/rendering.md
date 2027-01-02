# Gallery: Light and materials

Part of the [gallery](../gallery.md). Glass, metal, water and fire, live in the window or with the light followed ray by ray. How: [ray tracing](../ray-tracing.md), [liquids](../liquid.md), [picture export](../export.md).

| # | Picture | How |
|---|---|---|
| 1 | [Water, ray traced](#splash) | `particles.set` `form` `surface`, material `water`, `ray_traced` |
| 2 | [A heat exchanger in glass and copper](#glass-exchanger) | `geometry.add`, `render.material`, `ray_traced` |
| 3 | [Six materials](#materials) | `render.material` `preset` |
| 4 | [A water jet under a sky of your own](#water-jet) | `liquid.set`, `render.set` `sky` |
| 5 | [The live picture and the ray-traced one](#live-and-traced) | `export.image` `ray_traced` |
| 6 | [Fire and smoke](#fire) | `gas.set` |
| 7 | [The same fire in the window](#fire-window) | Alt + G |
| 8 | [A cutout into the housing](#cutout) | `cutout.set` (Alt + O) |

<a id="splash"></a>
## 1. Water, ray traced

A column of water has run down a tank and hit a block. The flow is
computed: FoehnCraft's SPH module, 82,350 particles ([its
case](https://github.com/chiefenne/Foehncraft/blob/main/docs/gallery/particles.md)).
MurmelCraft draws one smooth surface round the particles and follows the
light through it, so the block shows through the water, bent as water
bends it ([how the surface is made](../liquid.md#the-liquid-of-sph-particles),
[how the light is followed](../ray-tracing.md)). On `main` since 1.1.0, so it comes with the next release.

<p align="center"><a href="../../assets/readme/gallery/splash.jpg"><img src="../../assets/readme/gallery/splash.jpg" width="880" alt="A sheet of clear blue water rushes over a pale floor from a tall column, hits a copper block and shoots up over it in a torn wall with drops above"></a></p>

<a id="glass-exchanger"></a>
## 2. A heat exchanger in glass and copper

Each part of the shell-and-tube heat exchanger of [test-fixtures](../../test-fixtures/step/SHELL_TUBE_HX.step), a STEP file drawn in Fusion, is a geometry of its own with a
material of its own: the shell glass, the tubes copper, the plates steel.
Light goes through the glass and comes back from the metal behind it. The
shapes are CAD, nothing is computed here. On `main` since 1.1.0, so it comes with the next release.

<p align="center"><a href="../../assets/readme/gallery/glass-exchanger.jpg"><img src="../../assets/readme/gallery/glass-exchanger.jpg" width="880" alt="A shell-and-tube heat exchanger lying on a pale floor: through the clear glass shell with its four glass pipe ends one sees a bundle of shining copper tubes held by steel plates"></a></p>

<a id="materials"></a>
## 3. Six materials

One flanged elbow in chrome, gold, copper, brushed steel, ceramic and
glass, six of the 20 ready materials; each also takes its own colour,
roughness, clear coat and opacity. Ray traced in the studio light. The
materials and the live picture are in the release, the ray tracing comes
with the next one.

<p align="center"><a href="../../assets/readme/gallery/materials.jpg"><img src="../../assets/readme/gallery/materials.jpg" width="880" alt="Six copies of a flanged pipe elbow on a pale floor: chrome, gold and copper in front, brushed steel, white ceramic and clear glass behind, each with reflections of the studio lights"></a></p>

<a id="water-jet"></a>
## 4. A water jet under a sky of your own

The liquid of a two-phase (volume-of-fluid) file as one closed surface that
keeps its volume, lit by a photographed sky that also shows behind it. The
jet is a made-up shape, not a computed flow. The sky is by Poly Haven (CC0);
any panorama in the `.hdr` format works. On `main` since 1.1.0, so it comes with the next release.

<p align="center"><a href="../../assets/readme/gallery/water-jet.jpg"><img src="../../assets/readme/gallery/water-jet.jpg" width="880" alt="A jet of clear water breaks into ligaments and drops above a shallow pool; a park with trees shines through the water, upside down in the drops"></a></p>

<a id="live-and-traced"></a>
## 5. The live picture and the ray-traced one

Left what the window draws while you turn the model, right the same view
with the light followed ray by ray: water, oil and steel. The live picture
bends light once behind a clear body; the traced one follows it through all
of them, with soft shadows and light from every side. The liquid is the
made-up jet from above. On `main` since 1.1.0, so it comes with the next release.

<p align="center"><a href="../../assets/readme/gallery/live-and-traced.jpg"><img src="../../assets/readme/gallery/live-and-traced.jpg" width="880" alt="Three pairs of pictures, live at the left and ray traced at the right: a water jet over a pool, the same in golden oil, and a steel pipe elbow; the traced ones have soft shadows, darker oil and truer reflections"></a></p>

<a id="fire"></a>
## 6. Fire and smoke

Flames in the colour of a glowing body at their temperature (Planck's law)
and smoke that takes light away, from the temperature and the soot of a
result; the flames light the crates and the container round them. The
fields here are made up to show the drawing, no fire was computed. On `main` since 1.1.0, so it comes with the next release.

<p align="center"><a href="../../assets/readme/gallery/fire.jpg"><img src="../../assets/readme/gallery/fire.jpg" width="880" alt="A freight container cut open at the side, lit from inside by yellow and orange flames under its roof; crates stand on the floor and dark smoke rises through a hole in the roof"></a></p>

<a id="fire-window"></a>
## 7. The same fire in the window

The live picture, with the window that sets it: fire, glow, smoke and fog,
each from one field with its own start and end. On `main` since 1.1.0, so it comes with the next release.

<p align="center"><a href="../../assets/readme/gallery/fire-window.jpg"><img src="../../assets/readme/gallery/fire-window.jpg" width="880" alt="The MurmelCraft window with the burning container and the Fire, smoke and fog window over it, which has a section each for fire, glow, smoke and fog with field, range, brightness and density"></a></p>

<a id="cutout"></a>
## 8. A cutout into the housing

A box takes a corner out of the shell and leaves the tubes and plates
inside alone. What is cut shows red, so metal and hollow read at a glance.
Moving the box is instant: the cut is made on the graphics card. The part is
the shell-and-tube heat exchanger of [test-fixtures](../../test-fixtures/step/SHELL_TUBE_HX.step), a STEP file drawn in Fusion.

<p align="center"><a href="../../assets/readme/gallery/cutout.jpg"><img src="../../assets/readme/gallery/cutout.jpg" width="880" alt="A grey heat exchanger with a corner of its shell cut away, the cut edge red; inside, rows of copper tubes run through plates"></a></p>
