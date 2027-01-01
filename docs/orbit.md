# How a mouse orbit turns

Five styles, chosen in the toolbar, in Settings, in the Shortcuts window or
with `settings.set_bindings` (`orbit`, kept in `navigation.toml`). A drag up
or down tilts about the screen's right axis in all of them. They differ in
the axis a sideways drag turns about:

| `orbit` | In the window | The axis | When it is taken | Horizon |
|---|---|---|---|---|
| `screen_at_press` (default) | Screen axes | the screen's up | when the button goes down | may lean |
| `free` | Free orbit | the world's up (Z), reversed while upside down | fixed | never leans, may be upside down |
| `nearest_axis` | Nearest axis | X, Y or Z, the one nearest to the screen's up | when the button goes down | stands along a model axis, unless the view leaned before |
| `trackball` | Trackball | the screen's up | at every step | leans after circles of the mouse |
| `turntable` | Turntable | the world's up (Z); the tilt stops at the poles | fixed | level |

`orbit_pivot` says which point stays where it is: `cursor` (the point under
the pointer at the press, of the mesh, a cut, a slice, a surface or an added
geometry; through see-through faces the first opaque thing behind them;
beside the model its middle), `model` (the middle
of what is shown) or `view` (the middle of the view). `orbit_speed` is in
degrees per pixel. *Level the horizon* (palette and toolbar list) sets the
roll to zero.

The axis taken at the press is `Camera::press_axis`; the window passes it
with every step as `axis` of `view.orbit`. Without that the style would be
the trackball. `view.orbit` without a `style` (scripts, assistants, the
arrow keys) turns about the world's up, as `free`, or as `turntable` when
the mouse is set to it.

## Sources

- Chen, Mountford, Sellen, *A study in interactive 3-D rotation using 2-D
  control devices*, SIGGRAPH 1988
  ([paper](https://www.microsoft.com/en-us/research/uploads/prod/2016/08/3-d-rotation-88.pdf)):
  turning about the screen's two axes with the two directions of a mouse.
- Henriksen, Sporring, Hornbæk, *Virtual trackballs revisited*, IEEE TVCG
  2004 ([copy](https://core.ac.uk/download/269088256.pdf)): a comparison of
  the methods.

## Patents

Searched on 2027-01-01: mouse rotation of a view, virtual trackball and
arcball, a rotation axis chosen at the start of a drag, the model axis
nearest to the screen's vertical.

| Patent | State | What its independent claims need | Here |
|---|---|---|---|
| [US 8,314,789](https://patents.google.com/patent/US8314789B2/en), navigation system for a 3D virtual scene | active to 2031 | the speed of a *pan* set from the point of the model under the cursor | no pan is changed here |
| [US 2007/0206030](https://patents.google.com/patent/US20070206030A1/en), manipulation of a part | abandoned application | a centre of rotation on the surface with a map of spherical coordinates | no such map |
| [US 5,019,809](https://image-ppubs.uspto.gov/dirsearch-public/print/downloadPdf/5019809), two-dimensional emulation of a three-dimensional trackball | of 1991, claims not read | – | no ball with an inside and an outside is built: a drag turns the same wherever on the screen it starts |

No claim read covers turning about an axis taken from the screen or the
model at the press. A ball grabbed on the screen (arcball) is left out for
the last row's sake.
