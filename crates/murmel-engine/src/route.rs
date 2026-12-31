//! Flight paths of your own (`route.*`, the maintainer's card of
//! 2026-12-31, docs/streamline-ride.md): points you set and the smooth
//! curve through them, which the ride ([`crate::ride`]) flies along as it
//! does along a streamline.
//!
//! The curve is a Catmull-Rom spline with the centripetal parameter:
//! E. Catmull and R. Rom, "A class of local interpolating splines",
//! Computer Aided Geometric Design, 1974; P. J. Barry and R. N. Goldman,
//! "A recursive evaluation algorithm for a class of Catmull-Rom splines",
//! SIGGRAPH 1988; C. Yuksel, S. Schaefer and J. Keyser, "Parameterization
//! and applications of Catmull-Rom curves", Computer-Aided Design 43(7),
//! 2011 (the centripetal one makes no loops or cusps between two points).
//! It goes through every point, and moving one changes the curve only
//! between its two neighbours on either side.
//!
//! Unlike a streamline such a path may go through a wall. That is allowed
//! (the maintainer's card of 2026-12-30): the places are marked
//! ([`Marks`]), nothing is changed.

use std::sync::Arc;

use glam::DVec3;
use murmel_mesh::{Mesh, PatchRole};
use serde::{Deserialize, Serialize};

use crate::ride::Walls;
pub use crate::route_shape::Shape;
use crate::session::Session;

/// Most paths, and most points of one.
pub const MAX_ROUTES: usize = 16;
pub const MAX_POINTS: usize = 10_000;
/// How far off a wall a click on it puts a point, as a share of the size
/// of the mesh: its default and its most.
pub const HEIGHT: f64 = 0.03;
pub const MAX_HEIGHT: f64 = 1.0;
/// Pieces the curve between two points is drawn and flown with; fewer
/// when a path has many points.
const PIECES: usize = 48;
const MOST_PIECES: usize = 40_000;
/// Even steps the walls are looked for at.
const STEPS: usize = 2000;

/// A path of your own (`route.set`), kept in the session file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Route {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub points: Vec<[f64; 3]>,
    /// The last point is joined to the first.
    #[serde(default, skip_serializing_if = "is_false")]
    pub closed: bool,
    /// Whether the window draws it.
    #[serde(default = "yes")]
    pub shown: bool,
    /// How far off a wall a click on it puts a point, as a share of the
    /// size of the mesh.
    #[serde(default = "height")]
    pub height: f64,
    /// The points follow this shape as a whole (since 1.53).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shape: Option<Shape>,
    /// Where the ride along it looks (since 1.53).
    #[serde(default, skip_serializing_if = "Look::is_ahead")]
    pub look: Look,
    /// The way you looked at each point, of unit length: of a recorded
    /// flight alone, else none (since 1.54).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub aims: Vec<[f64; 3]>,
}

/// Where a ride along a path looks all the way.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Look {
    /// Along the path.
    #[default]
    Ahead,
    /// At the centre of its shape; at the middle of its points when they
    /// are set by hand.
    Center,
    At([f64; 3]),
    /// The way you looked when you flew it ([`crate::route_record`]).
    Flown,
}

impl Look {
    fn is_ahead(&self) -> bool {
        *self == Look::Ahead
    }
}

fn yes() -> bool {
    true
}

fn height() -> f64 {
    HEIGHT
}

fn is_false(b: &bool) -> bool {
    !*b
}

impl Default for Route {
    fn default() -> Self {
        Route {
            name: None,
            points: Vec::new(),
            closed: false,
            shown: true,
            height: HEIGHT,
            shape: None,
            look: Look::Ahead,
            aims: Vec::new(),
        }
    }
}

/// The values of [`Route`] that can be your default
/// ([`crate::defaults::Kind::Route`]).
pub const KEYS: [&str; 1] = ["height"];

impl Route {
    /// A path of this shape.
    pub fn of(shape: Shape) -> Route {
        let mut r = Route {
            shape: Some(shape),
            ..Route::default()
        };
        r.settle();
        r
    }

    /// Set the points a shape gives; ways to look that do not belong to
    /// the points are dropped.
    pub fn settle(&mut self) {
        if let Some(s) = self.shape.filter(|s| s.problem().is_none()) {
            self.points = s.points();
            self.closed = s.closed();
        }
        if self.shape.is_some() || self.aims.len() != self.points.len() {
            self.aims.clear();
        }
        if self.look == Look::Flown && self.aims.is_empty() {
            self.look = Look::Ahead;
        }
    }

    /// Look ahead again, as a path that was not recorded does.
    pub fn forget_aims(&mut self) {
        self.aims.clear();
        self.settle();
    }

    /// Put a point at `n`; on a recorded flight it looks the way its
    /// neighbours do.
    pub fn insert(&mut self, n: usize, at: [f64; 3]) {
        if !self.aims.is_empty() {
            let way = |k: usize| self.aims.get(k).map(|a| DVec3::from(*a));
            let aim = match (n.checked_sub(1).and_then(way), way(n)) {
                (Some(a), Some(b)) => crate::route_file::turned(a, b, 0.5),
                (a, b) => a.or(b).unwrap_or(DVec3::X),
            };
            self.aims.insert(n, aim.into());
        }
        self.points.insert(n, at);
    }

    /// Take point `n` away.
    pub fn remove(&mut self, n: usize) {
        self.points.remove(n);
        if n < self.aims.len() {
            self.aims.remove(n);
        }
    }

    /// The way to look at `n` even steps of the curve, when it is flown
    /// as it was recorded.
    pub(crate) fn ways(&self, n: usize) -> Vec<DVec3> {
        if self.look != Look::Flown || self.aims.len() != self.points.len() {
            return Vec::new();
        }
        let (line, of) = self.curve();
        let mut each = Vec::with_capacity(line.len());
        let mut i = 0;
        while i < line.len() {
            let own = of[i] as usize;
            let run = of[i..].iter().take_while(|o| **o as usize == own).count();
            let last = i + run == line.len();
            // The last point of the line counts to the run before it.
            let steps = if last { run - 1 } else { run }.max(1);
            let next = of.get(i + run).map_or_else(
                || if self.loops() { 0 } else { self.aims.len() - 1 },
                |o| *o as usize,
            );
            let [a, b] = [own, next].map(|k| DVec3::from(self.aims[k]));
            each.extend((0..run).map(|j| crate::route_file::turned(a, b, j as f64 / steps as f64)));
            i += run;
        }
        let mut along = vec![0.0];
        for w in line.windows(2) {
            along.push(along[along.len() - 1] + length(w));
        }
        let whole = along[along.len() - 1];
        let mut j = 0;
        (0..n)
            .map(|i| {
                let s = whole * i as f64 / (n - 1).max(1) as f64;
                while j + 2 < along.len() && along[j + 1] < s {
                    j += 1;
                }
                let k = (j + 1).min(line.len() - 1);
                let d = along[k] - along[j];
                let t = if d > 0.0 { (s - along[j]) / d } else { 0.0 };
                crate::route_file::turned(each[j], each[k], t.clamp(0.0, 1.0))
            })
            .collect()
    }

    /// Keep the points and forget the shape; a look at its centre stays
    /// on that place.
    pub fn free(&mut self) {
        if let Some(s) = self.shape.take()
            && self.look == Look::Center
        {
            self.look = Look::At(s.center());
        }
    }

    /// The place looked at all the way, or `None` for the way ahead.
    pub fn target(&self) -> Option<[f64; 3]> {
        match self.look {
            Look::Ahead | Look::Flown => None,
            Look::At(p) => Some(p),
            Look::Center => match &self.shape {
                Some(s) => Some(s.center()),
                None if self.points.is_empty() => None,
                None => {
                    let sum: DVec3 = self.points.iter().map(|p| DVec3::from(*p)).sum();
                    Some((sum / self.points.len() as f64).into())
                }
            },
        }
    }

    /// Why the path is out of range, or `None`. One of fewer than two
    /// points is no error: it is being made.
    pub fn problem(&self) -> Option<String> {
        if self.points.len() > MAX_POINTS {
            return Some(format!("a path has at most {MAX_POINTS} points"));
        }
        if self.points.iter().flatten().any(|x| !x.is_finite()) {
            return Some("a path's points must be finite".into());
        }
        if !(0.0..=MAX_HEIGHT).contains(&self.height) {
            return Some(format!(
                "height {} is outside 0 to {MAX_HEIGHT}",
                self.height
            ));
        }
        if let Look::At(p) = self.look
            && p.iter().any(|x| !x.is_finite())
        {
            return Some("the place looked at must be finite".into());
        }
        let way = |a: &[f64; 3]| (DVec3::from(*a).length() - 1.0).abs() < 1e-3;
        if !self.aims.iter().all(way) {
            return Some("the ways to look must be of length 1".into());
        }
        if self.look == Look::Flown && self.aims.is_empty() {
            return Some("only a recorded flight can look as it was flown".into());
        }
        self.shape.as_ref().and_then(Shape::problem)
    }

    /// Whether it is closed and has the three points that takes.
    pub fn loops(&self) -> bool {
        self.closed && self.points.len() > 2
    }

    /// The curve as a fine line, and for each of its points the one of
    /// yours it follows (from 0).
    pub fn curve(&self) -> (Vec<[f64; 3]>, Vec<u32>) {
        let mut own: Vec<(DVec3, u32)> = Vec::with_capacity(self.points.len() + 1);
        for (i, p) in self.points.iter().enumerate() {
            let p = DVec3::from(*p);
            // A point set twice at one place has no direction between.
            if own.last().is_none_or(|(q, _)| q.distance(p) > 0.0) {
                own.push((p, i as u32));
            }
        }
        let closed = self.loops() && own.len() > 2;
        if closed && own[0].0 == own[own.len() - 1].0 {
            own.pop();
        }
        let n = own.len();
        if n < 2 {
            return own.iter().map(|(p, i)| (<[f64; 3]>::from(*p), *i)).unzip();
        }
        let spans = if closed { n } else { n - 1 };
        let pieces = PIECES.min(MOST_PIECES / spans).max(2);
        // Beyond the ends of an open path: the end's neighbour mirrored,
        // or as its shape goes on.
        let beyond = self.shape.as_ref().and_then(Shape::beyond);
        let at = |i: isize| -> DVec3 {
            if closed {
                own[i.rem_euclid(n as isize) as usize].0
            } else if let Some([before, after]) = beyond
                && !(0..n as isize).contains(&i)
            {
                if i < 0 { before } else { after }.into()
            } else if i < 0 {
                own[0].0 * 2.0 - own[1].0
            } else if i as usize >= n {
                own[n - 1].0 * 2.0 - own[n - 2].0
            } else {
                own[i as usize].0
            }
        };
        let mut line = Vec::with_capacity(spans * pieces + 1);
        let mut of = Vec::with_capacity(spans * pieces + 1);
        for (k, (_, mine)) in own.iter().enumerate().take(spans) {
            let i = k as isize;
            let p = [at(i - 1), at(i), at(i + 1), at(i + 2)];
            let straight = n == 2;
            for j in 0..pieces {
                let t = j as f64 / pieces as f64;
                line.push(if straight {
                    p[1].lerp(p[2], t).into()
                } else {
                    between(p, t).into()
                });
                of.push(*mine);
            }
        }
        line.push(at(spans as isize).into());
        of.push(own[spans - 1].1);
        (line, of)
    }
}

/// The centripetal Catmull-Rom curve from `p[1]` (`t` = 0) to `p[2]` (1),
/// by Barry and Goldman's recursion.
fn between(p: [DVec3; 4], t: f64) -> DVec3 {
    let knot = |a: DVec3, b: DVec3| a.distance(b).sqrt().max(f64::MIN_POSITIVE);
    let mut k = [0.0; 4];
    for i in 1..4 {
        k[i] = k[i - 1] + knot(p[i - 1], p[i]);
    }
    let x = k[1] + (k[2] - k[1]) * t;
    let mix =
        |a: DVec3, b: DVec3, i: usize, j: usize| (a * (k[j] - x) + b * (x - k[i])) / (k[j] - k[i]);
    let a = [
        mix(p[0], p[1], 0, 1),
        mix(p[1], p[2], 1, 2),
        mix(p[2], p[3], 2, 3),
    ];
    let b = [mix(a[0], a[1], 0, 2), mix(a[1], a[2], 1, 3)];
    mix(b[0], b[1], 1, 2)
}

/// `line` cut into `n` even steps.
pub(crate) fn even(line: &[[f64; 3]], n: usize) -> Vec<[f64; 3]> {
    let p: Vec<DVec3> = line.iter().map(|p| DVec3::from(*p)).collect();
    if p.len() < 2 || n < 2 {
        return line.to_vec();
    }
    let mut along = vec![0.0];
    let mut length = 0.0;
    for w in p.windows(2) {
        length += w[0].distance(w[1]);
        along.push(length);
    }
    let mut j = 0;
    (0..n)
        .map(|i| {
            let s = length * i as f64 / (n - 1) as f64;
            while j + 2 < along.len() && along[j + 1] < s {
                j += 1;
            }
            let d = along[j + 1] - along[j];
            let t = if d > 0.0 { (s - along[j]) / d } else { 0.0 };
            p[j].lerp(p[j + 1], t.clamp(0.0, 1.0)).into()
        })
        .collect()
}

/// The length of `line`.
pub fn length(line: &[[f64; 3]]) -> f64 {
    line.windows(2)
        .map(|w| DVec3::from(w[0]).distance(DVec3::from(w[1])))
        .sum()
}

/// How far the next wall is from the point `from` of a wall, straight
/// ahead along `n`; `None` when none comes within `most`. It goes on in
/// steps of the room round the place (J. C. Hart, "Sphere tracing", The
/// Visual Computer 12, 1996), once it is clear of the wall it starts on.
fn across(from: DVec3, n: DVec3, most: f64, room: &dyn Fn(DVec3) -> f64) -> Option<f64> {
    let least = 1e-3 * most;
    let mut s = least;
    let mut clear = false;
    while s < most {
        let d = room(from + n * s);
        clear |= d > 0.5 * s && d > 2.0 * least;
        if clear && d <= least {
            return Some(s);
        }
        s += d.max(least);
    }
    None
}

/// Where a path touches or goes through a wall of the mesh.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Marks {
    /// The parts of its length, from and to as shares.
    pub parts: Vec<[f64; 2]>,
    /// The middle of each.
    pub at: Vec<[f64; 3]>,
}

impl Marks {
    /// Between two steps of a path that crosses a wall one lies within
    /// half a step of it, so a step that near marks the place.
    fn of(line: &[[f64; 3]], walls: &Walls) -> Marks {
        let steps = even(line, STEPS);
        let near = 0.5000001 * length(&steps) / (STEPS - 1) as f64;
        let hit: Vec<bool> = murmel_mesh::par::map(steps.len(), 128, |r| {
            r.map(|i| walls.distance(steps[i]) <= near)
                .collect::<Vec<_>>()
        })
        .concat();
        let mut m = Marks::default();
        let share = |i: usize| i as f64 / (STEPS - 1) as f64;
        let mut i = 0;
        while i < hit.len() {
            if hit[i] {
                let from = i;
                // A step beside the wall and the next one on its other
                // side are one place.
                while hit.get(i + 1) == Some(&true) || hit.get(i + 2) == Some(&true) {
                    i += 1;
                }
                m.parts.push([share(from), share(i)]);
                m.at.push(steps[(from + i) / 2]);
            }
            i += 1;
        }
        m
    }
}

/// The marks of a path, made when its curve or the mesh changes.
#[derive(Clone, Debug)]
pub(crate) struct Marked {
    points: Vec<[f64; 3]>,
    closed: bool,
    shape: Option<Shape>,
    mesh: Arc<Mesh>,
    marks: Arc<Marks>,
}

/// Where a click puts a point ([`Session::route_place`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub at: [f64; 3],
    /// How far it was put off the wall it was clicked on; 0 on a slice, a
    /// cut or an opening, where it lies exactly.
    pub off: f64,
}

impl Session {
    /// The place for a point clicked at `ndc` (-1..1, y up): on a slice, a
    /// cut, an inlet or an outlet where the click lands; on a wall or an
    /// added geometry `height` (a share of the size of what is there) off
    /// it, towards the eye, and in a narrow passage no further than two
    /// fifths of the way across. A see-through wall is no obstacle: what
    /// is behind it is taken, and with nothing there the point goes just
    /// behind the wall, into the flow. `None` where nothing is.
    pub fn route_place(&mut self, ndc: [f64; 2], height: f64) -> Option<Place> {
        let aspect = self.aspect();
        let surface = self.surface()?;
        let faint = |t: u32| {
            if 3 * (t as usize) < surface.extras_at.indices {
                return self.display.geometry_alpha() < 1.0;
            }
            let own = surface.geometry_at(t);
            own.is_some_and(|g| self.display.opacity_of(g) < 1.0)
        };
        let solid = |t| !faint(t);
        let hit = crate::pick::pick_of(surface, &self.camera, ndc, aspect, &solid)
            .or_else(|| crate::pick::pick(surface, &self.camera, ndc, aspect))?;
        let there = Place {
            at: hit.point,
            off: 0.0,
        };
        if !self.is_wall(&hit) {
            return Some(there);
        }
        let corner = |k: u32| {
            let i = *surface.indices.get((3 * hit.triangle + k) as usize)?;
            let p = surface.positions.get(i as usize)?;
            Some(DVec3::from(p.map(f64::from)))
        };
        let (a, b, c) = (corner(0)?, corner(1)?, corner(2)?);
        let n = (b - a).cross(c - a).normalize_or_zero();
        let (_, dir) = self.camera.ray(ndc, aspect);
        // Towards the eye, or behind a wall the eye sees through.
        let n = if (n.dot(dir) > 0.0) != faint(hit.triangle) {
            -n
        } else {
            n
        };
        let far = height * 2.0 * self.scene_bounds().radius();
        if n == DVec3::ZERO || far <= 0.0 {
            return Some(there);
        }
        let from = DVec3::from(hit.point);
        let across = self
            .walls()
            .and_then(|w| across(from, n, far / 0.4, &|p| w.distance(p.into())));
        let off = across.map_or(far, |d| far.min(0.4 * d));
        Some(Place {
            at: (from + n * off).into(),
            off,
        })
    }

    /// Whether what was hit is a wall: a face of a boundary patch that is
    /// no inlet or outlet, or an added geometry; not a slice, another
    /// result or a cut through the cells.
    fn is_wall(&self, hit: &crate::pick::Hit) -> bool {
        let Some(surface) = self.surface() else {
            return false;
        };
        if surface.geometry_at(hit.triangle).is_some() {
            return true;
        }
        let i = 3 * hit.triangle;
        if surface.item_faces.iter().any(|(_, r)| r.contains(&i)) {
            return false;
        }
        let mesh = self.mesh_or_empty();
        mesh.face_boundary
            .get(hit.face as usize)
            .and_then(|b| mesh.boundary_patch.get(*b as usize))
            .and_then(|p| mesh.patches.get(*p as usize))
            .is_some_and(|p| !matches!(p.role, PatchRole::Inlet | PatchRole::Outlet))
    }

    /// Where path `k` (from 0) touches or goes through a wall; empty
    /// without a mesh.
    pub fn route_marks(&mut self, k: usize) -> Arc<Marks> {
        let (Some(r), Some(m)) = (self.display.routes.get(k), &self.mesh) else {
            return Arc::default();
        };
        let mesh = m.mesh.clone();
        if let Some(Some(x)) = self.route_marked.get(k)
            && (x.closed, x.shape) == (r.closed, r.shape)
            && Arc::ptr_eq(&x.mesh, &mesh)
            && x.points == r.points
        {
            return x.marks.clone();
        }
        let r = r.clone();
        let line = r.curve().0;
        let marks = match self.walls() {
            Some(w) if line.len() > 1 => Arc::new(Marks::of(&line, &w)),
            _ => Arc::default(),
        };
        if self.route_marked.len() <= k {
            self.route_marked.resize(k + 1, None);
        }
        self.route_marked[k] = Some(Marked {
            points: r.points,
            closed: r.closed,
            shape: r.shape,
            mesh,
            marks: marks.clone(),
        });
        marks
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn route(points: &[[f64; 3]], closed: bool) -> Route {
        Route {
            points: points.to_vec(),
            closed,
            ..Route::default()
        }
    }

    /// Invariant: the curve goes through every point in order, open and
    /// closed, also where two lie at one place, and turns smoothly at
    /// each. Breaks when a knot or an end is taken wrongly; the ride's
    /// tests take the curve as it comes.
    #[test]
    fn the_curve_goes_through_every_point() {
        let p = [
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.5, 3.0, 0.2],
            [-2.0, 4.0, 1.0],
        ];
        for closed in [false, true] {
            let r = route(&p, closed);
            let (line, of) = r.curve();
            assert_eq!(line.len(), of.len());
            for q in p {
                let near = line
                    .iter()
                    .map(|x| DVec3::from(*x).distance(q.into()))
                    .fold(f64::INFINITY, f64::min);
                assert!(near < 1e-12, "{closed} {q:?}: {near}");
            }
            assert!(of.windows(2).all(|w| w[0] <= w[1]));
            assert_eq!(line[0], p[0]);
            assert_eq!(*line.last().unwrap(), if closed { p[0] } else { p[4] });
            // No corner: the curve comes to a point as it leaves it.
            let q = [p[0], p[1], p[3], p[4]].map(DVec3::from);
            let at = |i: usize| q[i % 4];
            for i in 0..if closed { 4 } else { 1 } {
                let into = [at(i), at(i + 1), at(i + 2), at(i + 3)];
                let out = [at(i + 1), at(i + 2), at(i + 3), at(i + 4)];
                let a = between(into, 1.0) - between(into, 1.0 - 1e-6);
                let b = between(out, 1e-6) - between(out, 0.0);
                let turn = a.angle_between(b).to_degrees();
                assert!(turn < 0.1, "{closed} {i}: {turn}");
            }
        }
    }

    /// Invariant: two points make a straight line, one or none make no
    /// line and no failure, and the most points allowed make a curve of
    /// a bounded size. Breaks when the ends are mirrored at too few
    /// points or the pieces are not limited.
    #[test]
    fn few_and_many_points() {
        assert!(route(&[], false).curve().0.is_empty());
        assert_eq!(route(&[[1.0; 3]], true).curve().0.len(), 1);
        assert_eq!(route(&[[1.0; 3], [1.0; 3]], true).curve().0.len(), 1);
        let (line, _) = route(&[[0.0; 3], [2.0, 0.0, 0.0]], true).curve();
        assert!((length(&line) - 2.0).abs() < 1e-12);
        let many: Vec<[f64; 3]> = (0..MAX_POINTS)
            .map(|i| [i as f64, (i % 7) as f64, 0.0])
            .collect();
        let r = route(&many, false);
        assert_eq!(r.problem(), None);
        assert!(r.curve().0.len() <= MOST_PIECES + 1);
        let more = route(&vec![[0.0; 3]; MAX_POINTS + 1], false);
        assert!(more.problem().is_some());
    }

    /// Invariant: moving one point leaves the curve as it was beyond its
    /// second neighbours. Breaks with a spline that is not local; then a
    /// drag in one passage would bend the path in another.
    #[test]
    fn a_moved_point_bends_only_its_surroundings() {
        let mut p: Vec<[f64; 3]> = (0..9).map(|i| [i as f64, (i as f64).sin(), 0.0]).collect();
        let was = route(&p, false).curve().0;
        p[2][1] += 3.0;
        let now = route(&p, false).curve().0;
        for (a, b) in was.iter().zip(&now).filter(|(a, _)| a[0] > 4.0) {
            assert_eq!(a, b);
        }
        assert_ne!(was, now);
    }

    /// Invariant: the other side of a passage is found from a wall of it,
    /// and none where it is too far or there is none. Breaks when the
    /// wall it starts on is taken for the other one; then a clicked
    /// point would stay on the wall.
    #[test]
    fn the_other_side_of_a_passage() {
        let gap = |p: DVec3| p.z.abs().min((1.0 - p.z).abs());
        let d = across(DVec3::ZERO, DVec3::Z, 5.0, &gap).unwrap();
        assert!((d - 1.0).abs() < 0.02, "{d}");
        assert_eq!(across(DVec3::ZERO, DVec3::Z, 0.5, &gap), None);
        let one = |p: DVec3| p.z.abs();
        assert_eq!(across(DVec3::ZERO, DVec3::Z, 5.0, &one), None);
        assert_eq!(across(DVec3::ZERO, DVec3::Z, 5.0, &|_| f64::INFINITY), None);
    }

    /// Invariant: even steps are equally long and keep the ends.
    #[test]
    fn even_steps() {
        let line = [[0.0; 3], [1.0, 0.0, 0.0], [1.0, 9.0, 0.0]];
        let e = even(&line, 11);
        assert_eq!((e[0], e[10]), (line[0], line[2]));
        assert!((length(&e) - 10.0).abs() < 1e-12);
        assert_eq!(e[3], [1.0, 2.0, 0.0]);
    }
}
