//! The ways of building of the Blocking editor, stage M3 "Build" (plan
//! "Manual mesh blocking editor", Final design, Interaction): a block of
//! eight corners (the Corners tool's ring), a wall quad pulled into a
//! block, a duct's section swept along it, an outside face extruded (Shift
//! the whole front, Alt straight), a chain split at its nearest cell
//! border, blocks removed and the cells along a chain.
//!
//! Every way is the shared crate's ([`mesh_blocking::build`], KoflCraft
//! BS-40): it answers the file a step makes, and the editor takes that
//! file as one step of its history (BE-02: MurmelCraft writes no block
//! maths). A drag builds again from where its gesture began at every
//! pointer move, so the block grows and shrinks under the pointer and
//! the whole drag is one step (BE-07).
//!
//! The pointer is read against the face's normal in space, so a pull
//! works from any view (round 2); a sweep reads it along the duct's line.

use glam::DVec3;
use mesh_blocking::build::{self as kb, Built, Corner, GrowWay, SectionFace};
use mesh_blocking::edit::Edit;
use mesh_blocking::{BlockError, MarchStop, Tie, TopologyFile, Vec3};
use murmel_mesh::MeshError;
use serde::Serialize;

use super::{Blocking, Filter, Pick, a3, err, v3};

/// What the pointer would build or cut, drawn over the view.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Preview {
    /// The squared section of the duct under the pointer (Section tool):
    /// its outline and the four corners a click places, each with its
    /// tie.
    Section {
        surface: String,
        corners: [[f64; 3]; 4],
        ties: Box<[Tie; 4]>,
        outline: Vec<[f64; 3]>,
    },
    /// The outside faces a drag would grow (Extrude tool; Shift: the
    /// whole front), by their corners and where those are.
    Faces {
        faces: Vec<[usize; 4]>,
        quads: Vec<[[f64; 3]; 4]>,
    },
    /// The cut a click would make through the chain of `edge`, at the
    /// share `at` of it (Split tool): one quad per block cut.
    Cut {
        edge: [usize; 2],
        at: f64,
        quads: Vec<[[f64; 3]; 4]>,
    },
    /// What a click on the outside face under the pointer does with the
    /// Connect tool (stage M4): `face` is that face, `first` the face
    /// picked first; `quads` the six faces of the block it would build,
    /// or for a weld the two faces; `refused` the crate's reason when
    /// the click would build nothing.
    Connect {
        face: [usize; 4],
        first: Option<[usize; 4]>,
        action: super::connect::Action,
        quads: Vec<[[f64; 3]; 4]>,
        #[serde(skip_serializing_if = "Option::is_none")]
        refused: Option<String>,
    },
}

/// What a way of building made: the blocks and corners added (numbered
/// in the file now), how a face grew, where a sweep stopped short and
/// how far the face went.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Grow {
    pub blocks: Vec<usize>,
    pub corners: Vec<usize>,
    pub way: Option<GrowWay>,
    /// `end` or `branch` when a sweep stopped before the pointer.
    pub stop: Option<&'static str>,
    pub distance: f64,
}

pub(super) fn refused(e: BlockError) -> MeshError {
    err("BLOCKING007", e.message)
}

fn stop_key(s: MarchStop) -> Option<&'static str> {
    match s {
        MarchStop::Reached => None,
        MarchStop::End => Some("end"),
        MarchStop::Branch => Some("branch"),
    }
}

/// The unit normal of a face's corners in their order (Newell's method,
/// as the crate turns a face), and their mean.
fn frame(pts: &[Vec3]) -> Option<(DVec3, DVec3)> {
    let d = |p: Vec3| DVec3::new(p.x, p.y, p.z);
    let mut n = DVec3::ZERO;
    let mut c = DVec3::ZERO;
    for k in 0..pts.len() {
        let (p, q) = (d(pts[k]), d(pts[(k + 1) % pts.len()]));
        n += p.cross(q);
        c += p;
    }
    let n = n.try_normalize()?;
    Some((c / pts.len() as f64, n))
}

/// Where the corners of `face` are in `file` and their ties.
fn corners_of(file: &TopologyFile, face: &[Corner]) -> Option<Vec<(Vec3, Option<Tie>)>> {
    face.iter()
        .map(|c| match c {
            Corner::Old { corner } => file
                .vertices
                .get(*corner)
                .map(|p| (v3(*p), file.ties.get(corner).cloned())),
            Corner::New { at, tie } => Some((v3(*at), tie.clone())),
        })
        .collect()
}

impl Blocking {
    /// Take what the crate built as one step of `tool`; the blocks it
    /// added become the selection.
    pub(super) fn built(&mut self, tool: &str, b: Built) -> Grow {
        let grow = Grow {
            blocks: b.blocks.clone(),
            corners: b.corners.clone(),
            way: b.way,
            stop: b.stop.and_then(stop_key),
            distance: b.distance,
        };
        self.take(tool, b.file);
        if !grow.blocks.is_empty() {
            self.selection = grow.blocks.iter().map(|k| Pick::Block(*k)).collect();
            self.touch();
        }
        grow
    }

    /// Put corner `v` in the ring of the next block (the Corners tool),
    /// unless it is in it. The ring as it stands.
    pub fn ring_add(&mut self, v: usize) -> &[usize] {
        if v < self.file.vertices.len() && !self.ring.contains(&v) && self.ring.len() < 8 {
            self.ring.push(v);
            self.touch();
        }
        &self.ring
    }

    /// Set the ring (empty: clear it, Esc): up to eight distinct corners
    /// of the blocking.
    pub fn ring_set(&mut self, corners: &[usize]) -> Result<(), MeshError> {
        let n = self.file.vertices.len();
        if corners.len() > 8 {
            return Err(err("BLOCKING007", "a ring holds eight corners at most"));
        }
        for (k, v) in corners.iter().enumerate() {
            if *v >= n {
                return Err(err(
                    "BLOCKING004",
                    format!("corner:{v} is no corner of the blocking (it has {n})"),
                ));
            }
            if corners[..k].contains(v) {
                return Err(err(
                    "BLOCKING007",
                    format!("corner:{v} is in the ring twice"),
                ));
            }
        }
        self.ring = corners.to_vec();
        self.touch();
        Ok(())
    }

    /// Place the four corners of a section (new and tied, the Section
    /// tool's click) as one step; they become the ring of the next
    /// block, which a drag sweeps. Their numbers.
    pub fn place_section(&mut self, corners: &[Corner; 4]) -> Result<Vec<usize>, MeshError> {
        let n = self.file.vertices.len();
        let mut edits = Vec::new();
        for (k, c) in corners.iter().enumerate() {
            let Corner::New { at, tie } = c else {
                return Err(err("BLOCKING007", "a section's corners are new"));
            };
            edits.push(Edit::AddVertex { point: *at });
            if let Some(tie) = tie {
                edits.push(Edit::SetTie {
                    vertex: n + k,
                    tie: Some(tie.clone()),
                });
            }
        }
        self.edit("block.section", &edits)?;
        self.ring = (n..n + 4).collect();
        self.selection = self.ring.iter().map(|v| Pick::Corner(*v)).collect();
        self.touch();
        Ok(self.ring.clone())
    }

    /// A block on eight corners, old or new (the crate's
    /// `block_of_corners`): the four of one face in any order, then the
    /// four across. One step; the ring is cleared.
    pub fn add_block(&mut self, corners: &[Corner; 8]) -> Result<Grow, MeshError> {
        let base = self.light();
        let walls = self.walls.clone();
        let b = kb::block_of_corners(&base, &walls, corners, self.look.cells).map_err(refused)?;
        self.ring.clear();
        Ok(self.built("block.add_block", b))
    }

    /// A block on a face of four corners that is no block's yet, grown by
    /// `distance` along its normal: pulled off the wall, swept along its
    /// duct, or (`straight`, Alt) moved as it is (the crate's
    /// `block_on_face`). Inside a gesture every call builds again from
    /// where it began.
    pub fn grow_face(
        &mut self,
        face: &[Corner; 4],
        distance: f64,
        straight: bool,
    ) -> Result<Grow, MeshError> {
        let base = self.base("block.grow");
        let walls = self.walls.clone();
        let b = kb::block_on_face(&base, &walls, face, distance, straight, self.look.cells)
            .map_err(refused)?;
        self.ring.clear();
        Ok(self.built("block.grow", b))
    }

    /// A block on each outside face of `faces`, grown together by
    /// `distance` along their mean outward normal (the crate's
    /// `extrude`); `straight` (Alt) moves them as they are.
    pub fn extrude_faces(
        &mut self,
        faces: &[[usize; 4]],
        distance: f64,
        straight: bool,
    ) -> Result<Grow, MeshError> {
        let base = self.base("block.extrude");
        let walls = self.walls.clone();
        let b = kb::extrude(&base, &walls, faces, distance, straight, self.look.cells)
            .map_err(refused)?;
        Ok(self.built("block.extrude", b))
    }

    /// Split the chain through `edge` at the cell border nearest the
    /// share `at` of it from its first corner (the crate's `split`; new
    /// corners on a wall face's edge go onto the wall, tied).
    pub fn split_edge(&mut self, edge: [usize; 2], at: f64) -> Result<Grow, MeshError> {
        let walls = self.walls.clone();
        let b = kb::split(&self.file, &walls, edge, at).map_err(refused)?;
        let g = self.built("block.split_block", b);
        self.selection.clear();
        self.touch();
        Ok(g)
    }

    /// Remove blocks together (the crate's `remove_blocks`; their faces
    /// left outside go to `open`). The editor may remove the last block.
    pub fn remove_blocks(&mut self, blocks: &[usize]) -> Result<Vec<usize>, MeshError> {
        let mut blocks = blocks.to_vec();
        blocks.sort_unstable();
        blocks.dedup();
        let base = self.light();
        let b = kb::remove_blocks(&base, &blocks).map_err(refused)?;
        self.built("block.remove_block", b);
        self.selection.clear();
        self.touch();
        Ok(blocks)
    }

    /// Set the cells along the chain through `edge` (the crate's
    /// `SetCount`, KoflCraft's block.set_count).
    pub fn set_count(&mut self, edge: [usize; 2], cells: usize) -> Result<(), MeshError> {
        self.edit("block.set_count", &[Edit::SetCount { edge, cells }])?;
        Ok(())
    }

    /// The outside face whose corners are `key` (in increasing order),
    /// wound as its block has it.
    pub fn outside_face(&self, key: [usize; 4]) -> Option<[usize; 4]> {
        kb::boundary_faces(&self.file)
            .into_iter()
            .map(|(_, f)| f)
            .find(|f| mesh_blocking::model::face_key(*f) == key)
    }

    /// The front of the outside face `face`: the outside faces joined to
    /// it edge by edge that look the same way (the Extrude tool's Shift).
    pub fn front_of(&self, face: [usize; 4]) -> Vec<[usize; 4]> {
        kb::front_of(&self.file, &self.walls, face)
    }

    /// The cells along the chain through `edge`.
    pub fn chain_cells(&self, edge: [usize; 2]) -> Option<usize> {
        kb::chain_count(&self.file, edge)
    }

    /// The face of four corners as the next block would start from it:
    /// where its corners lie, its centre and unit normal (in the corners'
    /// order), and the way it would grow.
    fn face_frame(
        &mut self,
        tool: &str,
        face: &[Corner],
        straight: bool,
    ) -> Option<(DVec3, DVec3, GrowWay)> {
        let base = self.base(tool);
        let corners = corners_of(&base, face)?;
        let pts: Vec<Vec3> = corners.iter().map(|c| c.0).collect();
        let (c, n) = frame(&pts)?;
        let way = kb::grow_way(&self.walls, &corners, v3(n.into()), straight);
        Some((c, n, way))
    }

    /// The outside faces `faces` as an extrusion starts from them: the
    /// mean of their centres, their mean outward normal and whether a
    /// duct's section surrounds one of them (then the pull is read along
    /// the duct).
    fn faces_frame(
        &mut self,
        faces: &[[usize; 4]],
        straight: bool,
    ) -> Option<(DVec3, DVec3, bool)> {
        let base = self.base("block.extrude");
        let outside = kb::boundary_faces(&base);
        let mut c = DVec3::ZERO;
        let mut n = DVec3::ZERO;
        let mut sweep = false;
        for f in faces {
            let key = mesh_blocking::model::face_key(*f);
            let (b, wound) = outside
                .iter()
                .find(|(_, g)| mesh_blocking::model::face_key(*g) == key)?;
            let m = kb::outward_normal(&base, *b, *wound)?;
            n += DVec3::new(m.x, m.y, m.z);
            let corners = corners_of(&base, &wound.map(|corner| Corner::Old { corner }))?;
            let pts: Vec<Vec3> = corners.iter().map(|x| x.0).collect();
            c += frame(&pts)?.0;
            sweep |= kb::grow_way(&self.walls, &corners, m, straight) == GrowWay::Sweep;
        }
        let n = n.try_normalize()?;
        Some((c / faces.len() as f64, n, sweep))
    }
}

/// The parameter `t` of the point `c + n t` nearest the ray `o + d u`;
/// none when the two run (nearly) parallel.
fn line_param(c: DVec3, n: DVec3, o: DVec3, d: DVec3) -> Option<f64> {
    let w = c - o;
    let (b, cc, dd, e) = (n.dot(d), d.dot(d), n.dot(w), d.dot(w));
    let den = n.dot(n) * cc - b * b;
    (den > 1e-9 * cc.max(1e-300)).then_some((b * e - cc * dd) / den)
}

impl crate::Session {
    /// The outside face of a block under the pointer (the front face
    /// there, when it is one block's), wound as its block has it.
    pub fn block_outside_face(&self, ndc: [f64; 2]) -> Option<[usize; 4]> {
        let b = self.blocking.as_ref()?;
        let (origin, radius) = self.block_scene();
        let Pick::Face(key) = b.pick_with(
            Filter::Faces,
            &self.camera,
            ndc,
            self.viewport,
            origin,
            radius,
        )?
        else {
            return None;
        };
        b.outside_face(key)
    }

    /// The edge under the pointer and the share of it from its first
    /// corner the pointer is at.
    pub fn block_edge_under(&self, ndc: [f64; 2]) -> Option<([usize; 2], f64)> {
        let b = self.blocking.as_ref()?;
        let (origin, radius) = self.block_scene();
        let Pick::Edge(e) = b.pick_with(
            Filter::Edges,
            &self.camera,
            ndc,
            self.viewport,
            origin,
            radius,
        )?
        else {
            return None;
        };
        let pts = b.edge_points(e);
        let project = self.camera.projector(origin, radius, self.aspect());
        let to_px = |n: [f64; 2]| [0.5 * n[0] * self.viewport[0], 0.5 * n[1] * self.viewport[1]];
        let at = to_px(ndc);
        let mut walked = 0.0;
        let mut best: Option<(f64, f64)> = None;
        for w in pts.windows(2) {
            let len = super::dist3(w[0], w[1]);
            if let (Some(a), Some(c)) = (project(w[0]).map(to_px), project(w[1]).map(to_px)) {
                let (d, t) = super::seg_dist(a, c, at);
                if best.is_none_or(|(bd, _)| d < bd) {
                    best = Some((d, walked + t * len));
                }
            }
            walked += len;
        }
        let (_, along) = best?;
        Some((e, (along / walked.max(1e-300)).clamp(0.0, 1.0)))
    }

    /// The squared section of a duct under the pointer and the four tied
    /// corners of a face on it (KoflCraft's `section_under`).
    pub fn block_section_under(&self, ndc: [f64; 2]) -> Option<SectionFace> {
        let b = self.blocking.as_ref()?;
        let (start, dir) = self.camera.ray(ndc, self.aspect());
        let (_, hit) = b.walls.ray(v3(start.into()), v3(dir.into()))?;
        kb::section_under(&b.walls, hit.point)
    }

    /// What the pointer would build or cut with the editor's tool: the
    /// section under it (Section), the outside face or with `front` its
    /// front (Extrude), the cut through the edge under it (Split), the
    /// block a click on the face under it connects or with `front`
    /// (Shift) the weld onto it (Connect).
    pub fn block_preview(&self, ndc: [f64; 2], front: bool) -> Option<Preview> {
        let b = self.blocking.as_ref()?;
        match b.tool {
            super::Tool::Section => {
                let s = self.block_section_under(ndc)?;
                Some(Preview::Section {
                    surface: s.surface,
                    corners: s.corners.clone().map(|c| a3(c.0)),
                    ties: Box::new(s.corners.map(|c| c.1)),
                    outline: s.section.points.iter().map(|p| a3(*p)).collect(),
                })
            }
            super::Tool::Extrude => {
                let face = self.block_outside_face(ndc)?;
                let faces = if front {
                    kb::front_of(&b.file, &b.walls, face)
                } else {
                    vec![face]
                };
                let quads = faces
                    .iter()
                    .map(|f| f.map(|v| b.file.vertices.get(v).copied().unwrap_or_default()))
                    .collect();
                Some(Preview::Faces { faces, quads })
            }
            super::Tool::Split => {
                let (edge, at) = self.block_edge_under(ndc)?;
                let quads = kb::split_preview(&b.file, edge, at).ok()?;
                Some(Preview::Cut { edge, at, quads })
            }
            super::Tool::Connect => {
                let face = self.block_outside_face(ndc)?;
                Some(b.connect_preview(face, front))
            }
            _ => None,
        }
    }

    /// How far a drag from `from` to `to` (points of the view) pulls a
    /// face at `centre` with unit `normal`: the pointer read against the
    /// normal in space, or with `sweep` along the duct's line from the
    /// centre. Signed: along the normal is ahead.
    fn block_pull(
        &mut self,
        centre: DVec3,
        normal: DVec3,
        sweep: bool,
        from: [f64; 2],
        to: [f64; 2],
    ) -> Option<f64> {
        let aspect = self.aspect();
        if !sweep {
            let at = |ndc| {
                let (o, d) = self.camera.ray(ndc, aspect);
                line_param(centre, normal, o, d)
            };
            return Some(at(to)? - at(from)?);
        }
        let (origin, radius) = self.block_scene();
        let b = self.blocking.as_mut()?;
        let c = centre.to_array();
        if b.duct.as_ref().is_none_or(|(at, _)| dist3_sq(*at, c) > 0.0) {
            let reach = 2.0 * radius.max(b.size());
            let line = kb::duct_line(&b.walls, v3(c), v3(normal.to_array()), reach, reach);
            b.duct = Some((c, line));
        }
        let (_, line) = b.duct.as_ref()?;
        let project = self.camera.projector(origin, radius, aspect);
        let px = self.viewport;
        let to_px = |n: [f64; 2]| [0.5 * n[0] * px[0], 0.5 * n[1] * px[1]];
        let along = |ndc: [f64; 2]| {
            let at = to_px(ndc);
            let mut best: Option<(f64, f64)> = None;
            for w in line.windows(2) {
                let (Some(a), Some(c)) = (
                    project(a3(w[0].1)).map(to_px),
                    project(a3(w[1].1)).map(to_px),
                ) else {
                    continue;
                };
                let (d, t) = super::seg_dist(a, c, at);
                if best.is_none_or(|(bd, _)| d < bd) {
                    best = Some((d, w[0].0 + t * (w[1].0 - w[0].0)));
                }
            }
            best.map(|x| x.1)
        };
        let ahead = along(to)? - along(from)?;
        Some(ahead)
    }

    /// How far a drag from `from` to `to` grows the face `face` (four
    /// corners) by the way it would grow: its normal in space, or the
    /// duct's line for a sweep.
    pub fn block_grow_distance(
        &mut self,
        face: &[Corner; 4],
        straight: bool,
        from: [f64; 2],
        to: [f64; 2],
    ) -> Option<f64> {
        let (c, n, way) = self
            .blocking
            .as_mut()?
            .face_frame("block.grow", face, straight)?;
        self.block_pull(c, n, way == GrowWay::Sweep, from, to)
    }

    /// How far a drag from `from` to `to` extrudes the outside faces
    /// `faces`: along their mean outward normal, or along the duct when a
    /// duct's section surrounds one.
    pub fn block_extrude_distance(
        &mut self,
        faces: &[[usize; 4]],
        straight: bool,
        from: [f64; 2],
        to: [f64; 2],
    ) -> Option<f64> {
        let (c, n, sweep) = self.blocking.as_mut()?.faces_frame(faces, straight)?;
        self.block_pull(c, n, sweep, from, to)
    }

    /// The pieces the tools need of a section under a point of the wall:
    /// its four corners as new tied corners.
    pub fn block_section_at(&self, at: [f64; 3]) -> Option<[Corner; 4]> {
        let b = self.blocking.as_ref()?;
        let s = kb::section_under(&b.walls, v3(at))?;
        Some(s.corners.map(|(p, tie)| Corner::New {
            at: a3(p),
            tie: Some(tie),
        }))
    }
}

fn dist3_sq(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|k| (a[k] - b[k]).powi(2)).sum()
}
