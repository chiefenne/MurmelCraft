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
52d8968 since 2026-12-26, first c5fd430; a tag once KoflCraft releases it) and does
not write its own version of what the crate computes (PM-07). Where the
crate is the only thing a row waited for, the column is now empty.
The block crate `mesh-blocking` of the Blocking editor (section 3) is
pinned the same way, by KoflCraft commit.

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
| PM-17 | D | **Heal step for STL.** Checks with a count, a jump-to and an option per item: near-equal points (weld within a tolerance), duplicate, zero-area and needle triangles (remove), inconsistent or inward winding (flip), holes and open borders (fill flat or smooth, or name as an opening patch), non-manifold edges and fins (split or remove), loose pieces (remove or keep as their own body), self-intersections (listed and shown; repaired only on an explicit pick, never silently, as KoflCraft's STP-06), openings that are almost planar (flatten). Built 2026-12-26 on `Healing` of the crate (as built: heal-and-problem-zones.md section 3). | |
| PM-18 | D | **One code for heal, used by both tools.** Every check and repair is in the shared crate `mesh-features` (a heal module, built by KoflCraft); MurmelCraft calls it from its interactive Heal step, KoflCraft from its own tools and `kofl mesh`, so both tools heal and agree on what is broken; MurmelCraft builds the step on it and writes no repair code (extends PM-07). MurmelCraft's own STL import checks (MESH022 to MESH027) stay as import warnings and give way to the crate's counts in the Heal step. Built 2026-12-26 on `Healing` of the crate (as built: heal-and-problem-zones.md section 3). | |
| PM-19 | D | **Heal for STEP.** Gaps between faces, sliver faces, tiny edges and open shells, and a tessellation in which every CAD edge is shared by its faces. Every heal item and every zone can carry a CAD face or edge id beside its triangles and points. MurmelCraft opens STEP itself (the maintainer's card of 2026-12-11, way B): KoflCraft's reader and tessellation move into a shared crate. Both tools use the identical crate for reading STEP and for its tessellation, unchanged (the maintainer, 2026-12-11). STL is built first. | KC (a shared STEP crate: its STP-01 to STP-06) |
| PM-20 | D | **Run results come back.** A failed or poor `kofl mesh` run comes back into the zone view: each small feature with what the mesher did and the worst cells near it, and an error that names the feature it failed at, so the zone turns red with the run's words and a jump-to. | KC (its FE-10 and FE-11) |
| PM-21 | D | **STEP meshed on the exact CAD faces.** Decided by the maintainer on a card of 2026-12-11 (*exact faces behind a start mesh*, route 2 of [step-without-tessellation.md](step-without-tessellation.md)): the exact faces are the geometry; the shared crate's triangles are only MurmelCraft's picture and the start mesh of KoflCraft's wall remesher, each triangle with its CAD face number and each corner with its (u, v), every CAD edge cut once; the surface file stores the decisions by face and edge number with the STEP file's digest, and `kofl mesh` reads the STEP again and projects every wall node onto the exact faces. | KC (the shared STEP crate, its STP-05, STP-07) |
| PM-22 | D | **See what the solver takes as solid.** A plane through the open surface model, broken or not, shows solid, open and doubtful places, or the signed distance to the surface with contour lines; after a repair it is made again on the same plane. Inside and distance are the shared crate `mesh-query` (KoflCraft), the same numbers FoehnCraft cuts its bodies with (the maintainer's card of 2026-12-26). Built 2026-12-26 (heal-and-problem-zones.md section 3). | |
| PM-23 | D | **The unit of a surface model.** An STL says no unit, so its numbers are millimetres, in MurmelCraft as in KoflCraft (its GEO-07) and FoehnCraft, until a person says cm, m or inches; a STEP model is in metres. The unit is shown with the size of the model, lengths, areas and volumes are named in it, it is saved in the surface file and the session, and the numbers never change with it. A geometry added beside a model comes in at its true size. A session from before keeps the size of its geometries (the maintainer's card of 2026-12-26). | |

## 3. STEP files and the flow space

Decided by the maintainer on 2026-12-23, for MurmelCraft, KoflCraft and
FoehnCraft together, on thirteen decision cards. The aim: open a CAD
model, mark where the fluid goes in and out, and get the flow space as
one closed surface whose patches lie on the CAD faces, ready for
KoflCraft; the solid parts stay with their names and materials. It is
built in six stages, each on the maintainer's go: 1 STEP import and
resolution, 2 the flow space of one part, saved, meshed and solved,
3 assemblies, 4 STL housings and changed CAD files, 5 solid parts for
heat transfer, 6 flow around a body; 1 to 3 are built. **KC** below is
KoflCraft, **FC** FoehnCraft; the ids in brackets are their requirements.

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
| FS-09 | D | **Auto finds the openings** and proposes them, each with its reason, the likely ones first and bolt holes low; the person confirms (KC MD-19, BC-03). | |
| FS-10 | D | **Marking an opening by hand** takes one click, on an edge of its rim or on its end face (KC MD-19). | |
| FS-11 | D | **The flow space is a set of CAD faces:** those reached from the openings. A model can have several (KC MD-06, MD-08). | |
| FS-12 | D | **A leak is shown with its place,** never closed silently (KC MD-08). | |
| FS-13 | D | **Caps.** Openings are closed with a cap, flat or not; caps that are already in the CAD model are used, with their names (KC MD-19). | |
| FS-14 | D | **Extensions.** Each opening can be extended by a straight duct of a length; off unless chosen. | |
| FS-15 | D | **Touching parts** are cut along their contact. Gaps wider than the file's tolerance are listed one by one, to close or to keep (KC MD-09, MD-10). | |
| FS-16 | D | **Solid parts** keep their name, kind and material beside the flow space; they are saved now and meshed later (KC MD-07). | |
| FS-17 | D | **STL housings take the same steps.** An STL is in millimetres unless changed (KC PS-28 to PS-34). | stage 4 |
| FS-18 | D | **One readable file** (TOML) beside the STEP file holds every choice, and both programs read it. For STEP it takes the place of the surface file that PM-21 names (KC MD-15). | |
| FS-19 | D | **A changed STEP file** keeps every choice that still fits; the rest is listed. | stage 4 |
| FS-20 | D | **KoflCraft meshes the flow space** from that file, its walls on the exact CAD faces (KC STP-07, PM-21). | |
| FS-21 | D | **FoehnCraft gets** names, roles, kinds and materials with the mesh, and a starter case (FC-12, BC-05). | kinds and materials stage 5 (KC, FC) |
| FS-22 | D | **Flow around a body** in a box with a size and side names (KC MD-06). | stage 6 |

## 3. Blocking editor

Decided by the maintainer on 2026-12-14 (thread "Plan manual mesh
blocking editor", plan doc *Manual mesh blocking editor: requirements and
plan*, tabs *Plan* and *Final design*, after four prototype rounds and
their cards). The editor builds and edits a block topology of
KoflCraft's block mesher (`koflcraft.block-topology`, the `topo.json`
that `kofl mesh` grids) on a loaded wall. It is built in 18 stages: K1 to
K8 in KoflCraft's shared crate `mesh-blocking`, M1 to M10 in MurmelCraft.
MurmelCraft pins each KoflCraft stage by its commit on KoflCraft's
`integration` branch (the maintainer's card of 2026-12-14: no tags for
these stages); M1 pinned K1, commit 91863e3; M2 pins commit 6cafdd8
(K2 file 1.1, the editor's edits of KoflCraft PR #188, K3 one wall). The rows below are the Plan
tab's, with the 13 changes and 4 new rows of the Final design worked in
(*Sharpened*). The column *Stage* says what is built and what is not.

| Id | Status | Requirement | Card | Stage |
|---|---|---|---|---|
| BE-01 | D | Purpose. Build and edit a block topology by hand, in 2D and 3D, on a loaded surface. The result is a KoflCraft block topology that kofl mesh grids. Version 1 covers blocks, ties, patches, counts, spacing, check and grid preview. | 6 |  |
| BE-02 | D | One shared model. The block model, its checks, its edits and all snapping maths live in KoflCraft's crates. MurmelCraft adds picking, drawing and panels, and writes no block maths of its own. *Sharpened (card 1, round 1):* The shared code gets its own KoflCraft crate, free of the exact version pins of mesh-engine. | 1 | M1: the crate `mesh-blocking` (KoflCraft K1) does the model and the check; MurmelCraft draws and picks |
| BE-03 | D | One file. The editor opens and saves koflcraft.block-topology. What the editor adds (the snap recipe of each edge, names) becomes optional entries of that format. | 2 | M1 in part: opens and saves format 1.0; M2: reads 1.0 to 1.3 and writes 1.3 when a corner has a tie (else 1.0, byte-compatible), through the crate (K2) |
| BE-04 | D | Geometry in. STL first: imported, or the surface file of Prepare for meshing with patches and kept lines. STEP when the shared STEP crate exists; ties then go to exact CAD faces and edges. |  |  |
| BE-05 | D | 2D. A 2D blocking is quads in a plane with edges on curves. It is written as one layer of hexahedra. The curves come from a plane cut of a surface, the outline of a flat surface, or a coordinate file. *Changed (maintainer, 2026-12-29):* the 2D blocks of KoflCraft's 2D mesher stay in their own file, `koflcraft.section-blocks`, and are edited in a flat view of the main window; `kofl mesh` pushes their mesh through the thickness. | 3 | Flat view: opens, shows and selects 2D blocks with their cells, moves corners, sets cells, splits a block or its row, deletes, undo and save, through the crate `mesh-blocking` |
| BE-06 | D | Every action a tool. Each action is a registered tool with JSON in and out, the same from the window, murmel call and MCP. Ids follow KoflCraft's block.* where the action is the same (as decided for edge.*). |  | M1: `block.*` tools (open, save, close, info, check, select, pick, filter, look); M3: the build tools (`block.ring`, `block.add_block`, `block.section`, `block.grow`, `block.extrude`, `block.split_block`, `block.remove_block`, `block.delete`, `block.set_count`); M4: `block.connect`, `block.fill_gap`, `block.weld_faces` |
| BE-07 | D | Undo and redo. One history for the blocking; one drag is one step (as prepare.undo). |  | M2: one history for the blocking (Undo, Redo, Ctrl + Z, Ctrl + Shift + Z while the panel is open), one drag is one step with the weld at its drop; the view's journal is not walked |
| BE-08 | D | Save. Explicit save, Ctrl + S while the editor is open, an unsaved mark; the session file remembers the open blocking and its looks. |  | M1: Save, Ctrl + S while the panel is open, the unsaved mark; session files 1.32 keep the blocking and its look |
| BE-09 | D | Defaults and shortcuts. Every look and behaviour value has a default, is changed in the window and saved as your default ([defaults], new kind blocking). Every shortcut is configurable in the window and in [keys], with the clash warning. |  | M1 in part: every look value is your default (kind `blocking`); M2: the inset is your default too; the editor's own keys (Q, V, Ctrl + Z, Ctrl + Shift + Z, Delete) act while the panel is open, configurable, with clashes per scope; M3: the cells of a new block are your default too; Section (X), Extrude (E), Split (S) and Delete (the selected blocks, else corners) in the editor group; M4: Connect (B) |
| BE-10 | D | Accessibility. Every action by keyboard and palette; lists of blocks, corners and edges with typed coordinates in the panel, so nothing needs the pointer; accessible names; an F6 region. |  | M1 in part: commands and palette entries, named controls, the Blocking region (F6), the list of blocks; M2: the corner list, typed coordinates of the selected and of a new corner, weld and untie in the palette; edges with typed values come later |
| BE-11 | D | Clean room. Built from published methods; no code, look or wording of any blocking product, and none of SolidCraft or FieldCraft. |  | M1 |
| BE-12 | D | Confidential geometry appears in no picture, fixture or doc; prototypes are shown on made-up shapes. |  | M1: the tests and pictures use the made-up tee |
| BE-20 | D | Start: empty, a box around the part, a KoflCraft template, a KoflCraft proposal (when block.propose exists), or an existing file. Building on the wall and splitting from a box are both offered. | 4 | M2 in part: start empty on the open mesh (New blocking…; an STL becomes surface `wall`) or from an existing file; a box, a template and a proposal come later |
| BE-21 | D | Corner by corner. Eight corners, with a ghost block after the fourth; any click order around a face; handedness fixed automatically. | 9 | M3: eight clicks in any order around a face, then across (the Corners tool's numbered ring); the crate pairs the corners and turns the block right-handed; the ghost block after the fourth shows as the ring's first face |
| BE-22 | D | Wall quad and pull. Four corners on a wall make a face; pulling it inward makes a block whose far corners land on the opposite wall or at a typed depth. | 9 | M3: four corners picked, a drag pulls the face into a block, read against its normal in space (on a duct it sweeps); a typed depth through `block.grow`; M4: a face pulled across to a block on the opposite wall is joined to it by a bridge (Connect) |
| BE-23 | D | Extrude from a face of an existing block; the new corners snap as they move. | 9 | M3: a drag of an outside face grows a block on it (swept across a duct, corners kept on their lines and the wall; Shift the whole front, Alt straight) |
| BE-24 | D | Section and sweep for ducts: a ring per click in the plane across the duct, a pattern in the ring (one block, O-grid), blocks between sections. *Sharpened (round 3):* A sweep stops where the duct ends or branches. | 9 | M3: the squared section of the duct under the pointer shows; a click places its four tied corners, a drag sweeps it into a block and stops where the duct ends or branches; a pattern in the ring (O-grid) comes with the block operations (M10) |
| BE-25 | D | Split an edge's whole chain of blocks at a point, with the cut previewed on hover. |  | M3: the cut through the whole chain shows at the nearest cell border under the pointer; a click cuts; new corners on the wall stay on it, tied |
| BE-26 | D | Connect: weld corners or faces by dragging one onto the other; bridge two faces with a new block; fill a gap that is closed by faces all round. *Sharpened (round 3):* Connect is one tool: bridge, corner fill and the weld of faces. A face weld is one edit. |  | M2 in part: a corner dropped on another is welded (the crate's WeldVertices, one edit); M4: the Connect tool (B): two outside faces clicked are bridged (apart) or get the block in their corner (sharing an edge; far corners settle on corners, lines or the wall); a closed gap behind a face is filled by clicking the face a second time (card, 14 December 2026); Shift + click welds the first face onto the second in one WeldVertices edit; all from KoflCraft's crate (its BS-41) |
| BE-27 | D | Delete, copy, mirror, rotate, array of blocks; O-grid insert around picked faces. Copy, mirror, a turned copy and the O-grid insert are in version 1 since the round 4 cards (14 December 2026), as KoflCraft's block operations (its BS-27); rotate as a move and an array of copies stay for later. *Sharpened (round 4):* O-grid insert, mirror, copy and a turned copy are in version 1, as one Blocks tool with a preview. An array of copies stays for later. |  | M3 in part: delete blocks (the last one too); copy, mirror, the turned copy and the O-grid insert come with M10 |
| BE-28 | D | Independent blocks. A block may start unconnected; the check lists what is not connected yet, as a note, not an error. |  |  |
| BE-30 | D | Corner snapping with a visible marker of the target and its kind; a snap radius in pixels; Alt places without snapping. Default targets in order: corner of feature lines, kept line, patch border, corner of another block, STL triangle corner, bare wall; each has a switch. *Sharpened (card 7, round 2):* Triangle corners are a target by default. Of two targets at one place the front one wins. | 7 | M2: the marker names the target; on the wall, within 8 pixels: a corner of sharp lines, a triangle corner, a sharp line, else the wall (block corners first, as a click on a corner picks it); Ctrl the wall only, Alt nothing; per-target switches and patch borders come later |
| BE-31 | D | Corner ties: fixed point, on a line, on the wall, free. Set by what the corner snapped to, shown by its shape, changeable. A drag keeps the tie. |  | M2: set by what the corner snapped to, shown by its mark's shape (dot wall, diamond line, triangle fixed, square free), freed in the panel or palette; a drag slides on the tie, Alt lifts it off |
| BE-32 | D | Edge paths, one mode per edge: follow line, shortest path on the wall, plane cut, nearest, straight. The default rule is set on the card. *Sharpened (round 3):* The default rule leaves an edge straight when its path on the wall would cross a sharp line. | 8 |  |
| BE-33 | D | Must-pass points on any edge: add by click, move by drag on the wall, remove; the path is solved again through them while dragging. |  |  |
| BE-34 | D | No crossings. Edge paths on the wall do not cross and leave each corner in the right order; a failure is marked and listed. Snap all edges routes every edge together. |  |  |
| BE-35 | D | Face ties. A face whose edges lie on the wall is tied to the patches under it and takes their name and role as its boundary patch. |  | M3 in part: faces of new blocks that lie on the wall get its patch (named after the surface, role wall), the others `open`; ties to several patches come with the patch map |
| BE-36 | D | Recipes. Each tie stores how it was made (target, mode, must-pass points). Snap all again puts the blocking on a changed geometry and lists what could not be placed. | 2 |  |
| BE-37 | L | Fit all. Corners slide on their ties toward better blocks; pinned corners stay. |  |  |
| BE-38 | D | Corners inside the volume: on the work plane, by offset from wall corners, or typed. *Sharpened (round 3):* An inset from the wall for new corners, next to the work plane and typed coordinates. | 10 | M2: on the work plane (the active clip plane), inside the wall by an inset (free), or typed |
| BE-40 | D | Live check after every edit: left-handed block, face without patch or partner, count clash in a chain, corner off its tie, crossing paths. Marks in the view, a list with jump to each. *Sharpened (round 4):* The live check warns and never takes an edit back. Grid preview and meshing wait until it passes. | 11 | M1 in part: the check list after opening; M2: after every edit through the crate's sound gate (it warns, never takes an edit back), plus KoflCraft's tie check (corner off its tie); marks in the view and jump-to come with M3 |
| BE-41 | D | Block quality as a colour: scaled Jacobian and worst angle of the coarse blocks. |  |  |
| BE-42 | D | Grid preview: the coarse grid lines of chosen blocks or faces in under a second. *Sharpened (round 4):* A grid preview also shows the least scaled Jacobian, the tangled cells and whether the smoothing settled. | 11 |  |
| BE-43 | D | Counts and spacing. Set the count of a chain on any of its edges; spacing laws (uniform, geometric, two-sided) with a first cell height; a target cell size proposes counts. | 6 | M3 in part: the count of a chain is set on any of its edges (Cells along the chain, one more or fewer); a new block takes its counts from its neighbours; spacing laws and a target size come later |
| BE-44 | L | Mesh from the window. Start KoflCraft's block mesher on the blocking and open the result as a mesh. Decided separately when the editor works. |  |  |
| BE-50 | D | Geometry looks while blocking: solid, see-through with an opacity, lines only, hidden; one key steps through them. | 13 | M1 in part: the wall turns see-through (35 %) when a blocking opens; the key that steps the looks comes with the editor keys |
| BE-51 | D | Depth cues for block edges: hidden parts dimmed and dashed, depth fade of colour and width, halos where edges cross. Each has a switch and a strength. | 14 | M1: dimmed and dashed hidden parts, colour fade with depth, halos, each with a switch or a strength; the width does not fade yet |
| BE-52 | D | Corner marks: shaded dots that shrink with distance; the shape tells the tie. |  | M2: shaded marks that shrink with distance, the shape of the tie, hollow while in no block, larger under the pointer |
| BE-53 | D | Edge colour modes: one colour, per edge, per block, by tie, by count chain, by block direction. One key steps through them. | 12 |  |
| BE-54 | D | Block faces: off, flat see-through faces, or the wall tinted by the face that covers it. *Sharpened (round 4):* The wall is coloured by the block on it, with the border along the block edge. Wall without a block stays grey. | 15 |  |
| BE-55 | D | Focus: isolate the selected blocks; the rest is hidden or drawn as ghosts at a set opacity. Shrink: draw every block pulled toward its centre by a set amount, so each block shows its own twelve edges. *Sharpened (round 3):* Focus keeps the selected block and the blocks that share a face with it; the rest are ghosts. |  |  |
| BE-56 | D | Section view. A clip plane also cuts the blocking and shows the block faces it crosses as lines in the plane. |  |  |
| BE-57 | L | Second view beside the first, with its own camera. | 16 |  |
| BE-58 | D | Rock view: the camera rocks a few degrees while a key is held. *Sharpened (round 2):* The rock view also starts by itself when the pointer rests for 2.5 seconds. | 14 | M1 in part: the view rocks by itself after the pointer rests 2.5 s; the held key comes with the editor keys |
| BE-59 | D | Drop line: a selected free corner shows a leader to the nearest wall and the distance. |  |  |
| BE-60 | D | In pictures. Block edges and corners are drawn by the renderer, so screenshots and exports show them. |  | M1: drawn by the renderer, so screenshots and exports show them |
| BE-61 | D | Selection of corners, edges, faces and blocks with a hover highlight; a filter per kind; double-click on an edge takes its chain; box selection. *Sharpened (round 3):* What is in front wins a click; the filter per kind stays. |  | M1 in part: click picking (the front item wins) with a filter per kind, Shift adds; M2: the corner under the pointer is drawn larger; chain by double-click and box selection come later |
| BE-62 | D | One wall model: the editor snaps, slides and routes on KoflCraft's curved wall from the shared crate. (new, round 2) |  | M2: snapping, ties and the slide on KoflCraft's curved wall (crate K3, commit 6cafdd8); routing comes with K5 |
| BE-63 | D | A drag along a normal is read in space, not on the picture of the normal. (new, round 2) |  |  |
| BE-64 | D | An O-grid rings every wall face and the faces against blocks not picked. Open ends pass through. The depth is measured from the wall. It is refused with the reason when the ring would be squeezed to an edge. (new, round 4) |  |  |
| BE-65 | D | A section is squared to the duct when it is made, so sweeps and copies carry no tilt. (new, round 4) |  |  |

What M1 has and how it was checked is in the help page
[blocking.md](../assets/help/en/blocking.md) and in [guide.md](guide.md);
the order of the stages is the plan doc's Final design tab.

## 4. Liquids and gases without Blender

Decided by the maintainer on 2027-01-01 (thread "Render SPH and VOF
liquid", plan doc *Liquids in MurmelCraft: SPH and VOF without Blender*,
eight cards). Six stages, one pull request each. How the surface is made is
in [liquid.md](liquid.md).

| Id | Status | Requirement | Card | Stage |
|---|---|---|---|---|
| LQ-01 | D | One surface for both kinds of solver: the liquid of a volume-of-fluid result and that of SPH particles, closed, smooth and with the volume the result holds (95 to 105 % for threads, sheets and drops from one cell or two particles up). | 1 | 1: VOF; 2: SPH |
| LQ-02 | D | Every cell shape, lids where the liquid touches walls and openings, pieces joined or apart as in the result. | 1 | 1 |
| LQ-03 | D | The result states the volume in the cells and the volume drawn, the number of pieces, and the share of liquid thinner than the cells. | 2 | 1 |
| LQ-04 | D | Liquid thinner than a cell is drawn; a switch colours it. | 2 | 1 |
| LQ-05 | D | Results open as before; the liquid is one click away, and opening with it can be saved as the default. It follows a time series and is kept in sessions. | 2 | 1 |
| LQ-06 | D | SPH: several particle sizes in one run and the choice of the fluid; a million particles in about a second a step. |  | 2 |
| LQ-07 | D | Live look: water, oil, syrup, fuel, milk and metal as presets, and glass that bends what lies behind it. Field colours stay matte. | 3 | 3 |
| LQ-08 | D | Ray-traced pictures in the picture dialog and `export.image`, by a path tracer of our own on the GPU, with progress and Stop. | 3, 4 | 4 |
| LQ-09 | D | No foam, spray or mist that the result does not hold. | 5 | all |
| LQ-10 | D | Movies from the stored steps only, no steps made up between them; a stopped movie goes on where it stopped; drops and parcels in the same look; a sky from an own `.hdr` file. | 6 | 5 |
| LQ-11 | D | Flames, smoke and fog ray traced from the result's fields. | 7 | 6 |
