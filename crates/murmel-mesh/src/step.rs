//! Reader for CAD models in STEP files (`.step`, `.stp`; ISO 10303-21),
//! read and cut into triangles by `mesh-step`, the crate KoflCraft meshes
//! from (requirements FS-01 to FS-08, PM-19).
//!
//! A STEP file opens as a surface model, as an STL does ([`crate::stl`]):
//! a [`Mesh`] without cells whose boundary is the triangles of the CAD
//! faces. The CAD model stays with it ([`Mesh::step`], [`StepModel`]):
//!
//! - Every facet knows its **CAD face** ([`StepModel::facet_face`]).
//!   Names and roles belong to the faces, so the model can be cut again
//!   at another [`Resolution`] and keep them ([`at_resolution`], FS-07).
//! - The same file at the same resolution gives the same facets, number
//!   by number, in KoflCraft (FS-06): its patch map fits.
//! - Every body of the file is a patch, named after it, in the colour the
//!   file gives it. Bodies share no points, also where they touch.
//! - Coordinates are in **metres**, whatever unit the file has.
//!
//! What is missing or coarser than asked is said, never hidden: faces that
//! could not be read or cut (`MESH031`) and faces that stay farther from
//! the CAD surface than asked (`MESH032`) are warnings, beside those of
//! [`crate::stl::check_surface`]. A file that cannot be read at all is
//! refused with the reason (`MESH033`), a resolution that cannot be used
//! too (`MESH034`).
//!
//! The metadata records `step_name`, `step_sha256` (which KoflCraft's
//! patch map names the file by), `step_unit`, `step_system` and
//! `step_resolution`.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use mesh_step::resolution::model_size;
pub use mesh_step::step::StepBrep;
use mesh_step::step::{MAX_STEP_BYTES, read_step};
use mesh_step::tessellate::{TessOptions, tessellate};
use serde::Serialize;

pub use mesh_step::resolution::{MAX_ANGLE_DEG, MIN_ANGLE_DEG, MIN_CHORD, MIN_EDGE};
pub use mesh_step::resolution::{Preset, Resolution};

use crate::flow_space::{FlowFile, Taken};
use crate::{FileHash, Mesh, MeshError, NO_CELL, Patch, Polygons, boundary, stl, surface_file};

/// The CAD model of an open STEP file, and how it was cut into the facets
/// of its [`Mesh`].
#[derive(Clone, Debug)]
pub struct StepModel {
    /// Bodies, faces and edges with their exact surfaces and curves.
    pub brep: Arc<StepBrep>,
    /// The resolution asked for.
    pub resolution: Resolution,
    /// What it comes to for this model (metres, degrees).
    pub options: TessOptions,
    /// The size the presets are parts of (metres).
    pub size: f64,
    /// The CAD face of every facet.
    pub facet_face: Vec<u32>,
    /// The points every CAD edge was cut at, along it, as the triangles
    /// have them (empty for an edge of no face).
    pub edge_lines: Arc<Vec<Vec<[f64; 3]>>>,
    /// The patches the model opens with, one per body that shows.
    pub body_patches: Vec<Patch>,
    /// The largest distance of each CAD face's triangles from it (metres).
    pub deviation: Vec<f64>,
    /// The CAD faces that could not be cut into triangles, and why.
    pub refused: Vec<(usize, String)>,
    /// When the model is the flow space of a CAD part: the STEP file's own
    /// model and where the faces come from ([`crate::flow_space`]).
    pub taken: Option<Arc<Taken>>,
    /// The choices of the flow space file the model was opened from.
    pub flow_file: Option<Arc<FlowFile>>,
    /// The parts that file takes together, joined.
    pub flow_part: Option<Arc<crate::flow_space::PartBox>>,
}

/// What an open STEP file holds and how finely it is cut: the facts of the
/// panel and of `step.status`.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct StepFacts {
    pub bodies: usize,
    pub solids: usize,
    pub faces: usize,
    pub edges: usize,
    /// The faces by kind of surface (plane, cylinder, …).
    pub kinds: BTreeMap<String, usize>,
    /// The file's length unit; the model is in metres.
    pub unit: String,
    /// The CAD system that wrote the file.
    pub system: String,
    /// The materials the file names, each with its bodies.
    pub materials: BTreeMap<String, Vec<String>>,
    /// The bodies the file hides (they are shown).
    pub hidden: Vec<String>,
    /// The size the presets are parts of (metres).
    pub size: f64,
    pub resolution: Resolution,
    /// The resolution in words: `normal`, `fine with angle 3 deg`.
    pub words: String,
    /// What was asked: the largest distance from the CAD faces and the
    /// longest triangle edge (metres), the largest turn (degrees).
    pub chord: f64,
    pub angle_deg: f64,
    pub max_edge: Option<f64>,
    pub triangles: usize,
    /// The largest distance of a triangle from its CAD face (metres).
    pub largest_distance: f64,
    /// CAD faces that stay farther away than asked.
    pub coarser: Vec<usize>,
    /// CAD faces not cut into triangles, and why.
    pub refused: Vec<RefusedFace>,
    /// Parts of the file that could not be read, and why.
    pub skipped: Vec<String>,
    /// What else the file holds that is not used.
    pub notes: Vec<String>,
}

/// A CAD face without triangles.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct RefusedFace {
    pub face: usize,
    pub body: String,
    pub reason: String,
}

/// Whether `path` names a STEP file, by its extension.
pub fn is_step(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("step") || e.eq_ignore_ascii_case("stp"))
}

/// Read the STEP file at `path` as a surface model, its faces cut at
/// `resolution`. Without `hash` no BLAKE3 hash of the file is taken; the
/// SHA-256 a patch map needs always is.
pub fn read_step_at(path: &Path, hash: bool, resolution: Resolution) -> Result<Mesh, MeshError> {
    let unreadable = |e: &dyn std::fmt::Display| {
        MeshError::new("MESH001", format!("{} cannot be read: {e}", path.display()))
    };
    let size = std::fs::metadata(path).map_err(|e| unreadable(&e))?.len();
    if size > MAX_STEP_BYTES as u64 {
        return Err(MeshError::new(
            "MESH033",
            format!("the STEP file has {size} bytes, more than the {MAX_STEP_BYTES} read"),
        ));
    }
    let bytes = std::fs::read(path).map_err(|e| unreadable(&e))?;
    let mut mesh = read_step_bytes(&bytes, resolution)?;
    if let Some(name) = path.file_name() {
        mesh.metadata
            .insert("step_name".into(), name.to_string_lossy().into_owned());
    }
    mesh.files = vec![path.to_path_buf()];
    if hash {
        mesh.file_blake3 = vec![FileHash::Blake3.of_bytes(&bytes)];
    }
    Ok(mesh)
}

/// Read a STEP file's bytes as a surface model.
pub fn read_step_bytes(bytes: &[u8], resolution: Resolution) -> Result<Mesh, MeshError> {
    let brep = read_step(bytes).map_err(|e| MeshError::new("MESH033", e))?;
    let metadata = BTreeMap::from([
        ("step_sha256".to_string(), FileHash::Sha256.of_bytes(bytes)),
        ("step_unit".to_string(), brep.unit.clone()),
        ("step_system".to_string(), brep.system.clone()),
    ]);
    cut(Arc::new(brep), resolution, metadata)
}

/// The same STEP file as `mesh` with its faces cut at `resolution`: the
/// facets, points and warnings are new, every body is one patch again.
pub fn at_resolution(mesh: &Mesh, resolution: Resolution) -> Result<Mesh, MeshError> {
    let Some(step) = &mesh.step else {
        return Err(MeshError::new(
            "MESH034",
            "the open model holds triangles, no CAD faces that could be cut again",
        ));
    };
    let mut out = cut(step.brep.clone(), resolution, mesh.metadata.clone())?;
    out.files = mesh.files.clone();
    out.file_blake3 = mesh.file_blake3.clone();
    if let Some(cut) = out.step.as_mut().and_then(Arc::get_mut) {
        cut.taken = step.taken.clone();
        cut.flow_file = step.flow_file.clone();
        cut.flow_part = step.flow_part.clone();
    }
    Ok(out)
}

/// Cut the faces of `brep` at `resolution`: a surface model with one patch
/// per body.
pub(crate) fn cut(
    brep: Arc<StepBrep>,
    resolution: Resolution,
    mut metadata: BTreeMap<String, String>,
) -> Result<Mesh, MeshError> {
    let size = model_size(&brep);
    let options = resolution
        .options(size)
        .map_err(|e| MeshError::new("MESH034", format!("the resolution cannot be used: {e}")))?;
    let t = tessellate(&brep, &[], &options);
    if t.triangles.is_empty() {
        let why = t.refused.first().map_or_else(
            || {
                brep.skipped
                    .first()
                    .cloned()
                    .unwrap_or_else(|| "it holds no faces".into())
            },
            |(f, why)| format!("face {f}: {why}"),
        );
        return Err(MeshError::new(
            "MESH033",
            format!("nothing of the STEP file can be shown: {why}"),
        ));
    }
    // a point for every body it is in, so touching bodies stay apart
    let mut at: BTreeMap<(usize, usize), u32> = BTreeMap::new();
    let mut points = Vec::with_capacity(t.points.len());
    let mut facets = Polygons::new();
    let mut facet_body = Vec::with_capacity(t.triangles.len());
    for (tri, &face) in t.triangles.iter().zip(&t.face_of) {
        let body = brep.faces.get(face).map_or(0, |f| f.body);
        facets.push(tri.map(|p| {
            *at.entry((body, p)).or_insert_with(|| {
                let q = t.points[p];
                points.push([q.x, q.y, q.z]);
                points.len() as u32 - 1
            })
        }));
        facet_body.push(body);
    }
    // one patch per body that shows
    let mut patch_of = vec![NO_CELL; brep.bodies.len().max(1)];
    let mut shown = Vec::new();
    for &b in &facet_body {
        if let Some(p) = patch_of.get_mut(b).filter(|p| **p == NO_CELL) {
            *p = shown.len() as u32;
            shown.push(b);
        }
    }
    let names: Vec<String> = shown
        .iter()
        .map(|&b| match brep.bodies.get(b) {
            Some(body) if !body.name.is_empty() => body.name.clone(),
            _ => stl::SURFACE.to_string(),
        })
        .collect();
    let colors: Vec<String> = shown
        .iter()
        .map(|&b| color_of(&brep, b).map_or_else(String::new, hex_color))
        .collect();
    if colors.iter().any(|c| !c.is_empty()) {
        metadata.insert(surface_file::COLORS_KEY.into(), colors.join(","));
    }
    metadata.insert("step_resolution".into(), resolution.words());
    let mut mesh = Mesh {
        patches: stl::patches_from_names(&names),
        points,
        boundary: facets,
        boundary_patch: facet_body.iter().map(|&b| patch_of[b]).collect(),
        cell_faces: vec![0],
        metadata,
        ..Mesh::default()
    };
    boundary::link(&mut mesh, Polygons::new(), None);
    let shells: usize = brep.bodies.iter().map(|b| b.shells.len().max(1)).sum();
    mesh.warnings = stl::check_pieces(&mesh, shells);
    let model = StepModel {
        resolution,
        options,
        size,
        facet_face: t.face_of.iter().map(|&f| f as u32).collect(),
        edge_lines: Arc::new(
            (t.edge_points.iter())
                .map(|line| {
                    let at = |&p: &usize| t.points[p];
                    line.iter().map(at).map(|q| [q.x, q.y, q.z]).collect()
                })
                .collect(),
        ),
        body_patches: mesh.patches.clone(),
        deviation: t.deviation,
        refused: t.refused,
        brep,
        taken: None,
        flow_file: None,
        flow_part: None,
    };
    mesh.warnings.extend(model.warnings());
    mesh.step = Some(Arc::new(model));
    Ok(mesh)
}

/// The colour of a body: its own, or the one all its faces have.
fn color_of(brep: &StepBrep, body: usize) -> Option<[f64; 3]> {
    let b = brep.bodies.get(body)?;
    b.color.or_else(|| {
        let mut of_faces = b.faces.iter().map(|&f| brep.faces.get(f)?.color);
        let first = of_faces.next()??;
        of_faces.all(|c| c == Some(first)).then_some(first)
    })
}

fn hex_color(c: [f64; 3]) -> String {
    let [r, g, b] = c.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
    format!("#{r:02X}{g:02X}{b:02X}")
}

impl StepModel {
    /// The CAD faces whose triangles stay farther away than asked.
    pub fn coarser(&self) -> Vec<usize> {
        let most = self.options.chord * (1.0 + 1e-9);
        (0..self.deviation.len())
            .filter(|&f| self.deviation[f] > most)
            .collect()
    }

    /// What of the file is not in the picture, one line each: parts that
    /// could not be read, faces that could not be cut.
    pub fn missing(&self) -> Vec<String> {
        // the reader's own remarks are not missing parts
        let skipped = self
            .brep
            .skipped
            .iter()
            .filter(|s| !s.starts_with("reader:"));
        let refused = self
            .refused
            .iter()
            .map(|(f, why)| format!("CAD face {f}: {why}"));
        skipped.cloned().chain(refused).collect()
    }

    fn warnings(&self) -> Vec<MeshError> {
        let mut out = Vec::new();
        let missing = self.missing();
        if let Some(first) = missing.first() {
            out.push(MeshError::new(
                "MESH031",
                format!(
                    "{} parts of the STEP file are missing from the model; the first: {first}",
                    missing.len()
                ),
            ));
        }
        let coarser = self.coarser();
        if let Some(first) = coarser.first() {
            let worst = self.deviation.iter().copied().fold(0.0, f64::max);
            out.push(MeshError::new(
                "MESH032",
                format!(
                    "{} CAD faces are coarser than asked, the first is face {first}: up to {worst:.3e} m from the CAD, asked were {:.3e} m",
                    coarser.len(),
                    self.options.chord
                ),
            ));
        }
        out
    }

    /// The points of every CAD edge of the STEP file, by its number there,
    /// also while the flow space of a part is shown.
    pub fn part_lines(&self) -> &Arc<Vec<Vec<[f64; 3]>>> {
        self.taken.as_ref().map_or(&self.edge_lines, |t| &t.lines)
    }

    /// The facts of the file, and of the triangles shown.
    pub fn facts(&self) -> StepFacts {
        let b = self.taken.as_ref().map_or(&self.brep, |t| &t.part);
        let mut materials: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for body in &b.bodies {
            if let Some(m) = &body.material {
                materials
                    .entry(m.clone())
                    .or_default()
                    .push(body.name.clone());
            }
        }
        StepFacts {
            bodies: b.bodies.len(),
            solids: b.bodies.iter().filter(|b| b.solid).count(),
            faces: b.faces.len(),
            edges: b.edges.len(),
            kinds: b
                .kinds()
                .into_iter()
                .map(|(k, n)| (k.to_string(), n))
                .collect(),
            unit: b.unit.clone(),
            system: b.system.clone(),
            materials,
            hidden: b
                .bodies
                .iter()
                .filter(|b| b.hidden)
                .map(|b| b.name.clone())
                .collect(),
            size: self.size,
            resolution: self.resolution,
            words: self.resolution.words(),
            chord: self.options.chord,
            angle_deg: self.options.angle_deg,
            max_edge: self.options.max_edge,
            triangles: self.facet_face.len(),
            largest_distance: self.deviation.iter().copied().fold(0.0, f64::max),
            coarser: self.coarser(),
            refused: self
                .refused
                .iter()
                .map(|(f, why)| RefusedFace {
                    face: *f,
                    body: (self.brep.faces.get(*f))
                        .and_then(|x| self.brep.bodies.get(x.body))
                        .map_or_else(String::new, |x| x.name.clone()),
                    reason: why.clone(),
                })
                .collect(),
            skipped: b.skipped.clone(),
            notes: b.notes.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-fixtures/step")
            .join(name)
    }

    fn read(name: &str, resolution: Resolution) -> Mesh {
        read_step_at(&fixture(name), false, resolution).unwrap()
    }

    /// Invariant (FS-02, FS-04): every body of a STEP file is one patch
    /// with its CAD name and colour, closed by itself, in metres, and a
    /// second body is no warning. Breaks when names or colours are lost,
    /// bodies share points, or the checks of an STL run on the whole file.
    #[test]
    fn bodies_are_patches_with_their_names_and_colours() {
        let m = read("valve_block.step", Resolution::default());
        let names: Vec<&str> = m.patches.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["block", "pin"]);
        assert!(m.warnings.is_empty(), "{:?}", m.warnings);
        let colors = &m.metadata[crate::surface_file::COLORS_KEY];
        assert_eq!(colors.split(',').count(), 2, "{colors}");
        let f = m.step.as_ref().unwrap().facts();
        assert_eq!((f.bodies, f.solids, f.faces), (2, 2, 7 + 3));
        assert_eq!(
            f.kinds,
            [("cylinder".into(), 2), ("plane".into(), 8)].into()
        );
        assert_eq!(f.unit, "MILLIMETRE");
        // the pin: 14 mm high, 3 mm radius, a little less for its chords
        let volume: f64 = (m.boundary.iter().zip(&m.boundary_patch))
            .filter(|(_, p)| **p == 1)
            .map(|(t, _)| {
                let [a, b, c] = [0, 1, 2].map(|k| m.points[t[k] as usize]);
                (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
                    + a[2] * (b[0] * c[1] - b[1] * c[0]))
                    / 6.0
            })
            .sum();
        let exact = std::f64::consts::PI * 0.003 * 0.003 * 0.014;
        assert!((0.98..1.0).contains(&(volume / exact)), "{volume} {exact}");
    }

    /// Invariant (FS-05): a finer resolution lies closer to the CAD faces
    /// and within what was asked, and cutting again gives the same as
    /// opening at that resolution. Breaks when a preset is ignored or
    /// `at_resolution` drops the patches or the metadata.
    #[test]
    fn a_finer_resolution_lies_closer() {
        let coarse = read("elbow.step", Preset::Coarse.into());
        let mut last = f64::INFINITY;
        for preset in Preset::ALL {
            let m = at_resolution(&coarse, preset.into()).unwrap();
            let f = m.step.as_ref().unwrap().facts();
            assert!(f.largest_distance <= f.chord, "{preset:?}");
            assert!(f.largest_distance < last, "{preset:?}");
            last = f.largest_distance;
            let opened = read("elbow.step", preset.into());
            assert_eq!(m.points, opened.points);
            assert!(m.boundary.iter().eq(opened.boundary.iter()));
            assert_eq!(m.patches, opened.patches);
            assert_eq!(m.metadata, opened.metadata);
        }
    }

    /// Invariant (FS-03, FS-05): a file that is no STEP file and a
    /// resolution out of range are refused with a code and a message, not
    /// opened empty. Breaks when a cut-off file opens without its faces.
    #[test]
    fn a_broken_file_and_a_bad_resolution_are_refused() {
        let code = |bytes: &[u8]| {
            read_step_bytes(bytes, Resolution::default())
                .unwrap_err()
                .code
        };
        let whole = std::fs::read(fixture("elbow.step")).unwrap();
        assert_eq!(code(b"solid x\nendsolid x\n"), "MESH033");
        assert_eq!(code(&whole[..whole.len() / 3]), "MESH033");
        let steep = Resolution {
            angle_deg: Some(40.0),
            ..Default::default()
        };
        assert_eq!(read_step_bytes(&whole, steep).unwrap_err().code, "MESH034");
    }
}
