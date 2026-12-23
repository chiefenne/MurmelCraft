+++
covers = ["step.*", "flow.*", "window.flow_*", "window.prepare_step:flow_space"]
related = ["import", "prepare", "patches", "defaults"]
chapter = "boundaries"
+++
See what a STEP model holds, set how finely its CAD faces are cut into triangles, and take out the space the fluid fills: mark the openings of a part drawn as metal, by **Auto** or with a click on an edge, and the space behind them becomes the model. An assembly gives the space of each fluid, such as the water side and the air side of a heat exchanger.

<!-- more -->

## The Flow space step

A STEP model opens **Prepare for meshing** at this step. It lists the program that wrote the file, its length unit (MurmelCraft works in metres), its bodies, its CAD faces by kind, its materials, and the bodies the file hides (they are shown all the same).

Below are the presets. A click cuts the faces again; the window stays usable meanwhile.

| Preset | Largest distance from the CAD face | Largest angle | Longest edge |
|---|---|---|---|
| Coarse | 1/500 of the model's size | 15° | 1/10 |
| Normal | 1/2,000 | 15° | 1/20 |
| Fine | 1/10,000 | 5° | 1/40 |

**Own values, on top of the preset** opens the boxes for your own: the largest distance from the CAD face and the longest triangle edge in millimetres, and the largest angle in degrees (1 to 15). A box left empty takes the preset's value, shown in grey. **Cut with these values**, or Enter in a box, applies them. The line below says how many triangles there are and how far they are from the CAD faces at most.

The size of the mesh cells does not follow from it: KoflCraft puts the walls on the exact CAD faces at any resolution. A finer one shows small roundings better, in the picture and when KoflCraft chooses its cell sizes.

## The openings of a part drawn as metal

A housing in a CAD file is metal; the flow is the empty space inside it. **Auto** at the top of the step looks for the holes that lead into the part and marks the likely ones: an inlet, and the others as outlets. Check what it found: each opening is drawn over the model in the colour of its role, with its name and an arrow the way the fluid goes. Several solid parts are taken together, see *Several parts* below.

To mark one yourself, press **Mark openings** and click an edge of the opening, or the end face it is in. The whole rim is taken, also when it has several edges. If one edge is not enough, **Shift + click** the edges one after the other until they close. **Esc** stops.

Each opening has a row:

| In the row | What it does |
|---|---|
| Name | the name of the patch in the mesh |
| Role | inlet, outlet, symmetry, or **Closed**: the hole is filled and becomes wall |
| Duct (mm) | a straight channel of this length in front of the opening, so the flow can settle before it; empty for none |
| × | takes the mark away |

**Other holes of the part** lists the holes that are not marked, with how likely they are openings and why, such as a bolt hole beside a much larger passage. Point at a row to see the hole in the model.

## Closed or open

Once the openings close the space, the step says how many CAD faces the fluid touches and how many litres it holds. If a hole is left, it says so, draws the hole in red and the way the fluid would take in yellow. **Opening** marks the hole, **Close it** fills it.

When the openings lead to several spaces that do not touch, each has a row with its name and a tick. Take the tick away and the space is left out of the model and of the file.

## Several parts: an assembly

A heat exchanger is several solids that touch: shell, tube sheets, tubes. The step takes all of them together, cut along their contact, so the spaces between them stay apart and each is a flow space of its own. **Auto** names them from the CAD file where it can (such as `water` and `air`), else `fluid_1` and `fluid_2`. Type the name you want; openings named after the space follow it.

**Parts** lists the solids. Take the tick of a part away to leave it out. Each part has a kind (solid, porous, fluid) and a material, both from the CAD file at first; **All parts** sets them for all at once. They are kept in the file. Meshing the metal itself comes in a later stage.

**Gaps between the parts** lists places where two parts run along each other without touching, such as a pipe with some play in its hole, each with the two parts and the width. A dot in the picture shows where.

| For each gap | What it does |
|---|---|
| **Close** | the parts are taken as touching there: no fluid in the gap |
| **Keep** | the gap stays open and the fluid goes into it |
| no answer yet | taken as closed in the picture; KoflCraft refuses the file until you decide |

A click on the answer that is chosen takes it back. A gap marked as not reached by the fluid changes nothing and needs no answer. **Widest gap listed** sets how far apart two parts may be to count as a gap. When a kept gap joins two spaces that carry different names, the step says so and names the gap.

**Leads into** on an opening is the name of its space. Openings with one name must reach each other; openings with different names must stay apart. This way a leak between water and air is found, not meshed.

**A wall patch for every part** names the walls after the part they belong to (`shell_wall`, `tubes_wall`); without it all of them are the one patch `wall`. A right-click keeps your choice as the default.

## Use it and save it

**Use the flow space** makes the space the model. Its patches are the openings and the wall, and all later steps work on it: name parts of the wall, look at edges, save a picture. **Show the part** goes back. Every change is one step of **Undo**.

**Save flow space file** writes `part.flow.toml` beside the STEP file, a text file one can read and change. It holds the resolution, the parts with their kinds and materials, the gaps with your answers, the openings with their CAD edges, the ducts and the named walls. Then

`kofl mesh part.flow.toml out`

meshes the space on the exact CAD faces. With several spaces KoflCraft meshes one at a time: add `--space water`. **File ▸ Open** opens the file again, with everything as it was. When the STEP file has changed since, both programs refuse it, because its edges may have other numbers.

What is not built yet: STL housings, the metal as a region for heat transfer, and the space around a body.

## What stays when it changes

Patches, their roles and colours belong to the CAD faces, so they stay. A CAD face that was split between two patches goes whole to the one that had most of it. Feature lines are found again with the same settings, and a mark set by hand stays on its line. The change is one step of **Undo**.

## Your default

A right-click on a preset or on the angle box saves it as the resolution every STEP model opens at. The two lengths belong to one model and cannot be a default. A right-click on **A wall patch for every part** saves that switch.

## A model that is the fluid itself

Nothing is to be marked. Name the patches in the **Patches** step, then **Boundaries ▸ Save surface file as…** and choose *Patch map for KoflCraft* (`.json`): `kofl mesh part.step out --patches part.json` meshes on the exact CAD faces.

## For scripts and assistants

`mesh.open` takes `resolution` with a STEP file, a preset's name or `{"preset", "chord", "angle_deg", "max_edge"}` in metres and degrees; `step.status` says what the file holds and what is missing or coarser than asked; `step.set_resolution` cuts the faces again; `settings.set_default` with kind `step` saves the preset and the angle. `flow.find` lists the holes of a part with their CAD edges, `flow.propose` marks the likely ones, `flow.mark`, `flow.edit` and `flow.remove` change them, `flow.at` says which opening one points at, `flow.inside` names walls the fluid touches, `flow.parts` chooses the parts of an assembly, `flow.gap` closes or keeps the gaps between them, `flow.space` names a space or leaves it out, `flow.solid` sets kind and material, `flow.use` makes the space the model, and `flow.save` and `flow.load` write and read the file.
