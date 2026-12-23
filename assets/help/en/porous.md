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
- **Save as…** writes the file KoflCraft reads (`kofl porous inspect`, `kofl porous cell`, `kofl porous body`).

The preview and the exact surface come from the same code of KoflCraft's crate `mesh-porous`. Clip planes and cutouts that cut geometries cut the walls and show their section.
