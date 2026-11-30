//! MurmelCraft's surface file: a surface and its boundary patches in one
//! VTKHDF file (`.vtkhdf`), the working file of the patch editor (the
//! maintainer's decision of 2026-11-29). The layout is VTK's PolyData
//! ("VTKHDF File Format", PolyData, version 2.4), so ParaView and VTK
//! open it too and colour it by `patch`; [`docs/surface-file.md`] has
//! the full description.
//!
//! ```text
//! /VTKHDF                    Type = "PolyData", Version = [2, 4],
//!                            murmelcraft_surface = "1.0",
//!                            stl_sha256, stl_name, stl_format (the source)
//!   NumberOfPoints [1]       Points [n, 3] (f64)
//!   Vertices, Lines, Strips  empty
//!   Polygons                 NumberOfCells [1], NumberOfConnectivityIds [1],
//!                            Offsets [m + 1], Connectivity (i64)
//!   CellData/patch [m]       the patch of each facet (i32), facets in the
//!                            STL's order
//!   FieldData/patch_names, patch_roles, patch_source_names [k]
//!                            (variable-length strings, as VTK writes them)
//!   FieldData/patch_colors [k]  each patch's colour, #RRGGBB (since
//!                            MurmelCraft 0.8; files without it open too)
//! ```
//!
//! Reading it back ([`crate::read`], `mesh.open`) gives the model
//! [`crate::stl`] reads: the same points, the facets in the same order,
//! the same patches, roles and source names, and `stl_sha256` in the
//! metadata, so a KoflCraft patch map can be written from either.
//!
//! [`docs/surface-file.md`]: https://github.com/chiefenne/MurmelCraft/blob/main/docs/surface-file.md

use std::path::Path;

use crate::h5write::{AttrValue, H5Writer, Link};
use crate::{Mesh, MeshError, PatchRole};

/// The format version this module writes (attribute `murmelcraft_surface`).
pub const VERSION: &str = "1.0";

/// The metadata key that holds the patches' colours of a mesh read from
/// a surface file, and that [`write`] takes them from: `#RRGGBB` per
/// patch in patch order, separated by commas (empty for none).
pub const COLORS_KEY: &str = "patch_colors";

/// The metadata keys of the source that go into the file and come back.
const SOURCE_KEYS: [&str; 3] = ["stl_sha256", "stl_name", "stl_format"];

fn failed(path: &Path, e: impl std::fmt::Display) -> MeshError {
    MeshError::new(
        "MESH028",
        format!("{} cannot be written: {e}", path.display()),
    )
}

/// Write `mesh`, a surface without cells, with its patches to `path`.
/// `source_sha256` names the STL it came from (KoflCraft's patch map
/// checks it); `None` takes `mesh.metadata["stl_sha256"]`, and without
/// either the file has no digest. The file is written beside `path`
/// first and moved into place when it is whole, so a failed write leaves
/// an older file as it was.
pub fn write(path: &Path, mesh: &Mesh, source_sha256: Option<&str>) -> Result<(), MeshError> {
    write_with_colors(path, mesh, source_sha256, None)
}

/// [`write`] with the patches' colours `colors` (`#RRGGBB` per patch in
/// patch order, separated by commas, as [`COLORS_KEY`] holds them); `None`
/// takes `mesh.metadata[COLORS_KEY]`, and without either the file has no
/// colours.
pub fn write_with_colors(
    path: &Path,
    mesh: &Mesh,
    source_sha256: Option<&str>,
    colors: Option<&str>,
) -> Result<(), MeshError> {
    if mesh.cell_count() > 0 {
        return Err(failed(
            path,
            "the model has volume cells; a surface file holds a surface only",
        ));
    }
    if mesh.boundary.is_empty() {
        return Err(failed(path, "the surface has no facets"));
    }
    if let Some(&p) = mesh
        .boundary_patch
        .iter()
        .find(|&&p| p as usize >= mesh.patches.len())
    {
        return Err(failed(
            path,
            format!(
                "a facet is in patch {p}, but there are {} patches",
                mesh.patches.len()
            ),
        ));
    }
    let mut part = path.as_os_str().to_owned();
    part.push(".part");
    let part = std::path::PathBuf::from(part);
    let colors = colors.or_else(|| mesh.metadata.get(COLORS_KEY).map(String::as_str));
    let wrote = write_to(&part, mesh, source_sha256, colors);
    if let Err(e) = wrote.and_then(|_| std::fs::rename(&part, path)) {
        let _ = std::fs::remove_file(&part);
        return Err(failed(path, e));
    }
    Ok(())
}

fn write_to(
    path: &Path,
    mesh: &Mesh,
    source_sha256: Option<&str>,
    colors: Option<&str>,
) -> std::io::Result<()> {
    let mut w = H5Writer::create(path)?;
    let (n, m) = (mesh.points.len(), mesh.boundary.len());
    let np = w.dataset(&[1], &[n as i64])?;
    let xyz: Vec<f64> = mesh.points.iter().flatten().copied().collect();
    let points = w.dataset(&[n as u64, 3], &xyz)?;
    drop(xyz);
    let mut top = vec![
        Link::Hard("NumberOfPoints".into(), np),
        Link::Hard("Points".into(), points),
    ];
    for sub in ["Vertices", "Lines", "Strips"] {
        let g = [
            Link::Hard("NumberOfCells".into(), w.dataset(&[1], &[0i64])?),
            Link::Hard("NumberOfConnectivityIds".into(), w.dataset(&[1], &[0i64])?),
            Link::Hard("Offsets".into(), w.dataset(&[1], &[0i64])?),
            Link::Hard("Connectivity".into(), w.dataset::<i64>(&[0], &[])?),
        ];
        top.push(Link::Hard(sub.into(), w.group(&g, &[])?));
    }
    let offsets: Vec<i64> = mesh.boundary.start.iter().map(|&s| i64::from(s)).collect();
    let conn: Vec<i64> = mesh.boundary.nodes.iter().map(|&p| i64::from(p)).collect();
    let g = [
        Link::Hard("NumberOfCells".into(), w.dataset(&[1], &[m as i64])?),
        Link::Hard(
            "NumberOfConnectivityIds".into(),
            w.dataset(&[1], &[conn.len() as i64])?,
        ),
        Link::Hard(
            "Offsets".into(),
            w.dataset(&[offsets.len() as u64], &offsets)?,
        ),
        Link::Hard(
            "Connectivity".into(),
            w.dataset(&[conn.len() as u64], &conn)?,
        ),
    ];
    top.push(Link::Hard("Polygons".into(), w.group(&g, &[])?));
    let patch: Vec<i32> = mesh.boundary_patch.iter().map(|&p| p as i32).collect();
    let cd = [Link::Hard("patch".into(), w.dataset(&[m as u64], &patch)?)];
    top.push(Link::Hard("CellData".into(), w.group(&cd, &[])?));
    top.push(Link::Hard("PointData".into(), w.group(&[], &[])?));
    let names: Vec<String> = mesh.patches.iter().map(|p| p.name.clone()).collect();
    let roles: Vec<String> = mesh
        .patches
        .iter()
        .map(|p| match p.role {
            PatchRole::Unspecified => String::new(),
            r => r.name().to_string(),
        })
        .collect();
    let sources: Vec<String> = mesh
        .patches
        .iter()
        .map(|p| p.source_name.clone().unwrap_or_default())
        .collect();
    let mut fd = vec![
        Link::Hard("patch_names".into(), w.var_strings(&names)?),
        Link::Hard("patch_roles".into(), w.var_strings(&roles)?),
        Link::Hard("patch_source_names".into(), w.var_strings(&sources)?),
    ];
    if let Some(list) = colors {
        let mut colors: Vec<String> = list.split(',').map(|c| c.trim().to_string()).collect();
        colors.resize(mesh.patches.len(), String::new());
        fd.push(Link::Hard("patch_colors".into(), w.var_strings(&colors)?));
    }
    top.push(Link::Hard("FieldData".into(), w.group(&fd, &[])?));
    let mut attrs: Vec<(&str, AttrValue)> = vec![
        ("Type", AttrValue::Text("PolyData".into())),
        ("Version", AttrValue::Ints(vec![2, 4])),
        ("murmelcraft_surface", AttrValue::Text(VERSION.into())),
        (
            "murmelcraft_version",
            AttrValue::Text(env!("CARGO_PKG_VERSION").into()),
        ),
    ];
    for key in SOURCE_KEYS {
        let value = match (key, source_sha256) {
            ("stl_sha256", Some(d)) => Some(d.to_string()),
            _ => mesh.metadata.get(key).cloned(),
        };
        if let Some(v) = value.filter(|v| !v.is_empty()) {
            attrs.push((key, AttrValue::Text(v)));
        }
    }
    let vtk = w.group(&top, &attrs)?;
    let root = w.group(&[Link::Hard("VTKHDF".into(), vtk)], &[])?;
    w.finish(root)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stl::read_stl_bytes;
    use crate::stl::tests::box_ascii;

    fn scratch(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!(
            "murmel-surface-{}-{name}.vtkhdf",
            std::process::id()
        ))
    }

    /// Invariant: a surface written and read back has the same points,
    /// the facets in the same order, the same patch per facet, the same
    /// patch names, roles and source names, the STL's digest, and the
    /// mark that says MurmelCraft wrote it. Breaks if the writer or the
    /// reader drops a facet, renumbers patches, loses a role or a source
    /// name or a patch colour, or the reader takes a PolyData root for a volume file (it
    /// refused that type before). Only this test round-trips the file.
    #[test]
    fn round_trip_keeps_everything() {
        let names = ["walls", "walls", "Main Inlet", "outlet", "Einlaß Süd", "x"];
        let mut m = read_stl_bytes(box_ascii(names).as_bytes()).unwrap();
        m.metadata.insert("stl_name".into(), "box.stl".into());
        // a patch edit: facet 0 moved to the last patch
        m.boundary_patch[0] = 4;
        let colors = vec!["#112233"; m.patches.len()].join(",");
        m.metadata.insert(COLORS_KEY.into(), colors.clone());
        let path = scratch("round");
        write(&path, &m, None).unwrap();
        let (r, _) = crate::read_results(&path).unwrap();
        std::fs::remove_file(&path).ok();
        assert_eq!(r.points, m.points);
        assert_eq!(r.boundary, m.boundary);
        assert_eq!(r.boundary_patch, m.boundary_patch);
        assert_eq!(r.patches, m.patches);
        assert_eq!(r.cell_count(), 0);
        for k in SOURCE_KEYS {
            assert_eq!(r.metadata.get(k), m.metadata.get(k), "{k}");
        }
        assert_eq!(r.metadata["murmelcraft_surface"], VERSION);
        assert_eq!(r.metadata[COLORS_KEY], colors);
        assert!(r.warnings.is_empty());
        assert_eq!(r.files, [path]);
        assert_eq!(r.file_blake3.len(), 1);
    }

    /// Invariant: a PolyData written by VTK's own writer (variable-length
    /// field-data strings, chunked datasets, VTKHDF 2.8) opens with its
    /// patches from `patch` and `patch_names`, the roles from
    /// `patch_roles`, and is not ours. Breaks if variable-length string
    /// datasets stop being read (they were not before this reader), or
    /// the cell data rows are taken from the wrong topology.
    #[test]
    fn reads_vtk_written_poly_data() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-fixtures/surface/vtk-sphere.vtkhdf");
        let (m, _) = crate::read_results(&path).unwrap();
        assert_eq!((m.points.len(), m.boundary.len()), (34, 64));
        let p: Vec<_> = m
            .patches
            .iter()
            .map(|p| (p.name.as_str(), p.role))
            .collect();
        assert_eq!(
            p,
            [("top", PatchRole::Wall), ("bottom", PatchRole::Unspecified)]
        );
        assert_eq!(m.boundary_patch.iter().filter(|&&p| p == 0).count(), 32);
        assert!(!m.metadata.contains_key("murmelcraft_surface"));
        assert!(m.warnings.is_empty(), "{:?}", m.warnings);
    }

    /// Invariant: a given digest wins over the metadata, a volume mesh
    /// is refused with MESH028 and a failed write leaves no `.part` file.
    #[test]
    fn digest_and_refusals() {
        let m = read_stl_bytes(box_ascii(["a"; 6]).as_bytes()).unwrap();
        let path = scratch("digest");
        write(&path, &m, Some(&"0".repeat(64))).unwrap();
        let (r, _) = crate::read_results(&path).unwrap();
        std::fs::remove_file(&path).ok();
        assert_eq!(r.metadata["stl_sha256"], "0".repeat(64));
        let volume = crate::synth::honeycomb(2);
        assert_eq!(write(&path, &volume, None).unwrap_err().code, "MESH028");
        let bad = Path::new("/no/such/folder/s.vtkhdf");
        assert_eq!(write(bad, &m, None).unwrap_err().code, "MESH028");
        assert!(!Path::new("/no/such/folder/s.vtkhdf.part").exists());
    }
}
