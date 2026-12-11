# What MurmelCraft needs from `mesh-features` for Heal and problem zones

For the KoflCraft project, 2026-12-11; the maintainer's card answers of
the same day are in. The methods proposed for each check are in section
12 of the design (published computer graphics methods, at the
maintainer's wish). Requirements PM-14 to PM-20 of
MurmelCraft ([requirements.md](requirements.md)); design
[heal-and-problem-zones.md](heal-and-problem-zones.md). Numbers are
for one core of the maintainer's iMac on 1 M triangles. Test shapes
made up only (PM-13).

## Calls

1. **Heal checks on a triangle soup.** `heal::check(points, triangles,
   &HealOptions) -> HealReport`, taking input `Surface::new` refuses
   (open, non-manifold, unwelded, inward), borrowed, without copying.
2. **One report, one list per check:** near-equal points, duplicate
   triangles, zero-area and needle triangles, winding (inconsistent
   pairs, inward shells), holes and open borders (loops with length and
   planarity), non-manifold edges and fins, loose pieces (area, closed or
   not), self-intersections (pairs, grouped into places), almost planar
   openings (patch, largest distance from its plane).
3. **Repairs as separate calls**, each returning the new surface plus a
   map from new to old triangles and points, so MurmelCraft keeps
   patches, colours and line marks: `weld(tol)`, `remove(triangles)`,
   `flip(triangles)` / `orient_outward()`, `fill_hole(loop, Flat |
   Smooth)`, `split_non_manifold(edges)`, `remove_fin(...)`,
   `remove_pieces(...)`, `flatten(patch)`, and `repair_intersections(...)`
   only as its own explicit call.
4. **A hole as an opening:** for a border loop, its best plane and the
   flat cap triangles, so MurmelCraft can name the cap a patch with a
   role (inlet, outlet).
5. **Gap width per triangle:** the width of the fluid in front of every
   triangle (`cap.rs` computes it as `Field`; the shape diameter function
   of Shapira, Shamir and Cohen-Or 2008 is the published form), public,
   for the width map switch (card 5: marks now, the map then).
5a. **A feature's triangles:** each small feature with the triangles of
   its walls (thin gaps and walls) or its face (narrow faces), so the zone
   colour lies exactly on them; MurmelCraft marks a radius around the
   place meanwhile.
6. **Funnels:** places beside a cap or a resolved ring where the width
   stays under two cells, as zones with place, width and length, so the
   view can mark them yellow before meshing.
7. **Why not capped, as data:** `NotCapped` is enough; please keep its
   variants stable (MurmelCraft shows each in words).
8. **Where a cap starts:** the wall each cap closes (the first removed
   triangle's parent), as `kofl mesh` takes it, so the preview and the
   mesh agree on the cap's patch.
9. **A min size per zone:** `CellSize` beside `Uniform` that takes a
   smaller min size in given zones, so "allow smaller cells" need not
   lower it for the whole surface (card 6: global now, per zone then).
10. **Stored JSON types in the crate:** `feature_settings`,
    `small_features` (with `cap`), and a `heal_log` type, so both tools
    serialise from one definition.

## Data on every item

Number, kind, size, the cell size it is judged against, place (a
point and a box), its triangles and points, its lines, the option taken,
the default option, whether it stops the mesh and why in words (a code
plus the numbers that fill it), and for STEP models `cad_face` and
`cad_edge` ids (PM-19).

## Run report (FE-10, FE-11)

One human-readable report beside the mesh, `<mesh>.report.toml` (card 8,
decided):
the surface file's BLAKE3; per small feature by number and place what was
done, the cell size reached and the wall layers there; the cells within
two cell sizes of each feature (count, worst non-orthogonality and
skewness, faces over 70° and 80°); poor-cell places not near a feature;
on a failure the code, message, stage and the nearest line or feature by
number and place; per kept line whether the wall follows it, per relaxed
line the largest wall distance.

## STEP (card 10: way B, MurmelCraft opens STEP itself)

11. **The STEP reader and its tessellation in a shared crate** (like
    `mesh-features`: no other KoflCraft crate as a dependency): read a
    STEP file to bodies, CAD faces (id, name, surface type, colour) and
    CAD edges, unit and uncertainty (STP-01 to STP-04); a watertight
    tessellation with every CAD edge shared by its faces (STP-05); the
    STEP problems (gaps between faces, sliver faces, tiny edges, open
    shells, STP-06) as heal items with `cad_face` and `cad_edge`. Its
    licence and its dependencies' (`step-io` 0.4.0) must be permissive.
    Decided by the maintainer on 2026-12-11: MurmelCraft and KoflCraft
    use the **identical** crate for reading STEP and for the
    tessellation, unchanged in both.
11a. **Triangles that lead back to the exact surface** (proposal, PM-21,
    [step-without-tessellation.md](step-without-tessellation.md)): every
    triangle of the tessellation with its CAD face number, every corner
    with its (u, v) on that face, every CAD edge cut once; and the exact
    queries beside it (closest point, normal, curvature, edge curve), so
    the triangles are MurmelCraft's picture and KoflCraft's start mesh
    while the exact faces stay the geometry.

## kofl mesh and the file

12. **Read a hand-set cell size** of a small feature (`resolve` set by
    hand) from the surface file, as caps, rings and features let go are
    read now; until then MurmelCraft greys *resolve with a size*.
13. **Take the min size from the file** (`feature_settings.min_size`), or
    warn when its own `advanced.thickness.min_size` differs, so *allow
    smaller cells* in MurmelCraft reaches the mesh.
14. **The run report as TOML** beside the mesh, `<mesh>.report.toml`
    (card 8), with the content of the section above.

## Speed on 1 M triangles (live view)

| Call | Target |
|---|---|
| all heal checks except self-intersections | under 1 s |
| self-intersections | under 3 s, with progress and cancel |
| weld, remove, flip (one repair) | under 300 ms |
| fill one hole of 1,000 border points | under 200 ms |
| gap width per triangle | under 2 s, again under 200 ms after a local change |
| `cap_gaps` + `apply_caps` for 20 gaps | under 500 ms (the preview follows each change) |
| `small_features` with caps | under 2 s |

Memory at most about 300 bytes a triangle. `Send + Sync`, no global
state, and a cancel flag with a progress callback on every call over
200 ms. Deterministic: the same input gives the same items in the same
order on every platform.

## Fixture

Done for caps and rings (card 11): `kofl` at d7517e8 wrote
`slotted-chamfered-box-proposed.vtkhdf` in MurmelCraft's
`test-fixtures/surface/` from a made-up box with the crate's slot and
chamfer. Still wanted for Heal: made-up broken shapes (a box with a hole, a box with
near-equal points, an inward box, a fin, a self-crossing pair).

## Also still open from step 2

A tag for the pin; hand-mark rules as crate calls; loose ends of stored
lines; slider speed with cancel and progress.
