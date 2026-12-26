# Prepare for meshing: Heal and problem zones

**Status: decided on 2026-12-11.** The maintainer answered the eleven
decision cards the same day: Heal as the first step; Auto makes only the
safe repairs; a hole gets *opening* pre-selected when it is planar and
*fill smooth* when it is curved; the weld tolerance is a millionth of the
model's size; zones are marks now and a width map later; *allow smaller
cells* lowers the min size of the whole surface now and of one zone once
KoflCraft can; *close it in the CAD* marks the zone and writes a CAD
to-do list; a run comes back through a TOML report beside the mesh;
healed triangles are stored with a heal log; **MurmelCraft opens STEP
itself** (way B, section 8); the cap and ring fixture is written by
`kofl` at d7517e8. The maintainer also asked (2026-12-11) that healing
and improvement draw deeply on computer graphics research: section 12
names a published method for every check.
Requirements PM-14 to PM-20 in [requirements.md](requirements.md). This
page adds two things to the panel of
[prepare-for-meshing.md](prepare-for-meshing.md): a **Heal** step that
makes an STL (later a STEP model) into the closed, clean shell KoflCraft
needs, and one **problem-zone view** that shows, in every step, where
KoflCraft will have trouble and what can be done at each place. Shapes in
examples and fixtures are made up (PM-13).

## 1. What KoflCraft needs, and who looks after it

| KoflCraft needs | Today | In the panel |
|---|---|---|
| One closed shell: every edge two triangles, one piece, no holes | refused at import (MESH001, the crate's `Error`) | Heal: holes, non-manifold edges, loose pieces |
| Points welded: KoflCraft welds only identical coordinates | a nearly equal point leaves the shell open | Heal: near-equal points |
| Wound outwards, positive volume | refused | Heal: winding |
| Clean triangles: no self-intersections, duplicates, zero-area or needle triangles | fails late (wall remesh, layers, MESH006) without a place | Heal: duplicates and slivers, self-intersections |
| Every triangle in one patch; openings planar | an opening 0.0006 mm out of plane was found only in part | Patches; Heal: almost planar openings |
| Lines and faces against the cell size | relaxed or resolved by the crate | Edges, Small features |
| Thin gaps at least 3 × min size | capped (dead end), resolved, or stop | Small features and the zone view |
| Cells that stay good where layer stacks end | nothing before meshing | zone view, yellow (section 4) |

## 2. The step bar

Decided (card 1): Heal is the first step.

**1 Heal · 2 Patches · 3 Edges · 4 Small features · 5 Check**

Heal comes first because every later step needs its result: the crate's
`Surface::new` refuses non-manifold edges, so the Edges step gets no lines
at all on a broken shell (PREP004 today), and a hole named as an opening
patch is patch work that must come before Patches. Check keeps its role
as the summary of all steps. An STL that is already clean shows Heal with
a green tick on opening and the panel goes straight to Patches.

## 3. The Heal step

One list, one row per check, each row with its count; a click opens the
check's items (number, size, place); a click on an item flies the camera
there and outlines it (as `feature.go`), J and Shift + J walk the items.
Each item has its option in a drop-down with one option pre-selected;
**Apply** runs the selected options as one undo step.

| Check | Count shown | Options per item | Pre-selected |
|---|---|---|---|
| Near-equal points | points within the weld tolerance of another (tolerance shown in file units, editable, card 4) | weld; keep apart | weld |
| Duplicate triangles | triangles with the same three points | remove | remove |
| Zero-area and needle triangles | area under a tolerance; aspect ratio over a limit | remove (edge collapse); keep | remove |
| Winding | triangles wound against their neighbours; inward shells | flip | flip |
| Holes and open borders | border loops, with length and how planar | fill flat; fill smooth; name as an opening patch | opening when planar, fill smooth when curved (card 3) |
| Non-manifold edges and fins | edges with three or more triangles; fins (a sheet sticking out) | split along the edge; remove the fin | split |
| Loose pieces | pieces apart from the main shell, with area and whether closed | remove; keep as their own body | keep if closed, remove if open |
| Self-intersections | pairs of crossing triangles, grouped into places | show only; repair (on an explicit pick) | show only, never silent (KoflCraft's STP-06 rule) |
| Almost planar openings | opening patches whose points leave their plane by less than a tolerance | flatten onto the best plane; keep | flatten |

**Auto** (card 2, decided) applies only the safe repairs: weld at the tolerance,
remove duplicates and zero-area triangles, flip to outward. The rest stay
listed with the pre-selected option for a person to apply.

What is healed is stored (card 9, decided): the healed triangles are what the
surface file holds, the STL is not touched, and the file records what was
done (`heal_log` in the field data: check, count, tolerance).

**For STEP** (PM-19) the same list carries face and edge ids: gaps
between faces, sliver faces, tiny edges and open shells, each item with
`cad_face` or `cad_edge` beside its triangles, so a jump-to can outline
the CAD face. How a STEP model gets into MurmelCraft: section 8.

**Built on 2026-12-26** (stage 1 of the plan to share the geometry code of
the three programs), on the crate's `Healing`, which `kofl heal` and
`kofl mesh` run too. As built, against the table above:

- A repair runs when its button is pressed, one item or one check's
  proposal at a time; **Repair all as proposed** does the rest. There is no
  separate Apply and no *keep* button: what is not pressed stays.
- A surface up to 100,000 facets is checked by itself (about 0.4 s); a
  larger one with **Check**, beside the window.
- An edge of more than two triangles has no repair unless a fin explains
  it: points taken apart come together again in every file that joins
  equal points. It says to mend it in the CAD program.
- The step also says stop for several closed pieces, because KoflCraft
  meshes one closed shell.
- The triangles of a STEP file are checked, not repaired (PREP011). Its
  items with CAD faces and edges (`mesh_step::check`) are not shown yet.
- Feature lines are found again after a repair, with the marks set by hand
  that still have a line at their place.

### What the solver takes as solid (PM-22)

A plane through the surface, square to x, y or z, with a slider. FoehnCraft
flows around a surface as it is, open or crossing itself, so the picture is
made on the surface as it is too, by the crate FoehnCraft uses
(`mesh-query`):

- **inside**: blue is solid, light grey is open, orange is in doubt. Solid is
  where the winding number is above one half (Jacobson, Kavan and
  Sorkine-Hornung 2013; the fast sum of Barill and others 2018). A sound
  surface gives 1 inside and 0 outside; orange is a place more than 0.2 away
  from both: the mouth of a hole, two shells over each other (2), a patch
  wound the wrong way.
- **distance**: the signed distance to the nearest triangle, negative inside,
  with contour lines and the wall as a thick line.

The plane is a grid of 200 squares across; a detail thinner than a square is
not in the picture. After a repair, an undo or a redo the plane is made again
at the same place. The slice changes nothing: it is no part of the surface
file, and KoflCraft and FoehnCraft do not read it.

## 4. The problem-zone view

A switch in the panel's title row, **Problem zones**, on by default in
every step. It colours the surface where KoflCraft will have trouble:

| Colour | Means | Sources live now | Sources later |
|---|---|---|---|
| Red | stops the mesh | small features with action *stop* (a gap under 3 × min size); open or non-manifold shells (Heal) | errors of a run that name a feature (FE-11) |
| Yellow | poor cells likely | resolved rings (wall layers taper there); gaps resolved at the min size; gaps open at both ends narrower than a cell | funnels beside a cap where layer stacks end (crate); poor cells of a run near a feature (FE-10) |
| Blue outline | changed by a decision | caps (with the preview), features a person let go | |

The colour goes on the triangles of each zone (marks at the features).
Decided (card 5): marks now; a map of local gap width over the cell size
comes as a switch once the crate gives a width per triangle (section 12:
the shape diameter function). Until the crate lists a feature's
triangles, a gap's colour lies on the triangles within one and a half of
its width around its place, and a ring's on the face between its lines.

**The zone list** is in the Check step (red first, then yellow, then
decided), and the Small features step keeps its list. A click on a zone,
in the list or on the surface, opens a small card at the zone:

> **Thin gap #4** · 0.12 · dead end
> Narrower than one cell (0.5), wider than the min size (0.083): capped
> at its mouth.
> [Cap ✓] [Resolve with 0.04] [Let the mesh go over] [Allow smaller cells] [Close in the CAD]

### Options per zone (PM-15)

| Option | Does | Tool | Live now |
|---|---|---|---|
| Cap | closes a dead-end gap at its mouth; preview: the cap drawn, the removed part ghosted (section 5) | `zone.set {number, option: "cap"}` | yes (crate `cap_gaps`) |
| Resolve with a given cell size | gives the feature cells of that size (3 across a gap); the field fills in the size that works | `zone.set {…, "resolve", size}` | no: `kofl mesh` finds its small features again from its own settings and reads only caps, rings and features let go from the file, so a size set by hand would be lost; greyed until it reads one |
| Let the mesh go over it | relaxes the feature; for a gap below the min size, the mesh is allowed over it | `zone.set {…, "relax"}` (as `feature.small relax`) | yes |
| Allow smaller cells | lowers the min size of the whole surface to what resolves it, and proposes again (card 6; one zone only once KoflCraft takes a min size per zone). `kofl mesh` takes its min size from its own settings (`advanced.thickness.min_size`), not the file: the zone says to set the same there | `zone.set {…, "smaller_cells"}` | yes, for the whole surface |
| Close it in the CAD | keeps the stop and marks the zone *fix in CAD*; Save writes the CAD to-do list `<surface>.cad-todo.toml` beside the surface file (number, kind, size, cell, place, why) (card 7) | `zone.set {…, "cad"}` | yes |

An option a zone cannot take is greyed with the reason ("open at both ends:
a flow passage is never capped").

## 5. The cap preview (PM-16)

After each proposal MurmelCraft calls the crate's `cap_gaps` with every
gap whose action is `cap` and `apply_caps` on the result, on a worker
thread, and keeps the result while the surface and the gap list stay the
same. The cap triangles are drawn in the token colour `zone_cap`,
the removed triangles at 25 % opacity in their patch colour, and the
gap's walls get the zone's outline. A gap the crate could not cap shows
why in words:

| Crate | Shown |
|---|---|
| `NotFound` | the gap's walls were not found at its place |
| `Open` | it is open at both ends, so it is no dead end |
| `Border { loops }` | its mouth has {loops} borders, one or two are needed |
| `Channel { distance }` | the mouth is too wide: {distance} across |
| `TooLarge { points }` | the mouth has {points} points, too many to fill |
| `Fold` | the cap would fold: its walls end at different depths |

The file stores only the action; `kofl mesh` caps again from the stored
place and width. The capped triangles are never written.

## 6. Run results back in the view (PM-20)

Decided (card 8): `kofl mesh` writes one human-readable report beside
the mesh, `<mesh>.report.toml`; MurmelCraft reads it when the surface file
or the mesh opens, and from Prepare ▸ Load mesh report. What MurmelCraft
needs in it (KoflCraft's FE-10 and FE-11):

1. The surface it ran on: the surface file's BLAKE3 and its path, so a
   stale report is shown as stale.
2. Per small feature, by its number **and** its place (numbers change
   when the proposal runs again): what was done (relaxed, resolved with
   size, capped with cap area, stopped), the cell size reached, the wall
   layers there (count and the taper).
3. Per feature, the cells within two cell sizes of it: their count, the
   worst non-orthogonality and skewness, and how many faces exceed 70 and
   80 degrees.
4. Poor cells not near a listed feature, grouped into places (centre,
   radius, count, worst angle), so they become zones of their own.
5. On a failure: the code, the message, the stage (import, cap, wall
   remesh, layers, volume), and the nearest line or feature by number and
   place.
6. Per kept line, whether the wall follows it and the largest distance;
   per relaxed line, the largest distance of the wall from the surface.

## 7. Where the computing lives (PM-18)

As proposed by the maintainer: every check and repair goes into a heal
module of the shared crate, built by KoflCraft. MurmelCraft builds the
step and the view on it and writes no repair code, so both tools agree on
what is broken. One crate change this needs: the heal checks must take a
triangle soup (points and triangles that may be open, non-manifold or
unwelded), since `Surface::new` refuses non-manifold edges.

## 8. STEP

Decided (card 10): **way B, MurmelCraft opens STEP itself.** KoflCraft's
STEP reader (`mesh-geometry` with `step-io` 0.4.0: bodies, exact faces
and edges, unit and uncertainty) and its tessellation move into a crate
both tools share, so MurmelCraft reads a STEP file with File ▸ Import ▸
STEP and shows the same faces and edges KoflCraft meshes. The tessellation
must be watertight with every CAD edge shared by its faces (KoflCraft's
STP-05), and the STEP problems (gaps between faces, sliver faces, tiny
edges, open shells, its STP-06) go into the Heal list with `cad_face` and
`cad_edge` ids. CAD faces become patches named by face, CAD edges the
candidate feature lines (KoflCraft's FE-14). Before the dependency comes
in, its licence and those of its dependencies are reviewed (AGENTS.md:
no copyleft). STL is built first.

Both tools use the identical crate, for reading and for the tessellation
(the maintainer, 2026-12-11). The mesh is made on the exact faces behind
that tessellation, not on its triangles (PM-21, the maintainer's card of
the same day): [step-without-tessellation.md](step-without-tessellation.md).

## 9. Tools

| Tool | Does |
|---|---|
| `window.prepare_step:heal` | opens the Heal step |
| `heal.check` | runs the checks, lists counts (arrives with the crate) |
| `heal.list` `{check?}` | the items of a check with place, size, option, face or edge id |
| `heal.fix` `{items \| check, option}` | applies options, one undo step (arrives with the crate) |
| `heal.go` `{check, number}` | flies to an item |
| `solid.set` `{axis?, at?, show?}` | the slice of what the solver takes as solid, or of the distance |
| `solid.clear` | takes the slice away |
| `zone.list` | the problem zones, red first, with text and options |
| `zone.go` `{number}` | flies to a zone |
| `zone.set` `{number, option, size?}` | an option of section 4 |
| `zone.show` `{on}` | the problem-zone switch |

The `heal.*` ids are asked of KoflCraft for its tools too.

## 10. What MurmelCraft needs from the crate

For the KoflCraft project (the maintainer carries it over):
[heal-crate-needs.md](heal-crate-needs.md).

## 11. What this pull request builds

The shell with everything the crate gives now: the Heal step as the first
step, visible but inactive, each check saying it arrives with KoflCraft's
heal module; the problem-zone switch with red and yellow zones from the
small features; the zone card with its options; the cap preview from
`apply_caps`; resolved rings with their width; stop with the size that
would work. The crate pin moves to KoflCraft d7517e8, and the 1.1
contract test gains a file with a cap and a resolved narrow face.

## 12. Methods from the computer graphics literature

The maintainer's wish (2026-12-11): healing and improvement draw deeply on
computer graphics research, clean-room from the papers. These are the
methods proposed to KoflCraft for its heal module; MurmelCraft writes none
of them (PM-18).

| Check or task | Method | Source |
|---|---|---|
| The whole pipeline | Repair as a sequence of local, reported steps, each named in the log; a survey of what each defect needs | Attene, Campen, Kobbelt, *Polygon mesh repairing: an application perspective*, ACM Computing Surveys 2013 |
| Near-equal points, gaps between faces | Weld by a tolerance with a spatial hash; close gaps by matching border edges in order of distance (zipping), never across a feature | Barequet, Sharir, *Filling gaps in the boundary of a polyhedron*, CAGD 1995; Borodin, Novotni, Klein, *Progressive gap closing for mesh repairing*, 2002 |
| Zero-area and needle triangles | Collapse the short edge of a needle, flip the long edge of a cap, so nothing moves more than the tolerance | Botsch, Kobbelt, *A robust procedure to eliminate degenerate faces from triangle meshes*, VMV 2001 |
| Winding and inward shells | Orient each facet by rays cast from both its sides (the side seen from outside more often faces out); works on open and self-crossing input | Takayama, Jacobson, Kavan, Sorkine-Hornung, *A simple method for correcting facet orientations in polygon meshes based on ray casting*, JCGT 2014 |
| Inside and outside of a broken shell | Generalized winding number, fast by a tree of dipoles: which side is fluid even with holes and overlaps | Jacobson, Kavan, Sorkine-Hornung, *Robust inside-outside segmentation using generalized winding numbers*, SIGGRAPH 2013; Barill, Dickson, Schmidt, Levin, Jacobson, *Fast winding numbers for soups and clouds*, SIGGRAPH 2018 |
| Holes: fill flat or smooth | Least-area triangulation of the border (as the cap already uses), then refinement and fairing so the patch meets its neighbours smoothly | Liepa, *Filling holes in meshes*, SGP 2003; Desbrun, Meyer, Schröder, Barr, *Implicit fairing*, SIGGRAPH 1999 |
| Openings almost planar | Best plane by least squares of the border points, then each point projected onto it within the tolerance (reported distance) | standard least squares; the check of KoflCraft's `patch.detect_ports` |
| Non-manifold edges and fins | Cut the surface along the non-manifold edges into manifold pieces, then stitch pieces whose borders match; the tufted cover gives a well-defined Laplacian on what stays non-manifold | Guéziec, Taubin, Lazarus, Horn, *Cutting and stitching*, IEEE TVCG 2001; Sharp, Crane, *A Laplacian for nonmanifold triangle meshes*, SGP 2020 |
| Loose pieces | Connected components by edge adjacency, each classified closed or open with its volume and its winding number against the main shell (a piece inside the fluid is a body, one outside is dropped) | Jacobson et al. 2013 above |
| Self-intersections: list | Pairs of crossing triangles by a box tree with exact predicates, grouped into places | Shewchuk, *Adaptive precision floating-point arithmetic and fast robust geometric predicates*, 1997 |
| Self-intersections: repair (only on an explicit pick) | Local repair that removes the crossing triangles and fills again; or the mesh arrangement with exact numbers, keeping the outer cells by winding number | Attene, *Direct repair of self-intersecting meshes*, Graphical Models 2014; Zhou, Grinspun, Zorin, Jacobson, *Mesh arrangements for solid geometry*, SIGGRAPH 2016; Cherchi, Pellacini, Attene, Livesu, *Interactive and robust mesh booleans*, SIGGRAPH Asia 2022 |
| Badly broken input (last resort, never silent) | Rebuild the surface from a volume representation that keeps thin features | Bischoff, Pavic, Kobbelt, *Automatic restoration of polygon models*, ACM TOG 2005; Baktash, Gillespie, Crane, *Subgrid marching tetrahedra* (KoflCraft's GEO-05 already names it) |
| Width map (card 5, later) | Shape diameter function: the width of the fluid in front of each triangle from a cone of rays, smoothed; local gap width over cell size | Shapira, Shamir, Cohen-Or, *Consistent mesh partitioning and skeletonisation using the shape diameter function*, The Visual Computer 2008 |
| Funnels where layer stacks end | The medial axis of the gap and its radius along it: a funnel is where the radius grows from the cap's width to twice it | Amenta, Choi, Kolluri, *The power crust*, 2001 (local feature size); Tagliasacchi et al., *3D skeletons: a state-of-the-art report*, EG 2016 |
| Smooth hole patches and improving a healed area | Isotropic remeshing of the healed region to the cell size, so the wall remesh sees no slivers there | Botsch, Kobbelt, *A remeshing approach to multiresolution modeling*, SGP 2004 |
| Distances across the surface (spread of a zone) | The heat method for geodesic distance from a zone's seed | Crane, Weischedel, Wardetzky, *Geodesics in heat*, ACM TOG 2013 |

Every repair keeps a map from new to old triangles and points, so patches,
colours and line marks follow it, and the heal log records each step with
its tolerance and counts.
