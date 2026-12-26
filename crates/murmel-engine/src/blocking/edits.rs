//! The edits of the Blocking editor, stage M2 "Corners" (plan "Manual
//! mesh blocking editor", Final design): corners placed, moved, welded,
//! removed and tied, the editor's tools that make them, and the editor's
//! own history (BE-07: one drag is one step).
//!
//! Every edit is the shared crate's ([`mesh_blocking::edit::apply_with`]
//! at [`Gate::Sound`]): MurmelCraft writes no block maths (BE-02). The
//! gate refuses only what would break the file itself (a corner number
//! past the corners, a recipe that is not whole, a weld that folds a
//! block); what the whole check finds stays, and the live check lists it
//! (BE-40: it warns and never takes an edit back).
//!
//! Where a click lands (BE-30, BE-31, BE-38, BE-62): on a corner within
//! [`PICK_PX`] of the pointer, the front one; else on the work plane (the
//! clip plane that cuts now); else on KoflCraft's curved wall under the
//! pointer ([`mesh_blocking::Walls`], stage K3), snapped there to a
//! corner of sharp lines, a triangle corner or a sharp line within
//! [`PICK_PX`], else on the wall, and tied to what it snapped to. Ctrl
//! takes the wall only, Alt nothing (a free corner where the ray meets
//! the wall). With an inset set, a corner clicked on the wall lands that
//! far inside it, free. A wall KoflCraft's model has not read (a volume
//! mesh, a STEP surface) is picked flat, as MurmelCraft draws it
//! ([`crate::pick`]), and the corner is free.
//!
//! A dragged corner slides on what it is tied to ([`mesh_blocking::Wall::place`]):
//! on the wall, along its line, from fixed point to fixed point; Alt
//! lifts it off (it is freed). A free corner moves in the work plane when
//! it lies on it, else across the view.

use std::path::Path;

use glam::DVec3;
use mesh_blocking::edit::{Change, Edit, Gate};
use mesh_blocking::{FixedPoint, Snap, SurfaceFile, SurfaceShape, Tie, TieKind, TopologyFile};
use murmel_mesh::MeshError;
use murmel_mesh::units::Units;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{Blocking, Look, PICK_PX, Pick, a3, dist2, err, v3};
use crate::camera::Camera;

/// The most steps the history keeps (as the patch editor's).
pub const MAX_UNDO: usize = 200;

/// The tools of the editor's strip that stages M2 to M4 bring (the
/// Final design has eight with Select; Blocks comes with stage M10).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tool {
    /// A click picks what is under the pointer (stage M1).
    #[default]
    Select,
    /// A click places a corner where it lands, or picks the corner
    /// there; either joins the ring of the next block, which is built
    /// at the eighth. With four in the ring a drag pulls them into a
    /// block (wall quad and pull).
    Corners,
    /// The section of a duct under the pointer shows: a click takes it
    /// as the four corners of a face, a drag sweeps it along the duct.
    Section,
    /// A drag grows an outside face into a block: Shift the whole front,
    /// Alt straight.
    Extrude,
    /// A click picks an outside face, a click on a second face builds
    /// the block that connects them: a bridge between faces apart, a
    /// block in the corner between faces that share an edge; a second
    /// click on the same face fills the closed gap behind it. Shift +
    /// click welds the first face onto the second (stage M4).
    Connect,
    /// The cut through an edge's whole chain shows at the nearest cell
    /// border; a click cuts.
    Split,
    /// A drag moves a corner; dropped on another corner it is welded.
    /// A click picks.
    Move,
}

impl Tool {
    pub const ALL: [Tool; 7] = [
        Tool::Select,
        Tool::Corners,
        Tool::Section,
        Tool::Extrude,
        Tool::Connect,
        Tool::Split,
        Tool::Move,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Tool::Select => "select",
            Tool::Corners => "corners",
            Tool::Section => "section",
            Tool::Extrude => "extrude",
            Tool::Connect => "connect",
            Tool::Split => "split",
            Tool::Move => "move",
        }
    }
}

/// What a click snaps to (BE-30): everything (a plain click), the wall
/// only (Ctrl), nothing (Alt).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SnapMode {
    #[default]
    All,
    Wall,
    None,
}

/// What a click lands on, or a dragged corner is dropped on: the target
/// the snap marker names.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Target {
    /// A corner of the blocking.
    Corner { corner: usize, at: [f64; 3] },
    /// The work plane: the clip plane that cuts now.
    WorkPlane { at: [f64; 3] },
    /// The wall under the pointer: where a corner goes there and the tie
    /// it gets (none: free).
    Wall { at: [f64; 3], tie: Option<Tie> },
    /// Inside the wall by the inset, below the point clicked on it: a
    /// free corner.
    Inside {
        at: [f64; 3],
        wall: [f64; 3],
        by: f64,
    },
}

impl Target {
    pub fn at(&self) -> [f64; 3] {
        match *self {
            Target::Corner { at, .. }
            | Target::WorkPlane { at }
            | Target::Wall { at, .. }
            | Target::Inside { at, .. } => at,
        }
    }

    /// What the snap marker calls it: `corner`, `work_plane`,
    /// `line_corner`, `triangle_corner`, `line`, `wall` (tied to the
    /// wall), `free` (on the wall, untied) or `inside`.
    pub fn key(&self) -> &'static str {
        match self {
            Target::Corner { .. } => "corner",
            Target::WorkPlane { .. } => "work_plane",
            Target::Wall { tie: None, .. } => "free",
            Target::Wall { tie: Some(t), .. } => match t {
                Tie::Fixed {
                    at: FixedPoint::LineCorner,
                    ..
                } => "line_corner",
                Tie::Fixed {
                    at: FixedPoint::TriangleCorner,
                    ..
                } => "triangle_corner",
                Tie::Line { .. } => "line",
                Tie::Wall { .. } => "wall",
            },
            Target::Inside { .. } => "inside",
        }
    }

    pub fn corner(&self) -> Option<usize> {
        match *self {
            Target::Corner { corner, .. } => Some(corner),
            _ => None,
        }
    }

    /// The tie a corner placed here gets.
    pub fn tie(&self) -> Option<&Tie> {
        match self {
            Target::Wall { tie, .. } => tie.as_ref(),
            _ => None,
        }
    }
}

/// A state of the blocking the history can go back to: the file without
/// the wall's triangles, the selection then, and the state's number.
#[derive(Clone, Debug)]
struct Step {
    tool: String,
    file: TopologyFile,
    selection: Vec<Pick>,
    state: u64,
}

/// The editor's history: one for the blocking, the edits only (not the
/// selection, the tool or the look); one gesture is one step.
#[derive(Clone, Debug, Default)]
pub struct History {
    undo: Vec<Step>,
    redo: Vec<Step>,
    /// While a gesture is open (`journal.group`, a held pointer):
    /// whether it has its step yet.
    group: Option<bool>,
    /// A number each edit makes new, brought back with its file by an
    /// undo or a redo; the one saved last.
    state: u64,
    next_state: u64,
    saved_state: u64,
}

impl History {
    /// The steps `block.undo` can take back, newest last.
    pub fn undo_steps(&self) -> Vec<&str> {
        self.undo.iter().map(|s| s.tool.as_str()).collect()
    }

    /// The steps `block.redo` can take again, the next one last.
    pub fn redo_steps(&self) -> Vec<&str> {
        self.redo.iter().map(|s| s.tool.as_str()).collect()
    }

    /// Open or close a gesture: while it is open, its edits are one step.
    pub fn group(&mut self, open: bool) {
        self.group = match (open, self.group) {
            (true, Some(recorded)) => Some(recorded),
            (true, None) => Some(false),
            (false, _) => None,
        };
    }

    pub fn group_open(&self) -> bool {
        self.group.is_some()
    }

    /// Whether the blocking changed since it was opened or saved.
    pub fn unsaved(&self) -> bool {
        self.state != self.saved_state
    }
}

/// The unit as a topology file says it: metres are left out, so older
/// builds still read the file.
fn said(unit: Units) -> Option<Units> {
    (unit != Units::Metres).then_some(unit)
}

impl Blocking {
    /// A new, empty blocking to be saved at `path` (BE-20: start empty)
    /// on the STL `wall` when given (surface `wall`, named by its file
    /// name when it lies in the blocking's folder, else by its whole
    /// path); its first corner is placed with the Corners tool or typed.
    /// Its lengths are in `unit`.
    pub fn empty(
        path: &Path,
        look: Look,
        wall: Option<&Path>,
        unit: Units,
    ) -> Result<Blocking, MeshError> {
        let mut file: TopologyFile = serde_json::from_value(json!({
            "format": mesh_blocking::TOPOLOGY_FORMAT,
            "format_version": "1.0",
            "vertices": [],
            "blocks": [],
            "patches": [],
        }))
        .map_err(|e| err("BLOCKING005", e.to_string()))?;
        file.units = said(unit);
        if let Some(w) = wall {
            let abs = |p: &Path| crate::session_file::absolute(p);
            let w = abs(w);
            let dir = abs(path).parent().map(Path::to_path_buf);
            let name = match (w.parent(), w.file_name()) {
                (Some(d), Some(n)) if Some(d) == dir.as_deref() => n.to_string_lossy().into_owned(),
                _ => w.to_string_lossy().into_owned(),
            };
            file.surfaces.push(SurfaceFile {
                name: "wall".into(),
                shape: SurfaceShape::Stl {
                    file: name,
                    patch_map: None,
                    patches: Vec::new(),
                },
                faces: Vec::new(),
                edges: Default::default(),
            });
        }
        Ok(Blocking::from_file(path, file, look))
    }

    /// Run `edits` one after the other through the shared crate as one
    /// step of `tool` (BLOCKING007 with the crate's reason when it
    /// refuses one; then nothing changes). Returns what each changed.
    pub fn edit(&mut self, tool: &str, edits: &[Edit]) -> Result<Vec<Change>, MeshError> {
        // The wall's triangles are no part of the file: they stay out of
        // the edits and the history.
        let meshes = std::mem::take(&mut self.file.meshes);
        let exact = std::mem::take(&mut self.file.exact);
        let mut now = self.file.clone();
        let mut changes = Vec::new();
        let mut refused = None;
        for e in edits {
            match mesh_blocking::edit::apply_with(&now, e, Gate::Sound) {
                Ok((next, change)) => {
                    now = next;
                    changes.push(change);
                }
                Err(e) => {
                    refused = Some(e.message);
                    break;
                }
            }
        }
        if let Some(why) = refused {
            self.file.meshes = meshes;
            self.file.exact = exact;
            return Err(err("BLOCKING007", why));
        }
        for name in self.keep_walls(&mut now) {
            let gone = format!("surface {name}");
            for c in &mut changes {
                c.removed_patches.retain(|p| *p != gone);
            }
        }
        let old = std::mem::replace(&mut self.file, now);
        self.file.meshes = meshes;
        self.file.exact = exact;
        self.commit(tool, old);
        Ok(changes)
    }

    /// The unit of its lengths: metres unless the file says another one.
    pub fn unit(&self) -> Units {
        self.file.units.unwrap_or(Units::Metres)
    }

    /// Say that its numbers are in `unit`: one step, the numbers stay.
    pub fn set_unit(&mut self, unit: Units) {
        let mut file = self.light();
        file.units = said(unit);
        self.take("prepare.set_unit", file);
    }

    /// The crate drops a surface no face and no tie uses any more; the
    /// editor keeps its walls, so the file still names what it is built
    /// on and the next corner can be tied there. The names put back.
    fn keep_walls(&self, now: &mut TopologyFile) -> Vec<String> {
        let mut back = Vec::new();
        for w in self.file.surfaces.iter().filter(|s| s.shape.is_mesh()) {
            if !now.surfaces.iter().any(|s| s.name == w.name) {
                let mut w = w.clone();
                w.faces.clear();
                back.push(w.name.clone());
                now.surfaces.push(w);
            }
        }
        back
    }

    /// Put `file`, a result the shared crate made (stage M3's ways of
    /// building, without the wall's triangles), in place as one step of
    /// `tool`; inside a gesture whose step is taken, it replaces that
    /// step's result.
    pub(super) fn take(&mut self, tool: &str, mut file: TopologyFile) {
        file.meshes = std::mem::take(&mut self.file.meshes);
        file.exact = std::mem::take(&mut self.file.exact);
        self.keep_walls(&mut file);
        let old = std::mem::replace(&mut self.file, file);
        let old = TopologyFile {
            meshes: Vec::new(),
            exact: Vec::new(),
            ..old
        };
        self.commit(tool, old);
    }

    /// The file a gesture of `tool` builds from: where the gesture
    /// began when its step is taken (each pointer move builds again from
    /// there), else the file as it is; without the wall's triangles.
    pub(super) fn base(&mut self, tool: &str) -> TopologyFile {
        let h = &self.history;
        if h.group == Some(true)
            && let Some(step) = h.undo.last().filter(|s| s.tool == tool)
        {
            return step.file.clone();
        }
        self.light()
    }

    /// The file without the wall's triangles (they are not cloned).
    pub(super) fn light(&mut self) -> TopologyFile {
        let meshes = std::mem::take(&mut self.file.meshes);
        let exact = std::mem::take(&mut self.file.exact);
        let copy = self.file.clone();
        self.file.meshes = meshes;
        self.file.exact = exact;
        copy
    }

    /// Keep `old` as the step before the edit of `tool` (unless the
    /// open gesture has its step already) and take in the new state.
    fn commit(&mut self, tool: &str, old: TopologyFile) {
        let h = &mut self.history;
        if h.group != Some(true) {
            h.undo.push(Step {
                tool: tool.to_string(),
                file: old,
                selection: self.selection.clone(),
                state: h.state,
            });
            h.redo.clear();
            if h.group.is_some() {
                h.group = Some(true);
            }
            if h.undo.len() > MAX_UNDO {
                h.undo.remove(0);
            }
        }
        h.next_state += 1;
        h.state = h.next_state;
        self.changed();
    }

    /// After the file changed: the selection keeps what still exists,
    /// the check runs again, the unsaved mark follows the history.
    fn changed(&mut self) {
        let keep: Vec<Pick> = self
            .selection
            .iter()
            .copied()
            .filter(|p| self.has(*p))
            .collect();
        self.selection = keep;
        let n = self.file.vertices.len();
        self.ring.retain(|v| *v < n);
        self.hover = None;
        self.preview = None;
        self.recheck();
        self.unsaved = self.history.unsaved();
        self.touch();
    }

    /// Put `step` in place and return the state it replaced, as a step
    /// of the same tool.
    fn swap(&mut self, step: Step) -> Step {
        let Step {
            tool,
            mut file,
            selection,
            state,
        } = step;
        file.meshes = std::mem::take(&mut self.file.meshes);
        file.exact = std::mem::take(&mut self.file.exact);
        let file = std::mem::replace(&mut self.file, file);
        let selection = std::mem::replace(&mut self.selection, selection);
        let state = std::mem::replace(&mut self.history.state, state);
        // The ring of the next block names corners of the file undone.
        self.ring.clear();
        // A gesture still open starts a new step with its next edit.
        if self.history.group.is_some() {
            self.history.group = Some(false);
        }
        self.changed();
        Step {
            tool,
            file,
            selection,
            state,
        }
    }

    /// Step back the last edit: the tool it was (BLOCKING008 when there
    /// is none).
    pub fn undo(&mut self) -> Result<String, MeshError> {
        let Some(step) = self.history.undo.pop() else {
            return Err(err(
                "BLOCKING008",
                "there is no edit of the blocking to undo",
            ));
        };
        let back = self.swap(step);
        let tool = back.tool.clone();
        self.history.redo.push(back);
        Ok(tool)
    }

    /// Take the last undone edit again: the tool it was (BLOCKING008
    /// when there is none).
    pub fn redo(&mut self) -> Result<String, MeshError> {
        let Some(step) = self.history.redo.pop() else {
            return Err(err(
                "BLOCKING008",
                "there is no undone edit of the blocking to redo",
            ));
        };
        let back = self.swap(step);
        let tool = back.tool.clone();
        self.history.undo.push(back);
        Ok(tool)
    }

    /// Place a corner at `at` with its tie (the crate's `AddVertex`, then
    /// `SetTie`, as one step): its number.
    pub fn add_corner(&mut self, at: [f64; 3], tie: Option<Tie>) -> Result<usize, MeshError> {
        let n = self.file.vertices.len();
        let mut edits = vec![Edit::AddVertex { point: at }];
        if let Some(tie) = tie {
            edits.push(Edit::SetTie {
                vertex: n,
                tie: Some(tie),
            });
        }
        self.edit("block.add_vertex", &edits)?;
        Ok(n)
    }

    /// Move corner `v` to `to` or by `by` (the crate's `MoveVertex`); a
    /// tied corner keeps its tie (the tie check warns when it is off),
    /// unless `untie` frees it in the same step.
    pub fn move_corner(
        &mut self,
        v: usize,
        to: Option<[f64; 3]>,
        by: Option<[f64; 3]>,
        untie: bool,
    ) -> Result<(), MeshError> {
        let mut edits = vec![Edit::MoveVertex { vertex: v, to, by }];
        if untie && self.file.ties.contains_key(&v) {
            edits.push(Edit::SetTie {
                vertex: v,
                tie: None,
            });
        }
        self.edit("block.move_vertex", &edits)?;
        Ok(())
    }

    /// Remove the corners `vs` (nothing may use them), highest first so
    /// the numbers of the others stay, as one step: the corners removed,
    /// in increasing order.
    pub fn remove_corners(&mut self, vs: &[usize]) -> Result<Vec<usize>, MeshError> {
        let mut vs = vs.to_vec();
        vs.sort_unstable();
        vs.dedup();
        let edits: Vec<Edit> = vs
            .iter()
            .rev()
            .map(|&vertex| Edit::RemoveVertex { vertex })
            .collect();
        self.edit("block.remove_vertex", &edits)?;
        Ok(vs)
    }

    /// Weld each pair's first corner onto its second (the crate's
    /// `WeldVertices`, one edit): the corners kept, numbered as they are
    /// after the weld, which become the selection.
    pub fn weld_corners(&mut self, pairs: &[[usize; 2]]) -> Result<Vec<usize>, MeshError> {
        self.edit(
            "block.weld_vertices",
            &[Edit::WeldVertices {
                pairs: pairs.to_vec(),
            }],
        )?;
        let gone: Vec<usize> = pairs.iter().map(|p| p[0]).collect();
        let kept: Vec<usize> = pairs
            .iter()
            .map(|p| p[1] - gone.iter().filter(|g| **g < p[1]).count())
            .collect();
        self.selection = kept.iter().map(|v| Pick::Corner(*v)).collect();
        self.touch();
        Ok(kept)
    }

    /// Tie corner `v` to a point, a line or the wall of a surface, or
    /// free it (`None`; the crate's `SetTie`).
    pub fn set_tie(&mut self, v: usize, tie: Option<mesh_blocking::Tie>) -> Result<(), MeshError> {
        self.edit("block.set_tie", &[Edit::SetTie { vertex: v, tie }])?;
        Ok(())
    }

    /// The blocking as it is now was written.
    pub(super) fn mark_saved(&mut self) {
        self.history.saved_state = self.history.state;
        self.unsaved = false;
    }

    /// The corner within [`PICK_PX`] of `ndc`, the front one, `except`
    /// left out (the corner being dragged).
    pub fn corner_at(
        &self,
        camera: &Camera,
        ndc: [f64; 2],
        px: [f64; 2],
        origin: [f64; 3],
        radius: f64,
        except: Option<usize>,
    ) -> Option<usize> {
        let aspect = px[0].max(1.0) / px[1].max(1.0);
        let project = camera.projector(origin, radius, aspect);
        let to_px = |n: [f64; 2]| [0.5 * n[0] * px[0], 0.5 * n[1] * px[1]];
        let at = to_px(ndc);
        let (start, dir) = camera.ray(ndc, aspect);
        self.file
            .vertices
            .iter()
            .enumerate()
            .filter(|(v, _)| Some(*v) != except)
            .filter_map(|(v, p)| {
                let s = project(*p).map(to_px)?;
                (dist2(s, at).sqrt() <= PICK_PX).then(|| (v, (DVec3::from(*p) - start).dot(dir)))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|x| x.0)
    }

    /// The corners for the panel's list and `block.info`: where each is,
    /// its tie (none: free) and the blocks that use it (none: loose).
    pub fn corner_list(&self) -> Vec<Value> {
        let mut users: Vec<Vec<usize>> = vec![Vec::new(); self.file.vertices.len()];
        for (k, b) in self.file.blocks.iter().enumerate() {
            for v in b.vertices {
                if let Some(u) = users.get_mut(v)
                    && !u.contains(&k)
                {
                    u.push(k);
                }
            }
        }
        self.file
            .vertices
            .iter()
            .enumerate()
            .map(|(v, p)| {
                json!({
                    "corner": v,
                    "at": p,
                    "tie": self.file.ties.get(&v),
                    "blocks": users[v],
                })
            })
            .collect()
    }

    /// The editor's history as the tools list it.
    pub fn history_json(&self) -> Value {
        json!({
            "undo": self.history.undo_steps(),
            "redo": self.history.redo_steps(),
        })
    }
}

/// The point where the ray `start + t dir` (t > 0) meets the plane
/// through `o` with normal `n`.
fn on_plane(start: DVec3, dir: DVec3, o: DVec3, n: DVec3) -> Option<DVec3> {
    let den = n.dot(dir);
    if den.abs() < 1e-12 {
        return None;
    }
    let t = n.dot(o - start) / den;
    (t > 0.0 && t.is_finite()).then(|| start + dir * t)
}

impl crate::Session {
    /// The origin and radius the scene is projected with (the mesh's).
    pub(super) fn block_scene(&self) -> ([f64; 3], f64) {
        self.mesh
            .as_ref()
            .map_or(([0.0; 3], 1.0), |m| (m.surface.origin, m.surface.radius))
    }

    /// How long [`PICK_PX`] pixels are at `p`, across the view at `ndc`:
    /// how far a snap reaches there.
    fn block_reach(&self, p: DVec3, ndc: [f64; 2]) -> f64 {
        let aspect = self.aspect();
        let dx = 2.0 * PICK_PX / self.viewport[0].max(1.0);
        let (s0, d0) = self.camera.ray(ndc, aspect);
        let (s1, d1) = self.camera.ray([ndc[0] + dx, ndc[1]], aspect);
        match (on_plane(s0, d0, p, d0), on_plane(s1, d1, p, d0)) {
            (Some(a), Some(b)) => (b - a).length(),
            _ => 0.0,
        }
    }

    /// Where a click at `ndc` (-1..1, y up) lands, snapped by `mode`: on
    /// the front corner within [`PICK_PX`] (`except` left out; not with
    /// Ctrl or Alt), else on the work plane, else on the wall; `None`
    /// over empty space.
    pub fn block_target(
        &self,
        ndc: [f64; 2],
        except: Option<usize>,
        mode: SnapMode,
    ) -> Option<Target> {
        let b = self.blocking.as_ref()?;
        let (origin, radius) = self.block_scene();
        if mode == SnapMode::All
            && let Some(v) = b.corner_at(&self.camera, ndc, self.viewport, origin, radius, except)
        {
            let at = b.file.vertices[v];
            return Some(Target::Corner { corner: v, at });
        }
        let (start, dir) = self.camera.ray(ndc, self.aspect());
        if let Some(c) = self.display.active_clip()
            && let Some(p) = on_plane(start, dir, DVec3::from(c.origin), DVec3::from(c.normal))
        {
            return Some(Target::WorkPlane { at: p.into() });
        }
        let on_wall = match b.walls.ray(v3(start.into()), v3(dir.into())) {
            Some((wall, hit)) => {
                let p = hit.point;
                let name = wall.name();
                let snapped = match mode {
                    SnapMode::None => None,
                    SnapMode::Wall => Some((
                        p,
                        Tie::Wall {
                            surface: name.into(),
                        },
                    )),
                    SnapMode::All => {
                        // Card 7's order: a corner of sharp lines, a
                        // triangle corner, a sharp line, else the wall.
                        let reach = self.block_reach(DVec3::from(a3(p)), ndc);
                        let lines = wall.snap(
                            p,
                            &Snap {
                                reach,
                                lines: true,
                                triangle_corners: false,
                            },
                        );
                        let corners = wall.snap(
                            p,
                            &Snap {
                                reach,
                                lines: false,
                                triangle_corners: true,
                            },
                        );
                        let pick = [TieKind::LineCorner, TieKind::TriangleCorner, TieKind::Line]
                            .into_iter()
                            .find_map(|k| {
                                [lines, corners].into_iter().flatten().find(|w| w.kind == k)
                            })
                            .or(lines);
                        pick.map(|w| (w.point, w.tie(name)))
                    }
                };
                match snapped {
                    Some((q, tie)) => Target::Wall {
                        at: a3(q),
                        tie: Some(tie),
                    },
                    None => Target::Wall {
                        at: a3(p),
                        tie: None,
                    },
                }
            }
            None => {
                let m = self.mesh.as_ref()?;
                let h = crate::pick::pick(&m.surface, &self.camera, ndc, self.aspect())?;
                Target::Wall {
                    at: h.point,
                    tie: None,
                }
            }
        };
        let by = b.look.inset;
        if by > 0.0 && mode != SnapMode::None {
            return Some(self.block_inside(on_wall.at(), by));
        }
        Some(on_wall)
    }

    /// The point `by` inside the wall below `p`: along the wall's normal
    /// there (smoothed over `by`), to the side where the normal meets the
    /// wall again first (the inside of a duct; the prototype's rule of
    /// round 3). Without KoflCraft's wall, `p` itself.
    fn block_inside(&self, p: [f64; 3], by: f64) -> Target {
        let walls = self.blocking.as_ref().map(|b| b.walls.clone());
        let q = v3(p);
        let normal = walls.as_ref().and_then(|w| {
            let (wall, _) = w.snap(
                q,
                &Snap {
                    reach: 0.0,
                    lines: false,
                    triangle_corners: false,
                },
            )?;
            let n = wall.normal(q)?;
            let eps = 1e-6 * wall.diagonal().max(1e-300);
            let back = |d: mesh_blocking::Vec3| wall.ray(q + d * eps, d).map(|h| h.distance);
            let inward = match (back(n), back(n * -1.0)) {
                (Some(a), Some(b)) if a <= b => n,
                (Some(_), None) => n,
                _ => n * -1.0,
            };
            wall.inset_normal(q, by, Some(inward))
        });
        let at = match normal {
            Some(n) => a3(q + n * by),
            None => p,
        };
        Target::Inside { at, wall: p, by }
    }

    /// Where corner `v` goes when it is dragged to `ndc`: tied, it slides
    /// on its target (the wall under the pointer, along its line, to the
    /// nearest fixed point of its kind) unless `lift` (Alt) frees it; free,
    /// it moves in the work plane when it lies on it, else in the plane
    /// through it across the view.
    pub fn block_drag_point(&self, v: usize, ndc: [f64; 2], lift: bool) -> Option<[f64; 3]> {
        let b = self.blocking.as_ref()?;
        let p = DVec3::from(*b.file.vertices.get(v)?);
        let (start, dir) = self.camera.ray(ndc, self.aspect());
        let tol = 1e-6 * (b.size() + p.length()).max(1e-9);
        let plane = match self.display.active_clip() {
            Some(c) if c.distance(p.into()).abs() <= tol => {
                (DVec3::from(c.origin), DVec3::from(c.normal))
            }
            _ => (p, self.camera.to_eye()),
        };
        let free = on_plane(start, dir, plane.0, plane.1)?;
        let tied = b
            .file
            .ties
            .get(&v)
            .filter(|_| !lift)
            .and_then(|t| Some((t, b.walls.get(t.surface())?)));
        let Some((tie, wall)) = tied else {
            return Some(free.into());
        };
        // On the wall the pointer's ray finds it; elsewhere the point
        // across the view goes to its target.
        let near = match tie {
            Tie::Wall { .. } => wall
                .ray(v3(start.into()), v3(dir.into()))
                .map_or(v3(free.into()), |h| h.point),
            _ => v3(free.into()),
        };
        Some(wall.place(tie, near).map_or(free.into(), |w| a3(w.point)))
    }
}
