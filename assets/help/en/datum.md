+++
covers = ["datum.*"]
related = ["slices", "surface-values", "geometry", "cutout"]
chapter = "results"
+++
Draw the field shown on a box, a sphere or a cylinder, the way a slice draws it on a plane, or on a geometry added beside the case.

<!-- more -->

## Add a datum surface

Results, Datum surface, **Add a datum surface** (**Alt + D**) puts a sphere a quarter of the mesh's smallest side across about its middle. Add a box or a cylinder from the same menu, or use the tree's **Add datum surface** button. Up to eight.

The shape is cut through the cells where its surface passes, by the same method slices use (marching tetrahedra on the cells' tetrahedra), so its colours match a slice's where the two meet. Its triangles follow the cells, so a small sphere in coarse cells looks faceted.

## On an added geometry

Results, Datum surface, **Datum surface on the added geometry** draws the field on the faces of the geometry selected (else the last one added): a sensor, a tube or a car body inside the domain shows the flow there. Each of its points takes the field of the case's cell holding it, weighted from the cell's corners as a probe reads it; points outside the case stay uncoloured. The geometry's own eye can stay off. Removing the geometry removes its datum surfaces.

## Change it

Right-click a datum surface in the tree to switch between the shapes and the added geometries, change its opacity, fit the view to it or remove it. The assistant tools set its place exactly: `datum.set` with `centre`, `size` (one number, or three), `radius` and `length`, and `axis`. Flat clip planes cut it as they cut slices; for the planes' and cutouts' targets it is a result. Session files keep it.

A mesh open as an overview draws no datum surfaces yet.
