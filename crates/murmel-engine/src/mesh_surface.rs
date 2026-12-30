//! The surface of a volume mesh, shown as a geometry of its own (the
//! maintainer's cards of 2026-12-30): the faces only one cell has, in one
//! colour outside and another inside, as an STL file of the same case
//! would look. It is the item `geometry:surface`, a row in the model tree
//! beside the STL and STEP geometries, with its own eye, look, colours,
//! opacity and material.
//!
//! It takes the place of the mesh: both cover the same faces, so showing
//! one hides the other ([`Display::show_mesh_surface`]). It is drawn by
//! the mesh's own path ([`crate::surface`]), on all threads and with the
//! previews of a clip drag, from a view of the display
//! (`Display::surface_view`) with these differences:
//!
//! - a flat clip plane cuts it open and closes nothing, so one looks into
//!   the hollow shell; faces between two cells are never drawn, whatever
//!   is hidden beside them;
//! - its colour does not follow the colouring of the mesh: a slice may
//!   show a field inside a plain grey shell;
//! - it draws no lines unless asked ([`SurfaceLines`]);
//! - *Outer shell only* leaves out the walls of what stands inside the
//!   mesh ([`inner_faces`]).
//!
//! Finding the boundary as the faces of one cell, and telling the shells
//! apart by the sign of the volume they enclose (the divergence theorem)
//! and by the solid angle they fill about a point (A. Van Oosterom,
//! J. Strackee, "The solid angle of a plane triangle", IEEE Transactions
//! on Biomedical Engineering 30, 1983), are textbook methods; the search
//! for patents of 2026-12-30 is recorded in [`crate::sides`].

use std::collections::BTreeMap;
use std::sync::Arc;

use murmel_mesh::{Mesh, NO_CELL};
use serde::{Deserialize, Serialize};

use crate::display::{ColorBy, Display, Item};
use crate::extract::MeshLook;
use crate::geometry::{Geometry, SEE_THROUGH};
use crate::theme::{Rgb, Tokens};

/// The name of the surface among the geometries: `geometry:surface`.
pub const SURFACE: &str = "surface";

/// The lines drawn on the surface.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SurfaceLines {
    #[default]
    None,
    /// Creases, patch borders and open borders.
    Features,
    /// The edges of every face.
    Mesh,
}

impl SurfaceLines {
    pub const ALL: [SurfaceLines; 3] = [
        SurfaceLines::None,
        SurfaceLines::Features,
        SurfaceLines::Mesh,
    ];

    pub fn key(self) -> &'static str {
        match self {
            SurfaceLines::None => "none",
            SurfaceLines::Features => "features",
            SurfaceLines::Mesh => "mesh",
        }
    }
}

/// What colours the outside of the surface.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SurfacePaint {
    /// One colour: the item's, else that of every geometry.
    #[default]
    Solid,
    /// Each patch in its colour.
    Patch,
}

impl SurfacePaint {
    pub const ALL: [SurfacePaint; 2] = [SurfacePaint::Solid, SurfacePaint::Patch];

    pub fn key(self) -> &'static str {
        match self {
            SurfacePaint::Solid => "solid",
            SurfacePaint::Patch => "patch",
        }
    }
}

/// How the surface of the open volume mesh is drawn (`geometry.surface`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MeshSurface {
    /// Whether it is drawn, in place of the mesh.
    pub shown: bool,
    /// Whether it was the last of the two to show: the one that comes
    /// back when both are hidden.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub last: bool,
    pub look: MeshLook,
    /// Whether the look was set, by the first results shown or by you
    /// ([`Geometry::switched`]).
    pub switched: bool,
    pub opacity: f32,
    pub lines: SurfaceLines,
    /// Leave out the walls of what stands inside the mesh.
    pub outer_only: bool,
    pub color: SurfacePaint,
}

impl Default for MeshSurface {
    fn default() -> Self {
        MeshSurface {
            shown: false,
            last: false,
            look: MeshLook::Faces,
            switched: false,
            opacity: SEE_THROUGH,
            lines: SurfaceLines::None,
            outer_only: false,
            color: SurfacePaint::Solid,
        }
    }
}

impl MeshSurface {
    pub(crate) fn is_default(&self) -> bool {
        *self == MeshSurface::default()
    }

    /// The surface of a mesh just opened: the choices stay, its look
    /// starts afresh, and it shows when `start` says so.
    pub(crate) fn for_new_mesh(self, start: bool) -> MeshSurface {
        MeshSurface {
            shown: start,
            last: start,
            look: MeshLook::Faces,
            switched: false,
            ..self
        }
    }

    /// Its eye, look and opacity as those of any geometry.
    fn as_geometry(&self) -> Geometry {
        Geometry {
            shown: self.shown,
            look: self.look,
            switched: self.switched,
            opacity: self.opacity,
        }
    }

    /// Take the look results ask for, once
    /// ([`Geometry::switch_for_results`]).
    pub(crate) fn switch_for_results(&mut self, results: bool, on_results: MeshLook) {
        let mut g = self.as_geometry();
        if g.switch_for_results(results, on_results) {
            (self.look, self.switched) = (g.look, g.switched);
        }
    }
}

/// Which faces *Outer shell only* leaves out, found once per mesh
/// ([`inner_faces`]).
#[derive(Clone, Debug)]
pub struct InnerFaces {
    /// The cells, nodes and boundary polygons of the mesh they are of:
    /// an overview takes another mesh while it reads blocks.
    of: [usize; 3],
    faces: Arc<Vec<bool>>,
}

impl PartialEq for InnerFaces {
    fn eq(&self, other: &InnerFaces) -> bool {
        self.of == other.of && Arc::ptr_eq(&self.faces, &other.faces)
    }
}

impl Display {
    /// Whether the surface of the volume mesh is drawn in place of the
    /// mesh. A surface model is its own surface and has no other.
    pub fn mesh_surface_on(&self) -> bool {
        self.mesh_surface.shown && !self.surface_model
    }

    /// Show the surface (and hide the mesh, whose faces it covers), or
    /// hide it.
    pub fn show_mesh_surface(&mut self, on: bool) {
        self.mesh_surface.shown = on;
        if on {
            self.mesh_surface.last = true;
            self.geometry.shown = false;
        }
    }

    /// Show the mesh (and hide its surface), or hide it.
    pub fn show_mesh(&mut self, on: bool) {
        self.geometry.shown = on;
        if on {
            self.mesh_surface.last = false;
            self.mesh_surface.shown = false;
        }
    }

    /// Whether the surface stands for the case: it shows, or both are
    /// hidden and it showed last.
    pub fn surface_stands(&self) -> bool {
        !self.surface_model && !self.geometry.shown && self.mesh_surface.last
    }

    /// Show whichever of the two stands for the case.
    pub(crate) fn show_case(&mut self) {
        if self.surface_stands() {
            self.show_mesh_surface(true);
        } else {
            self.show_mesh(true);
        }
    }

    /// The eye, look and opacity of what stands for the case: its
    /// surface while that shows, else the mesh.
    pub(crate) fn case(&self) -> Geometry {
        if self.mesh_surface_on() {
            self.mesh_surface.as_geometry()
        } else {
            self.geometry
        }
    }

    /// The colour of the surface's outside in one colour.
    pub fn mesh_surface_color(&self, tokens: &Tokens) -> Rgb {
        self.colors
            .get(&Item::MeshSurface)
            .copied()
            .unwrap_or(tokens.mesh.field.geometry)
    }

    /// Whether the edges of the case's faces are drawn: not those of a
    /// surface without lines.
    pub(crate) fn case_lines(&self) -> bool {
        !self.mesh_surface_on()
            || !self.render_mode.faces()
            || self.outline_mesh()
            || self.mesh_surface.lines != SurfaceLines::None
    }

    /// Whether the surface draws its feature lines over its faces.
    pub(crate) fn surface_features(&self) -> bool {
        self.mesh_surface_on() && self.mesh_surface.lines == SurfaceLines::Features
    }

    /// The display the faces of the surface are built from: coloured by
    /// itself, two-sided, whatever the mesh is coloured by.
    pub(crate) fn surface_view(&self, tokens: &Tokens) -> Display {
        let mut d = self.clone();
        d.color_by = match self.mesh_surface.color {
            SurfacePaint::Solid => {
                d.colors = BTreeMap::from([(Item::Mesh, self.mesh_surface_color(tokens))]);
                ColorBy::Solid
            }
            SurfacePaint::Patch => {
                // a patch whose colour is off takes the surface's
                d.colors.insert(Item::Mesh, self.mesh_surface_color(tokens));
                ColorBy::Patch
            }
        };
        d.sides.mesh = true;
        match self.sides.inside.get(&Item::MeshSurface) {
            Some(&c) => d.sides.inside.insert(Item::Mesh, c),
            None => d.sides.inside.remove(&Item::Mesh),
        };
        if self.sides.swapped.contains(&Item::MeshSurface) {
            d.sides.swapped.insert(Item::Mesh);
        } else {
            d.sides.swapped.remove(&Item::Mesh);
        }
        d
    }

    /// Whether `mesh` holds only the blocks an overview read, so a face
    /// of one cell may be where the next block starts.
    pub(crate) fn reads_blocks(&self, mesh: &Mesh) -> bool {
        self.block_boxes.is_some() && mesh.cell_count() > 0
    }

    /// Whether the surface leaves out boundary face `face` (a distinct
    /// face, or a boundary polygon of a mesh without cells).
    pub(crate) fn leaves_out(&self, face: usize) -> bool {
        self.mesh_surface.outer_only
            && self
                .inner_faces
                .as_ref()
                .is_some_and(|i| i.faces.get(face).copied().unwrap_or(false))
    }
}

/// Find the faces *Outer shell only* leaves out when it is on, and keep
/// them while the mesh stays. The blocks an overview reads for its
/// regions are parts cut out of the mesh, whose shells tell nothing: none
/// is left out of those.
pub(crate) fn ensure(display: &mut Display, mesh: &Mesh) {
    if !display.mesh_surface_on() || !display.mesh_surface.outer_only {
        return;
    }
    let of = [mesh.cell_count(), mesh.points.len(), mesh.boundary.len()];
    if display.inner_faces.as_ref().is_none_or(|i| i.of != of) {
        let faces = if display.reads_blocks(mesh) {
            Vec::new()
        } else {
            inner_faces(mesh)
        };
        display.inner_faces = Some(InnerFaces {
            of,
            faces: Arc::new(faces),
        });
    }
}

/// The number of a boundary face in [`inner_faces`], its corners and the
/// cell it belongs to.
struct Face<'a> {
    id: usize,
    nodes: &'a [u32],
    cell: u32,
}

/// The boundary faces of `mesh`: those only one cell has, by their
/// distinct face; without cells its boundary polygons.
fn boundary(mesh: &Mesh) -> Vec<Face<'_>> {
    if mesh.cell_count() == 0 {
        return mesh
            .boundary
            .iter()
            .enumerate()
            .map(|(id, nodes)| Face {
                id,
                nodes,
                cell: NO_CELL,
            })
            .collect();
    }
    let n = mesh.face_owner.len().min(mesh.face_neighbour.len());
    (0..n)
        .filter(|&u| mesh.face_neighbour[u] == NO_CELL && mesh.face_owner[u] != NO_CELL)
        .map(|u| Face {
            id: u,
            nodes: mesh.face_nodes(u),
            cell: mesh.face_owner[u],
        })
        .collect()
}

/// Which boundary faces belong to walls inside the mesh. The boundary
/// falls into pieces that share no node. Turned out of its cells, the
/// outside of a part encloses a positive volume, the wall of a hole in
/// it a negative one; what lies in such a hole without touching it (a
/// part of its own) is inside too. A body that touches the outside is
/// one piece with it and stays. Indexed by distinct face (by boundary
/// polygon without cells).
fn inner_faces(mesh: &Mesh) -> Vec<bool> {
    let faces = boundary(mesh);
    let mut out = vec![
        false;
        if mesh.cell_count() == 0 {
            mesh.boundary.len()
        } else {
            mesh.face_owner.len()
        }
    ];
    // Union-find over the nodes.
    let mut up: Vec<u32> = (0..mesh.points.len() as u32).collect();
    fn root(up: &mut [u32], mut i: u32) -> u32 {
        while up[i as usize] != i {
            up[i as usize] = up[up[i as usize] as usize];
            i = up[i as usize];
        }
        i
    }
    let whole = |f: &Face<'_>| {
        f.nodes.len() >= 3 && f.nodes.iter().all(|&i| (i as usize) < mesh.points.len())
    };
    for f in faces.iter().filter(|f| whole(f)) {
        let a = root(&mut up, f.nodes[0]);
        for &i in &f.nodes[1..] {
            let b = root(&mut up, i);
            up[b as usize] = a;
        }
    }
    // The pieces, with their volume and box.
    struct Piece {
        volume: f64,
        lo: [f64; 3],
        hi: [f64; 3],
        faces: Vec<usize>,
    }
    let o = mesh.bounds().center();
    let at = |i: u32| {
        let p = mesh.points[i as usize];
        [p[0] - o[0], p[1] - o[1], p[2] - o[2]]
    };
    let mut pieces: BTreeMap<u32, Piece> = BTreeMap::new();
    for (k, f) in faces.iter().enumerate().filter(|(_, f)| whole(f)) {
        let piece = pieces.entry(root(&mut up, f.nodes[0])).or_insert(Piece {
            volume: 0.0,
            lo: [f64::INFINITY; 3],
            hi: [f64::NEG_INFINITY; 3],
            faces: Vec::new(),
        });
        let pts: Vec<[f64; 3]> = f.nodes.iter().map(|&i| at(i)).collect();
        for p in &pts {
            for d in 0..3 {
                piece.lo[d] = piece.lo[d].min(p[d]);
                piece.hi[d] = piece.hi[d].max(p[d]);
            }
        }
        let six: f64 = (1..pts.len() - 1)
            .map(|k| dot(pts[0], cross(pts[k], pts[k + 1])))
            .sum();
        piece.volume += if turned(mesh, f, &pts, o) { -six } else { six };
        piece.faces.push(k);
    }
    let pieces: Vec<Piece> = pieces.into_values().collect();
    // Without cells the file's winding tells, and it may be inwards as a
    // whole: the piece with the largest volume is an outside.
    let sign = pieces
        .iter()
        .map(|p| p.volume)
        .filter(|_| mesh.cell_count() == 0)
        .fold(0.0_f64, |a, v| if v.abs() > a.abs() { v } else { a });
    let hole = |p: &Piece| {
        if sign < 0.0 {
            p.volume > 0.0
        } else {
            p.volume < 0.0
        }
    };
    let holes: Vec<&Piece> = pieces.iter().filter(|p| hole(p)).collect();
    for p in &pieces {
        let within = || {
            holes.iter().any(|h| {
                (0..3).all(|d| h.lo[d] <= p.lo[d] && p.hi[d] <= h.hi[d]) && {
                    let q = at(faces[p.faces[0]].nodes[0]);
                    let angle: f64 = h
                        .faces
                        .iter()
                        .map(|&k| {
                            let f = &faces[k];
                            let pts: Vec<[f64; 3]> = f.nodes.iter().map(|&i| at(i)).collect();
                            let a = (1..pts.len() - 1)
                                .map(|k| solid_angle(q, pts[0], pts[k], pts[k + 1]))
                                .sum::<f64>();
                            if turned(mesh, f, &pts, o) { -a } else { a }
                        })
                        .sum();
                    // 4π inside, 0 outside
                    angle.abs() > 2.0 * std::f64::consts::PI
                }
            })
        };
        if hole(p) || (!holes.is_empty() && within()) {
            for &k in &p.faces {
                out[faces[k].id] = true;
            }
        }
    }
    out
}

/// Whether face `f`, with corners `pts` relative to `o`, is wound so its
/// front looks into its cell.
fn turned(mesh: &Mesh, f: &Face<'_>, pts: &[[f64; 3]], o: [f64; 3]) -> bool {
    if f.cell == NO_CELL {
        return false;
    }
    let mut n = [0.0; 3];
    for k in 1..pts.len() - 1 {
        let c = cross(sub(pts[k], pts[0]), sub(pts[k + 1], pts[0]));
        n = [n[0] + c[0], n[1] + c[1], n[2] + c[2]];
    }
    let c = sub(crate::surface::cell_mean(mesh, f.cell as usize), o);
    crate::sides::looks_in(pts, n, c)
}

/// The solid angle triangle `a`, `b`, `c` fills about `q`, positive when
/// `q` lies behind it (Van Oosterom and Strackee 1983).
fn solid_angle(q: [f64; 3], a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> f64 {
    let (a, b, c) = (sub(a, q), sub(b, q), sub(c, q));
    let (la, lb, lc) = (dot(a, a).sqrt(), dot(b, b).sqrt(), dot(c, c).sqrt());
    let y = dot(a, cross(b, c));
    let x = la * lb * lc + dot(a, b) * lc + dot(b, c) * la + dot(c, a) * lb;
    2.0 * y.atan2(x)
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clip::{Clip, ClipMode};
    use crate::surface::Surface;
    use murmel_mesh::{CellKind, Patch, PatchRole, Polygons};
    use std::collections::HashMap;

    /// The unit cubes `keep` names out of a box of `n` × `n` × `n`, as
    /// one mesh: patch `outside` on the box, patch `inside` on every
    /// other wall; every second face wound inwards.
    fn cubes(n: u32, keep: impl Fn(u32, u32, u32) -> bool) -> Mesh {
        let m = n + 1;
        let node = |i: u32, j: u32, k: u32| i + m * (j + m * k);
        let hex: [[[u32; 3]; 4]; 6] = [
            [[0, 0, 0], [0, 0, 1], [0, 1, 1], [0, 1, 0]],
            [[1, 0, 0], [1, 1, 0], [1, 1, 1], [1, 0, 1]],
            [[0, 0, 0], [1, 0, 0], [1, 0, 1], [0, 0, 1]],
            [[0, 1, 0], [0, 1, 1], [1, 1, 1], [1, 1, 0]],
            [[0, 0, 0], [0, 1, 0], [1, 1, 0], [1, 0, 0]],
            [[0, 0, 1], [1, 0, 1], [1, 1, 1], [0, 1, 1]],
        ];
        let mut mesh = Mesh::default();
        for k in 0..m {
            for j in 0..m {
                for i in 0..m {
                    mesh.points.push([f64::from(i), f64::from(j), f64::from(k)]);
                }
            }
        }
        let mut ids: HashMap<Vec<u32>, u32> = HashMap::new();
        let mut outside = Vec::new();
        let (mut distinct, mut boundary) = (Polygons::new(), Polygons::new());
        mesh.cell_faces = vec![0];
        let mut cell = 0;
        for (i, j, k) in (0..n * n * n).map(|x| (x % n, x / n % n, x / (n * n))) {
            if !keep(i, j, k) {
                continue;
            }
            for f in &hex {
                let mut nodes = f.map(|[a, b, c]| node(i + a, j + b, k + c));
                let mut key = nodes.to_vec();
                key.sort_unstable();
                let id = *ids.entry(key).or_insert_with(|| {
                    let id = mesh.face_owner.len() as u32;
                    if id % 2 == 1 {
                        nodes.reverse();
                    }
                    distinct.push(nodes);
                    mesh.face_owner.push(cell);
                    mesh.face_neighbour.push(NO_CELL);
                    let on = |d: usize| {
                        let v = f.map(|p| p[d] + [i, j, k][d]);
                        v == [0; 4] || v == [n; 4]
                    };
                    outside.push((0..3).any(on));
                    id
                });
                if mesh.face_owner[id as usize] != cell {
                    mesh.face_neighbour[id as usize] = cell;
                }
                mesh.cell_face_id.push(id);
                mesh.cell_face_flip.push(false);
            }
            mesh.cell_faces.push(mesh.cell_face_id.len() as u32);
            cell += 1;
        }
        for (u, &out) in outside.iter().enumerate() {
            if mesh.face_neighbour[u] == NO_CELL {
                mesh.face_boundary.push(boundary.len() as u32);
                boundary.push(distinct.get(u).iter().copied());
                mesh.boundary_patch.push(u32::from(!out));
                mesh.boundary_owner.push(mesh.face_owner[u]);
                mesh.boundary_face_id.push(u as u32);
            } else {
                mesh.face_boundary.push(NO_CELL);
            }
        }
        mesh.unique_faces = distinct.len();
        mesh.distinct = distinct;
        mesh.boundary = boundary;
        mesh.cell_zone = vec![0; cell as usize];
        mesh.cell_kind = vec![CellKind::Hexahedron; cell as usize];
        mesh.zones = vec!["fluid".into()];
        let faces = std::mem::take(&mut mesh.boundary_patch);
        let named = |n: &str| Patch::new(n, PatchRole::Wall);
        mesh.set_patches(vec![named("outside"), named("inside")], faces);
        mesh
    }

    fn surface() -> Display {
        let mut d = Display::default();
        d.show_mesh_surface(true);
        d
    }

    fn build(mesh: &Mesh, d: &mut Display) -> Surface {
        ensure(d, mesh);
        Surface::build(mesh, &Tokens::builtin().unwrap(), d)
    }

    /// Invariant (cards 2, 3 and 8 of 2026-12-30): the surface is the
    /// faces of one cell, whatever is hidden beside them and however a
    /// plane cuts: a flat plane leaves the shell open, where the mesh is
    /// closed by the cells it lays open, and hiding a zone or a crinkle
    /// cut lays no face between cells open. Each face shows the inside
    /// colour to its cell, on a body inside the mesh too. Breaks when a
    /// section or an interior face gets into the surface's polygons; the
    /// picture tests show one closed channel.
    #[test]
    fn the_surface_is_a_hollow_shell() {
        let mesh = cubes(5, |i, j, k| [i, j, k] != [2, 2, 2]);
        let whole = 6 * 25 + 6;
        let mut d = surface();
        let s = build(&mesh, &mut d);
        assert_eq!((s.faces, s.open_faces), (whole, 0));
        assert!(s.edge_positions.is_empty(), "no lines unless asked");
        assert_eq!(s.inside.len(), s.positions.len());
        for t in s.indices.as_chunks::<3>().0 {
            let p = t.map(|i| s.positions[i as usize].map(f64::from));
            let n = cross(sub(p[1], p[0]), sub(p[2], p[0]));
            // cells are on the inner side of the box, on the outer of
            // the hole about the centre
            let hole = p.iter().all(|q| q.iter().all(|x| x.abs() < 0.6));
            assert_eq!(dot(n, p[0]) > 0.0, !hole);
        }
        for mode in [ClipMode::Flat, ClipMode::Crinkle] {
            d.clips = vec![Clip {
                origin: [2.6, 0.0, 0.0],
                normal: [1.0, 0.0, 0.0],
                mode,
                enabled: true,
                targets: Default::default(),
            }];
            let s = build(&mesh, &mut d);
            assert_eq!(s.open_faces, 0, "{mode:?} opens it");
            assert!(s.faces > 25 && s.faces < whole);
            d.show_mesh(true);
            assert!(build(&mesh, &mut d).open_faces > 0, "the mesh is closed");
            d.show_mesh_surface(true);
        }
    }

    /// Invariant (card 2): *Outer shell only* leaves out the wall of a
    /// hole and a part that lies free in it, and keeps a body that
    /// touches the outside and parts beside each other, whichever way
    /// the faces are wound; without cells (an overview) the winding of
    /// the file tells. Breaks when a sign or the test for lying in a
    /// hole turns round; no other test has a mesh with a hole.
    #[test]
    fn outer_shell_only_leaves_out_the_holes() {
        let ring = |i: u32, j: u32, k: u32| [i, j, k].iter().any(|&x| x == 0 || x == 4);
        let count = |m: &Mesh| {
            let mut d = surface();
            let all = build(m, &mut d).faces;
            d.mesh_surface.outer_only = true;
            (all, build(m, &mut d).faces)
        };
        let hole = cubes(5, ring);
        assert_eq!(count(&hole), (150 + 54, 150));
        let part = cubes(5, |i, j, k| ring(i, j, k) || [i, j, k] == [2, 2, 2]);
        assert_eq!(count(&part), (150 + 54 + 6, 150));
        let standing = cubes(5, |i, j, k| [i, j, k] != [2, 2, 0]);
        assert_eq!(count(&standing), (150 + 4, 150 + 4));
        let apart = cubes(5, |i, _, _| i != 2);
        assert_eq!(count(&apart).0, count(&apart).1);
        // without cells, wound outwards or inwards as a whole
        for inwards in [false, true] {
            let mut m = Mesh::default();
            m.points = part.points.clone();
            for f in boundary(&part) {
                let pts: Vec<[f64; 3]> = f.nodes.iter().map(|&i| part.points[i as usize]).collect();
                let mut nodes = f.nodes.to_vec();
                if turned(&part, &f, &pts, [0.0; 3]) != inwards {
                    nodes.reverse();
                }
                m.boundary.push(nodes);
                m.boundary_patch.push(0);
                m.boundary_face_id.push(NO_CELL);
                m.boundary_owner.push(NO_CELL);
            }
            assert_eq!(inner_faces(&m).iter().filter(|&&x| x).count(), 60);
        }
    }

    /// Invariant: the surface shows its own colour, or its patches' when
    /// asked, whatever the mesh is coloured by, takes the lines asked
    /// for, and the mesh and its surface never show together. Breaks
    /// when the surface follows the mesh's colouring; the tools' test
    /// sees no colours.
    #[test]
    fn the_surface_has_colours_and_lines_of_its_own() {
        let t = Tokens::builtin().unwrap();
        let mesh = cubes(3, |i, j, k| [i, j, k] != [1, 1, 1]);
        let mut d = surface();
        assert!(!d.geometry.shown);
        let colours = |s: &Surface| {
            let mut v: Vec<String> = s.colors.iter().map(|c| format!("{c:?}")).collect();
            v.sort();
            v.dedup();
            v
        };
        let grey = format!("{:?}", t.mesh.field.geometry.linear());
        for by in [
            ColorBy::Patch,
            ColorBy::Solid,
            ColorBy::Zone,
            ColorBy::Quality,
        ] {
            d.color_by = by;
            d.colors.insert(Item::Patch(0), Rgb([9, 9, 9]));
            assert_eq!(
                colours(&build(&mesh, &mut d)),
                std::slice::from_ref(&grey),
                "{by:?}"
            );
        }
        d.colors.insert(Item::MeshSurface, Rgb([1, 2, 3]));
        let own = format!("{:?}", Rgb([1, 2, 3]).linear());
        assert_eq!(colours(&build(&mesh, &mut d)), [own]);
        d.mesh_surface.color = SurfacePaint::Patch;
        assert_eq!(colours(&build(&mesh, &mut d)).len(), 2);
        d.mesh_surface.lines = SurfaceLines::Features;
        // the box and the hole have twelve creases of three and one edge
        assert_eq!(build(&mesh, &mut d).edges(), 12 * 3 + 12);
        d.mesh_surface.lines = SurfaceLines::Mesh;
        assert!(build(&mesh, &mut d).edges() > 48);
        d.show_mesh(true);
        assert!(!d.mesh_surface_on() && d.geometry.shown);
        d.surface_model = true;
        d.show_mesh_surface(true);
        assert!(!d.mesh_surface_on(), "an STL file is its own surface");
    }
}
