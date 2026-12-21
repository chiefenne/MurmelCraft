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
- **Exact surface…** makes the triangles KoflCraft meshes, writes them as an STL, and shows them beside the open mesh, or opens them as the mesh.
- **Save as…** writes the file KoflCraft reads (`kofl porous inspect`, `kofl porous cell`).

The preview and the exact surface come from the same code of KoflCraft's crate `mesh-porous`. Clip planes and cutouts that cut geometries cut the walls and show their section.
