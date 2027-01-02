# The liquid of two-phase and SPH results

How `liquid.set` and `particles.set` with `form` `surface` make their
surfaces, what they promise and what the methods rest on. How to use them
is in post-processing.md, for the [liquid of a two-phase
result](post-processing.md#the-liquid-of-a-two-phase-result) and for
[SPH particles](post-processing.md#sph-particles); the requirements are LQ-01 and on in [requirements.md](requirements.md).
Decided by the maintainer's cards of 2027-01-01 (plan *Liquids in
MurmelCraft: SPH and VOF without Blender*); these are the first two of its
six stages.

Both follow one idea: the surface is where the liquid's share falls below a
level, and the level is not one number but moves from place to place until
the liquid inside is what the result holds there. First the surface from
cells, then [the one from particles](#the-liquid-of-sph-particles).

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

## The liquid of SPH particles

`particles.set` with `form` `surface`. Particles stand for a volume each,
mass over density, and no cells say where it lies. Measured with the same
trial shapes, particles in disorder, detail 2:

| Liquid | Volume drawn | Pieces |
|---|---|---|
| thread 1, 2 and 4 particles thick | 100 % | 1 |
| sheet 1, 2 and 4 particles thick | 100 % | 1 |
| drops of 1, 8, 32 and 552 particles | 100 % | 1 each |
| two balls one and a half particles apart | 100 % | 2 |
| block and thread, half of them particles twice as large | 100 % | 1 |

(99.9 to 100.1 % in each case. One level for all, as it was before, drew a
lone particle at 0.4 of its volume and tore threads.)

1. **Lattice.** Each particle's volume is laid out over the points of a
   lattice with a cubic B-spline as wide as the particle, weights summing to
   one, so each size in a run has its own width. The step is the size of the
   smallest particle over the detail (1, 2 or 4); particles less than a
   quarter as large as the largest count as a quarter. Only blocks of 8 × 8 × 8 points near the surface exist.
2. **Level.** Each particle has one, moved in up to 40 rounds until the
   volume inside the surface near it is its own. Each keeps at least one
   point near it inside, so that no thread loses its middle.
3. **Mesh.** Naive surface nets: one vertex for each loop of the surface
   through a cell of the lattice, so pieces that share a cell stay apart. It
   is smoothed by the umbrella operator, further where the particles are
   larger, the volume this draws in is given
   back, and last each piece moves along its normals to the volume of its
   particles, which is a small fraction of the step.
4. **Drops alone.** A particle with no other within two sizes is a round
   drop of its volume and needs no lattice.

Of a run with several fluids the liquid is the one of the highest mean
density, or the one chosen (`fluid`). `thin_share` is the liquid that is
nowhere near filled to 0.85: thinner than about two particles. 0.9 million
particles of a ragged splash take about 1.4 s on four cloud cores; the
times are in
[performance.md](performance.md#sph-particles).

Limits:

- At detail 1 the lattice is as coarse as the particles, and a thread one
  particle thick may part. Its volume is still drawn.
- Two bodies of liquid closer than about one particle are drawn as one: the
  particles themselves cannot say more.
- Volumes come from the file's `volume`. A file without it has particles of
  the spacing cubed.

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

- J. J. Monaghan, "Smoothed particle hydrodynamics", Annual Review of
  Astronomy and Astrophysics 30, 1992: the cubic B-spline of the particles.
- S. F. F. Gibson, "Constrained elastic surface nets", MICCAI 1998, and
  G. M. Nielson, "Dual marching cubes", IEEE Visualization 2004: the mesh
  from the lattice, and one vertex for each loop through a cell.

Weighed for particles and not used: the stretched kernels of J. Yu and
G. Turk (2013) and the weighted smoothing of F. Löschner and others (2023).

The loops that let the level follow the liquid, and the way pieces are kept
together, are our own.

## Patents

Searched on 2027-01-01 and 2027-01-02: surfaces from volume fractions that
keep the volume, iso-surfaces with a level that changes from place to
place, drawing liquids from simulation results, surfaces from particles,
surface nets.

| Patent | State | What it needs | Here |
|---|---|---|---|
| [US 7,623,992](https://patents.google.com/patent/US7623992B2/en), volume warping for adaptive isosurface extraction | lapsed 2013 (fee) | the grid itself moved by an importance function before the surface is taken | the mesh is never moved |
| [US 11,217,002](https://image-ppubs.uspto.gov/dirsearch-public/print/downloadPdf/11217002), surfaces from an implicit function and a mesh's vertices | active, priority 2020 | attributes of a second mesh's vertices carried to the surface by interpolation, and the surface displaced by them | there is no second mesh; the surface is moved only to give back volume |
| [US 2015/0242545](https://patents.google.com/patent/US20150242545A1/en), a volume-of-fluid method aware of the geometry | application of 2014 | a flow solver: momentum equations, a level set carried by the flow, its correction within cells | nothing is solved or carried: one finished result is drawn |
| [US 8,947,430](https://patents.google.com/patent/US8947430B1/en), particles drawn as a liquid in screen space | active | a picture of the particles' depth, smoothed, with a thickness | never used: the surface is made in space, not in the picture |
| [US 12,437,479](https://patentsgazette.uspto.gov/week40/OG/html/1539-1/US12437479-20251007.html) and its parent US 11,954,802, polygon meshes with vertices found by iteration | active, priority 2022 | a mesh with vertices at estimated places in the voxels; for each voxel the volume that mesh takes up, its error against the voxel's value, and the vertices moved step by step until the errors are small | no mesh exists while the level is found, and what changes is the level of an implicit function, by windows about three cells wide and not cell by cell; the mesh is made once after, and then moved only by what each whole piece lost, never by a cell's error |
| [US 12,597,210](https://patentsgazette.uspto.gov/week14/OG/html/1545-1/US12597210-20260407.html), polygon meshes with sub-cell features | active, filed 2024 | a grid of signed distances and the middles of its cells moved by the gradients at their corners | volumes and no distances; no middle of a cell is moved |
| [US 2019/0304180](https://patents.justia.com/patent/20190304180) (WO 2017/211684), generating a mesh | application of 2017; the claims were not on the page read, its summary was | points spread through a given model until they rest, then joined to a mesh | no points are spread |
| [US 7,629,973](https://patents.justia.com/patent/7629973), surface of a fluid from particles | filed 2006; whether it is in force was not found | particles with a place and a radius, a grid over their box, an implicit function on it, and a mesh by division into tetrahedra that treats zeros of the function apart | no tetrahedra are used for particles: surface nets on a lattice near the surface alone; volumes and not radii; a level for each particle |
| [US 8,010,330](https://patents.justia.com/patent/8010330), surfaces of particles coherent in time | filed 2008 | the surface between two states of the particles, made coherent by their velocities and signed distances | one step alone is drawn, with no velocities and no distances |
| [US 6,084,593](https://patents.google.com/patent/US6084593), surface net smoothing | expired 2018-05-14 (as Google Patents states) | the surface nets of Gibson | free to use |

No claim read covers what is done here. The closest is US 12,437,479:
moving the vertices of the surface until every cell holds its own volume is
what it describes, and must not be added here. (That idea itself was
published before, for volume fractions, by Anderson, Garth, Duchaineau and
Joy 2010, "Smooth, Volume-Accurate Material Interface Reconstruction", IEEE
TVCG.) This is a reading by the developers and no lawyer's opinion.
