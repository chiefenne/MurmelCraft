### Added

- **Datum surfaces.** The field shown on a box, a sphere or a cylinder, the way a slice draws it on a plane, or on a geometry added beside the case (the plan's card 7, the "datum cut"): Alt + D, Results, Datum surface, or the tree's Add datum surface. A shape is cut through the cells' tetrahedra where its signed distance is zero, then split finely and put on the shape so it stays round in coarse cells; on a geometry each point takes the field of the case's cell holding it. Each has its eye, opacity and colour; flat clip planes cut it; up to 8.
- **Tools** `datum.set` (`shape`, `centre`, `size`, `radius`, `length`, `axis`, `geometry`, `enabled`), `datum.clear` and `datum.list`; codes DATUM001 to DATUM004. Session format 1.27 keeps them. Help page "Datum surfaces". New field colour `datum`.

### Fixed

- Opening another mesh now also clears the cutouts.
