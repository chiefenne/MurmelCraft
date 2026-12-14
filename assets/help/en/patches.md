+++
covers = ["patch.*", "window.define_patches", "window.patch_*"]
related = ["prepare", "open", "undo"]
chapter = "boundaries"
picture = "patches.png"
shot = "shots/patches.json"
+++
Give the faces of an STL their boundary patches: pick a flat face and it becomes an inlet, an outlet or a symmetry plane, grow a curved wall in one click, and all the rest becomes walls. Save the surface with its patches, or export it for KoflCraft.

<!-- more -->

## In the window

Open the STL with **File ▸ Import ▸ STL surface…**: the Prepare for meshing panel opens on the right at its Patches step. **Define patches** in the step (or Shift + B, which opens the panel and starts picking) colours the model by patch.

1. Move the pointer over the surface: the facet under it is outlined, with the patch it is in now. Rest a moment and the flat face a click would take is shown faintly.
2. Click: the name popup opens with the next free name selected (inlet, inlet_2, outlet, …). Type a name; one with inlet, outlet, wall or symmetry in it sets that role, or choose the role from the list. The popup tells how many facets it takes and their area.
3. **Enter** (or OK) makes the patch, **Esc** drops the pick. Esc again stops picking.
4. When the openings and planes are named, **Auto** in the Patches step puts all the rest into the patch walls.
5. **Save** in the panel's foot row keeps it as a `.vtkhdf` surface file, **Export STL with named solids…** writes the STL and the KoflCraft patch map for meshing.

### Pick tools

The buttons at the top of the patch panel, **Prepare ▸ Pick tool**, or a right-click in the view while picking set what a click does:

- **Flat**: the flat face around the clicked facet, as far as it stays in one plane. For inlets, outlets and symmetry planes.
- **Smooth**: from the clicked facet across every edge that is not sharp. One click on a pipe wall takes the whole wall and stops at its rims, where the wall meets an inlet, an outlet or a symmetry plane. **Edge angle** (default 30°) is how sharp an edge must be to stop it. Facets already in another patch with a role stay where they are, so name the openings first, then grow the walls.
- **Normal**: the connected facets that face the same way as the clicked one, within **Spread** (default 10°).
- **Box**: drag a rectangle; the facets inside it that face you and that you can see are taken.
- **Brush**: drag over the facets to paint them; **Radius** (default 12 px) is the brush size.

While Box or Brush is on, a plain drag picks; hold a modifier key (or use another button) to move the view. Every pick ends in the same name popup. Right-click a setting to keep it as the default.

In the patch panel, click a patch to select it (Shift adds), double-click to rename, choose its role from the list, and use its menu (right-click) to merge the selected patches into it or clear it. In the model tree, right-click a patch for **Clear**, or the PATCHES heading for **Clear all patches**.

While picking or while the patch panel is open, **Ctrl + Z** steps back the last patch edit.

## Boundary patches

Every facet of the surface is in exactly one patch. An STL starts with one patch per named solid (a binary STL: one patch `surface`).

- **Pick a flat patch** (`patch.select_plane`): from the facet you click, the flat face around it, across shared edges, where every facet's normal is within 1 degree of the clicked one and every corner lies on its plane. A fine cylinder wall stays out, because each facet is compared with the one clicked, not with its neighbour. The plane may also be given by a point and a normal; then every facet on that plane is taken.
- **Grow over a smooth surface** (`patch.grow`): from the seed across every edge whose two facets differ by at most the edge angle, each facet compared with its neighbour. Facets of patches with a role stay out, except the seed's own patch (`keep_named`).
- **Pick by normal** (`patch.select_normal`), **in a box** (`patch.select_box`, a box of the model or a rectangle of the screen) and **with a brush** (`patch.brush`, a stroke of screen points).
- **Preview** (`patch.preview`): what a pick would take, without taking it.
- **Rename**, **Set role**, **Merge**: patch names are FoehnCraft boundary names, 1 to 64 letters, digits, `_` or `-`. A name with inlet, outlet, wall or symmetry in it suggests that role.
- **Clear** a patch, or **Clear all patches**: the facets go back to the patch `unassigned`.
- **All the rest becomes walls**: every facet of a patch with no role yet goes to `walls`.
- **Undo the last patch edit**: patch edits have their own history. Undo (camera and display) does not change the patches.
- **Load patches**: a KoflCraft patch map of the same STL, or a MurmelCraft surface file.
- **Save the surface with its patches** as a `.vtkhdf` surface file.
- **Export STL with named solids and patch map**: an STL with one solid per patch, and beside it the KoflCraft patch map with the roles, for `kofl generate-stl --patches` and `kofl generate-duct`.

The same as a script, run with `murmel run --script patches.json` (one session for all calls):

```json
[
  {"tool": "mesh.open", "input": {"path": "duct.stl"}},
  {"tool": "patch.select_plane", "input": {"seed": {"point": [-0.5, 0, 0]}, "name": "inlet"}},
  {"tool": "patch.select_plane", "input": {"seed": {"point": [1.0, 0, 0]}, "name": "outlet"}},
  {"tool": "patch.rest", "input": {}},
  {"tool": "patch.export_stl", "input": {"path": "duct_named.stl"}}
]
```
