//! The 2D domain: curves in a plane, where they come from (a curve or
//! airfoil file, the cut of an STL with a plane, the outline of a flat
//! STL) and the queries the editor needs: the closest point and the path
//! between two points of a curve.

use std::collections::HashMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

pub type P2 = [f64; 2];

pub fn sub(a: P2, b: P2) -> P2 {
    [a[0] - b[0], a[1] - b[1]]
}
pub fn add(a: P2, b: P2) -> P2 {
    [a[0] + b[0], a[1] + b[1]]
}
pub fn mul(a: P2, s: f64) -> P2 {
    [a[0] * s, a[1] * s]
}
pub fn dot(a: P2, b: P2) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}
pub fn cross(a: P2, b: P2) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}
pub fn len(a: P2) -> f64 {
    dot(a, a).sqrt()
}
pub fn dist(a: P2, b: P2) -> f64 {
    len(sub(a, b))
}
pub fn lerp(a: P2, b: P2, t: f64) -> P2 {
    add(a, mul(sub(b, a), t))
}

/// The length of a polyline.
pub fn polyline_len(p: &[P2]) -> f64 {
    p.windows(2).map(|w| dist(w[0], w[1])).sum()
}

/// `n + 1` points at equal arc length along a polyline.
pub fn resample(p: &[P2], n: usize) -> Vec<P2> {
    let total = polyline_len(p);
    let mut out = Vec::with_capacity(n + 1);
    let (mut seg, mut walked) = (0, 0.0);
    for k in 0..=n {
        let target = total * k as f64 / n.max(1) as f64;
        while seg + 2 < p.len() && walked + dist(p[seg], p[seg + 1]) < target {
            walked += dist(p[seg], p[seg + 1]);
            seg += 1;
        }
        let l = dist(p[seg], p[seg + 1]);
        let t = if l > 0.0 { ((target - walked) / l).clamp(0.0, 1.0) } else { 0.0 };
        out.push(lerp(p[seg], p[seg + 1], t));
    }
    out
}

/// The point of a polyline at the fraction `t` of its length.
pub fn point_at_fraction(p: &[P2], t: f64) -> P2 {
    let target = polyline_len(p) * t.clamp(0.0, 1.0);
    let mut walked = 0.0;
    for w in p.windows(2) {
        let l = dist(w[0], w[1]);
        if walked + l >= target && l > 0.0 {
            return lerp(w[0], w[1], (target - walked) / l);
        }
        walked += l;
    }
    p[p.len() - 1]
}

/// The closest point of a polyline: the fraction of its length, the point
/// and the distance.
pub fn closest_on_polyline(p: &[P2], q: P2) -> (f64, P2, f64) {
    let total = polyline_len(p).max(1e-300);
    let mut best = (0.0, p[0], f64::INFINITY);
    let mut walked = 0.0;
    for w in p.windows(2) {
        let d = sub(w[1], w[0]);
        let l2 = dot(d, d);
        let t = if l2 > 0.0 {
            (dot(sub(q, w[0]), d) / l2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let c = lerp(w[0], w[1], t);
        let e = dist(c, q);
        let l = l2.sqrt();
        if e < best.2 {
            best = ((walked + t * l) / total, c, e);
        }
        walked += l;
    }
    best
}

/// Where the plane of the 2D editor lies in space, and how thick the one
/// layer of blocks is that KoflCraft's file needs for a 2D grid.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Frame3 {
    pub origin: [f64; 3],
    pub e1: [f64; 3],
    pub e2: [f64; 3],
    pub n: [f64; 3],
    pub span: f64,
}

impl Frame3 {
    /// The x-y plane.
    pub fn xy(span: f64) -> Self {
        Self::axis(2, 0.0, span)
    }

    /// The plane normal to coordinate axis `a` at `offset`.
    pub fn axis(a: usize, offset: f64, span: f64) -> Self {
        let unit = |k: usize| {
            let mut e = [0.0; 3];
            e[k % 3] = 1.0;
            e
        };
        let mut origin = [0.0; 3];
        origin[a] = offset;
        Self {
            origin,
            e1: unit(a + 1),
            e2: unit(a + 2),
            n: unit(a),
            span,
        }
    }

    pub fn to3(&self, p: P2, top: bool) -> [f64; 3] {
        let h = if top { self.span } else { 0.0 };
        std::array::from_fn(|k| self.origin[k] + p[0] * self.e1[k] + p[1] * self.e2[k] + h * self.n[k])
    }

    /// The point in the plane and its height above it.
    pub fn to2(&self, x: [f64; 3]) -> (P2, f64) {
        let d: [f64; 3] = std::array::from_fn(|k| x[k] - self.origin[k]);
        let dot3 = |e: &[f64; 3]| d[0] * e[0] + d[1] * e[1] + d[2] * e[2];
        ([dot3(&self.e1), dot3(&self.e2)], dot3(&self.n))
    }
}

/// A curve of the domain: a polyline, open or closed, with its sharp
/// points marked as corners. Positions along it are arc lengths.
#[derive(Clone, Debug)]
pub struct Curve2 {
    pub name: String,
    /// A closed curve does not repeat its first point.
    pub pts: Vec<P2>,
    pub closed: bool,
    /// Indices of the sharp points; the two ends of an open curve too.
    pub corners: Vec<usize>,
    /// Arc length at every point, and the whole length at the end.
    cum: Vec<f64>,
}

impl Curve2 {
    /// None when fewer than two distinct points remain.
    pub fn new(name: impl Into<String>, mut pts: Vec<P2>, force_closed: bool, corner_deg: f64) -> Option<Self> {
        pts.dedup_by(|a, b| dist(*a, *b) < 1e-12);
        let scale = diagonal(&pts).max(1e-300);
        let mut closed = force_closed;
        if pts.len() >= 3 && dist(pts[0], pts[pts.len() - 1]) < 1e-9 * scale {
            pts.pop();
            closed = true;
        }
        if pts.len() < 2 || (closed && pts.len() < 3) {
            return None;
        }
        let mut c = Self {
            name: name.into(),
            pts,
            closed,
            corners: Vec::new(),
            cum: Vec::new(),
        };
        let n = c.pts.len();
        let mut cum = vec![0.0];
        for i in 0..c.n_seg() {
            let l = dist(c.pts[i], c.pts[(i + 1) % n]);
            cum.push(cum[i] + l);
        }
        c.cum = cum;
        c.find_corners(corner_deg);
        Some(c)
    }

    /// Mark the points where the curve turns by more than `corner_deg`.
    pub fn find_corners(&mut self, corner_deg: f64) {
        let n = self.pts.len();
        let limit = corner_deg.to_radians();
        let mut corners = Vec::new();
        for i in 0..n {
            let ends = !self.closed && (i == 0 || i == n - 1);
            if ends {
                corners.push(i);
                continue;
            }
            let (a, b, c) = (self.pts[(i + n - 1) % n], self.pts[i], self.pts[(i + 1) % n]);
            let (u, v) = (sub(b, a), sub(c, b));
            if cross(u, v).atan2(dot(u, v)).abs() > limit {
                corners.push(i);
            }
        }
        self.corners = corners;
    }

    pub fn n_seg(&self) -> usize {
        if self.closed { self.pts.len() } else { self.pts.len() - 1 }
    }

    pub fn length(&self) -> f64 {
        self.cum[self.cum.len() - 1]
    }

    /// The arc length at point `i`.
    pub fn s_of(&self, i: usize) -> f64 {
        self.cum[i]
    }

    /// The point at arc length `s` (wrapped on a closed curve).
    pub fn at(&self, s: f64) -> P2 {
        let total = self.length();
        let s = if self.closed { s.rem_euclid(total) } else { s.clamp(0.0, total) };
        let n = self.pts.len();
        let i = self.cum.partition_point(|&c| c <= s).clamp(1, self.n_seg()) - 1;
        let l = self.cum[i + 1] - self.cum[i];
        let t = if l > 0.0 { ((s - self.cum[i]) / l).clamp(0.0, 1.0) } else { 0.0 };
        lerp(self.pts[i], self.pts[(i + 1) % n], t)
    }

    /// The closest point: its arc length, the point and the distance.
    pub fn closest(&self, p: P2) -> (f64, P2, f64) {
        let n = self.pts.len();
        let mut best = (0.0, self.pts[0], f64::INFINITY);
        for i in 0..self.n_seg() {
            let (a, b) = (self.pts[i], self.pts[(i + 1) % n]);
            let d = sub(b, a);
            let l2 = dot(d, d);
            let t = if l2 > 0.0 { (dot(sub(p, a), d) / l2).clamp(0.0, 1.0) } else { 0.0 };
            let c = lerp(a, b, t);
            let e = dist(c, p);
            if e < best.2 {
                best = (self.cum[i] + t * l2.sqrt(), c, e);
            }
        }
        best
    }

    /// The nearest point of the polyline itself: index and distance.
    /// The closest point of segment `i` to `p`: arc length, point, distance.
    fn closest_on_segment(&self, i: usize, p: P2) -> (f64, P2, f64) {
        let (a, b) = (self.pts[i], self.pts[(i + 1) % self.pts.len()]);
        let d = sub(b, a);
        let l2 = dot(d, d);
        let t = if l2 > 0.0 { (dot(sub(p, a), d) / l2).clamp(0.0, 1.0) } else { 0.0 };
        let c = lerp(a, b, t);
        (self.cum[i] + t * l2.sqrt(), c, dist(c, p))
    }
    /// The closest point to `p` that a walk downhill from arc length `s0`
    /// reaches. A point that sits on one wall of a duct stays on that wall,
    /// also where both walls are one closed outline.
    pub fn closest_near(&self, s0: f64, p: P2) -> (f64, P2, f64) {
        let n = self.n_seg();
        let total = self.length();
        let s0 = if self.closed { s0.rem_euclid(total) } else { s0.clamp(0.0, total) };
        let mut i = self.cum.partition_point(|&c| c <= s0).clamp(1, n) - 1;
        let mut best = self.closest_on_segment(i, p);
        for _ in 0..n {
            let next = if i + 1 < n { Some(i + 1) } else { self.closed.then_some(0) };
            let prev = if i > 0 { Some(i - 1) } else { self.closed.then_some(n - 1) };
            let step = [next, prev]
                .into_iter()
                .flatten()
                .map(|j| (j, self.closest_on_segment(j, p)))
                .filter(|t| t.1.2 < best.2 - 1e-12)
                .min_by(|a, b| a.1.2.total_cmp(&b.1.2));
            match step {
                Some((j, c)) => {
                    i = j;
                    best = c;
                }
                None => break,
            }
        }
        best
    }
    pub fn nearest_point(&self, p: P2) -> (usize, f64) {
        let mut best = (0, f64::INFINITY);
        for (i, q) in self.pts.iter().enumerate() {
            let e = dist(*q, p);
            if e < best.1 {
                best = (i, e);
            }
        }
        best
    }

    /// The way from `s0` to `s1`, with rising arc length when `forward`.
    /// None when an open curve cannot be walked that way, or the two
    /// positions are the same.
    pub fn path_len(&self, s0: f64, s1: f64, forward: bool) -> Option<f64> {
        let (a, b) = if forward { (s0, s1) } else { (s1, s0) };
        let d = if self.closed { (b - a).rem_euclid(self.length()) } else { b - a };
        (d > 1e-12 * self.length()).then_some(d)
    }

    /// The points of that way, both ends included.
    pub fn path(&self, s0: f64, s1: f64, forward: bool) -> Option<Vec<P2>> {
        if !forward {
            let mut p = self.path(s1, s0, true)?;
            p.reverse();
            return Some(p);
        }
        let d = self.path_len(s0, s1, true)?;
        let total = self.length();
        let eps = 1e-12 * total;
        let n = self.pts.len();
        let start = if self.closed { s0.rem_euclid(total) } else { s0 };
        let mut out = vec![self.at(s0)];
        let mut i = self.cum[..n].partition_point(|&c| c <= start + eps);
        while i < 2 * n {
            let (idx, c) = if i < n {
                (i, self.cum[i])
            } else if self.closed {
                (i - n, self.cum[i - n] + total)
            } else {
                break;
            };
            if c >= start + d - eps {
                break;
            }
            out.push(self.pts[idx]);
            i += 1;
        }
        out.push(self.at(s1));
        Some(out)
    }

    /// How many corners lie strictly inside that way.
    pub fn corners_inside(&self, s0: f64, s1: f64, forward: bool) -> usize {
        let Some(d) = self.path_len(s0, s1, forward) else {
            return 0;
        };
        let total = self.length();
        let eps = 1e-9 * total;
        let start = if forward { s0 } else { s1 };
        self.corners
            .iter()
            .filter(|&&c| {
                let off = if self.closed {
                    (self.cum[c] - start).rem_euclid(total)
                } else {
                    self.cum[c] - start
                };
                off > eps && off < d - eps
            })
            .count()
    }
}

pub fn diagonal(pts: &[P2]) -> f64 {
    let Some((lo, hi)) = bounds(pts) else {
        return 0.0;
    };
    dist(lo, hi)
}

pub fn bounds(pts: &[P2]) -> Option<(P2, P2)> {
    let first = *pts.first()?;
    let (mut lo, mut hi) = (first, first);
    for p in pts {
        lo = [lo[0].min(p[0]), lo[1].min(p[1])];
        hi = [hi[0].max(p[0]), hi[1].max(p[1])];
    }
    Some((lo, hi))
}

fn numbers(line: &str) -> Option<P2> {
    let mut it = line
        .split(|c: char| c.is_whitespace() || c == ',' || c == ';')
        .filter(|t| !t.is_empty());
    let a = it.next()?.parse().ok()?;
    let b = it.next()?.parse().ok()?;
    Some([a, b])
}

/// Curves from a text file of x y pairs: one curve per block of lines,
/// blocks parted by blank lines. Airfoil files in Selig order (one block,
/// trailing edge, upper side, nose, lower side) and in Lednicer order (a
/// line of two counts, then the upper and the lower side from the nose)
/// both give one closed curve.
pub fn parse_curve_text(text: &str, default_name: &str, corner_deg: f64) -> Result<Vec<Curve2>, String> {
    let mut name = None;
    let mut blocks: Vec<Vec<P2>> = vec![Vec::new()];
    for line in text.lines() {
        let line = line.trim();
        match numbers(line) {
            Some(p) => blocks.last_mut().expect("never empty").push(p),
            None => {
                if !line.is_empty() && name.is_none() && blocks.iter().all(Vec::is_empty) {
                    name = Some(line.to_string());
                }
                if !blocks.last().expect("never empty").is_empty() {
                    blocks.push(Vec::new());
                }
            }
        }
    }
    blocks.retain(|b| !b.is_empty());
    let name = name.unwrap_or_else(|| default_name.to_string());
    let lednicer =
        blocks.len() == 3 && blocks[0].len() == 1 && blocks[0][0][0] >= 2.0 && blocks[0][0][1] >= 2.0 && blocks[0][0][0].fract() == 0.0;
    if lednicer {
        let mut pts: Vec<P2> = blocks[1].iter().rev().copied().collect();
        pts.extend(blocks[2].iter().skip(1));
        return Curve2::new(name, pts, true, corner_deg)
            .map(|c| vec![c])
            .ok_or_else(|| "the airfoil file holds too few points".to_string());
    }
    let many = blocks.len() > 1;
    let curves: Vec<Curve2> = blocks
        .into_iter()
        .enumerate()
        .filter_map(|(k, pts)| {
            // An airfoil with a blunt trailing edge ends a little away from
            // its start: close the small gap.
            let gap = dist(pts[0], pts[pts.len() - 1]);
            let close = pts.len() >= 8 && gap < 0.05 * diagonal(&pts);
            let label = if many { format!("{name} {}", k + 1) } else { name.clone() };
            Curve2::new(label, pts, close, corner_deg)
        })
        .collect();
    if curves.is_empty() {
        return Err("no curve found: the file needs lines of two numbers, x and y".into());
    }
    Ok(curves)
}

/// Segments chained into polylines; a closed one repeats its first point.
fn chain(segments: &[(P2, P2)], tol: f64) -> Vec<Vec<P2>> {
    let key = |p: P2| ((p[0] / tol).round() as i64, (p[1] / tol).round() as i64);
    let mut at: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for (i, s) in segments.iter().enumerate() {
        at.entry(key(s.0)).or_default().push(i);
        at.entry(key(s.1)).or_default().push(i);
    }
    let mut used = vec![false; segments.len()];
    let mut out = Vec::new();
    for start in 0..segments.len() {
        if used[start] {
            continue;
        }
        used[start] = true;
        let mut line = vec![segments[start].0, segments[start].1];
        // Grow at the end, then turn the line round and grow again.
        for _ in 0..2 {
            loop {
                let tip = line[line.len() - 1];
                if line.len() > 2 && key(tip) == key(line[0]) {
                    break;
                }
                let next = at.get(&key(tip)).and_then(|v| v.iter().find(|&&j| !used[j]).copied());
                let Some(j) = next else { break };
                used[j] = true;
                let s = segments[j];
                line.push(if key(s.0) == key(tip) { s.1 } else { s.0 });
            }
            if key(line[0]) == key(line[line.len() - 1]) {
                break;
            }
            line.reverse();
        }
        out.push(line);
    }
    out
}

/// Drop the points a straight run does not need.
fn without_straight_points(line: &[P2]) -> Vec<P2> {
    let closed = line.len() > 3 && dist(line[0], line[line.len() - 1]) < 1e-12 * diagonal(line).max(1e-300);
    let n = line.len();
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        if i == 0 || i == n - 1 {
            // The seam of a closed line may be a straight point too; it is
            // kept, one point more does no harm.
            out.push(line[i]);
            continue;
        }
        let (u, v) = (sub(line[i], line[i - 1]), sub(line[i + 1], line[i]));
        if cross(u, v).abs() > 1e-9 * len(u) * len(v) || dot(u, v) < 0.0 {
            out.push(line[i]);
        }
    }
    let _ = closed;
    out
}

/// The curves of an STL in a plane, and that plane: the outline when the
/// STL is flat, else its cut with the plane `axis = offset` (the middle
/// of the part along z when none is given).
pub fn curves_from_stl(path: &Path, cut: Option<(usize, f64)>, corner_deg: f64) -> Result<(Vec<Curve2>, Frame3, String), String> {
    let mesh = murmel_mesh::stl::read_stl_with(path, false).map_err(|e| e.to_string())?;
    let pts = &mesh.points;
    if pts.is_empty() || mesh.boundary.is_empty() {
        return Err("the STL holds no triangles".into());
    }
    let mut lo = pts[0];
    let mut hi = pts[0];
    for p in pts {
        for k in 0..3 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    let ext: [f64; 3] = std::array::from_fn(|k| hi[k] - lo[k]);
    let diag = (ext[0] * ext[0] + ext[1] * ext[1] + ext[2] * ext[2]).sqrt().max(1e-300);
    let flat = (0..3).find(|&k| ext[k] < 1e-6 * diag);
    let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let (axis, offset, segments, how) = match (cut, flat) {
        (None, Some(a)) => {
            // Outline: the edges that only one triangle has.
            let tol = 1e-7 * diag;
            let q = |i: u32| {
                let p = pts[i as usize];
                [
                    (p[0] / tol).round() as i64,
                    (p[1] / tol).round() as i64,
                    (p[2] / tol).round() as i64,
                ]
            };
            type Snapped = [i64; 3];
            let mut count: HashMap<(Snapped, Snapped), (u32, u32, usize)> = HashMap::new();
            for t in mesh.boundary.iter() {
                for k in 0..t.len() {
                    let (i, j) = (t[k], t[(k + 1) % t.len()]);
                    let (a, b) = (q(i), q(j));
                    let e = count.entry(if a <= b { (a, b) } else { (b, a) }).or_insert((i, j, 0));
                    e.2 += 1;
                }
            }
            let seg = count
                .values()
                .filter(|e| e.2 == 1)
                .map(|e| (pts[e.0 as usize], pts[e.1 as usize]))
                .collect::<Vec<_>>();
            (a, lo[a], seg, format!("outline of the flat STL {stem}"))
        }
        (cut, _) => {
            let (a, wanted) = cut.unwrap_or((2, 0.5 * (lo[2] + hi[2])));
            // A plane through triangle corners cuts badly: step a hair off.
            let off = wanted + 1e-9 * diag;
            let mut seg = Vec::new();
            for t in mesh.boundary.iter() {
                let mut hit = Vec::new();
                for k in 0..t.len() {
                    let (p, q) = (pts[t[k] as usize], pts[t[(k + 1) % t.len()] as usize]);
                    let (dp, dq) = (p[a] - off, q[a] - off);
                    if (dp >= 0.0) != (dq >= 0.0) {
                        let s = dp / (dp - dq);
                        hit.push(std::array::from_fn(|c| p[c] + s * (q[c] - p[c])));
                    }
                }
                if hit.len() == 2 {
                    seg.push((hit[0], hit[1]));
                }
            }
            let name = ["x", "y", "z"][a];
            (a, wanted, seg, format!("cut of {stem} at {name} = {wanted:.6}"))
        }
    };
    let span = 0.05 * diag;
    let frame = Frame3::axis(axis, offset, span);
    let flat2: Vec<(P2, P2)> = segments.iter().map(|s| (frame.to2(s.0).0, frame.to2(s.1).0)).collect();
    if flat2.is_empty() {
        return Err(format!("the {how} is empty: the plane does not meet the part"));
    }
    let curves: Vec<Curve2> = chain(&flat2, 1e-7 * diag)
        .iter()
        .enumerate()
        .filter_map(|(k, l)| Curve2::new(format!("{stem} {}", k + 1), without_straight_points(l), false, corner_deg))
        .collect();
    if curves.is_empty() {
        return Err(format!("the {how} gave no curve"));
    }
    Ok((curves, frame, how))
}

/// The curves of a file by its ending: `.stl`, else a curve file.
pub fn load(path: &Path, cut: Option<(usize, f64)>, corner_deg: f64) -> Result<(Vec<Curve2>, Frame3, String), String> {
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    if ext == "stl" {
        return curves_from_stl(path, cut, corner_deg);
    }
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let curves = parse_curve_text(&text, &stem, corner_deg)?;
    let all: Vec<P2> = curves.iter().flat_map(|c| c.pts.iter().copied()).collect();
    Ok((curves, Frame3::xy(0.1 * diagonal(&all)), format!("curve file {stem}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square() -> Curve2 {
        Curve2::new(
            "square",
            vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0], [0.0, 0.0]],
            false,
            30.0,
        )
        .unwrap()
    }

    #[test]
    fn a_closed_curve_is_walked_both_ways() {
        let c = square();
        assert!(c.closed);
        assert_eq!(c.corners, [0, 1, 2, 3]);
        assert!((c.length() - 4.0).abs() < 1e-12);
        // From the middle of the bottom side to the middle of the right side.
        let fw = c.path(0.5, 1.5, true).unwrap();
        assert_eq!(fw, [[0.5, 0.0], [1.0, 0.0], [1.0, 0.5]]);
        let bw = c.path(0.5, 1.5, false).unwrap();
        assert_eq!(bw.len(), 5);
        assert_eq!(c.corners_inside(0.5, 1.5, true), 1);
        assert_eq!(c.corners_inside(0.5, 1.5, false), 3);
        assert!((c.path_len(0.5, 1.5, false).unwrap() - 3.0).abs() < 1e-12);
        let (s, p, d) = c.closest([0.25, -0.5]);
        assert!((s - 0.25).abs() < 1e-12 && p == [0.25, 0.0] && (d - 0.5).abs() < 1e-12);
    }

    #[test]
    fn an_open_curve_has_one_way() {
        let c = Curve2::new("line", vec![[0.0, 0.0], [1.0, 0.0], [2.0, 0.0]], false, 30.0).unwrap();
        assert!(!c.closed);
        assert_eq!(c.corners, [0, 2]);
        assert!(c.path(0.5, 1.5, true).is_some());
        assert!(c.path(1.5, 0.5, true).is_none());
        assert_eq!(c.path(1.5, 0.5, false).unwrap(), [[1.5, 0.0], [1.0, 0.0], [0.5, 0.0]]);
    }

    #[test]
    fn airfoil_files_in_both_orders_close() {
        let selig = "NACA\n1 0\n0.5 0.06\n0.2 0.05\n0.05 0.03\n0 0\n0.05 -0.03\n0.2 -0.05\n0.5 -0.06\n1 0\n";
        let c = &parse_curve_text(selig, "x", 30.0).unwrap()[0];
        assert!(c.closed && c.name == "NACA" && c.pts.len() == 8);
        let lednicer = "Foil\n5. 5.\n\n0 0\n0.05 0.03\n0.2 0.05\n0.5 0.06\n1 0\n\n0 0\n0.05 -0.03\n0.2 -0.05\n0.5 -0.06\n1 0\n";
        let d = &parse_curve_text(lednicer, "x", 30.0).unwrap()[0];
        assert!(d.closed && d.pts.len() == 8);
        assert_eq!(d.pts[0], [1.0, 0.0]);
    }

    #[test]
    fn segments_chain_into_a_loop() {
        let s = [([0.0, 0.0], [1.0, 0.0]), ([1.0, 1.0], [1.0, 0.0]), ([1.0, 1.0], [0.0, 0.0])];
        let lines = chain(&s, 1e-9);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].len(), 4);
    }
}
