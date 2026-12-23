//! The flow space of the open CAD part (requirements FS-09 to FS-14, FS-18): the
//! openings one marks, the extension in front of each, the wall the fluid
//! touches, and the model they make.
//!
//! What an opening is, which are likely, and how the space behind them is
//! closed is KoflCraft's crate `mesh-flow`
//! ([`murmel_mesh::flow_space`]). The choices ([`Flow`]) lie in the patch
//! editor's table, so marking, the patches and the feature lines have one
//! undo history. They name CAD faces and edges of the STEP file, never
//! triangles, and hold at every resolution.
//!
//! The model shows either the part, with its openings to mark, or the flow
//! space ([`Flow::used`]), which every later step works on as on any other
//! surface model. Names, roles and wall patches given to it in the Patches
//! step belong to the choices too ([`crate::Session::flow_file`]) and go
//! into the file KoflCraft meshes from.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use mesh_step::measure::measures;
use mesh_step::step::StepBrep;
use murmel_mesh::flow_space::{
    Domain, FlowFile, Marked, NamedWall, Opening, Openings, Part, Rank, Refusal, Rim, Role, Source,
    SourceFile, Vec3, WALL, clean_name, duct_name, file_name_for, flow_role, free_name,
    is_flow_space, patch_role, propose, solids,
};
use murmel_mesh::step::StepModel;
use murmel_mesh::{FileHash, Mesh, MeshError, PatchRole};
use serde::{Deserialize, Serialize};

use crate::patches::{Facets, Table, UNASSIGNED, check_name, patch};

/// How far from a CAD edge the pointer may be to mean it (pixels).
pub const EDGE_REACH_PX: f64 = 10.0;

fn err(code: &'static str, message: impl Into<String>) -> MeshError {
    MeshError::new(code, message)
}

/// The choices for the flow space of a part.
#[derive(Clone, Debug)]
pub struct Flow {
    /// As the flow space file keeps them.
    pub file: FlowFile,
    /// Whether the model shown is the flow space, not the part.
    pub used: bool,
    /// What they make.
    pub check: Arc<Check>,
}

impl PartialEq for Flow {
    fn eq(&self, other: &Self) -> bool {
        self.used == other.used && self.file == other.file
    }
}

/// What the choices make of the part.
#[derive(Clone, Debug, Default)]
pub struct Check {
    /// The closed spaces, in the order of their first opening.
    pub spaces: Vec<Space>,
    pub problem: Option<Problem>,
    domain: Option<Arc<Domain>>,
}

/// A closed flow space.
#[derive(Clone, Debug, PartialEq)]
pub struct Space {
    /// Its openings, by their place in the list.
    pub openings: Vec<usize>,
    /// The CAD faces of the part it touches.
    pub faces: Vec<usize>,
    /// Its volume on the exact faces (m³).
    pub volume: f64,
}

/// Why the choices make no flow space.
#[derive(Clone, Debug, PartialEq)]
pub struct Problem {
    pub message: String,
    /// The holes that are open and not marked, the widest first.
    pub holes: Vec<Rim>,
    /// Where one gets outside.
    pub at: Option<Vec3>,
    /// The CAD faces on the way there.
    pub path: Vec<usize>,
}

impl Problem {
    /// Whether only something is left open, which further marks close.
    fn is_leak(&self) -> bool {
        self.at.is_some()
    }
}

impl Check {
    fn of(file: &FlowFile, part: &Part) -> Check {
        if file.openings.is_empty() {
            return Check::default();
        }
        let problem = |message, holes, at, path| Check {
            problem: Some(Problem {
                message,
                holes,
                at,
                path,
            }),
            ..Check::default()
        };
        match file.domain_of(part) {
            Ok(d) => Check {
                spaces: spaces(&d),
                problem: None,
                domain: Some(Arc::new(d)),
            },
            Err(e) => {
                let message = e.to_string();
                match e {
                    Refusal::Leak(l) => problem(message, l.holes, Some(l.at), l.path),
                    Refusal::Other(_) => problem(message, Vec::new(), None, Vec::new()),
                }
            }
        }
    }

    /// Whether every opening leads into a closed space.
    pub fn closed(&self) -> bool {
        self.domain.is_some()
    }
}

fn spaces(d: &Domain) -> Vec<Space> {
    let s = &d.space;
    (s.brep.bodies.iter().zip(&s.openings))
        .map(|(body, openings)| {
            let mut faces: Vec<usize> = (body.faces.iter())
                .filter_map(|&f| match s.source[f] {
                    Source::Cad(c) => Some(c),
                    _ => None,
                })
                .collect();
            faces.sort_unstable();
            Space {
                openings: openings.clone(),
                faces,
                volume: measures(&s.brep, &body.faces).map_or(0.0, |m| m.volume),
            }
        })
        .collect()
}

/// A part ready to look for openings, kept while its STEP file is open.
#[derive(Debug)]
pub struct Ready {
    model: Arc<StepBrep>,
    name: String,
    pub part: PartBox,
    found: OnceLock<Openings>,
}

/// The part, without its triangles in a debug print.
pub struct PartBox(pub Part);

impl std::fmt::Debug for PartBox {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Part({:?})", self.0.name())
    }
}

impl Ready {
    /// The openings of the part, looked for the first time they are asked.
    pub fn openings(&self) -> &Openings {
        self.found.get_or_init(|| self.part.0.openings())
    }
}

/// Where one points to mark an opening or a wall.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum At {
    /// A CAD edge of the rim, by its number in the STEP file.
    Edge(usize),
    /// The CAD edges of a rim, all of them.
    Edges(Vec<usize>),
    /// A CAD face with the hole in it.
    Face(usize),
    /// A point on the model (metres): the hole nearest it in the face there.
    Point([f64; 3]),
    /// A point of the view (-1..1, y up): the CAD edge there, else the face.
    Ndc([f64; 2]),
}

/// What one points at.
#[derive(Clone, Debug, PartialEq)]
pub struct Picked {
    /// The part it belongs to.
    pub part: String,
    pub rim: Rim,
    pub edge: Option<usize>,
    pub face: Option<usize>,
    /// The opening marked there already, by its place in the list.
    pub marked: Option<usize>,
    /// What the search for openings says of it.
    pub rank: Option<Rank>,
    pub reason: String,
    /// The name the CAD file has for it.
    pub cad_name: Option<String>,
    /// Why it cannot be an opening.
    pub problem: Option<String>,
}

/// What to change of an opening; `None` leaves it.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Edit {
    pub name: Option<String>,
    pub role: Option<Role>,
    /// The length of the duct in front of it (metres), 0 for none.
    pub extend: Option<f64>,
    /// Turn its direction round.
    pub flip: bool,
}

// ---- the facts for the panel and the tools ---------------------------------

/// A rim in plain numbers.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct RimFacts {
    /// The CAD edges round it, by number.
    pub edges: Vec<usize>,
    pub centre: [f64; 3],
    /// The direction out of the part.
    pub out: [f64; 3],
    pub diameter: f64,
}

impl From<&Rim> for RimFacts {
    fn from(r: &Rim) -> Self {
        RimFacts {
            edges: r.edges(),
            centre: xyz(r.centre),
            out: xyz(r.out),
            diameter: r.diameter(),
        }
    }
}

fn xyz(v: Vec3) -> [f64; 3] {
    [v.x, v.y, v.z]
}

/// A marked opening.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct OpeningFacts {
    pub name: String,
    pub role: Role,
    /// The duct in front of it (metres), 0 for none.
    pub extend: f64,
    #[serde(flatten)]
    pub rim: RimFacts,
    pub note: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SpaceFacts {
    pub openings: Vec<String>,
    /// The CAD faces of the part it touches.
    pub cad_faces: Vec<usize>,
    /// Cubic metres, on the exact faces.
    pub volume: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ProblemFacts {
    pub message: String,
    /// The holes that are open and not marked, the widest first.
    pub holes: Vec<RimFacts>,
    /// Where one gets outside.
    pub at: Option<[f64; 3]>,
    /// The CAD faces on the way there.
    pub cad_faces: Vec<usize>,
}

/// An opening the search found.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct FoundFacts {
    #[serde(flatten)]
    pub rim: RimFacts,
    pub rank: Rank,
    /// Why it has this rank.
    pub reason: String,
    /// The name the CAD file has for it, if any.
    pub cad_name: Option<String>,
    /// The CAD face the hole is in.
    pub end_face: Option<usize>,
    /// The space behind it: openings of one number share it, 0 the largest.
    pub space: usize,
    /// The name it is marked with.
    pub marked: Option<String>,
}

/// What one points at, for `flow.at`.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PickedFacts {
    pub part: String,
    #[serde(flatten)]
    pub rim: RimFacts,
    pub edge: Option<usize>,
    pub face: Option<usize>,
    pub marked: Option<String>,
    pub rank: Option<Rank>,
    pub reason: String,
    pub cad_name: Option<String>,
    /// Why it cannot be an opening.
    pub problem: Option<String>,
}

/// The flow space file.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct SavedFacts {
    pub path: Option<PathBuf>,
    /// Whether the choices changed since it was written or read.
    pub unsaved_changes: bool,
}

/// The Flow space step of a STEP file.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct FlowFacts {
    /// The solid parts of the file.
    pub parts: Vec<String>,
    /// The one the flow space is taken out of.
    pub part: Option<String>,
    pub openings: Vec<OpeningFacts>,
    /// CAD faces the fluid touches; empty: every space behind the openings.
    pub inside: Vec<usize>,
    /// Whether the openings lead into closed spaces.
    pub closed: bool,
    pub spaces: Vec<SpaceFacts>,
    pub problem: Option<ProblemFacts>,
    /// Whether the model shown is the flow space, not the part.
    pub used: bool,
    pub file: SavedFacts,
}

// ---- the table -------------------------------------------------------------

/// The table of a model opened from a flow space file: its choices, and
/// the wall patches they name where the part is shown.
pub(crate) fn opened(mesh: &Mesh, table: &mut Table, next_id: &mut u64) {
    let Some(model) = &mesh.step else { return };
    let Some(file) = &model.flow_file else { return };
    let used = model.taken.is_some();
    let brep = model.taken.as_ref().map_or(&model.brep, |t| &t.part);
    let Ok(part) = Part::new(brep, Some(&file.source.part)) else {
        return;
    };
    let check = Check::of(file, &part);
    if !used {
        put_walls(table, model, &file.walls, next_id);
    }
    table.flow = Some(Arc::new(Flow {
        file: (**file).clone(),
        used,
        check: Arc::new(check),
    }));
}

/// Give the CAD faces of `walls` patches of their own in `table`, the
/// facets of the part `model`.
fn put_walls(table: &mut Table, model: &StepModel, walls: &[NamedWall], next_id: &mut u64) {
    let mut of = (*table.facet_patch).clone();
    for w in walls {
        let k = table
            .patches
            .iter()
            .position(|p| p.name == w.name)
            .unwrap_or_else(|| {
                table.patches.push(patch(&w.name, patch_role(w.role)));
                table.ids.push(*next_id);
                *next_id += 1;
                table.patches.len() - 1
            });
        table.patches[k].role = patch_role(w.role);
        for (p, f) in of.iter_mut().zip(&model.facet_face) {
            if w.faces.contains(&(*f as usize)) {
                *p = k as u32;
            }
        }
    }
    table.facet_patch = Arc::new(of);
    table.drop_empty();
}

/// The choices of `table` with the names, roles and wall patches it gives
/// the faces of `model` now.
fn choices(table: &Table, facets: &Facets, model: &StepModel) -> Option<FlowFile> {
    let mut file = table.flow.as_ref()?.file.clone();
    file.resolution = model.resolution;
    let of_face = crate::step::patch_of_faces(table, &facets.areas, model);
    let mut walls: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    match &model.taken {
        Some(t) => {
            let mut ends = BTreeSet::new();
            for (f, s) in t.source.iter().enumerate() {
                let Some(k) = of_face[f] else { continue };
                if let Source::Cap(i) = *s {
                    let p = &table.patches[k as usize];
                    let o = &mut file.openings[i].opening;
                    o.name.clone_from(&p.name);
                    o.role = flow_role(p.role).unwrap_or(o.role);
                    ends.insert(k);
                }
            }
            for (f, s) in t.source.iter().enumerate() {
                if let (Source::Cad(c), Some(k)) = (*s, of_face[f])
                    && !ends.contains(&k)
                    && table.patches[k as usize].name != WALL
                {
                    walls.entry(k).or_default().push(c);
                }
            }
        }
        None => {
            for (f, k) in of_face.iter().enumerate() {
                let Some(k) = *k else { continue };
                let name = &table.patches[k as usize].name;
                let plain = name == UNASSIGNED
                    || name == WALL
                    || model.body_patches.iter().any(|p| p.name == *name);
                let mine = (model.brep.faces.get(f))
                    .and_then(|x| model.brep.bodies.get(x.body))
                    .is_some_and(|b| b.name == file.source.part);
                if !plain && mine {
                    walls.entry(k).or_default().push(f);
                }
            }
        }
    }
    file.walls = walls
        .into_iter()
        .map(|(k, mut faces)| {
            faces.sort_unstable();
            let p = &table.patches[k as usize];
            NamedWall {
                name: p.name.clone(),
                role: flow_role(p.role).unwrap_or(Role::Wall),
                faces,
            }
        })
        .collect();
    Some(file)
}

/// Whether two sets of choices make the same model, names aside.
fn same_shape(a: &FlowFile, b: &FlowFile) -> bool {
    let shape = |f: &FlowFile| {
        let ends: Vec<_> = (f.openings.iter())
            .map(|m| {
                let o = &m.opening;
                (o.edges.clone(), o.out, o.extend)
            })
            .collect();
        let walls: Vec<_> = f.walls.iter().map(|w| w.faces.clone()).collect();
        (ends, walls, f.inside.clone(), f.source.part.clone())
    };
    a.resolution == b.resolution && shape(a) == shape(b)
}

/// Whether two files hold the same choices, whatever they say of the STEP
/// file.
fn same_choices(a: &FlowFile, b: &FlowFile) -> bool {
    a.resolution == b.resolution
        && a.inside == b.inside
        && a.openings == b.openings
        && a.walls == b.walls
        && a.source.part == b.source.part
}

impl crate::Session {
    /// The STEP file's own model, also while its flow space is shown.
    fn flow_brep(&self) -> Result<Arc<StepBrep>, MeshError> {
        let model = self.step_model().ok_or_else(|| {
            err(
                "FLOW001",
                "a flow space is taken out of a CAD part: open a STEP file (an STL and a surface file hold triangles, no CAD faces)",
            )
        })?;
        Ok(match &model.taken {
            Some(t) => t.part.clone(),
            None => model.brep.clone(),
        })
    }

    /// The part `name` ready to look for openings; without a name the one
    /// chosen, else the only solid there is (FLOW001 without one).
    pub fn flow_part(&mut self, name: Option<&str>) -> Result<Arc<Ready>, MeshError> {
        let model = self.flow_brep()?;
        let chosen = self
            .flow_choices()
            .map(|f| f.source.part.clone())
            .filter(|n| !n.is_empty());
        let name = name.map(str::to_string).or(chosen);
        if let Some(r) = &self.flow_ready
            && Arc::ptr_eq(&r.model, &model)
            && name.as_ref().is_none_or(|n| *n == r.name)
        {
            return Ok(r.clone());
        }
        let part = Part::new(&model, name.as_deref()).map_err(|e| err("FLOW001", e))?;
        let ready = Arc::new(Ready {
            name: part.name().to_string(),
            model,
            part: PartBox(part),
            found: OnceLock::new(),
        });
        self.flow_ready = Some(ready.clone());
        Ok(ready)
    }

    fn flow_choices(&self) -> Option<&FlowFile> {
        match &self.patches {
            Some(e) => e.table.flow.as_ref().map(|f| &f.file),
            None => self.step_model()?.flow_file.as_deref(),
        }
    }

    /// The choices with the names, roles and wall patches of now, as
    /// `flow.save` writes them; `None` while nothing is marked.
    pub fn flow_file(&self) -> Option<FlowFile> {
        let model = self.step_model()?;
        let (table, facets) = self.patch_table()?;
        choices(&table, &facets, model)
    }

    /// The choices to work on: those there are, or none yet for `part`.
    fn flow_or_new(&mut self, part: Option<&str>) -> Result<(FlowFile, Arc<Ready>), MeshError> {
        let ready = self.flow_part(part)?;
        let now = self.flow_file();
        let file = match now {
            Some(f) if f.source.part == ready.name => f,
            now => FlowFile {
                source: SourceFile {
                    file: self.step_file_name(),
                    part: ready.name.clone(),
                    blake3: String::new(),
                },
                resolution: self.step_model().map(|m| m.resolution).unwrap_or_default(),
                walls: now.map(|f| f.walls).unwrap_or_default(),
                ..FlowFile::default()
            },
        };
        Ok((file, ready))
    }

    fn step_file_name(&self) -> String {
        self.mesh
            .as_ref()
            .and_then(|m| m.mesh.metadata.get("step_name").cloned())
            .unwrap_or_default()
    }

    /// The STEP file that is open, also through a flow space file.
    pub fn step_path(&self) -> Option<PathBuf> {
        let m = self.mesh.as_ref().filter(|m| m.mesh.step.is_some())?;
        Some(if is_flow_space(&m.path) {
            m.path.with_file_name(self.step_file_name())
        } else {
            m.path.clone()
        })
    }

    /// The flow space is shown, not the part.
    pub fn flow_used(&self) -> bool {
        self.step_model().is_some_and(|m| m.taken.is_some())
    }

    // ---- pointing ----------------------------------------------------------

    /// The CAD edge of the part nearest the view point `ndc`, within
    /// `reach_px`, that is not behind anything, with the point on it.
    pub fn cad_edge_at(&self, ndc: [f64; 2], reach_px: f64) -> Option<(usize, [f64; 3])> {
        use glam::{DVec2, DVec3};
        let m = self.mesh.as_ref()?;
        let model = m.mesh.step.as_ref()?;
        let aspect = self.aspect();
        let project = (self.camera).projector(m.surface.origin, m.surface.radius, aspect);
        let half = DVec2::new(self.viewport[0].max(1.0), self.viewport[1].max(1.0)) * 0.5;
        let px = |p: [f64; 3]| project(p).map(|q| (DVec2::from(q) - DVec2::from(ndc)) * half);
        let mut near: Vec<(f64, usize, DVec3)> = Vec::new();
        for (e, line) in model.edge_lines.iter().enumerate() {
            let mut best: Option<(f64, DVec3)> = None;
            let mut before: Option<(DVec2, DVec3)> = None;
            for &p in line {
                let here = px(p).map(|q| (q, DVec3::from(p)));
                if let (Some((a, pa)), Some((b, pb))) = (before, here) {
                    let d: DVec2 = b - a;
                    let t = if d.length_squared() > 0.0 {
                        (-a.dot(d) / d.length_squared()).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let off = (a + d * t).length();
                    if off <= reach_px && best.is_none_or(|x| off < x.0) {
                        best = Some((off, pa + (pb - pa) * t));
                    }
                }
                before = here;
            }
            if let Some((off, p)) = best {
                near.push((off, e, p));
            }
        }
        near.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let slack = 2e-3 * m.surface.radius;
        near.into_iter()
            .find(|(_, _, p)| {
                let q = p.to_array();
                if self.display.clips.iter().any(|c| c.enabled && !c.keeps(q)) {
                    return false;
                }
                let Some(at) = project(q) else { return false };
                let (from, dir) = self.camera.ray(at, aspect);
                crate::pick::pick(&m.surface, &self.camera, at, aspect).is_none_or(|h| {
                    (DVec3::from(h.point) - from).dot(dir) >= (*p - from).dot(dir) - slack
                })
            })
            .map(|(_, e, p)| (e, p.to_array()))
    }

    /// The CAD face of the shown model under a view point or nearest a
    /// point, and the point on it.
    pub fn cad_face_at(&self, at: &At) -> Result<(usize, Vec3), MeshError> {
        let nothing = || err("FLOW002", "no CAD face of the model is there");
        let m = self.mesh.as_ref().ok_or_else(nothing)?;
        let model = m.mesh.step.as_ref().ok_or_else(nothing)?;
        let (facet, p) = match at {
            At::Ndc(ndc) => {
                let hit = crate::pick::pick(&m.surface, &self.camera, *ndc, self.aspect())
                    .ok_or_else(nothing)?;
                let f = self
                    .seed_facet(crate::patches::Seed::Ndc(*ndc))
                    .map_err(|_| nothing())?;
                (f, hit.point)
            }
            At::Point(p) => (
                self.seed_facet(crate::patches::Seed::Point(*p))
                    .map_err(|e| err("FLOW002", e.message))?,
                *p,
            ),
            _ => return Err(nothing()),
        };
        let face = *model.facet_face.get(facet).ok_or_else(nothing)? as usize;
        Ok((face, Vec3::new(p[0], p[1], p[2])))
    }

    /// The body of the STEP file that CAD face or edge belongs to.
    fn part_with(&self, face: Option<usize>, edge: Option<usize>) -> Option<String> {
        let brep = self.flow_brep().ok()?;
        let solid = |f: usize| {
            let b = brep.bodies.get(brep.faces.get(f)?.body)?;
            b.solid.then(|| b.name.clone())
        };
        match (face, edge) {
            (Some(f), _) => solid(f),
            (_, Some(e)) => brep.edges.get(e)?.faces.iter().find_map(|&f| solid(f)),
            _ => None,
        }
    }

    /// The opening one means by pointing `at` (FS-10): the hole a CAD edge
    /// runs round, or the hole in an end face. FLOW002 where there is none.
    pub fn flow_pick(&mut self, at: &At) -> Result<Picked, MeshError> {
        let none = |e: String| err("FLOW002", e);
        let (mut edge, mut face, mut near) = (None, None, None);
        let mut edges = None;
        match at {
            At::Edge(e) => edge = Some(*e),
            At::Face(f) => face = Some(*f),
            At::Edges(list) => {
                edge = list.first().copied();
                edges = Some(list.clone());
            }
            At::Point(_) | At::Ndc(_) => {
                if let (At::Ndc(ndc), false) = (at, self.flow_used())
                    && let Some((e, _)) = self.cad_edge_at(*ndc, EDGE_REACH_PX)
                {
                    edge = Some(e);
                } else {
                    let (f, p) = self.cad_face_at(at)?;
                    near = Some(p);
                    match self.step_model().and_then(|m| m.taken.clone()) {
                        None => face = Some(f),
                        Some(t) => match t.source.get(f) {
                            Some(&Source::Cad(c)) => face = Some(c),
                            Some(&(Source::Cap(i) | Source::Duct(i))) => {
                                let file = self.flow_file().unwrap_or_default();
                                edges = file.openings.get(i).map(|m| m.opening.edges.clone());
                                edge = edges.as_ref().and_then(|e| e.first().copied());
                            }
                            None => {}
                        },
                    }
                }
            }
        }
        let marks = self.flow_file().unwrap_or_default();
        // marks belong to one part; pointing at another starts with it
        let there = self.part_with(face, edge);
        let ready = self.flow_part(there.as_deref().filter(|_| marks.openings.is_empty()))?;
        let part = &ready.part.0;
        let rim = match (&edges, edge, face) {
            (Some(list), _, _) => part.rim_of(list, None),
            (None, Some(e), _) => part.rim_at_edge(e),
            (None, None, Some(f)) => part.rim_at_face(f, near),
            _ => Err("nothing is there to mark".into()),
        }
        .map_err(none)?;
        let mine = rim.edges();
        let marked = marks.openings.iter().position(|m| m.opening.edges == mine);
        let found = (ready.openings().all.iter()).find(|f| f.rim.edges() == mine);
        let problem = if marked.is_some() {
            None
        } else if let Some(o) =
            (marks.openings.iter()).find(|m| m.opening.edges.iter().any(|e| mine.contains(e)))
        {
            Some(format!(
                "it shares a CAD edge with the opening {}",
                o.opening.name
            ))
        } else {
            let alone = Opening {
                name: "opening".into(),
                role: Role::Inlet,
                edges: mine,
                out: Some(rim.out),
                extend: 0.0,
            };
            match part.flow_space(&[alone], &[]) {
                Err(Refusal::Other(e)) => {
                    Some(e.trim_start_matches("opening \"opening\": ").to_string())
                }
                _ => None,
            }
        };
        Ok(Picked {
            part: ready.name.clone(),
            marked,
            rank: found.map(|f| f.rank),
            reason: found.map(|f| f.reason.clone()).unwrap_or_default(),
            cad_name: found.and_then(|f| f.named.clone()),
            problem,
            rim,
            edge,
            face,
        })
    }

    // ---- the changes ---------------------------------------------------------

    /// Mark the openings the part most likely has (Auto, FS-09): a name, a
    /// role and the reason each. Openings marked before are replaced.
    pub fn flow_propose(&mut self, part: Option<&str>) -> Result<(), MeshError> {
        let (mut file, ready) = self.flow_or_new(part)?;
        let found = ready.openings();
        let (openings, inside) = propose(&ready.part.0, found);
        if openings.is_empty() {
            return Err(err(
                "FLOW002",
                if found.all.is_empty() {
                    format!(
                        "no hole leads into the part {}: it may be the flow space itself, then no opening is needed",
                        ready.name
                    )
                } else {
                    format!(
                        "no likely opening in the part {}, {} less likely ones: mark those you want (flow.find lists them)",
                        ready.name,
                        found.all.len()
                    )
                },
            ));
        }
        file.openings = openings;
        file.inside = inside;
        let used = self.flow_used();
        self.set_flow("flow.propose", file, used, false)
    }

    /// Mark the opening one points `at`. Without a name and a role it
    /// takes those the CAD file has for it, else the first is the inlet and
    /// the others are outlets. Its place in the list.
    pub fn flow_mark(
        &mut self,
        at: &At,
        name: Option<&str>,
        role: Option<Role>,
        extend: f64,
    ) -> Result<usize, MeshError> {
        let picked = self.flow_pick(at)?;
        let (mut file, _) = self.flow_or_new(Some(&picked.part))?;
        if let Some(k) = picked.marked {
            return Err(err(
                "FLOW003",
                format!(
                    "this opening is marked already, as {}",
                    file.openings[k].opening.name
                ),
            ));
        }
        if let Some(e) = picked.problem {
            return Err(err("FLOW002", e));
        }
        let by_name = |n: &str| murmel_mesh::flow_space::flow_role(PatchRole::guess(n));
        let has_inlet = (file.openings.iter()).any(|m| m.opening.role == Role::Inlet);
        let role = role
            .or_else(|| name.and_then(by_name))
            .or_else(|| picked.cad_name.as_deref().and_then(by_name))
            .unwrap_or(if has_inlet { Role::Outlet } else { Role::Inlet });
        let name = match name {
            Some(n) => n.to_string(),
            None => {
                let base = match (&picked.cad_name, role) {
                    (Some(n), _) => clean_name(n),
                    (None, Role::Wall) => "closed".into(),
                    (None, r) => r.name().into(),
                };
                let taken = names(&file);
                free_name(&base, |n| taken.contains(n))
            }
        };
        let opening = Opening {
            name,
            role,
            edges: Vec::new(),
            out: None,
            extend,
        };
        file.openings
            .push(Marked::new(opening, &picked.rim, picked.reason));
        let at = file.openings.len() - 1;
        let used = self.flow_used();
        self.set_flow("flow.mark", file, used, true)?;
        Ok(at)
    }

    /// Change the name, the role, the duct or the direction of the opening
    /// called `name`.
    pub fn flow_edit(&mut self, name: &str, edit: &Edit) -> Result<(), MeshError> {
        let mut file = self.flow_file().unwrap_or_default();
        let k = opening_named(&file, name)?;
        let o = &mut file.openings[k].opening;
        if let Some(n) = &edit.name {
            o.name.clone_from(n);
        }
        if let Some(r) = edit.role {
            o.role = r;
        }
        if let Some(x) = edit.extend {
            o.extend = x;
        }
        if edit.flip {
            o.out = o.out.map(|v| v * -1.0);
        }
        let used = self.flow_used();
        self.set_flow("flow.edit", file, used, true)
    }

    /// Take the marks of the openings `which` away, all without a list.
    pub fn flow_remove(&mut self, which: Option<&[String]>) -> Result<usize, MeshError> {
        let mut file = self.flow_file().unwrap_or_default();
        let before = file.openings.len();
        match which {
            None => file.openings.clear(),
            Some(list) => {
                for n in list {
                    let k = opening_named(&file, n)?;
                    file.openings.remove(k);
                }
            }
        }
        if file.openings.is_empty() {
            file.inside.clear();
        }
        let gone = before - file.openings.len();
        if gone == 0 {
            return Err(err("FLOW002", "no opening is marked"));
        }
        let used = self.flow_used();
        self.set_flow("flow.remove", file, used, false)?;
        Ok(gone)
    }

    /// Say which CAD faces the fluid touches (FS-11): `faces` whole, or the
    /// face one points `at`, taken in or, when it was named, out again.
    pub fn flow_inside(
        &mut self,
        faces: Option<Vec<usize>>,
        at: Option<&At>,
    ) -> Result<(), MeshError> {
        let (mut file, ready) = self.flow_or_new(None)?;
        if let Some(mut f) = faces {
            f.sort_unstable();
            f.dedup();
            file.inside = f;
        }
        if let Some(at) = at {
            let face = match at {
                At::Face(f) => *f,
                At::Point(_) | At::Ndc(_) => {
                    let (f, _) = self.cad_face_at(at)?;
                    match self.step_model().and_then(|m| m.taken.clone()) {
                        None => f,
                        Some(t) => match t.source.get(f) {
                            Some(&Source::Cad(c)) => c,
                            _ => return Err(err("FLOW002", "that is a cap, no wall of the part")),
                        },
                    }
                }
                At::Edge(_) | At::Edges(_) => {
                    return Err(err(
                        "FLOW002",
                        "name a CAD face the fluid touches, not an edge",
                    ));
                }
            };
            match file.inside.iter().position(|&f| f == face) {
                Some(k) => {
                    file.inside.remove(k);
                }
                None => file.inside.push(face),
            }
        }
        if let Some(f) = (file.inside.iter()).find(|f| !ready.part.0.faces().contains(f)) {
            return Err(err(
                "FLOW002",
                format!("CAD face {f} does not belong to the part {}", ready.name),
            ));
        }
        let used = self.flow_used();
        self.set_flow("flow.inside", file, used, false)
    }

    /// Show the flow space the choices make and go on with it, or the part
    /// again. FLOW004 while they make none.
    pub fn flow_use(&mut self, on: bool) -> Result<(), MeshError> {
        let Some(file) = self.flow_file().filter(|f| !f.openings.is_empty()) else {
            return Err(err(
                "FLOW004",
                "no opening is marked: the flow space is found from its openings",
            ));
        };
        if on == self.flow_used() {
            return Ok(());
        }
        if on
            && let Some(p) = (self.patches.as_ref())
                .and_then(|e| e.table.flow.as_ref())
                .and_then(|f| f.check.problem.as_ref())
        {
            return Err(err("FLOW004", p.message.clone()));
        }
        self.set_flow("flow.use", file, on, false)
    }

    /// Take the choices of a flow space file of the open STEP file, with
    /// its resolution, and show the flow space where they make one.
    pub fn flow_take(&mut self, file: FlowFile, used: bool) -> Result<(), MeshError> {
        self.set_flow("flow.load", file, used, false)
    }

    /// Read the flow space file at `path` for the open STEP file.
    pub fn flow_load(&mut self, path: &Path) -> Result<(), MeshError> {
        let refused = |e: String| err("FLOW005", e);
        let text = std::fs::read_to_string(path)
            .map_err(|e| refused(format!("{} cannot be read: {e}", path.display())))?;
        let file = FlowFile::read(&text).map_err(refused)?;
        file.source.check(&self.step_bytes()?).map_err(refused)?;
        self.flow_take(file.clone(), true)?;
        if let Some(e) = &mut self.patches {
            e.flow_saved = Some((path.to_path_buf(), file));
        }
        Ok(())
    }

    /// The choices as a session keeps them; `None` while nothing is
    /// marked.
    pub fn flow_kept(&self) -> Option<crate::session_file::FlowRef> {
        let file = self.flow_file()?;
        Some(crate::session_file::FlowRef {
            choices: file.write(),
            used: self.flow_used(),
        })
    }

    /// Put the choices a session kept back, as the state its undo steps
    /// start from.
    pub fn flow_restore(&mut self, kept: &crate::session_file::FlowRef) -> Result<(), MeshError> {
        let file = FlowFile::read(&kept.choices).map_err(|e| err("FLOW005", e))?;
        self.flow_take(file, kept.used)?;
        self.patch_editor()?.forget_steps();
        Ok(())
    }

    /// The bytes of the open STEP file, checked to be those it was read
    /// from.
    fn step_bytes(&self) -> Result<Vec<u8>, MeshError> {
        let path = self
            .step_path()
            .ok_or_else(|| err("FLOW001", "no STEP file is open"))?;
        let bytes = std::fs::read(&path)
            .map_err(|e| err("FLOW005", format!("{} cannot be read: {e}", path.display())))?;
        let read = (self.mesh.as_ref()).and_then(|m| m.mesh.metadata.get("step_sha256"));
        if read.is_some_and(|sha| *sha != FileHash::Sha256.of_bytes(&bytes)) {
            return Err(err(
                "FLOW005",
                format!(
                    "{} changed since it was opened, so its CAD faces and edges may have other numbers: open it again",
                    path.display()
                ),
            ));
        }
        Ok(bytes)
    }

    /// Where `flow.save` writes unless told: the file read or written last,
    /// else the STEP file's name with `.flow.toml`, beside it.
    pub fn flow_path(&self) -> Option<PathBuf> {
        if let Some((p, _)) = self.flow_saved() {
            return Some(p);
        }
        let step = self.step_path()?;
        let name = step.file_name()?.to_string_lossy().into_owned();
        Some(step.with_file_name(file_name_for(&name)))
    }

    fn flow_saved(&self) -> Option<(PathBuf, FlowFile)> {
        if let Some(e) = &self.patches {
            return e.flow_saved.clone();
        }
        let m = self.mesh.as_ref()?;
        let file = m.mesh.step.as_ref()?.flow_file.as_ref()?;
        Some((m.path.clone(), (**file).clone()))
    }

    /// Write the choices as the flow space file KoflCraft meshes from, to
    /// `path`, else beside the STEP file. A file that is there and was not
    /// read or written here is only replaced with `overwrite` (FLOW005).
    pub fn flow_save(
        &mut self,
        path: Option<&Path>,
        overwrite: bool,
    ) -> Result<PathBuf, MeshError> {
        let refused = |e: String| err("FLOW005", e);
        let Some(mut file) = self.flow_file().filter(|f| !f.openings.is_empty()) else {
            return Err(err(
                "FLOW004",
                "no opening is marked: there is nothing to save",
            ));
        };
        let path = path
            .map(Path::to_path_buf)
            .or_else(|| self.flow_path())
            .ok_or_else(|| refused("no STEP file is open".into()))?;
        if !is_flow_space(&path) {
            return Err(refused(format!(
                "{} must end in .flow.toml: KoflCraft knows the file by that",
                path.display()
            )));
        }
        let folder = |p: &Path| {
            let dir = p.parent().filter(|d| !d.as_os_str().is_empty());
            dir.unwrap_or(Path::new(".")).canonicalize().ok()
        };
        let step = self.step_path().unwrap_or_default();
        if folder(&path) != folder(&step) {
            return Err(refused(format!(
                "a flow space file lies beside the STEP file it names: save it in the folder of {}",
                step.display()
            )));
        }
        let mine = self.flow_saved().is_some_and(|(p, _)| p == path);
        if path.exists() && !mine && !overwrite {
            return Err(refused(format!(
                "{} is there already and was not written here: give overwrite to replace it, or another path",
                path.display()
            )));
        }
        let bytes = self.step_bytes()?;
        let name = step.file_name().map(|n| n.to_string_lossy().into_owned());
        file.source = SourceFile::of(&name.unwrap_or_default(), &bytes, &file.source.part);
        // what KoflCraft will read must be what is meant here
        let text = file.write();
        FlowFile::read(&text).map_err(refused)?;
        std::fs::write(&path, text)
            .map_err(|e| refused(format!("{} cannot be written: {e}", path.display())))?;
        self.patch_editor()?.flow_saved = Some((path.clone(), file));
        self.file_written(&path);
        Ok(path)
    }

    /// Make `file` the choices, as one undo step, and the model what they
    /// make: the flow space with `used`, else the part. With `strict` a
    /// choice that can be no opening is refused (FLOW003) and nothing
    /// changes; one that leaves the space open is kept, and the part shown.
    fn set_flow(
        &mut self,
        tool: &'static str,
        file: FlowFile,
        used: bool,
        strict: bool,
    ) -> Result<(), MeshError> {
        for m in &file.openings {
            check_name(&m.opening.name).map_err(|e| err("FLOW003", e.message))?;
        }
        let ready = self.flow_part(Some(&file.source.part))?;
        let check = Check::of(&file, &ready.part.0);
        if strict
            && let Some(p) = &check.problem
            && !p.is_leak()
        {
            return Err(err("FLOW003", p.message.clone()));
        }
        let used = used && check.closed();
        let shown = self.flow_used();
        let Some(model) = self.step_model().cloned() else {
            return Err(err("FLOW001", "no STEP file is open"));
        };
        let old_mesh = match &self.mesh {
            Some(m) => m.mesh.clone(),
            None => return Err(err("FLOW001", "no STEP file is open")),
        };
        let editor = self.patch_editor()?;
        let old = editor.table.clone();
        let was = choices(&old, &editor.facets, &model);
        let empty = file.openings.is_empty() && file.inside.is_empty();
        let flow = (!empty).then(|| {
            Arc::new(Flow {
                file: file.clone(),
                used,
                check: Arc::new(check.clone()),
            })
        });
        // The same model: only names, roles or marks change.
        let same_model = if used {
            shown && was.as_ref().is_some_and(|w| same_shape(w, &file))
        } else {
            !shown && file.resolution == model.resolution
        };
        if same_model {
            let mut table = Table {
                flow,
                ..old.clone()
            };
            if used && let Some(was) = &was {
                rename(&mut table, was, &file);
            }
            if !used && was.as_ref().is_some_and(|w| w.walls != file.walls) {
                let mut id = editor.id();
                put_walls(&mut table, &model, &file.walls, &mut id);
            }
            editor.commit(tool, table);
            self.show_patches(&old);
            return Ok(());
        }
        let mesh = match &check.domain {
            Some(d) if used => {
                murmel_mesh::flow_space::take(&old_mesh, (**d).clone(), file.resolution)?
            }
            _ => murmel_mesh::flow_space::part_again(&old_mesh, file.resolution)?,
        };
        let mut table = Table {
            patches: mesh.patches.clone(),
            ids: Vec::new(),
            facet_patch: Arc::new(mesh.boundary_patch.clone()),
            features: old.features.clone(),
            flow,
        };
        // a patch of the same name keeps its id, so its colour stays
        table.ids = (mesh.patches.iter())
            .map(|p| {
                let k = old.patches.iter().position(|o| o.name == p.name);
                k.map_or_else(|| editor.id(), |k| old.ids[k])
            })
            .collect();
        if !used && let Some(new) = &mesh.step {
            let mut id = editor.id();
            put_walls(&mut table, new, &file.walls, &mut id);
        }
        self.swap_facets(tool, mesh, table, &model)?;
        Ok(())
    }

    // ---- the facts -------------------------------------------------------------

    /// Every opening of the part with how likely it is and why, the likely
    /// ones first (FS-09), and the part's name.
    pub fn flow_found(
        &mut self,
        part: Option<&str>,
    ) -> Result<(String, Vec<FoundFacts>), MeshError> {
        let ready = self.flow_part(part)?;
        let marks = self.flow_file().unwrap_or_default();
        let same = marks.source.part == ready.name;
        let all = (ready.openings().all.iter())
            .map(|f| {
                let rim = RimFacts::from(&f.rim);
                let marked = (marks.openings.iter())
                    .find(|m| same && m.opening.edges == rim.edges)
                    .map(|m| m.opening.name.clone());
                FoundFacts {
                    rim,
                    rank: f.rank,
                    reason: f.reason.clone(),
                    cad_name: f.named.clone(),
                    end_face: f.face,
                    space: f.space,
                    marked,
                }
            })
            .collect();
        Ok((ready.name.clone(), all))
    }

    /// [`Self::flow_pick`] in plain numbers.
    pub fn flow_at(&mut self, at: &At) -> Result<PickedFacts, MeshError> {
        let p = self.flow_pick(at)?;
        let marks = self.flow_file().unwrap_or_default();
        Ok(PickedFacts {
            part: p.part,
            rim: RimFacts::from(&p.rim),
            edge: p.edge,
            face: p.face,
            marked: p
                .marked
                .and_then(|k| marks.openings.get(k))
                .map(|m| m.opening.name.clone()),
            rank: p.rank,
            reason: p.reason,
            cad_name: p.cad_name,
            problem: p.problem,
        })
    }

    /// What the panel and `flow.status` say; `None` without a STEP file.
    pub fn flow_facts(&self) -> Option<FlowFacts> {
        let model = self.step_model()?;
        let brep = model.taken.as_ref().map_or(&model.brep, |t| &t.part);
        let parts: Vec<String> = solids(brep).into_iter().map(str::to_string).collect();
        let (table, facets) = self.patch_table()?;
        let saved = self.flow_saved();
        let path = saved.as_ref().map(|s| s.0.clone());
        let (Some(flow), Some(file)) = (&table.flow, choices(&table, &facets, model)) else {
            return Some(FlowFacts {
                part: (parts.len() == 1).then(|| parts[0].clone()),
                parts,
                file: SavedFacts {
                    unsaved_changes: path.is_some(),
                    path,
                },
                ..FlowFacts::default()
            });
        };
        let name = |i: usize| {
            file.openings
                .get(i)
                .map_or_else(String::new, |m| m.opening.name.clone())
        };
        let check = &flow.check;
        Some(FlowFacts {
            parts,
            part: Some(file.source.part.clone()),
            openings: (file.openings.iter())
                .map(|m| OpeningFacts {
                    name: m.opening.name.clone(),
                    role: m.opening.role,
                    extend: m.opening.extend,
                    rim: RimFacts {
                        edges: m.opening.edges.clone(),
                        centre: m.centre.map_or([0.0; 3], xyz),
                        out: m.opening.out.map_or([0.0; 3], xyz),
                        diameter: m.diameter.unwrap_or(0.0),
                    },
                    note: m.note.clone(),
                })
                .collect(),
            inside: file.inside.clone(),
            closed: check.closed(),
            spaces: (check.spaces.iter())
                .map(|s| SpaceFacts {
                    openings: s.openings.iter().map(|&i| name(i)).collect(),
                    cad_faces: s.faces.clone(),
                    volume: s.volume,
                })
                .collect(),
            problem: check.problem.as_ref().map(|p| ProblemFacts {
                message: p.message.clone(),
                holes: p.holes.iter().map(RimFacts::from).collect(),
                at: p.at.map(xyz),
                cad_faces: p.path.clone(),
            }),
            used: flow.used,
            file: SavedFacts {
                unsaved_changes: saved.is_none_or(|(_, f)| !same_choices(&f, &file)),
                path,
            },
        })
    }
}

/// The names the file uses, those of the walls of ducts too.
fn names(file: &FlowFile) -> BTreeSet<String> {
    let openings = file.openings.iter().map(|m| m.opening.name.clone());
    let ducts = (file.openings.iter())
        .filter(|m| m.opening.extend > 0.0)
        .map(|m| duct_name(&m.opening.name));
    let walls = file.walls.iter().map(|w| w.name.clone());
    openings
        .chain(ducts)
        .chain(walls)
        .chain([WALL.to_string()])
        .collect()
}

fn opening_named(file: &FlowFile, name: &str) -> Result<usize, MeshError> {
    file.openings
        .iter()
        .position(|m| m.opening.name == name)
        .ok_or_else(|| {
            let all: Vec<&str> = (file.openings.iter())
                .map(|m| m.opening.name.as_str())
                .collect();
            err(
                "FLOW002",
                if all.is_empty() {
                    format!("no opening is marked, so none is named {name}")
                } else {
                    format!("no opening is named {name}; there are {}", all.join(", "))
                },
            )
        })
}

/// The names and roles of `to` on the patches of `table`, which has those
/// of `from`.
fn rename(table: &mut Table, from: &FlowFile, to: &FlowFile) {
    let mut changes: Vec<(usize, String, PatchRole)> = Vec::new();
    for (a, b) in from.openings.iter().zip(&to.openings) {
        let (a, b) = (&a.opening, &b.opening);
        let at = |n: &str| table.patches.iter().position(|p| p.name == n);
        if let Some(k) = at(&a.name) {
            changes.push((k, b.name.clone(), patch_role(b.role)));
        }
        if let Some(k) = at(&duct_name(&a.name)).filter(|_| a.extend > 0.0) {
            changes.push((k, duct_name(&b.name), table.patches[k].role));
        }
    }
    for (k, name, role) in changes {
        table.patches[k].name = name;
        table.patches[k].role = role;
    }
}
