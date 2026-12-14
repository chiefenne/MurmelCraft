//! The blocking under edit. It is KoflCraft's own block topology file,
//! held in memory, one layer of hexahedra thick; KoflCraft's edit function
//! and check do the work wherever they exist. What the file format 1.0
//! cannot hold yet lives beside it: the tie of every corner and the route
//! of every edge (the recipes of requirement BE-36).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use mesh_engine::block::{BlockFile, CurveFile, DistributionFile, EdgeFile, PatchFile, TopologyFile, check};
use mesh_engine::block_edit::{Edit, apply};
use mesh_io::handoff::PatchRole;
use serde::{Deserialize, Serialize};

use crate::curves::{Curve2, Frame3, P2, add, cross, dist, mul, sub};

/// What a corner is tied to.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "tie", rename_all = "snake_case")]
pub enum Tie {
    /// Nothing: it stays where it was put.
    Free,
    /// A sharp corner of a curve: fixed.
    Corner { curve: usize, point: usize },
    /// A point of the curve's polyline (in 3D: a triangle corner of the STL).
    Point { curve: usize, point: usize },
    /// The curve: it slides along it.
    Curve { curve: usize, s: f64 },
}

impl Tie {
    /// The curve and the arc length on it.
    pub fn on_curve(&self, curves: &[Curve2]) -> Option<(usize, f64)> {
        match *self {
            Self::Free => None,
            Self::Corner { curve, point } | Self::Point { curve, point } => {
                let c = curves.get(curve)?;
                (point < c.pts.len()).then(|| (curve, c.s_of(point)))
            }
            Self::Curve { curve, s } => curves.get(curve).map(|_| (curve, s)),
        }
    }
}

/// How an edge finds its way: the recipe that is kept with the edge.
/// `forward` is read from the lower to the higher vertex index.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "route", rename_all = "snake_case")]
pub enum Route {
    /// The default rule decides.
    Auto,
    Follow {
        forward: bool,
    },
    Straight,
}

/// The way an edge takes in the end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Way {
    Straight,
    Follow { curve: usize, s0: f64, s1: f64, forward: bool },
}

/// A corner picked for a new block.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pick {
    /// A corner that exists (its lower vertex).
    Old(usize),
    New(P2, Tie),
}

/// What every operation needs to know besides the blocking.
#[derive(Clone, Copy)]
pub struct Ctx<'a> {
    pub curves: &'a [Curve2],
    pub frame: &'a Frame3,
    /// Cells along a new edge that no neighbour decides.
    pub cells: usize,
    /// The default edge rule: follow the curve where both ends lie on it.
    pub smart: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Doc {
    pub file: TopologyFile,
    /// By lower vertex.
    pub ties: BTreeMap<usize, Tie>,
    /// By lower edge (lower index first); absent means [`Route::Auto`].
    pub routes: BTreeMap<(usize, usize), Route>,
}

pub fn key(a: usize, b: usize) -> (usize, usize) {
    (a.min(b), a.max(b))
}

fn refusal(e: mesh_engine::EngineError) -> String {
    e.message
}

/// The two edges of a quad along each of its two axes.
pub fn quad_edges(q: &[usize; 4]) -> [[(usize, usize); 2]; 2] {
    [[(q[0], q[1]), (q[3], q[2])], [(q[0], q[3]), (q[1], q[2])]]
}

impl Doc {
    pub fn empty() -> Self {
        let file =
            serde_json::from_str(r#"{"format":"koflcraft.block-topology","format_version":"1.0","vertices":[],"blocks":[],"patches":[]}"#)
                .expect("the empty topology is valid");
        Self {
            file,
            ties: BTreeMap::new(),
            routes: BTreeMap::new(),
        }
    }

    /// Lower vertex to upper vertex of every corner.
    pub fn tops(&self) -> BTreeMap<usize, usize> {
        let mut m = BTreeMap::new();
        for b in &self.file.blocks {
            for s in 0..4 {
                m.insert(b.vertices[s], b.vertices[s + 4]);
            }
        }
        m
    }

    /// The lower face of every block.
    pub fn quads(&self) -> Vec<[usize; 4]> {
        self.file
            .blocks
            .iter()
            .map(|b| [b.vertices[0], b.vertices[1], b.vertices[2], b.vertices[3]])
            .collect()
    }

    /// Every lower edge once, lower index first.
    pub fn edges(&self) -> BTreeSet<(usize, usize)> {
        let mut out = BTreeSet::new();
        for q in self.quads() {
            for k in 0..4 {
                out.insert(key(q[k], q[(k + 1) % 4]));
            }
        }
        out
    }

    /// The edges that only one block has.
    pub fn boundary_edges(&self) -> BTreeSet<(usize, usize)> {
        let mut count: BTreeMap<(usize, usize), usize> = BTreeMap::new();
        for q in self.quads() {
            for k in 0..4 {
                *count.entry(key(q[k], q[(k + 1) % 4])).or_default() += 1;
            }
        }
        count.into_iter().filter(|e| e.1 == 1).map(|e| e.0).collect()
    }

    pub fn p2(&self, frame: &Frame3, v: usize) -> P2 {
        frame.to2(self.file.vertices[v]).0
    }

    pub fn tie(&self, v: usize) -> Tie {
        self.ties.get(&v).copied().unwrap_or(Tie::Free)
    }

    pub fn route(&self, a: usize, b: usize) -> Route {
        self.routes.get(&key(a, b)).copied().unwrap_or(Route::Auto)
    }

    /// The blocks that have the edge: block, axis (0 or 1), and whether
    /// the axis runs from `a` to `b`.
    pub fn edge_blocks(&self, a: usize, b: usize) -> Vec<(usize, usize, bool)> {
        let mut out = Vec::new();
        for (i, q) in self.quads().iter().enumerate() {
            for (axis, pair) in quad_edges(q).iter().enumerate() {
                for &(p, r) in pair {
                    if (p, r) == (a, b) {
                        out.push((i, axis, true));
                    } else if (p, r) == (b, a) {
                        out.push((i, axis, false));
                    }
                }
            }
        }
        out
    }

    /// The cell count along an edge.
    pub fn count_of(&self, a: usize, b: usize) -> Option<usize> {
        let (block, axis, _) = *self.edge_blocks(a, b).first()?;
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
        for q in self.quads() {
            for pair in quad_edges(&q) {
                let (a, b) = (index[&key(pair[0].0, pair[0].1)], index[&key(pair[1].0, pair[1].1)]);
                let (ra, rb) = (find(&mut parent, a), find(&mut parent, b));
                parent[ra.max(rb)] = ra.min(rb);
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

/// The way of the edge from `a` to `b`: its recipe, else the default rule
/// (decision card 8, in the plane): follow the curve when both ends lie on
/// the same curve and no corner of it lies between them, the shorter way
/// round; else straight.
pub fn resolve(doc: &Doc, cx: &Ctx, a: usize, b: usize) -> Way {
    let (lo, hi) = key(a, b);
    let route = doc.route(a, b);
    if route == Route::Straight || (route == Route::Auto && !cx.smart) {
        return Way::Straight;
    }
    let (Some((c0, s_lo)), Some((c1, s_hi))) = (doc.tie(lo).on_curve(cx.curves), doc.tie(hi).on_curve(cx.curves)) else {
        return Way::Straight;
    };
    if c0 != c1 {
        return Way::Straight;
    }
    let curve = &cx.curves[c0];
    let length = |forward: bool| curve.path_len(s_lo, s_hi, forward);
    let forward = match route {
        Route::Follow { forward } => {
            if length(forward).is_some() {
                Some(forward)
            } else {
                length(!forward).map(|_| !forward)
            }
        }
        _ => [true, false]
            .into_iter()
            .filter(|&f| length(f).is_some() && curve.corners_inside(s_lo, s_hi, f) == 0)
            .min_by(|&f, &g| length(f).partial_cmp(&length(g)).expect("lengths are finite")),
    };
    match forward {
        None => Way::Straight,
        Some(f) if a == lo => Way::Follow {
            curve: c0,
            s0: s_lo,
            s1: s_hi,
            forward: f,
        },
        Some(f) => Way::Follow {
            curve: c0,
            s0: s_hi,
            s1: s_lo,
            forward: !f,
        },
    }
}

/// The polyline of the edge from `a` to `b`.
pub fn edge_points(doc: &Doc, cx: &Ctx, a: usize, b: usize) -> Vec<P2> {
    let straight = vec![doc.p2(cx.frame, a), doc.p2(cx.frame, b)];
    match resolve(doc, cx, a, b) {
        Way::Straight => straight,
        Way::Follow { curve, s0, s1, forward } => cx.curves[curve].path(s0, s1, forward).unwrap_or(straight),
    }
}

/// At most `most` of the points, evenly picked.
fn thin(p: &[P2], most: usize) -> Vec<P2> {
    if p.len() <= most {
        return p.to_vec();
    }
    (0..most).map(|k| p[k * (p.len() - 1) / (most - 1)]).collect()
}

/// Drop what no block uses, then write what follows from blocks, ties and
/// routes into the file (edge curves and patches) and check the file with
/// KoflCraft's own check. An empty blocking is not checked.
fn rebuild(doc: &mut Doc, cx: &Ctx) -> Result<(), String> {
    compact(doc);
    let tops = doc.tops();
    let edges = doc.edges();
    doc.ties.retain(|v, _| tops.contains_key(v));
    doc.routes.retain(|e, _| edges.contains(e));
    let mut curved = Vec::new();
    let mut walls = BTreeSet::new();
    for &(a, b) in &edges {
        if resolve(doc, cx, a, b) == Way::Straight {
            continue;
        }
        walls.insert((a, b));
        let pts = edge_points(doc, cx, a, b);
        if pts.len() > 2 {
            let inner = thin(&pts[1..pts.len() - 1], 120);
            for top in [false, true] {
                let ends = if top { [tops[&a], tops[&b]] } else { [a, b] };
                curved.push(EdgeFile {
                    vertices: ends,
                    curve: CurveFile::Spline {
                        through: inner.iter().map(|p| cx.frame.to3(*p, top)).collect(),
                    },
                    distribution: DistributionFile::Uniform,
                });
            }
        }
    }
    doc.file.edges = curved;
    let mut wall = Vec::new();
    let mut open = Vec::new();
    for (a, b) in doc.boundary_edges() {
        let face = [a, b, tops[&b], tops[&a]];
        if walls.contains(&(a, b)) {
            wall.push(face)
        } else {
            open.push(face)
        }
    }
    let low: Vec<[usize; 4]> = doc.quads();
    let high: Vec<[usize; 4]> = low.iter().map(|q| q.map(|v| tops[&v])).collect();
    let patch = |name: &str, role, faces: Vec<[usize; 4]>| PatchFile {
        name: name.into(),
        role: Some(role),
        faces,
    };
    doc.file.patches = [
        patch("wall", PatchRole::Wall, wall),
        patch("open", PatchRole::Unspecified, open),
        patch("symmetry_low", PatchRole::Symmetry, low),
        patch("symmetry_high", PatchRole::Symmetry, high),
    ]
    .into_iter()
    .filter(|p| !p.faces.is_empty())
    .collect();
    if doc.file.blocks.is_empty() {
        return Ok(());
    }
    check(&doc.file).map(|_| ()).map_err(refusal)
}

/// Remove the vertices no block uses; ties and routes follow the new
/// numbers. Edge curves and patches are written again by [`rebuild`].
fn compact(doc: &mut Doc) {
    let n = doc.file.vertices.len();
    let mut used = vec![false; n];
    for b in &doc.file.blocks {
        for &v in &b.vertices {
            used[v] = true;
        }
    }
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
    doc.file.edges.clear();
    doc.file.patches.clear();
    doc.ties = doc.ties.iter().filter(|t| used[*t.0]).map(|(v, t)| (map[*v], *t)).collect();
    doc.routes = doc
        .routes
        .iter()
        .filter(|(e, _)| used[e.0] && used[e.1])
        .map(|(e, r)| ((map[e.0], map[e.1]), *r))
        .collect();
}

/// Give every chain of opposite edges one cell count: that of its block
/// with the lowest number (blocks joined by a weld may disagree).
fn harmonise(doc: &mut Doc) {
    let chains = doc.chains();
    let mut count: BTreeMap<usize, usize> = BTreeMap::new();
    let quads = doc.quads();
    for (i, q) in quads.iter().enumerate() {
        for (axis, pair) in quad_edges(q).iter().enumerate() {
            let chain = chains[&key(pair[0].0, pair[0].1)];
            let n = *count.entry(chain).or_insert(doc.file.blocks[i].cells[axis]);
            doc.file.blocks[i].cells[axis] = n;
        }
    }
}

/// A block on four corners, clicked in any order: they are put in order
/// round the quad and the block is made right-handed. Corners that exist
/// are shared, so the new block is connected at once.
pub fn add_quad(doc: &Doc, cx: &Ctx, picks: &[Pick; 4]) -> Result<Doc, String> {
    let mut d = doc.clone();
    let tops = d.tops();
    let pos: Vec<P2> = picks
        .iter()
        .map(|p| match *p {
            Pick::Old(v) => d.p2(cx.frame, v),
            Pick::New(q, _) => q,
        })
        .collect();
    for i in 0..4 {
        for j in i + 1..4 {
            let same = match (picks[i], picks[j]) {
                (Pick::Old(a), Pick::Old(b)) => a == b,
                _ => dist(pos[i], pos[j]) < 1e-12,
            };
            if same {
                return Err("Two of the four corners are the same point.".into());
            }
        }
    }
    let centre = mul(pos.iter().fold([0.0, 0.0], |s, p| add(s, *p)), 0.25);
    let mut order = [0, 1, 2, 3];
    let angle = |k: usize| {
        let v = sub(pos[k], centre);
        v[1].atan2(v[0])
    };
    order.sort_by(|&i, &j| angle(i).partial_cmp(&angle(j)).expect("angles are finite"));
    let area: f64 = (0..4).map(|k| cross(pos[order[k]], pos[order[(k + 1) % 4]])).sum::<f64>() * 0.5;
    if area <= 0.0 {
        return Err("The four corners do not span a quad.".into());
    }
    // Counts come from the neighbours; where the two sides of the new block
    // disagree, the second chain takes the count of the first.
    let old = |k: usize| match picks[order[k]] {
        Pick::Old(v) => Some(v),
        Pick::New(..) => None,
    };
    let count = |d: &Doc, i: usize, j: usize| Some(d.count_of(old(i)?, old(j)?)).flatten();
    let mut cells = [cx.cells.max(1), cx.cells.max(1), 1];
    for (axis, sides) in [[(0, 1), (3, 2)], [(0, 3), (1, 2)]].into_iter().enumerate() {
        let first = count(&d, sides[0].0, sides[0].1);
        let second = count(&d, sides[1].0, sides[1].1);
        if let (Some(n), Some(m)) = (first, second)
            && n != m
        {
            let edge = [old(sides[1].0).expect("counted"), old(sides[1].1).expect("counted")];
            d.file = apply(&d.file, &Edit::SetCount { edge, cells: n }).map_err(refusal)?.0;
        }
        if let Some(n) = first.or(second) {
            cells[axis] = n;
        }
    }
    let mut low = [0; 4];
    let mut high = [0; 4];
    for k in 0..4 {
        match picks[order[k]] {
            Pick::Old(v) => {
                low[k] = v;
                high[k] = *tops.get(&v).ok_or("That corner is not part of a block.")?;
            }
            Pick::New(p, tie) => {
                low[k] = d.file.vertices.len();
                high[k] = low[k] + 1;
                d.file.vertices.push(cx.frame.to3(p, false));
                d.file.vertices.push(cx.frame.to3(p, true));
                d.ties.insert(low[k], tie);
            }
        }
    }
    if d.quads().iter().any(|q| {
        let mut a = *q;
        let mut b = low;
        a.sort_unstable();
        b.sort_unstable();
        a == b
    }) {
        return Err("A block on these four corners exists already.".into());
    }
    let block = BlockFile {
        vertices: [low[0], low[1], low[2], low[3], high[0], high[1], high[2], high[3]],
        cells,
        domain: "fluid".into(),
    };
    if d.file.blocks.is_empty() {
        // KoflCraft's edit function checks the file before the edit too,
        // and an empty file has nothing to check.
        d.file.blocks.push(block);
    } else {
        let edit = Edit::AddBlock {
            vertices: block.vertices,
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

/// Move a corner and set its tie; the edges at it are routed again.
pub fn move_corner(doc: &Doc, cx: &Ctx, v: usize, to: P2, tie: Tie) -> Result<Doc, String> {
    let mut d = doc.clone();
    let top = *d.tops().get(&v).ok_or("That corner is not part of a block.")?;
    d.file.vertices[v] = cx.frame.to3(to, false);
    d.file.vertices[top] = cx.frame.to3(to, true);
    d.ties.insert(v, tie);
    rebuild(&mut d, cx)?;
    Ok(d)
}

/// Merge corner `from` into corner `onto`: the blocks at both are joined.
pub fn weld(doc: &Doc, cx: &Ctx, from: usize, onto: usize) -> Result<Doc, String> {
    if from == onto {
        return Err("A corner cannot be welded to itself.".into());
    }
    let mut d = doc.clone();
    let tops = d.tops();
    let (Some(&top_from), Some(&top_onto)) = (tops.get(&from), tops.get(&onto)) else {
        return Err("That corner is not part of a block.".into());
    };
    let swap = |v: usize| {
        if v == from {
            onto
        } else if v == top_from {
            top_onto
        } else {
            v
        }
    };
    for b in &mut d.file.blocks {
        b.vertices = b.vertices.map(swap);
        let distinct: BTreeSet<usize> = b.vertices.iter().copied().collect();
        if distinct.len() < 8 {
            return Err("These two corners belong to the same block; welding them would flatten it.".into());
        }
    }
    let mut seen = BTreeSet::new();
    for q in d.quads() {
        let mut s = q;
        s.sort_unstable();
        if !seen.insert(s) {
            return Err("Welding these corners would put two blocks on the same four corners.".into());
        }
    }
    let mut routes = BTreeMap::new();
    for (&(a, b), &r) in &d.routes {
        let (p, q) = (swap(a), swap(b));
        if p == q {
            continue;
        }
        let r = match r {
            Route::Follow { forward } if p > q => Route::Follow { forward: !forward },
            other => other,
        };
        routes.entry(key(p, q)).or_insert(r);
    }
    d.routes = routes;
    d.ties.remove(&from);
    harmonise(&mut d);
    rebuild(&mut d, cx)?;
    Ok(d)
}

/// Remove a block; corners nothing else uses go with it.
pub fn delete_block(doc: &Doc, cx: &Ctx, block: usize) -> Result<Doc, String> {
    let mut d = doc.clone();
    if block >= d.file.blocks.len() {
        return Err("There is no such block.".into());
    }
    if d.file.blocks.len() == 1 {
        return Ok(Doc::empty());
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

/// Where a split of the edge `a`–`b` near the fraction `t` (from `a`)
/// would land: block, axis, cell index, and the fraction it snaps to.
pub fn split_place(doc: &Doc, a: usize, b: usize, t: f64) -> Result<(usize, usize, usize, f64), String> {
    let (block, axis, runs) = *doc.edge_blocks(a, b).first().ok_or("That is not an edge of a block.")?;
    let n = doc.file.blocks[block].cells[axis];
    if n < 2 {
        return Err("This edge has one cell; a split needs two or more. Raise the count with + first.".into());
    }
    let along = if runs { t } else { 1.0 - t };
    let at = ((along * n as f64).round() as usize).clamp(1, n - 1);
    let f = at as f64 / n as f64;
    Ok((block, axis, at, if runs { f } else { 1.0 - f }))
}

/// Split the chain of blocks through the edge `a`–`b` near the fraction
/// `t` of the edge, at a cell border (KoflCraft's split). New corners on
/// an edge that follows a curve are tied to that curve.
pub fn split(doc: &Doc, cx: &Ctx, a: usize, b: usize, t: f64) -> Result<Doc, String> {
    let (block, axis, at, _) = split_place(doc, a, b, t)?;
    let mut d = doc.clone();
    let (file, change) = apply(&d.file, &Edit::SplitBlock { block, axis, at }).map_err(refusal)?;
    d.file = file;
    let tops = d.tops();
    let new_edges = d.edges();
    let added: BTreeSet<usize> = change.added_vertices.iter().copied().filter(|v| tops.contains_key(v)).collect();
    for (p, q) in doc.edges() {
        if new_edges.contains(&(p, q)) {
            continue;
        }
        // The edge p–q was cut: the new corner m sits between its ends.
        let Some(&m) = added
            .iter()
            .find(|&&m| new_edges.contains(&key(p, m)) && new_edges.contains(&key(m, q)))
        else {
            continue;
        };
        match (doc.route(p, q), resolve(doc, cx, p, q)) {
            (_, Way::Follow { curve, forward, .. }) => {
                let (s, on, _) = cx.curves[curve].closest(d.p2(cx.frame, m));
                d.file.vertices[m] = cx.frame.to3(on, false);
                d.file.vertices[tops[&m]] = cx.frame.to3(on, true);
                d.ties.insert(m, Tie::Curve { curve, s });
                // Both halves keep the direction of the whole edge.
                for (x, y) in [(p, m), (m, q)] {
                    let f = if x < y { forward } else { !forward };
                    d.routes.insert(key(x, y), Route::Follow { forward: f });
                }
            }
            (Route::Straight, _) => {
                d.routes.insert(key(p, m), Route::Straight);
                d.routes.insert(key(m, q), Route::Straight);
            }
            _ => {}
        }
    }
    rebuild(&mut d, cx)?;
    Ok(d)
}

/// Set the cell count of the chain through an edge (KoflCraft's edit).
pub fn set_count(doc: &Doc, cx: &Ctx, a: usize, b: usize, cells: usize) -> Result<Doc, String> {
    let mut d = doc.clone();
    let edit = Edit::SetCount {
        edge: [a, b],
        cells: cells.max(1),
    };
    d.file = apply(&d.file, &edit).map_err(refusal)?.0;
    rebuild(&mut d, cx)?;
    Ok(d)
}

/// Step an edge to its next way: the other way round the curve, then
/// straight, then back to the default rule.
/// Steps an edge to its next way. The flag says that a way was passed over
/// because the check refused it.
pub fn cycle_route(doc: &Doc, cx: &Ctx, a: usize, b: usize) -> Result<(Doc, bool), String> {
    let (lo, hi) = key(a, b);
    let (Some((c0, s0)), Some((c1, s1))) = (doc.tie(lo).on_curve(cx.curves), doc.tie(hi).on_curve(cx.curves)) else {
        return Err("This edge has nothing to follow: both of its ends must lie on the same curve.".into());
    };
    if c0 != c1 {
        return Err("This edge has nothing to follow: its ends lie on two different curves.".into());
    }
    let curve = &cx.curves[c0];
    let valid = |f: bool| curve.path_len(s0, s1, f).is_some();
    let shorter = || {
        [true, false]
            .into_iter()
            .filter(|&f| valid(f))
            .min_by(|&f, &g| curve.path_len(s0, s1, f).partial_cmp(&curve.path_len(s0, s1, g)).expect("finite"))
    };
    // The ways still to come in this round, in their order. A way that the
    // check refuses (it would fold a block) is passed over.
    let ahead: Vec<Route> = match (doc.route(lo, hi), resolve(doc, cx, lo, hi)) {
        (Route::Auto, Way::Follow { forward, .. }) => {
            let other = valid(!forward).then_some(Route::Follow { forward: !forward });
            other.into_iter().chain([Route::Straight]).collect()
        }
        (Route::Auto, Way::Straight) => {
            let f = shorter().ok_or("This edge has nothing to follow.")?;
            let other = valid(!f).then_some(Route::Follow { forward: !f });
            [Route::Follow { forward: f }].into_iter().chain(other).collect()
        }
        (Route::Follow { .. }, _) => vec![Route::Straight, Route::Auto],
        (Route::Straight, _) => vec![Route::Auto],
    };
    let mut first_refusal = None;
    for (n, next) in ahead.into_iter().enumerate() {
        let mut d = doc.clone();
        if next == Route::Auto {
            d.routes.remove(&(lo, hi));
        } else {
            d.routes.insert((lo, hi), next);
        }
        match rebuild(&mut d, cx) {
            Ok(()) => return Ok((d, n > 0)),
            Err(e) => first_refusal = first_refusal.or(Some(e)),
        }
    }
    Err(first_refusal.unwrap_or_else(|| "This edge has no other way.".into()))
}

/// The nodes `[i][j]` of a block's grid by transfinite interpolation of
/// its four edges with even spacing.
pub fn tfi_nodes(doc: &Doc, cx: &Ctx, block: usize, ni: usize, nj: usize) -> Vec<Vec<P2>> {
    let q = doc.quads()[block];
    let (ni, nj) = (ni.max(1), nj.max(1));
    let side = |a: usize, b: usize, n: usize| crate::curves::resample(&edge_points(doc, cx, a, b), n);
    let (bottom, top) = (side(q[0], q[1], ni), side(q[3], q[2], ni));
    let (left, right) = (side(q[0], q[3], nj), side(q[1], q[2], nj));
    let node = |i: usize, j: usize| {
        let (u, v) = (i as f64 / ni as f64, j as f64 / nj as f64);
        let mut p = [0.0; 2];
        for k in 0..2 {
            p[k] = (1.0 - v) * bottom[i][k] + v * top[i][k] + (1.0 - u) * left[j][k] + u * right[j][k]
                - ((1.0 - u) * (1.0 - v) * bottom[0][k] + u * (1.0 - v) * bottom[ni][k] + u * v * top[ni][k] + (1.0 - u) * v * top[0][k]);
        }
        p
    };
    (0..=ni).map(|i| (0..=nj).map(|j| node(i, j)).collect()).collect()
}

/// The interior grid lines of a block with its cell counts: a quick
/// picture of the grid, not the grid KoflCraft builds.
pub fn preview_grid(doc: &Doc, cx: &Ctx, block: usize) -> Vec<Vec<P2>> {
    let [ni, nj, _] = doc.file.blocks[block].cells;
    let nodes = tfi_nodes(doc, cx, block, ni, nj);
    let mut lines: Vec<Vec<P2>> = nodes[1..ni].to_vec();
    for j in 1..nj {
        lines.push(nodes.iter().map(|across| across[j]).collect());
    }
    lines
}

/// What the topology file 1.0 cannot hold: written beside it.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Sidecar {
    pub format: String,
    pub format_version: String,
    /// Where the curves came from, for the reader.
    pub source: String,
    pub frame: Frame3,
    pub ties: Vec<(usize, Tie)>,
    pub routes: Vec<([usize; 2], Route)>,
}

pub fn sidecar_path(topology: &Path) -> PathBuf {
    topology.with_extension("ties.json")
}

/// Write the topology (KoflCraft's file, as `kofl mesh` reads it) and the
/// ties and routes beside it.
pub fn save(doc: &Doc, cx: &Ctx, source: &str, path: &Path) -> Result<(), String> {
    if doc.file.blocks.is_empty() {
        return Err("There is no block to save yet.".into());
    }
    check(&doc.file).map_err(refusal)?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let write = |p: &Path, text: String| std::fs::write(p, text + "\n").map_err(|e| format!("{}: {e}", p.display()));
    write(path, serde_json::to_string_pretty(&doc.file).map_err(|e| e.to_string())?)?;
    let side = Sidecar {
        format: "murmelcraft.blockproto-ties".into(),
        format_version: "0".into(),
        source: source.into(),
        frame: *cx.frame,
        ties: doc.ties.iter().map(|(v, t)| (*v, *t)).collect(),
        routes: doc.routes.iter().map(|(e, r)| ([e.0, e.1], *r)).collect(),
    };
    write(&sidecar_path(path), serde_json::to_string_pretty(&side).map_err(|e| e.to_string())?)
}

/// Read a topology and, when it is there, its ties and routes.
pub fn open(path: &Path) -> Result<(Doc, Option<Sidecar>), String> {
    let read = |p: &Path| std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()));
    let file: TopologyFile = serde_json::from_str(&read(path)?).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut doc = Doc {
        file,
        ties: BTreeMap::new(),
        routes: BTreeMap::new(),
    };
    let side_path = sidecar_path(path);
    let side = if side_path.exists() {
        let s: Sidecar = serde_json::from_str(&read(&side_path)?).map_err(|e| format!("{}: {e}", side_path.display()))?;
        doc.ties = s.ties.iter().copied().collect();
        doc.routes = s.routes.iter().map(|(e, r)| ((e[0], e[1]), *r)).collect();
        Some(s)
    } else {
        None
    };
    Ok((doc, side))
}

/// The steps of the blocking, for undo and redo.
pub struct History {
    docs: Vec<Doc>,
    at: usize,
    saved: Option<usize>,
}

impl History {
    pub fn new(doc: Doc) -> Self {
        Self {
            docs: vec![doc],
            at: 0,
            saved: None,
        }
    }
    pub fn doc(&self) -> &Doc {
        &self.docs[self.at]
    }
    pub fn push(&mut self, doc: Doc) {
        if doc == self.docs[self.at] {
            return;
        }
        self.docs.truncate(self.at + 1);
        if self.saved.is_some_and(|s| s > self.at) {
            self.saved = None;
        }
        self.docs.push(doc);
        self.at += 1;
    }
    pub fn undo(&mut self) -> bool {
        let can = self.at > 0;
        self.at -= usize::from(can);
        can
    }
    pub fn redo(&mut self) -> bool {
        let can = self.at + 1 < self.docs.len();
        self.at += usize::from(can);
        can
    }
    pub fn can_undo(&self) -> bool {
        self.at > 0
    }
    pub fn can_redo(&self) -> bool {
        self.at + 1 < self.docs.len()
    }
    pub fn mark_saved(&mut self) {
        self.saved = Some(self.at);
    }
    pub fn unsaved(&self) -> bool {
        self.saved != Some(self.at) && !self.doc().file.blocks.is_empty()
    }
}
