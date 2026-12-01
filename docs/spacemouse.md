# SpaceMouse

MurmelCraft reads a 3Dconnexion SpaceMouse (SpaceMouse Wireless, Pro,
Compact, Enterprise, SpaceNavigator, the Universal Receiver) and drives its
own camera with it. The plan and the maintainer's choices (2026-11-29):
raw axes with our own camera motion, macOS first, object mode by default,
left side button Home view, right side button Fit view.

## Where the values come from

`crates/murmel-input` has two sources, both giving six raw axis counts and
a button mask:

| Source | When | How |
|---|---|---|
| driver | macOS with the 3Dconnexion driver installed | its client library, `/Library/Frameworks/3DconnexionClient.framework`, loaded at run time; registered as the executable's name, taking the device over |
| hid | no driver holds the device (macOS without it; Linux and Windows next) | hidapi (MIT), shared open; Multi-axis Controller interfaces of vendor 0x256F (3Dconnexion) or 0x046D (Logitech) |

Nothing of 3Dconnexion ships with MurmelCraft and no SDK header is in the
repository: the HID reports follow the USB HID usage tables, the driver's
calls are declared from its documented interface. `mac_driver.rs` is the
only file of the workspace that allows `unsafe` (the maintainer's card); a
test keeps it so.

The window uses the driver where it is installed, else HID
(`sources::Which::Auto`).

## The puck frame

`murmel_input::Map` turns raw counts into the puck frame, -1..1 at full
deflection (350 counts): x right, y up, z towards you, rotations by the
right-hand rule about those. HID and the Mac driver share one map; the
guided probe confirmed it on the maintainer's iMac (driver, SpaceMouse
through the Universal Receiver) on 2026-11-29.

## Probe

- `murmel spacemouse list`: whether the driver is installed, and the
  six-axis HID devices.
- `murmelcraft --spacemouse-probe`: a small window asks for six moves and
  the side buttons, shows the live axes and prints a report (which raw
  axis each move drove, its sign and peak, the button masks, and whether
  the map matches the built-in one). Use this on a Mac with the driver.
- `murmel spacemouse probe [--source auto|driver|hid|both] [--raw]`: the
  same in a terminal (HID, or the driver with `--app` naming the program
  in front).

## Motion

`murmel_engine::spacemouse::apply` moves the camera by one step: dead zone,
per-axis switch and reverse, dominant axis, a response gentle near rest,
then turns about the pivot and slides and zooms per second at full
deflection, so the frame rate does not matter. The pivot follows
`pivot` in `[spacemouse]`: `cursor` (the default, as a mouse orbit) is the
point of the model under the cursor as the gesture starts, picked once and
kept to the gesture's end (re-picked every frame, the model would slide
under a still cursor and the turn wobble), and the centre of the faces
shown over empty space or with the cursor off the view; `centre` is always
that centre. With `cursor`, a pull or push zooms towards the cursor while
Zoom to cursor (navigation) is on, as the wheel does (`view.move6`
`cursor_ndc`).
Object mode moves the model with the cap; camera mode moves the eye.
Each axis has its own speed besides the speeds of its kind (pan, zoom,
turn), so tilting can be slower than twisting.

The window calls `view.move6` every frame the cap is off its rest; the
gesture is one undo step (the journal group stays open until the cap has
rested 0.25 s). Settings are `[spacemouse]` in settings.toml
(`settings.set_spacemouse`); `spacemouse.status` reads the device, the
settings and the bound buttons.

## Connection

Switching the SpaceMouse off and on in its settings sometimes was the
only way to make it answer on the maintainer's iMac (2026-12-01, with
Fusion 360 running too). So the window now:

- starts the sources once it first has the focus, not on its very first
  frame, while the program may still be coming to the front;
- keeps the driver's library loaded for the whole run (a reconnect only
  unregisters and registers again);
- asks the driver for its device (`ConnexionClientControl` with `3did`)
  1.5 s after connecting; when it names none and nothing has come, it
  connects again, up to three times, 3 s and 6 s apart (`puck::RETRY_S`,
  `MAX_RETRIES`);
- connects again whenever it gets the focus back while the puck has sent
  nothing since the last connection (another program may have held the
  driver meanwhile);
- offers `spacemouse.reconnect` by hand: Settings ▸ Reconnect SpaceMouse,
  Option+M by default (the maintainer's card), and Reconnect in the
  SpaceMouse settings.

`spacemouse.status` gives `link`: the connections made, the source, whether
the device answered since the last one, and the last problem.

## Buttons

Button n is the key `SpaceMouse<n>` of the command table (with modifiers
if you like: `Shift+SpaceMouse1`), so the Shortcuts window records it by
pressing the button, warns when it is taken, and writes it to `[keys]`.
Tips and menus name keyboard keys only. The SpaceMouse window has a
command picker for each button's plain key; it moves the key from the
command that had it (the row shows which one), so it asks no Replace.
