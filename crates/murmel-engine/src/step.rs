//! The resolution of an open STEP file (requirements FS-05 to FS-07): how
//! finely its CAD faces are cut into triangles, and what happens to the
//! work done on them when that changes.
//!
//! Names and roles belong to the CAD faces, never to the triangles. A
//! change of the resolution cuts the same faces again
//! ([`murmel_mesh::step::at_resolution`]) and gives every face whole to
//! the patch that held most of its area, as KoflCraft does when it meshes;
//! the feature lines are found again with their settings, and a mark set
//! by hand goes to the line at the same place. The change is one undo step
//! of the panel ([`crate::patches`]): undoing it brings back the triangles
//! from before with everything on them.

use std::sync::Arc;

use murmel_mesh::step::{Preset, Resolution, StepModel};
use murmel_mesh::{Mesh, MeshError, PatchRole};
use serde::{Deserialize, Serialize};

use crate::patches::{Facets, Facetting, Table, UNASSIGNED, patch};

/// The tool a change of the resolution is the undo step of.
pub const TOOL: &str = "step.set_resolution";

/// The resolution a STEP file opens at, as your defaults keep it
/// (`[defaults.step]`): a preset and an angle, and how the walls of several
/// parts are named. Lengths belong to one model and are no default.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct StepSettings {
    pub preset: Preset,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub angle_deg: Option<f64>,
    /// Whether the walls of every part are a patch of their own where a
    /// flow space is taken out of several.
    pub wall_per_part: bool,
}

impl Default for StepSettings {
    fn default() -> Self {
        StepSettings {
            preset: Preset::default(),
            angle_deg: None,
            wall_per_part: true,
        }
    }
}

impl StepSettings {
    /// The settings your defaults give.
    pub fn from_defaults(d: &crate::defaults::Defaults) -> StepSettings {
        let get = |key: &str| d.get(crate::defaults::Kind::Step, key);
        StepSettings {
            preset: get("preset")
                .and_then(|v| v.as_str())
                .and_then(Preset::named)
                .unwrap_or_default(),
            angle_deg: get("angle_deg").and_then(|v| v.as_f64()),
            wall_per_part: get("wall_per_part")
                .and_then(|v| v.as_bool())
                .unwrap_or(true),
        }
    }
}

impl From<StepSettings> for Resolution {
    fn from(s: StepSettings) -> Self {
        Resolution {
            preset: s.preset,
            angle_deg: s.angle_deg,
            ..Default::default()
        }
    }
}

/// What a change of the resolution did.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Recut {
    /// False when the model was at that resolution already.
    pub changed: bool,
    pub triangles_before: usize,
    pub triangles: usize,
    /// CAD faces that were split between patches: each went whole to the
    /// patch that held most of it.
    pub split_faces: Vec<usize>,
    /// Patches that kept no face.
    pub removed: Vec<String>,
    /// Marks of feature lines set by hand that found no line.
    pub lost_marks: usize,
}

/// The area every patch of `table` holds of every CAD face of `model`.
fn held_by_faces(table: &Table, areas: &[f64], model: &StepModel) -> Vec<Vec<(u32, f64)>> {
    let mut held = vec![Vec::<(u32, f64)>::new(); model.brep.faces.len()];
    let facets = model.facet_face.iter().zip(table.facet_patch.iter());
    for ((&f, &p), &a) in facets.zip(areas) {
        let Some(h) = held.get_mut(f as usize) else {
            continue;
        };
        match h.iter_mut().find(|(q, _)| *q == p) {
            Some((_, sum)) => *sum += a,
            None => h.push((p, a)),
        }
    }
    held
}

fn most(held: &[(u32, f64)]) -> Option<u32> {
    held.iter()
        .max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)))
        .map(|(p, _)| *p)
}

/// The patch that holds most of every CAD face of `model`; `None` for a
/// face without triangles.
pub(crate) fn patch_of_faces(table: &Table, areas: &[f64], model: &StepModel) -> Vec<Option<u32>> {
    let held = held_by_faces(table, areas, model);
    held.iter().map(|h| most(h)).collect()
}

/// `table`, the patches of `old`'s facets, on the facets of `new`: every
/// CAD face whole in the patch that held most of its area. With the faces
/// that were split.
fn carry(
    table: &Table,
    areas: &[f64],
    old: &StepModel,
    new: &StepModel,
    unassigned: u64,
) -> (Table, Vec<usize>) {
    let n = table.patches.len();
    let held = held_by_faces(table, areas, old);
    let split = (0..held.len()).filter(|&f| held[f].len() > 1).collect();
    let of_face: Vec<Option<u32>> = held.iter().map(|h| most(h)).collect();
    let facet_patch: Vec<u32> = new
        .facet_face
        .iter()
        .map(|&f| {
            of_face
                .get(f as usize)
                .copied()
                .flatten()
                .unwrap_or(n as u32)
        })
        .collect();
    let mut out = Table {
        patches: table.patches.clone(),
        ids: table.ids.clone(),
        facet_patch: Arc::new(facet_patch),
        features: None,
        flow: table.flow.clone(),
    };
    // a face that had no triangles before belongs to no patch yet
    if out.facet_patch.iter().any(|&p| p as usize == n) {
        match out.patches.iter().position(|p| p.name == UNASSIGNED) {
            Some(k) => {
                let k = k as u32;
                let to = |&p: &u32| if p as usize == n { k } else { p };
                out.facet_patch = Arc::new(out.facet_patch.iter().map(to).collect());
            }
            None => {
                out.patches.push(patch(UNASSIGNED, PatchRole::Unspecified));
                out.ids.push(unassigned);
            }
        }
    }
    (out, split)
}

impl crate::Session {
    /// The CAD model of the open STEP file.
    pub fn step_model(&self) -> Option<&Arc<StepModel>> {
        self.mesh.as_ref().and_then(|m| m.mesh.step.as_ref())
    }

    /// The resolution a STEP file opens at: your default, normal unless
    /// saved.
    pub fn default_resolution(&self) -> Resolution {
        StepSettings::from_defaults(&self.defaults).into()
    }

    /// Cut the faces of the open STEP file at `resolution`, with the
    /// patches, their colours and the feature lines carried over, as one
    /// undo step of the panel. MESH034 without a STEP file or for a
    /// resolution that cannot be used; the model then stays as it was.
    pub fn set_step_resolution(&mut self, resolution: Resolution) -> Result<Recut, MeshError> {
        let Some(model) = self.step_model().cloned() else {
            return Err(MeshError::new(
                "MESH034",
                "a resolution needs an open STEP file: an STL and a surface file hold triangles already",
            ));
        };
        let before = model.facet_face.len();
        if model.resolution == resolution {
            return Ok(Recut {
                triangles_before: before,
                triangles: before,
                ..Default::default()
            });
        }
        let old_mesh: Arc<Mesh> = match &self.mesh {
            Some(m) => m.mesh.clone(),
            None => return Err(MeshError::new("MESH034", "no model is open")),
        };
        let recut = self
            .recut
            .take()
            .filter(|(r, brep, _)| *r == resolution && Arc::ptr_eq(brep, &model.brep));
        let mesh = match recut {
            Some((_, _, mesh)) => mesh,
            None => murmel_mesh::step::at_resolution(&old_mesh, resolution)?,
        };
        let Some(new) = mesh.step.clone() else {
            return Err(MeshError::new("MESH034", "the STEP file gave no model"));
        };
        let editor = self.patch_editor()?;
        let unassigned = editor.id();
        let old_table = editor.table.clone();
        let (mut table, split_faces) =
            carry(&old_table, &editor.facets.areas, &model, &new, unassigned);
        let removed = table.drop_empty();
        let triangles = mesh.boundary.len();
        let lost_marks = self.swap_facets(TOOL, mesh, table, &model)?;
        Ok(Recut {
            changed: true,
            triangles_before: before,
            triangles,
            split_faces,
            removed,
            lost_marks,
        })
    }

    /// Put `mesh`, another cut of the open STEP file than `old`, in place
    /// of the model, with the patches `table`, as one undo step of the
    /// panel ([`Self::place_facets`]): how many marks set by hand found no
    /// line.
    pub(crate) fn swap_facets(
        &mut self,
        tool: &str,
        mesh: Mesh,
        table: Table,
        old: &StepModel,
    ) -> Result<usize, MeshError> {
        let Some(new) = &mesh.step else {
            return Err(MeshError::new("MESH034", "the STEP file gave no model"));
        };
        let near = 2.0 * old.options.chord.max(new.options.chord);
        self.place_facets(tool, mesh, table, near)
    }

    /// Put `mesh`, other triangles of the open surface, in place of the
    /// model, with the patches `table`, as one undo step of the panel. The
    /// feature lines are found again, and a mark set by hand goes to the
    /// line at its place (within `near`): how many found none.
    pub(crate) fn place_facets(
        &mut self,
        tool: &str,
        mesh: Mesh,
        mut table: Table,
        near: f64,
    ) -> Result<usize, MeshError> {
        let old_points = match &self.mesh {
            Some(m) => m.mesh.clone(),
            None => return Err(MeshError::new("PATCH005", "no model is open")),
        };
        let editor = self.patch_editor()?;
        let before = editor.table.clone();
        let mut lost_marks = 0;
        if let Some(f) = &before.features {
            let by_hand = f.origin.iter().filter(|&&o| o == 1).count();
            let found = crate::features::surface_of(&mesh).and_then(|s| {
                crate::features::on_other_facets(
                    &old_points.points,
                    &s,
                    &table.facet_patch,
                    f,
                    near,
                )
            });
            // a model that can carry no lines has none
            (table.features, lost_marks) = match found {
                Ok((lines, lost)) => (Some(Arc::new(lines)), lost),
                Err(_) => (None, by_hand),
            };
        }
        let facets = Arc::new(Facets::of(&mesh));
        editor.commit_facets(
            tool,
            table,
            Facetting {
                mesh: Arc::new(mesh),
                facets,
            },
        );
        self.display.edge_lines.selected.clear();
        self.display.edge_lines.preview = None;
        self.show_patches(&before);
        Ok(lost_marks)
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::*;
    use crate::Session;
    use crate::features::{Selection, SetClass};
    use crate::patches::PatchMap;
    use crate::theme::Tokens;

    fn fixture(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-fixtures/step")
            .join(name)
    }

    fn open(name: &str) -> Session {
        let mut s = Session::new(Tokens::builtin().unwrap());
        s.config_dir = None;
        s.open(&fixture(name)).unwrap();
        s
    }

    /// KoflCraft's patch map `name` of the open file, loaded.
    fn load(s: &mut Session, name: &str) -> Result<(), MeshError> {
        let text = std::fs::read_to_string(fixture(name)).unwrap();
        let m = s.mesh.as_ref().unwrap();
        let sha = m.mesh.metadata["step_sha256"].clone();
        let resolution = m.mesh.step.as_ref().unwrap().resolution.unusual();
        let map = PatchMap::parse(&text, &sha, m.mesh.boundary.len(), resolution)?;
        let e = s.patch_editor()?;
        let before = e.table.clone();
        e.load(map.0, map.1)?;
        s.show_patches(&before);
        Ok(())
    }

    /// The area of the patch `name` and how far its points leave the plane
    /// of its first facet.
    fn flat_patch(s: &Session, name: &str) -> (f64, f64) {
        let m = &s.mesh.as_ref().unwrap().mesh;
        let k = m.patches.iter().position(|p| p.name == name).unwrap() as u32;
        let p = |i: u32| glam::DVec3::from(m.points[i as usize]);
        let (mut area, mut off, mut plane) = (0.0, 0.0f64, None);
        for (tri, &q) in m.boundary.iter().zip(&m.boundary_patch) {
            if q != k {
                continue;
            }
            let n = (p(tri[1]) - p(tri[0])).cross(p(tri[2]) - p(tri[0]));
            area += 0.5 * n.length();
            let (o, d) = *plane.get_or_insert((p(tri[0]), n.normalize()));
            for &i in tri.iter() {
                off = off.max((p(i) - o).dot(d).abs());
            }
        }
        (area, off)
    }

    /// Invariant (the contract with KoflCraft, FS-06): its patch map of a
    /// STEP file names the same triangles in the same order as
    /// MurmelCraft's, at the normal resolution (map 1.0) and at another one
    /// (map 1.2): each opening is exactly one flat end of the elbow. A map
    /// of another resolution is refused by name. Breaks when either program
    /// cuts the faces its own way or numbers the triangles differently.
    #[test]
    fn koflcraft_and_murmelcraft_number_the_same_triangles() {
        let end = std::f64::consts::PI * 0.05 * 0.05;
        let mut s = open("elbow.step");
        load(&mut s, "elbow.patches.json").unwrap();
        for coarse in [false, true] {
            if coarse {
                s.set_step_resolution(Preset::Coarse.into()).unwrap();
                load(&mut s, "elbow-coarse.patches.json").unwrap();
            }
            for name in ["opening_1", "opening_2"] {
                let (area, off) = flat_patch(&s, name);
                assert!((0.97..1.0).contains(&(area / end)), "{name}: {area}");
                assert!(off < 1e-12, "{name} is not flat: {off}");
            }
        }
        let e = load(&mut s, "elbow.patches.json").unwrap_err();
        assert_eq!(e.code, "PATCH001");
        assert!(e.message.contains("step.set_resolution"), "{}", e.message);
    }

    /// Invariant (FS-07): patches and the marks set by hand stay on their
    /// CAD faces and edges when the resolution changes, the change is one
    /// undo step, and undo gives back the very triangles from before.
    /// Breaks when names follow triangle numbers, when undo leaves the
    /// table of one resolution on the triangles of another, or when marks
    /// are lost on lines that are still there.
    #[test]
    fn a_new_resolution_keeps_patches_and_marks() {
        let mut s = open("elbow.step");
        load(&mut s, "elbow.patches.json").unwrap();
        s.edge_detect(Default::default()).unwrap();
        let marked = |s: &Session| {
            let e = s.patches.as_ref().unwrap();
            let f = e.table.features.as_ref().unwrap();
            f.origin.iter().filter(|&&o| o == 1).count()
        };
        let first = Selection {
            lines: vec![0],
            ..Default::default()
        };
        s.edge_set(&first, SetClass::Keep).unwrap();
        assert_eq!(marked(&s), 1);
        let before = s.mesh.as_ref().unwrap().mesh.clone();
        let steps = s.patches.as_ref().unwrap().undo_steps().len();
        let r = s.set_step_resolution(Preset::Fine.into()).unwrap();
        assert!(r.changed && r.triangles > r.triangles_before, "{r:?}");
        assert!(r.split_faces.is_empty() && r.removed.is_empty(), "{r:?}");
        assert_eq!((r.lost_marks, marked(&s)), (0, 1));
        let m = s.mesh.as_ref().unwrap();
        assert_eq!(m.mesh.patches, before.patches);
        assert_eq!(m.surface.triangles(), r.triangles);
        let end = std::f64::consts::PI * 0.05 * 0.05;
        let (area, off) = flat_patch(&s, "opening_1");
        assert!((area / end - 1.0).abs() < 1e-2 && off < 1e-12);
        let e = s.patch_editor().unwrap();
        assert_eq!(e.undo_steps().len(), steps + 1);
        // undo, then redo, through the same way the panel's buttons take
        for (back, triangles) in [(true, r.triangles_before), (false, r.triangles)] {
            let e = s.patch_editor().unwrap();
            let table = e.table.clone();
            let tool = if back { e.undo() } else { e.redo() }.unwrap();
            assert_eq!(tool, TOOL);
            s.show_patches(&table);
            let m = s.mesh.as_ref().unwrap();
            assert_eq!(m.mesh.boundary.len(), triangles);
            assert_eq!(m.mesh.boundary_patch.len(), triangles);
            assert_eq!(s.patches.as_ref().unwrap().facets.areas.len(), triangles);
            if back {
                assert_eq!(m.mesh.points, before.points);
                assert_eq!(m.mesh.boundary_patch, before.boundary_patch);
            }
        }
        // the same resolution again is no step
        let steps = s.patches.as_ref().unwrap().undo_steps().len();
        let r = s.set_step_resolution(Preset::Fine.into()).unwrap();
        assert!(!r.changed);
        assert_eq!(s.patches.as_ref().unwrap().undo_steps().len(), steps);
    }

    /// Invariant (FS-07): a CAD face cut up between patches by hand goes
    /// whole to the patch that held most of it, and says so. Breaks when a
    /// face is left in two patches (KoflCraft gives it to one).
    #[test]
    fn a_split_face_goes_to_the_patch_with_most_of_it() {
        let mut s = open("elbow.step");
        let model = s.step_model().unwrap().clone();
        let face = model.brep.faces.len() - 1;
        let n = model.facet_face.len();
        let mine: Vec<usize> = (0..n)
            .filter(|&f| model.facet_face[f] as usize == face)
            .collect();
        let mut table = vec![0u32; n];
        // all but one facet of the face go to a second patch
        for &f in &mine[1..] {
            table[f] = 1;
        }
        let patches = vec![
            patch("walls", PatchRole::Wall),
            patch("end", PatchRole::Unspecified),
        ];
        let e = s.patch_editor().unwrap();
        let before = e.table.clone();
        e.load(patches, table).unwrap();
        s.show_patches(&before);
        let r = s.set_step_resolution(Preset::Coarse.into()).unwrap();
        assert_eq!(r.split_faces, [face]);
        let m = &s.mesh.as_ref().unwrap().mesh;
        let model = m.step.as_ref().unwrap();
        for (&f, &p) in model.facet_face.iter().zip(&m.boundary_patch) {
            assert_eq!(p == 1, f as usize == face);
        }
    }

    /// Invariant (FS-05): a STEP file opens at the resolution saved as your
    /// default, and an STL has none to set (MESH034). Breaks when the
    /// default is saved but not used.
    #[test]
    fn the_default_resolution_is_used() {
        let mut s = Session::new(Tokens::builtin().unwrap());
        s.config_dir = None;
        s.defaults
            .set(crate::defaults::Kind::Step, "preset", "coarse".into())
            .unwrap();
        s.open(&fixture("elbow.step")).unwrap();
        assert_eq!(s.step_model().unwrap().resolution, Preset::Coarse.into());
        s.open(&fixture("../stl/box-named.stl")).unwrap();
        let e = s.set_step_resolution(Preset::Fine.into()).unwrap_err();
        assert_eq!(e.code, "MESH034");
    }
}
