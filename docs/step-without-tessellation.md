# Meshing a STEP file without a tessellation as the geometry

**Status:** investigation of 2026-12-11, asked by the maintainer, who
chose **route 2, exact faces behind a start mesh**, on a decision card the
same day (PM-21 in [requirements.md](requirements.md)).
Decided the same day: MurmelCraft and KoflCraft use the **identical**
crate for reading STEP and for its tessellation (PM-19). The work is
KoflCraft's; this page says what MurmelCraft expects of it. KoflCraft
was read at commit d7517e8.

## Result

KoflCraft can mesh a STEP file with the exact CAD faces as the geometry,
so no tessellation tolerance enters the mesh. Its block mesher does so
already: wall nodes sit on the STEP faces to 1e-16 m
(`research/step-cad-surfaces.md` there). The polyhedral mesher can do
the same with a moderate change: its wall remesher projects onto the
exact faces instead of onto STL triangles.

Triangles do not disappear, but none of them is the geometry:

- the wall mesh itself, the product, at the cell size, every node on a
  CAD face;
- a coarse start mesh for the remesher: only its connectivity matters,
  and it is thrown away;
- the picture in MurmelCraft (a graphics card draws triangles).

## What KoflCraft uses the input triangles for today

| Use | Where in KoflCraft | Without tessellation |
|---|---|---|
| closest point when a wall node is projected | `remesh.rs` (Botsch and Kobbelt 2004) | closest point on the exact faces (`ExactSurface::closest`, tested on the heat exchanger) |
| curvature for the edge length that keeps the chord error | `sizing/surface.rs` (normal cycle) | curvature of the exact surface: closed form for plane, cylinder, cone, sphere, torus; derivatives for B-splines |
| feature lines and corners | `remesh.rs`, `mesh-features` | the CAD edges with their exact curves, keep or relax (built for block grids) |
| start mesh for split, collapse, flip | the STL | a coarse watertight start mesh: the one place a triangulation is still needed |
| final check of the wall deviation | `remesh.rs` | distance to the exact faces: the true error |
| inside and outside | `scaffold.rs` | no change: decided by the wall mesh |
| gap and wall thickness for sizing | `sizing/thickness.rs` | on the start mesh or the wall mesh |
| patches | facet lists | CAD face numbers and names |

## Four routes

| Route | Wall mesh made by | Error against the CAD | Small CAD faces and edges | Work | Verdict |
|---|---|---|---|---|---|
| 1 tessellate, then mesh the triangles | a fine triangle surface (STP-05) meshed like an STL | two tolerances add up | keep or relax on triangle lines | smallest | works, throws the exact surface away |
| 2 exact faces behind a start mesh | a coarse watertight start mesh for the connectivity; every node projected onto the exact faces and edge curves | one tolerance, measured against the CAD | relaxed edges are crossed, kept edges are exact curves | moderate | **decided** |
| 3 mesh each face in its parameter plane | edges first, then each face in (u, v) with the surface metric, as Gmsh does | as route 2 | every CAD edge ends up in the mesh | large: metric Delaunay or advancing front, seams, poles, bad parametrisations | not now: against keep or relax |
| 4 no surface triangles at all | seeds on the exact faces, inside and outside by winding numbers on trimmed NURBS | smallest | open research | a new mesher | not recommended |

Route 2 is where the feature-line work points: a mesh must not follow
every edge. Route 3 follows every CAD edge by construction; route 2
remeshes across relaxed edges and slides nodes along kept ones.

Route 4 has building blocks: Spainhour and Weiss (2025) answer inside and
outside directly on trimmed NURBS, robust to gaps; VoroCrust (Abdelkader
et al. 2020) conforms Voronoi cells to a surface without clipping, but
takes a triangulated surface; NEFEM meshes (Zou et al. 2024) keep exact
NURBS in the boundary elements, start from a triangulation too, and need
their own solver. FoehnCraft is a finite-volume solver on polyhedra with
flat faces: it sees node positions, and route 2 puts those on the CAD.

## The shared crate with route 2

1. **Reader:** KoflCraft's `mesh_geometry::step` (bodies, faces, edges,
   unit, uncertainty) on `step-io` 0.4.0 (MIT or Apache-2.0).
2. **Exact geometry:** `cad.rs` and `trimmed.rs`: closest point, normal,
   curvature, edge curves, point inside the trimming loops.
3. **One tessellator with two users:** MurmelCraft draws its triangles,
   KoflCraft takes them as the start mesh. Every CAD edge is cut once and
   shared by its faces; every triangle carries its face number, every
   corner its (u, v).

The tessellator's tolerance then is no meshing setting: a coarse
tessellation gives the same mesh as a fine one, within the remesher's
tolerance. Its topology must match the B-rep exactly; Zhou et al. (2026)
show a way that guarantees it (sample the 3D edge curves, embed each loop
on the face mesh, stitch along shared edges), to be written clean-room
from the paper.

## What changes in Prepare for meshing

| Step | STL | STEP with exact faces |
|---|---|---|
| Heal | triangle checks | B-rep checks: every edge used by two faces, gaps against the file's uncertainty, sliver faces, tiny edges (STP-06); self-intersections on the start mesh |
| Patches | picked facets | CAD faces by number, name, body or surface kind |
| Edges | lines found by angle | the CAD edges, keep or relax (FE-14) |
| Small features | on triangles | narrow faces from exact area and perimeter; thin gaps on the start mesh, with face numbers |
| Save | the triangles and the decisions | the decisions by face and edge number and the STEP file's digest; triangles for display only |
| Mesh | remesh onto the triangles | `kofl mesh` reads the STEP again and remeshes onto the exact faces |

The last two rows follow the cap rule (PM-16): the file stores the
decision, the mesher redoes the geometry from the source.

## Risks

| Risk | Answer |
|---|---|
| faces meet only within the file's uncertainty | nodes on a shared edge lie on the one edge curve, so the mesh is closed |
| projection near trims, seams, poles | met in the block mesher already; a full torus is still refused there |
| speed of exact closest points | analytic faces are closed form; the last face is reused (`NearHint`) |
| surface kinds without an exact form | the run stops and names the faces |
| damaged files | the B-rep heal checks report them before meshing |

## Sources

- J. Spainhour, K. Weiss, *Robust Containment Queries over Collections of
  Trimmed NURBS Surfaces via Generalized Winding Numbers*, 2025,
  <https://arxiv.org/abs/2504.11435>.
- Y. Zhou, D. Zint, N. Izadyar, M. Tao, D. Panozzo, T. Schneider,
  *Topology-First B-Rep Meshing*, 2026, <https://arxiv.org/abs/2604.02141>.
- X. Zou, S. B. Lo, R. Sevilla, O. Hassan, K. Morgan, *The generation of
  tetrahedral meshes for NURBS-enhanced FEM*, Engineering with Computers
  40, 2024.
- A. Abdelkader et al., *VoroCrust: Voronoi Meshing Without Clipping*,
  ACM Transactions on Graphics, 2020.
- C. Geuzaine, J.-F. Remacle, *Gmsh*, IJNME 79, 2009; J.-F. Remacle,
  C. Geuzaine, *Gmsh's approach to robust mesh generation of surfaces
  with irregular parametrizations*, 2022.
- H. Borouchaki, P. L. George, F. Hecht, P. Laug, E. Saltel, *Delaunay
  mesh generation governed by metric specifications*, 1997.
- M. Botsch, L. Kobbelt, *A Remeshing Approach to Multiresolution
  Modeling*, SGP 2004; M. Dunyach et al., *Adaptive Remeshing for
  Real-Time Mesh Deformation*, Eurographics 2013.
- L. Piegl, W. Tiller, *The NURBS Book*, 1997.
