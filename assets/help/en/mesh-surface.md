+++
covers = ["geometry.surface*"]
related = ["geometry", "inside-colour", "clip", "render-mode"]
chapter = "display"
+++
The surface of a volume mesh on its own, as if you had loaded its STL: grey outside, red inside, hollow when cut.

<!-- more -->

## Mesh or surface

A volume mesh has a second row in the model tree, **Mesh surface**. Its eye, or **Shift + T**, shows the outer faces of the mesh as one surface in one colour; the mesh itself goes, because both cover the same faces. The eye of the mesh, or **Shift + T** again, brings the mesh back. Added STL and STEP geometries stay beside either.

The surface does not follow *Colour by*: a slice can show the velocity inside a plain grey shell.

## Cut it open

A clip plane cuts the surface like a shell: nothing closes the cut, so you look at the red inside. The mesh cut the same way is closed by its cells. Red is the side the cells are on, also on a body standing in the flow.

## What it shows

Right-click the row:

- **Look**: faces, see-through with an opacity of its own, or the faint outline.
- **Outer shell only** leaves out the walls of holes and of bodies inside the mesh. A body that touches the outside stays.
- **Lines**: none, the feature lines (creases and patch borders), or every edge.
- **Coloured by**: one colour, or each patch in its own.
- **Colour…**, **Inside colour…**, **Swap inside and outside** and **Material…** as for every geometry. To swap a single patch, right-click the patch.

A patch you hide leaves a hole in the surface, so you can look in without a clip plane.

## Start with it

In the same menu, **Save … as default** beside *Mesh or surface when a mesh opens* keeps what shows now: with the surface showing, every volume mesh opens as its surface. The lines, the colours and *Outer shell only* can be kept too.

An STL or STEP file you open is a surface already, so it has no such row.
