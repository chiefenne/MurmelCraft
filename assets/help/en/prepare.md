+++
covers = ["prepare.*", "window.prepare", "window.prepare_*"]
related = ["heal", "flow-space", "patches", "feature-lines", "import"]
chapter = "boundaries"
+++
Take a CAD model or an STL to a surface KoflCraft can mesh, step by step: **Heal**, **Patches**, **Edges**, **Small features** and **Check**. Each step shows only its own controls and has an **Auto** button; everything is saved in the surface file.

<!-- more -->

## The panel

The panel opens by itself on the right when a STEP model, an STL or a surface file opens, at the Flow space step for a STEP model and at the Patches step otherwise (at Heal while an STL has something to heal). **Prepare ▸ Prepare for meshing** (Shift + B) opens or closes it.

- **The step bar.** A click opens any step; **Next** goes on. Each step shows its state: a tick when it is done, a yellow ! when it needs a look, a red ✕ when it stops the mesh, its number when there is nothing yet.
- **Auto** runs the step by itself. In Heal it does the repairs that cannot change the shape. In Patches, every facet without a role goes into the patch `walls`. In Check, Auto runs every step that is not done.
- **Numbers are** says the unit of the model, with its size beside it. An STL says no unit, so it counts as millimetres; choose centimetres, metres or inches when the size is wrong. The numbers stay as they are: only the names of lengths, areas and volumes change, and KoflCraft makes the mesh in metres from the unit in the saved surface file. A STEP model is in metres. The same is in **Prepare ▸ Unit of the model**.
- **Undo** and **Redo** in the foot row, or Ctrl + Z and Ctrl + Shift + Z while the panel is open, walk one history for the whole panel, whatever step made the edit.
- **Save** (Ctrl + S while the panel is open) writes the surface file: the one written last or opened, else it asks where. A dot on Save says there are unsaved changes.

## The steps

A STEP model starts with **Flow space**: what the file holds and how finely its CAD faces are cut (see the flow space page). Then, as for an STL:

1. **Heal**: what keeps KoflCraft from meshing the surface, and its repairs (see the heal page).
2. **Patches**: name the inlets, outlets, symmetry planes and walls (see the patch page).
3. **Edges**: the feature lines the mesh keeps or relaxes.
4. **Small features**: short lines, narrow faces, thin gaps, thin walls and small holes, each relaxed or resolved.
5. **Check**: what KoflCraft will meet: the patches, the steps and whether the surface file is saved.

Edges and Small features use the feature-edge crate shared with KoflCraft, so MurmelCraft and KoflCraft find the same lines and the same small features (see the feature lines page). Their Auto proposes for the cell size typed in the Edges step.

## For scripts and assistants

`prepare.status` gives each step's state, the patches, the lines, the small features and the file; `prepare.auto` with `step` heal, patches, edges, small_features or all runs Auto (edges needs a cell size given once with `edge.propose`); `prepare.undo` and `prepare.redo` walk the history and name the step of the edit; `prepare.save` writes the surface file (version 1.1 when it holds lines); `prepare.set_unit` with `unit` mm, cm, m or in says what the numbers are.
