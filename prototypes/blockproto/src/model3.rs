//! The 3D blocking under edit: KoflCraft's block topology file in memory,
//! as in the 2D round, with what format 1.0 cannot hold beside it: the tie
//! of every corner (a sharp line, a triangle corner, the wall), the way of
//! every edge and its must-pass points.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use mesh_engine::block::{
    BlockFile, CurveFile, DistributionFile, EdgeChoices, EdgeFile, PatchFile, SurfaceFile, SurfaceShape, TopologyFile, check,
};
use mesh_engine::block_edit::{Edit, apply};
use mesh_io::handoff::PatchRole;
use serde::{Deserialize, Serialize};

use crate::surf::{Line3, Surf, V3, add3, at_fraction3, cross3, dist3, dot3, len3, lerp3, mean3, mul3, polyline_len3, sub3, unit3};

/// What a corner is tied to (decision card 7, answer B).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "on", rename_all = "snake_case")]
pub enum Tie3 {
    Free,
    /// A vertex where sharp lines end or meet: it does not move.
    Fixed {
        v: u32,
    },
    /// On a sharp line; it slides along it.
    Line {
        line: usize,
        s: f64,
    },
    /// A corner of a triangle of the wall.
    Vertex {
        v: u32,
    },
    /// On the wall; it slides on it.
    Wall,
}

impl Tie3 {
    pub fn on_surface(self) -> bool {
        self != Tie3::Free
    }
}

/// The recipe of an edge; `Line` reads from the lower to the higher vertex.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Route3 {
    Auto,
    Line {
        forward: bool,
    },
    Wall,
    Straight,
    /// Free in space through its must-pass points (round 4: the inner
    /// edges of an O-grid).
    Through,
}

/// What an edge does, from `a` to `b`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Way3 {
    Straight,
    Line { line: usize, s0: f64, s1: f64, forward: bool },
    Wall,
    Through,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pick3 {
    Old(usize),
    New(V3, Tie3),
}

#[derive(Clone, Copy)]
pub struct Ctx3<'a> {
    pub surf: &'a Surf,
    /// Cells on a new edge.
    pub cells: usize,
    /// The default rule for edges (decision card 8) is on.
    pub smart: bool,
    /// An edit that KoflCraft's check refuses is kept all the same (round
    /// 4): a step on the way, such as one block per section of a round
    /// pipe before its O-grid, need not be a blocking that can be meshed.
    pub lenient: bool,
}

impl Ctx3<'_> {
    pub fn lenient(self) -> Self {
        Self { lenient: true, ..self }
    }
}

/// What KoflCraft's check says against a blocking, if anything.
pub fn refused_by_check(doc: &Doc3) -> Option<String> {
    if doc.file.blocks.is_empty() {
        return None;
    }
    check(&doc.file).err().map(refusal)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Doc3 {
    pub file: TopologyFile,
    pub ties: BTreeMap<usize, Tie3>,
    pub routes: BTreeMap<(usize, usize), Route3>,
    /// Must-pass points of an edge, from its lower to its higher vertex.
    pub vias: BTreeMap<(usize, usize), Vec<V3>>,
}

pub fn key(a: usize, b: usize) -> (usize, usize) {
    (a.min(b), a.max(b))
}

/// The four edges of a hexahedron along each of its three axes.
pub const HEX_EDGES: [[(usize, usize); 4]; 3] = [
    [(0, 1), (3, 2), (4, 5), (7, 6)],
    [(0, 3), (1, 2), (4, 7), (5, 6)],
    [(0, 4), (1, 5), (2, 6), (3, 7)],
];
/// Its six faces, counter-clockwise seen from outside.
pub const HEX_FACES: [[usize; 4]; 6] = [[0, 3, 2, 1], [4, 5, 6, 7], [0, 1, 5, 4], [3, 7, 6, 2], [0, 4, 7, 3], [1, 2, 6, 5]];

/// A chord whose midpoint lies closer to the wall than this share of its
/// length runs on the wall by default; a face whose middle lies closer
/// than the second share of its mean side is a wall face.
const EDGE_ON_WALL: f64 = 0.3;
const FACE_ON_WALL: f64 = 0.2;
/// A face that is not yet part of a block lies on the wall when its middle
/// is closer to the wall than this share of its shortest side.
const FACE_OFF_WALL: f64 = 0.35;

fn refusal(e: mesh_engine::EngineError) -> String {
    e.message
}

pub(crate) fn sorted4(mut f: [usize; 4]) -> [usize; 4] {
    f.sort_unstable();
    f
}

/// Newell's normal of a ring of points (not unit).
pub fn ring_normal(p: &[V3]) -> V3 {
    let mut n = [0.0; 3];
    for i in 0..p.len() {
        n = add3(n, cross3(p[i], p[(i + 1) % p.len()]));
    }
    n
}

/// Turns `x` as the smallest turn that takes unit `a` to unit `b` does.
pub fn turn_as(a: V3, b: V3, x: V3) -> V3 {
    let v = cross3(a, b);
    let (s, c) = (len3(v), dot3(a, b));
    if s < 1e-12 {
        return x;
    }
    let k = mul3(v, 1.0 / s);
    add3(add3(mul3(x, c), mul3(cross3(k, x), s)), mul3(k, dot3(k, x) * (1.0 - c)))
}

/// What a point of the surface is tied to: a line corner, a sharp line, a
/// triangle corner or the wall; free when it is not on the surface.
pub fn tie_at(surf: &Surf, p: V3, tol: f64) -> (V3, Tie3) {
    if let Some(&v) = surf.line_corners.iter().find(|&&v| dist3(surf.pts[v as usize], p) < tol) {
        return (surf.pts[v as usize], Tie3::Fixed { v });
    }
    let line = surf
        .lines
        .iter()
        .enumerate()
        .map(|(i, l)| (i, l.closest(p)))
        .filter(|t| t.1.2 < tol)
        .min_by(|a, b| a.1.2.total_cmp(&b.1.2));
    if let Some((line, (s, q, _))) = line {
        return (q, Tie3::Line { line, s });
    }
    let (q, tri, d) = surf.closest(p);
    if d >= tol {
        return (p, Tie3::Free);
    }
    match surf.tris[tri].iter().find(|&&v| dist3(surf.pts[v as usize], p) < tol) {
        Some(&v) => (surf.pts[v as usize], Tie3::Vertex { v }),
        None => (q, Tie3::Wall),
    }
}

/// The sharp lines a tie lies on, with the arc length there.
fn line_params(surf: &Surf, tie: Tie3) -> Vec<(usize, f64)> {
    match tie {
        Tie3::Line { line, s } if line < surf.lines.len() => vec![(line, s)],
        Tie3::Fixed { v } | Tie3::Vertex { v } => surf
            .lines
            .iter()
            .enumerate()
            .filter_map(|(i, l)| l.verts.iter().position(|&w| w == v).map(|k| (i, l.s_of(k))))
            .collect(),
        _ => Vec::new(),
    }
}

impl Doc3 {
    pub fn empty() -> Self {
        let file =
            serde_json::from_str(r#"{"format":"koflcraft.block-topology","format_version":"1.0","vertices":[],"blocks":[],"patches":[]}"#)
                .expect("the empty topology is valid");
        Self {
            file,
            ties: BTreeMap::new(),
            routes: BTreeMap::new(),
            vias: BTreeMap::new(),
        }
    }
    pub fn p(&self, v: usize) -> V3 {
        self.file.vertices[v]
    }
    pub fn tie(&self, v: usize) -> Tie3 {
        self.ties.get(&v).copied().unwrap_or(Tie3::Free)
    }
    pub fn route(&self, a: usize, b: usize) -> Route3 {
        self.routes.get(&key(a, b)).copied().unwrap_or(Route3::Auto)
    }
    /// The must-pass points of an edge, read from `a` to `b`.
    pub fn via(&self, a: usize, b: usize) -> Vec<V3> {
        let mut v = self.vias.get(&key(a, b)).cloned().unwrap_or_default();
        if a > b {
            v.reverse();
        }
        v
    }
    pub fn corners(&self) -> BTreeSet<usize> {
        self.file.blocks.iter().flat_map(|b| b.vertices).collect()
    }
    /// Every edge once, lower index first.
    pub fn edges(&self) -> BTreeSet<(usize, usize)> {
        let mut out = BTreeSet::new();
        for b in &self.file.blocks {
            for (p, q) in HEX_EDGES.iter().flatten() {
                out.insert(key(b.vertices[*p], b.vertices[*q]));
            }
        }
        out
    }
    /// The faces only one block has: ring (seen from outside), block, face.
    pub fn boundary_faces(&self) -> Vec<([usize; 4], usize, usize)> {
        let mut count: BTreeMap<[usize; 4], usize> = BTreeMap::new();
        let rings = |b: &BlockFile| HEX_FACES.map(|f| f.map(|k| b.vertices[k]));
        for b in &self.file.blocks {
            for r in rings(b) {
                *count.entry(sorted4(r)).or_default() += 1;
            }
        }
        let mut out = Vec::new();
        for (i, b) in self.file.blocks.iter().enumerate() {
            for (f, r) in rings(b).into_iter().enumerate() {
                if count[&sorted4(r)] == 1 {
                    out.push((r, i, f));
                }
            }
        }
        out
    }
    /// The blocks that have the edge, with its axis there.
    pub fn edge_blocks(&self, a: usize, b: usize) -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        for (i, blk) in self.file.blocks.iter().enumerate() {
            for (axis, four) in HEX_EDGES.iter().enumerate() {
                if four.iter().any(|&(p, q)| key(blk.vertices[p], blk.vertices[q]) == key(a, b)) {
                    out.push((i, axis));
                }
            }
        }
        out
    }
    pub fn count_of(&self, a: usize, b: usize) -> Option<usize> {
        let (block, axis) = *self.edge_blocks(a, b).first()?;
        Some(self.file.blocks[block].cells[axis])
    }
    /// Edge to chain: the edges that must share a cell count.
    pub fn chains(&self) -> BTreeMap<(usize, usize), usize> {
        let edges: Vec<(usize, usize)> = self.edges().into_iter().collect();
        let index: BTreeMap<(usize, usize), usize> = edges.iter().enumerate().map(|(i, e)| (*e, i)).collect();
        let mut parent: Vec<usize> = (0..edges.len()).collect();
        fn find(p: &mut [usize], mut i: usize) -> usize {
            while p[i] != i {
                p[i] = p[p[i]];
                i = p[i];
            }
            i
        }
        for b in &self.file.blocks {
            for four in HEX_EDGES {
                let first = index[&key(b.vertices[four[0].0], b.vertices[four[0].1])];
                for (p, q) in &four[1..] {
                    let (ra, rb) = (
                        find(&mut parent, first),
                        find(&mut parent, index[&key(b.vertices[*p], b.vertices[*q])]),
                    );
                    parent[ra.max(rb)] = ra.min(rb);
                }
            }
        }
        let mut names: BTreeMap<usize, usize> = BTreeMap::new();
        edges
            .iter()
            .enumerate()
            .map(|(i, e)| {
                let root = find(&mut parent, i);
                let n = names.len();
                (*e, *names.entry(root).or_insert(n))
            })
            .collect()
    }
}

/// The lines both ties lie on, with the two arc lengths.
fn common_lines(surf: &Surf, t0: Tie3, t1: Tie3) -> Vec<(usize, f64, f64)> {
    let (l0, l1) = (line_params(surf, t0), line_params(surf, t1));
    l0.iter()
        .flat_map(|&(a, s0)| l1.iter().filter(move |b| b.0 == a).map(move |&(_, s1)| (a, s0, s1)))
        .collect()
}

/// The way of the edge from `a` to `b`: its recipe, else the default rule
/// (decision card 8): along a sharp line both ends lie on; else on the
/// wall when both ends are on the surface and the chord stays near it (or
/// the edge has must-pass points); else straight.
pub fn resolve3(doc: &Doc3, cx: &Ctx3, a: usize, b: usize) -> Way3 {
    let (lo, hi) = key(a, b);
    let route = doc.route(a, b);
    if route == Route3::Straight || (route == Route3::Auto && !cx.smart) {
        return Way3::Straight;
    }
    let (t_lo, t_hi) = (doc.tie(lo), doc.tie(hi));
    let on_surface = t_lo.on_surface() && t_hi.on_surface();
    let has_via = doc.vias.get(&(lo, hi)).is_some_and(|v| !v.is_empty());
    let line = |want: Option<bool>| {
        common_lines(cx.surf, t_lo, t_hi)
            .into_iter()
            .flat_map(|(l, s0, s1)| [true, false].into_iter().map(move |f| (l, s0, s1, f)))
            .filter(|&(_, _, _, f)| want.is_none_or(|w| w == f))
            .filter_map(|(l, s0, s1, f)| cx.surf.lines[l].path_len(s0, s1, f).map(|len| (l, s0, s1, f, len)))
            .min_by(|x, y| x.4.total_cmp(&y.4))
            .map(|(l, s0, s1, f, _)| {
                if a == lo {
                    Way3::Line {
                        line: l,
                        s0,
                        s1,
                        forward: f,
                    }
                } else {
                    Way3::Line {
                        line: l,
                        s0: s1,
                        s1: s0,
                        forward: !f,
                    }
                }
            })
    };
    let wall = || if on_surface { Way3::Wall } else { Way3::Straight };
    match route {
        Route3::Through => {
            if has_via {
                Way3::Through
            } else {
                Way3::Straight
            }
        }
        Route3::Line { forward } => line(Some(forward)).or_else(|| line(None)).unwrap_or(Way3::Straight),
        Route3::Wall => wall(),
        _ if has_via => wall(),
        _ => line(None).unwrap_or_else(|| {
            let (p, q) = (doc.p(lo), doc.p(hi));
            let chord = dist3(p, q);
            let near_wall = on_surface && chord > 0.0 && cx.surf.closest(lerp3(p, q, 0.5)).2 < EDGE_ON_WALL * chord;
            if near_wall && !passes_sharp_line(cx.surf, p, q) {
                Way3::Wall
            } else {
                Way3::Straight
            }
        }),
    }
}

/// Whether the path on the wall from `p` to `q` passes over a sharp line
/// between its ends: the wall's normal then turns by more than the angle
/// that makes a line sharp from one point of the path to the next. Such a
/// path runs round a corner of the wall or across the mouth of a branch,
/// and the rule leaves the edge straight.
fn passes_sharp_line(surf: &Surf, p: V3, q: V3) -> bool {
    let path = surf.wall_path(p, q);
    if path.len() < 4 {
        return false;
    }
    let normals: Vec<V3> = path[1..path.len() - 1].iter().map(|&x| surf.normal(surf.closest(x).1)).collect();
    let sharp = crate::demo3::CORNER_DEG.to_radians().cos();
    normals.windows(2).any(|w| dot3(w[0], w[1]) < sharp)
}

/// The polyline of the edge from `a` to `b`.
pub fn edge_points3(doc: &Doc3, cx: &Ctx3, a: usize, b: usize) -> Vec<V3> {
    let straight = vec![doc.p(a), doc.p(b)];
    match resolve3(doc, cx, a, b) {
        Way3::Straight => straight,
        Way3::Line { line, s0, s1, forward } => cx.surf.lines[line].path(s0, s1, forward).unwrap_or(straight),
        Way3::Wall => {
            let mut stops = vec![doc.p(a)];
            stops.extend(doc.via(a, b));
            stops.push(doc.p(b));
            let mut out = vec![stops[0]];
            for w in stops.windows(2) {
                out.extend(cx.surf.wall_path(w[0], w[1]).into_iter().skip(1));
            }
            out
        }
        Way3::Through => {
            let mut out = vec![doc.p(a)];
            out.extend(doc.via(a, b));
            out.push(doc.p(b));
            out
        }
    }
}

/// The inside of a four-sided patch from its sides (Coons): `bottom` and
/// `top` run the same way, `left` and `right` from bottom to top.
pub fn coons(bottom: &[V3], top: &[V3], left: &[V3], right: &[V3], n: usize) -> Vec<Vec<V3>> {
    let f = |k: usize| k as f64 / n as f64;
    let (p00, p10, p01, p11) = (bottom[0], bottom[bottom.len() - 1], top[0], top[top.len() - 1]);
    (0..=n)
        .map(|i| {
            let u = f(i);
            (0..=n)
                .map(|j| {
                    let v = f(j);
                    let ruled_v = lerp3(at_fraction3(bottom, u), at_fraction3(top, u), v);
                    let ruled_u = lerp3(at_fraction3(left, v), at_fraction3(right, v), u);
                    let bilinear = lerp3(lerp3(p00, p10, u), lerp3(p01, p11, u), v);
                    sub3(add3(ruled_v, ruled_u), bilinear)
                })
                .collect()
        })
        .collect()
}

/// The patch of a face given by its ring of corners.
pub fn face_patch(doc: &Doc3, cx: &Ctx3, ring: [usize; 4], n: usize) -> Vec<Vec<V3>> {
    let e = |a: usize, b: usize| edge_points3(doc, cx, ring[a], ring[b]);
    coons(&e(0, 1), &e(3, 2), &e(0, 3), &e(1, 2), n)
}

/// Whether a face lies on the wall: its corners are on the surface and its
/// middle is close to it.
pub fn on_wall(doc: &Doc3, cx: &Ctx3, ring: [usize; 4]) -> bool {
    if !ring.iter().all(|&v| doc.tie(v).on_surface()) {
        return false;
    }
    let middle = face_patch(doc, cx, ring, 2)[1][1];
    let side = (0..4).map(|k| dist3(doc.p(ring[k]), doc.p(ring[(k + 1) % 4]))).sum::<f64>() / 4.0;
    cx.surf.closest(middle).2 < FACE_ON_WALL * side
}

/// At most `most` of the points, evenly picked.
fn thin(p: &[V3], most: usize) -> Vec<V3> {
    if p.len() <= most {
        return p.to_vec();
    }
    (0..most).map(|k| p[k * (p.len() - 1) / (most - 1)]).collect()
}

/// Drop what no block uses, write edge curves and patches into the file
/// and check it with KoflCraft's own check.
pub(crate) fn rebuild(doc: &mut Doc3, cx: &Ctx3) -> Result<(), String> {
    compact(doc);
    let corners = doc.corners();
    let edges = doc.edges();
    doc.ties.retain(|v, _| corners.contains(v));
    doc.routes.retain(|e, _| edges.contains(e));
    doc.vias.retain(|e, v| edges.contains(e) && !v.is_empty());
    doc.file.edges.clear();
    for &(a, b) in &edges {
        let pts = edge_points3(doc, cx, a, b);
        if pts.len() > 2 {
            doc.file.edges.push(EdgeFile {
                vertices: [a, b],
                curve: CurveFile::Spline {
                    through: thin(&pts[1..pts.len() - 1], 60),
                },
                distribution: DistributionFile::Uniform,
            });
        }
    }
    let (mut wall, mut open) = (Vec::new(), Vec::new());
    for (ring, _, _) in doc.boundary_faces() {
        if on_wall(doc, cx, ring) { wall.push(ring) } else { open.push(ring) }
    }
    let patch = |name: &str, role, faces: Vec<[usize; 4]>| PatchFile {
        name: name.into(),
        role: Some(role),
        faces,
    };
    doc.file.patches = [patch("wall", PatchRole::Wall, wall), patch("open", PatchRole::Unspecified, open)]
        .into_iter()
        .filter(|p| !p.faces.is_empty())
        .collect();
    if doc.file.blocks.is_empty() {
        return Ok(());
    }
    match check(&doc.file) {
        Err(e) if !cx.lenient => Err(refusal(e)),
        _ => Ok(()),
    }
}

fn compact(doc: &mut Doc3) {
    let n = doc.file.vertices.len();
    let mut used = vec![false; n];
    for b in &doc.file.blocks {
        for &v in &b.vertices {
            used[v] = true;
        }
    }
    doc.file.edges.clear();
    doc.file.patches.clear();
    doc.file.surfaces.clear();
    if used.iter().all(|u| *u) {
        return;
    }
    let mut map = vec![usize::MAX; n];
    let mut next = 0;
    for v in 0..n {
        if used[v] {
            map[v] = next;
            next += 1;
        }
    }
    let mut k = 0;
    doc.file.vertices.retain(|_| {
        k += 1;
        used[k - 1]
    });
    for b in &mut doc.file.blocks {
        for v in &mut b.vertices {
            *v = map[*v];
        }
    }
    doc.ties = doc.ties.iter().filter(|t| used[*t.0]).map(|(v, t)| (map[*v], *t)).collect();
    let renumber = |e: &(usize, usize)| (used[e.0] && used[e.1]).then(|| (map[e.0], map[e.1]));
    doc.routes = doc.routes.iter().filter_map(|(e, r)| renumber(e).map(|e| (e, *r))).collect();
    doc.vias = doc.vias.iter().filter_map(|(e, v)| renumber(e).map(|e| (e, v.clone()))).collect();
}

/// One cell count per chain: that of its block with the lowest number.
pub(crate) fn harmonise(doc: &mut Doc3) {
    let chains = doc.chains();
    let mut count: BTreeMap<usize, usize> = BTreeMap::new();
    for i in 0..doc.file.blocks.len() {
        for (axis, four) in HEX_EDGES.iter().enumerate() {
            let v = doc.file.blocks[i].vertices;
            let chain = chains[&key(v[four[0].0], v[four[0].1])];
            let n = *count.entry(chain).or_insert(doc.file.blocks[i].cells[axis]);
            doc.file.blocks[i].cells[axis] = n;
        }
    }
}

pub(crate) fn place(d: &mut Doc3, pick: Pick3) -> Result<usize, String> {
    match pick {
        Pick3::Old(v) if d.corners().contains(&v) => Ok(v),
        Pick3::Old(_) => Err("That corner is not part of a block.".into()),
        Pick3::New(p, tie) => {
            d.file.vertices.push(p);
            let v = d.file.vertices.len() - 1;
            if tie != Tie3::Free {
                d.ties.insert(v, tie);
            }
            Ok(v)
        }
    }
}

/// A block on a lower and an upper face whose corners are paired already
/// (`lower[k]` under `upper[k]`, both round their face). It is made
/// right-handed, takes the cell counts of its neighbours and is added.
pub fn add_hex(doc: &Doc3, cx: &Ctx3, lower: &[Pick3; 4], upper: &[Pick3; 4]) -> Result<Doc3, String> {
    let mut d = doc.clone();
    let before = doc.corners();
    let mut v = [0usize; 8];
    for k in 0..4 {
        v[k] = place(&mut d, lower[k])?;
        v[k + 4] = place(&mut d, upper[k])?;
    }
    let distinct: BTreeSet<usize> = v.iter().copied().collect();
    if distinct.len() < 8 {
        return Err("A block needs eight different corners.".into());
    }
    let p = v.map(|i| d.file.vertices[i]);
    let size = (0..8).map(|k| dist3(p[k], mean3(&p))).fold(0.0, f64::max);
    if (0..8).any(|i| (0..i).any(|j| dist3(p[i], p[j]) < 1e-6 * size)) {
        return Err("Two corners of the block lie on the same point.".into());
    }
    if dot3(cross3(sub3(p[1], p[0]), sub3(p[3], p[0])), sub3(p[4], p[0])) < 0.0 {
        v = [v[0], v[3], v[2], v[1], v[4], v[7], v[6], v[5]];
    }
    let mut sorted = v;
    sorted.sort_unstable();
    if d.file.blocks.iter().any(|b| {
        let mut s = b.vertices;
        s.sort_unstable();
        s == sorted
    }) {
        return Err("A block on these eight corners exists already.".into());
    }
    let mut cells = [cx.cells.max(1); 3];
    for (axis, four) in HEX_EDGES.iter().enumerate() {
        let known: Vec<([usize; 2], usize)> = four
            .iter()
            .map(|&(a, b)| [v[a], v[b]])
            .filter(|e| before.contains(&e[0]) && before.contains(&e[1]))
            .filter_map(|e| d.count_of(e[0], e[1]).map(|n| (e, n)))
            .collect();
        if let Some(&(_, n)) = known.first() {
            cells[axis] = n;
            for (edge, m) in &known[1..] {
                if *m != n {
                    d.file = apply(&d.file, &Edit::SetCount { edge: *edge, cells: n }).map_err(refusal)?.0;
                }
            }
        }
    }
    if d.file.blocks.is_empty() {
        d.file.blocks.push(BlockFile {
            vertices: v,
            cells,
            domain: "fluid".into(),
        });
    } else {
        let edit = Edit::AddBlock {
            vertices: v,
            cells,
            domain: None,
            patch: Some("open".into()),
            role: Some(PatchRole::Unspecified),
        };
        d.file = apply(&d.file, &edit).map_err(refusal)?.0;
    }
    rebuild(&mut d, cx)?;
    Ok(d)
}

/// The order round a quad of four points given in any order: of the three
/// ways to walk them, the shortest.
pub fn ring_order(p: &[V3; 4]) -> [usize; 4] {
    [[0, 1, 2, 3], [0, 1, 3, 2], [0, 2, 1, 3]]
        .into_iter()
        .min_by(|a, b| {
            let len = |o: &[usize; 4]| (0..4).map(|k| dist3(p[o[k]], p[o[(k + 1) % 4]])).sum::<f64>();
            len(a).total_cmp(&len(b))
        })
        .unwrap_or([0, 1, 2, 3])
}

/// A block on eight corners clicked one by one: the first four are one
/// face in any order, the last four the face across in any order. Each
/// corner of the second face goes over the nearest of the first.
pub fn add_hex_by_corners(doc: &Doc3, cx: &Ctx3, picks: &[Pick3; 8]) -> Result<Doc3, String> {
    let at = |k: usize| match picks[k] {
        Pick3::Old(v) => doc.p(v),
        Pick3::New(p, _) => p,
    };
    let first = ring_order(&[at(0), at(1), at(2), at(3)]);
    let second = ring_order(&[at(4), at(5), at(6), at(7)]).map(|k| k + 4);
    let pairings = (0..4).flat_map(|turn| [false, true].into_iter().map(move |flip| (turn, flip)));
    let over = |turn: usize, flip: bool, k: usize| second[(turn + if flip { 4 - k } else { k }) % 4];
    let (turn, flip) = pairings
        .min_by(|x, y| {
            let cost = |t: &(usize, bool)| (0..4).map(|k| dist3(at(first[k]), at(over(t.0, t.1, k)))).sum::<f64>();
            cost(x).total_cmp(&cost(y))
        })
        .unwrap_or((0, false));
    let lower = first.map(|k| picks[k]);
    let upper = [0, 1, 2, 3].map(|k| picks[over(turn, flip, k)]);
    add_hex(doc, cx, &lower, &upper)
}

/// A closed section of the surface round a face, and where it is after a
/// march along the duct.
pub struct Sweep {
    c0: V3,
    n0: V3,
    c1: V3,
    n1: V3,
    section: Line3,
}

/// Where a sweep of a face with middle `centre` and `normal` starts: the
/// centre of the closed section its plane cuts round it. A face on a rim
/// has its section a hair inside the surface.
pub fn sweep_start(cx: &Ctx3, centre: V3, normal: V3) -> Option<V3> {
    let n0 = unit3(normal);
    let hair = 1e-5 * cx.surf.diag;
    [0.0, hair, -hair].into_iter().find_map(|off| {
        let origin = add3(centre, mul3(n0, off));
        let (loop0, c0) = cx.surf.section(origin, n0, origin)?;
        (loop0.closed && loop0.contains(origin, n0)).then_some(c0)
    })
}

/// The sweep of a face with middle `centre` and outward `normal` by
/// `distance`, if the plane of the face cuts a closed section round it.
pub fn sweep_of(cx: &Ctx3, centre: V3, normal: V3, distance: f64) -> Option<Sweep> {
    let n0 = unit3(normal);
    let c0 = sweep_start(cx, centre, n0)?;
    let (c1, n1) = cx.surf.march(c0, n0, distance);
    // The end may lie in the plane of a wall (a junction): then the section
    // a hair before it serves.
    let hair = 1e-5 * cx.surf.diag * distance.signum();
    let section = [0.0, -hair].into_iter().find_map(|off| {
        let at = add3(c1, mul3(n1, off));
        cx.surf.section(at, n1, at).filter(|s| s.0.closed).map(|s| s.0)
    })?;
    Some(Sweep { c0, n0, c1, n1, section })
}

/// How a face grows into a block.
pub enum Grow {
    /// A face on the wall is pulled off it, every corner along the wall's
    /// normal there.
    Pull,
    /// A face across a duct is swept along it.
    Sweep(Sweep),
    /// Moved as it is.
    Rigid,
}

/// The way a face grows by default (decision card 9): pulled off the wall
/// when it lies on it, swept when a closed section surrounds it, else
/// moved as it is. `rigid` asks for the last.
pub fn grow_kind(cx: &Ctx3, ring: &[(V3, Tie3)], normal: V3, distance: f64, rigid: bool) -> Grow {
    if rigid {
        return Grow::Rigid;
    }
    let pts: Vec<V3> = ring.iter().map(|r| r.0).collect();
    let c = mean3(&pts);
    let least = (0..pts.len())
        .map(|k| dist3(pts[k], pts[(k + 1) % pts.len()]))
        .fold(f64::INFINITY, f64::min);
    if ring.iter().all(|r| r.1.on_surface()) && cx.surf.closest(c).2 < FACE_OFF_WALL * least {
        return Grow::Pull;
    }
    sweep_of(cx, c, normal, distance).map_or(Grow::Rigid, Grow::Sweep)
}

/// The wall's normal at `p`, smoothed over the triangles near it that face
/// the way the triangle at `inside` does, and turned towards `want`.
fn wall_normal(surf: &Surf, p: V3, inside: V3, radius: f64, want: V3) -> V3 {
    let turned = |n: V3| if dot3(n, want) < 0.0 { mul3(n, -1.0) } else { n };
    let reference = turned(surf.normal(surf.closest(inside).1));
    let mut sum = [0.0; 3];
    // By the tree (round 4): a surface of real size has a million
    // triangles and a sweep asks this for every corner of every step.
    surf.near(p, radius, |t| {
        let [a, b, c] = surf.corners(t);
        if dist3(mean3(&[a, b, c]), p) < radius {
            let area = cross3(sub3(b, a), sub3(c, a));
            let n = turned(unit3(area));
            if dot3(n, reference) > 0.75 {
                sum = add3(sum, mul3(n, len3(area)));
            }
        }
    });
    if len3(sum) > 0.0 { unit3(sum) } else { reference }
}

/// A corner that arrives near a line corner or a line is put on it.
pub(crate) fn snap_to_lines(surf: &Surf, q: V3, tie: Tie3, reach: f64) -> (V3, Tie3) {
    let corner = surf
        .line_corners
        .iter()
        .map(|&v| (v, dist3(surf.pts[v as usize], q)))
        .filter(|t| t.1 < reach)
        .min_by(|a, b| a.1.total_cmp(&b.1));
    if let Some((v, _)) = corner {
        return (surf.pts[v as usize], Tie3::Fixed { v });
    }
    if matches!(tie, Tie3::Wall | Tie3::Vertex { .. }) {
        let line = surf
            .lines
            .iter()
            .enumerate()
            .map(|(i, l)| (i, l.closest(q)))
            .filter(|t| t.1.2 < reach)
            .min_by(|a, b| a.1.2.total_cmp(&b.1.2));
        if let Some((line, (s, p, _))) = line {
            return (p, Tie3::Line { line, s });
        }
    }
    (q, tie)
}

/// Where the corners `from` of a face or a front of faces (middle
/// `centre`, outward `normal`, mean side `side`) are after it grew by
/// `distance`. Pulled off the wall, a corner goes along the wall's normal.
/// In a sweep a corner on a sharp line stays on that line, a corner on the
/// wall stays on the wall, a free corner moves with the section; the far
/// face snaps to line corners and rims. Moved as it is, a corner that
/// arrives on the surface is tied to it.
pub fn grow_corners(cx: &Ctx3, from: &[(V3, Tie3)], centre: V3, normal: V3, side: f64, distance: f64, kind: &Grow) -> Vec<(V3, Tie3)> {
    let surf = cx.surf;
    let n = unit3(normal);
    let tol = 1e-6 * surf.diag;
    let arrive = |target: V3| {
        let reach = 0.03 * side;
        let line = surf
            .lines
            .iter()
            .enumerate()
            .map(|(i, l)| (i, l.closest(target)))
            .filter(|t| t.1.2 < reach)
            .min_by(|a, b| a.1.2.total_cmp(&b.1.2));
        if let Some((line, (s, q, _))) = line {
            let (q, t) = tie_at(surf, q, tol);
            return (
                q,
                if matches!(t, Tie3::Fixed { .. }) {
                    t
                } else {
                    Tie3::Line { line, s }
                },
            );
        }
        let (q, _, d) = surf.closest(target);
        if d < reach {
            let (q, t) = tie_at(surf, q, tol);
            (q, if t == Tie3::Free { Tie3::Wall } else { t })
        } else {
            (target, Tie3::Free)
        }
    };
    match kind {
        Grow::Rigid => from.iter().map(|&(p, _)| arrive(add3(p, mul3(n, distance)))).collect(),
        Grow::Pull => {
            let want = mul3(n, distance.signum());
            from.iter()
                .map(|&(p, _)| {
                    arrive(add3(
                        p,
                        mul3(wall_normal(surf, p, lerp3(p, centre, 0.15), 0.12 * side, want), distance.abs()),
                    ))
                })
                .collect()
        }
        Grow::Sweep(sw) => {
            let reach = 0.12 * side;
            // Where a corner is on the section plane through `c1`.
            let on_plane = |p: V3, tie: Tie3, c1: V3| {
                let moved = add3(c1, turn_as(sw.n0, sw.n1, sub3(p, sw.c0)));
                if !tie.on_surface() {
                    return (moved, Tie3::Free);
                }
                // On a sharp line: where that line passes the plane.
                let on_line = line_params(surf, tie)
                    .into_iter()
                    .filter_map(|(l, s0)| line_through_plane(&surf.lines[l], s0, c1, sw.n1).map(|(s, q)| (l, s, q)))
                    .filter(|t| dist3(t.2, moved) < 0.5 * side)
                    .min_by(|a, b| dist3(a.2, moved).total_cmp(&dist3(b.2, moved)));
                match on_line {
                    Some((line, s, q)) => (q, Tie3::Line { line, s }),
                    None => (surf.closest(sw.section.closest(moved).1).0, Tie3::Wall),
                }
            };
            let snapped = |(q, t): (V3, Tie3)| {
                let (q1, t1) = snap_to_lines(surf, q, t, reach);
                let (q2, fixed) = tie_at(surf, q1, tol);
                if matches!(fixed, Tie3::Fixed { .. }) {
                    (q2, fixed)
                } else {
                    (q1, t1)
                }
            };
            let first: Vec<(V3, Tie3)> = from.iter().map(|&(p, tie)| on_plane(p, tie, sw.c1)).collect();
            // A far face whose corners snap to the corners of lines (a
            // rim, a junction) moves there as a whole: the corners that
            // found no corner go to the plane the others moved to.
            let moves: Vec<f64> = first
                .iter()
                .filter(|c| c.1.on_surface())
                .map(|&c| dot3(sub3(snapped(c).0, c.0), sw.n1))
                .filter(|d| d.abs() > tol)
                .collect();
            if moves.is_empty() {
                return first.into_iter().map(|c| if c.1.on_surface() { snapped(c) } else { c }).collect();
            }
            let by = mul3(sw.n1, moves.iter().sum::<f64>() / moves.len() as f64);
            from.iter()
                .zip(&first)
                .map(|(&(p, tie), &c)| {
                    let s = snapped(c);
                    if !c.1.on_surface() || dist3(s.0, c.0) > tol {
                        s
                    } else {
                        snapped(on_plane(p, tie, add3(sw.c1, by)))
                    }
                })
                .collect()
        }
    }
}

pub fn mean_side(p: &[V3]) -> f64 {
    (0..p.len()).map(|k| dist3(p[k], p[(k + 1) % p.len()])).sum::<f64>() / p.len().max(1) as f64
}

/// The far corners of a block that grows from one face.
pub fn grow(cx: &Ctx3, ring: &[(V3, Tie3); 4], normal: V3, distance: f64, rigid: bool) -> [(V3, Tie3); 4] {
    let pts = ring.map(|r| r.0);
    let kind = grow_kind(cx, ring, normal, distance, rigid);
    let out = grow_corners(cx, ring, mean3(&pts), normal, mean_side(&pts), distance, &kind);
    [out[0], out[1], out[2], out[3]]
}

/// A grown corner as a pick: the block corner it landed on, else a new one.
pub fn pick_of(doc: &Doc3, grown: (V3, Tie3), reach: f64) -> Pick3 {
    let near = doc
        .corners()
        .into_iter()
        .map(|v| (v, dist3(doc.p(v), grown.0)))
        .filter(|t| t.1 < reach)
        .min_by(|a, b| a.1.total_cmp(&b.1));
    near.map_or(Pick3::New(grown.0, grown.1), |(v, _)| Pick3::Old(v))
}

/// A block on a face that is not part of a block yet (four picks round
/// it), grown by `distance` along the face's normal.
pub fn block_on_face(doc: &Doc3, cx: &Ctx3, lower: &[Pick3; 4], distance: f64, rigid: bool) -> Result<Doc3, String> {
    let ring = lower.map(|pick| match pick {
        Pick3::Old(v) => (doc.p(v), doc.tie(v)),
        Pick3::New(p, t) => (p, t),
    });
    let pts = ring.map(|r| r.0);
    let (_, normal) = ring_plane(&pts);
    let far = grow(cx, &ring, normal, distance, rigid);
    let reach = 0.05 * mean_side(&pts);
    add_hex(doc, cx, lower, &far.map(|g| pick_of(doc, g, reach)))
}

/// The faces on the outside that make one front with `ring`: joined to it
/// edge by edge, not on the wall, and facing nearly the same way.
pub fn front_of(doc: &Doc3, cx: &Ctx3, ring: [usize; 4]) -> Vec<[usize; 4]> {
    let normal = |r: &[usize; 4]| unit3(ring_normal(&r.map(|v| doc.p(v))));
    let n0 = normal(&ring);
    let open: Vec<[usize; 4]> = doc
        .boundary_faces()
        .into_iter()
        .map(|f| f.0)
        .filter(|r| dot3(normal(r), n0) > 0.8 && !on_wall(doc, cx, *r))
        .collect();
    let mut front = vec![ring];
    let mut grew = true;
    while grew {
        grew = false;
        for r in &open {
            if front.iter().any(|f| sorted4(*f) == sorted4(*r)) {
                continue;
            }
            let shares = front.iter().any(|f| r.iter().filter(|v| f.contains(v)).count() == 2);
            if shares {
                front.push(*r);
                grew = true;
            }
        }
    }
    front
}

/// A block on each of the faces `rings` (outside faces of blocks, seen
/// from outside), grown together by `distance`: one face extruded, or a
/// whole front swept along a duct.
pub fn extrude(doc: &Doc3, cx: &Ctx3, rings: &[[usize; 4]], distance: f64, rigid: bool) -> Result<Doc3, String> {
    let first = rings.first().ok_or("No face to grow from.")?;
    let verts: Vec<usize> = rings.iter().flatten().copied().collect::<BTreeSet<usize>>().into_iter().collect();
    let from: Vec<(V3, Tie3)> = verts.iter().map(|&v| (doc.p(v), doc.tie(v))).collect();
    let middles: Vec<V3> = rings.iter().map(|r| mean3(&r.map(|v| doc.p(v)))).collect();
    let centre = mean3(&middles);
    let normal = unit3(rings.iter().fold([0.0; 3], |s, r| add3(s, ring_normal(&r.map(|v| doc.p(v))))));
    let side = rings.iter().map(|r| mean_side(&r.map(|v| doc.p(v)))).sum::<f64>() / rings.len() as f64;
    let kind = if rings.len() == 1 {
        grow_kind(cx, &first.map(|v| (doc.p(v), doc.tie(v))), normal, distance, rigid)
    } else if rigid {
        Grow::Rigid
    } else {
        sweep_of(cx, centre, normal, distance).map_or(Grow::Rigid, Grow::Sweep)
    };
    let grown = grow_corners(cx, &from, centre, normal, side, distance, &kind);
    let mut far: BTreeMap<usize, Pick3> = verts.iter().zip(&grown).map(|(&v, &g)| (v, pick_of(doc, g, 0.05 * side))).collect();
    let mut d = doc.clone();
    for ring in rings {
        let lower = ring.map(Pick3::Old);
        let upper = ring.map(|v| far[&v]);
        let before = d.file.vertices.len();
        d = add_hex(&d, cx, &lower, &upper)?;
        // The corners this block made are the next ones' old corners.
        let mut next = before;
        for (k, v) in ring.iter().enumerate() {
            if matches!(upper[k], Pick3::New(..)) {
                far.insert(*v, Pick3::Old(next));
                next += 1;
            }
        }
    }
    Ok(d)
}

/// Where a line passes the plane through `c` with normal `n`: the passing
/// nearest to arc length `s0` along the line.
fn line_through_plane(line: &Line3, s0: f64, c: V3, n: V3) -> Option<(f64, V3)> {
    let h: Vec<f64> = line.pts.iter().map(|&p| dot3(sub3(p, c), n)).collect();
    let m = line.pts.len();
    let total = line.length();
    (0..line.n_seg())
        .filter_map(|i| {
            let (a, b) = (h[i], h[(i + 1) % m]);
            if (a > 0.0) == (b > 0.0) && a != 0.0 {
                return None;
            }
            let t = if a == b { 0.0 } else { a / (a - b) };
            let s = line.s_of(i) + t * (line.s_of(i + 1) - line.s_of(i));
            Some((s, lerp3(line.pts[i], line.pts[(i + 1) % m], t)))
        })
        .min_by(|x, y| {
            let far = |s: f64| {
                let d = (s - s0).abs();
                if line.closed { d.min(total - d) } else { d }
            };
            far(x.0).total_cmp(&far(y.0))
        })
}

/// Move a corner and set its tie.
pub fn move_corner3(doc: &Doc3, cx: &Ctx3, v: usize, to: V3, tie: Tie3) -> Result<Doc3, String> {
    let mut d = doc.clone();
    if !d.corners().contains(&v) {
        return Err("That corner is not part of a block.".into());
    }
    d.file.vertices[v] = to;
    if tie == Tie3::Free {
        d.ties.remove(&v);
    } else {
        d.ties.insert(v, tie);
    }
    rebuild(&mut d, cx)?;
    Ok(d)
}

/// Merge corner `from` into corner `onto`.
pub fn weld3(doc: &Doc3, cx: &Ctx3, from: usize, onto: usize) -> Result<Doc3, String> {
    if from == onto {
        return Err("A corner cannot be welded to itself.".into());
    }
    weld_many(doc, cx, &[(from, onto)])
}

/// Merge each corner `from` into its corner `onto`, all at once.
fn weld_many(doc: &Doc3, cx: &Ctx3, pairs: &[(usize, usize)]) -> Result<Doc3, String> {
    let mut d = doc.clone();
    let swap = |v: usize| pairs.iter().find(|p| p.0 == v).map_or(v, |p| p.1);
    let mut seen = BTreeSet::new();
    for b in &mut d.file.blocks {
        b.vertices = b.vertices.map(swap);
        let mut s = b.vertices;
        s.sort_unstable();
        if s.windows(2).any(|w| w[0] == w[1]) {
            return Err("These two corners belong to the same block; welding them would flatten it.".into());
        }
        if !seen.insert(s) {
            return Err("Welding these corners would put two blocks on the same eight corners.".into());
        }
    }
    let renumber = |&(a, b): &(usize, usize)| (swap(a), swap(b));
    d.routes = doc
        .routes
        .iter()
        .map(|(e, r)| (renumber(e), *r))
        .filter(|(e, _)| e.0 != e.1)
        .map(|((a, b), r)| (key(a, b), if a > b { flip(r) } else { r }))
        .collect();
    d.vias = doc
        .vias
        .iter()
        .map(|(e, v)| (renumber(e), v.clone()))
        .filter(|(e, _)| e.0 != e.1)
        .map(|((a, b), mut v)| {
            if a > b {
                v.reverse();
            }
            (key(a, b), v)
        })
        .collect();
    for (from, _) in pairs {
        d.ties.remove(from);
    }
    harmonise(&mut d);
    rebuild(&mut d, cx)?;
    Ok(d)
}

/// The corners of face `b` in the order that puts each over a corner of
/// face `a` with the least way in all: of the four turns and two senses.
fn over(doc: &Doc3, a: [usize; 4], b: [usize; 4]) -> [usize; 4] {
    let pairings = (0..4).flat_map(|turn| [false, true].into_iter().map(move |flip| (turn, flip)));
    let at = |turn: usize, flip: bool, k: usize| b[(turn + if flip { 4 - k } else { k }) % 4];
    let (turn, flip) = pairings
        .min_by(|x, y| {
            let cost = |t: &(usize, bool)| (0..4).map(|k| dist3(doc.p(a[k]), doc.p(at(t.0, t.1, k)))).sum::<f64>();
            cost(x).total_cmp(&cost(y))
        })
        .unwrap_or((0, false));
    [0, 1, 2, 3].map(|k| at(turn, flip, k))
}

/// Weld the outside face `from` onto the outside face `onto`: each of its
/// corners merges into the nearest corner of the other in turn, so the
/// two blocks share the face.
pub fn weld_faces(doc: &Doc3, cx: &Ctx3, from: [usize; 4], onto: [usize; 4]) -> Result<Doc3, String> {
    let to = over(doc, from, onto);
    let pairs: Vec<(usize, usize)> = (0..4).map(|k| (from[k], to[k])).filter(|p| p.0 != p.1).collect();
    if pairs.is_empty() {
        return Err("These two faces are welded already.".into());
    }
    weld_many(doc, cx, &pairs)
}

/// A new corner at `target` as a pick: the block corner there, else on a
/// line corner, a sharp line or the wall when one is within `reach`, else
/// free.
pub fn settle(doc: &Doc3, cx: &Ctx3, target: V3, reach: f64) -> Pick3 {
    if let Pick3::Old(v) = pick_of(doc, (target, Tie3::Free), reach) {
        return Pick3::Old(v);
    }
    let surf = cx.surf;
    let (q, _, d) = surf.closest(target);
    if d >= reach {
        return Pick3::New(target, Tie3::Free);
    }
    let (q, t) = tie_at(surf, q, 1e-6 * surf.diag);
    let (q, t) = snap_to_lines(surf, q, if t == Tie3::Free { Tie3::Wall } else { t }, reach);
    Pick3::New(q, t)
}

/// What `connect` made of two faces.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Joint {
    /// A block between two faces apart, on their eight corners.
    Bridge,
    /// A block in the corner between two faces that share an edge.
    Corner,
}

/// A block that connects two outside faces. Faces apart: a bridge on
/// their eight corners, each corner of the second over one of the first
/// with the least twist. Faces that share an edge: the gap in the corner
/// between them is filled; the two missing corners complete the
/// parallelograms and settle on a block corner, a line or the wall there.
pub fn connect(doc: &Doc3, cx: &Ctx3, a: [usize; 4], b: [usize; 4]) -> Result<(Doc3, Joint), String> {
    let shared: Vec<usize> = a.iter().copied().filter(|v| b.contains(v)).collect();
    match shared.len() {
        0 => {
            let to = over(doc, a, b);
            Ok((add_hex(doc, cx, &a.map(Pick3::Old), &to.map(Pick3::Old))?, Joint::Bridge))
        }
        2 => {
            // Each ring turned so that it starts with the shared edge.
            let turned = |r: [usize; 4]| {
                (0..4)
                    .map(|k| [r[k], r[(k + 1) % 4], r[(k + 2) % 4], r[(k + 3) % 4]])
                    .find(|t| shared.contains(&t[0]) && shared.contains(&t[1]))
            };
            let (Some(ra), Some(rb)) = (turned(a), turned(b)) else {
                return Err("These two faces touch at two corners, but not along an edge.".into());
            };
            let (s0, s1, a1, a0) = (ra[0], ra[1], ra[2], ra[3]);
            let (b0, b1) = if rb[0] == s0 { (rb[3], rb[2]) } else { (rb[2], rb[3]) };
            let p = |v: usize| doc.p(v);
            let reach = 0.12 * mean_side(&ra.map(p));
            let far = |a: usize, b: usize, s: usize| settle(doc, cx, sub3(add3(p(a), p(b)), p(s)), reach);
            let lower = [Pick3::Old(s0), Pick3::Old(a0), far(a0, b0, s0), Pick3::Old(b0)];
            let upper = [Pick3::Old(s1), Pick3::Old(a1), far(a1, b1, s1), Pick3::Old(b1)];
            Ok((add_hex(doc, cx, &lower, &upper)?, Joint::Corner))
        }
        4 => Err("That is the same face twice.".into()),
        _ => Err("A block fits between two faces apart or two faces that share an edge; these share one corner or three.".into()),
    }
}

fn flip(r: Route3) -> Route3 {
    match r {
        Route3::Line { forward } => Route3::Line { forward: !forward },
        other => other,
    }
}

pub fn delete_block3(doc: &Doc3, cx: &Ctx3, block: usize) -> Result<Doc3, String> {
    if block >= doc.file.blocks.len() {
        return Err("No such block.".into());
    }
    let mut d = doc.clone();
    if d.file.blocks.len() == 1 {
        return Ok(Doc3::empty());
    }
    let edit = Edit::RemoveBlock {
        block,
        patch: Some("open".into()),
        role: Some(PatchRole::Unspecified),
    };
    d.file = apply(&d.file, &edit).map_err(refusal)?.0;
    rebuild(&mut d, cx)?;
    Ok(d)
}

pub fn set_count3(doc: &Doc3, cx: &Ctx3, a: usize, b: usize, cells: usize) -> Result<Doc3, String> {
    if cells == 0 {
        return Err("An edge needs at least one cell.".into());
    }
    let mut d = doc.clone();
    d.file = apply(&d.file, &Edit::SetCount { edge: [a, b], cells }).map_err(refusal)?.0;
    rebuild(&mut d, cx)?;
    Ok(d)
}

/// Splits the chain of blocks across the edge `a`-`b` at fraction `t` from
/// `a`, at the nearest cell border. The new corners that land on the
/// surface are tied to it.
pub fn split3(doc: &Doc3, cx: &Ctx3, a: usize, b: usize, t: f64) -> Result<Doc3, String> {
    let (block, axis) = *doc.edge_blocks(a, b).first().ok_or("That edge is not part of a block.")?;
    let blk = &doc.file.blocks[block];
    let n = blk.cells[axis];
    if n < 2 {
        return Err("This chain has one cell only; raise its count with + before splitting.".into());
    }
    let (p, _) = HEX_EDGES[axis]
        .iter()
        .copied()
        .find(|&(p, q)| key(blk.vertices[p], blk.vertices[q]) == key(a, b))
        .ok_or("That edge is not part of the block.")?;
    let t = if blk.vertices[p] == a { t } else { 1.0 - t };
    let at = ((t * n as f64).round() as usize).clamp(1, n - 1);
    let mut d = doc.clone();
    let (file, change) = apply(&d.file, &Edit::SplitBlock { block, axis, at }).map_err(refusal)?;
    d.file = file;
    let tol = 1e-6 * cx.surf.diag;
    for v in change.added_vertices {
        let p = d.file.vertices[v];
        let (q, _, dist) = cx.surf.closest(p);
        let near: f64 = d
            .edges()
            .iter()
            .filter(|e| e.0 == v || e.1 == v)
            .map(|e| dist3(d.p(e.0), d.p(e.1)))
            .fold(f64::INFINITY, f64::min);
        if dist < 0.02 * near {
            let (q, tie) = tie_at(cx.surf, q, tol);
            d.file.vertices[v] = q;
            d.ties.insert(v, if tie == Tie3::Free { Tie3::Wall } else { tie });
        }
    }
    // The halves of a split edge are routed by the default rule again.
    let edges = d.edges();
    d.routes.retain(|e, _| edges.contains(e));
    d.vias.retain(|e, _| edges.contains(e));
    rebuild(&mut d, cx)?;
    Ok(d)
}

/// Steps an edge to its next way: straight, on the wall, along the line
/// (both ways round), default. A way that changes nothing or that the
/// check refuses is passed over; the flag says that one was refused.
pub fn cycle_route3(doc: &Doc3, cx: &Ctx3, a: usize, b: usize) -> Result<(Doc3, bool), String> {
    let (lo, hi) = key(a, b);
    let round = [
        Route3::Straight,
        Route3::Wall,
        Route3::Line { forward: true },
        Route3::Line { forward: false },
        Route3::Auto,
    ];
    let now = doc.route(lo, hi);
    let start = round.iter().position(|r| *r == now).map_or(0, |k| k + 1);
    let shown = edge_points3(doc, cx, lo, hi);
    let mut refused = None;
    for k in 0..round.len() - 1 {
        let next = round[(start + k) % round.len()];
        let mut d = doc.clone();
        if next == Route3::Auto {
            d.routes.remove(&(lo, hi));
        } else {
            d.routes.insert((lo, hi), next);
        }
        let way = resolve3(&d, cx, lo, hi);
        let fits = match next {
            Route3::Line { forward } => matches!(way, Way3::Line { forward: f, .. } if f == forward),
            Route3::Wall => way == Way3::Wall,
            _ => true,
        };
        if !fits || (next != Route3::Auto && same_path(&edge_points3(&d, cx, lo, hi), &shown)) {
            continue;
        }
        match rebuild(&mut d, cx) {
            Ok(()) => return Ok((d, refused.is_some())),
            Err(e) => refused = refused.or(Some(e)),
        }
    }
    Err(refused.unwrap_or_else(|| "This edge has no other way: its ends are not on the same line or not on the wall.".into()))
}

fn same_path(a: &[V3], b: &[V3]) -> bool {
    let l = polyline_len3(a).max(polyline_len3(b));
    (polyline_len3(a) - polyline_len3(b)).abs() < 1e-9 * l.max(1e-30)
        && (0..=4).all(|k| dist3(at_fraction3(a, k as f64 / 4.0), at_fraction3(b, k as f64 / 4.0)) < 1e-6 * l.max(1e-30))
}

/// Adds a must-pass point to an edge; the points are kept in the order
/// they come along the edge as it runs now.
pub fn add_via(doc: &Doc3, cx: &Ctx3, a: usize, b: usize, p: V3) -> Result<Doc3, String> {
    let (lo, hi) = key(a, b);
    if !(doc.tie(lo).on_surface() && doc.tie(hi).on_surface()) {
        return Err("Must-pass points need an edge with both ends on the surface.".into());
    }
    let path = Line3::new(edge_points3(doc, cx, lo, hi), Vec::new(), false);
    let mut d = doc.clone();
    let list = d.vias.entry((lo, hi)).or_default();
    list.push(cx.surf.closest(p).0);
    list.sort_by(|x, y| path.closest(*x).0.total_cmp(&path.closest(*y).0));
    if d.route(lo, hi) == Route3::Straight {
        d.routes.remove(&(lo, hi));
    }
    rebuild(&mut d, cx)?;
    Ok(d)
}

/// Takes the last must-pass point of an edge away.
pub fn remove_via(doc: &Doc3, cx: &Ctx3, a: usize, b: usize) -> Result<Doc3, String> {
    let mut d = doc.clone();
    d.vias
        .get_mut(&key(a, b))
        .and_then(Vec::pop)
        .ok_or("This edge has no must-pass point.")?;
    rebuild(&mut d, cx)?;
    Ok(d)
}

/// What is drawn and hit: every edge's polyline and way, and the faces on
/// the outside of the blocking.
pub struct EdgeView3 {
    pub a: usize,
    pub b: usize,
    pub pts: Vec<V3>,
    pub way: Way3,
}
pub struct FaceView3 {
    pub ring: [usize; 4],
    pub block: usize,
    pub wall: bool,
}
pub struct Scene3 {
    pub edges: Vec<EdgeView3>,
    pub faces: Vec<FaceView3>,
}

pub fn scene3(doc: &Doc3, cx: &Ctx3) -> Scene3 {
    let edges = doc
        .edges()
        .into_iter()
        .map(|(a, b)| EdgeView3 {
            a,
            b,
            pts: edge_points3(doc, cx, a, b),
            way: resolve3(doc, cx, a, b),
        })
        .collect();
    let faces = doc
        .boundary_faces()
        .into_iter()
        .map(|(ring, block, _)| FaceView3 {
            ring,
            block,
            wall: on_wall(doc, cx, ring),
        })
        .collect();
    Scene3 { edges, faces }
}

/// What the file format 1.0 cannot hold, saved beside the topology.
#[derive(Serialize, Deserialize)]
pub struct Sidecar3 {
    pub format: String,
    pub format_version: String,
    pub surface: String,
    pub ties: BTreeMap<usize, Tie3>,
    pub routes: Vec<((usize, usize), Route3)>,
    pub vias: Vec<((usize, usize), Vec<V3>)>,
}

pub fn sidecar_path3(topology: &Path) -> PathBuf {
    topology.with_extension("ties.json")
}

/// KoflCraft's picture of the wall: the facets curved by Phong
/// tessellation, the creases as arcs through their points. Its check
/// measures a corner against this, not against the flat facets, so a
/// saved blocking is put on it.
struct KoflWall {
    wall: mesh_algorithms::block::attach::TriSurface,
    creases: Vec<mesh_algorithms::block::feature::FeatureCurve>,
    reach: f64,
}

impl KoflWall {
    fn new(surf: &Surf) -> Self {
        use mesh_algorithms::block::attach::{SHARP_DEG, smooth_triangles};
        let v = |p: V3| mesh_core::geometry::Vec3::new(p[0], p[1], p[2]);
        let wall = smooth_triangles(
            surf.pts.iter().map(|&p| v(p)).collect(),
            surf.tris.iter().map(|t| t.map(|i| i as usize)).collect(),
            SHARP_DEG,
        );
        let creases = wall.feature_curves(SHARP_DEG);
        Self {
            wall,
            creases,
            reach: 0.02 * surf.diag,
        }
    }
    /// The point of the curved wall at `p`.
    fn on_wall(&self, p: V3) -> V3 {
        let mut q = mesh_core::geometry::Vec3::new(p[0], p[1], p[2]);
        for _ in 0..3 {
            match self.wall.closest(q) {
                Some((on, _)) => q = on,
                None => break,
            }
        }
        [q.x, q.y, q.z]
    }
    fn off(&self, p: V3) -> f64 {
        let v = mesh_core::geometry::Vec3::new(p[0], p[1], p[2]);
        self.wall.closest(v).map_or(f64::INFINITY, |(q, _)| dist3([q.x, q.y, q.z], p))
    }
    /// The point of the nearest crease at `p`, else of the curved wall.
    ///
    /// KoflCraft's check measures a corner against the curved facet that
    /// is closest when flat. On a crease two facets are equally close, and
    /// where one side is curved and the other flat the two answers differ
    /// by the sag, so a corner that sits on KoflCraft's own crease can be
    /// refused. Until its check knows creases, such a corner is moved by a
    /// hair (a ten-millionth of the surface's size) to the side that
    /// accepts it.
    fn on_crease(&self, p: V3) -> V3 {
        let v = mesh_core::geometry::Vec3::new(p[0], p[1], p[2]);
        let best = self
            .creases
            .iter()
            .filter_map(|c| c.closest(v))
            .map(|c| [c.point.x, c.point.y, c.point.z])
            .min_by(|a, b| dist3(*a, p).total_cmp(&dist3(*b, p)));
        let Some(q) = best.filter(|q| dist3(*q, p) < self.reach) else {
            return self.on_wall(p);
        };
        let allowed = 1e-3 * self.reach;
        if self.off(q) < allowed {
            return q;
        }
        let hair = 5e-6 * self.reach;
        let mut tries = Vec::new();
        for x in [-1.0, 0.0, 1.0] {
            for y in [-1.0, 0.0, 1.0] {
                for z in [-1.0, 0.0, 1.0] {
                    tries.push(add3(q, mul3([x, y, z], hair)));
                }
            }
        }
        tries.into_iter().min_by(|a, b| self.off(*a).total_cmp(&self.off(*b))).unwrap_or(q)
    }
}

/// Saves the topology for KoflCraft, with the wall faces put on the STL
/// (`surface`, a file in the topology's folder), and the ties beside it.
/// In the saved file the tied corners and the points of the curved edges
/// sit on KoflCraft's curved picture of the wall; an edge along a sharp
/// line the short way is left straight, which KoflCraft lays on the
/// crease itself.
pub fn save3(doc: &Doc3, cx: &Ctx3, surface: &str, path: &Path) -> Result<(), String> {
    let mut d = doc.clone();
    rebuild(&mut d, cx)?;
    let wall: Vec<[usize; 4]> = d
        .file
        .patches
        .iter()
        .filter(|p| p.name == "wall")
        .flat_map(|p| p.faces.clone())
        .collect();
    if !wall.is_empty() {
        let kofl = KoflWall::new(cx.surf);
        let ways: BTreeMap<(usize, usize), Way3> = d.edges().into_iter().map(|(a, b)| ((a, b), resolve3(&d, cx, a, b))).collect();
        let short_way = |e: &(usize, usize)| match ways.get(e) {
            Some(Way3::Line { line, s0, s1, forward }) => {
                let l = &cx.surf.lines[*line];
                !l.closed
                    || l.path_len(*s0, *s1, *forward)
                        .zip(l.path_len(*s0, *s1, !*forward))
                        .is_some_and(|(mine, other)| mine <= other)
            }
            _ => false,
        };
        d.file.edges.retain(|e| !short_way(&key(e.vertices[0], e.vertices[1])));
        for e in &mut d.file.edges {
            let way = ways.get(&key(e.vertices[0], e.vertices[1]));
            if let CurveFile::Spline { through } = &mut e.curve {
                for p in through.iter_mut() {
                    *p = match way {
                        Some(Way3::Line { .. }) => kofl.on_crease(*p),
                        // An edge in space keeps its points.
                        Some(Way3::Through) => *p,
                        _ => kofl.on_wall(*p),
                    };
                }
            }
        }
        for v in d.corners() {
            let p = d.file.vertices[v];
            d.file.vertices[v] = match d.tie(v) {
                Tie3::Line { .. } => kofl.on_crease(p),
                Tie3::Wall => kofl.on_wall(p),
                Tie3::Free | Tie3::Fixed { .. } | Tie3::Vertex { .. } => p,
            };
        }
        d.file.surfaces = vec![SurfaceFile {
            name: "wall".into(),
            shape: SurfaceShape::Stl {
                file: surface.into(),
                patch_map: None,
                patches: Vec::new(),
            },
            faces: wall,
            edges: EdgeChoices::default(),
        }];
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let text = serde_json::to_string_pretty(&d.file).map_err(|e| e.to_string())?;
    std::fs::write(path, text + "\n").map_err(|e| format!("{}: {e}", path.display()))?;
    let side = Sidecar3 {
        format: "murmelcraft.blockproto-ties3".into(),
        format_version: "0".into(),
        surface: surface.into(),
        ties: d.ties.clone(),
        routes: d.routes.iter().map(|(e, r)| (*e, *r)).collect(),
        vias: d.vias.iter().map(|(e, v)| (*e, v.clone())).collect(),
    };
    let text = serde_json::to_string_pretty(&side).map_err(|e| e.to_string())?;
    let side_path = sidecar_path3(path);
    std::fs::write(&side_path, text + "\n").map_err(|e| format!("{}: {e}", side_path.display()))
}

/// Opens a saved topology with the ties beside it.
pub fn open3(path: &Path) -> Result<Doc3, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut file: TopologyFile = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    file.surfaces.clear();
    let mut doc = Doc3 { file, ..Doc3::empty() };
    let side_path = sidecar_path3(path);
    if let Ok(text) = std::fs::read_to_string(&side_path) {
        let side: Sidecar3 = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", side_path.display()))?;
        doc.ties = side.ties;
        doc.routes = side.routes.into_iter().collect();
        doc.vias = side.vias.into_iter().collect();
    }
    Ok(doc)
}

/// The face the section tool makes: the four corners of the section the
/// plane cuts round `near`, tied to the lines and the wall, and snapped to
/// a rim close by. Counter-clockwise about `normal`.
pub fn section_ring(cx: &Ctx3, origin: V3, normal: V3, near: V3) -> Option<[(V3, Tie3); 4]> {
    let surf = cx.surf;
    let (section, _) = surf.section(origin, normal, near).filter(|s| s.0.closed)?;
    let corners = surf.section_corners(&section, normal, 30.0)?;
    let side = mean_side(&corners);
    let tol = 1e-6 * surf.diag;
    Some(corners.map(|p| {
        let (q, t) = tie_at(surf, p, tol);
        let (q, t) = snap_to_lines(surf, q, if t == Tie3::Free { Tie3::Wall } else { t }, 0.12 * side);
        let (q1, fixed) = tie_at(surf, q, tol);
        if matches!(fixed, Tie3::Fixed { .. }) { (q1, fixed) } else { (q, t) }
    }))
}

/// Undo and redo over whole blockings.
pub struct History3 {
    past: Vec<Doc3>,
    now: Doc3,
    future: Vec<Doc3>,
}

impl History3 {
    pub fn new(doc: Doc3) -> Self {
        Self {
            past: Vec::new(),
            now: doc,
            future: Vec::new(),
        }
    }
    pub fn doc(&self) -> &Doc3 {
        &self.now
    }
    pub fn push(&mut self, doc: Doc3) {
        if doc != self.now {
            self.past.push(std::mem::replace(&mut self.now, doc));
            self.future.clear();
        }
    }
    pub fn undo(&mut self) -> bool {
        self.past
            .pop()
            .map(|d| self.future.push(std::mem::replace(&mut self.now, d)))
            .is_some()
    }
    pub fn redo(&mut self) -> bool {
        self.future
            .pop()
            .map(|d| self.past.push(std::mem::replace(&mut self.now, d)))
            .is_some()
    }
    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }
}

/// The plane of a face ring, for a block that grows from it: its normal
/// (unit, by the ring's turn) and middle.
pub fn ring_plane(p: &[V3; 4]) -> (V3, V3) {
    (mean3(p), unit3(ring_normal(p)))
}
