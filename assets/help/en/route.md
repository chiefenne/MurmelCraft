+++
covers = ["route.*", "window.route"]
related = ["ride", "slices", "views"]
chapter = "results"
+++
Fly along a path of your own instead of a streamline: set the points, and a smooth curve runs through them.

<!-- more -->

## Set the points

1. Press **Alt+F** (**Flight path**). While its window is open, clicks in the view set points; **Esc** closes it.
2. Click where the path should go. On a slice, a cut, an inlet or an outlet the point lies where you click; on a wall it is put a little off it. A see-through wall does not stop the click: it goes to the slice behind it, or just inside the wall.
3. Or fly the view to a place and press **A**: the point is where you are looking from.

## Change them

- Drag a point to move it; one drag is one undo step. It moves in the plane that faces you, so turn the view to move it in depth.
- Click the line to add a point between two others.
- Right-click a point to remove it.
- The table takes typed coordinates.
- **Closed loop** joins the end to the start; the flight then goes round without a seam.

## Fly

**Fly along it**, or **Shift+F** while the window is open. Everything of the ride works as on a streamline: stops, views, the object in front, the readout and the movie.

## Good to know

- A path may go through a wall. The window counts the places and the view marks them; move or add a point there if you do not want it.
- With a result, the flight goes as fast as the flow does at each place, and at an even pace where there is none.
- It needs no result and no mesh: a path also leads round an added geometry.
- **Distance from a wall you click** is in percent of the size of the mesh; right-click it to keep it as your default.
- Paths are kept in the session file. Another mesh starts without them.
