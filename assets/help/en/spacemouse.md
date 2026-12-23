+++
covers = ["window.spacemouse", "settings.set_spacemouse", "spacemouse.status", "spacemouse.reconnect", "view.move6"]
related = ["shortcuts", "views", "fit-zoom"]
chapter = "navigation"
+++
A 3Dconnexion SpaceMouse moves the model the way you push the cap: slide it, pull it closer, twist and tilt it. Its side buttons run commands: the left one goes to the home view, the right one fits the view.

<!-- more -->

## SpaceMouse

In **object mode** (the default) the model follows the cap: slide the cap right and the model moves right, pull it towards you and the model comes closer, twist or tilt it and the model turns the same way. As with the mouse, the turns are about the point of the model under the cursor (where it sits as you start moving the cap), or about the centre of what is shown when the cursor is over empty space; pulling and pushing zoom towards the cursor while **Zoom to cursor** is on. **Turn about** in the SpaceMouse settings switches to always the centre. It works on everything that is shown, with or without a mesh: a porous structure, particles or an added geometry alone too. **Camera mode** moves the eye instead, as if you held the camera, for flying through a duct.

**SpaceMouse settings…** sets the speeds (all motion, then panning, zooming and turning), the dead zone (how far the cap moves before anything happens), dominant axis (only the strongest axis moves), and for each of the six axes whether it is on, whether it is reversed and its own speed (so tilting can be slower than twisting). Everything is saved in `[spacemouse]` in settings.toml.

Each button has a command picker in the same window. The buttons are keys of the shortcut table: `SpaceMouse1` is the left side button, `SpaceMouse2` the right one. In **Edit keyboard and mouse shortcuts…** you can also give them commands with modifiers (`Shift+SpaceMouse1`): click Add a key and press the button.

On macOS MurmelCraft talks to the installed 3Dconnexion driver, which holds the device. Without the driver, the device is read directly. The settings in the 3Dconnexion panel do not change MurmelCraft; set it up here.

If the SpaceMouse does not move the model (another program, such as a CAD tool, held the driver as MurmelCraft started), use **Settings ▸ Reconnect SpaceMouse** (Option+M unless you changed it) or **Reconnect** in the SpaceMouse settings: MurmelCraft connects to the driver again, as switching the SpaceMouse off and on does. It also tries again by itself a few times when the driver names no device after a connection, and each time you come back to its window before the SpaceMouse has answered.
