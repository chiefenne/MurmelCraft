+++
covers = ["geometry.*", "display.mesh_look*", "display.opacity"]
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
