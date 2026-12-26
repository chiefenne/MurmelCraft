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
//!                            stl_sha256, stl_name, stl_format (the source),
//!                            of a CAD model step_sha256, step_name, step_unit
//!                            and step_resolution; length_unit, the unit of
//!                            the points (mm, cm, m or in)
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
//!   FieldData/heal_log [1]   the repairs done to the surface (JSON,
//!                            KoflCraft's `HealLog`), once one was done
//! ```
//!
//! Format 1.1 (the contract with KoflCraft, its `docs/feature-lines.md`)
//! adds the feature lines ([`FeatureLines`]); a model without them is
//! still written as 1.0, and a 1.0 file still opens:
//!
//! ```text
//! /VTKHDF                    murmelcraft_surface = "1.1"
//!   Lines                    NumberOfCells [1], NumberOfConnectivityIds [1],
//!                            Offsets [l + 1], Connectivity (i64): one
//!                            polyline per feature line through the point
//!                            numbers; a closed line repeats its first point
//!   CellData                 l + m entries each: the l lines first, then the
//!                            m facets (VTK's cell order of a PolyData)
//!     patch        i32       -1 on a line
//!     edge_class   i8        0 unmarked, 1 keep, 2 relax; -1 on a facet
//!     edge_origin  i8        0 automatic, 1 by hand; -1 on a facet
//!     edge_reason  i16       the reason code; -1 on a facet
//!   FieldData/feature_settings [1], small_features [1]
//!                            one JSON string each (variable-length)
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
use crate::units::{UNIT_KEY, Units, unit_of};
use crate::{Mesh, MeshError, PatchRole};

/// The format version this module writes for a surface without feature
/// lines (attribute `murmelcraft_surface`).
pub const VERSION: &str = "1.0";

/// The format version of a surface with feature lines.
pub const VERSION_LINES: &str = "1.1";

/// The feature lines of a surface file 1.1, as stored: what KoflCraft's
/// `mesh_io::surface_file::FeatureLines` holds, field for field, so both
/// programs read and write the same arrays.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FeatureLines {
    /// The points along each line; a closed line repeats its first.
    pub lines: Vec<Vec<u32>>,
    /// 0 unmarked, 1 keep, 2 relax.
    pub class: Vec<i8>,
    /// 0 automatic, 1 by hand.
    pub origin: Vec<i8>,
    /// The reason code of the class.
    pub reason: Vec<i16>,
    /// The settings of detection and proposal (JSON), `""` for none.
    pub settings: String,
    /// The small features with their actions (JSON), `""` for none.
    pub small_features: String,
}

impl FeatureLines {
    /// Whether the per-line arrays agree and every point is below `points`.
    pub fn check(&self, points: usize) -> Result<(), String> {
        let l = self.lines.len();
        if self.class.len() != l || self.origin.len() != l || self.reason.len() != l {
            return Err(format!(
                "{l} feature lines, but {} classes, {} origins and {} reasons",
                self.class.len(),
                self.origin.len(),
                self.reason.len()
            ));
        }
        for (k, line) in self.lines.iter().enumerate() {
            if line.len() < 2 {
                return Err(format!("feature line {k} has fewer than two points"));
            }
            if let Some(p) = line.iter().find(|&&p| p as usize >= points) {
                return Err(format!(
                    "feature line {k} names point {p}; the surface has {points}"
                ));
            }
        }
        if let Some(k) = self.class.iter().position(|c| !(0..=2).contains(c)) {
            return Err(format!(
                "feature line {k} has the class {}; known are 0 (unmarked), 1 (keep) and 2 (relax)",
                self.class[k]
            ));
        }
        if let Some(k) = self.origin.iter().position(|c| !(0..=1).contains(c)) {
            return Err(format!(
                "feature line {k} has the origin {}; known are 0 (automatic) and 1 (by hand)",
                self.origin[k]
            ));
        }
        Ok(())
    }

    /// Bytes held (for undo budgets).
    pub fn bytes(&self) -> usize {
        self.lines.iter().map(|l| 4 * l.len() + 24).sum::<usize>()
            + 4 * self.lines.len()
            + self.settings.len()
            + self.small_features.len()
    }
}

/// The metadata key that holds the patches' colours of a mesh read from
/// a surface file, and that [`write`] takes them from: `#RRGGBB` per
/// patch in patch order, separated by commas (empty for none).
pub const COLORS_KEY: &str = "patch_colors";

/// The metadata keys of the source that go into the file and come back.
const SOURCE_KEYS: [&str; 8] = [
    "stl_sha256",
    "stl_name",
    "stl_format",
    "step_sha256",
    "step_name",
    "step_unit",
    "step_resolution",
    crate::flow_space::PART_KEY,
];

/// The metadata key of the list of the repairs done to the surface (JSON,
/// `FieldData/heal_log`).
pub const HEAL_LOG_KEY: &str = "heal_log";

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
    write_full(
        path,
        mesh,
        source_sha256,
        colors,
        mesh.features.as_ref(),
        unit_of(mesh),
    )
}

/// [`write_with_colors`] with the feature lines `features` in place of
/// `mesh.features` (format 1.1 with them, 1.0 without) and `unit` as the
/// unit of the points.
pub fn write_full(
    path: &Path,
    mesh: &Mesh,
    source_sha256: Option<&str>,
    colors: Option<&str>,
    features: Option<&FeatureLines>,
    unit: Units,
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
    if let Some(f) = features {
        f.check(mesh.points.len()).map_err(|e| failed(path, e))?;
    }
    let mut part = path.as_os_str().to_owned();
    part.push(".part");
    let part = std::path::PathBuf::from(part);
    let colors = colors.or_else(|| mesh.metadata.get(COLORS_KEY).map(String::as_str));
    let wrote = write_to(&part, mesh, source_sha256, colors, features, unit);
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
    features: Option<&FeatureLines>,
    unit: Units,
) -> std::io::Result<()> {
    let mut w = H5Writer::create(path)?;
    let (n, m) = (mesh.points.len(), mesh.boundary.len());
    let l = features.map_or(0, |f| f.lines.len());
    let np = w.dataset(&[1], &[n as i64])?;
    let xyz: Vec<f64> = mesh.points.iter().flatten().copied().collect();
    let points = w.dataset(&[n as u64, 3], &xyz)?;
    drop(xyz);
    let mut top = vec![
        Link::Hard("NumberOfPoints".into(), np),
        Link::Hard("Points".into(), points),
    ];
    for sub in ["Vertices", "Lines", "Strips"] {
        if sub == "Lines"
            && let Some(f) = features
        {
            let mut offsets: Vec<i64> = Vec::with_capacity(l + 1);
            offsets.push(0);
            let mut conn: Vec<i64> = Vec::new();
            for line in &f.lines {
                conn.extend(line.iter().map(|&p| i64::from(p)));
                offsets.push(conn.len() as i64);
            }
            let g = [
                Link::Hard("NumberOfCells".into(), w.dataset(&[1], &[l as i64])?),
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
            top.push(Link::Hard(sub.into(), w.group(&g, &[])?));
            continue;
        }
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
    // the cells of the lines come first (VTK's order of a PolyData)
    let cells = (l + m) as u64;
    let mut patch: Vec<i32> = vec![-1; l];
    patch.extend(mesh.boundary_patch.iter().map(|&p| p as i32));
    let mut cd = vec![Link::Hard("patch".into(), w.dataset(&[cells], &patch)?)];
    drop(patch);
    if let Some(f) = features {
        let pad = |v: &[i8]| -> Vec<i8> {
            let mut out = v.to_vec();
            out.resize(l + m, -1);
            out
        };
        let mut reason = f.reason.clone();
        reason.resize(l + m, -1);
        cd.push(Link::Hard(
            "edge_class".into(),
            w.dataset(&[cells], &pad(&f.class))?,
        ));
        cd.push(Link::Hard(
            "edge_origin".into(),
            w.dataset(&[cells], &pad(&f.origin))?,
        ));
        cd.push(Link::Hard(
            "edge_reason".into(),
            w.dataset(&[cells], &reason)?,
        ));
    }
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
    if let Some(log) = mesh.metadata.get(HEAL_LOG_KEY).filter(|l| !l.is_empty()) {
        fd.push(Link::Hard(
            HEAL_LOG_KEY.into(),
            w.var_strings(std::slice::from_ref(log))?,
        ));
    }
    if let Some(f) = features {
        for (name, text) in [
            ("feature_settings", &f.settings),
            ("small_features", &f.small_features),
        ] {
            fd.push(Link::Hard(
                name.into(),
                w.var_strings(std::slice::from_ref(text))?,
            ));
        }
    }
    top.push(Link::Hard("FieldData".into(), w.group(&fd, &[])?));
    let mut attrs: Vec<(&str, AttrValue)> = vec![
        ("Type", AttrValue::Text("PolyData".into())),
        ("Version", AttrValue::Ints(vec![2, 4])),
        (
            "murmelcraft_surface",
            AttrValue::Text(
                if features.is_some() {
                    VERSION_LINES
                } else {
                    VERSION
                }
                .into(),
            ),
        ),
        (
            "murmelcraft_version",
            AttrValue::Text(env!("CARGO_PKG_VERSION").into()),
        ),
    ];
    attrs.push((UNIT_KEY, AttrValue::Text(unit.name().into())));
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
        let log = r#"{"entries":[]}"#;
        m.metadata.insert(HEAL_LOG_KEY.into(), log.into());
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
        assert_eq!(r.metadata[HEAL_LOG_KEY], log);
        assert!(r.warnings.is_empty());
        assert_eq!(r.files, [path]);
        assert_eq!(r.file_blake3.len(), 1);
    }

    /// Invariant (PM-23): the file says the unit of its points. An STL
    /// that says nothing is written as millimetres, a surface cut from a
    /// STEP file as metres, also once it was healed and no longer names
    /// the STEP file; the unit given to [`write_full`] wins and comes
    /// back; a unit nobody knows is refused by its name. A file of before
    /// that says none is taken as the STL it came from. Breaks if KoflCraft
    /// would take a STEP part for millimetres, or a part in metres for one.
    #[test]
    fn the_file_says_its_unit() {
        let m = read_stl_bytes(box_ascii(["a"; 6]).as_bytes()).unwrap();
        assert_eq!(unit_of(&m), Units::Millimetres);
        let back = |m: &Mesh, unit: Units| {
            let path = scratch(unit.name());
            write_full(&path, m, None, None, None, unit).unwrap();
            let r = crate::read_results(&path).map(|r| r.0);
            std::fs::remove_file(&path).ok();
            r.unwrap()
        };
        let r = back(&m, unit_of(&m));
        assert_eq!(r.metadata[UNIT_KEY], "mm");
        assert_eq!(unit_of(&back(&m, Units::Inches)), Units::Inches);
        assert_eq!(r.points, m.points);

        let mut old = r.clone();
        old.metadata.remove(UNIT_KEY);
        assert_eq!(unit_of(&old), Units::Millimetres);
        let mut cad = old.clone();
        cad.metadata.insert("step_sha256".into(), "0".repeat(64));
        assert_eq!(unit_of(&cad), Units::Metres);
        let healed = crate::stl::healed(
            &cad,
            cad.points.clone(),
            &[[0, 1, 2]],
            cad.patches.clone(),
            vec![0],
            "{}".into(),
        );
        assert!(!healed.metadata.contains_key("step_sha256"));
        assert_eq!(unit_of(&healed), Units::Metres);

        let path = scratch("unknown");
        write_full(&path, &m, None, None, None, Units::Inches).unwrap();
        let mut bytes = std::fs::read(&path).unwrap();
        let at = bytes
            .windows(UNIT_KEY.len())
            .position(|w| w == UNIT_KEY.as_bytes())
            .unwrap();
        let value = at + bytes[at..].windows(2).position(|w| w == b"in").unwrap();
        bytes[value..value + 2].copy_from_slice(b"ft");
        std::fs::write(&path, bytes).unwrap();
        let e = crate::read_results(&path).unwrap_err();
        std::fs::remove_file(&path).ok();
        assert!(e.message.contains("\"ft\""), "{}", e.message);
    }

    /// Invariant: a surface with feature lines is written as format 1.1
    /// and reads back with the same lines, classes, origins, reasons,
    /// settings and small features, the same facets and patches, and
    /// `patch` -1 on the lines (the cell order lines first, then facets,
    /// as KoflCraft writes it); one without lines is still 1.0. Breaks if
    /// the writer puts the facets before the lines, drops a line array
    /// or a field-data string, or the reader takes a line row for a
    /// facet's patch. Only this test round-trips the lines; the contract
    /// test in murmel-engine checks the same arrays against KoflCraft.
    #[test]
    fn round_trip_keeps_feature_lines() {
        let names = ["walls", "walls", "in", "out", "walls", "walls"];
        let mut m = read_stl_bytes(box_ascii(names).as_bytes()).unwrap();
        let f = FeatureLines {
            lines: vec![vec![0, 1, 3, 2, 0], vec![4, 5], vec![5, 7, 6]],
            class: vec![1, 2, 0],
            origin: vec![0, 1, 0],
            reason: vec![2, 20, 0],
            settings: r#"{"detect":{"strong_deg":40.0}}"#.into(),
            small_features: r#"[{"number":0,"kind":"thin_gap","action":"stop"}]"#.into(),
        };
        m.features = Some(f.clone());
        let path = scratch("lines");
        write(&path, &m, None).unwrap();
        let (r, _) = crate::read_results(&path).unwrap();
        assert_eq!(r.metadata["murmelcraft_surface"], VERSION_LINES);
        assert_eq!(r.features.as_ref(), Some(&f));
        assert_eq!(r.boundary, m.boundary);
        assert_eq!(r.boundary_patch, m.boundary_patch);
        assert_eq!(r.patches, m.patches);
        assert!(r.warnings.is_empty(), "{:?}", r.warnings);
        // the raw arrays: lines first
        let h = crate::hdf5::H5::open(&path).unwrap();
        let patch = h
            .read_i64(
                &h.dataset(&h.path("/VTKHDF/CellData/patch").unwrap())
                    .unwrap(),
            )
            .unwrap();
        assert_eq!(patch.len(), 3 + m.boundary.len());
        assert_eq!(&patch[..3], &[-1, -1, -1]);
        let class = h
            .read_i64(
                &h.dataset(&h.path("/VTKHDF/CellData/edge_class").unwrap())
                    .unwrap(),
            )
            .unwrap();
        assert_eq!(&class[..4], &[1, 2, 0, -1]);
        drop(h);
        // without lines: 1.0, no line arrays
        m.features = None;
        write(&path, &m, None).unwrap();
        let (r, _) = crate::read_results(&path).unwrap();
        std::fs::remove_file(&path).ok();
        assert_eq!(r.metadata["murmelcraft_surface"], VERSION);
        assert!(r.features.is_none());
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
