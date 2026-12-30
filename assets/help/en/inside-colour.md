+++
covers = ["display.sides*"]
related = ["geometry", "color-by", "patch-colors", "clip"]
chapter = "display"
+++
Give surfaces another colour from inside: an open or cut geometry then reads at a glance.

<!-- more -->

## Outside and inside

An STL or STEP geometry is grey from outside and red from inside, whether you open it as the model or add it beside a mesh. A file with several named parts, opened as the model, keeps the colours that tell its parts apart while *Colour by* is patch; colour it by solid for one grey. Cut it with a clip plane, or take a wall away, and the inside shows in its own colour. Faces of a file that are wound the wrong way show red outside, so they are easy to find.

Coloured by a field, both sides show the field. The section of a cut and the slices have one colour.

## The volume mesh too

The faces of a volume mesh start in one colour. Right-click the mesh's name in the model tree, **Inside colour**, **The volume mesh too** (or Geometry, Inside colour) gives them the inside colour as well. Inside is the side the cells are on, whichever way the file lists the faces; so a body standing in the flow is red where the flow touches it.

## Your own colours

- Settings, **Colours** has the two colours of every geometry.
- Right-click a geometry, the mesh or a patch in the tree: **Inside colour…** gives that one an inside of its own.
- **Swap inside and outside** in the same menu exchanges the two, for a file wound the other way round or a body you look at from the flow.
- **Another colour inside** switches it off for everything.

Right-click one of the two switches to keep it as your default: the window then starts that way. Scenery has one colour until you give it an inside.
