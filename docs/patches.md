# Boundary patches of a surface model

MurmelCraft names the boundary patches of an STL before KoflCraft meshes
it: the inlets, outlets, symmetry planes and walls. This page covers the
engine (`murmel_engine::patches`), the `patch.*` tools and the Patches
step of the window's Prepare for meshing panel
([prepare-for-meshing.md](prepare-for-meshing.md)); every action in the
window calls one of these tools.

## The window

The Prepare for meshing panel opens by itself, at its Patches step, when
an STL or a surface file opens. **Define patches** in the step (also
**Prepare ▸ Define patches**, or Shift + B, which opens the panel and
starts picking; B cycles the field colouring) starts the pick mode on a
surface model and colours the model by patch.

| Step | What the window does | Tool |
|---|---|---|
| Pointer over the surface | Outlines the facet under it, with the name of its patch | `patch.at` |
| Pointer rests (0.4 s) | Shows the plane a click takes, faintly, with its border | `patch.preview` |
| Click | Opens the name popup: the next free name of the role named last, selected; the facets and area found; the patches they come from | `patch.preview` |
| Typing a name | A name holding inlet, outlet, wall, symmetry or interface sets that role, until a role is chosen from the list | |
| Enter or OK | Makes the patch | `patch.select_plane` |
| Esc or Cancel | Drops the pick; Esc again stops the mode | |
| Ctrl + Z, Ctrl + Shift + Z (pick mode or panel open) | Steps back or forward through the panel's edits | `prepare.undo`, `prepare.redo` |

The tool buttons at the top of the panel (Flat, Smooth, Normal, Box,
Brush; also **Prepare ▸ Pick tool**, `window.patch_tool:<key>` in
the palette, and the viewport's right-click menu while picking, which
also has Stop picking) set what the pointer does. Flat, Smooth and Normal pick on
a click, Box and Brush on a plain drag (it picks instead of navigating;
a drag with a modifier key, or with another button, still navigates).
Each ends in the same name popup.

| Tool | Click or drag | Setting (right-click keeps it as the default) | Tool |
|---|---|---|---|
| Flat | Click | | `patch.select_plane` |
| Smooth | Click | Edge angle, 1 to 90°, default 30 (`[defaults.patches] feature_angle_deg`) | `patch.grow` |
| Normal | Click | Spread, 1 to 90°, default 10 (`normal_angle_deg`) | `patch.select_normal` |
| Box | Drag a rectangle | | `patch.select_box` (`from_ndc`, `to_ndc`) |
| Brush | Drag a stroke | Radius, 2 to 100 px, default 12 (`brush_px`) | `patch.brush` |

The Patches step (the panel is its own F6 region) lists every patch with its colour
(a click opens the colour window), name, role and facet count; the tip
gives its area and whether it is flat. A click selects a patch (Shift
adds), a double-click renames it (`patch.rename`), the role list sets its
role (`patch.set_role`), and its context menu merges the selected patches
into it (`patch.merge`) or clears it (`patch.clear`). Below are Clear all
patches and the files: Load patches… (`patch.load`) and Export STL with
named solids… (`patch.export_stl`). The step's **Auto** puts all the rest
into walls (`prepare.auto` with step patches, which runs `patch.rest`);
the panel's foot row has Undo, Redo and Save (`prepare.save`, the surface
file; **Prepare ▸ Save surface file as…** is `patch.save` to a new path).

In the model tree a patch's context menu has **Clear**, and the PATCHES
heading's has **Clear all patches**. The Prepare menu holds the same
commands as the panel; all of them are in the command palette.

## The model

A surface model is a mesh without volume cells: an STL, or a MurmelCraft
surface file (`.vtkhdf`, VTKHDF PolyData). Its facets are kept in the
file's order, and every facet is in exactly one patch. This is the model
of KoflCraft's patch map (`koflcraft.patch-map` 1.0): a table of patches
(name, role) and the patch of each facet.

- An STL starts with one patch per named solid; a binary STL, or one
  without names, with one patch `surface`.
- Names are FoehnCraft boundary names: 1 to 64 ASCII letters, digits, `_`
  or `-` (PATCH003 otherwise). A patch keeps its name through KoflCraft's
  mesh and FoehnCraft's case, which sets the boundary type by name.
- Roles: `wall`, `inlet`, `outlet`, `symmetry`, `interface`,
  `unspecified`. A name with one of the first five in it suggests that
  role, as in KoflCraft (`inlet_branch` is an inlet).
- A patch left without facets is removed. Cleared facets go to the patch
  `unassigned` (role `unspecified`).
- The patches show in the model tree as `patch:<name>` items. A patch
  keeps its colour, visibility and selection through a rename, and an
  undo brings back the look of a patch an edit removed.

A volume mesh lists its patches (`patch.list`, `patch.preview`), but its
patches are the mesher's, so edits are refused there (PATCH005).

## The plane pick

`patch.select_plane` from a seed is the coplanar flood fill of KoflCraft's
`patch.detect_ports`: from the seed facet across shared edges to every
facet whose normal is within `angle_deg` (default 1 degree, at most 30)
of the seed's normal, and whose corners all lie within `tolerance`
(default 1e-5 of the model's longest side) of the seed's plane.

Each facet is compared with the seed, not with its neighbour. A finely
tessellated cylinder turns a little from facet to facet (64 segments: 5.6
degrees), so a rule between neighbours would walk round the wall into
the flat cap; against the seed it stays on the cap. A test checks this
on a cylinder of 64 segments at an angle of 30 degrees.

- `connected` (default true): only facets reached from the seed. Off,
  every facet of that plane and normal, also apart from the seed.
- `within`: the patches the pick may take facets from.
- `plane` instead of `seed`: a point and a normal, every facet with all
  corners on that plane (default tolerance 1e-6 of the longest side), as
  KoflCraft's `patch.select_plane`.

A seed is `{"facet": n}` (its index in the file), `{"point": [x, y, z]}`
(the facet nearest the point, by the closest point on each triangle) or
`{"ndc": [x, y]}` (the facet under a screen point, as `inspect.at`). A
pick that takes nothing, or changes nothing, is refused (PATCH004) and
changes nothing. `patch.preview` gives what a pick would take without
taking it: the window's hover.

Facet normals and areas come from Newell's method, so a polygon of a
volume mesh's boundary reads the same as its triangles would.

## The other picks

A plane pick compares each facet with the seed; the other picks do not.

- **Smooth grow** (`patch.grow`): from the seed across every shared edge
  whose two facets' normals differ by at most `feature_angle_deg`
  (default 30, more than 0 and at most 180), neighbour against
  neighbour. This is the rule the plane pick avoids, on purpose: on a 64
  segment pipe each edge turns 5.6 degrees, so the grow walks round the
  whole wall, and it stops at the 90 degree rims of the inlet, the
  outlet and a symmetry plane. With `keep_named` (default true) it never
  takes facets of a patch with a role, except the seed's own patch, so
  the openings named first fence the wall in even where a rim is
  rounded. There is no limit on how far it turns in all (the
  maintainer's card of 2026-11-29). KoflCraft's `patch.grow` has the
  same rule.
- **By normal** (`patch.select_normal`): the facets whose normal is
  within `max_angle_deg` (default 10) of `direction`, or of the seed's
  normal; with a seed only those connected to it, unless `connected`
  is false.
- **In a box** (`patch.select_box`): with `min` and `max`, the facets
  whose centroid (with `all_corners`, every corner) lies in that box of
  the model. With `from_ndc` and `to_ndc`, the facets facing the camera
  whose centroid is in that rectangle of the screen; `visible_only`
  (default true) drops those hidden behind another face, checked by a
  ray from the camera to the centroid.
- **Brush** (`patch.brush`): the facets facing the camera whose centroid
  is on screen within `radius_px` (default 12) of a point of `stroke`,
  with the same `visible_only`.

`patch.preview` takes `tool` (`select_plane`, the default, `grow`,
`select_normal`, `select_box`, `brush`) with that pick's inputs, and
`patch.at` tells the facet under a point: its corners, normal, area and
patch. A test grows a pipe wall of the cylinder fixture (128 facets) and
checks it stops at both caps.

## The tools

| Tool | What it does |
|---|---|
| `patch.list` | The patches: name, role, FoehnCraft type, facets, area, mean normal and largest deviation, planar or not, bounds, pieces, neighbours. Reads only. |
| `patch.preview` | The facets a pick (any of the five) would take, and the patches they are in now. Reads only. |
| `patch.select_plane` | Move a plane pick's facets into a patch (made when new). |
| `patch.grow` | Move a smooth grow's facets into a patch. |
| `patch.select_normal`, `patch.select_box`, `patch.brush` | Move the facets picked by normal, in a box or with a brush into a patch. |
| `patch.at` | The facet under a point: corners, normal, area, patch. Reads only. |
| `patch.rename`, `patch.set_role`, `patch.merge` | Edit the table. |
| `patch.clear` | One patch (`name`) or all (`all: true`) back to `unassigned`. |
| `patch.rest` | All the rest becomes walls: every facet of a patch with no role yet goes to `walls` (or `name`, `role`, `from`). |
| `patch.undo` | Step back the last patch edit. |
| `patch.load` | A KoflCraft patch map of the same STL, or a surface file of it. |
| `patch.save` | Write the surface file (`.vtkhdf`) with the patches. |
| `patch.export_stl` | Write an STL with one named solid per patch and the KoflCraft patch map of it. |

The full inputs are in [tools.md](tools.md).

## Undo

Patch edits have their own history (up to 200 steps): `patch.undo` steps
back the last `select_plane`, `rename`, `set_role`, `merge`, `clear`,
`rest` or `load`. The session's journal (`journal.undo`, Ctrl + Z in the
window) undoes the camera and the display only, never the model or the
files, so it leaves the patches as they are.

## Colours

Every patch has a colour in colour mode patch, on surface models and on
volume meshes alike (the window starts in it; [help: Patch
colours](../assets/help/en/patch-colors.md)). A click on a patch's swatch in the
model tree or the patch panel switches its colour off (the patch is drawn
in the plain mesh colour) and on again, a double-click opens the colour
picker; the tool is `display.color_switch` (`items`, `role` or `all`,
`on` true or false, left out flips).

Colours keep by patch name (`murmel_engine::patch_colors`): when a mesh
opens, a patch takes the colour its surface file gives it, else the one
remembered for its name, else the next palette colour no other patch
took. The patches of each surface model opened or edited, and each
colour set on a patch (`display.set_color`), are remembered; the window
keeps them in `patch-colors.toml` in the settings folder, scripts and
agents for the session only. `settings.patch_colors` lists them and
forgets some or all. So the patches named on an STL keep their colours on
the volume mesh KoflCraft makes of it.

## Files

- **Surface file** (`patch.save`, `.vtkhdf`, [surface-file.md](surface-file.md)): VTKHDF PolyData with the
  points, the triangles, a patch per facet, the patch names, roles and
  colours and the source STL's SHA-256. `mesh.open` reads it back as it was, and
  `patch.load` takes its patches onto the open STL.
- **KoflCraft hand-off** (`patch.export_stl`): an ASCII STL in millimetres
  (a model in another unit is scaled, `scaled` in the result) with one
  `solid <name>` per patch, its facets grouped by patch, and beside it
  (`map_path`, default `<name>.patches.json`) the `koflcraft.patch-map`
  1.0 of that STL: its SHA-256, the facet count, the patches with their
  roles, and the patch of each facet. `kofl generate-stl --patches` and
  `kofl generate-duct` read both. Until KoflCraft reads the surface file,
  this is how the roles reach the mesher.
- `patch.load` checks a map as KoflCraft does (BC-06): the STL's SHA-256,
  the facet count, one valid patch per facet, unique names, no empty
  patch (PATCH001 otherwise, and nothing changes).

## A script

Agents and scripts call the same tools. `murmel run --script names.json`
runs the calls in one session:

```json
[
  {"tool": "mesh.open", "input": {"path": "tjunction_half.stl"}},
  {"tool": "patch.select_plane", "input": {"seed": {"point": [-0.5, 0, 0]}, "name": "inlet_main", "role": "inlet"}},
  {"tool": "patch.select_plane", "input": {"seed": {"point": [0, 0.3, 0]}, "name": "inlet_branch", "role": "inlet"}},
  {"tool": "patch.select_plane", "input": {"seed": {"point": [1.0, 0, 0]}, "name": "outlet", "role": "outlet"}},
  {"tool": "patch.select_plane", "input": {"seed": {"point": [0, 0, 0]}, "name": "symmetry", "role": "symmetry"}},
  {"tool": "patch.rest", "input": {"name": "walls", "role": "wall"}},
  {"tool": "patch.save", "input": {"path": "tjunction_half.vtkhdf"}},
  {"tool": "patch.export_stl", "input": {"path": "tjunction_half_named.stl"}}
]
```

The points are placeholders: any point on or near each opening works,
since the seed is the facet nearest it. The test
`patch_tools_name_a_duct` (`crates/murmel-tools`) runs the same picks on
a synthetic duct.

## Codes

| Code | Meaning |
|---|---|
| PATCH001 | Patches read from a file do not belong to the model, or do not give every facet one patch. |
| PATCH002 | No patch of this name. |
| PATCH003 | Not a FoehnCraft boundary name, or taken. |
| PATCH004 | The edit selects no facets or changes nothing. |
| PATCH005 | Edits need an open surface model. |
| PATCH006 | Nothing to undo. |
| PATCH007 | A seed, plane, angle or tolerance out of range. |
| PATCH008 | A patch file cannot be written or read. |

## Sources

- The flood fill against the seed's normal and plane: KoflCraft
  `crates/mesh-engine/src/ports.rs` (`detect_ports`, our own code); on
  segmenting a surface by normal deviation, Botsch, Kobbelt, Pauly,
  Alliez and Lévy, *Polygon Mesh Processing*, 2010.
- Newell's method for polygon normals: Sutherland, Sproull and
  Schumacker, "A characterization of ten hidden-surface algorithms",
  ACM Computing Surveys 6(1), 1974.
- The smooth grow between neighbours: KoflCraft `patch.grow` (our own
  code); the dihedral-angle region growing of Botsch et al., 2010,
  chapter 2.
- The closest point on a triangle: Ericson, *Real-Time Collision
  Detection*, 2005, section 5.1.5.
- The patch map: KoflCraft `docs/m2-stl.md`, "Boundary patches".
