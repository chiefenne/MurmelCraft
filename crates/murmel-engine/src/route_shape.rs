//! Ready-made shapes of a flight path ([`crate::route`], `route.shape`;
//! the maintainer's card of 2026-12-31, docs/streamline-ride.md): a
//! straight line, a circle and a spiral. A shape is a few values that set
//! the path's points, so its size and its place change as a whole; the
//! curve through the points and the ride along it are those of every
//! other path. Turned into points it becomes a path set by hand.
//!
//! A line and a helix by their textbook formulas; nothing here looks for
//! a way through a passage: a line from an opening to another goes
//! straight, through a wall too.

use glam::DVec3;
use murmel_mesh::{Bounds, Mesh, PatchRole};
use serde::{Deserialize, Serialize};

/// Points of a full turn. The curve through them stays within two
/// ten-thousandths of the radius of the circle.
pub const PER_TURN: usize = 24;
/// The fewest and the most turns of a spiral.
pub const MIN_TURNS: f64 = 0.25;
pub const MAX_TURNS: f64 = 100.0;
/// The most a circle round the model is larger than the model.
pub const MAX_ROUND: f64 = 20.0;

/// How the points of a path are set as a whole.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Shape {
    Line {
        from: [f64; 3],
        to: [f64; 3],
    },
    /// Round `center` in the plane square to `axis`, anticlockwise seen
    /// against it.
    Circle {
        center: [f64; 3],
        axis: [f64; 3],
        radius: f64,
        /// Where it starts, in degrees from the front.
        #[serde(default)]
        start_deg: f64,
    },
    /// Round `axis` and along it by `length`, `center` in its middle.
    Spiral {
        center: [f64; 3],
        axis: [f64; 3],
        radius: f64,
        /// The radius at its end.
        end_radius: f64,
        length: f64,
        /// Below 0 it winds the other way round.
        turns: f64,
        #[serde(default)]
        start_deg: f64,
    },
}

/// How large a new shape is; each can be your default
/// ([`crate::defaults::Kind::RouteShape`]).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Sizes {
    /// The radius of a circle or a spiral round the model, in radii of
    /// the ball round the model: from 1.9 on the ride sees all of it.
    pub round: f64,
    pub turns: f64,
}

impl Default for Sizes {
    fn default() -> Self {
        Sizes {
            round: 1.9,
            turns: 3.0,
        }
    }
}

pub const SIZE_KEYS: [&str; 2] = ["round", "turns"];

fn turns_problem(turns: f64) -> Option<String> {
    (!(MIN_TURNS..=MAX_TURNS).contains(&turns.abs())).then(|| {
        format!("turns {turns}: a spiral has {MIN_TURNS} to {MAX_TURNS} (below 0: the other way)")
    })
}

impl Sizes {
    pub fn problem(&self) -> Option<String> {
        if !(0.1..=MAX_ROUND).contains(&self.round) {
            return Some(format!(
                "round {} is outside 0.1 to {MAX_ROUND}",
                self.round
            ));
        }
        turns_problem(self.turns)
    }
}

/// The directions a circle round `axis` is measured in: the front (as
/// near to -y as the axis lets it be) and a quarter turn on.
fn across(axis: DVec3) -> (DVec3, DVec3) {
    let front = if axis.y.abs() > 0.99 {
        DVec3::Z
    } else {
        DVec3::NEG_Y
    };
    let u = (front - axis * axis.dot(front)).normalize_or(DVec3::X);
    (u, axis.cross(u))
}

impl Shape {
    pub const KINDS: [&'static str; 3] = ["line", "circle", "spiral"];

    pub fn key(&self) -> &'static str {
        match self {
            Shape::Line { .. } => "line",
            Shape::Circle { .. } => "circle",
            Shape::Spiral { .. } => "spiral",
        }
    }

    /// A shape of kind `kind` for a model within `b`: a line along its
    /// longest side, a circle round it, a spiral round it and up. `None`
    /// for another word or without a model.
    pub fn round(kind: &str, b: &Bounds, sizes: Sizes) -> Option<Shape> {
        if b.is_empty() {
            return None;
        }
        let (center, radius) = (b.center(), sizes.round * b.radius());
        let up = [0.0, 0.0, 1.0];
        Some(match kind {
            "line" => {
                let side = |k: usize| b.max[k] - b.min[k];
                let k = (0..3).fold(0, |m, k| if side(k) > side(m) { k } else { m });
                let mut axis = [0.0; 3];
                axis[k] = 1.0;
                Shape::along(axis, center, b)?
            }
            "circle" => Shape::Circle {
                center,
                axis: up,
                radius,
                start_deg: 0.0,
            },
            "spiral" => Shape::Spiral {
                center,
                axis: up,
                radius,
                end_radius: radius,
                length: (b.max[2] - b.min[2]).max(0.5 * b.radius()),
                turns: sizes.turns,
                start_deg: 0.0,
            },
            _ => return None,
        })
    }

    /// The line through `center` along `axis`, from where it enters the
    /// box `b` to where it leaves it. `None` when it misses the box.
    pub fn along(axis: [f64; 3], center: [f64; 3], b: &Bounds) -> Option<Shape> {
        let (a, c) = (DVec3::from(axis).try_normalize()?, DVec3::from(center));
        let (mut lo, mut hi) = (f64::NEG_INFINITY, f64::INFINITY);
        for k in 0..3 {
            if a[k].abs() < 1e-12 {
                if c[k] < b.min[k] || c[k] > b.max[k] {
                    return None;
                }
                continue;
            }
            let (p, q) = ((b.min[k] - c[k]) / a[k], (b.max[k] - c[k]) / a[k]);
            lo = lo.max(p.min(q));
            hi = hi.min(p.max(q));
        }
        (hi > lo && (hi - lo).is_finite()).then(|| Shape::Line {
            from: (c + a * lo).into(),
            to: (c + a * hi).into(),
        })
    }

    /// Why the shape makes no path, or `None`.
    pub fn problem(&self) -> Option<String> {
        let finite = |v: &[f64]| v.iter().all(|x| x.is_finite());
        let round = |axis: &[f64; 3], radius: f64| {
            if DVec3::from(*axis).try_normalize().is_none() {
                return Some("the axis needs a direction".to_string());
            }
            (radius <= 0.0).then(|| format!("radius {radius} must be above 0"))
        };
        match self {
            Shape::Line { from, to } => {
                if !finite(from) || !finite(to) {
                    return Some("the ends of a line must be finite".into());
                }
                (from == to).then(|| "the ends of a line must differ".into())
            }
            Shape::Circle {
                center,
                axis,
                radius,
                start_deg,
            } => {
                if !finite(center) || !finite(axis) || !finite(&[*radius, *start_deg]) {
                    return Some("a circle's values must be finite".into());
                }
                round(axis, *radius)
            }
            Shape::Spiral {
                center,
                axis,
                radius,
                end_radius,
                length,
                turns,
                start_deg,
            } => {
                let all = [*radius, *end_radius, *length, *start_deg];
                if !finite(center) || !finite(axis) || !finite(&all) {
                    return Some("a spiral's values must be finite".into());
                }
                if *end_radius < 0.0 || *length < 0.0 {
                    return Some("end_radius and length must not be below 0".into());
                }
                round(axis, *radius).or_else(|| turns_problem(*turns))
            }
        }
    }

    /// Whether its end is its start.
    pub fn closed(&self) -> bool {
        matches!(self, Shape::Circle { .. })
    }

    /// What it goes round; of a line, its middle.
    pub fn center(&self) -> [f64; 3] {
        match self {
            Shape::Line { from, to } => DVec3::from(*from).midpoint(DVec3::from(*to)).into(),
            Shape::Circle { center, .. } | Shape::Spiral { center, .. } => *center,
        }
    }

    /// The points of the path.
    pub fn points(&self) -> Vec<[f64; 3]> {
        self.placed(0)
    }

    /// The points a spiral would have before its start and after its end:
    /// the curve bends there as it does everywhere else.
    pub(crate) fn beyond(&self) -> Option<[[f64; 3]; 2]> {
        match self {
            Shape::Spiral { .. } => {
                let p = self.placed(1);
                Some([*p.first()?, *p.last()?])
            }
            _ => None,
        }
    }

    /// The points, of a spiral with `beyond` more at either end.
    fn placed(&self, beyond: i32) -> Vec<[f64; 3]> {
        let turn = |center: [f64; 3], axis: [f64; 3], deg: f64, radius: f64, up: f64| {
            let axis = DVec3::from(axis).normalize_or(DVec3::Z);
            let (u, v) = across(axis);
            let (s, c) = deg.to_radians().sin_cos();
            (DVec3::from(center) + (u * c + v * s) * radius + axis * up).into()
        };
        match *self {
            Shape::Line { from, to } => vec![from, to],
            Shape::Circle {
                center,
                axis,
                radius,
                start_deg,
            } => (0..PER_TURN)
                .map(|i| {
                    let deg = start_deg + 360.0 * i as f64 / PER_TURN as f64;
                    turn(center, axis, deg, radius, 0.0)
                })
                .collect(),
            Shape::Spiral {
                center,
                axis,
                radius,
                end_radius,
                length,
                turns,
                start_deg,
            } => {
                let n = ((turns.abs() * PER_TURN as f64).ceil() as usize).max(2) as i32;
                (-beyond..=n + beyond)
                    .map(|i| {
                        let t = f64::from(i) / f64::from(n);
                        let r = radius + (end_radius - radius) * t;
                        let deg = start_deg + 360.0 * turns * t;
                        turn(center, axis, deg, r, length * (t - 0.5))
                    })
                    .collect()
            }
        }
    }

    /// What is dragged in the view: the ends of a line; the centre of a
    /// circle or a spiral, and its start.
    pub fn handles(&self) -> [[f64; 3]; 2] {
        match self {
            Shape::Line { from, to } => [*from, *to],
            _ => [self.center(), self.points()[0]],
        }
    }

    /// The shape with handle `k` (0 or 1) at `to`. The start of a circle
    /// sets its radius and where it starts, that of a spiral its length
    /// too; `None` where that makes no shape.
    pub fn dragged(&self, k: usize, to: [f64; 3]) -> Option<Shape> {
        let mut s = *self;
        match &mut s {
            Shape::Line { from, to: end } => *(if k == 0 { from } else { end }) = to,
            Shape::Circle { center, .. } | Shape::Spiral { center, .. } if k == 0 => *center = to,
            Shape::Circle {
                center,
                axis,
                radius,
                start_deg,
            }
            | Shape::Spiral {
                center,
                axis,
                radius,
                start_deg,
                ..
            } => {
                let a = DVec3::from(*axis).try_normalize()?;
                let d = DVec3::from(to) - DVec3::from(*center);
                let flat = d - a * a.dot(d);
                let (u, v) = across(a);
                *start_deg = flat.dot(v).atan2(flat.dot(u)).to_degrees();
                *radius = flat.length();
                let up = a.dot(d);
                if let Shape::Spiral {
                    length,
                    radius,
                    end_radius,
                    ..
                } = &mut s
                {
                    // As wide at its end as it is now, in proportion.
                    if let Shape::Spiral {
                        radius: was,
                        end_radius: end,
                        ..
                    } = self
                    {
                        *end_radius = end / was * *radius;
                    }
                    *length = 2.0 * up.abs();
                }
            }
        }
        s.problem().is_none().then_some(s)
    }
}

/// The middle of patch `name`: its faces' centres by their areas.
pub fn patch_middle(mesh: &Mesh, name: &str) -> Option<[f64; 3]> {
    let p = mesh.patches.iter().position(|p| p.name == name)?;
    let (mut sum, mut area) = (DVec3::ZERO, 0.0);
    for (u, of) in mesh.boundary_patch.iter().enumerate() {
        if *of as usize == p {
            let (c, n) = crate::inspect::face_centre_area(mesh, mesh.face_nodes(u));
            let a = DVec3::from(n).length();
            sum += DVec3::from(c) * a;
            area += a;
        }
    }
    (area > 0.0).then(|| (sum / area).into())
}

/// The openings of the mesh, inlets first.
pub fn openings(mesh: &Mesh) -> Vec<&str> {
    let of = |role: PatchRole| mesh.patches.iter().filter(move |p| p.role == role);
    of(PatchRole::Inlet)
        .chain(of(PatchRole::Outlet))
        .map(|p| p.name.as_str())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::route::{Route, length};

    fn spiral() -> Shape {
        Shape::Spiral {
            center: [1.0, 2.0, 3.0],
            axis: [0.0, 1.0, 1.0],
            radius: 2.0,
            end_radius: 1.0,
            length: 4.0,
            turns: -2.5,
            start_deg: 40.0,
        }
    }

    fn off_axis(p: [f64; 3], center: [f64; 3], axis: DVec3) -> (f64, f64) {
        let d = DVec3::from(p) - DVec3::from(center);
        let up = d.dot(axis);
        ((d - axis * up).length(), up)
    }

    /// Invariant: the curve of a circle is the circle, with no seam, to two
    /// ten-thousandths of its radius, round any axis; it starts at the
    /// front and goes anticlockwise seen from above. Breaks with too few
    /// points a turn or a left-handed pair of directions.
    #[test]
    fn a_circle_is_round() {
        for axis in [[0.0, 0.0, 2.0], [0.0, 1.0, 0.0], [1.0, -2.0, 0.5]] {
            let shape = Shape::Circle {
                center: [5.0, 6.0, 7.0],
                axis,
                radius: 3.0,
                start_deg: 0.0,
            };
            let r = Route::of(shape);
            assert!(r.loops());
            let (line, _) = r.curve();
            let a = DVec3::from(axis).normalize();
            for p in &line {
                let (d, up) = off_axis(*p, [5.0, 6.0, 7.0], a);
                assert!((d - 3.0).abs() < 6e-4 && up.abs() < 1e-9, "{d} {up}");
            }
            assert!((length(&line) - 3.0 * std::f64::consts::TAU).abs() < 1e-2);
            let c = DVec3::new(5.0, 6.0, 7.0);
            let (p, q) = (DVec3::from(line[0]) - c, DVec3::from(line[50]) - c);
            assert!(p.cross(q).dot(a) > 0.0);
        }
        let first = Shape::round(
            "circle",
            &Bounds {
                min: [-1.0; 3],
                max: [1.0; 3],
            },
            Sizes::default(),
        );
        let p = first.unwrap().points()[0];
        assert!(p[1] < -3.0 && p[0].abs() < 1e-12, "from the front: {p:?}");
    }

    /// Invariant: a spiral goes from its first radius to its last, along
    /// its axis by its length about its centre, in as many turns as
    /// asked and the way round asked. Breaks when the turns are cut to
    /// whole ones or the length is not centred.
    #[test]
    fn a_spiral_winds_up() {
        let s = spiral();
        let axis = DVec3::new(0.0, 1.0, 1.0).normalize();
        let p = s.points();
        assert_eq!(p.len(), 61);
        let (a, b) = (
            off_axis(p[0], s.center(), axis),
            off_axis(p[60], s.center(), axis),
        );
        assert!((a.0 - 2.0).abs() < 1e-12 && (a.1 + 2.0).abs() < 1e-12);
        assert!((b.0 - 1.0).abs() < 1e-12 && (b.1 - 2.0).abs() < 1e-12);
        let side = |q: [f64; 3]| {
            let d = DVec3::from(q) - DVec3::from(s.center());
            d - axis * d.dot(axis)
        };
        // Two and a half turns: it ends opposite its start.
        assert!(side(p[0]).dot(side(p[60])) < 0.0);
        assert!(side(p[0]).cross(side(p[1])).dot(axis) < 0.0);
        let r = Route::of(s);
        assert!(!r.closed);
        // No straight piece at the ends of the curve either.
        for q in r.curve().0 {
            let (d, up) = off_axis(q, s.center(), axis);
            assert!((d - (1.5 - 0.25 * up)).abs() < 1e-3, "{d} {up}");
        }
    }

    /// Invariant: a handle dragged to a place lies there afterwards, and
    /// one dragged nowhere changes nothing. Breaks when the start angle
    /// or the length is taken back wrongly; then the handle jumps away
    /// from the pointer.
    #[test]
    fn handles_stay_under_the_pointer() {
        let line = Shape::Line {
            from: [0.0; 3],
            to: [1.0, 0.0, 0.0],
        };
        let circle = Shape::Circle {
            center: [1.0, 0.0, 0.0],
            axis: [1.0, 1.0, 0.0],
            radius: 2.0,
            start_deg: -170.0,
        };
        for s in [line, circle, spiral()] {
            for k in 0..2 {
                let at = s.handles()[k];
                let same = s.dragged(k, at).unwrap();
                for (a, b) in s.points().iter().zip(same.points()) {
                    assert!(DVec3::from(*a).distance(b.into()) < 1e-9, "{s:?} {k}");
                }
            }
            let to = [3.0, 0.5, -1.5];
            let now = s.dragged(0, to).unwrap().handles()[0];
            assert_eq!(now, to);
        }
        let to = [3.0, 0.5, -1.5];
        let far = DVec3::from(spiral().dragged(1, to).unwrap().handles()[1]).distance(to.into());
        assert!(far < 1e-9, "{far}");
        assert!(circle.dragged(1, circle.center()).is_none(), "no radius");
    }

    /// Invariant: what makes no path is refused, and a line along an axis
    /// ends at the box round the model.
    #[test]
    fn what_makes_no_path_is_refused() {
        let bad = |f: &dyn Fn(&mut Shape)| {
            let mut s = spiral();
            f(&mut s);
            assert!(s.problem().is_some(), "{s:?}");
        };
        assert_eq!(spiral().problem(), None);
        bad(&|s| {
            if let Shape::Spiral { turns, .. } = s {
                *turns = 0.1
            }
        });
        bad(&|s| {
            if let Shape::Spiral { axis, .. } = s {
                *axis = [0.0; 3]
            }
        });
        bad(&|s| {
            if let Shape::Spiral { radius, .. } = s {
                *radius = 0.0
            }
        });
        bad(&|s| {
            *s = Shape::Line {
                from: [1.0; 3],
                to: [1.0; 3],
            }
        });
        let b = Bounds {
            min: [0.0; 3],
            max: [4.0, 2.0, 2.0],
        };
        let line = Shape::round("line", &b, Sizes::default()).unwrap();
        assert_eq!(line.handles(), [[0.0, 1.0, 1.0], [4.0, 1.0, 1.0]]);
        assert!(Shape::along([1.0, 0.0, 0.0], [0.0, 5.0, 0.0], &b).is_none());
    }
}
