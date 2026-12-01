+++
covers = ["geometry.*", "display.mesh_look*"]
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

- **Faces**: the faces as the render mode says.
- **Outline**: the faint feature edges, so the results inside are in view; a click then picks the results.

Click the look beside the mesh's name to switch it, or use Geometry, Look.

## When results first show

The first time a slice, an iso-surface or another result shows, the geometry takes the look set under Geometry, Look when results first show (the faint outline unless you change it). It does so once: after that only you change the look, also when the results go away. Right-click the look in the tree to keep it as your default.
