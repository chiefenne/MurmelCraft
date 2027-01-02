# Session files

A session file keeps what the viewer shows, so a view of a mesh can be
saved, shared and opened again (UI spec, viewer tools: `session.save`,
`session.load`). It is JSON with the extension `.murmel`.

| Where | How |
|---|---|
| Window | Ctrl + S saves (it asks for a file the first time, then saves there again); Ctrl + Shift + S saves under a new name. Ctrl + O opens session files as well as meshes; the palette has "Load session…". Dropping a `.murmel` file on the window, or `murmelcraft view.murmel`, loads it. |
| CLI | `murmel call session.save --input '{"path": "view.murmel"}'`, `murmel call session.load --input '{"path": "view.murmel"}'` |
| MCP | the same tools; the mesh inside a session file must lie within the server's roots ([mcp.md](mcp.md)). |

## What it holds

```json
{
  "format": "murmelcraft.session",
  "format_version": "1.2",
  "mesh": {
    "path": "foehncraft.vtu",
    "absolute": "/cases/channel/foehncraft.vtu",
    "blake3": "…"
  },
  "camera": {"target": [2, 1, 0.5], "distance": 6.1, "yaw_deg": -12, "pitch_deg": 22.8,
             "projection": "perspective_ortho_faces", "fov_deg": 30, "snapped": false, "roll_deg": 0},
  "display": {
    "color_by": "quality", "render_mode": "shaded", "metric": "skewness", "threshold": 0.2,
    "pick": "cell",
    "hidden": ["patch:walls"], "isolated": [], "selection": ["patch:inlet", "cell:7"],
    "colors": {"patch:outlet": "#123456"},
    "clips": [
      {"origin": [2.01, 1, 0.5], "normal": [1, 0, 0], "mode": "flat", "enabled": true},
      {"origin": [2, 1, 0.5], "normal": [0, -1, 0], "mode": "crinkle", "enabled": false}
    ]
  },
  "colors": {"solid": "#336699"},
  "view_cube": {"placement": "bottom_left", "auto_hide": false, "distance_px": 120, "position": null},
  "views": [
    {"name": "Inlet close up", "camera": {"target": [0, 1, 0.5], "distance": 2.4, "yaw_deg": -40,
      "pitch_deg": 15, "projection": "perspective_ortho_faces", "fov_deg": 30, "snapped": false, "roll_deg": 0}}
  ]
}
```

- **Mesh.** `path` is relative to the session file's folder, so a case
  folder moved as a whole still opens; `absolute` is tried when the
  relative path does not exist (a session file moved on its own). A
  multi-file mesh (an OpenFOAM `polyMesh`) has the digest of all its files,
  as `mesh.info` shows it. A session without a mesh closes the open one.
- **Items** are named by the ids of the tree and the tools (`patch:walls`,
  `zone:core`, `kind:prism`, `cell:7`, `face:12`), never by index, so a
  mesh written again with the same names keeps its view.
- **Clip planes** (format 1.2) are `display.clips`, in the order they
  were added; `clip:1` in `selection` is the first. A 1.0 or 1.1 file has
  one plane in `display.clip`, which loads as `clip:1`.
- **Fields** (format 1.4) are `display.field`, the field shown when
  `color_by` is `field` (`{"name": "velocity", "component": "magnitude"}`),
  and `display.field_styles`, one style per field: `mode` (`flat`,
  `smooth`, `banded`), `bands` (2 to 64), `lines` and `line_count` (1 to
  64), `map` (a colour map id, or left out for automatic), `reverse` and
  `range` (`field`, `shown`, `symmetric`, `{"fixed": {"min": 0, "max": 2}}`
  or, since format 1.17, `steps`: over every step of the open time
  series).
  A field the result does not have is skipped as `field:<name>` and the
  colour falls back to solid. The values themselves are read from the
  result file again, never stored.
- **Slices and iso-surfaces** (format 1.5) are `display.slices`
  (`{"origin": [2, 1, 0.5], "normal": [1, 0, 0], "enabled": true}`, plus
  `count` and `spacing` for a series of parallel planes centred on
  `origin`), `display.isos` (`{"field": {"name": "speed", "component":
  "magnitude"}, "value": 1.2, "enabled": true, "color": "solid"}`, with
  `color` `solid` or `field`; an own colour is in `colors` as `iso:1`)
  and `display.mesh_look` (`see_through` or `faces`; left out for the
  faint outline: the look the geometry takes when results first show;
  before 1.22 the mesh's look while they show). At most 8 of each and 64
  planes in a series. An iso-surface of a field the result does not have
  is skipped as `field:<name>`. The geometry is computed again on
  loading, never stored.
- **Vector arrows** (format 1.6) are `display.arrows` (`{"field":
  "velocity", "enabled": true}`, plus `surface` and `in_plane` when on,
  `density` (4 to 200 across each slice, left out for 40; 25 across the
  whole mesh before 1.10), `scale` (above 0 up to 100, left out for 1),
  `length` (format 1.10: `magnitude`, `equal`, or left out for `floor`)
  and `color` (`solid`, `field`, or `magnitude`, the default from 1.10:
  their own magnitude with a colour bar of their own); an own colour is
  in `colors` as `arrows`). Files before 1.10 open with the newer
  defaults: denser and with a floor on the length. Arrows of a field the
  result does not have, or of a scalar, are skipped as `field:<name>`.
  The arrows are computed again on loading, never stored.
- **Streamlines** (format 1.9) are `display.streams`, in the order they
  were added (`stream:1` is the first): `{"field": "velocity", "seed":
  {"shape": "line", "from": [0.2, 0.1, 0.5], "to": [0.2, 1.9, 0.5]},
  "enabled": true, "count": 50, "color": {"name": "velocity",
  "component": "magnitude"}}`. The seed shapes are `line` (`from`,
  `to`), `sphere` (`centre`, `radius`), `patch` (`patch`, a patch's name)
  and `plane` (`origin`, unit `normal`); `count` runs from 1 to 1000.
  Left out for their defaults: `direction` (`forward`, `backward`, or
  `both` by default), `max_length` (three times the mesh's diagonal),
  `look` (`lines`, or `tubes`), `radius` (the tubes', a 400th of the
  diagonal), `arrowheads` (false) and `color` (left out for the solid
  colour; an own colour is in `colors` as `stream:1`). At most 8. A set
  traced through a field the result does not have or a scalar, coloured
  by a missing field, or seeded on a missing patch is skipped as
  `stream:<n>`. The lines are traced again on loading, never stored.
- **Spray parcels** (format 1.12) are `display.parcels`: `{"path":
  "spray/parcels_000300.vtkhdf", "enabled": true, "color": {"name":
  "diameter", "component": "magnitude"}, "size": "diameter", "scale": 1.0,
  "map": null, "reverse": false, "range": "field"}`, with the filters
  `diameter` (`[min, max]` in metres) and `injector` when set. `path` is
  relative to the session file's folder, as the mesh's, and
  `display.parcels_absolute` holds the absolute one; loading tries the
  relative path first. `color` left out (or null) is the solid colour; an
  own colour is in `colors` as `parcels`. `size` is `fixed` or
  `diameter`, `scale` above 0 up to 100. The parcels are read from their
  file again on loading, never stored; a file that cannot be read is
  skipped as `parcels:<path>`.
- **SPH particles** (format 1.39) are `particles`, beside `display`
  because they need no mesh: `{"path": "sph/particles_000300.vtkhdf",
  "enabled": true, "show": "fluid", "body": null, "color": {"name":
  "velocity", "component": "magnitude"}, "scale": 1.0, "slab": null,
  "map": null, "reverse": false, "range": "field"}`, as `particles.set`
  takes them, with `particles_absolute` beside. A slab is `{"normal",
  "at", "thickness"}` in metres. Since format 1.40 `form` is `spheres` or
  `surface`, `detail` 1, 2 or 4, and `section` `{"normal", "at", "cut"}`
  with `cut` `none`, `above` or `below`; an older file has spheres and no
  section. Since format 1.57 `fluid` is the number of the fluid that shows
  (left out: all of them, the densest as the liquid) and `thin` tells thin
  liquid apart; an older file has neither. Since format 1.58 `material` is
  what the liquid's surface is made of (left out: as every surface). The surface is made again, never stored. The particles are read from their file
  again on loading; a file that cannot be read is skipped as
  `particles:<path>`.
- **Injector devices** (format 1.20) are `display.devices`: `{"path":
  "spray/devices.vtu", "enabled": true, "surface": true, "axes": true,
  "cones": true}`, FoehnCraft's device file (`devices.open`, or the
  `static.devices` of a series), its path relative to the session file's
  folder with `display.devices_absolute` beside, as the parcels'. An own
  surface colour is in `colors` as `devices`. The devices are read from
  their file again on loading; a file that cannot be read is skipped as
  `devices:<path>`. A 1.19 file has none and loads unchanged.
- **Patch colours** (format 1.21) are `display.patch_colors`, the colour
  each patch started from (by name from its surface or the memory of
  patch colours, else the palette), and `display.color_off`, the patches
  whose colour is switched off (`display.color_switch`), both by tree id.
  Loading puts them back, so the session looks as it did even when the
  remembered colours changed since. A 1.20 file has neither: its patches
  start as when the mesh opens, all switched on.
- **The case's geometry** (format 1.22) is `display.geometry`:
  `{"shown": false, "look": "outline", "switched": true}`, its eye
  (`shown`, left out when shown), its look (`faces` or `outline`) and
  whether that look was set (`switched`: by the first results shown or by
  `geometry.set`; left out when not yet). A 1.21 file has none: the
  geometry starts as a new mesh's, which draws it as that file did, and
  `mesh` among its hidden items hides the geometry only, so its slices
  and iso-surfaces still show.
- **See-through** (format 1.23): `display.geometry.look` may be
  `see_through`, and `display.geometry.opacity` is the see-through
  geometry's opacity (left out at 0.25). `display.opacity` holds the
  results drawn see-through by tree id (`{"slice:2": 0.4, "arrows":
  0.6}`; left out when all are opaque). `display.mesh_look` is written
  unless it is `outline`, so a file before 1.23 without it still means
  the outline, and a new session's results turn the geometry
  see-through.
- **Surface values** (format 1.24) are `display.surfaces`:
  `[{"patches": ["wall"], "enabled": true}]`, `patches` left out for
  every patch; their opacity is in `display.opacity` as `surface:1`. A
  patch the mesh does not have is skipped as `patch:<name>`, and surface
  values left with none as `surface:<n>`. When they switched the field
  on, `display.color_before` (format 1.46) is the colour mode that comes
  back once they are removed.
- **Inside colours** (format 1.47) are `display.sides`: `{"on": true,
  "mesh": true, "inside": {"geometry:1": "#3366AA"}, "swapped":
  ["patch:body"]}`, left out as a new session starts them (on, the
  volume mesh without). A file before 1.47 starts them so too: its added
  geometries show the inside colour.
- **The surface of the volume mesh** (format 1.48) is
  `display.mesh_surface`: `{"shown": true, "look": "faces", "lines":
  "features", "outer_only": true, "color": "patch"}`, left out as a new
  session starts it. Shown, the mesh's own eye is off. Its colour,
  inside colour and material go by the id `geometry:surface`.
- **Added geometries** (format 1.25) are `display.added`: `[{"path":
  "car.stl", "look": "see_through", "opacity": 0.4}]`, each path relative
  to the session file's folder as the mesh's is, with the absolute paths
  in `display.added_absolute` in the same order; `shown` is written only
  when false. Loading reads each file again; one that cannot be read is
  skipped as `geometry:<path>`. Their colours are in `display.colors` as
  `geometry:1` on. Since format 1.38 an entry of scenery round the model
  has `"scenery": true`, and one with a size factor `"scale": 1000.0` (its
  file may be a STEP file, read in metres).
- **Clip targets and cutouts** (format 1.26): a clip plane's
  `targets` is written unless it cuts everything: `"geometry"`,
  `"results"` or `{"items": ["geometry:case", "slice:2"]}`.
  `display.cutouts` holds the cutouts: `[{"shape": "box", "centre": [0,
  0, 0], "size": [1, 1, 2], "axis": [0, 0, 1], "enabled": true}]`, with
  `invert` written only when true and `targets` only when it is not
  `"geometry"`. A cutout whose size or axis is unusable is skipped as
  `cutout:<n>`.
- **Datum surfaces** (format 1.27) are `display.datums`: `[{"shape":
  "sphere", "centre": [0, 0, 0], "size": [1, 1, 1], "axis": [0, 0, 1],
  "enabled": true}]`, with `"geometry": 1` for one on `geometry:1`
  (its shape then unused). One whose shape is unusable, or whose
  geometry is not there, is skipped as `datum:<n>`; their opacity is in
  `display.opacity` as `datum:1`.
- **Schlieren image** (format 1.28) is `display.schlieren`:
  `{"image": {"look": "exponential", "sensitivity": 3.0, "angle": 0.0,
  "light": [0, 0, -1], "up": [0, 1, 0]}}`, with `source` written when a
  field is named and `before` (the colouring to go back to) while it is
  shown. Its field `schlieren` is in the list of made fields, so loading
  makes it again; an image whose field cannot be made is skipped as
  `schlieren`. Since format 1.29 the image holds `line_of_sight`
  (`true`: along the line of sight through the volume) and the
  schlieren image holds `projection_before`, the view's projection to go
  back to, while the image along the line of sight keeps the view
  orthographic.
- **Plane handles** (format 1.30): `display.hide_handles` is `true`
  while the dashed outline and the drag handles of the clip planes and
  slices are hidden (`display.handles`); left out when they show.
  A slice holds `"no_arrows": true` (also 1.30) when the vector arrows
  are kept off it (`slice.set` `arrows`).
- **Chats** (format 1.31) are `chats`: each chat's `id`, `title`,
  `provider`, the tokens counted and its `entries` in order: `{"entry":
  "user", "text": "view top"}`, `{"entry": "assistant", "text": …}`,
  `{"entry": "call", "id": "c1", "tool": "view.standard", "input": {…},
  "state": "finished", "kind": "look", "summary": "done", "result": {…},
  "step": 3}`, `{"entry": "ask", …, "answer": "once"}` and `{"entry":
  "note", "text": "stopped"}` ([chat.md](chat.md)). No key and no
  picture is ever written. Loading brings the chats back and shows the
  last one.
- **Render settings** (format 1.34) are `look`: `{"environment": "studio",
  "exposure": 0.5, "follow_view": true, "material": {"color": "#c4c5c4",
  "metallic": 1.0, "roughness": 0.05, "clearcoat": 0.0,
  "clearcoat_roughness": 0.0, "opacity": 1.0}}`, written only when it
  is not the head light with the matte material; `color` is left out
  when the item keeps its own colour. An item's own material is in
  `display.materials` by item id (`"slice:1": {…}`). A file without
  `look` leaves the light as it is.
  Since format 1.36 it holds `smooth` (`true`: smooth shading) and
  `crease_deg` (30: faces more than this apart keep a sharp edge).
  Since format 1.37 it holds `up` (`"z"`, or `x`, `y`, `-x`, `-y`,
  `-z`: the model's up direction) and `floor`: `{"shown": true,
  "material": {…}, "height": 0.0}` (the visible floor, its height above
  the model's lowest point in model units).
  Since format 1.35 the look holds `shadows`: `{"sun": true,
  "azimuth": -45.0, "elevation": 35.0, "ground": true, "occlusion":
  0.6}` (the sun's place in degrees, whether it casts shadows, the
  ground's shadow and the strength of the ambient occlusion).
  Since format 1.59 `environment` can be `sky`, a sky of your own: `sky`
  is its file (`"harbour.hdr"`), relative to the session file's folder as
  the mesh is, with `sky_absolute` beside it, and `sky_behind` (`true`)
  shows it behind the model. A sky whose file cannot be read leaves the
  light outdoors, and loading names the file.
- **Blocking** (format 1.44) is `blocking`, the block topology open in
  the Blocking editor ([blocking.md](../assets/help/en/blocking.md)):
  `{"path": "tee/topo.json", "absolute": "/cases/tee/topo.json",
  "look": {"hidden": "dimmed", "dim": 0.55, "fade": 0.45, "halos": true,
  "rock": true, "wall_opacity": 0.35, "line_px": 2.0, "corner_px": 7.0,
  "inset": 0.0, "cells": 8}, "filter": "any"}`; the look's `inset` (the
  depth of a clicked wall corner inside the wall) and
  its `cells` (the cells along each edge of a new block) are part of it.
  Development builds wrote it as 1.32 to 1.34; those files open too. The path is kept twice as the mesh's is. Loading
  opens the topology again with its look and pick filter; the wall's look
  comes back with the display. The selection inside it is not kept.
- **Time series** (format 1.13) are `series`: `{"path":
  "output/spray_duct", "absolute": "/runs/output/spray_duct", "step":
  150, "rate": 4.0, "loop": true}`, the manifest (`series.json`) or the
  output folder given to `series.open`, relative to the session file's
  folder as the mesh is, with the absolute path beside it; the step
  shown and the player's rate and loop. The mesh and the parcels saved
  are those of that step. Loading reads the series again and stands at
  the step, paused; a series that cannot be read is skipped as
  `series:<path>`.
- **Regions of interest** (format 1.7) are `display.regions`, in the
  order they were added (`region:1` is the first): `{"shape": {"kind":
  "box", "center": [2, 1, 0.5], "size": [1, 1, 1]}, "enabled": true}`.
  The kinds are `box` (`center`, `size`), `sphere` (`center`, `radius`),
  `slab` (`origin`, unit `normal`, `thickness`), `zone` (`zone`, a cell
  zone's name), `patch` (`patch`, `layers` from 1 to 64) and `cells`
  (`cells`, ids, and `rings` from 0 to 64). `"cut": "flat"` (format
  1.8; left out for whole cells) clips a box, sphere or slab region's
  border cells to the shape. At most 16. A region whose
  zone, patch or cells the mesh lacks is skipped as `region:<n>`. The
  cells a region takes are found again on loading, never stored.
- **Saved views** (format 1.1) are the named cameras of the model tree's
  "Saved views" (`views.save`, `views.go`, `views.rename`,
  `views.delete`), in the order they were saved. A 1.0 file has none and
  still loads; a file without views leaves the key out. Names are 1 to 64
  characters, unique, without control characters.
- **The mesh's digest** (format 1.15) is `mesh.blake3`, the BLAKE3 hash
  of the mesh file (of a polyMesh, of its files listed as `b3sum` prints
  them). A mesh whose KoflCraft evidence is format 1.0 is checked with
  SHA-256 and saved as `mesh.sha256`, as every session before 1.15 was.
  Loading compares the digest with the hash it names, so an older
  session still finds its mesh unchanged (its SHA-256 is taken once and
  remembered in `checked-files.json`).
- **The resolution of a STEP file** (format 1.41) is `mesh.resolution`,
  `{"preset": "fine", "angle_deg": 3.0}` with `chord` and `max_edge` in
  metres, as `step.set_resolution` takes it; left out for the normal one.
  A STEP geometry beside the mesh keeps its own as `resolution`. The
  faces are cut again on loading, never stored.
- **The unit of a surface model** (format 1.45) is `mesh.unit` (`"mm"`,
  `"cm"`, `"m"` or `"in"`), the unit a person chose; left out while it is
  the file's own, or millimetres for an STL. The factor of an added
  geometry is always in the file, so older sessions look as they did.
- **The ride along a streamline** (format 1.49) is `display.ride`, left
  out while there is none: `track` (`{"line": {"stream": 1, "line": 3}}`
  or `{"through": {"field": "velocity", "point": [x, y, z]}}`), `how` (the
  view, horizon, pace and seconds, as `ride.set` takes them) and `stops`,
  each with its place `at` as a share of the line's length, its `hold`,
  its `looks` (views with `yaw_deg`, `pitch_deg` and `seconds`, or a full
  `turn`) and `circle`. A session saved during a ride keeps the view before it.
  `object` (format 1.50) is what flies in front: `shown`, `shape`, `size`,
  `color` and `material`, and `own` for a file of your own, with its `path`
  relative to the session file's folder, its `nose` and its `top`
  (`display.ride_object_absolute` has where it lay). The file is read again
  on loading; while it is missing the `shape` flies, and the loading says so.
  `how.readout` (format 1.51) shows or hides the readout, and `value` names
  its field, left out while it is chosen by itself.
- **Flight paths of your own** (format 1.52) are `display.routes`, left
  out while there are none: each with its `points`, `closed`, `shown`,
  `height` (how far off a wall a click puts a point, a share of the size of
  the mesh) and its `name`, if it has one. The `track` of a ride along one
  is `{"route": {"route": 1}}`, counted from 1, with the `field` whose
  speed it has if you chose one. Since format 1.53 a path can have a
  `shape` (`line`, `circle` or `spiral` with its values, from which its
  points are made again on loading) and `look`, where the ride along it
  looks: `center` or `{"at": [x, y, z]}`, left out for the way ahead. A
  recorded flight (format 1.54) has `aims`, the direction looked in at each
  of its points, and `look` is `flown` while the ride looks there.
- **Units of the values shown** (format 1.55) are `units`, such as
  `{"temperature": "K"}`: those chosen on a colour bar
  (`display.set_unit`), left out while there are none. Your defaults are
  settings, not part of the session, so a session opens in the units of
  whoever opens it, except for those chosen. Every number in the file
  stays in the unit of the mesh file.
- **The liquid of a two-phase result** (format 1.56) is `display.liquid`:
  the `field` with the liquid's share, `enabled`, `color` (`solid` or
  `field`) and `thin`, left out while it is off. The surface is made again
  on loading; its colour and opacity are with those of the other items
  (`liquid`).
- **Flames, smoke and fog** (format 1.60) are `display.gas`: `enabled`,
  `detail` (`normal` or `fine`) and the parts there are, `fire`, `glow`,
  `smoke` and `fog`, each with its `field`, `from`, `to`, `enabled`,
  `power`, `amount` (the brightness or the density), `color` and, for fire,
  the `temperature` it is coloured by when `field` is another. A part whose
  field the mesh no longer has is left out and named in the warning.
- **The flow space of a CAD part** (format 1.42) is `mesh.flow_space`,
  `{"choices": "…", "used": true}`: the openings, ducts and named walls
  as the text of the file `flow.save` writes (`koflcraft.flow-space`),
  and whether the flow space is shown or the part. Since format 1.43 the
  text also holds the parts taken together, with their kinds and
  materials, the gaps between them and the names of the spaces
  (`koflcraft.flow-space` 1.1; written as 1.3 now, 1.0 to 1.3 are read). The
  openings are marked again on loading; when the STEP file
  changed since (SESS003) they are left out, because its edges may have
  other numbers. A session without it shows the file as it opens.
- **Block boxes** (format 1.16): `display.show_blocks` is `true` while
  the boxes of an overview's blocks show (the eye of `blocks` in the
  model tree); left out otherwise. Like the render mode, it is kept with
  no mesh open and applies to the next overview.
- **Category and exploded view** (format 1.18): `display.category`
  names the cell field colour mode `category` shows (such as KoflCraft's
  `BlockId`); `display.explode` is `{"factor": 0.3, "field": "BlockId"}`
  while the view is exploded (no `field`: by cell zone). Both are left
  out otherwise, so a 1.17 file loads unchanged.
- **Derived fields** (`derived`) keep how each was made, re-derived
  first on loading: `{"quantity": "flow-angle", "rotation": {"zones":
  [{"zone": "rotor", "origin": [0, 0, 0], "axis": [0, 0, 1], "rpm":
  1500}], "frame": "rotor"}}`. From format 1.17 a recipe can name the
  turbulence fields `k`, `dissipation` (ω or ε) and `nu_t`, carry the
  turning zones `rotation` (turbomachinery quantities) and the wall
  patches `walls` (wall distance), and its `reference` takes the
  kinematic `viscosity` (m²/s) and `c_mu` (left out: air at sea level and
  0.09, so a 1.11 to 1.16 file loads unchanged). From format 1.19 the
  quantities include helicity, swirling strength, the two turbulence
  intensities and the statistics group, whose recipes can name
  `rms_velocity`, `covariance_xy`, `covariance_yz`, `covariance_xz`,
  `mean_k` and `heat_flux_x`, `heat_flux_y`, `heat_flux_z` (each left
  out: found by FoehnCraft's name in `statistics.vtkhdf`), and
  `"mean": true` for a quantity of the mean flow (its field
  `mean_<field>`), so a 1.18 file loads unchanged.
- **Colours and the view cube** (`colors`, `view_cube`) are the user's
  settings when the session was saved. Loading applies them to this
  session only; `settings.toml` is not written (decided 2026-11-24). A
  later `settings.*` call writes the session's settings, those included.
- **Not kept:** the theme and the mouse bindings (the person's, not the
  view's), the undo journal (a loaded session starts a new one) and the
  quality values (computed again when colour mode quality needs them).

## Loading

`session.load` checks the whole file first (the format, a 1.x version,
finite numbers, a positive camera distance, a non-zero clip normal,
colours the tokens take, saved views with valid unique names and valid
cameras) and fails with `SESS001` without changing
anything. Then it opens the mesh, unless the same mesh with the same
digest is already open, and restores the rest. It still finishes, with a
warning in `warnings`, when:

- `SESS003`: the mesh's digest differs from the saved one (the mesh was
  written again);
- `SESS004`: some ids are not in the mesh; they are skipped and listed in
  `skipped`.

The window shows the first warning in the status bar, in amber.
`session.save` fails with `SESS002` when the file cannot be written.
