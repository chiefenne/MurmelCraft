//! Read a VTKHDF file whose `/VTKHDF` is one `PolyData` (VTK's "VTKHDF
//! File Format", PolyData, versions 2.x): MurmelCraft's surface file
//! ([`crate::surface_file`]) and the PolyData files of other tools.
//!
//! The polygons (and the triangles of any strips) become the boundary of
//! a model without cells, in the file's cell order; vertices and lines
//! are not shown. The patch of each polygon is the cell data `patch`
//! when the file has it, the patch names, roles and source names the
//! field data `patch_names`, `patch_roles` and `patch_source_names`;
//! without them every polygon is in the patch `surface`. Several
//! partitions are read one after the other.
//!
//! The lines of a surface file 1.1 (one partition) are its feature lines
//! ([`crate::surface_file::FeatureLines`]) with `CellData/edge_class`,
//! `edge_origin` and `edge_reason` and the field data `feature_settings`
//! and `small_features`; the lines of any other PolyData are not read.

use super::{Object, bad, count, floats, ints, type_of};
use crate::hdf5::H5;
use crate::{Mesh, MeshError, Patch, PatchRole, Polygons, boundary};

/// Whether `/VTKHDF` of `h` is a PolyData.
pub(crate) fn is_poly_data(h: &H5) -> bool {
    h.path("/VTKHDF")
        .ok()
        .and_then(|v| type_of(h, &v).ok())
        .is_some_and(|t| t == "PolyData")
}

/// The integers of `obj/group/name`, if there are any.
fn sub_ints(h: &H5, obj: &Object, group: &str, name: &str) -> Result<Option<Vec<i64>>, MeshError> {
    let Some(g) = h.child(obj, group)? else {
        return Ok(None);
    };
    match h.child(&g, name)? {
        Some(o) => Ok(Some(h.read_i64(&h.dataset(&o)?)?)),
        None => Ok(None),
    }
}

/// The strings of `obj/FieldData/name`, if there are any.
fn field_strings(h: &H5, obj: &Object, name: &str) -> Result<Option<Vec<String>>, MeshError> {
    let Some(fd) = h.child(obj, "FieldData")? else {
        return Ok(None);
    };
    match h.child(&fd, name)? {
        Some(o) => Ok(h.read_strings(&h.dataset(&o)?).ok()),
        None => Ok(None),
    }
}

/// One cell topology of a PolyData (`Vertices`, `Lines`, `Polygons`,
/// `Strips`): the cells of each partition with their point ids.
struct Topology {
    /// Cells per partition.
    cells: Vec<usize>,
    offsets: Vec<i64>,
    conn: Vec<i64>,
    /// Connectivity ids per partition.
    ids: Vec<usize>,
}

fn topology(h: &H5, vtk: &Object, name: &str, parts: usize) -> Result<Topology, MeshError> {
    let Some(g) = h.child(vtk, name)? else {
        return Ok(Topology {
            cells: vec![0; parts],
            offsets: Vec::new(),
            conn: Vec::new(),
            ids: vec![0; parts],
        });
    };
    let cells = ints(h, &g, "NumberOfCells")?
        .into_iter()
        .map(|n| count(n, "NumberOfCells"))
        .collect::<Result<Vec<_>, _>>()?;
    let ids = ints(h, &g, "NumberOfConnectivityIds")?
        .into_iter()
        .map(|n| count(n, "NumberOfConnectivityIds"))
        .collect::<Result<Vec<_>, _>>()?;
    if cells.len() != parts || ids.len() != parts {
        return Err(bad(format!(
            "{name}: NumberOfCells and NumberOfConnectivityIds need one value per partition ({parts})"
        )));
    }
    let offsets = ints(h, &g, "Offsets")?;
    let conn = ints(h, &g, "Connectivity")?;
    let want_offsets: usize = cells.iter().map(|c| c + 1).sum();
    let want_conn: usize = ids.iter().sum();
    if offsets.len() != want_offsets || conn.len() != want_conn {
        return Err(MeshError::new(
            "MESH005",
            format!(
                "{name}: {} offsets and {} connectivity ids, the counts say {want_offsets} and {want_conn}",
                offsets.len(),
                conn.len()
            ),
        ));
    }
    Ok(Topology {
        cells,
        offsets,
        conn,
        ids,
    })
}

impl Topology {
    /// The point ids (in the partition) of each cell of partition `k`,
    /// checked: offsets rise from 0 to the partition's ids.
    fn cells_of(&self, k: usize) -> Result<Vec<&[i64]>, MeshError> {
        let o0: usize = self.cells[..k].iter().map(|c| c + 1).sum();
        let c0: usize = self.ids[..k].iter().sum();
        let off = &self.offsets[o0..o0 + self.cells[k] + 1];
        let conn = &self.conn[c0..c0 + self.ids[k]];
        if off[0] != 0 || off[off.len() - 1] as usize != conn.len() {
            return Err(bad(
                "Offsets must start at 0 and end at the connectivity ids",
            ));
        }
        off.windows(2)
            .map(|w| {
                let (a, b) = (w[0], w[1]);
                if a > b || b as usize > conn.len() {
                    Err(bad("Offsets must not fall"))
                } else {
                    Ok(&conn[a as usize..b as usize])
                }
            })
            .collect()
    }
}

/// Read the PolyData `/VTKHDF` of `h` as a surface model.
pub(crate) fn read(h: &H5) -> Result<Mesh, MeshError> {
    let vtk = h.path("/VTKHDF")?;
    let np = ints(h, &vtk, "NumberOfPoints")?
        .into_iter()
        .map(|n| count(n, "NumberOfPoints"))
        .collect::<Result<Vec<_>, _>>()?;
    let parts = np.len();
    let (xyz, _) = floats(h, &vtk, "Points")?;
    let total: usize = np.iter().sum();
    if xyz.len() != 3 * total {
        return Err(MeshError::new(
            "MESH005",
            "PolyData Points do not match NumberOfPoints",
        ));
    }
    let verts = topology(h, &vtk, "Vertices", parts)?;
    let lines = topology(h, &vtk, "Lines", parts)?;
    let polys = topology(h, &vtk, "Polygons", parts)?;
    let strips = topology(h, &vtk, "Strips", parts)?;
    // cell data rows run vertices, lines, polygons, strips, partition
    // after partition
    let patch_rows = sub_ints(h, &vtk, "CellData", "patch")?;
    let rows: usize = (0..parts)
        .map(|k| verts.cells[k] + lines.cells[k] + polys.cells[k] + strips.cells[k])
        .sum();
    if let Some(p) = &patch_rows
        && p.len() != rows
    {
        return Err(MeshError::new(
            "MESH005",
            format!("CellData/patch has {} values for {rows} cells", p.len()),
        ));
    }
    let mut points: Vec<[f64; 3]> = Vec::with_capacity(total);
    let mut faces = Polygons::new();
    let mut patch_of: Vec<u32> = Vec::new();
    let mut row = 0usize;
    let mut first_point = 0usize;
    let patch_at = |row: usize| -> Result<u32, MeshError> {
        match &patch_rows {
            None => Ok(0),
            Some(p) => u32::try_from(p[row])
                .map_err(|_| MeshError::new("MESH006", format!("patch {} is negative", p[row]))),
        }
    };
    for k in 0..parts {
        let n = np[k];
        for c in xyz[3 * first_point..3 * (first_point + n)]
            .as_chunks::<3>()
            .0
        {
            points.push(*c);
        }
        let id = |v: i64| -> Result<u32, MeshError> {
            if v < 0 || v as usize >= n {
                Err(MeshError::new(
                    "MESH006",
                    format!("point {v} is out of range 0..{n}"),
                ))
            } else {
                Ok((first_point + v as usize) as u32)
            }
        };
        row += verts.cells[k] + lines.cells[k];
        for cell in polys.cells_of(k)? {
            if cell.len() < 3 {
                return Err(bad("a polygon has fewer than 3 points"));
            }
            let ids = cell.iter().map(|&v| id(v)).collect::<Result<Vec<_>, _>>()?;
            faces.push(ids);
            patch_of.push(patch_at(row)?);
            row += 1;
        }
        // a strip of n points is n - 2 triangles, every other one turned
        for cell in strips.cells_of(k)? {
            let p = patch_at(row)?;
            for t in 0..cell.len().saturating_sub(2) {
                let (a, b, c) = (id(cell[t])?, id(cell[t + 1])?, id(cell[t + 2])?);
                faces.push(if t % 2 == 0 { [a, b, c] } else { [b, a, c] });
                patch_of.push(p);
            }
            row += 1;
        }
        first_point += n;
    }
    if faces.is_empty() {
        return Err(MeshError::new(
            "MESH010",
            "the PolyData has no polygons or strips",
        ));
    }
    // the patch table
    let names = field_strings(h, &vtk, "patch_names")?;
    let roles = field_strings(h, &vtk, "patch_roles")?.unwrap_or_default();
    let sources = field_strings(h, &vtk, "patch_source_names")?.unwrap_or_default();
    let colors = field_strings(h, &vtk, "patch_colors")?;
    let used = patch_of.iter().max().map_or(0, |&m| m as usize + 1);
    let n_patches = names.as_ref().map_or(used, |n| n.len().max(used));
    let patches: Vec<Patch> = (0..n_patches)
        .map(|i| {
            let name = match (&names, &patch_rows) {
                (Some(n), _) if i < n.len() => n[i].clone(),
                (_, None) => crate::stl::SURFACE.to_string(),
                _ => format!("patch_{i}"),
            };
            let role = match roles.get(i).filter(|r| !r.is_empty()) {
                Some(r) => PatchRole::parse(r),
                None => PatchRole::guess(&name),
            };
            Patch {
                source_name: sources.get(i).filter(|s| !s.is_empty()).cloned(),
                role,
                name,
            }
        })
        .collect();
    let mut mesh = Mesh {
        points,
        boundary: faces,
        boundary_patch: patch_of,
        patches,
        cell_faces: vec![0],
        ..Mesh::default()
    };
    for (k, v) in h.attrs(&vtk)? {
        if k == "Type" || k == "Version" {
            continue;
        }
        if let Some(t) = v.text() {
            mesh.metadata.insert(k, t);
        }
    }
    if let Some(u) = mesh.metadata.get(crate::units::UNIT_KEY)
        && crate::units::Units::of(u).is_none()
    {
        return Err(bad(format!(
            "the file says its lengths are in {u:?}; MurmelCraft knows mm, cm, m and in"
        )));
    }
    if let Some(c) = colors.filter(|c| c.iter().any(|c| !c.is_empty())) {
        mesh.metadata
            .insert(crate::surface_file::COLORS_KEY.into(), c.join(","));
    }
    if let Some(log) = field_strings(h, &vtk, crate::surface_file::HEAL_LOG_KEY)?
        .and_then(|v| v.into_iter().next())
        .filter(|l| !l.is_empty())
    {
        mesh.metadata
            .insert(crate::surface_file::HEAL_LOG_KEY.into(), log);
    }
    mesh.features = feature_lines(h, &vtk, &mesh, &lines, &verts, rows)?;
    mesh.metadata.insert("vtkhdf".into(), "2".into());
    boundary::link(&mut mesh, Polygons::new(), None);
    mesh.warnings = crate::stl::check_surface(&mesh);
    Ok(mesh)
}

/// The feature lines of a surface file 1.1 (`murmelcraft_surface` 1.x
/// with lines, edge marks or feature field data), `None` for any other
/// PolyData. `rows` is the length of every cell data array.
fn feature_lines(
    h: &H5,
    vtk: &Object,
    mesh: &Mesh,
    lines: &Topology,
    verts: &Topology,
    rows: usize,
) -> Result<Option<crate::surface_file::FeatureLines>, MeshError> {
    let ours = mesh
        .metadata
        .get("murmelcraft_surface")
        .is_some_and(|v| v.starts_with("1."));
    let settings = field_strings(h, vtk, "feature_settings")?;
    let small = field_strings(h, vtk, "small_features")?;
    let class = sub_ints(h, vtk, "CellData", "edge_class")?;
    let l = lines.cells.iter().sum::<usize>();
    if !ours || (l == 0 && settings.is_none() && small.is_none() && class.is_none()) {
        return Ok(None);
    }
    if lines.cells.len() != 1 {
        return Err(bad("a surface file with feature lines has one partition"));
    }
    let first = verts.cells[0];
    let n = mesh.points.len();
    let mut out = crate::surface_file::FeatureLines::default();
    for (k, cell) in lines.cells_of(0)?.into_iter().enumerate() {
        if cell.len() < 2 {
            return Err(bad(format!("feature line {k} has fewer than two points")));
        }
        let ids = cell
            .iter()
            .map(|&v| {
                if v < 0 || v as usize >= n {
                    Err(MeshError::new(
                        "MESH006",
                        format!("feature line {k} names point {v}; the surface has {n}"),
                    ))
                } else {
                    Ok(v as u32)
                }
            })
            .collect::<Result<Vec<_>, _>>()?;
        out.lines.push(ids);
    }
    let marks = |name: &str, values: Option<Vec<i64>>| -> Result<Vec<i64>, MeshError> {
        match values {
            None => Ok(vec![0; l]),
            Some(v) if v.len() == rows => Ok(v[first..first + l].to_vec()),
            Some(v) => Err(MeshError::new(
                "MESH005",
                format!("CellData/{name} has {} values for {rows} cells", v.len()),
            )),
        }
    };
    let class = marks("edge_class", class)?;
    let origin = marks("edge_origin", sub_ints(h, vtk, "CellData", "edge_origin")?)?;
    let reason = marks("edge_reason", sub_ints(h, vtk, "CellData", "edge_reason")?)?;
    out.class = class.into_iter().map(|c| c as i8).collect();
    out.origin = origin.into_iter().map(|c| c as i8).collect();
    out.reason = reason
        .into_iter()
        .map(|c| i16::try_from(c).unwrap_or(0))
        .collect();
    out.settings = settings
        .and_then(|v| v.into_iter().next())
        .unwrap_or_default();
    out.small_features = small.and_then(|v| v.into_iter().next()).unwrap_or_default();
    out.check(n).map_err(|e| MeshError::new("MESH006", e))?;
    Ok(Some(out))
}
