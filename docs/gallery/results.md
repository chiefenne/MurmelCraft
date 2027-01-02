# Gallery: Results

Part of the [gallery](../gallery.md). Fields of a flow run as colours, sections, lines, arrows and surfaces. How: [post-processing](../post-processing.md).

| # | Picture | How |
|---|---|---|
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

<a id="temperature-section"></a>
## 9. Temperature in bands

FoehnCraft's run of the [quick start](../quickstart.md)'s pipe junction (a half model, hot water from the branch), seen on its symmetry plane: bands of one colour with contour lines
between them show where each temperature reaches. Values in K, as the file
has no unit.

<p align="center"><a href="../../assets/readme/gallery/temperature-section.jpg"><img src="../../assets/readme/gallery/temperature-section.jpg" width="880" alt="The symmetry plane of a pipe junction in colour bands: the red hot branch comes down, bends into the blue cold pipe and spreads downstream through yellow and green to light blue, with contour lines"></a></p>

<a id="a-slice-with-arrows"></a>
## 10. A slice with arrows

A slice across the pipe junction of the [quick start](../quickstart.md#3-cut-through-the-pipe),
coloured by temperature, with velocity arrows in its plane: the water goes
up along the wall and down in the middle, which mixes hot and cold.

<p align="center"><a href="../images/quickstart/swirl.jpg"><img src="../images/quickstart/swirl.jpg" width="880" alt="The MurmelCraft window with a slice across the half pipe, warm in the middle and cold at the wall; arrows go up along the wall and down in the middle"></a></p>

<a id="one-temperature"></a>
## 11. The surface of one temperature

The iso-surface of 320 K in the same junction, inside the see-through pipe:
where the hot branch meets the cold pipe ([quick start, step 4](../quickstart.md#4-where-is-it-hotter-than-)).

<p align="center"><a href="../images/quickstart/hot-core.jpg"><img src="../images/quickstart/hot-core.jpg" width="880" alt="A see-through pipe junction coloured by temperature, red branch, blue main pipe, and the orange surface of 320 K starting at the branch and reaching a little way downstream"></a></p>

<a id="mixing-streamlines"></a>
## 12. Two sets of streamlines

The same run with 60 tubes from the hot inlet and 40 from the cold one,
coloured by the temperature along the way: red turns yellow and green where
the two waters mix.

<p align="center"><a href="../../assets/readme/gallery/mixing-streamlines.jpg"><img src="../../assets/readme/gallery/mixing-streamlines.jpg" width="880" alt="Bundles of thin tubes: red ones come down the branch, blue ones along the pipe; behind the junction they wind round each other and turn yellow, green and light blue"></a></p>

<a id="streamlines"></a>
## 13. Streamlines

Streamline tubes from the inlet, coloured by speed, traced through the cells by fourth-order Runge-Kutta, with the feature edges of the mesh.

<p align="center"><a href="../../assets/readme/tour/04-streamlines.png"><img src="../../assets/readme/tour/04-streamlines.png" width="880" alt="Shaded streamline tubes coloured by speed run from the inlet pipe through the bend into the box, where they spread and turn, inside the feature edges of the Manifold"></a></p>

<a id="vorticity-iso-surface-and-slices"></a>
## 14. Vorticity iso-surface and slices

Three speed slices through the box and a smooth iso-surface of the vorticity magnitude, from least-squares cell gradients.

<p align="center"><a href="../../assets/readme/tour/05-vorticity-iso-slices.png"><img src="../../assets/readme/tour/05-vorticity-iso-slices.png" width="880" alt="Three slices across the box coloured by speed and an orange iso-surface of the vorticity magnitude wrapping the jet from the bend"></a></p>

<a id="vortices"></a>
## 15. Vortices by the Q-criterion

Q is derived from the velocity in MurmelCraft; its iso-surface shows where
the flow turns, coloured by the temperature: the vortex that carries the hot
water away from the branch. The same junction as above.

<p align="center"><a href="../../assets/readme/gallery/vortices.jpg"><img src="../../assets/readme/gallery/vortices.jpg" width="880" alt="A long tube-like surface starts red under the branch of the junction and reaches downstream, turning yellow, green and blue, inside the thin outline of the pipe"></a></p>

<a id="wall-values"></a>
## 16. Values on a wall

The wall shear stress on the pipe's wall alone, with the rest as an
outline: high where the hot jet meets the wall, low in the corner before it.

<p align="center"><a href="../../assets/readme/gallery/wall-values.jpg"><img src="../../assets/readme/gallery/wall-values.jpg" width="880" alt="The inside of the half pipe coloured by wall shear stress: dark blue before the junction, a yellow and red spot at the edge of the branch, green to light blue downstream"></a></p>

<a id="datum-surface"></a>
## 17. A field on a cylinder

A field can be read on a box, a sphere or a cylinder in the flow, or on a
part you add. Here the temperature on a cylinder 5 mm inside the
pipe's wall.

<p align="center"><a href="../../assets/readme/gallery/datum-surface.jpg"><img src="../../assets/readme/gallery/datum-surface.jpg" width="880" alt="A half cylinder inside the outline of the pipe junction, coloured by temperature: dark blue before the branch, a small red spot under it, then a green band that spreads downstream"></a></p>

<a id="calculator"></a>
## 18. A formula of your own

`mag(grad(temperature))` for the [pipe with fins](#pipe-with-fins): how
steeply the temperature changes. It glows along the tips of the fins, where the
air flows closest past cold metal, and is dark in the wake.

<p align="center"><a href="../../assets/readme/gallery/calculator.jpg"><img src="../../assets/readme/gallery/calculator.jpg" width="880" alt="A star of eight thin bright lines round a dark ring on black: the temperature gradient is white at the fins' edges, violet in the air layer round them and drawn out to the right in two faint wakes"></a></p>

<a id="schlieren"></a>
## 19. Schlieren

A shock of Mach 1.22 has run over a cylinder of hydrogen in air and dented
it from behind: dark where the density changes quickly, as in a schlieren
photograph. Computed by
FoehnCraft ([its case](https://github.com/chiefenne/Foehncraft/blob/main/docs/gallery/energy.md)),
the upper half of the channel. Knife edge, colour and shadowgraph are
further looks, also along a line of sight through a 3D result.

<p align="center"><a href="../../assets/readme/gallery/schlieren.jpg"><img src="../../assets/readme/gallery/schlieren.jpg" width="880" alt="A grey picture of a channel: the thick dark outline of a gas bubble, dented from the left like a bean, thin curved waves around it and a pair of dark shocks that run ahead at the right"></a></p>

<a id="pipe-with-fins"></a>
## 20. Pipe with fins

Water in an aluminium pipe with eight fins, warm air across it: the case the chat sets up from one message ([the steps](../chat.md#an-example-a-pipe-with-fins)), meshed by KoflCraft (165,168 cells) and solved by FoehnCraft. First the local fin efficiency on the metal, which a Python script wrote as a field: how far each point of a fin keeps the temperature difference to the air that its root has. Below it the temperature in the middle section. Water at 20 °C and 0.5 m/s, air at 60 °C and 2 m/s; first-order convection, one mesh, not compared with a measurement. Made by [tools/readme-finned-pipe](../../tools/readme-finned-pipe/README.md); the case is also in [KoflCraft's examples](https://github.com/chiefenne/KoflCraft/tree/main/examples/gallery/block/finned-pipe).

<p align="center"><a href="../../assets/readme/finned-pipe-efficiency.png"><img src="../../assets/readme/finned-pipe-efficiency.png" width="800" alt="A grey pipe standing upright with eight thin fins around it, coloured by the local fin efficiency: 1.00, red, where a fin meets the pipe, falling through yellow and green to about 0.95, dark blue, at most of the tips"></a></p>

<p align="center"><a href="../../assets/readme/finned-pipe-temperature.png"><img src="../../assets/readme/finned-pipe-temperature.png" width="800" alt="A section across the pipe coloured by temperature: the water, the pipe and the eight fins are cold and blue near 294 K, the air between the fins is green to orange, and the red air at 333 K flows past from the left and leaves a slightly cooler, darker wake to the right"></a></p>

<a id="region-of-interest"></a>
## 21. Region of interest

A sphere region of interest cut flat, coloured cell by cell by speed: only its cells are shown and computed.

<p align="center"><a href="../../assets/readme/tour/06-region-of-interest.png"><img src="../../assets/readme/tour/06-region-of-interest.png" width="880" alt="A sphere of cells cut flat on one side, coloured cell by cell by speed from blue to red, alone in the view"></a></p>

<a id="measure-and-probe"></a>
## 22. Measure and probe

Wall shear stress on the surface with two measurements (snapped distances) and a probe that reads every field at its point, shown in Properties.

<p align="center"><a href="../../assets/readme/tour/07-measure-probe.png"><img src="../../assets/readme/tour/07-measure-probe.png" width="880" alt="The Manifold coloured by wall shear stress magnitude, with two measurement lines labelled with their lengths and a probe whose field values fill the Properties panel"></a></p>
