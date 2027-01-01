# The liquid of a two-phase result

How `liquid.set` makes its surface, what it promises and what the method
rests on. How to use it is in [post-processing.md](post-processing.md#the-liquid-of-a-two-phase-result),
the requirements are LQ-01 and on in [requirements.md](requirements.md).
Decided by the maintainer's cards of 2027-01-01 (plan *Liquids in
MurmelCraft: SPH and VOF without Blender*); this is the first of its six
stages.

## Why not an iso-surface

A volume-of-fluid solver writes the share of liquid of each cell. An
iso-surface at one half needs values above one half on the cells' corners,
and a thread one cell thick has hardly any. Measured on capsules 14 cells
long that lie askew in a mesh of cubes:

| Thread | Iso-surface at 0.5 keeps | `liquid.set` keeps |
|---|---|---|
| 1 cell | 10 %, in 9 pieces | 100 %, in 1 piece |
| 1.5 cells | 57 % | 100 %, 1 piece |
| 1.5 cells, smeared over its neighbours | 0 % | 100 %, 1 piece |

## The method

1. **Net.** Only the cells within three cells of the surface are worked
   on: those partly filled, and full ones beside empty ones. Their faces
   and the cells themselves are split into tetrahedra, those slices and
   iso-surfaces are cut through, so every cell shape works.
2. **Level.** A corner's value is the mean of the cells about it, weighted
   by the inverse of the distance. The surface is where that value equals a
   level, and the level is not one number: each cell has its own, smooth
   from cell to cell. In up to 80 rounds the volume inside the surface is
   worked out exactly for each tetrahedron, compared with the cells' liquid
   in a window of about three cells, and the level raised or lowered where
   they differ. Where liquid hangs together in the result but the surface
   has parted, the level is lowered along the way between the parts.
3. **Shell.** Marching tetrahedra make the triangles, lids close the liquid
   where it touches the boundary of the mesh. Eight gentle steps even out
   the bumps of the cells' size; each gives the volume it took back. Points
   on a wall slide along it. Last, each piece is brought to the volume of
   the cells about it, by less than half a cell.

The volume stated is that of the finished surface (divergence theorem)
beside the sum over the cells.

## What the tests hold

- Threads of 1 to 4 cells, sheets and drops keep 95 to 105 % of their
  volume in one closed piece, on cubes and on 14-sided polyhedra, sharp and
  smeared.
- A pool stays flat to a hundredth of a cell, up to its walls.
- Two drops a cell apart stay two, a thin jet into a pool stays joined to
  it, bubbles stay bubbles.
- 343,000 cells with 88,000 near the surface take 1.3 s on four cores
  (192,000 triangles; measured once, not a test). Each step of a series
  is made when it is shown and kept.

## Limits

- **The shape of thin liquid is a guess, its volume is not.** Below about
  two cells the cells do not say where in them the liquid lies. *Tell thin
  liquid apart* colours it, and `thin_share` states how much of the volume
  it is: liquid with no cell filled to nine tenths within two cells.
- Drops closer than about one cell to each other can be drawn as one.
- Liquid below a thousandth of a cell is taken as none. What is spread too
  thinly to be drawn anywhere is stated as `volume_mist`.
- It needs the cells: not on the overview of a large mesh (LIQUID002).

## Published work it rests on

- J. C. Anderson, C. Garth, M. A. Duchaineau, K. I. Joy, "Smooth,
  volume-accurate material interface reconstruction", IEEE Transactions on
  Visualization and Computer Graphics 16 (5), 2010: the aim, a smooth
  surface that keeps each material's volume. Its method, an active surface
  in a refined grid, is another one.
- A. Matyas, L. Linsen, B. Hamann, "Metasurfaces: contouring with changing
  isovalue", VMV 2005: a level that changes from place to place.
- A. Doi, A. Koide, "An efficient method of triangulating equi-valued
  surfaces by using tetrahedral cells", IEICE Transactions E74, 1991.
- L. Kobbelt, S. Campagna, J. Vorsatz, H.-P. Seidel, "Interactive
  multi-resolution modeling on arbitrary meshes", SIGGRAPH 1998: the
  umbrella operator.

The loop that lets the level follow the liquid, and the way pieces are kept
together, are our own.

## Patents

Searched on 2027-01-01: surfaces from volume fractions that keep the
volume, iso-surfaces with a level that changes from place to place, drawing
liquids from simulation results.

| Patent | State | What it needs | Here |
|---|---|---|---|
| [US 7,623,992](https://patents.google.com/patent/US7623992B2/en), volume warping for adaptive isosurface extraction | lapsed 2013 (fee) | the grid itself moved by an importance function before the surface is taken | the mesh is never moved |
| [US 11,217,002](https://image-ppubs.uspto.gov/dirsearch-public/print/downloadPdf/11217002), surfaces from an implicit function and a mesh's vertices | active, priority 2020 | attributes of a second mesh's vertices carried to the surface by interpolation, and the surface displaced by them | there is no second mesh; the surface is moved only to give back volume |
| [US 2015/0242545](https://patents.google.com/patent/US20150242545A1/en), a volume-of-fluid method aware of the geometry | application of 2014 | a flow solver: momentum equations, a level set carried by the flow, its correction within cells | nothing is solved or carried: one finished result is drawn |
| [US 8,947,430](https://patents.google.com/patent/US8947430B1/en), particles drawn as a liquid in screen space | active | a picture of the particles' depth, smoothed, with a thickness | never used: the surface is made in space, not in the picture |
| [US 12,437,479](https://patentsgazette.uspto.gov/week40/OG/html/1539-1/US12437479-20251007.html) and its parent US 11,954,802, polygon meshes with vertices found by iteration | active, priority 2022 | a mesh with vertices at estimated places in the voxels; for each voxel the volume that mesh takes up, its error against the voxel's value, and the vertices moved step by step until the errors are small | no mesh exists while the level is found, and what changes is the level of an implicit function, by windows about three cells wide and not cell by cell; the mesh is made once after, and then moved only by what each whole piece lost, never by a cell's error |
| [US 12,597,210](https://patentsgazette.uspto.gov/week14/OG/html/1545-1/US12597210-20260407.html), polygon meshes with sub-cell features | active, filed 2024 | a grid of signed distances and the middles of its cells moved by the gradients at their corners | volumes and no distances; no middle of a cell is moved |
| [US 2019/0304180](https://patents.justia.com/patent/20190304180) (WO 2017/211684), generating a mesh | application of 2017; the claims were not on the page read, its summary was | points spread through a given model until they rest, then joined to a mesh | no points are spread |

No claim read covers what is done here. The closest is US 12,437,479:
moving the vertices of the surface until every cell holds its own volume is
what it describes, and must not be added here. (That idea itself was
published before, for volume fractions, by Anderson, Garth, Duchaineau and
Joy 2010, "Smooth, Volume-Accurate Material Interface Reconstruction", IEEE
TVCG.) This is a reading by the developers and no lawyer's opinion.
