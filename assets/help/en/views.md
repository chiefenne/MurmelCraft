+++
covers = ["view.standard*", "view.orbit*", "settings.orbit*", "view.pan*", "view.rotate*", "ui.view_cube"]
related = ["fit-zoom", "projection", "saved-views"]
chapter = "navigation"
+++
Look along a standard direction: front, back, left, right, top, bottom and the corners between them. The view cube in the viewport does the same with a click on a face, edge or corner.

<!-- more -->

## Standard views and the view cube

- **Home view** returns to the starting view (Home, or R; F fits, so F then R is a full reset).
- The six faces, and the corners between them, are in View ▸ Standard views and in the palette.
- On the **view cube**, a click on a face, edge or corner turns to that view, and the arrows beside it roll or turn the view by 90°.
- **Orbit** and **Pan** commands step the view with the arrow keys when the viewport has the focus.

## How a mouse orbit turns

The list beside the projection in the toolbar chooses how an orbit drag turns the view. It is also in Settings, in the Shortcuts window and in the palette, and it is kept for the next start. Dragging up or down always tilts about the screen's horizontal axis; the styles differ in what a sideways drag turns about.

- **Screen axes** (the default): the axis that points up on the screen when you press the button. It holds until you let go; the next press takes the screen as it then is.
- **Free orbit**: the model's vertical axis, with no stop: tilting goes over the top and all the way round. Once the view is upside down the sideways turn is reversed, so the model still follows the mouse.
- **Nearest axis**: the model axis (X, Y or Z) nearest to the screen's up when you press. From the front that is Z, from the top it is Y.
- **Trackball**: the screen's up axis as it is at every moment, like a ball rolled under your hand. Moving the mouse in circles tilts the horizon.
- **Turntable**: the vertical axis with a level horizon; tilting stops at the top and bottom views.

**Turn about** chooses the point that stays in place: the point under the cursor (on the mesh, a cut, a slice, a surface or an added geometry; through a faded model it takes the slice behind it; beside the model, its middle), the middle of the model, or the middle of the view. The arrow keys always turn about the vertical axis. **Level the horizon** sets a tilted view upright again. The orbit speed is in the Shortcuts window. To compare the styles quickly, give *Next mouse orbit style* a key there.

The views follow the numeric keypad's layout: 1 is the front, 3 the right and 7 the top, with Alt (Option on a Mac).
