+++
covers = ["prepare.*", "window.prepare", "window.prepare_*"]
related = ["patches", "import", "undo"]
chapter = "boundaries"
+++
Take an STL to a surface KoflCraft can mesh, in four steps: **Patches**, **Edges**, **Small features** and **Check**. Each step shows only its own controls and has an **Auto** button; everything is saved in the surface file.

<!-- more -->

## The panel

The panel opens by itself on the right when an STL or a surface file opens, at the Patches step. **Prepare ▸ Prepare for meshing** (Shift + B) opens or closes it.

- **The step bar.** A click opens any step; **Next** goes on. Each step shows its state: a tick when it is done, a yellow ! when it needs a look, a red ✕ when it stops the mesh, its number when there is nothing yet.
- **Auto** runs the step by itself. In Patches, every facet without a role goes into the patch `walls`. In Check, Auto runs every step that is not done.
- **Undo** and **Redo** in the foot row, or Ctrl + Z and Ctrl + Shift + Z while the panel is open, walk one history for the whole panel, whatever step made the edit.
- **Save** (Ctrl + S while the panel is open) writes the surface file: the one written last or opened, else it asks where. A dot on Save says there are unsaved changes.

## The steps

1. **Patches**: name the inlets, outlets, symmetry planes and walls (see the patch page).
2. **Edges**: the feature lines the mesh keeps or relaxes.
3. **Small features**: short lines, narrow faces, thin gaps, thin walls and small holes, each relaxed or resolved.
4. **Check**: what KoflCraft will meet: the patches, the steps and whether the surface file is saved.

Edges and Small features arrive with the feature-edge crate shared with KoflCraft, so both tools find the same lines. Until then they show what they will do, and their Auto is greyed.

## For scripts and assistants

`prepare.status` gives each step's state, the patches and the file; `prepare.auto` with `step` patches (or all) runs Auto; `prepare.undo` and `prepare.redo` walk the history; `prepare.save` writes the surface file.
