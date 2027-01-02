# Gallery: The window, runs and chat

Part of the [gallery](../gallery.md). Themes, units, devices, running cases and the assistant. How: the [quick start](../quickstart.md), [chat](../chat.md).

| # | Picture | How |
|---|---|---|
| 48 | [Light theme](#light-theme) | View ▸ Theme |
| 49 | [Values in your units](#colour-bar-units) | `display.set_unit` |
| 50 | [Run monitor](#run-monitor) | Shift + L |
| 51 | [Chat in the window](#chat-in-the-window) | Shift + S |
| 52 | [Ratsch](#ratsch) | `ratsch` |
| 53 | [SpaceMouse](#spacemouse) | [docs](../spacemouse.md) |

<a id="light-theme"></a>
## 48. Light theme

Banded pressure with contour lines in the light theme; themes switch live.

<p align="center"><a href="../../assets/readme/tour/08-light-theme-pressure.png"><img src="../../assets/readme/tour/08-light-theme-pressure.png" width="880" alt="The Manifold in the light theme coloured by pressure in bands with contour lines and its colour bar"></a></p>

<a id="colour-bar-units"></a>
## 49. Values in your units

Click the quantity on a colour bar for its unit, colours, range and lines;
here a temperature in °F. On `main` since 1.1.0, so it comes with the next release.

<p align="center"><a href="../../assets/readme/gallery/colour-bar-units.jpg"><img src="../../assets/readme/gallery/colour-bar-units.jpg" width="880" alt="The MurmelCraft window with a small result and the menu of its colour bar open: unit K, °C or °F, flat, smooth or banded colours, contour lines, colour map and range"></a></p>

<a id="run-monitor"></a>
## 50. Run monitor

The Run monitor (Shift+L) comparing three FoehnCraft runs of the lid-driven cavity at Re = 100 on 32 × 32, 48 × 48 and 64 × 64 cells, read from their `flow.log`: the continuity residual on a log axis on the left and the largest velocity on the right, the velocity at a probe in the lower-left vortex and the lowest pressure below; the 64 × 64 velocity field beside the window. Made by [tools/readme-runs](../../tools/readme-runs/README.md).

<p align="center"><a href="../../assets/readme/run-monitor.png"><img src="../../assets/readme/run-monitor.png" width="880" alt="The MurmelCraft Run monitor window with three runs of the lid-driven cavity, 32 by 32, 48 by 48 and 64 by 64 cells. The top plot shows the continuity residual falling on a log axis from 0.1 to below 1e-8, faster on the coarser meshes, and on the right axis the largest velocity settling at 0.90, 0.94 and 0.95; the lower plot shows the velocity at a probe in the corner vortex and the lowest pressure. Beside the window, the cavity's velocity magnitude from blue to red under the moving lid"></a></p>

<a id="chat-in-the-window"></a>
## 51. Chat in the window

The docked chat (Shift + S) with the offline typed commands on FoehnCraft's Manifold result: two typed lines hid the walls, cut the result at z, coloured the cut by speed, put arrows on it and turned to the top view, ten steps in two boxes. Made by the ignored test `readme_chat` in `crates/murmel-app/src/readme_pictures.rs`.

<p align="center"><a href="../../assets/readme/chats/chat-in-murmelcraft.png"><img src="../../assets/readme/chats/chat-in-murmelcraft.png" width="880" alt="MurmelCraft with the chat docked on the right: two typed lines hid the walls, cut the Manifold result at z, coloured the cut by speed, put arrows on it and turned to the top view; each step is listed as done"></a></p>

<a id="ratsch"></a>
## 52. Ratsch

Ratsch, the standalone chat window, meshing the Manifold with KoflCraft 0.6.0, running the laminar case with FoehnCraft 2.2.0 and opening the result in MurmelCraft, each long job allowed once on its card. The steps and their numbers are real; no assistant could sign in where the picture was made, so the answer's sentences were written from those results. Made by the ignored test `readme_picture` in `crates/ratsch/src/window_tests.rs`.

<p align="center"><a href="../../assets/readme/chats/ratsch.png"><img src="../../assets/readme/chats/ratsch.png" width="880" alt="Ratsch: the message asks to mesh manifold.stl, run the laminar case and report where the air goes and the pressure drop; three steps are done (mesh build 1 min 36 s, flow run 1 min 24 s, mesh open 2.6 s) and the answer gives 138,115 polyhedra, 148 iterations, a top speed of 0.088 m/s and a pressure drop of 0.017 Pa"></a></p>

<a id="spacemouse"></a>
## 53. SpaceMouse

A 3Dconnexion SpaceMouse turning the model about the point under the cursor, with its settings window and live axes; see [spacemouse.md](../spacemouse.md).

<p align="center"><a href="../../assets/readme/spacemouse.png"><img src="../../assets/readme/spacemouse.png" width="880" alt="The MurmelCraft window with the Manifold coloured by patch, its blue inlet at the front, turned by a SpaceMouse; the SpaceMouse window shows the device through the 3Dconnexion driver, object mode, turning about the point under the cursor, the speed and dead zone, the six live axes with twist at plus 0.43 and tilt at plus 0.11, and the commands of the two side buttons, Home view and Fit view"></a></p>
