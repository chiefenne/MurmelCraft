+++
covers = ["step.*", "window.prepare_step:flow_space"]
related = ["import", "prepare", "patches", "defaults"]
chapter = "boundaries"
+++
See what a STEP model holds and set how finely its CAD faces are cut into triangles: **Coarse**, **Normal**, **Fine**, or your own values. KoflCraft gives the same triangles at the same setting.

<!-- more -->

## The Flow space step

A STEP model opens **Prepare for meshing** at this step. It lists the program that wrote the file, its length unit (MurmelCraft works in metres), its bodies, its CAD faces by kind, its materials, and the bodies the file hides (they are shown all the same).

Below are the presets. A click cuts the faces again; the window stays usable meanwhile.

| Preset | Largest distance from the CAD face | Largest angle | Longest edge |
|---|---|---|---|
| Coarse | 1/500 of the model's size | 15° | 1/10 |
| Normal | 1/2,000 | 15° | 1/20 |
| Fine | 1/10,000 | 5° | 1/40 |

**Own values** go on top of the preset: the largest distance from the CAD face and the longest triangle edge in millimetres, and the largest angle in degrees (1 to 15). A box left empty takes the preset's value, shown in grey. **Cut with these values**, or Enter in a box, applies them. The line below says how many triangles there are and how far they are from the CAD faces at most.

The size of the mesh cells does not follow from it: KoflCraft puts the walls on the exact CAD faces at any resolution. A finer one shows small roundings better, in the picture and when KoflCraft chooses its cell sizes.

## What stays when it changes

Patches, their roles and colours belong to the CAD faces, so they stay. A CAD face that was split between two patches goes whole to the one that had most of it. Feature lines are found again with the same settings, and a mark set by hand stays on its line. The change is one step of **Undo**.

## Your default

A right-click on a preset or on the angle box saves it as the resolution every STEP model opens at. The two lengths belong to one model and cannot be a default.

## Going on

Name the patches in the **Patches** step, then **Boundaries ▸ Save surface file as…** and choose *Patch map for KoflCraft* (`.json`): `kofl mesh part.step out --patches part.json` meshes on the exact CAD faces. Marking openings and taking the flow space out of a solid part is not built yet.

## For scripts and assistants

`mesh.open` takes `resolution` with a STEP file, a preset's name or `{"preset", "chord", "angle_deg", "max_edge"}` in metres and degrees; `step.status` says what the file holds and what is missing or coarser than asked; `step.set_resolution` cuts the faces again; `settings.set_default` with kind `step` saves the preset and the angle.
