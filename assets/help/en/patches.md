+++
covers = ["patch.*"]
related = ["open", "undo"]
chapter = "boundaries"
+++
Give the faces of an STL their boundary patches: pick a flat face and it becomes an inlet, an outlet or a symmetry plane, and all the rest becomes walls. Save the surface with its patches, or export it for KoflCraft.

<!-- more -->

## Boundary patches

Every facet of the surface is in exactly one patch. An STL starts with one patch per named solid (a binary STL: one patch `surface`).

- **Pick a flat patch** (`patch.select_plane`): from the facet you click, the flat face around it, across shared edges, where every facet's normal is within 1 degree of the clicked one and every corner lies on its plane. A fine cylinder wall stays out, because each facet is compared with the one clicked, not with its neighbour. The plane may also be given by a point and a normal; then every facet on that plane is taken.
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
