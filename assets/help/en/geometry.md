+++
covers = ["geometry.*", "window.geometry_add", "window.scenery_add", "display.mesh_look*", "display.opacity"]
related = ["render-mode", "slices", "clip"]
chapter = "display"
+++
Show, hide or fade the case's geometry apart from the results: a slice or an iso-surface stays when the geometry goes.

<!-- more -->

## Geometry and results

The model tree has two groups. **Geometry** is what you look at: the case's mesh with its zones, cell types and patches, and the clip planes. **Results** are drawn from the case's fields: slices, iso-surfaces, arrows, streamlines, parcels and devices.

## Show or hide the geometry

The eye beside the mesh's name, **G**, or Geometry, Show or hide the geometry. Hidden, the geometry draws no faces and no edges, but its cells still give the results, so the slices stay where they are. Hiding a zone or a cell type is different: its cells leave the results too.

## Look

- **See-through**: the faces at the geometry's opacity (25 % unless you change it) with its feature edges, so the slices and iso-surfaces inside show through.
- **Faces**: the faces as the render mode says.
- **Outline**: the faint feature edges, so the results inside are in view; a click then picks the results.

Click the look beside the mesh's name to go through the three, use Geometry, Look, or **Alt + T** to switch see-through on and off. Right-click the look for the opacity slider; right-click again to keep that opacity as your default.

## Results see-through

Every result has an opacity of its own: right-click a slice, an iso-surface, the arrows, a set of streamlines or the parcels in the tree and move its Opacity slider (100 % is opaque). See-through faces are blended without sorting (weighted blended order-independent transparency, McGuire and Bavoil 2013), so any number of them may overlap; streamlines drawn as lines stay opaque.

## When results first show

The first time a slice, an iso-surface or another result shows, the geometry takes the look set under Geometry, Look when results first show (see-through unless you change it). It does so once: after that only you change the look, also when the results go away. Right-click the look in the tree to keep it as your default.

## More geometries

Each is grey from outside and red from inside until you choose other colours ([Inside colour](inside-colour)).

Geometry, **Add geometry…** (**Shift + G**) draws another mesh or surface beside the case: an STL, a STEP file, a surface file, a .vtu or .vtkhdf mesh. It is for display only: it gives no results and no cells, but clicks and measurements land on it and the clip planes cut it as they cut the case. Each has its own row under the case's name, with its eye, its look (faces, see-through or outline, with its own opacity) and its colour; right-click the row to change them, fit the view to it or remove it. Pick several files at once in the dialog (hold Cmd or Ctrl, or Shift for a row of them); each becomes a row of its own. Up to 16 can be added, and session files keep them and read their files again. No mesh needs to be open: a housing can stand alone or round a porous structure.

## Scenery

Geometry, **Add scenery…** (or **+** in the model tree, **Scenery…**) adds surroundings of the model from a file: an STL or STEP of a room, a test stand, a table, or a duct round a part. Scenery is drawn in the floor's colour (or its own), takes its own material (right-click, Material…) and casts and takes shadows. It stays out of the way: clicks and measurements go through it, clip planes and cutouts do not cut it, and Fit does not count it. It has its own rows under **Scenery** in the tree. Right-click a geometry and tick **Scenery** to move it there, or untick it to make it a geometry again. 

## STEP files and size

Geometry and scenery can be read from STEP files (.step, .stp): MurmelCraft reads and tessellates them with the same code as KoflCraft, in metres. CAD faces it cannot triangulate are not drawn, and the status bar says how many. An STL carries no unit and is taken as millimetres. Each file comes in at its true size beside the model; only when its numbers fit the model as they are, and would not at the true size, they stay as they are. When the size is wrong, right-click its row, **Size**, and pick another factor.
