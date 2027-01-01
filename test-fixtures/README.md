# Test fixtures

KoflCraft hand-off meshes (`foehncraft.vtu`, KoflCraft `docs/foehncraft.md`),
made with KoflCraft (MIT, github.com/chiefenne/KoflCraft) at commit `9da116f`
on 2026-11-23. Nothing here was edited by hand.

| Folder | Made with | What it checks |
|---|---|---|
| `box/` | `kofl generate test-fixtures/box-4.json box.mesh.json`, then `kofl export box.mesh.json foehncraft foehncraft.vtu` | 4 Voronoi polyhedra, 6 named patches with role `unspecified`, the digests as field data |
| `channel/` | `kofl generate-channel test-fixtures/straight-channel.json channel` (`foehncraft.vtu` and `mesh-evidence.json` of the bundle) | 776 cells with prism layers, patches `inlet`, `outlet`, `walls` with roles, the evidence beside the mesh |
| `blocks/tetrahedron.vtu` | KoflCraft at commit `193b555` (2026-11-27): `kofl call block.template` with `{"config": {"template": "tetrahedron", "cells": [6, 6, 6, 6]}}`, then `kofl call block.grid`; the `volume.vtu` of the output | a regular tetrahedron as four hexahedral blocks (864 cells), cell fields `BlockId`, `I`, `J`, `K`: colour by category and the exploded view |

## FoehnCraft results (`vtkhdf/`)

Written by `python3 -I test-fixtures/vtkhdf/make_vtkhdf.py` with h5py (BSD)
on the HDF5 library, so MurmelCraft's own HDF5 and VTKHDF readers are
checked against an independent writer. The meshes are `box/` and
`channel/` above, and a plane channel the script makes; the layout follows FoehnCraft's `fields.vtkhdf` (MIT,
github.com/chiefenne/Foehncraft, `docs/interfaces.md`, "Files of a run").
The fields are analytic functions of the cell and face centres, so the
tests know every value.

| File | What it checks |
|---|---|
| `vtkhdf/channel_fields.vtkhdf` | a PartitionedDataSetCollection with the cells in `internal` and one PolyData block per patch; cell fields velocity (vector), speed, pressure, k, omega, nu_t with units; boundary fields wall_shear_stress and y_plus; the run's root attributes (iteration 250) |
| `vtkhdf/box_chunked.vtkhdf` | the 4 Voronoi polyhedra of `box/` with 14 cell fields (two chunks each, deflate with the shuffle filter), units in one attribute, step and time |
| `vtkhdf/box_latest.vtkhdf` | the same written with the newest HDF5 file format (`libver="latest"`): compact datasets, a single-chunk dataset, a big-endian dataset and many root attributes |
| `vtkhdf/shock_fields.vtkhdf` | a plane channel one hexahedron thick (60 × 30 cells, made by the script, not by KoflCraft), as FoehnCraft's 2-D cases are, with the oblique shock of a Mach 2 flow over a 10° wedge (shock angle 39.3°, density ratio 1.458, pressure ratio 1.707 from the oblique shock tables, NACA 1135) smeared over 0.02 m and a hot bubble behind it: density, pressure, temperature and velocity, deflate with the shuffle filter; the schlieren images' tests and help picture |
| `vtkhdf/blast_fields.vtkhdf` | a box of 40 × 25 × 25 hexahedra (1.6 × 1 × 1 m, made by the script) with a cube of 5 × 5 × 5 cells left out as a body (patch `body_wall`), walls on the sides (`side_walls`) and on the front and back (`window_walls`, a test section's windows), inlet and outlet: the density and temperature of a spherical blast wave about the cube (radius 0.38 m, smeared over 0.04 m) and a light wake behind it, analytic in the cell centres; the tests of the schlieren image along the line of sight |

## Blocked VTKHDF from KoflCraft (`vtkhdf/koflcraft/`)

Written by KoflCraft's own writer of the blocked layout
(`docs/blocked-vtkhdf.md`, layout 1), KoflCraft PR #38 (MIT, branch
`claude/project-thread-3olzu6`, 2026-11-24), and copied unchanged, so the
blocked reader is checked against a writer that is not MurmelCraft's.
KoflCraft checked them with h5py 3.16 and VTK 9.7.2.

| File | What it checks |
|---|---|
| `vtkhdf/koflcraft/channel.vtkhdf` | the mesh of `channel/foehncraft.vtu` (776 cells) in one block, patches with their `role` attributes |
| `vtkhdf/koflcraft/box4.vtkhdf` | the mesh of `box/foehncraft.vtu` (4 Voronoi cells), 6 patches, the `koflcraft_*` digests as attributes of `/VTKHDF` |

## OpenFOAM polyMesh cases (`openfoam/`)

| Folder | Made with | What it checks |
|---|---|---|
| `openfoam/box/constant/polyMesh` | KoflCraft (MIT) at commit `5b283ff` on 2026-11-23: `kofl generate test-fixtures/box-4.json box.mesh.json`, then `kofl export box.mesh.json openfoam box-of`; the files of `box-of` copied unchanged | KoflCraft's ascii polyMesh with `cellZones` (zone `fluid`) and `mesh-evidence.json` with a digest per file: the same mesh as `box/foehncraft.vtu`, and the green badge |
| `openfoam/channel_ascii` | Copied unchanged from FoehnCraft (MIT, github.com/chiefenne/Foehncraft, `crates/foehncraft-mesh/tests/data/openfoam`, commit `d4f1878`); made there with OpenFOAM's `blockMesh`, `topoSet` and `setsToZones` (FoehnCraft `tools/mesh/openfoam_test_meshes.md`) | 16 hexahedra, patches `inlet`, `outlet`, `walls` (type wall), `sides` (type empty), cell zones `right` and `left` |
| `openfoam/channel_binary` | As above, after `foamFormatConvert` with `writeFormat binary` | binary lists and `faceCompactList`, `arch "LSB;label=32;scalar=64"` |
| `openfoam/dual_polyhedra` | As above: a Gmsh tetrahedral cube, `gmshToFoam`, `polyDualMesh 80 -overwrite` | 81 true polyhedra, no `cellZones` |

The files are data written by the OpenFOAM utilities, not OpenFOAM source;
no OpenFOAM code was read. The gzip case of the reader tests compresses
`channel_binary` at run time.

A larger mesh for trying the window (not in the repository, 1 MB):
`kofl generate-duct test-fixtures/elbow/elbow.stl test-fixtures/elbow/patches.json test-fixtures/elbow/partition.json polyhedral elbow`
writes `elbow/foehncraft.vtu` (1,082 polyhedral cells).

## Fluent meshes (`fluent/`)

Copied unchanged from FoehnCraft (MIT, github.com/chiefenne/Foehncraft,
`crates/foehncraft-mesh/tests/data/fluent_msh`, commit `fac2b22`), where
`tools/mesh/fluent_msh_fixtures.py` writes them from the OpenFOAM test
meshes that `openfoam/channel_ascii` and `openfoam/dual_polyhedra` above
are copies of, so each reads as the same mesh as its polyMesh. Written by
a plain Python script from the public description of the format; no
ANSYS file or code.

| File | What it checks |
|---|---|
| `fluent/channel_hex.msh` | ASCII, 16 hexahedra, quadrilateral faces, cell zones `right` and `left`, face zones `inlet`, `outlet`, `walls`, `sides` named by `(45 ...)` |
| `fluent/channel_hex_flipped.msh` | the same with every face turned round (nodes reversed, cells swapped): faces are turned by geometry |
| `fluent/channel_hex_binary.msh` | the same with binary single-precision sections (2010, 2013) |
| `fluent/dual_polyhedra.msh` | ASCII, 81 polyhedra, mixed faces (node count first), one unnamed cell zone |
| `fluent/dual_polyhedra_binary.msh` | the same in binary double precision (3010, 3012, 3013) with a section the reader skips (3059) |

## STL surfaces (`stl/`) and surface files (`surface/`)

Synthetic shapes only, made from their coordinates; no customer or CAD
geometry. The checks of the STL reader and the surface file are in
`crates/murmel-mesh/src/stl.rs` and `surface_file.rs`
([docs/surface-file.md](../docs/surface-file.md)).

| File | Made with | What it checks |
|---|---|---|
| `stl/box-named.stl` | `python3 -I test-fixtures/stl/make_stl.py` (standard library only) | the unit box in ASCII, one solid per side (`bottom`, `top`, `front`, `back`, `inlet`, `outlet`): patches and roles from solid names, no warning |
| `stl/box-binary.stl` | as above | the same box in binary, its header starting with `solid`: the same points and facets |
| `stl/box-open.stl` | as above | the box without its top: MESH022 (4 open edges) |
| `stl/box-flipped.stl` | as above | the binary box with one facet turned: MESH024 |
| `stl/cylinder.stl` | as above | a cylinder of 64 segments along x with flat fan caps (`wall`, `inlet`, `outlet`): closed, outward, for the patch editor's plane pick (a cap, not the side) |
| `stl/koflcraft-unit-box.stl` | Copied unchanged from KoflCraft (MIT, github.com/chiefenne/KoflCraft, `test-fixtures/unit-box.stl`, commit `33bdee1`) | solid names with spaces (`west inlet` → `west_inlet`, source name kept), the box KoflCraft's patch tests use |
| `step/elbow.step` | Copied unchanged from KoflCraft (MIT, github.com/chiefenne/KoflCraft, `test-fixtures/block-bench/elbow.step`, commit `c0a3c43`), written there by its `make_step_cases.py`: no third-party data | a 90 degree elbow (radius 50 mm, bend 150 mm, legs 150 mm) as one solid in millimetres: STEP reading, units, outward normals |
| `step/elbow.patches.json`, `step/elbow-coarse.patches.json` | written by KoflCraft (commit `0ac9248`): `kofl call patch.propose` on `step/elbow.step`, the second with `"resolution": {"preset": "coarse"}` | patch maps 1.0 and 1.2 of the elbow: both programs cut a STEP file into the same triangles in the same order |
| `step/valve_block.step` | `python3 make_valve_block.py OUT_DIR` in `step/`, with Gmsh 4.15.2 (run as a program, its OpenCASCADE writes the file; names and colours are added by the script): no third-party data | a block with a cross bore and a pin in it, 40 x 40 x 30 mm: two bodies with a name and a colour each |
| `step/path_and_box.step`, `step/path_rings_inch.step` | `python3 -I make_paths.py` in `step/`, with OpenCascade 8.0 (cadquery-ocp from PyPI) as a separate program: no third-party data | curves that belong to no face, for flight paths: a line, a quarter circle and a line beside a box, in mm; a circle and a square of four lines drawn in any direction, in inches |
| `step/flanged_elbow.step`, `step/two_channels.step` | Copied unchanged from KoflCraft (MIT, github.com/chiefenne/KoflCraft, `test-fixtures/flow-parts`, commit `922f354`), written there by its `make.py` with Gmsh 4.15.2 as a separate program: no third-party data | parts drawn as metal, in millimetres: a bent pipe with two flanges and eight bolt holes (fluid 23509.12 mm³, two openings), and a plate with two passages that do not meet (4712.39 and 3015.93 mm³) |
| `step/loose_pipe.step` | Copied unchanged from KoflCraft (MIT, github.com/chiefenne/KoflCraft, `test-fixtures/flow-assemblies`, commit `14d69be`), written there by its `make.py` with Gmsh 4.15.2 as a separate program: no third-party data | an assembly in millimetres: a pipe in two halves through a tank with two ports, 0.1 mm of play round it in both walls and between the halves, and a block that floats in the tank: three gaps, two fluids (57604.868 and 4021.239 mm³ with the gaps closed) |
| `step/SHELL_TUBE_HX.step` | Copied unchanged from KoflCraft (MIT, github.com/chiefenne/KoflCraft, `test-fixtures/heat-exchanger`, commit `14d69be`), drawn by the maintainer in Autodesk Fusion | a shell-and-tube heat exchanger of several solids that touch, its nozzles open: the air side is 1166661 mm³ after Gmsh |
| `porous/can.stl` | written for these tests from its closed form (standard library only) | an open can of 24 sides along z, bore 20, outside 24, 30 long: closed, 192 triangles; the housing of the porous structure tests, its two openings the ports |
| `surface/vtk-sphere.vtkhdf` | `python3 -I test-fixtures/surface/make_vtk_surface.py` with VTK 9.7.2 (BSD, `pip install vtk`), its own `vtkHDFWriter` | a PolyData of another writer: chunked datasets, VTKHDF 2.8, variable-length field-data strings `patch_names`, `patch_roles`, cell data `patch` |
| `surface/tjunction.vtkhdf` | copied from KoflCraft's `test-fixtures/tjunction/` (a made-up T-junction of pipes, public; written by MurmelCraft 0.7.2) | surface file 1.0 with patches: the input of the feature-line contract test |
| `surface/tjunction-proposed.vtkhdf` | KoflCraft `kofl` built at commit fba99b1 (first c5fd430; d7517e8 added `resolve_rings` and `ring_cells` to the stored settings, fba99b1 the triangles of each thin gap to the small features; the lines never changed): `edge.propose` with `cell_size` 0.12 on `tjunction.vtkhdf` | surface file 1.1 as KoflCraft writes it: 12 lines (11 patch borders, 1 sharp line), one thin gap resolved with cells of 0.0785 |
| `surface/tjunction-prepared.vtkhdf` | the same `kofl`: `edge.set` with `class` relax, `lines` [1] on the proposed file | a line relaxed by hand (origin 1, reason 20) and the proposal run again |
| `surface/slotted-chamfered-box.stl` | `python3 -I test-fixtures/surface/make_slotted_chamfered_box.py <out>` (standard library only): a made-up fluid box 10 × 10 × 10 with KoflCraft's blind slot 0.6 × 6 × 2 on its top (its `slotted_box` test shape) and one top edge chamfered 0.4 × 0.4 (the section of its `chamfered_bar`) | the input of the cap and narrow-ring contract test: closed, outward, volume 1006.4 |
| `surface/slotted-chamfered-box-proposed.vtkhdf` | KoflCraft `kofl` built at commit 5cce829 (first d7517e8, then fba99b1; since its #310 the gap finder's rays are exact and the slot's two end walls count to its gap, 32 triangles instead of 24): `edge.propose` with `cell_size` 2.0 and `min_size` 0.1 on the STL | surface file 1.1 as KoflCraft writes it: 27 lines, 7 small features, among them the slot as a thin gap 0.6 with action `cap` and the chamfer as a narrow face resolved with cells of 0.535 |

## Tables of a spray run (`spray-run/`)

Written by FoehnCraft (MIT, github.com/chiefenne/Foehncraft) at the head of
pull request #265 (`8c1efc5`, stage SP1b, 2026-11-24): `foehn flow
examples/cases/flow/spray_datums.toml --out <dir>`, a 3-second run of
the gallery case `spray_datums` (one injector `nozzle`, six surface
datums and one box). The CSV files are copied unchanged (three of the six
histograms); `result.json` keeps only the first solve's `datums` and
`spray` (the end-of-run statistics), cut by a Python script, no number
changed. Layouts: FoehnCraft `docs/interfaces.md`, "Files of a run".

| File | What it checks |
|---|---|
| `spray-run/datums.csv` | format `foehncraft-datums 1`: 7 datums (6 surfaces with liquid columns, the volume `nozzle_box`), a row every 10 steps |
| `spray-run/spray.csv` | format `foehncraft-spray 1`: the mass book every step and injector `nozzle` with its penetration |
| `spray-run/spray_hist_{outlet,floor,x06}.csv` | format `foehncraft-spray-histogram 1`: 40 log bins from 1 µm to 1 mm plus the under and over rows, per interval |
| `spray-run/result.json` | the end-of-run statistics of the datums and the spray |

## Injector devices (`spray-device/`)

`spray-device/devices.vtu` was written by FoehnCraft's tool `spray.place`
(MIT, github.com/chiefenne/Foehncraft, main `b7955a3`, 2026-11-28) for the
five-hole nozzle of its gallery 341, copied unchanged:

    echo '{"file": "examples/cases/flow/spray_multihole_device_injectors.toml", "out": "place"}' \
      | foehn call spray.place --input -

| File | What it checks |
|---|---|
| `spray-device/devices.vtu` | FoehnCraft's device layout (D345): one device without a surface, 5 hole axes (lines) and 5 injector cones (closed polylines of 37 points), cell fields `device`, `part`, `hole`, `injector` |

## A two-phase result (`two-phase/`)

`two-phase/jet.vtu` was written by `two-phase/make.py` (ours, MIT): the
liquid's share of 2880 hexahedra for made-up shapes, not a computed flow.

| File | What it checks |
|---|---|
| `two-phase/jet.vtu` | `liquid.set`: a jet 1.3 cells thick, two drops ahead of it and a pool, as `volume_fraction`; `speed` to colour them by |

## Runs for the Run monitor (`runs/`)

Written by FoehnCraft (MIT, github.com/chiefenne/Foehncraft) 1.7.0 at
`e5f658d` (2026-12-07), built with `--no-default-features` (no VTKHDF
output), from the gallery cases with smaller meshes and fewer
iterations; the files are copied unchanged:

| File | What |
|---|---|
| `runs/cavity-32/{residuals,balance}.csv`, `flow.log` | `foehn flow examples/cases/flow/cavity_re100.toml --set 'mesh.generate.cells=[32,32,1]' --set solver.max_iterations=120 --set output.vtkhdf=false`: format `foehncraft-residuals 1`, 120 iterations, and its log |
| `runs/cavity-48/residuals.csv`, `flow.log` | the same case on 48 x 48 cells, 200 iterations: a second run to compare |
| `runs/cavity-transient/{history,forces}.csv`, `flow.log`, `run.jsonl` | `cavity_re100_transient.toml` on 24 x 24 cells, 40 steps: `foehncraft-history 1` and `foehncraft-forces 1` over step and time, and the run record (`foehncraft.run_record` 2.0, a step and a balance a line) |
| `runs/couette-levels/run.jsonl` | `foehn flow examples/cases/flow/taylor_couette_mrf.toml --set output.vtkhdf=false --set solver.max_iterations=80`: the run record alone, three solves of a grid study (80 iterations each) with the rotor's torque in the log's table |
| `runs/log-only/flow.log` | the log of `cavity-32` alone, as when a log is sent without its tables |
| `runs/monitors/monitors.csv` | hand-written (not solver output) in the CSV-with-TOML-header layout proposed to FoehnCraft on 2026-12-07: `foehncraft-monitors` version 2, 60 steps of a torque, a shaft power and a heat flow |

## Files written by h5py (`vtkhdf/h5py/`)

Written by `python3 -I test-fixtures/vtkhdf/h5py/make.py test-fixtures/vtkhdf/h5py`
with h5py 3.16 (HDF5 2.0); each case is a function there and its
docstring says what it stores. One small UnstructuredGrid (a strip of 8 to
3,000 tetrahedra; the tests know every value) stored the ways a Python
script stores it. The same script and most files are in FoehnCraft's
`crates/foehncraft-mesh/tests/data/vtkhdf/h5py/`.

| Files | What they check |
|---|---|
| `type_fixed_*`, `type_vlen_*`, `type_array_of_one` | every string form of the `Type` attribute: fixed null-terminated, null-padded and space-padded, fixed UTF-8, variable-length ASCII and UTF-8, a 1-element array |
| `type_committed`, `type_committed_latest` | `Type` with a committed (shared, named) datatype |
| `type_dense_attrs`, `type_huge_attr` | `Type` among 20 attributes in dense storage, and next to a 72 kB attribute stored as a huge heap object |
| `type_missing`, `type_number` | must be refused with `MESH018` naming why |
| `gzip_shuffle`, `gzip_v110` | deflate with shuffle (version 1 B-tree), one chunk (single-chunk index) |
| `fixed_array_v110`, `paged_fixed_array_v110` | the fixed-array chunk index, and paged (1,500 chunks) |
| `extensible_array_*` | resizable rows (`maxshape=(None, …)`): the extensible-array index, with secondary blocks, deflate, and from `libver="latest"` (layout message version 5) |
| `btree2_*` | two resizable dimensions: the version 2 B-tree index with internal nodes, deflate, `latest` |
| `sparse_arrays.h5` | not VTKHDF: chunks mostly unwritten, so whole pages of a paged fixed array and of an extensible array's paged data blocks are missing |

## Blockings (`blocking/`)

Made up for the prototypes of the Blocking editor (2026-12-14, round 3,
PR #217); no real part. MIT, as the repository.

| File | What |
|---|---|
| `blocking/tee/topo.json` | a tee of five hexahedral blocks of 6 x 6 x 6 cells, built by hand in the prototype's window, `koflcraft.block-topology` 1.0 with its wall `tee.stl` and the patches `wall` and `open`; KoflCraft's `kofl mesh` grids it into 1,080 cells (smallest scaled Jacobian 1.000) |
| `blocking/duct2d/blocks.json`, `settings.json` | the 12 blocks KoflCraft proposes for a made-up duct with a step (120 x 40 x 10 mm, five outline corners at right angles and one inner one), written by `kofl mesh duct.stl plan --units mm --cells quads --plan --level coarse`; `koflcraft.section-blocks` 2, 2,597 cells |
| `blocking/tee/tee.stl` | the tee's wall, 216 triangles, ASCII STL, from the prototype's built-in shape `shapes3::tee` |
