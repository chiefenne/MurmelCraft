+++
covers = ["heal.*", "solid.*"]
related = ["prepare", "patches", "import", "undo"]
chapter = "boundaries"
+++
KoflCraft meshes one closed shell, wound outwards, with clean triangles. The **Heal** step finds what keeps an STL or a surface file from being one, shows each place and repairs it.

<!-- more -->

## The step

It is step 1 of **Prepare ▸ Prepare for meshing**, and the panel opens there while there is something to heal. One row per check: near-equal points, duplicate, zero-area and needle triangles, winding, holes and open borders, edges of more than two triangles and fins, loose pieces, crossings, and openings that are almost flat. A red dot stops the mesh, a yellow one asks for a look.

- **Go to** frames an item and outlines it. **J** and **Shift + J** walk through all of them.
- **Auto** does only what cannot change the shape: it joins near points, takes out duplicate and zero-area triangles and winds every shell outwards.
- **A button per repair** does the rest where you choose it, the proposed one first. A flat hole becomes a patch of its own, `opening`, which then needs a role in the Patches step; *fill smooth* continues the wall around it.
- **Repair all as proposed** does everything the checks propose, crossings too. Look at the result.

Each repair is one step of **Undo**. The STL is never touched: **Save** writes the healed surface as a surface file, with the list of repairs in it.

## What the solver takes as solid

FoehnCraft runs on a broken surface too. It asks at every point how often the surface winds around it: once is solid, not at all is open. Under **What the solver takes as solid** a plane through the model shows the answer, computed with FoehnCraft's own code:

- **inside** colours solid and open places. Orange is doubtful: beside a hole, where two shells overlap, in a cavity wound like the outside. Such a cavity counts as solid until it is repaired.
- **distance** shows how far each place is from the surface, blue inside and red outside, with contour lines. Look here at how many cells fit into a gap or a wall.

Choose the axis and move the slider. A repair makes the picture again, so before and after are easy to compare.

## What it does not do

An edge of more than two triangles without a fin, and a surface in several closed pieces, need the CAD program. So do the triangles of a STEP file: they are cut from its faces.

A surface of more than 100,000 facets waits for **Check**.

## For scripts and assistants

`heal.check` lists the items with their repairs, `heal.go` frames one, `heal.repair` takes `repairs` safe or all, or `items` with one `repair`. `solid.set` makes the slice and gives its solid area and doubtful share, `solid.clear` takes it away. `kofl heal` runs the same code on a file.
