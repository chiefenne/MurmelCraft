# STL surfaces and the surface file

MurmelCraft opens an STL surface (File, Import, "STL surface…", or
`mesh.open` with an `.stl` path) so that its boundary patches can be
defined by picking (the patch editor, `patch.*` tools). The surface and
its patches are saved in MurmelCraft's own **surface file**, a VTKHDF
PolyData (`.vtkhdf`) that File, Open reads back as the same surface
(the maintainer's decisions of 2026-11-29). Until KoflCraft reads the
surface file, the patch editor also writes the STL with named solids and
KoflCraft's patch map for meshing.

## 1. Reading an STL

The reader (`murmel_mesh::stl`) follows the STL description of 3D
Systems (1989) and the rules of KoflCraft's STL import, so both number
points, facets and patches alike and a KoflCraft patch map fits the
surface MurmelCraft shows:

| Rule | What MurmelCraft does |
|---|---|
| ASCII or binary | Binary when the file is exactly 84 + 50 bytes per facet of the count in its header (a binary header may start with `solid`); otherwise ASCII, read by its words, whatever the lines and the case. The reader is the crate `mesh-query` that KoflCraft and FoehnCraft read with, so all three take and refuse the same files. |
| Facet order | Facet *i* of the file is facet *i* of the surface: none is dropped or moved, degenerate ones too. |
| Welding | Corners with the same coordinates are one point (their `f64` bits compared, `-0` taken as `0`; binary coordinates are `f32` widened to `f64`). |
| Orientation | The order of the corners gives the side a facet faces; the normal in the file is checked to be three numbers, not used. |
| Patches | Every ASCII `solid <name>` is a patch, in the order first met; solids of the same name are one patch. A binary file, or a solid without a name, is the patch `surface`. |
| Names | Made FoehnCraft boundary names: ASCII letters, digits, `_` and `-`, any other character `_`, at most 64 characters, made unique with `_2`, `_3`, … The solid's own name is kept as `source_name` when it differs. |
| Roles | Guessed from the solid's name: it holds `inlet`, `outlet`, `wall`, `symmetry` or `interface` (in any case), else `unspecified`. |
| Unit | An STL says none, so its numbers are millimetres until you say otherwise (`prepare.set_unit`, or *Numbers are* in Prepare for meshing). They are kept as they are in the file. |
| Digest | `stl_sha256`, the SHA-256 of the file's bytes, which KoflCraft's patch map (`koflcraft.patch-map` 1.0) names the STL by; `stl_format` (`ascii`, `binary`) and `stl_name` (the file name) beside it in the metadata. The window still checks the file with BLAKE3 as every other. |

## 2. Checks: warnings, never a refusal

A broken file (an ASCII word out of the `solid`, `facet normal`,
`outer loop`, `vertex` ×3, `endloop`, `endfacet`, `endsolid` order, a
coordinate that is not a finite number, a binary size that does not fit
its count) does not open (`MESH021`, with the line; `MESH010` for no
facets). A surface that reads but is wrong opens anyway, and each kind
of fault gives one warning with its count and the first facet found:

| Code | The surface … | KoflCraft |
|---|---|---|
| `MESH022` | is not closed: edges of one facet only (holes, gaps between solids) | refuses it |
| `MESH023` | is not manifold: edges of more than two facets | refuses it |
| `MESH024` | is wound both ways: an edge used twice in the same direction | refuses it |
| `MESH025` | is closed and wound one way but encloses no positive volume (wound inward, or flat) | refuses it |
| `MESH026` | is in several pieces that share no edge | takes several closed pieces as one domain boundary |
| `MESH027` | has degenerate facets: a corner twice, or the corners on one line | — |

The volume is the sum of the signed tetrahedra of the facets with a
point of the surface (the divergence theorem); it is taken only for a
closed surface wound one way. `mesh.open` lists the warnings, the status
bar shows the first.

## 3. The surface file

A VTKHDF file (VTK's "VTKHDF File Format", PolyData, version 2.4), so
ParaView and VTK (checked with VTK 9.7.2) open it and colour it by
`patch`:

```text
/VTKHDF                     attributes: Type = "PolyData", Version = [2, 4],
                            murmelcraft_surface = "1.0", murmelcraft_version,
                            stl_sha256, stl_name, stl_format (the source STL)
                            step_sha256, step_name, step_unit, step_system,
                            step_resolution (the source STEP file and how
                            finely its faces were cut, as JSON),
                            length_unit = "mm", "cm", "m" or "in" (since
                            2026-12-26; also in format 1.1)
  NumberOfPoints [1]        the point count
  Points [n, 3]             f64
  Vertices, Lines, Strips   empty (NumberOfCells 0)
  Polygons                  NumberOfCells [1], NumberOfConnectivityIds [1],
                            Offsets [m + 1], Connectivity (i64)
  CellData/patch [m]        i32: the patch of each facet, facets in the
                            STL's order (KoflCraft's facet_patch)
  PointData                 empty
  FieldData/patch_names [k]        variable-length strings
  FieldData/patch_roles [k]        "" for unspecified
  FieldData/patch_source_names [k] "" when the name is the source's
  FieldData/patch_colors [k]       "#RRGGBB" per patch (since MurmelCraft
                                   0.8; optional, "" for none)
  FieldData/heal_log [1]           the repairs done to the surface, JSON:
                                   {"source", "entries": [...]}, KoflCraft's
                                   HealLog (optional; also in format 1.1)
```

`length_unit` says what the points are measured in; the numbers are those
of the source. A file without it, written before 2026-12-26, is in metres
when it has `step_sha256`, else in millimetres. Another word there is
refused (`MESH018`), never guessed. KoflCraft and FoehnCraft read the same
attribute.

A healed surface has no `stl_sha256`: its triangles are no longer those of
the STL, so a patch map of the STL does not fit it.

The strings are variable-length (in a global heap), as VTK writes them:
VTK's reader crashes on fixed-length strings in field data.

### 3.1 Version 1.1: feature lines and small features

A surface whose feature lines were found (the Edges step of Prepare for
meshing, `edge.detect`, `edge.propose`) is written as version 1.1, the
layout agreed with KoflCraft (requirement PM-05). A surface without
lines is still written as 1.0, and 1.0 files open as before.

```text
/VTKHDF                     murmelcraft_surface = "1.1" (KoflCraft adds
                            koflcraft_version)
  Lines                     NumberOfCells [1] = l, NumberOfConnectivityIds [1],
                            Offsets [l + 1], Connectivity (i64): one polyline
                            per line through the surface's points; a closed
                            line repeats its first point at the end
  CellData (l + m entries, the lines first, then the facets)
    patch                   i32: -1 on a line
    edge_class              i8: 0 unmarked, 1 keep, 2 relax; -1 on a facet
    edge_origin             i8: 0 automatic, 1 set by a person; -1 on a facet
    edge_reason             i16: the rule's reason code; -1 on a facet
  FieldData/feature_settings [1]  JSON: {"detect": {strong_deg, weak_deg,
                            corner_deg, continue_deg}, "propose": {keep_deg,
                            min_cells, narrow_cells}, "cell_size", "min_size"}
  FieldData/small_features [1]    JSON list: {number, kind, size, cell,
                            location, area, lines, action ("relax", "resolve"
                            with cell_size, "stop"), by_hand}
```

Reason codes: 0 not proposed yet, 1 open border, 2 border between two
patches (1 and 2 are always kept), 3 sharp, long and connected, 4 kept
by hand, 9 short stub ending in the open, 10 shallow, 11 shorter than
the cells, 12 facet of a curved face, 13 beside a narrow face, 14 ends
in the open, 20 relaxed by hand. The JSON is KoflCraft's own
serialisation of `mesh_features` types; MurmelCraft writes the same
bytes. `patch_colors` stays as in 1.0. The crate computes the lines;
the reading and writing is each tool's own (MurmelCraft:
`murmel_mesh::surface_file::write_full`, the reader in
`vtkhdf/surface.rs`). The contract test
`koflcraft_contract_on_the_tjunction` checks both directions on
KoflCraft-written files of the public T-junction.

`murmel_mesh::surface_file::write(path, mesh, source_sha256)` writes a
surface without cells (`write_with_colors` with the patches' colours,
which `patch.save` passes: the colour each patch shows in colour mode
patch). Reading a file with colours puts them in the metadata as
`patch_colors`, and each patch starts from its colour when the file
opens or `patch.load` takes its patches; it writes `<path>.part` first and moves it into
place when whole, so a failed write (`MESH028`) leaves an older file as
it was. Reading it back (`mesh.open`) gives the model the STL reader
gives: the same points, facets in the same order, the same patches,
roles and source names, `stl_sha256` in the metadata, and the checks of
section 2 again. The origin is MurmelCraft's (`murmelcraft_surface`),
so it opens through File, Open and is not tagged imported.

Other tools' PolyData files open too: all partitions, polygons and the
triangles of strips (vertices and lines are not shown), with the patches
of a cell data `patch` and the names of `patch_names` when they are
there, else one patch `surface`.

## 4. For tools and agents

```sh
murmel call mesh.open '{"path": "part.stl"}'          # format stl, imported
murmel call mesh.open '{"path": "part-patches.vtkhdf"}'  # format vtkhdf, origin murmelcraft
```

Saving the surface with its edited patches is `patch.save` of the patch
editor, which calls the writer above.

## 5. Fixtures

`test-fixtures/stl/` (made by `make_stl.py` from coordinates, plus
KoflCraft's `unit-box.stl`), `test-fixtures/surface/vtk-sphere.vtkhdf`
(written by VTK's own writer, `make_vtk_surface.py`) and the public
T-junction in 1.0 and as KoflCraft writes it in 1.1
(`tjunction*.vtkhdf`); see `test-fixtures/README.md`.
