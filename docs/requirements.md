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
0ac9248 since 2026-12-23, first c5fd430; a tag once KoflCraft releases it) and does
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

## 2. Heal and problem zones

Decided by the maintainer on 2026-12-11, for MurmelCraft, after a
surface failed in KoflCraft's wall remesh and layers without naming the
place. KoflCraft meshes one closed shell (every edge with two
triangles, one piece, no holes), wound outwards, with clean triangles,
every triangle in one patch and planar openings; it repairs none of
this today (its GEO-05 is not built). Its small-feature rule resolves,
caps or stops at thin places, and poor cells still appear where layer
stacks end in thin funnels. **KC** below is KoflCraft: its crate
`mesh-features` (heal module, cap functions), its `kofl mesh` report
(its FE-10, FE-11) or its STEP reader (its STP-05, STP-06). The design
is [heal-and-problem-zones.md](heal-and-problem-zones.md), with the
maintainer's eleven card answers and the published methods proposed for
each heal check (its section 12).

| Id | Status | Requirement | Waits for |
|---|---|---|---|
| PM-14 | D | **Problem zones.** One view across all steps of the panel shows where KoflCraft will have trouble with the surface: red where it stops the mesh, yellow where poor cells are likely. Each zone has a number, a short text in words (kind, size against the cell size, why) and its options (PM-15); a list with jump-to walks them, red first. | KC (yellow funnel zones, a width per triangle: section 4 of the design) |
| PM-15 | D | **Options per zone:** *cap* (a dead-end gap closed at its mouth, shown as a preview), *resolve* with a given cell size, *let the mesh go over it*, *allow smaller cells* (the min size), *close it in the CAD*. Each option is a tool (PM-11), one undo step, and stored in the surface file. | KC (a min size per zone) |
| PM-16 | D | **Cap as a preview.** MurmelCraft draws a cap from the crate's `cap_gaps` and `apply_caps` and ghosts the part it removes; the file stores only the action `cap`, and `kofl mesh` redoes the cap from the stored gap every time. The capped triangles are never written into the surface file. A gap the crate cannot cap says why in words (not found, open at both ends, a border of several loops, a mouth too wide, too large, it would fold). | |
| PM-17 | D | **Heal step for STL.** Checks with a count, a jump-to and an option per item: near-equal points (weld within a tolerance), duplicate, zero-area and needle triangles (remove), inconsistent or inward winding (flip), holes and open borders (fill flat or smooth, or name as an opening patch), non-manifold edges and fins (split or remove), loose pieces (remove or keep as their own body), self-intersections (listed and shown; repaired only on an explicit pick, never silently, as KoflCraft's STP-06), openings that are almost planar (flatten). | KC (heal module of the crate) |
| PM-18 | D | **One code for heal, used by both tools.** Every check and repair is in the shared crate `mesh-features` (a heal module, built by KoflCraft); MurmelCraft calls it from its interactive Heal step, KoflCraft from its own tools and `kofl mesh`, so both tools heal and agree on what is broken; MurmelCraft builds the step on it and writes no repair code (extends PM-07). MurmelCraft's own STL import checks (MESH022 to MESH027) stay as import warnings and give way to the crate's counts in the Heal step. | KC |
| PM-19 | D | **Heal for STEP.** Gaps between faces, sliver faces, tiny edges and open shells, and a tessellation in which every CAD edge is shared by its faces. Every heal item and every zone can carry a CAD face or edge id beside its triangles and points. MurmelCraft opens STEP itself (the maintainer's card of 2026-12-11, way B): KoflCraft's reader and tessellation move into a shared crate. Both tools use the identical crate for reading STEP and for its tessellation, unchanged (the maintainer, 2026-12-11). STL is built first. | KC (a shared STEP crate: its STP-01 to STP-06) |
| PM-20 | D | **Run results come back.** A failed or poor `kofl mesh` run comes back into the zone view: each small feature with what the mesher did and the worst cells near it, and an error that names the feature it failed at, so the zone turns red with the run's words and a jump-to. | KC (its FE-10 and FE-11) |
| PM-21 | D | **STEP meshed on the exact CAD faces.** Decided by the maintainer on a card of 2026-12-11 (*exact faces behind a start mesh*, route 2 of [step-without-tessellation.md](step-without-tessellation.md)): the exact faces are the geometry; the shared crate's triangles are only MurmelCraft's picture and the start mesh of KoflCraft's wall remesher, each triangle with its CAD face number and each corner with its (u, v), every CAD edge cut once; the surface file stores the decisions by face and edge number with the STEP file's digest, and `kofl mesh` reads the STEP again and projects every wall node onto the exact faces. | KC (the shared STEP crate, its STP-05, STP-07) |

## 3. STEP files and the flow space

Decided by the maintainer on 2026-12-23, for MurmelCraft, KoflCraft and
FoehnCraft together, on thirteen decision cards. The aim: open a CAD
model, mark where the fluid goes in and out, and get the flow space as
one closed surface whose patches lie on the CAD faces, ready for
KoflCraft; the solid parts stay with their names and materials. It is
built in six stages, each on the maintainer's go: 1 STEP import and
resolution, 2 the flow space of one part, saved, meshed and solved,
3 assemblies, 4 STL housings and changed CAD files, 5 solid parts for
heat transfer, 6 flow around a body. **KC** below is KoflCraft, **FC**
FoehnCraft; the ids in brackets are their requirements.

| Id | Status | Requirement | Waits for |
|---|---|---|---|
| FS-01 | D | **One shared crate.** Reading a STEP file, cutting its faces into triangles and taking out the flow space exist once, in crates of the KoflCraft repository (`mesh-step` for the first two). MurmelCraft and KoflCraft use the same version and write none of it themselves (extends PM-07 and PM-19). | |
| FS-02 | D | **The reader takes what CAD files hold:** bodies, names, colours, materials, hidden bodies, length units and the common forms of an assembly, and it lists what it skips (KC STP-01, STP-03, STP-04, STP-13). | |
| FS-03 | D | **A broken or cut-off file** gives a clear message, never a crash (KC STP-08; MESH033). | |
| FS-04 | D | **A STEP file is the model to work on.** File ▸ Import ▸ STEP model… opens it as a surface model, one patch per body, and *Prepare for meshing* starts with a step of its own, *Flow space*, before *Heal*. As a geometry beside the case it can still be added. | |
| FS-05 | D | **Resolution.** How finely the CAD faces are cut has a default, three presets (coarse, normal, fine) and own values: the largest distance from the CAD face, the largest angle, the longest edge. The default can be saved (KC STP-05). | |
| FS-06 | D | **The same resolution gives the same triangles** in MurmelCraft and KoflCraft: it is for the picture and for KoflCraft's start mesh, while the mesh itself follows the exact CAD faces (PM-21). KoflCraft's patch map 1.2 carries it. | |
| FS-07 | D | **Names and openings belong to CAD faces and edges,** never to triangle numbers. Changing the resolution keeps patches, roles, colours and the marks of feature lines, as one undo step (PM-21). | |
| FS-08 | D | **No holes from tessellation.** A CAD face the first method cannot cut gets a second one; one that still fails is named (KC STP-05). | |
| FS-09 | D | **Auto finds the openings** and proposes them, each with its reason, the likely ones first and bolt holes low; the person confirms (KC MD-19, BC-03). | stage 2 |
| FS-10 | D | **Marking an opening by hand** takes one click, on an edge of its rim or on its end face (KC MD-19). | stage 2 |
| FS-11 | D | **The flow space is a set of CAD faces:** those reached from the openings. A model can have several (KC MD-06, MD-08). | stage 2 |
| FS-12 | D | **A leak is shown with its place,** never closed silently (KC MD-08). | stage 2 |
| FS-13 | D | **Caps.** Openings are closed with a cap, flat or not; caps that are already in the CAD model are used, with their names (KC MD-19). | stage 2 |
| FS-14 | D | **Extensions.** Each opening can be extended by a straight duct of a length; off unless chosen. | stage 2 |
| FS-15 | D | **Touching parts** are cut along their contact. Gaps wider than the file's tolerance are listed one by one, to close or to keep (KC MD-09, MD-10). | stage 3 |
| FS-16 | D | **Solid parts** keep their name, kind and material beside the flow space; they are saved now and meshed later (KC MD-07). | stage 3 |
| FS-17 | D | **STL housings take the same steps.** An STL is in millimetres unless changed (KC PS-28 to PS-34). | stage 4 |
| FS-18 | D | **One readable file** (TOML) beside the STEP file holds every choice, and both programs read it. For STEP it takes the place of the surface file that PM-21 names (KC MD-15). | stage 2 |
| FS-19 | D | **A changed STEP file** keeps every choice that still fits; the rest is listed. | stage 4 |
| FS-20 | D | **KoflCraft meshes the flow space** from that file, its walls on the exact CAD faces (KC STP-07, PM-21). | stage 2 (KC) |
| FS-21 | D | **FoehnCraft gets** names, roles, kinds and materials with the mesh, and a starter case (FC-12, BC-05). | stage 2 (KC); kinds and materials stage 5 (KC, FC) |
| FS-22 | D | **Flow around a body** in a box with a size and side names (KC MD-06). | stage 6 |
