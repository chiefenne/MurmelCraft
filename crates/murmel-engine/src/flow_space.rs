//! The flow space of the open CAD parts (requirements FS-09 to FS-16, FS-18):
//! the parts taken together, the openings one marks, the extension in front
//! of each, the wall the fluid touches, the gaps between the parts, and the
//! model they make.
//!
//! What an opening is, which are likely, and how the space behind them is
//! closed is KoflCraft's crate `mesh-flow`
//! ([`murmel_mesh::flow_space`]). The choices ([`Flow`]) lie in the patch
//! editor's table, so marking, the patches and the feature lines have one
//! undo history. They name CAD faces and edges of the STEP file, never
//! triangles, and hold at every resolution.
//!
//! Parts that touch are one from there on, so several fluids stay apart
//! where the metal between them is tight: each space has a name and can be
//! taken or left. A gap between two parts is listed and closed or kept by
//! the person (FS-15); what the parts are made of is kept with them (FS-16).
//!
//! The model shows either the part, with its openings to mark, or the flow
//! space ([`Flow::used`]), which every later step works on as on any other
//! surface model. Names, roles and wall patches given to it in the Patches
//! step belong to the choices too ([`crate::Session::flow_file`]) and go
//! into the file KoflCraft meshes from.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use mesh_step::measure::measures;
use mesh_step::step::StepBrep;
use murmel_mesh::flow_space::{
    Domain, FlowFile, Gap, GapChoice, GapState, Kind, Marked, NamedWall, Opening, Openings, Part,
    PartBox, Rank, Refusal, Rim, Role, Solid, Source, SourceFile, Vec3, WALL, clean_name, complete,
    duct_name, file_name_for, flow_role, free_name, gaps, is_flow_space, patch_role, propose,
    shown_solids, solid_parts, solids, wall_name,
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
    /// The parts they are taken out of.
    ready: Arc<Ready>,
}

impl PartialEq for Flow {
    fn eq(&self, other: &Self) -> bool {
        self.used == other.used && self.file == other.file
    }
}

/// What the choices make of the parts.
#[derive(Clone, Debug, Default)]
pub struct Check {
    /// The closed spaces, in the order of their first opening.
    pub spaces: Vec<Space>,
    pub problem: Option<Problem>,
    /// The gaps between the parts, as the choices leave them.
    pub gaps: Vec<GapFacts>,
    /// The lines round the openings where a CAD edge can be cut.
    lines: Vec<Vec<Vec<[f64; 3]>>>,
    /// The spaces that are taken, ready to be the model.
    domain: Option<Arc<Domain>>,
}

/// A closed flow space.
#[derive(Clone, Debug)]
pub struct Space {
    pub name: String,
    /// Whether it is one of those the model shows and a file keeps.
    pub taken: bool,
    /// Its openings, by their place in the list.
    pub openings: Vec<usize>,
    /// The CAD faces of the parts it touches.
    pub faces: Vec<usize>,
    /// Its volume on the exact faces (m³).
    pub volume: Volume,
}

/// The volume of a space on its exact faces. Free-form faces take seconds,
/// so a thread of its own works it out.
#[derive(Clone, Debug, Default)]
pub struct Volume(Arc<OnceLock<f64>>);

impl Volume {
    fn of(brep: StepBrep, faces: Vec<usize>) -> Volume {
        let v = Volume::default();
        let cell = v.0.clone();
        std::thread::spawn(move || {
            // whoever waits must get an answer
            let volume = std::panic::catch_unwind(|| measures(&brep, &faces));
            cell.get_or_init(|| match volume {
                Ok(Ok(m)) => m.volume,
                _ => 0.0,
            });
        });
        v
    }

    /// The volume (m³), once it is known.
    pub fn now(&self) -> Option<f64> {
        self.0.get().copied()
    }

    /// The volume (m³), waited for.
    pub fn get(&self) -> f64 {
        *self.0.wait()
    }
}

/// Why the choices make no flow space.
#[derive(Clone, Debug, PartialEq)]
pub struct Problem {
    pub message: String,
    /// The holes that are open and not marked, the widest first.
    pub holes: Vec<Hole>,
    /// Where one gets outside, or from one space into another.
    pub at: Option<Vec3>,
    /// The CAD faces on the way there.
    pub path: Vec<usize>,
    /// The gap between two parts the way runs through, by its place in the
    /// list.
    pub gap: Option<usize>,
}

/// A hole that is open, with the lines round it.
pub type Hole = RimFacts;

impl Problem {
    /// Whether only something is left open, which further marks close.
    fn is_leak(&self) -> bool {
        self.at.is_some()
    }
}

impl Check {
    fn of(file: &FlowFile, ready: &Ready) -> Check {
        let part = &ready.part.0;
        let mut check = Check {
            gaps: (part.gaps().iter())
                .map(|g| GapFacts::of(g, choice_of(file, g)))
                .collect(),
            ..Check::default()
        };
        if file.openings.is_empty() {
            return check;
        }
        if ready.names().len() > 1 {
            check.lines = (file.openings.iter())
                .map(|m| {
                    let o = &m.opening;
                    (part.rim_of(&o.edges, o.out, o.centre))
                        .map_or_else(|_| Vec::new(), |rim| ready.rim(&rim).lines)
                })
                .collect();
        }
        // every space there is; then those that are taken
        let every = FlowFile {
            keep: Vec::new(),
            ..file.clone()
        };
        let made = every.domain_of(part).and_then(|all| {
            let taken = match &file.keep[..] {
                [] => all.clone(),
                _ => file.domain_of(part)?,
            };
            Ok((all, taken))
        });
        match made {
            Ok((all, taken)) => {
                for &g in &all.gaps {
                    if let Some(g) = check.gaps.get_mut(g) {
                        g.wet = true;
                    }
                }
                check.spaces = ready.spaces(&all, file);
                check.domain = Some(Arc::new(taken));
            }
            Err(e) => {
                let message = e.to_string();
                let (holes, at, path, gap) = match e {
                    Refusal::Leak(l) => (
                        l.holes.iter().map(|r| ready.rim(r)).collect(),
                        Some(l.at),
                        l.path,
                        l.gap,
                    ),
                    Refusal::Mixed(m) => (Vec::new(), Some(m.at), m.path, m.gap),
                    Refusal::Other(_) => (Vec::new(), None, Vec::new(), None),
                };
                if let Some(g) = gap.and_then(|g| check.gaps.get_mut(g)) {
                    g.wet = true;
                }
                check.problem = Some(Problem {
                    message,
                    holes,
                    at,
                    path,
                    gap,
                });
            }
        }
        check
    }

    /// Whether every opening leads into a closed space.
    pub fn closed(&self) -> bool {
        self.domain.is_some()
    }
}

/// What the choices say of a gap.
fn choice_of(file: &FlowFile, gap: &Gap) -> GapState {
    let far = |c: &GapChoice| c.centre.map_or(0.0, |p| (gap.centre - p).length());
    (file.gaps.iter())
        .filter(|c| c.parts == gap.parts && c.faces == gap.faces)
        .min_by(|a, b| far(a).total_cmp(&far(b)))
        .map_or(GapState::Ask, |c| c.state)
}

/// The parts joined and ready to look for openings, kept while their STEP
/// file is open.
#[derive(Debug)]
pub struct Ready {
    model: Arc<StepBrep>,
    gap_limit: Option<f64>,
    pub part: Arc<PartBox>,
    found: OnceLock<Openings>,
    /// The volumes worked out so far, by what the space is made of.
    volumes: Arc<Mutex<HashMap<String, Volume>>>,
}

impl Ready {
    fn of(model: Arc<StepBrep>, gap_limit: Option<f64>, part: Arc<PartBox>) -> Self {
        Ready {
            model,
            gap_limit,
            part,
            found: OnceLock::new(),
            volumes: Arc::default(),
        }
    }

    /// Whether these are the parts `file` takes together, whatever is done
    /// with the gaps between them.
    fn fits(&self, model: &Arc<StepBrep>, file: &FlowFile) -> bool {
        let asked: BTreeSet<&str> = if file.source.parts.is_empty() {
            shown_solids(model).into_iter().collect()
        } else {
            file.source.parts.iter().map(String::as_str).collect()
        };
        Arc::ptr_eq(&self.model, model)
            && self.gap_limit == file.gap_limit
            && self
                .names()
                .iter()
                .map(String::as_str)
                .collect::<BTreeSet<_>>()
                == asked
    }

    /// The openings of the parts, looked for the first time they are asked.
    pub fn openings(&self) -> &Openings {
        self.found.get_or_init(|| self.part.0.openings())
    }

    /// The names of the parts taken together, in the order of the file.
    pub fn names(&self) -> &[String] {
        self.part.0.names()
    }

    /// A rim in plain numbers, with its lines where a CAD edge can be cut.
    fn rim(&self, rim: &Rim) -> RimFacts {
        let mut r = RimFacts::from(rim);
        if self.names().len() > 1 {
            r.lines = (self.part.0.lines(rim).into_iter())
                .map(|l| l.into_iter().map(xyz).collect())
                .collect();
        }
        r
    }

    fn spaces(&self, d: &Domain, file: &FlowFile) -> Vec<Space> {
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
                faces.dedup();
                Space {
                    name: body.name.clone(),
                    taken: file.keep.is_empty() || file.keep.contains(&body.name),
                    openings: openings.clone(),
                    volume: self.volume(d, &body.faces, openings, file),
                    faces,
                }
            })
            .collect()
    }

    /// The volume of the body with the faces `faces`: a new name or role
    /// does not work it out again.
    fn volume(&self, d: &Domain, faces: &[usize], openings: &[usize], file: &FlowFile) -> Volume {
        let ends: Vec<_> = (openings.iter())
            .map(|&i| {
                let o = &file.openings[i].opening;
                (&o.edges, o.out, o.extend, o.centre)
            })
            .collect();
        let walls: Vec<_> = (faces.iter())
            .filter_map(|&f| match d.space.source[f] {
                Source::Cad(c) => Some((c, true)),
                Source::Gap(g) => Some((g, false)),
                Source::Cap(_) | Source::Duct(_) => None,
            })
            .collect();
        let filled: Vec<bool> = self.part.0.gaps().iter().map(Gap::is_filled).collect();
        let key = format!("{ends:?} {walls:?} {filled:?}");
        let mut known = self.volumes.lock().unwrap_or_else(PoisonError::into_inner);
        (known.entry(key))
            .or_insert_with(|| Volume::of(d.space.brep.clone(), faces.to_vec()))
            .clone()
    }
}

/// Where one points to mark an opening or a wall.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum At {
    /// A CAD edge of the rim, by its number in the STEP file.
    Edge(usize),
    /// A CAD edge and a point near the rim on it: another part can cut one
    /// edge into the rims of several openings.
    EdgeNear { edge: usize, near: [f64; 3] },
    /// All CAD edges of a rim and its middle.
    Rim { edges: Vec<usize>, centre: [f64; 3] },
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
    /// The rim in plain numbers.
    pub facts: RimFacts,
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
    /// The name of the space it leads into.
    pub space: Option<String>,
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
    /// The lines round it where another part cuts its CAD edges; empty:
    /// the CAD edges whole.
    #[serde(skip)]
    pub lines: Vec<Vec<[f64; 3]>>,
}

impl RimFacts {
    /// Whether `o` is the rim of the same opening: one CAD edge can run
    /// round several.
    pub fn is(&self, o: &RimFacts) -> bool {
        self.edges == o.edges && near(self.centre, o.centre, o.diameter)
    }
}

/// Whether two middles are those of one opening of that diameter.
fn near(a: [f64; 3], b: [f64; 3], diameter: f64) -> bool {
    let far: f64 = a.iter().zip(b).map(|(x, y)| (x - y).powi(2)).sum();
    far.sqrt() <= 0.01 * diameter
}

/// Whether the opening `m` is the one with the rim `rim`.
fn is_at(m: &Marked, rim: &RimFacts) -> bool {
    m.opening.edges == rim.edges
        && (m.opening.centre).is_none_or(|c| near(xyz(c), rim.centre, rim.diameter))
}

impl From<&Rim> for RimFacts {
    fn from(r: &Rim) -> Self {
        RimFacts {
            edges: r.edges(),
            centre: xyz(r.centre),
            out: xyz(r.out),
            diameter: r.diameter(),
            lines: Vec::new(),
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
    /// The name of the space it leads into, where one was given.
    pub space: String,
    #[serde(flatten)]
    pub rim: RimFacts,
    pub note: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SpaceFacts {
    pub name: String,
    /// Whether it is taken: shown as the model and kept in the file.
    pub taken: bool,
    pub openings: Vec<String>,
    /// The CAD faces of the parts it touches.
    pub cad_faces: Vec<usize>,
    /// Cubic metres, on the exact faces; none while it is worked out.
    pub volume: Option<f64>,
}

/// A gap between two of the parts.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct GapFacts {
    pub parts: [String; 2],
    /// The CAD faces of each that look at each other.
    pub cad_faces: [Vec<usize>; 2],
    /// Its smallest and its largest width (metres).
    pub width: [f64; 2],
    /// The area over which the two face each other (m²).
    pub area: f64,
    pub at: [f64; 3],
    /// Ask until somebody says close or keep; until then it is taken for
    /// closed where it can be.
    pub state: GapState,
    /// Whether the fluid gets to it, so that the answer matters.
    pub wet: bool,
    /// Why it cannot be closed, if it cannot.
    pub cannot_close: Option<String>,
}

impl GapFacts {
    fn of(g: &Gap, state: GapState) -> Self {
        GapFacts {
            parts: g.parts.clone(),
            cad_faces: g.faces.clone(),
            width: g.width,
            area: g.area,
            at: xyz(g.centre),
            state,
            wet: false,
            cannot_close: g.open_for_good().map(str::to_string),
        }
    }

    /// Whether it waits for an answer.
    pub fn asks(&self) -> bool {
        self.wet && self.state == GapState::Ask
    }
}

/// A solid part of the file.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PartFacts {
    pub name: String,
    /// Whether it is one of those the flow space is taken out of.
    pub chosen: bool,
    pub kind: Kind,
    /// Empty where none is known.
    pub material: String,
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
    /// The gap the way runs through, by its place in the list.
    pub gap: Option<usize>,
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
    pub parts: Vec<PartFacts>,
    /// The gaps between those chosen, once the openings were looked for.
    pub gaps: Vec<GapFacts>,
    /// The widest gap that is listed (metres), where one was given.
    pub gap_limit: Option<f64>,
    /// Whether the walls of every part are a patch of their own.
    pub wall_per_part: bool,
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
    let Some(part) = &model.flow_part else {
        return;
    };
    let ready = Ready::of(brep.clone(), file.gap_limit, part.clone());
    let check = Check::of(file, &ready);
    if !used {
        put_walls(table, model, &file.walls, next_id);
    }
    table.flow = Some(Arc::new(Flow {
        file: (**file).clone(),
        used,
        check: Arc::new(check),
        ready: Arc::new(ready),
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
            // the patches a file makes by itself need no name in it
            let plain = |c: usize, name: &str| {
                name == WALL
                    || file.wall_per_part
                        && body_of(&t.part, c).is_some_and(|b| wall_name(b) == name)
            };
            for (f, s) in t.source.iter().enumerate() {
                if let (Source::Cad(c), Some(k)) = (*s, of_face[f])
                    && !ends.contains(&k)
                    && !plain(c, &table.patches[k as usize].name)
                {
                    let faces = walls.entry(k).or_default();
                    // another part can cut a CAD face in pieces
                    if !faces.contains(&c) {
                        faces.push(c);
                    }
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
                let mine = body_of(&model.brep, f)
                    .is_some_and(|b| file.source.parts.iter().any(|p| p == b));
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

/// The name of the body CAD face `face` belongs to.
fn body_of(brep: &StepBrep, face: usize) -> Option<&str> {
    let b = brep.bodies.get(brep.faces.get(face)?.body)?;
    Some(&b.name)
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
        // which openings the spaces taken have, whatever they are called
        let taken: Vec<bool> = (f.openings.iter())
            .map(|m| f.keep.is_empty() || f.keep.contains(&m.opening.space))
            .collect();
        let kept: Vec<_> = (f.gaps.iter())
            .filter(|g| g.state == GapState::Keep)
            .map(|g| (g.parts.clone(), g.faces.clone()))
            .collect();
        (
            (ends, walls, f.inside.clone(), f.source.parts.clone()),
            (taken, kept, f.gap_limit, f.wall_per_part),
        )
    };
    a.resolution == b.resolution && shape(a) == shape(b)
}

/// Whether two files hold the same choices, whatever they say of the STEP
/// file.
fn same_choices(a: &FlowFile, b: &FlowFile) -> bool {
    let choices = |f: &FlowFile| FlowFile {
        source: SourceFile {
            parts: f.source.parts.clone(),
            ..SourceFile::default()
        },
        // the place and the width are what was found, not a choice, and a
        // gap nobody decided on says nothing
        gaps: (f.gaps.iter())
            .filter(|g| g.state != GapState::Ask)
            .map(|g| GapChoice {
                centre: None,
                width: None,
                ..g.clone()
            })
            .collect(),
        ..f.clone()
    };
    choices(a) == choices(b)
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

    /// The parts `names` ready to look for openings; without names those
    /// chosen, else all the file shows (FLOW001 where it has no solid).
    pub fn flow_part(&mut self, names: Option<&[String]>) -> Result<Arc<Ready>, MeshError> {
        let file = self.flow_or_new(names)?.0;
        self.flow_ready_for(&file)
    }

    /// The parts `file` takes together, joined, each gap between them
    /// filled unless it says otherwise.
    fn flow_ready_for(&mut self, file: &FlowFile) -> Result<Arc<Ready>, MeshError> {
        let refused = |e: String| err("FLOW001", e);
        let model = self.flow_brep()?;
        let marked = (self.patches.as_ref())
            .and_then(|e| e.table.flow.as_ref())
            .map(|f| f.ready.clone());
        // looking for the gaps takes a second in a large assembly
        let known: Vec<Arc<Ready>> = (self.flow_ready.clone().into_iter().chain(marked))
            .filter(|r| r.fits(&model, file))
            .collect();
        let names: Vec<&str> = file.source.parts.iter().map(String::as_str).collect();
        let mut found = match known.first() {
            Some(r) => r.part.0.gaps().to_vec(),
            None => gaps(&model, &names, file.gap_limit).map_err(refused)?,
        };
        for g in &mut found {
            g.state = choice_of(file, g);
        }
        let filled = |all: &[Gap]| all.iter().map(Gap::is_filled).collect::<Vec<_>>();
        let same = (known.iter()).find(|r| filled(r.part.0.gaps()) == filled(&found));
        let ready = match same {
            Some(r) => r.clone(),
            None => {
                let part = Part::with_gaps(&model, &names, found).map_err(refused)?;
                let mut new = Ready::of(model, file.gap_limit, Arc::new(PartBox(part)));
                if let Some(r) = known.first() {
                    new.volumes = r.volumes.clone();
                }
                Arc::new(new)
            }
        };
        self.flow_ready = Some(ready.clone());
        Ok(ready)
    }

    /// The choices with the names, roles and wall patches of now, as
    /// `flow.save` writes them; `None` while nothing is marked.
    pub fn flow_file(&self) -> Option<FlowFile> {
        let model = self.step_model()?;
        let (table, facets) = self.patch_table()?;
        choices(&table, &facets, model)
    }

    /// The choices to work on, and whether there were any: those there are;
    /// for other parts than theirs, or before the first, none yet for the
    /// parts `names`, by default all the file shows.
    fn flow_or_new(&self, names: Option<&[String]>) -> Result<(FlowFile, bool), MeshError> {
        let brep = self.flow_brep()?;
        let now = self.flow_file();
        let same = |f: &FlowFile, names: &[String]| {
            names.iter().collect::<BTreeSet<_>>() == f.source.parts.iter().collect()
        };
        if let Some(f) = &now
            && names.is_none_or(|n| same(f, n))
        {
            return Ok((f.clone(), true));
        }
        let parts = match names {
            Some(n) => n.to_vec(),
            None => shown_solids(&brep)
                .into_iter()
                .map(str::to_string)
                .collect(),
        };
        let mut file = FlowFile {
            source: SourceFile {
                file: self.step_file_name(),
                ..SourceFile::default()
            },
            resolution: self.step_model().map(|m| m.resolution).unwrap_or_default(),
            gap_limit: now.as_ref().and_then(|f| f.gap_limit),
            wall_per_part: match &now {
                Some(f) if f.source.parts.len() > 1 => f.wall_per_part,
                _ => self.walls_apart(parts.len()),
            },
            ..FlowFile::default()
        };
        set_parts(&brep, &mut file, parts, now.as_ref())?;
        Ok((file, false))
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
        let vec = |p: &[f64; 3]| Vec3::new(p[0], p[1], p[2]);
        let (mut edge, mut face, mut near) = (None, None, None);
        let mut edges = None;
        match at {
            At::Edge(e) => edge = Some(*e),
            At::EdgeNear { edge: e, near: p } => {
                edge = Some(*e);
                near = Some(vec(p));
            }
            At::Rim {
                edges: list,
                centre,
            } => {
                edge = list.first().copied();
                edges = Some(list.clone());
                near = Some(vec(centre));
            }
            At::Face(f) => face = Some(*f),
            At::Edges(list) => {
                edge = list.first().copied();
                edges = Some(list.clone());
            }
            At::Point(_) | At::Ndc(_) => {
                if let (At::Ndc(ndc), false) = (at, self.flow_used())
                    && let Some((e, p)) = self.cad_edge_at(*ndc, EDGE_REACH_PX)
                {
                    edge = Some(e);
                    near = Some(vec(&p));
                } else {
                    let (f, p) = self.cad_face_at(at)?;
                    near = Some(p);
                    match self.step_model().and_then(|m| m.taken.clone()) {
                        None => face = Some(f),
                        Some(t) => match t.source.get(f) {
                            Some(&Source::Cad(c)) => face = Some(c),
                            Some(&(Source::Cap(i) | Source::Duct(i))) => {
                                let file = self.flow_file().unwrap_or_default();
                                let o = file.openings.get(i).map(|m| &m.opening);
                                edges = o.map(|o| o.edges.clone());
                                near = o.and_then(|o| o.centre);
                                edge = edges.as_ref().and_then(|e| e.first().copied());
                            }
                            Some(Source::Gap(_)) | None => {}
                        },
                    }
                }
            }
        }
        let (marks, _) = self.flow_or_new(None)?;
        let ready = self.flow_ready_for(&marks)?;
        let part = &ready.part.0;
        let there = self.part_with(face, edge);
        if let Some(p) = &there
            && !ready.names().contains(p)
        {
            return Err(none(format!(
                "it belongs to the part {p}, which is not one of those the flow space is taken out of: choose it too (flow.parts)"
            )));
        }
        let rim = match (&edges, edge, face) {
            (Some(list), _, _) => part.rim_of(list, None, near),
            (None, Some(e), _) => part.rim_at_edge(e, near),
            (None, None, Some(f)) => part.rim_at_face(f, near),
            _ => Err("nothing is there to mark".into()),
        }
        .map_err(none)?;
        let mine = ready.rim(&rim);
        let marked = marks.openings.iter().position(|m| is_at(m, &mine));
        let found = (ready.openings().all.iter()).find(|f| mine.is(&RimFacts::from(&f.rim)));
        // of one part an edge runs round one opening only
        let shares = |m: &&Marked| m.opening.edges.iter().any(|e| mine.edges.contains(e));
        let shared = (ready.names().len() == 1)
            .then(|| marks.openings.iter().find(shares))
            .flatten();
        let problem = if marked.is_some() {
            None
        } else if let Some(o) = shared {
            Some(format!(
                "it shares a CAD edge with the opening {}",
                o.opening.name
            ))
        } else {
            let alone = Opening {
                out: Some(rim.out),
                centre: Some(rim.centre),
                ..Opening::new("opening", Role::Inlet, mine.edges.clone())
            };
            match part.flow_space(&[alone], &[], &[]) {
                Err(Refusal::Other(e)) => {
                    Some(e.trim_start_matches("opening \"opening\": ").to_string())
                }
                _ => None,
            }
        };
        Ok(Picked {
            part: there.unwrap_or_else(|| part.name().to_string()),
            marked,
            rank: found.map(|f| f.rank),
            reason: found.map(|f| f.reason.clone()).unwrap_or_default(),
            cad_name: found.and_then(|f| f.named.clone()),
            problem,
            facts: mine,
            rim,
            edge,
            face,
        })
    }

    // ---- the changes ---------------------------------------------------------

    /// Mark the openings the parts most likely have (Auto, FS-09): a name,
    /// a role and the reason each, and of several parts the name of the
    /// space behind it. Openings marked before are replaced. Without
    /// `parts` those chosen, else all the file shows.
    pub fn flow_propose(&mut self, parts: Option<&[String]>) -> Result<(), MeshError> {
        let (mut file, _) = self.flow_or_new(parts)?;
        let ready = self.flow_ready_for(&file)?;
        let found = ready.openings();
        let (openings, inside) = propose(&ready.part.0, found);
        if openings.is_empty() {
            let name = ready.part.0.name();
            return Err(err(
                "FLOW002",
                if found.all.is_empty() {
                    format!(
                        "no hole leads into {name}: it may be the flow space itself, then no opening is needed"
                    )
                } else {
                    format!(
                        "no likely opening in {name}, {} less likely ones: mark those you want (flow.find lists them)",
                        found.all.len()
                    )
                },
            ));
        }
        file.openings = openings;
        file.inside = inside;
        file.keep.clear();
        let used = self.flow_used();
        self.set_flow("flow.propose", file, used, false)
    }

    /// Take the flow space out of the parts `names` together (FS-15), and
    /// say whether the walls of each are a patch of their own. What was
    /// marked stays where the parts still have it; how many marks went.
    pub fn flow_parts(
        &mut self,
        names: Option<&[String]>,
        wall_per_part: Option<bool>,
    ) -> Result<usize, MeshError> {
        let brep = self.flow_brep()?;
        let (now, _) = self.flow_or_new(None)?;
        let mut file = now.clone();
        if let Some(names) = names {
            set_parts(&brep, &mut file, names.to_vec(), Some(&now))?;
            if now.source.parts.len() < 2 {
                file.wall_per_part = self.walls_apart(names.len());
            }
        }
        file.wall_per_part = wall_per_part.unwrap_or(file.wall_per_part);
        let ready = self.flow_ready_for(&file)?;
        let part = &ready.part.0;
        let before = file.openings.len();
        file.openings.retain(|m| {
            let o = &m.opening;
            part.rim_of(&o.edges, o.out, o.centre).is_ok()
        });
        let gone = before - file.openings.len();
        drop_spaces(&mut file);
        file.inside.retain(|f| part.faces().contains(f));
        for w in &mut file.walls {
            w.faces.retain(|f| part.faces().contains(f));
        }
        file.walls.retain(|w| !w.faces.is_empty());
        let used = self.flow_used();
        self.set_flow("flow.parts", file, used, false)?;
        Ok(gone)
    }

    /// Close or keep the gaps `which`, all without a list, by their place
    /// in the list of [`FlowFacts::gaps`] (FS-15); `limit`: the widest gap
    /// that is listed (metres), 0 for the usual one.
    pub fn flow_gaps(
        &mut self,
        which: Option<&[usize]>,
        state: Option<GapState>,
        limit: Option<f64>,
    ) -> Result<(), MeshError> {
        let refused = |e: String| err("FLOW006", e);
        let (mut file, _) = self.flow_or_new(None)?;
        if let Some(l) = limit {
            if !l.is_finite() || l < 0.0 {
                return Err(refused("the widest gap has a width of 0 or more".into()));
            }
            file.gap_limit = (l > 0.0).then_some(l);
        }
        let ready = self.flow_ready_for(&file)?;
        let mut list = gap_choices(&file, &ready);
        if let Some(state) = state {
            let all: Vec<usize> = (0..list.len()).collect();
            for &g in which.unwrap_or(&all) {
                let (Some(c), Some(gap)) = (list.get_mut(g), ready.part.0.gaps().get(g)) else {
                    return Err(refused(format!(
                        "there is no gap {g}: {} are listed, counted from 0",
                        all.len()
                    )));
                };
                match gap.open_for_good() {
                    // asked for all, those that can be closed are
                    Some(_) if state == GapState::Close && which.is_none() => {}
                    Some(why) if state == GapState::Close => {
                        return Err(refused(format!(
                            "the gap {} cannot be closed: {why}",
                            gap.words()
                        )));
                    }
                    _ => c.state = state,
                }
            }
        }
        file.gaps = list;
        let used = self.flow_used();
        self.set_flow("flow.gap", file, used, false)
    }

    /// Change the space `name`: its name to `to`, and whether it is
    /// `taken`, that is shown as the model and kept in the file.
    pub fn flow_space(
        &mut self,
        name: &str,
        to: Option<&str>,
        taken: Option<bool>,
    ) -> Result<(), MeshError> {
        let mut file = self.flow_file().unwrap_or_default();
        let spaces: Vec<(String, bool, Vec<usize>)> = self
            .flow_check()
            .map(|c| {
                (c.spaces.iter())
                    .map(|s| (s.name.clone(), s.taken, s.openings.clone()))
                    .collect()
            })
            .unwrap_or_default();
        if !spaces.iter().any(|s| s.0 == name) {
            let all: Vec<&str> = spaces.iter().map(|s| s.0.as_str()).collect();
            return Err(err(
                "FLOW002",
                if all.is_empty() {
                    "the openings make no closed space yet".to_string()
                } else {
                    format!("no space is named {name}; there are {}", all.join(", "))
                },
            ));
        }
        if let Some(to) = to {
            check_name(to).map_err(|e| err("FLOW003", e.message))?;
            if to != name && spaces.iter().any(|s| s.0 == to) {
                return Err(err("FLOW003", format!("another space is named {to}")));
            }
        }
        // every space keeps its name from here on, whatever changes
        let mut keep = Vec::new();
        for (space, was, openings) in &spaces {
            let mine = space == name;
            let now = to.filter(|_| mine).unwrap_or(space);
            for &i in openings {
                if let Some(m) = file.openings.get_mut(i) {
                    let o = &mut m.opening;
                    // openings named after the space follow it
                    if let Some(end) = o.name.strip_prefix(space.as_str())
                        && mine
                        && end.starts_with('_')
                    {
                        o.name = format!("{now}{end}");
                    }
                    o.space = now.to_string();
                }
            }
            if taken.filter(|_| mine).unwrap_or(*was) {
                keep.push(now.to_string());
            }
        }
        if keep.is_empty() {
            return Err(err(
                "FLOW003",
                "one space must stay: take another one first",
            ));
        }
        if keep.len() == spaces.len() {
            keep.clear();
        }
        file.keep = keep;
        let used = self.flow_used();
        self.set_flow("flow.space", file, used, true)
    }

    /// Say what the parts `names`, all without a list, are for a solver and
    /// what they are made of (FS-16).
    pub fn flow_solid(
        &mut self,
        names: Option<&[String]>,
        kind: Option<Kind>,
        material: Option<&str>,
    ) -> Result<(), MeshError> {
        let (mut file, _) = self.flow_or_new(None)?;
        if let Some(n) = names
            .iter()
            .flat_map(|n| n.iter())
            .find(|n| !file.solids.iter().any(|s| s.name == **n))
        {
            return Err(err(
                "FLOW002",
                format!("{n} is not one of the parts the flow space is taken out of"),
            ));
        }
        for s in &mut file.solids {
            if names.is_none_or(|n| n.contains(&s.name)) {
                let kind = kind.unwrap_or(s.kind);
                // KoflCraft's mesher for a solid does not go with a fluid,
                // nor the other way round: it is open again, with its reason
                if (kind == Kind::Fluid) != (s.kind == Kind::Fluid) {
                    s.mesher = None;
                    s.note.clear();
                }
                s.kind = kind;
                if let Some(m) = material {
                    s.material = m.trim().to_string();
                }
            }
        }
        let used = self.flow_used();
        self.set_flow("flow.solid", file, used, false)
    }

    /// Whether the walls of each of `n` parts start as a patch of their own,
    /// as your defaults say it.
    fn walls_apart(&self, n: usize) -> bool {
        n > 1 && crate::step::StepSettings::from_defaults(&self.defaults).wall_per_part
    }

    fn flow_check(&self) -> Option<Arc<Check>> {
        let (table, _) = self.patch_table()?;
        table.flow.as_ref().map(|f| f.check.clone())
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
        let (mut file, _) = self.flow_or_new(None)?;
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
            extend,
            ..Opening::new(name, role, Vec::new())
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
        if let Some(space) = &edit.space {
            if !space.is_empty() {
                check_name(space).map_err(|e| err("FLOW003", e.message))?;
            }
            o.space.clone_from(space);
        }
        drop_spaces(&mut file);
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
        drop_spaces(&mut file);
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
        let (mut file, _) = self.flow_or_new(None)?;
        let ready = self.flow_ready_for(&file)?;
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
                At::Edge(_) | At::EdgeNear { .. } | At::Edges(_) | At::Rim { .. } => {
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
                format!("CAD face {f} does not belong to {}", ready.part.0.name()),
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
        let mut file = FlowFile::read(&text).map_err(refused)?;
        file.source.check(&self.step_bytes()?).map_err(refused)?;
        // a gap the parts do not have is a mistake in the file
        let ready = self.flow_ready_for(&file)?;
        file.decide(&mut ready.part.0.gaps().to_vec())
            .map_err(refused)?;
        complete(&mut file, &ready.model, &ready.part.0).map_err(refused)?;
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
        file.source = SourceFile::of(&name.unwrap_or_default(), &bytes, &file.source.parts);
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
        mut file: FlowFile,
        used: bool,
        strict: bool,
    ) -> Result<(), MeshError> {
        for m in &file.openings {
            check_name(&m.opening.name).map_err(|e| err("FLOW003", e.message))?;
        }
        let ready = self.flow_ready_for(&file)?;
        complete(&mut file, &ready.model, &ready.part.0).map_err(|e| err("FLOW001", e))?;
        file.gaps = gap_choices(&file, &ready);
        let check = Check::of(&file, &ready);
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
        let empty = no_choice(
            &file,
            &ready.model,
            self.walls_apart(file.source.parts.len()),
        );
        let editor = self.patch_editor()?;
        let old = editor.table.clone();
        let was = choices(&old, &editor.facets, &model);
        let flow = (!empty).then(|| {
            Arc::new(Flow {
                file: file.clone(),
                used,
                check: Arc::new(check.clone()),
                ready: ready.clone(),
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
                let names = &file.source.parts;
                murmel_mesh::flow_space::take(&old_mesh, (**d).clone(), names, file.resolution)?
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

    /// Every opening of the parts with how likely it is and why, the likely
    /// ones first (FS-09), and the parts ready.
    pub fn flow_found(
        &mut self,
        parts: Option<&[String]>,
    ) -> Result<(Arc<Ready>, Vec<FoundFacts>), MeshError> {
        let (file, _) = self.flow_or_new(parts)?;
        let ready = self.flow_ready_for(&file)?;
        let all = (ready.openings().all.iter())
            .map(|f| {
                let rim = ready.rim(&f.rim);
                let marked = (file.openings.iter())
                    .find(|m| is_at(m, &rim))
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
        Ok((ready, all))
    }

    /// The gaps between the parts of `ready`, as the choices leave them.
    pub fn flow_gap_list(&self, ready: &Ready) -> Vec<GapFacts> {
        let file = self.flow_file().unwrap_or_default();
        (ready.part.0.gaps().iter())
            .map(|g| GapFacts::of(g, choice_of(&file, g)))
            .collect()
    }

    /// [`Self::flow_pick`] in plain numbers.
    pub fn flow_at(&mut self, at: &At) -> Result<PickedFacts, MeshError> {
        let p = self.flow_pick(at)?;
        let marks = self.flow_file().unwrap_or_default();
        Ok(PickedFacts {
            part: p.part,
            rim: p.facts,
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

    /// Whether every volume of [`Self::flow_facts`] is known: the window
    /// shows them once they are.
    pub fn flow_measured(&self) -> bool {
        (self.flow_check()).is_none_or(|c| c.spaces.iter().all(|s| s.volume.now().is_some()))
    }

    /// What `flow.status` says: [`Self::flow_facts`] with the volumes
    /// waited for.
    pub fn flow_facts_whole(&self) -> Option<FlowFacts> {
        for s in self.flow_check().iter().flat_map(|c| &c.spaces) {
            s.volume.get();
        }
        self.flow_facts()
    }

    /// What the panel says; `None` without a STEP file. A volume that is
    /// still worked out is missing.
    pub fn flow_facts(&self) -> Option<FlowFacts> {
        let model = self.step_model()?;
        let brep = model.taken.as_ref().map_or(&model.brep, |t| &t.part);
        let (table, facets) = self.patch_table()?;
        let saved = self.flow_saved();
        let path = saved.as_ref().map(|s| s.0.clone());
        let kept = choices(&table, &facets, model);
        let parts = parts_of(brep, kept.as_ref());
        let (Some(flow), Some(file)) = (&table.flow, kept) else {
            return Some(FlowFacts {
                wall_per_part: self.walls_apart(parts.iter().filter(|p| p.chosen).count()),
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
            gaps: check.gaps.clone(),
            gap_limit: file.gap_limit,
            wall_per_part: file.wall_per_part,
            openings: (file.openings.iter().enumerate())
                .map(|(i, m)| OpeningFacts {
                    name: m.opening.name.clone(),
                    role: m.opening.role,
                    extend: m.opening.extend,
                    space: m.opening.space.clone(),
                    rim: RimFacts {
                        edges: m.opening.edges.clone(),
                        centre: m.opening.centre.map_or([0.0; 3], xyz),
                        out: m.opening.out.map_or([0.0; 3], xyz),
                        diameter: m.diameter.unwrap_or(0.0),
                        lines: check.lines.get(i).cloned().unwrap_or_default(),
                    },
                    note: m.note.clone(),
                })
                .collect(),
            inside: file.inside.clone(),
            closed: check.closed(),
            spaces: (check.spaces.iter())
                .map(|s| SpaceFacts {
                    name: s.name.clone(),
                    taken: s.taken,
                    openings: s.openings.iter().map(|&i| name(i)).collect(),
                    cad_faces: s.faces.clone(),
                    volume: s.volume.now(),
                })
                .collect(),
            problem: check.problem.as_ref().map(|p| ProblemFacts {
                message: p.message.clone(),
                holes: p.holes.clone(),
                at: p.at.map(xyz),
                cad_faces: p.path.clone(),
                gap: p.gap,
            }),
            used: flow.used,
            file: SavedFacts {
                unsaved_changes: saved.is_none_or(|(_, f)| !same_choices(&f, &file)),
                path,
            },
        })
    }
}

/// The solid parts of `brep`: those `file` chose with what it says of them,
/// without a file all that are shown, with what the STEP file says.
fn parts_of(brep: &StepBrep, file: Option<&FlowFile>) -> Vec<PartFacts> {
    let all = solids(brep);
    let known = solid_parts(brep, &all).unwrap_or_default();
    let shown = shown_solids(brep);
    all.into_iter()
        .map(|name| {
            let of = |list: &[Solid]| list.iter().find(|s| s.name == name).cloned();
            let s = file.and_then(|f| of(&f.solids)).or_else(|| of(&known));
            PartFacts {
                name: name.to_string(),
                chosen: file.map_or_else(
                    || shown.contains(&name),
                    |f| f.source.parts.iter().any(|p| p == name),
                ),
                kind: s.as_ref().map(|s| s.kind).unwrap_or_default(),
                material: s.map(|s| s.material).unwrap_or_default(),
            }
        })
        .collect()
}

/// Make `names` the parts of `file`, with what `before` says of them and
/// else the STEP file; its gaps are those between them.
fn set_parts(
    brep: &StepBrep,
    file: &mut FlowFile,
    names: Vec<String>,
    before: Option<&FlowFile>,
) -> Result<(), MeshError> {
    if names.is_empty() {
        return Err(err(
            "FLOW001",
            "a flow space is taken out of at least one solid part, and the file or the choice has none",
        ));
    }
    let list: Vec<&str> = names.iter().map(String::as_str).collect();
    file.solids = solid_parts(brep, &list).map_err(|e| err("FLOW001", e))?;
    if let Some(b) = before {
        for s in &mut file.solids {
            if let Some(old) = b.solids.iter().find(|o| o.name == s.name) {
                s.clone_from(old);
            }
        }
        file.gaps = (b.gaps.iter())
            .filter(|g| g.parts.iter().all(|p| names.contains(p)))
            .cloned()
            .collect();
    }
    file.source.parts = names;
    Ok(())
}

/// Every gap between the parts of `ready` with what `file` says of it.
fn gap_choices(file: &FlowFile, ready: &Ready) -> Vec<GapChoice> {
    (ready.part.0.gaps().iter())
        .map(|g| GapChoice {
            state: choice_of(file, g),
            ..GapChoice::of(g)
        })
        .collect()
}

/// Take the names of spaces that no opening leads into any more off the
/// list of those kept.
fn drop_spaces(file: &mut FlowFile) {
    let there: BTreeSet<&str> = (file.openings.iter())
        .map(|m| m.opening.space.as_str())
        .collect();
    file.keep.retain(|k| there.contains(k.as_str()));
}

/// Whether `file` says no more than the STEP file does.
fn no_choice(file: &FlowFile, brep: &StepBrep, walls_apart: bool) -> bool {
    let shown = shown_solids(brep);
    file.openings.is_empty()
        && file.inside.is_empty()
        && file.gap_limit.is_none()
        && file.gaps.iter().all(|g| g.state == GapState::Ask)
        && file
            .source
            .parts
            .iter()
            .map(String::as_str)
            .eq(shown.iter().copied())
        && file.wall_per_part == walls_apart
        && solid_parts(brep, &shown).is_ok_and(|s| s == file.solids)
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
