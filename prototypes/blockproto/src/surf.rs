//! The surface a 3D blocking is tied to: the welded triangles of an STL,
//! its sharp lines, the closest point and the first hit of a ray (a box
//! tree), cuts by a plane, paths on the wall and the march of a section
//! along a duct. Small and plain on purpose: a prototype's stand-in for
//! what KoflCraft's shared crates and the published methods will do in the
//! editor (geodesic paths by edge flips, Sharp and Crane 2020).

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

pub type V3 = [f64; 3];

pub fn sub3(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn add3(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub fn mul3(a: V3, s: f64) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}
pub fn dot3(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn cross3(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
pub fn len3(a: V3) -> f64 {
    dot3(a, a).sqrt()
}
pub fn dist3(a: V3, b: V3) -> f64 {
    len3(sub3(a, b))
}
pub fn lerp3(a: V3, b: V3, t: f64) -> V3 {
    add3(a, mul3(sub3(b, a), t))
}
pub fn unit3(a: V3) -> V3 {
    let l = len3(a);
    if l > 0.0 { mul3(a, 1.0 / l) } else { [0.0, 0.0, 1.0] }
}
pub fn mean3(p: &[V3]) -> V3 {
    let s = p.iter().fold([0.0; 3], |s, &q| add3(s, q));
    mul3(s, 1.0 / p.len().max(1) as f64)
}
pub fn polyline_len3(p: &[V3]) -> f64 {
    p.windows(2).map(|w| dist3(w[0], w[1])).sum()
}
/// The point at fraction `t` of a polyline's length.
pub fn at_fraction3(p: &[V3], t: f64) -> V3 {
    let total = polyline_len3(p);
    let mut left = t.clamp(0.0, 1.0) * total;
    for w in p.windows(2) {
        let l = dist3(w[0], w[1]);
        if left <= l && l > 0.0 {
            return lerp3(w[0], w[1], left / l);
        }
        left -= l;
    }
    *p.last().unwrap_or(&[0.0; 3])
}
/// Two unit vectors that span the plane of normal `n`, right-handed with it.
pub fn basis3(n: V3) -> (V3, V3) {
    let n = unit3(n);
    let helper = if n[0].abs() < 0.8 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
    let u = unit3(cross3(helper, n));
    (u, cross3(n, u))
}

/// The closest point of triangle `a b c` to `p` (Ericson, Real-Time
/// Collision Detection, 5.1.5).
pub fn closest_on_triangle(p: V3, a: V3, b: V3, c: V3) -> V3 {
    let (ab, ac, ap) = (sub3(b, a), sub3(c, a), sub3(p, a));
    let (d1, d2) = (dot3(ab, ap), dot3(ac, ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp = sub3(p, b);
    let (d3, d4) = (dot3(ab, bp), dot3(ac, bp));
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return add3(a, mul3(ab, d1 / (d1 - d3)));
    }
    let cp = sub3(p, c);
    let (d5, d6) = (dot3(ab, cp), dot3(ac, cp));
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return add3(a, mul3(ac, d2 / (d2 - d6)));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return add3(b, mul3(sub3(c, b), w));
    }
    let denom = 1.0 / (va + vb + vc);
    add3(a, add3(mul3(ab, vb * denom), mul3(ac, vc * denom)))
}

/// A polyline in space with its running length: a sharp line of the
/// surface, or a loop of a cut.
#[derive(Clone, Debug)]
pub struct Line3 {
    pub pts: Vec<V3>,
    /// The surface's vertex under each point (sharp lines only).
    pub verts: Vec<u32>,
    pub closed: bool,
    cum: Vec<f64>,
}

impl Line3 {
    pub fn new(pts: Vec<V3>, verts: Vec<u32>, closed: bool) -> Self {
        let n = pts.len();
        let segs = if closed { n } else { n.saturating_sub(1) };
        let mut cum = vec![0.0];
        for i in 0..segs {
            cum.push(cum[i] + dist3(pts[i], pts[(i + 1) % n]));
        }
        Self { pts, verts, closed, cum }
    }
    pub fn n_seg(&self) -> usize {
        self.cum.len() - 1
    }
    pub fn length(&self) -> f64 {
        *self.cum.last().unwrap_or(&0.0)
    }
    /// The arc length at point `i`.
    pub fn s_of(&self, i: usize) -> f64 {
        self.cum[i.min(self.cum.len() - 1)]
    }
    fn wrap(&self, s: f64) -> f64 {
        let total = self.length();
        if self.closed && total > 0.0 {
            s.rem_euclid(total)
        } else {
            s.clamp(0.0, total)
        }
    }
    pub fn at(&self, s: f64) -> V3 {
        let s = self.wrap(s);
        let n = self.pts.len();
        let i = self.cum.partition_point(|&c| c <= s).clamp(1, self.n_seg().max(1)) - 1;
        let l = self.cum[i + 1] - self.cum[i];
        let t = if l > 0.0 { ((s - self.cum[i]) / l).clamp(0.0, 1.0) } else { 0.0 };
        lerp3(self.pts[i], self.pts[(i + 1) % n], t)
    }
    fn closest_on_segment(&self, i: usize, p: V3) -> (f64, V3, f64) {
        let (a, b) = (self.pts[i], self.pts[(i + 1) % self.pts.len()]);
        let d = sub3(b, a);
        let l2 = dot3(d, d);
        let t = if l2 > 0.0 {
            (dot3(sub3(p, a), d) / l2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let c = lerp3(a, b, t);
        (self.cum[i] + t * l2.sqrt(), c, dist3(c, p))
    }
    /// Arc length, point and distance of the closest point to `p`.
    pub fn closest(&self, p: V3) -> (f64, V3, f64) {
        (0..self.n_seg())
            .map(|i| self.closest_on_segment(i, p))
            .min_by(|a, b| a.2.total_cmp(&b.2))
            .unwrap_or((0.0, self.pts[0], f64::INFINITY))
    }
    /// The length of the way from `s0` to `s1`; forward runs with the
    /// points. An open line has one way only.
    pub fn path_len(&self, s0: f64, s1: f64, forward: bool) -> Option<f64> {
        let total = self.length();
        if self.closed {
            Some(if forward {
                (s1 - s0).rem_euclid(total)
            } else {
                (s0 - s1).rem_euclid(total)
            })
        } else {
            (forward == (s1 >= s0)).then_some((s1 - s0).abs())
        }
    }
    /// The points of the way from `s0` to `s1`, both ends included.
    pub fn path(&self, s0: f64, s1: f64, forward: bool) -> Option<Vec<V3>> {
        let span = self.path_len(s0, s1, forward)?;
        let total = self.length();
        let offset = |c: f64| {
            let d = if forward { c - s0 } else { s0 - c };
            if self.closed { d.rem_euclid(total) } else { d }
        };
        let eps = 1e-9 * total.max(1e-30);
        let mut inner: Vec<(f64, V3)> = (0..self.pts.len())
            .map(|k| (offset(self.cum[k]), self.pts[k]))
            .filter(|t| t.0 > eps && t.0 < span - eps)
            .collect();
        inner.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut out = vec![self.at(s0)];
        out.extend(inner.into_iter().map(|t| t.1));
        out.push(self.at(s1));
        Some(out)
    }
    /// The centre of the area a closed, nearly flat loop bounds; the mean
    /// of its length for an open one.
    pub fn centroid(&self, normal: V3) -> V3 {
        let c0 = mean3(&self.pts);
        if !self.closed || self.pts.len() < 3 {
            return c0;
        }
        let (u, v) = basis3(normal);
        let flat: Vec<[f64; 2]> = self.pts.iter().map(|&p| [dot3(sub3(p, c0), u), dot3(sub3(p, c0), v)]).collect();
        let (mut area, mut cx, mut cy) = (0.0, 0.0, 0.0);
        for i in 0..flat.len() {
            let (a, b) = (flat[i], flat[(i + 1) % flat.len()]);
            let w = a[0] * b[1] - b[0] * a[1];
            area += w;
            cx += (a[0] + b[0]) * w;
            cy += (a[1] + b[1]) * w;
        }
        if area.abs() < 1e-30 {
            return c0;
        }
        add3(c0, add3(mul3(u, cx / (3.0 * area)), mul3(v, cy / (3.0 * area))))
    }
    /// Whether `p` lies inside this closed, nearly flat loop, seen along
    /// `normal` (crossing count).
    pub fn contains(&self, p: V3, normal: V3) -> bool {
        if !self.closed || self.pts.len() < 3 {
            return false;
        }
        let (u, v) = basis3(normal);
        let flat: Vec<[f64; 2]> = self.pts.iter().map(|&q| [dot3(sub3(q, p), u), dot3(sub3(q, p), v)]).collect();
        let mut inside = false;
        for i in 0..flat.len() {
            let (a, b) = (flat[i], flat[(i + 1) % flat.len()]);
            if (a[1] > 0.0) != (b[1] > 0.0) && a[0] + (b[0] - a[0]) * a[1] / (a[1] - b[1]) > 0.0 {
                inside = !inside;
            }
        }
        inside
    }
    /// The mean distance of the points from `c`: the size of a section.
    pub fn radius(&self, c: V3) -> f64 {
        self.pts.iter().map(|&p| dist3(p, c)).sum::<f64>() / self.pts.len().max(1) as f64
    }
}

#[derive(Clone, Copy)]
struct Node {
    lo: V3,
    hi: V3,
    /// A leaf holds `count` triangles from `start` of the order; an inner
    /// node's children are `start` and `start + 1`.
    start: u32,
    count: u32,
}

fn box_dist2(p: V3, lo: V3, hi: V3) -> f64 {
    (0..3).map(|k| (lo[k] - p[k]).max(0.0).max(p[k] - hi[k]).powi(2)).sum()
}

fn ray_box(o: V3, d: V3, inv: V3, lo: V3, hi: V3, tmax: f64) -> bool {
    let (mut t0, mut t1) = (0.0f64, tmax);
    for k in 0..3 {
        if d[k] == 0.0 {
            // A ray that runs square to this axis: it meets the box only
            // from between its two faces. (Zero times infinity is no
            // number: a ray lying in a face of the box was lost.)
            if o[k] < lo[k] || o[k] > hi[k] {
                return false;
            }
            continue;
        }
        let (a, b) = ((lo[k] - o[k]) * inv[k], (hi[k] - o[k]) * inv[k]);
        t0 = t0.max(a.min(b));
        t1 = t1.min(a.max(b));
    }
    t0 <= t1
}

/// The surface.
pub struct Surf {
    pub pts: Vec<V3>,
    pub tris: Vec<[u32; 3]>,
    /// The number each triangle had among the triangles it was made
    /// from (a triangle with two corners in one place is left out).
    pub source: Vec<u32>,
    /// The sharp lines: where two faces meet at more than the corner
    /// angle, and the rims of an open surface.
    pub lines: Vec<Line3>,
    /// The vertices where sharp lines end, meet or turn sharply.
    pub line_corners: Vec<u32>,
    pub centre: V3,
    pub diag: f64,
    nodes: Vec<Node>,
    order: Vec<u32>,
    /// The triangle across each side of a triangle (`u32::MAX`: none, or
    /// more than one).
    next: Vec<[u32; 3]>,
    /// Wall paths found so far, by their two ends: a blocking under edit
    /// asks for the same paths again and again.
    paths: std::cell::RefCell<HashMap<[u64; 6], Vec<V3>>>,
}

impl Surf {
    pub fn from_stl(path: &Path, corner_deg: f64) -> Result<Self, String> {
        let mesh = murmel_mesh::stl::read_stl_with(path, false).map_err(|e| format!("{}: {e:?}", path.display()))?;
        let tris: Vec<[V3; 3]> = mesh
            .boundary
            .iter()
            .filter(|t| t.len() == 3)
            .map(|t| [mesh.points[t[0] as usize], mesh.points[t[1] as usize], mesh.points[t[2] as usize]])
            .collect();
        Self::new(&tris, corner_deg)
    }

    /// Welds the triangles' corners and finds the sharp lines.
    pub fn new(soup: &[[V3; 3]], corner_deg: f64) -> Result<Self, String> {
        if soup.is_empty() {
            return Err("The surface has no triangles.".into());
        }
        let all: Vec<V3> = soup.iter().flatten().copied().collect();
        let (mut lo, mut hi) = (all[0], all[0]);
        for p in &all {
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
        let diag = dist3(lo, hi);
        let tol = 1e-7 * diag.max(1e-30);
        let mut index: HashMap<[i64; 3], u32> = HashMap::new();
        let mut pts: Vec<V3> = Vec::new();
        let mut weld = |p: V3| {
            let key = [
                (p[0] / tol).round() as i64,
                (p[1] / tol).round() as i64,
                (p[2] / tol).round() as i64,
            ];
            *index.entry(key).or_insert_with(|| {
                pts.push(p);
                pts.len() as u32 - 1
            })
        };
        let (source, tris): (Vec<u32>, Vec<[u32; 3]>) = soup
            .iter()
            .map(|t| [weld(t[0]), weld(t[1]), weld(t[2])])
            .enumerate()
            .filter(|(_, t)| t[0] != t[1] && t[1] != t[2] && t[0] != t[2])
            .map(|(i, t)| (i as u32, t))
            .unzip();
        let mut s = Self {
            pts,
            tris,
            source,
            lines: Vec::new(),
            line_corners: Vec::new(),
            centre: lerp3(lo, hi, 0.5),
            diag,
            nodes: Vec::new(),
            order: Vec::new(),
            next: Vec::new(),
            paths: std::cell::RefCell::new(HashMap::new()),
        };
        s.build_tree();
        s.find_lines(corner_deg);
        Ok(s)
    }

    pub fn corners(&self, t: usize) -> [V3; 3] {
        let i = self.tris[t];
        [self.pts[i[0] as usize], self.pts[i[1] as usize], self.pts[i[2] as usize]]
    }
    pub fn normal(&self, t: usize) -> V3 {
        let [a, b, c] = self.corners(t);
        unit3(cross3(sub3(b, a), sub3(c, a)))
    }

    fn build_tree(&mut self) {
        let boxes: Vec<(V3, V3, V3)> = (0..self.tris.len())
            .map(|t| {
                let c = self.corners(t);
                let (mut lo, mut hi) = (c[0], c[0]);
                for p in &c[1..] {
                    for k in 0..3 {
                        lo[k] = lo[k].min(p[k]);
                        hi[k] = hi[k].max(p[k]);
                    }
                }
                (lo, hi, lerp3(lo, hi, 0.5))
            })
            .collect();
        self.order = (0..self.tris.len() as u32).collect();
        self.nodes.clear();
        self.nodes.push(Node {
            lo: [0.0; 3],
            hi: [0.0; 3],
            start: 0,
            count: self.tris.len() as u32,
        });
        let mut todo = vec![0usize];
        while let Some(n) = todo.pop() {
            let (start, count) = (self.nodes[n].start as usize, self.nodes[n].count as usize);
            let items = &mut self.order[start..start + count];
            let (mut lo, mut hi) = (boxes[items[0] as usize].0, boxes[items[0] as usize].1);
            let (mut clo, mut chi) = (boxes[items[0] as usize].2, boxes[items[0] as usize].2);
            for &t in items.iter() {
                let b = &boxes[t as usize];
                for k in 0..3 {
                    lo[k] = lo[k].min(b.0[k]);
                    hi[k] = hi[k].max(b.1[k]);
                    clo[k] = clo[k].min(b.2[k]);
                    chi[k] = chi[k].max(b.2[k]);
                }
            }
            self.nodes[n].lo = lo;
            self.nodes[n].hi = hi;
            if count <= 6 {
                continue;
            }
            let axis = (0..3).max_by(|&a, &b| (chi[a] - clo[a]).total_cmp(&(chi[b] - clo[b]))).unwrap_or(0);
            items.sort_by(|&a, &b| boxes[a as usize].2[axis].total_cmp(&boxes[b as usize].2[axis]));
            let half = count / 2;
            let left = self.nodes.len();
            self.nodes.push(Node {
                lo,
                hi,
                start: start as u32,
                count: half as u32,
            });
            self.nodes.push(Node {
                lo,
                hi,
                start: (start + half) as u32,
                count: (count - half) as u32,
            });
            self.nodes[n].start = left as u32;
            self.nodes[n].count = 0;
            todo.push(left);
            todo.push(left + 1);
        }
    }

    /// The closest point of the surface to `p`: point, triangle, distance.
    pub fn closest(&self, p: V3) -> (V3, usize, f64) {
        let mut best = (p, 0usize, f64::INFINITY);
        let mut stack = vec![0usize];
        while let Some(n) = stack.pop() {
            let node = &self.nodes[n];
            if box_dist2(p, node.lo, node.hi) >= best.2 {
                continue;
            }
            if node.count > 0 {
                for &t in &self.order[node.start as usize..(node.start + node.count) as usize] {
                    let [a, b, c] = self.corners(t as usize);
                    let q = closest_on_triangle(p, a, b, c);
                    let d2 = dot3(sub3(q, p), sub3(q, p));
                    if d2 < best.2 {
                        best = (q, t as usize, d2);
                    }
                }
            } else {
                let (l, r) = (node.start as usize, node.start as usize + 1);
                let (dl, dr) = (
                    box_dist2(p, self.nodes[l].lo, self.nodes[l].hi),
                    box_dist2(p, self.nodes[r].lo, self.nodes[r].hi),
                );
                // The nearer child last, so it is looked at first.
                if dl < dr {
                    stack.push(r);
                    stack.push(l);
                } else {
                    stack.push(l);
                    stack.push(r);
                }
            }
        }
        (best.0, best.1, best.2.sqrt())
    }

    /// The first hit of the ray from `o` along the unit vector `d`:
    /// distance and triangle (Möller and Trumbore 1997).
    pub fn ray(&self, o: V3, d: V3) -> Option<(f64, usize)> {
        let inv = [1.0 / d[0], 1.0 / d[1], 1.0 / d[2]];
        let mut best: Option<(f64, usize)> = None;
        let mut stack = vec![0usize];
        while let Some(n) = stack.pop() {
            let node = &self.nodes[n];
            if !ray_box(o, d, inv, node.lo, node.hi, best.map_or(f64::INFINITY, |b| b.0)) {
                continue;
            }
            if node.count == 0 {
                stack.push(node.start as usize);
                stack.push(node.start as usize + 1);
                continue;
            }
            for &t in &self.order[node.start as usize..(node.start + node.count) as usize] {
                let [a, b, c] = self.corners(t as usize);
                let (e1, e2) = (sub3(b, a), sub3(c, a));
                let h = cross3(d, e2);
                let det = dot3(e1, h);
                if det.abs() < 1e-300 {
                    continue;
                }
                let s = sub3(o, a);
                let u = dot3(s, h) / det;
                let q = cross3(s, e1);
                let v = dot3(d, q) / det;
                let dist = dot3(e2, q) / det;
                if u >= -1e-9 && v >= -1e-9 && u + v <= 1.0 + 1e-9 && dist > 1e-9 * self.diag && best.is_none_or(|b| dist < b.0) {
                    best = Some((dist, t as usize));
                }
            }
        }
        best
    }

    /// Calls `f` with every triangle whose box comes within `radius` of
    /// `p`, by the tree.
    pub fn near(&self, p: V3, radius: f64, mut f: impl FnMut(usize)) {
        let r2 = radius * radius;
        let mut stack = vec![0usize];
        while let Some(n) = stack.pop() {
            let node = &self.nodes[n];
            if box_dist2(p, node.lo, node.hi) > r2 {
                continue;
            }
            if node.count == 0 {
                stack.push(node.start as usize);
                stack.push(node.start as usize + 1);
                continue;
            }
            for &t in &self.order[node.start as usize..(node.start + node.count) as usize] {
                f(t as usize);
            }
        }
    }

    /// The triangle across each side of each triangle.
    pub fn neighbours(&self) -> &[[u32; 3]] {
        &self.next
    }

    fn find_lines(&mut self, corner_deg: f64) {
        // Every side of every triangle, sorted so that the two triangles
        // of an edge come together (a sort, not a map: a surface of real
        // size has millions of sides).
        let mut sides: Vec<(u32, u32, u32, u8)> = Vec::with_capacity(3 * self.tris.len());
        for (t, tri) in self.tris.iter().enumerate() {
            for k in 0..3 {
                let (a, b) = (tri[k], tri[(k + 1) % 3]);
                sides.push((a.min(b), a.max(b), t as u32, k as u8));
            }
        }
        sides.sort_unstable();
        let cos_limit = corner_deg.to_radians().cos();
        self.next = vec![[u32::MAX; 3]; self.tris.len()];
        let mut sharp: Vec<(u32, u32)> = Vec::new();
        let mut i = 0;
        while i < sides.len() {
            let mut j = i + 1;
            while j < sides.len() && (sides[j].0, sides[j].1) == (sides[i].0, sides[i].1) {
                j += 1;
            }
            let (x, y) = (sides[i], sides[j - 1]);
            if j - i == 2 {
                self.next[x.2 as usize][x.3 as usize] = y.2;
                self.next[y.2 as usize][y.3 as usize] = x.2;
            }
            if j - i != 2 || dot3(self.normal(x.2 as usize), self.normal(y.2 as usize)) < cos_limit {
                sharp.push((x.0, x.1));
            }
            i = j;
        }
        let mut at: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        for &(a, b) in &sharp {
            at.entry(a).or_default().push(b);
            at.entry(b).or_default().push(a);
        }
        // A line ends where sharp edges meet in a number other than two,
        // or where two of them turn by more than the corner angle.
        let is_corner = |v: u32| {
            let n = &at[&v];
            if n.len() != 2 {
                return true;
            }
            let p = self.pts[v as usize];
            let (d0, d1) = (unit3(sub3(p, self.pts[n[0] as usize])), unit3(sub3(self.pts[n[1] as usize], p)));
            dot3(d0, d1) < cos_limit
        };
        let corners: Vec<u32> = at.keys().copied().filter(|&v| is_corner(v)).collect();
        let mut used: std::collections::BTreeSet<(u32, u32)> = std::collections::BTreeSet::new();
        let mut lines = Vec::new();
        let walk = |from: u32, to: u32, used: &mut std::collections::BTreeSet<(u32, u32)>| {
            let mut verts = vec![from, to];
            used.insert((from.min(to), from.max(to)));
            loop {
                let (prev, here) = (verts[verts.len() - 2], verts[verts.len() - 1]);
                if corners.binary_search(&here).is_ok() || here == verts[0] {
                    break;
                }
                let Some(&next) = at[&here]
                    .iter()
                    .find(|&&w| w != prev && !used.contains(&(here.min(w), here.max(w))))
                else {
                    break;
                };
                used.insert((here.min(next), here.max(next)));
                verts.push(next);
            }
            verts
        };
        for &c in &corners {
            for &w in &at[&c] {
                if !used.contains(&(c.min(w), c.max(w))) {
                    let verts = walk(c, w, &mut used);
                    lines.push((verts, false));
                }
            }
        }
        for &(a, b) in &sharp {
            if !used.contains(&(a, b)) {
                let mut verts = walk(a, b, &mut used);
                let closed = verts.len() > 2 && verts[0] == verts[verts.len() - 1];
                if closed {
                    verts.pop();
                }
                lines.push((verts, closed));
            }
        }
        self.lines = lines
            .into_iter()
            .map(|(verts, closed)| Line3::new(verts.iter().map(|&v| self.pts[v as usize]).collect(), verts, closed))
            .collect();
        self.line_corners = corners;
    }

    /// The loops and open lines where the plane through `origin` with
    /// `normal` cuts the surface.
    pub fn cut(&self, origin: V3, normal: V3) -> Vec<Line3> {
        let n = unit3(normal);
        let tol = 1e-9 * self.diag;
        let height = |p: V3| dot3(sub3(p, origin), n);
        let mut segments: Vec<(V3, V3)> = Vec::new();
        // Down the tree: only the boxes the plane passes through (round 4;
        // a surface of real size has a million triangles and the section
        // tool cuts it some thirty times for one section).
        let mut stack = vec![0usize];
        while let Some(i) = stack.pop() {
            let node = &self.nodes[i];
            let (centre, half) = (lerp3(node.lo, node.hi, 0.5), mul3(sub3(node.hi, node.lo), 0.5));
            let reach = half[0] * n[0].abs() + half[1] * n[1].abs() + half[2] * n[2].abs();
            if height(centre).abs() > reach + tol {
                continue;
            }
            if node.count == 0 {
                stack.push(node.start as usize);
                stack.push(node.start as usize + 1);
                continue;
            }
            for &t in &self.order[node.start as usize..(node.start + node.count) as usize] {
                let p = self.corners(t as usize);
                let h = p.map(height);
                let mut cross = [[0.0; 3]; 2];
                let mut found = 0;
                for k in 0..3 {
                    let (a, b) = (k, (k + 1) % 3);
                    if (h[a] > tol) != (h[b] > tol) && found < 2 {
                        cross[found] = lerp3(p[a], p[b], h[a] / (h[a] - h[b]));
                        found += 1;
                    }
                }
                if found == 2 && dist3(cross[0], cross[1]) > tol {
                    segments.push((cross[0], cross[1]));
                }
            }
        }
        chain3(&segments, 1e-7 * self.diag)
    }

    /// The section a plane cuts whose centre lies closest to `near`.
    pub fn section(&self, origin: V3, normal: V3, near: V3) -> Option<(Line3, V3)> {
        self.cut(origin, normal)
            .into_iter()
            .filter(|l| l.pts.len() >= 3)
            .map(|l| {
                let c = l.centroid(normal);
                (l, c)
            })
            .min_by(|a, b| dist3(a.1, near).total_cmp(&dist3(b.1, near)))
    }

    /// Moves a section plane by `distance` along a duct: in small steps
    /// along its normal, each time put back on the centre of the section
    /// it cuts and turned to the way the centres run. Returns the new
    /// centre and normal; stops where the duct ends or branches (the
    /// section opens, or its size jumps).
    pub fn march(&self, centre: V3, normal: V3, distance: f64) -> (V3, V3) {
        let Some((loop0, c0)) = self.section(centre, normal, centre) else {
            return (add3(centre, mul3(unit3(normal), distance)), unit3(normal));
        };
        let size = loop0.radius(c0).max(1e-6 * self.diag);
        let dir = distance.signum();
        let steps = ((distance.abs() / (0.12 * size)).ceil() as usize).clamp(1, 400);
        let h = distance.abs() / steps as f64;
        let (mut c, mut n) = (c0, unit3(normal));
        let mut last = size;
        for _ in 0..steps {
            let ahead = add3(c, mul3(n, dir * h));
            let same_duct = |s: &(Line3, V3)| s.0.closed && (s.0.radius(s.1) - last).abs() < 0.2 * last && dist3(s.1, ahead) < 2.0 * size;
            let Some((loop1, c1)) = self.section(ahead, n, ahead).filter(same_duct) else {
                break;
            };
            last = loop1.radius(c1);
            // Turn to the way the centres run, then cut again squarely.
            let turned = unit3(add3(n, mul3(unit3(sub3(c1, c)), dir)));
            let c2 = self.section(c1, turned, c1).filter(|s| dist3(s.1, c1) < size).map_or(c1, |s| s.1);
            // Keep the step's length: the centre found may lie a little off.
            let step = sub3(c2, c);
            let l = len3(step);
            if l < 1e-12 {
                break;
            }
            n = unit3(add3(turned, mul3(unit3(step), dir)));
            c = add3(c, mul3(step, h / l));
            c = self.section(c, n, c).filter(|s| dist3(s.1, c) < size).map_or(c, |s| s.1);
        }
        (c, n)
    }

    /// A path on the wall from `a` to `b`: the chord's midpoint is put on
    /// the wall, again and again, then the path is pulled short. Good for
    /// bends of the wall up to about a third of a turn; a must-pass point
    /// splits a longer one. The editor will use exact geodesics.
    pub fn wall_path(&self, a: V3, b: V3) -> Vec<V3> {
        let bits = [
            a[0].to_bits(),
            a[1].to_bits(),
            a[2].to_bits(),
            b[0].to_bits(),
            b[1].to_bits(),
            b[2].to_bits(),
        ];
        if let Some(p) = self.paths.borrow().get(&bits) {
            return p.clone();
        }
        let mut p = vec![a, b];
        for _ in 0..4 {
            let mut q = Vec::with_capacity(2 * p.len());
            for w in p.windows(2) {
                q.push(w[0]);
                q.push(self.closest(lerp3(w[0], w[1], 0.5)).0);
            }
            q.push(b);
            p = q;
        }
        for _ in 0..3 {
            for i in 1..p.len() - 1 {
                p[i] = self.closest(lerp3(p[i - 1], p[i + 1], 0.5)).0;
            }
        }
        let mut cache = self.paths.borrow_mut();
        if cache.len() > 50_000 {
            cache.clear();
        }
        cache.insert(bits, p.clone());
        p
    }

    /// The section of a duct through the point `p` of triangle `tri`: of
    /// the planes through `p` that stand on the wall there, the one whose
    /// closed cut through `p` is shortest. Returns the plane's normal.
    pub fn duct_normal(&self, p: V3, tri: usize) -> Option<V3> {
        let (u, v) = basis3(self.normal(tri));
        let tol = 1e-6 * self.diag;
        let length = |angle: f64| {
            let d = add3(mul3(u, angle.cos()), mul3(v, angle.sin()));
            self.cut(p, d)
                .into_iter()
                .filter(|l| l.closed && l.closest(p).2 < tol)
                .map(|l| l.length())
                .fold(f64::INFINITY, f64::min)
        };
        let step = 10f64.to_radians();
        let best = (0..18)
            .map(|k| k as f64 * step)
            .map(|a| (a, length(a)))
            .min_by(|x, y| x.1.total_cmp(&y.1))
            .filter(|t| t.1.is_finite())?;
        let (mut lo, mut hi) = (best.0 - step, best.0 + step);
        for _ in 0..6 {
            let (m1, m2) = (lo + (hi - lo) / 3.0, hi - (hi - lo) / 3.0);
            if length(m1) < length(m2) { hi = m2 } else { lo = m1 }
        }
        let a = 0.5 * (lo + hi);
        Some(add3(mul3(u, a.cos()), mul3(v, a.sin())))
    }

    /// The four corners of a block face on a section loop, counter-clockwise
    /// about `normal`: its four sharp corners if it has exactly four, else
    /// the four points furthest out along the diagonals of its own axes.
    pub fn section_corners(&self, section: &Line3, normal: V3, corner_deg: f64) -> Option<[V3; 4]> {
        if !section.closed || section.pts.len() < 4 {
            return None;
        }
        let n = unit3(normal);
        let c = section.centroid(n);
        let (u, v) = basis3(n);
        let flat: Vec<[f64; 2]> = section.pts.iter().map(|&p| [dot3(sub3(p, c), u), dot3(sub3(p, c), v)]).collect();
        let m = flat.len();
        let cos_limit = corner_deg.to_radians().cos();
        let sharp: Vec<usize> = (0..m)
            .filter(|&i| {
                let (a, b, d) = (flat[(i + m - 1) % m], flat[i], flat[(i + 1) % m]);
                let (e0, e1) = ([b[0] - a[0], b[1] - a[1]], [d[0] - b[0], d[1] - b[1]]);
                let (l0, l1) = ((e0[0] * e0[0] + e0[1] * e0[1]).sqrt(), (e1[0] * e1[0] + e1[1] * e1[1]).sqrt());
                l0 > 0.0 && l1 > 0.0 && (e0[0] * e1[0] + e0[1] * e1[1]) / (l0 * l1) < cos_limit
            })
            .collect();
        let mut picked: Vec<usize> = if sharp.len() == 4 {
            sharp
        } else {
            // The loop's own axes: the directions of its largest and
            // smallest spread.
            let (mut sxx, mut sxy, mut syy) = (0.0, 0.0, 0.0);
            for f in &flat {
                sxx += f[0] * f[0];
                sxy += f[0] * f[1];
                syy += f[1] * f[1];
            }
            let angle = 0.5 * (2.0 * sxy).atan2(sxx - syy);
            let (ax, ay) = ([angle.cos(), angle.sin()], [-angle.sin(), angle.cos()]);
            let far = |sx: f64, sy: f64| {
                (0..m)
                    .max_by(|&i, &j| {
                        let f = |k: usize| sx * (flat[k][0] * ax[0] + flat[k][1] * ax[1]) + sy * (flat[k][0] * ay[0] + flat[k][1] * ay[1]);
                        f(i).total_cmp(&f(j))
                    })
                    .unwrap_or(0)
            };
            vec![far(1.0, 1.0), far(-1.0, 1.0), far(-1.0, -1.0), far(1.0, -1.0)]
        };
        picked.sort_by(|&i, &j| flat[i][1].atan2(flat[i][0]).total_cmp(&flat[j][1].atan2(flat[j][0])));
        picked.dedup();
        (picked.len() == 4).then(|| {
            [
                section.pts[picked[0]],
                section.pts[picked[1]],
                section.pts[picked[2]],
                section.pts[picked[3]],
            ]
        })
    }
}

/// Chains segments into polylines; a chain whose ends meet is closed.
pub fn chain3(segments: &[(V3, V3)], tol: f64) -> Vec<Line3> {
    let key = |p: V3| {
        [
            (p[0] / tol).round() as i64,
            (p[1] / tol).round() as i64,
            (p[2] / tol).round() as i64,
        ]
    };
    let mut at: HashMap<[i64; 3], Vec<(usize, bool)>> = HashMap::new();
    for (i, s) in segments.iter().enumerate() {
        at.entry(key(s.0)).or_default().push((i, true));
        at.entry(key(s.1)).or_default().push((i, false));
    }
    let mut used = vec![false; segments.len()];
    let mut out = Vec::new();
    for start in 0..segments.len() {
        if used[start] {
            continue;
        }
        used[start] = true;
        let mut pts = std::collections::VecDeque::from([segments[start].0, segments[start].1]);
        for front in [false, true] {
            loop {
                let end = if front { pts[0] } else { pts[pts.len() - 1] };
                let Some(&(i, first)) = at.get(&key(end)).and_then(|v| v.iter().find(|t| !used[t.0])) else {
                    break;
                };
                used[i] = true;
                let other = if first { segments[i].1 } else { segments[i].0 };
                if front {
                    pts.push_front(other);
                } else {
                    pts.push_back(other);
                }
            }
        }
        let mut pts: Vec<V3> = pts.into();
        let closed = pts.len() > 3 && key(pts[0]) == key(pts[pts.len() - 1]);
        if closed {
            pts.pop();
        }
        out.push(Line3::new(pts, Vec::new(), closed));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shapes3;

    /// Invariant: a ray that lies in the plane of a seam of the wall (its
    /// direction has no part along z, and the triangles on both sides of
    /// the seam end at z = 0) hits the wall. Breaks if the box test
    /// multiplies a zero distance by an infinite slope, which is no
    /// number and threw the boxes on both sides away: found on the fine
    /// pipe, where one ray in ten thousand ran along a seam. No other
    /// test casts a ray exactly in an axis plane.
    #[test]
    fn a_ray_in_the_plane_of_a_seam_hits_the_wall() {
        let s = Surf::new(&shapes3::pipe(48, 32), 30.0).unwrap();
        let o = [-0.55, -shapes3::BEND_R, 0.0];
        for d in [[0.0, -1.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]] {
            let (reach, _) = s.ray(o, d).expect("the wall beside the centre line");
            assert!((reach - shapes3::PIPE_R).abs() < 1e-3 * shapes3::PIPE_R, "{d:?}: {reach}");
        }
    }

    /// Invariant: the tree gives every triangle whose middle lies within
    /// reach of a point, as a walk over all triangles does. Breaks if a
    /// box is thrown away that reaches into the ball, and with it part of
    /// the wall a new corner's normal is averaged over. The sweeps test
    /// the normal's use, not that no triangle is missed.
    #[test]
    fn the_tree_finds_every_triangle_within_reach() {
        let s = Surf::new(&shapes3::pipe(48, 32), 30.0).unwrap();
        let middle = |t: usize| mean3(&s.corners(t));
        for (p, radius) in [([0.4, -1.1, 0.1], 0.35), ([-0.9, -1.3, 0.3], 0.1), ([1.3, 0.5, 0.0], 5.0)] {
            let mut found = Vec::new();
            s.near(p, radius, |t| {
                if dist3(middle(t), p) < radius {
                    found.push(t);
                }
            });
            found.sort_unstable();
            let all: Vec<usize> = (0..s.tris.len()).filter(|&t| dist3(middle(t), p) < radius).collect();
            assert!(!all.is_empty());
            assert_eq!(found, all);
        }
    }

    /// Invariant: a shape of more than fifty thousand triangles is written
    /// as a binary STL, and MurmelCraft's reader gives the same surface
    /// back (to the seven digits a binary STL keeps). Breaks if the count,
    /// the byte order or the fifty bytes per triangle are wrong. The small
    /// shapes are written as text; nothing else writes the binary form.
    #[test]
    fn a_large_shape_is_written_as_a_binary_stl_and_read_back() {
        let tris = shapes3::pipe(240, 120);
        assert!(tris.len() > 50_000);
        let dir = std::env::temp_dir().join(format!("blockproto-binary-stl-{}", std::process::id()));
        let path = dir.join("pipe.stl");
        shapes3::write_stl_sized(&path, "pipe", &tris).unwrap();
        assert_eq!(std::fs::metadata(&path).unwrap().len(), 84 + 50 * tris.len() as u64);
        let (made, read) = (Surf::new(&tris, 30.0).unwrap(), Surf::from_stl(&path, 30.0).unwrap());
        assert_eq!(
            (read.tris.len(), read.pts.len(), read.lines.len()),
            (made.tris.len(), made.pts.len(), 2)
        );
        assert!((read.diag - made.diag).abs() < 1e-6 * made.diag);
        for t in [0, 777, tris.len() - 1] {
            for (a, b) in read.corners(t).iter().zip(made.corners(t)) {
                assert!(dist3(*a, b) < 1e-6 * made.diag);
            }
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_square_duct_has_its_long_lines_and_rims() {
        let s = Surf::new(&shapes3::duct(12), 30.0).unwrap();
        // Four long creases along the bend, and two open rims of four
        // straight sides each.
        assert_eq!(s.lines.len(), 12, "{:?}", s.lines.iter().map(|l| l.pts.len()).collect::<Vec<_>>());
        assert_eq!(s.line_corners.len(), 8);
        assert!(s.lines.iter().all(|l| !l.closed));
        let long = s.lines.iter().filter(|l| l.length() > 2.0).count();
        assert_eq!(long, 4);
    }

    #[test]
    fn the_round_pipe_has_two_rims_only() {
        let s = Surf::new(&shapes3::pipe(24, 12), 30.0).unwrap();
        assert_eq!(s.lines.len(), 2);
        assert!(s.lines.iter().all(|l| l.closed));
        assert!(s.line_corners.is_empty());
    }

    #[test]
    fn closest_point_and_ray_agree_with_the_shape() {
        let s = Surf::new(&shapes3::pipe(48, 24), 30.0).unwrap();
        // The straight inlet leg runs along x at y = -R, z = 0, radius r.
        let (r, big) = (shapes3::PIPE_R, shapes3::BEND_R);
        let p = [-0.5, -big, 0.0];
        let (q, _, d) = s.closest(add3(p, [0.0, 0.0, 0.1]));
        assert!((d - (r - 0.1)).abs() < 0.01 * r, "{d}");
        assert!((dist3(q, p) - r).abs() < 0.01 * r);
        let hit = s.ray(p, [0.0, 0.0, 1.0]).unwrap();
        assert!((hit.0 - r).abs() < 0.01 * r, "{}", hit.0);
        // Brute force agrees with the tree.
        let probe = [0.3, -0.2, 0.15];
        let brute = (0..s.tris.len())
            .map(|t| {
                let [a, b, c] = s.corners(t);
                dist3(closest_on_triangle(probe, a, b, c), probe)
            })
            .fold(f64::INFINITY, f64::min);
        assert!((s.closest(probe).2 - brute).abs() < 1e-12);
    }

    #[test]
    fn a_cut_gives_the_section_and_its_four_corners() {
        let s = Surf::new(&shapes3::duct(12), 30.0).unwrap();
        let (sec, c) = s
            .section([-0.5, -shapes3::BEND_R, 0.0], [1.0, 0.0, 0.0], [-0.5, -shapes3::BEND_R, 0.0])
            .unwrap();
        assert!(sec.closed);
        assert!(dist3(c, [-0.5, -shapes3::BEND_R, 0.0]) < 1e-9, "{c:?}");
        let q = s.section_corners(&sec, [1.0, 0.0, 0.0], 30.0).unwrap();
        let h = shapes3::DUCT_H;
        for p in q {
            assert!(
                (p[0] + 0.5).abs() < 1e-9 && ((p[1] + shapes3::BEND_R).abs() - h).abs() < 1e-9 && (p[2].abs() - h).abs() < 1e-9,
                "{p:?}"
            );
        }
        // Counter-clockwise about +x.
        let turn = dot3(cross3(sub3(q[1], q[0]), sub3(q[2], q[1])), [1.0, 0.0, 0.0]);
        assert!(turn > 0.0);
        // A round pipe has no corners: four points a quarter apart.
        let s = Surf::new(&shapes3::pipe(48, 24), 30.0).unwrap();
        let (sec, c) = s
            .section([-0.5, -shapes3::BEND_R, 0.0], [1.0, 0.0, 0.0], [-0.5, -shapes3::BEND_R, 0.0])
            .unwrap();
        let q = s.section_corners(&sec, [1.0, 0.0, 0.0], 30.0).unwrap();
        for k in 0..4 {
            let (a, b) = (unit3(sub3(q[k], c)), unit3(sub3(q[(k + 1) % 4], c)));
            assert!(dot3(a, b).abs() < 0.15, "{k}: {}", dot3(a, b));
        }
    }

    #[test]
    fn a_section_marches_round_the_bend() {
        let s = Surf::new(&shapes3::pipe(48, 32), 30.0).unwrap();
        let big = shapes3::BEND_R;
        let start = [-0.5, -big, 0.0];
        // Half a unit of straight leg, then a quarter turn of radius R.
        let quarter = 0.5 * std::f64::consts::PI * big;
        let (c, n) = s.march(start, [1.0, 0.0, 0.0], 0.5 + 0.5 * quarter);
        let a = std::f64::consts::FRAC_PI_4;
        let want = [big * a.sin(), -big * a.cos(), 0.0];
        assert!(dist3(c, want) < 0.03, "{c:?} against {want:?}");
        assert!(dot3(n, [a.cos(), a.sin(), 0.0]) > 0.995, "{n:?}");
        // To the end of the bend and on into the outlet leg.
        let (c, n) = s.march(start, [1.0, 0.0, 0.0], 0.5 + quarter + 0.4);
        assert!(dist3(c, [big, 0.4, 0.0]) < 0.05, "{c:?}");
        assert!(dot3(n, [0.0, 1.0, 0.0]) > 0.995, "{n:?}");
    }

    /// Invariant: a section marched along the main duct of the tee stops at
    /// the junction, however far it is sent: beyond it the section is not
    /// that of the same duct. Breaks if the march goes on into the junction
    /// (a swept face then ends skewed inside it). The window test of the
    /// tee shows the same by hand, but it needs a GPU.
    #[test]
    fn a_march_stops_where_the_duct_branches() {
        let s = Surf::new(&shapes3::tee(), 30.0).unwrap();
        let (h, l) = (shapes3::TEE_H, shapes3::TEE_HALF);
        let (c, n) = s.march([-l + 0.03, 0.0, 0.0], [1.0, 0.0, 0.0], 2.0);
        assert!(c[0] <= -h + 1e-9 && c[0] > -h - 0.1, "{c:?}");
        assert!(c[1].abs() < 1e-6 && c[2].abs() < 1e-6, "{c:?}");
        assert!(dot3(n, [1.0, 0.0, 0.0]) > 0.999, "{n:?}");
    }

    #[test]
    fn a_wall_path_runs_on_the_wall() {
        let s = Surf::new(&shapes3::pipe(48, 24), 30.0).unwrap();
        let (r, big) = (shapes3::PIPE_R, shapes3::BEND_R);
        // A quarter of the way round the inlet leg.
        let (a, b) = ([-0.5, -big + r, 0.0], [-0.5, -big, r]);
        let path = s.wall_path(a, b);
        let l = polyline_len3(&path);
        let arc = 0.5 * std::f64::consts::PI * r;
        assert!((l - arc).abs() < 0.02 * arc, "{l} against {arc}");
        assert!(path.iter().all(|&p| s.closest(p).2 < 1e-9));
    }
}
