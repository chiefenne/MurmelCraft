+++
covers = ["window.import", "window.import_openfoam", "window.import_fluent", "window.import_vtk", "window.import_stl", "window.import_step"]
related = ["open", "flow-space", "regions"]
chapter = "getting-started"
+++
Bring in a mesh written by another tool: an OpenFOAM polyMesh, a Fluent mesh, a VTK file from ParaView, VTK or others, or a STEP model or an STL surface from a CAD tool. It opens like one of ours, tagged *imported*.

<!-- more -->

## Importing from other tools

- **Import** in the toolbar, next to Open, and **Import ▸ Import a file…** list the files of every format below at once, so you need not say the format first. Other files are greyed out (on Linux and Windows the dialog hides them). An OpenFOAM mesh is a folder: on macOS pick the case, `constant` or `polyMesh` folder in the same dialog; on Linux and Windows pick a `.foam` file in the case, or use **OpenFOAM polyMesh…**. On macOS a folder without an OpenFOAM mesh is looked into, as a double-click does.
- The other entries of the menu list one format each.
- **Import ▸ OpenFOAM polyMesh…** takes a case, `constant` or `polyMesh` folder (ascii, binary and gzip files, cell zones). A `.foam` file in the case works too, in the Import dialog, by drop or from the command line. A polyMesh that KoflCraft exported, with its evidence in the folder, is named a KoflCraft mesh and its files are checked one by one.
- **Import ▸ Fluent mesh…** takes a Fluent `.msh` file, ASCII or binary (single or double precision), 3D, with any cells: tetrahedra, hexahedra, prisms, pyramids and polyhedra. Every face zone that is not interior becomes a patch of its name, with its role from its type (wall, symmetry, the inlets and outlets) or its name; the cell zones become zones. A zone that is not interior but has faces between two cells (a baffle) and periodic zones still show, read as interior faces and ordinary patches (MESH030). A 2D mesh or a Gmsh `.msh` is refused (MESH029). These are the same files FoehnCraft reads with `mesh.format = "fluent_msh"`.
- **Import ▸ VTK file…** takes a `.vtu`, `.vtkhdf`, `.hdf` or `.h5` file.
- **Import ▸ STEP model…** takes a CAD model, a `.step` or `.stp` file (AP203, AP214 or AP242). Its CAD faces are cut into triangles and it opens as a surface model in metres, whatever unit the file has: every body becomes a patch with its CAD name and colour. Parts that could not be read (MESH031) and faces coarser than asked (MESH032) are named in the status bar; a file that is broken or no STEP file is refused with the reason (MESH033). How finely the faces are cut is the first step of **Prepare for meshing** (see the flow space page).
- **Import ▸ STL surface…** takes an `.stl` file, ASCII or binary. It opens as a surface without cells, in millimetres because an STL says no unit (choose another in Prepare for meshing, *Numbers are*): corners at the same point become one point, every named solid becomes a patch (a binary file is the one patch `surface`), and the facets keep the order of the file. A surface that is not closed, has edges of more than two facets, is wound both ways or inward, is in several pieces or has degenerate facets still shows; the status bar and `mesh.open` name what is wrong (MESH022 to MESH027). A MurmelCraft surface file (`.vtkhdf`) of a surface and its patches opens with **Open…** (docs/surface-file.md).
- Dropping such a file on the window imports it at once; the status bar says so for a few seconds.

An imported mesh gets everything ours get: fields, clips, slices, probes, regions, and the offer to convert a large mesh to a blocked copy beside it. The copy is a MurmelCraft file and opens with **Open…**.

No entry has a key; give them one in **Shortcuts**. Scripts and agents use `mesh.open` for imports too.
