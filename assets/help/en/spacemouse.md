+++
covers = ["window.spacemouse", "settings.set_spacemouse", "spacemouse.status", "view.move6"]
related = ["shortcuts", "views", "fit-zoom"]
chapter = "navigation"
+++
A 3Dconnexion SpaceMouse moves the model the way you push the cap: slide it, pull it closer, twist and tilt it. Its side buttons run commands: the left one goes to the home view, the right one fits the view.

<!-- more -->

## SpaceMouse

In **object mode** (the default) the model follows the cap: slide the cap right and the model moves right, pull it towards you and the model comes closer, twist or tilt it and the model turns the same way about the target. **Camera mode** moves the eye instead, as if you held the camera, for flying through a duct.

**SpaceMouse settings…** sets the speeds (all motion, then panning, zooming and turning), the dead zone (how far the cap moves before anything happens), dominant axis (only the strongest axis moves), and for each of the six axes whether it is on and whether it is reversed. Everything is saved in `[spacemouse]` in settings.toml.

The buttons are keys of the shortcut table: `SpaceMouse1` is the left side button, `SpaceMouse2` the right one. Give them any command in **Edit keyboard and mouse shortcuts…**, with modifiers if you like (`Shift+SpaceMouse1`).

On macOS MurmelCraft talks to the installed 3Dconnexion driver, which holds the device. Without the driver, the device is read directly. The settings in the 3Dconnexion panel do not change MurmelCraft; set it up here.
