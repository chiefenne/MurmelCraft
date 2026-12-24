+++
covers = ["porous.*", "window.porous*"]
related = ["geometry", "clip", "cutout"]
chapter = "display"
+++
A porous structure of KoflCraft: a TPMS lattice (gyroid, Schwarz P and D, IWP, Neovius, Fischer–Koch S, F-RD, Lidinoid, Split P or your own formula) or a honeycomb of straight channels, drawn live by a ray cast of its field on the GPU.

<!-- more -->

## Porous structures

- **New TPMS lattice** or **New honeycomb** starts from KoflCraft's starter; **Open…** reads a `koflcraft.porous` file.
- The **Porous structure** panel, docked at the right edge, changes the type or shape, the form (sheet, network, surface only), the cell size (one or each axis), the wall, the level, the cells per square inch or the pitch, the fillet, and the cells shown. Each change shows on the next frame.
- **Detach** moves the panel into a window of its own (on a second screen, say); **Dock**, or closing that window, puts it back at the right edge. **Hide** hides the panel while the structure stays shown.
- A change KoflCraft's check refuses (a wall of half a cell, say) leaves the structure as it was and says why.
- **Exact surface…** makes the triangles KoflCraft meshes, writes them as an STL, and shows them beside the open mesh, or opens them as the mesh. In a housing they are housing and structure as one closed solid.
- **Housing**: **Use the open surface** or **Choose a file…** puts the structure into an STL or STEP housing. It fills the inside, cut to the wall and joined to it. **Draw** shows it alone in the see-through housing, or **With its housing** as the one solid they become. **Take out** shows the plain cells again.
- **Ports** are found from the housing's openings: name, inlet or outlet, free space before the structure, and which passage each feeds. A port that feeds only **A** or **B** closes the other with a seal.
- **Join** sets the fillet, the thickening towards the housing and a closed layer on its wall; **Usual join** brings the start values back. **Cells start at** and **Along** move and turn the pattern.
- **Grading** lets walls and cells change in size across the part, and one TPMS type turn into another. Choose **Walls**, **Cells** or **Second type**, then a curve along x, y, z or r (out from the z axis) and drag its points: double-click adds one, right-click takes one away. **Factors** act on the sizes set above, **Added lengths** add to them. **Whole cells round the z axis** bends the lattice into rings.
- A **formula** follows places: `1 + 2 * exp(-d_housing / 3)` thickens the walls towards the housing. **Measure from** adds a point, an axis or a plane of your own. The lines below say how thick and large walls and cells became; what is wrong, a wall that closes its passages say, shows in red with its place.
- **Save as…** writes the file KoflCraft reads (`kofl porous inspect`, `kofl porous cell`, `kofl porous body`).

The preview and the exact surface come from the same code of KoflCraft's crate `mesh-porous`. Clip planes and cutouts that cut geometries cut the walls and show their section.
