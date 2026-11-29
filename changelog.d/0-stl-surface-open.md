- **STL surfaces open** (File, Import, "STL surface…", or `mesh.open`
  with an `.stl`): ASCII and binary, corners at the same point welded,
  every named solid a patch (names made FoehnCraft boundary names, the
  solid's name kept as its source name, roles guessed from the names as
  KoflCraft does), the facets in the file's order. A surface that is not
  closed, not manifold, wound both ways, of no positive volume, in
  several pieces or with degenerate facets opens anyway, with the
  warnings MESH022 to MESH027 in `mesh.open` and the status bar
  (MESH021 for a broken file). `mesh.open` is version 7: format and
  origin `stl`, imported.
- **The surface file**: MurmelCraft's own `.vtkhdf` PolyData holding the
  points, the facets, the patch of each facet and the patch names,
  roles, source names and the source STL's SHA-256
  ([docs/surface-file.md](docs/surface-file.md)); it opens through File,
  Open as the same surface, and ParaView reads it too. Saving it from
  the window and from `patch.save` comes with the patch editor.
- The HDF5 reader now reads datasets of variable-length strings (VTK
  writes field-data strings that way); the HDF5 writer can write them.
