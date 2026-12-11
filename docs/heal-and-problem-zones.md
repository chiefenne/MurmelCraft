# Prepare for meshing: Heal and problem zones

**Status: proposed on 2026-12-11; the choices are on decision cards.**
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

Proposed (card 1): Heal becomes the first step.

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
| Holes and open borders | border loops, with length and how planar | fill flat; fill smooth; name as an opening patch | card 3 |
| Non-manifold edges and fins | edges with three or more triangles; fins (a sheet sticking out) | split along the edge; remove the fin | split |
| Loose pieces | pieces apart from the main shell, with area and whether closed | remove; keep as their own body | keep if closed, remove if open |
| Self-intersections | pairs of crossing triangles, grouped into places | show only; repair (on an explicit pick) | show only, never silent (KoflCraft's STP-06 rule) |
| Almost planar openings | opening patches whose points leave their plane by less than a tolerance | flatten onto the best plane; keep | flatten |

**Auto** (card 2) applies only the safe repairs: weld at the tolerance,
remove duplicates and zero-area triangles, flip to outward. The rest stay
listed with the pre-selected option for a person to apply.

What is healed is stored (card 9): the healed triangles are what the
surface file holds, the STL is not touched, and the file records what was
done (`heal_log` in the field data: check, count, tolerance).

**For STEP** (PM-19) the same list carries face and edge ids: gaps
between faces, sliver faces, tiny edges and open shells, each item with
`cad_face` or `cad_edge` beside its triangles, so a jump-to can outline
the CAD face. How a STEP model gets into MurmelCraft is card 10.

Until the crate's heal module exists every row is visible but inactive,
with the line "Arrives with KoflCraft's heal module" (as Edges was before
the crate). MurmelCraft's own STL import warnings (MESH022 to MESH027)
show their counts in those rows meanwhile, read-only.

## 4. The problem-zone view

A switch in the panel's title row, **Problem zones**, on by default in
every step. It colours the surface where KoflCraft will have trouble:

| Colour | Means | Sources live now | Sources later |
|---|---|---|---|
| Red | stops the mesh | small features with action *stop* (a gap under 3 × min size); open or non-manifold shells (Heal) | errors of a run that name a feature (FE-11) |
| Yellow | poor cells likely | resolved rings (wall layers taper there); gaps resolved at the min size; gaps open at both ends narrower than a cell | funnels beside a cap where layer stacks end (crate); poor cells of a run near a feature (FE-10) |
| Blue outline | changed by a decision | caps (with the preview), features a person let go | |

The colour goes on the triangles of each zone (marks at the features).
Whether the whole surface also gets a map of local gap width over the cell
size is card 5; the proposal is marks now and the map as a switch once the
crate gives a width per triangle.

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
| Resolve with a given cell size | gives the feature cells of that size (3 across a gap); the field fills in the size that works | `zone.set {…, "resolve", size}` | yes (stored action `resolve`) |
| Let the mesh go over it | relaxes the feature; for a gap below the min size, the mesh is allowed over it | `zone.set {…, "relax"}` (as `feature.small relax`) | yes |
| Allow smaller cells | lowers the min size to what resolves it (card 6) | `zone.set {…, "smaller_cells"}` | yes, for the whole surface |
| Close it in the CAD | keeps the stop, marks the zone "fix in CAD" for a to-do list (card 7) | `zone.set {…, "cad"}` | yes |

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

Proposed (card 8): `kofl mesh` writes one human-readable report beside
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

Card 10. (A) KoflCraft writes a STEP model as a surface file 1.1: CAD
faces as patches, CAD edges as feature lines, the STEP problems in the
heal list; this needs a tool such as `step.tessellate` from KoflCraft.
(B) MurmelCraft opens STEP itself, which moves the reader and the
tessellation into a shared crate and brings `step-io` into MurmelCraft.
The proposal is (A). STL is built first either way.

## 9. Tools

| Tool | Does |
|---|---|
| `window.prepare_step:heal` | opens the Heal step |
| `heal.check` | runs the checks, lists counts (arrives with the crate) |
| `heal.list` `{check?}` | the items of a check with place, size, option, face or edge id |
| `heal.fix` `{items \| check, option}` | applies options, one undo step (arrives with the crate) |
| `heal.go` `{check, number}` | flies to an item |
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
