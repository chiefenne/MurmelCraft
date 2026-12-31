+++
covers = ["route.*", "window.route", "window.route_load", "window.route_save", "window.route_record"]
related = ["ride", "slices", "views"]
chapter = "results"
+++
Fly along a path of your own instead of a streamline: set the points, and a smooth curve runs through them.

<!-- more -->

## Set the points

1. Press **Alt+F** (**Flight path**). While its window is open, clicks in the view set points; **Esc** closes it.
2. Click where the path should go. On a slice, a cut, an inlet or an outlet the point lies where you click; on a wall it is put a little off it. A see-through wall does not stop the click: it goes to the slice behind it, or just inside the wall.
3. Or fly the view to a place and press **A**: the point is where you are looking from.

## Take a ready-made shape

**Shape** lays the whole path at once: a straight line from inlet to outlet or along x, y or z, a circle round the model, or a spiral round it.

- Drag the two handles: the ends of a line; the centre of a circle or a spiral, which moves it, and its start, which changes its size.
- Or set the values in the window. **Opening** puts the end of a line in the middle of an opening or another patch.
- **Turn into points** lets you change its points one by one.
- Points you set by hand stay: a shape gets a path of its own.
- If the new shape does not fit in the view, the view steps back until it does.

## Read a path from a file

**File ▸ From a file…** reads a path, **File ▸ Save as CSV…** writes the one shown. A saved path flies exactly the same way through another design, or again next month.

- **A list of points** (CSV, TXT): x, y and z in each row, separated by commas, semicolons, tabs or blanks. A row of names may come first, and a decimal comma is understood.
- **A CAD curve** (STEP): draw the path as a sketch or a wire, a line, arcs or a spline, and export it as STEP. Pieces that touch become one path.
- For a path just read the window asks what the file leaves open: **Numbers in** sets the unit of a list, **Curve** chooses among several curves of a STEP file.
- If the path is far from the model or much too large, the status bar says so and names the unit that would fit.
- The path gets a place of its own; it does not replace one you made.

## Record your own flight

1. Press **Shift+R**, or **Record a flight** in the window. A red dot shows over the view.
2. Fly: turn, move and zoom the view as always, by mouse, keys or SpaceMouse.
3. Press **Shift+R** again, **Esc** or **Stop**. The way you took is a path now, and the flight along it looks where you looked.

- **Smoothing** says how many seconds the smoothing reaches over. More takes out more of the unsteady hand and cuts tight turns; 0 keeps all of it. Right-click it to keep it as your default.
- The flight has the pace of the ride, not that of your hand. Turning on the spot is not kept: make a stop there instead (**X** during the flight).
- The flight sees a wider field than the window, so everything looks smaller; **Field of view** in **Ride settings** changes that.
- **Look at ▸ As you flew** brings your own way of looking back.

## Change points

- Drag a point to move it; one drag is one undo step. It moves in the plane that faces you, so turn the view to move it in depth.
- Click the line to add a point between two others.
- Right-click a point to remove it.
- The table takes typed coordinates.
- **Closed loop** joins the end to the start; the flight then goes round without a seam.

## Look at one place

**Look at** says where the flight looks all the way: the way ahead, the centre, or a place you type. A circle and a spiral look at their centre by themselves, so the model stays in the middle of the view.

## Fly

**Fly along it**, or **Shift+F** while the window is open. Everything of the ride works as on a streamline: stops, views, the object in front, the readout and the movie.

## Good to know

- A path may go through a wall. The window counts the places and the view marks them; move or add a point there if you do not want it.
- With a result, the flight goes as fast as the flow does at each place, and at an even pace where there is none.
- It needs no result and no mesh: a path also leads round an added geometry.
- **Distance from a wall you click** is in percent of the size of the mesh; right-click it to keep it as your default. **Radius** and **Turns** of a shape can be kept too; the radius then follows the size of the model.
- Paths are kept in the session file. Another mesh starts without them: save the path as CSV and read it there. The file has the places only, so a recorded flight then looks ahead.
