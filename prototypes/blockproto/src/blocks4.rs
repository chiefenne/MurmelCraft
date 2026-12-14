//! Round 4: edits on a set of picked blocks. An O-grid is inserted into
//! them (a ring of blocks on every face on the wall), or they are copied,
//! mirrored at a plane or moved by a vector. And the answer to "is the
//! whole wall under a block?": which block covers each triangle.
//!
//! The O-grid is the pillowing of the hexahedral meshing literature
//! (Mitchell and Tautges, "Pillowing doublets", 4th International Meshing
//! Roundtable 1995): the picked blocks shrink inside their own hull, and
//! the gap is filled with one new block per face of the hull.

use std::collections::{BTreeMap, BTreeSet};

use mesh_engine::block::BlockFile;

use crate::model3::{
    Ctx3, Doc3, HEX_EDGES, HEX_FACES, Pick3, Route3, Tie3, edge_points3, face_patch, harmonise, key, on_wall, pick_of, place, rebuild,
    ring_normal, snap_to_lines, sorted4, tie_at,
};
use crate::surf::{V3, add3, closest_on_triangle, cross3, dist3, dot3, len3, lerp3, mean3, mul3, sub3, unit3};

/// The faces of a set of blocks that only one of them has: ring (seen from
/// outside) and block.
pub fn hull(doc: &Doc3, set: &BTreeSet<usize>) -> Vec<([usize; 4], usize)> {
    let rings = |b: &BlockFile| HEX_FACES.map(|f| f.map(|k| b.vertices[k]));
    let mut count: BTreeMap<[usize; 4], usize> = BTreeMap::new();
    for &i in set {
        for r in rings(&doc.file.blocks[i]) {
            *count.entry(sorted4(r)).or_default() += 1;
        }
    }
    let mut out = Vec::new();
    for &i in set {
        for r in rings(&doc.file.blocks[i]) {
            if count[&sorted4(r)] == 1 {
                out.push((r, i));
            }
        }
    }
    out
}

/// The blocks joined to `block` face by face, itself among them.
pub fn connected(doc: &Doc3, block: usize) -> BTreeSet<usize> {
    let faces = |b: &BlockFile| HEX_FACES.map(|f| sorted4(f.map(|k| b.vertices[k])));
    let mut at: BTreeMap<[usize; 4], Vec<usize>> = BTreeMap::new();
    for (i, b) in doc.file.blocks.iter().enumerate() {
        for f in faces(b) {
            at.entry(f).or_default().push(i);
        }
    }
    let mut seen = BTreeSet::new();
    let mut todo = vec![block];
    while let Some(i) = todo.pop() {
        if i >= doc.file.blocks.len() || !seen.insert(i) {
            continue;
        }
        for f in faces(&doc.file.blocks[i]) {
            todo.extend(at[&f].iter().copied().filter(|j| !seen.contains(j)));
        }
    }
    seen
}

/// The shortest edge of the blocks of a set, as a chord.
pub fn least_side(doc: &Doc3, set: &BTreeSet<usize>) -> f64 {
    set.iter()
        .filter_map(|&i| doc.file.blocks.get(i))
        .flat_map(|b| {
            HEX_EDGES
                .iter()
                .flatten()
                .map(|&(p, q)| dist3(doc.p(b.vertices[p]), doc.p(b.vertices[q])))
        })
        .fold(f64::INFINITY, f64::min)
}

/// Whether a hexahedron is folded: one of its corners is left-handed.
pub fn folded(p: &[V3; 8]) -> bool {
    const NEXT: [[usize; 3]; 8] = [
        [1, 3, 4],
        [2, 0, 5],
        [3, 1, 6],
        [0, 2, 7],
        [7, 5, 0],
        [4, 6, 1],
        [5, 7, 2],
        [6, 4, 3],
    ];
    NEXT.iter()
        .enumerate()
        .any(|(k, n)| dot3(cross3(sub3(p[n[0]], p[k]), sub3(p[n[1]], p[k])), sub3(p[n[2]], p[k])) <= 0.0)
}

fn det3(m: [V3; 3]) -> f64 {
    dot3(m[0], cross3(m[1], m[2]))
}

/// The shortest `d` with `n . d = h` for every row `(n, h, weight)`, as
/// well as that can be met: least squares, held small where the rows say
/// nothing.
fn least_move(rows: &[(V3, f64, f64)]) -> Option<V3> {
    let mut a = [[0.0; 3]; 3];
    let mut b = [0.0; 3];
    for &(n, h, w) in rows {
        for i in 0..3 {
            b[i] += w * n[i] * h;
            for j in 0..3 {
                a[i][j] += w * n[i] * n[j];
            }
        }
    }
    // A little is added to the diagonal, so that a direction no row
    // speaks of stays at zero; a second pass takes the error that makes
    // out of the answer again.
    let exact = a;
    for (i, row) in a.iter_mut().enumerate() {
        row[i] += 1e-6;
    }
    let det = det3(a);
    if det.abs() < 1e-300 {
        return None;
    }
    let solve = |b: V3| {
        let col = |k: usize| {
            let mut m = a;
            for i in 0..3 {
                m[i][k] = b[i];
            }
            det3(m) / det
        };
        [col(0), col(1), col(2)]
    };
    let first = solve(b);
    let left = [0, 1, 2].map(|i| b[i] - dot3(exact[i], first));
    Some(add3(first, solve(left)))
}

/// The point of a polyline that lies over the fraction `t` of its chord:
/// how far the line stands off its chord there, with no part along it.
fn over_chord(line: &[V3], t: f64) -> V3 {
    let (a, b) = (line[0], line[line.len() - 1]);
    let chord = sub3(b, a);
    let l2 = dot3(chord, chord);
    if l2 <= 0.0 {
        return a;
    }
    let u = |p: V3| dot3(sub3(p, a), chord) / l2;
    for w in line.windows(2) {
        let (u0, u1) = (u(w[0]), u(w[1]));
        if u0 <= t && t <= u1 && u1 > u0 {
            return lerp3(w[0], w[1], (t - u0) / (u1 - u0));
        }
    }
    lerp3(a, b, t)
}

/// What an O-grid would wrap: the faces of the picked blocks that get a
/// ring block (on the wall, or against a block that is not picked) and the
/// faces the ring ends on (open ends of the blocking).
pub struct Wrap {
    pub wrapped: Vec<([usize; 4], usize)>,
    pub through: Vec<[usize; 4]>,
}

pub fn wrap_of(doc: &Doc3, cx: &Ctx3, set: &BTreeSet<usize>) -> Wrap {
    let outside: BTreeSet<[usize; 4]> = doc.boundary_faces().into_iter().map(|f| sorted4(f.0)).collect();
    let (mut wrapped, mut through) = (Vec::new(), Vec::new());
    for (ring, block) in hull(doc, set) {
        if outside.contains(&sorted4(ring)) && !on_wall(doc, cx, ring) {
            through.push(ring);
        } else {
            wrapped.push((ring, block));
        }
    }
    Wrap { wrapped, through }
}

/// Why an O-grid is refused whose ring would end in an edge.
pub const SQUEEZED: &str = "The ring would be squeezed to nothing at a corner: an open face lies in line with a wall face there (the mouth of a branch that has no block yet?). Block what opens there first, or leave the blocks beside it out.";

/// How many points shape an inner edge of an O-grid.
const SHAPE_POINTS: usize = 7;
/// An inner edge that would bend by less than this share of its length
/// is left straight.
const STRAIGHT: f64 = 5e-3;

/// Inserts an O-grid into the blocks `set`: every corner on a wrapped
/// face gets a copy `depth` inside each of those faces, the picked blocks
/// move onto the copies, and each wrapped face gets a ring block between
/// itself and its copy, `layers` cells thick.
///
/// A copy on an open end stays in the plane of that end. An inner edge
/// does not copy the wall edge it came from: it bends as the block does
/// as a whole (the mean of its four edges that way), so the core follows
/// a bend of the duct but stays straight where the wall curves round it.
pub fn ogrid(doc: &Doc3, cx: &Ctx3, set: &BTreeSet<usize>, depth: f64, layers: usize) -> Result<Doc3, String> {
    if set.is_empty() {
        return Err("Pick the blocks the O-grid goes into.".into());
    }
    if set.iter().any(|&b| b >= doc.file.blocks.len()) {
        return Err("No such block.".into());
    }
    if depth.is_nan() || depth <= 0.0 || layers == 0 {
        return Err("The ring needs a depth above zero and at least one cell.".into());
    }
    let Wrap { wrapped, through } = wrap_of(doc, cx, set);
    if wrapped.is_empty() {
        return Err("None of the picked blocks has a face on the wall or against another block: there is nothing to put a ring on.".into());
    }
    let pts = |r: &[usize; 4]| r.map(|v| doc.p(v));
    let mut rows: BTreeMap<usize, Vec<(V3, f64, f64)>> = BTreeMap::new();
    for (ring, _) in &wrapped {
        let inward = mul3(unit3(ring_normal(&pts(ring))), -1.0);
        for &v in ring {
            rows.entry(v).or_default().push((inward, depth, 1.0));
        }
    }
    for ring in &through {
        let n = unit3(ring_normal(&pts(ring)));
        for v in ring {
            if let Some(r) = rows.get_mut(v) {
                r.push((n, 0.0, 1e3));
            }
        }
    }
    let mut d = doc.clone();
    let mut copy: BTreeMap<usize, usize> = BTreeMap::new();
    for (&v, r) in &rows {
        let by = least_move(r)
            .filter(|by| len3(*by) < 4.0 * depth)
            .ok_or("The walls meet too sharply at a corner of the picked blocks for a ring of this depth.")?;
        // An open face in line with a wall face (the mouth of a branch
        // that has no block yet): the copy must stay in the open face and
        // go into the wall face at once, so the ring there would have no
        // depth. KoflCraft grids such a block, at a scaled Jacobian of a
        // thousandth.
        if r.iter().any(|&(inward, _, weight)| weight == 1.0 && dot3(by, inward) < 0.5 * depth) {
            return Err(SQUEEZED.into());
        }
        d.file.vertices.push(add3(doc.p(v), by));
        copy.insert(v, d.file.vertices.len() - 1);
    }
    let inner = |v: usize| copy.get(&v).copied().unwrap_or(v);
    for &b in set {
        d.file.blocks[b].vertices = doc.file.blocks[b].vertices.map(inner);
    }
    let count = |a: usize, b: usize| doc.count_of(a, b).unwrap_or(cx.cells.max(1));
    for (ring, block) in &wrapped {
        let up = ring.map(inner);
        let mut v = [ring[0], ring[1], ring[2], ring[3], up[0], up[1], up[2], up[3]];
        let p = v.map(|i| d.file.vertices[i]);
        if dot3(cross3(sub3(p[1], p[0]), sub3(p[3], p[0])), sub3(p[4], p[0])) < 0.0 {
            v = [v[0], v[3], v[2], v[1], v[4], v[7], v[6], v[5]];
        }
        d.file.blocks.push(BlockFile {
            vertices: v,
            cells: [count(v[0], v[1]), count(v[0], v[3]), layers],
            domain: doc.file.blocks[*block].domain.clone(),
        });
    }
    for (i, b) in d.file.blocks.iter().enumerate() {
        let changed = set.contains(&i) || i >= doc.file.blocks.len();
        if changed && folded(&b.vertices.map(|v| d.file.vertices[v])) {
            return Err("The ring is deeper than the picked blocks allow: a block would fold. Make it thinner.".into());
        }
    }
    // The shape of the inner edges.
    let t_of = |i: usize| (i + 1) as f64 / (SHAPE_POINTS + 1) as f64;
    let mut shape: BTreeMap<(usize, usize), (Vec<V3>, f64)> = BTreeMap::new();
    for &b in set {
        let v = doc.file.blocks[b].vertices;
        for four in HEX_EDGES {
            let lines: Vec<Vec<V3>> = four.iter().map(|&(p, q)| edge_points3(doc, cx, v[p], v[q])).collect();
            let bend: Vec<V3> = (0..SHAPE_POINTS)
                .map(|i| {
                    let off = |l: &Vec<V3>| sub3(over_chord(l, t_of(i)), lerp3(l[0], l[l.len() - 1], t_of(i)));
                    mul3(lines.iter().fold([0.0; 3], |s, l| add3(s, off(l))), 0.25)
                })
                .collect();
            for (p, q) in four {
                let (Some(&a), Some(&c)) = (copy.get(&v[p]), copy.get(&v[q])) else {
                    continue;
                };
                let mut mine = bend.clone();
                if a > c {
                    mine.reverse();
                }
                let (sum, n) = shape.entry(key(a, c)).or_insert_with(|| (vec![[0.0; 3]; SHAPE_POINTS], 0.0));
                for (s, m) in sum.iter_mut().zip(&mine) {
                    *s = add3(*s, *m);
                }
                *n += 1.0;
            }
        }
    }
    for ((a, c), (sum, n)) in shape {
        let (pa, pc) = (d.file.vertices[a], d.file.vertices[c]);
        let bend: Vec<V3> = sum.iter().map(|s| mul3(*s, 1.0 / n)).collect();
        if bend.iter().map(|b| len3(*b)).fold(0.0, f64::max) > STRAIGHT * dist3(pa, pc) {
            let through = bend.iter().enumerate().map(|(i, b)| add3(lerp3(pa, pc, t_of(i)), *b)).collect();
            d.vias.insert((a, c), through);
            d.routes.insert((a, c), Route3::Through);
        }
    }
    harmonise(&mut d);
    rebuild(&mut d, cx)?;
    Ok(d)
}

/// How a copy of blocks is placed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Motion {
    /// Mirrored at the plane through `origin` with `normal`.
    Mirror { origin: V3, normal: V3 },
    /// Moved by a vector.
    Shift { by: V3 },
}

impl Motion {
    pub fn of(self, p: V3) -> V3 {
        match self {
            Motion::Mirror { origin, normal } => {
                let n = unit3(normal);
                sub3(p, mul3(n, 2.0 * dot3(sub3(p, origin), n)))
            }
            Motion::Shift { by } => add3(p, by),
        }
    }
    fn flips(self) -> bool {
        matches!(self, Motion::Mirror { .. })
    }
}

/// Where a copied corner lands: on the block corner that is there, else,
/// when its original was on the surface, on the line corner, the sharp
/// line or the wall near by, else free.
fn land(doc: &Doc3, cx: &Ctx3, target: V3, tied: bool, side: f64) -> Pick3 {
    let old = |p: V3, t: Tie3| pick_of(doc, (p, t), 0.02 * side);
    if let Pick3::Old(v) = old(target, Tie3::Free) {
        return Pick3::Old(v);
    }
    let surf = cx.surf;
    let (q, _, off) = surf.closest(target);
    if !tied || off >= 0.25 * side {
        return Pick3::New(target, Tie3::Free);
    }
    let (q, t) = tie_at(surf, q, 1e-6 * surf.diag);
    let (q, t) = snap_to_lines(surf, q, if t == Tie3::Free { Tie3::Wall } else { t }, 0.05 * side);
    old(q, t)
}

/// A copy of the blocks `set`, mirrored or moved. A corner that lands on
/// a corner of the blocking is that corner (a mirror plane through a face
/// leaves copy and original joined there); the other corners settle on
/// the geometry as their originals sat on it. Cell counts and the set
/// ways of the edges go with the copy.
pub fn copy_blocks(doc: &Doc3, cx: &Ctx3, set: &BTreeSet<usize>, motion: Motion) -> Result<Doc3, String> {
    if set.is_empty() {
        return Err("Pick the blocks to copy.".into());
    }
    if set.iter().any(|&b| b >= doc.file.blocks.len()) {
        return Err("No such block.".into());
    }
    if let Motion::Mirror { normal, .. } = motion
        && len3(normal) < 1e-12
    {
        return Err("The mirror plane has no direction.".into());
    }
    let side = least_side(doc, set);
    let verts: BTreeSet<usize> = set.iter().flat_map(|&b| doc.file.blocks[b].vertices).collect();
    let edges: BTreeSet<(usize, usize)> = set
        .iter()
        .flat_map(|&b| {
            let v = doc.file.blocks[b].vertices;
            HEX_EDGES.iter().flatten().map(move |&(p, q)| key(v[p], v[q]))
        })
        .collect();
    let landed = |v: usize, by: V3| land(doc, cx, add3(motion.of(doc.p(v)), by), doc.tie(v).on_surface(), side);
    let mut picks: BTreeMap<usize, Pick3> = verts.iter().map(|&v| (v, landed(v, [0.0; 3]))).collect();
    // A corner that was drawn onto a corner of lines near where it landed
    // takes its neighbours along: the face between them keeps its shape.
    let drawn: BTreeMap<usize, V3> = picks
        .iter()
        .filter_map(|(&v, pick)| match pick {
            Pick3::New(q, Tie3::Fixed { .. }) => Some((v, sub3(*q, motion.of(doc.p(v))))),
            _ => None,
        })
        .filter(|(_, by)| len3(*by) > 1e-9 * cx.surf.diag)
        .collect();
    for &(a, b) in &edges {
        for (v, beside) in [(a, b), (b, a)] {
            let loose = matches!(picks[&v], Pick3::New(_, t) if !matches!(t, Tie3::Fixed { .. }));
            if let (true, false, Some(&by)) = (loose, drawn.contains_key(&v), drawn.get(&beside)) {
                picks.insert(v, landed(v, by));
            }
        }
    }
    let mut d = doc.clone();
    let mut to: BTreeMap<usize, usize> = BTreeMap::new();
    for &v in &verts {
        to.insert(v, place(&mut d, picks[&v])?);
    }
    if verts.iter().all(|v| to[v] == *v) {
        return Err("The copy lands on the blocks themselves: move it further, or mirror at a plane beside them.".into());
    }
    let taken: BTreeSet<[usize; 8]> = doc
        .file
        .blocks
        .iter()
        .map(|b| {
            let mut s = b.vertices;
            s.sort_unstable();
            s
        })
        .collect();
    for &b in set {
        let src = &doc.file.blocks[b];
        let (mut v, mut cells) = (src.vertices.map(|x| to[&x]), src.cells);
        if motion.flips() {
            v = [v[0], v[3], v[2], v[1], v[4], v[7], v[6], v[5]];
            cells = [cells[1], cells[0], cells[2]];
        }
        let mut s = v;
        s.sort_unstable();
        if s.windows(2).any(|w| w[0] == w[1]) {
            return Err("Two corners of a copied block land on the same corner.".into());
        }
        if taken.contains(&s) {
            return Err("A block is there already, on the corners the copy lands on.".into());
        }
        if folded(&v.map(|i| d.file.vertices[i])) {
            return Err("A copied block would fold where its corners land on the geometry.".into());
        }
        d.file.blocks.push(BlockFile {
            vertices: v,
            cells,
            domain: src.domain.clone(),
        });
    }
    // The set ways and the must-pass points of the copied edges.
    let before = doc.edges();
    for &(a, b) in &edges {
        let (na, nb) = (to[&a], to[&b]);
        if before.contains(&key(na, nb)) {
            continue;
        }
        let route = doc.route(a, b);
        let mut via: Vec<V3> = doc.via(a, b).into_iter().map(|p| motion.of(p)).collect();
        if route != Route3::Through {
            via = via.into_iter().map(|p| cx.surf.closest(p).0).collect();
        }
        if na > nb {
            via.reverse();
        }
        if !via.is_empty() {
            d.vias.insert(key(na, nb), via);
        }
        if matches!(route, Route3::Straight | Route3::Wall | Route3::Through) {
            d.routes.insert(key(na, nb), route);
        }
    }
    harmonise(&mut d);
    rebuild(&mut d, cx)?;
    Ok(d)
}

/// Which block's face covers each triangle of the wall, and how much of
/// the wall's area is covered.
pub struct Cover {
    pub block: Vec<Option<u32>>,
    pub covered: f64,
    pub area: f64,
}

impl Cover {
    pub fn share(&self) -> f64 {
        if self.area > 0.0 { self.covered / self.area } else { 0.0 }
    }
}

/// How finely a wall face is sampled for the cover.
const COVER_GRID: usize = 8;

/// A wall face as the cover sees it: its patch, put on the wall point by
/// point, and how far from it a point of the wall may lie and still be on
/// the face.
struct FacePatch {
    owner: u32,
    grid: Vec<Vec<V3>>,
    reach: f64,
    lo: V3,
    hi: V3,
}

impl FacePatch {
    fn new(doc: &Doc3, cx: &Ctx3, ring: [usize; 4], owner: usize) -> Self {
        let (surf, n) = (cx.surf, COVER_GRID);
        let grid: Vec<Vec<V3>> = face_patch(doc, cx, ring, n)
            .into_iter()
            .map(|row| row.into_iter().map(|p| surf.closest(p).0).collect())
            .collect();
        let cells = || (0..n).flat_map(|i| (0..n).map(move |j| (i, j)));
        let cell = cells()
            .map(|(i, j)| dist3(grid[i][j], grid[i + 1][j]).max(dist3(grid[i][j], grid[i][j + 1])))
            .fold(0.0, f64::max);
        // How far the flat cells of the grid lie off the wall.
        let sag = cells()
            .map(|(i, j)| {
                let middle = lerp3(
                    lerp3(grid[i][j], grid[i + 1][j], 0.5),
                    lerp3(grid[i][j + 1], grid[i + 1][j + 1], 0.5),
                    0.5,
                );
                surf.closest(middle).2
            })
            .fold(0.0, f64::max);
        let reach = 2.0 * sag + 0.02 * cell + 1e-9 * surf.diag;
        let (mut lo, mut hi) = (grid[0][0], grid[0][0]);
        for p in grid.iter().flatten() {
            for k in 0..3 {
                lo[k] = lo[k].min(p[k] - reach);
                hi[k] = hi[k].max(p[k] + reach);
            }
        }
        Self {
            owner: owner as u32,
            grid,
            reach,
            lo,
            hi,
        }
    }

    /// Whether the point `p` of the wall lies on the face.
    fn holds(&self, p: V3) -> bool {
        if (0..3).any(|k| p[k] < self.lo[k] || p[k] > self.hi[k]) {
            return false;
        }
        let n = COVER_GRID;
        let mut best = (0, 0, f64::INFINITY);
        for (i, row) in self.grid.iter().enumerate() {
            for (j, q) in row.iter().enumerate() {
                let d = dist3(*q, p);
                if d < best.2 {
                    best = (i, j, d);
                }
            }
        }
        let g = &self.grid;
        for i in best.0.saturating_sub(1)..(best.0 + 1).min(n) {
            for j in best.1.saturating_sub(1)..(best.1 + 1).min(n) {
                let (a, b, c, e) = (g[i][j], g[i + 1][j], g[i + 1][j + 1], g[i][j + 1]);
                for q in [closest_on_triangle(p, a, b, c), closest_on_triangle(p, a, c, e)] {
                    if dist3(q, p) < self.reach {
                        return true;
                    }
                }
            }
        }
        false
    }
}

/// The cover of the wall by the blocking's wall faces: from the triangles
/// under each face, a flood over the neighbouring triangles whose middle
/// lies on the face. A triangle counts as covered as a whole, by the face
/// its middle lies on. A triangle at a corner of a face can have no
/// neighbour on that face; the triangles the floods stopped at are
/// therefore asked again, face by face.
pub fn cover(doc: &Doc3, cx: &Ctx3) -> Cover {
    let surf = cx.surf;
    let next = surf.neighbours();
    let middle = |t: usize| mean3(&surf.corners(t));
    let faces: Vec<FacePatch> = doc
        .boundary_faces()
        .into_iter()
        .filter(|f| on_wall(doc, cx, f.0))
        .map(|(ring, owner, _)| FacePatch::new(doc, cx, ring, owner))
        .collect();
    let mut block: Vec<Option<u32>> = vec![None; surf.tris.len()];
    // The face that looked at a triangle last, counted from one.
    let mut seen = vec![0u32; surf.tris.len()];
    let mut stopped: Vec<usize> = Vec::new();
    for (k, face) in faces.iter().enumerate() {
        let mut todo: Vec<usize> = face.grid.iter().flatten().map(|p| surf.closest(*p).1).collect();
        while let Some(t) = todo.pop() {
            if seen[t] == k as u32 + 1 || block[t].is_some() {
                continue;
            }
            seen[t] = k as u32 + 1;
            if !face.holds(middle(t)) {
                stopped.push(t);
                continue;
            }
            block[t] = Some(face.owner);
            todo.extend(next[t].iter().filter(|&&m| m != u32::MAX).map(|&m| m as usize));
        }
    }
    for t in stopped {
        if block[t].is_none() {
            let m = middle(t);
            block[t] = faces.iter().find(|f| f.holds(m)).map(|f| f.owner);
        }
    }
    let size = |t: usize| {
        let [a, b, c] = surf.corners(t);
        0.5 * len3(cross3(sub3(b, a), sub3(c, a)))
    };
    let area: f64 = (0..surf.tris.len()).map(size).sum();
    let covered: f64 = (0..surf.tris.len()).filter(|&t| block[t].is_some()).map(size).sum();
    Cover { block, covered, area }
}
