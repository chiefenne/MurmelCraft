# MurmelCraft requirements

The decided requirements of MurmelCraft that reach beyond one pull
request. Each has an id, a status and, where it applies, what it waits
for. The ids and the status letters follow KoflCraft's
[requirements](https://github.com/chiefenne/KoflCraft/blob/main/docs/requirements.md),
so a requirement both tools share reads the same in both.

- **D, decided:** committed to the scope; not a claim that it is built.
- **L, later:** decided, built after the items it waits for.
- **P, possible:** an option, not committed.
- **X, not planned.**
- **O, open:** waiting for a decision; the proposal is stated.

The column *Waits for* names what has to exist first. **crate** is the
shared feature-edge crate `mesh-features` in the KoflCraft repository:
MurmelCraft takes it as a git dependency (pinned to KoflCraft commit
c5fd430 since 2026-12-10, a tag once KoflCraft releases it) and does
not write its own version of what the crate computes (PM-07). Where the
crate is the only thing a row waited for, the column is now empty.

## 1. Prepare for meshing: feature edges and small features

Decided by the maintainer on 2026-12-10 in the KoflCraft project, for
KoflCraft and MurmelCraft together. Background: an STL could not be
meshed because every edge sharper than 30 degrees was kept as a hard
line, so facet noise on curved faces, narrow seat rings and sub-mm gaps
broke the volume mesh.

| Id | Status | Requirement | Waits for |
|---|---|---|---|
| PM-01 | D | **The case.** A case has surfaces (triangles and their patches), edges (feature lines) and meshes. | |
| PM-02 | D | **Keep or relax.** The mesh follows only the feature lines marked *keep*; every unmarked or *relax* line is meshed over. Patch borders are always kept, whatever their mark. | crate (the mark), KoflCraft (the mesh) |
| PM-03 | D | **Four steps from STL to mesh:** *Detect* (feature lines as chains, open or closed, with their corners and loose ends), *Keep or relax*, *Small features* (short lines, narrow faces, thin gaps, thin walls, small holes, each with the action *relax* or *resolve*), *Mesh*. Every step runs automatically or by hand, and its result is saved (PM-04). | KoflCraft (the Mesh step) |
| PM-04 | D | **Storage: surface file 1.1.** Everything goes into MurmelCraft's surface file ([surface-file.md](surface-file.md), `.vtkhdf` PolyData), attribute `murmelcraft_surface = "1.1"`. Files of 1.0 still open, and a file without lines is still written as 1.0. | |
| PM-05 | D | **Lines in the file.** Feature lines are VTK line cells (`/VTKHDF/Lines`), one polyline per line, through the surface's own point numbers. Cell arrays then cover the lines first, then the triangles: `CellData/patch` is -1 on lines; `CellData/edge_class` (i8: 0 unmarked, 1 keep, 2 relax; -1 on triangles); `CellData/edge_origin` (i8: 0 automatic, 1 set by a person); `CellData/edge_reason` (i16, the rule's code). `FieldData/feature_settings` and `FieldData/small_features` are JSON strings (layout in [surface-file.md](surface-file.md) section 3.1). | |
| PM-06 | D | **A person's mark wins.** A new detection never changes a line whose `edge_origin` is 1. | |
| PM-07 | D | **One shared crate.** One Rust crate in the KoflCraft repository (`mesh-features`) does the detection, the keep or relax proposal and the small-feature finder. MurmelCraft depends on it, so both tools always give the same lines. MurmelCraft writes **no** detection, proposal or finder of its own. The 1.1 read and write is not in the crate (maintainer, 2026-12-10): each tool keeps its own HDF5 code, and a contract test in MurmelCraft checks both directions on the public T-junction (MurmelCraft opens KoflCraft's file; MurmelCraft writes the same arrays). | |
| PM-08 | D | **Automatic keep rule.** Keep a line that turns 40 degrees or more, is at least 2 local cells long and ends at a corner or another kept line; relax the rest, each with a plain reason. | |
| PM-09 | D | **Automatic small-feature rule.** Lines and faces under one local cell are relaxed. Thin gaps are resolved with 3 cells across, down to the minimum cell size; a gap thinner than that stops the mesh run and names the gap by its number. | KoflCraft (the stop) |
| PM-10 | D | **One guided panel.** MurmelCraft shows the work as one panel, *Prepare for meshing*, with the steps *Patches*, *Edges*, *Small features* and *Check*. Each step shows only its own controls and has an *Auto* button. UX first: the users are engineers, and nothing extra is on screen. | |
| PM-11 | D | **Same actions for agents.** Every action of the panel is a tool of the registry, so `murmel call`, `murmel run` and the MCP server do what the panel does (AGENTS.md: one engine, thin front ends). The tools are named as KoflCraft's: `edge.detect`, `edge.propose`, `edge.set`, `edge.list`, `feature.small`. | |
| PM-12 | D | **Panel shell first.** Before the crate is tagged, MurmelCraft builds the panel with the Patches step working (the existing patch editor, [patches.md](patches.md), moved into it) and the Edges and Small features steps visible but inactive, each saying that it arrives with the shared crate. Done; superseded by the working steps (2026-12-10). | |
| PM-13 | D | **Confidential geometry.** The maintainer's STL of the failed case is confidential: it appears in no picture, file, doc, gallery or fixture. Tests and pictures use made-up shapes. | |

The panel's design (layout, line looks, picking, the angle slider, the
small-features list, undo, saving and the tool ids) is in
[prepare-for-meshing.md](prepare-for-meshing.md), with the choices the
maintainer made on decision cards.
