//! Cutouts (plan "Geometries, transparency and surface values", stage 5;
//! card 6 of 2026-12-01): a box, a sphere or a cylinder that takes away
//! what lies inside it, so you look into the domain onto the results.
//! By default a cutout cuts the geometries and leaves the results; it
//! can cut the results, both, or (inverted) keep only what lies inside.
//!
//! The cut is open (no cap) and made on the GPU: the fragment shader
//! drops what the shape holds, from its signed distance, so it works at
//! once on any mesh, on overviews and on added geometries, and moving it
//! builds nothing again. Picking skips what a cutout took away
//! ([`crate::pick`]), so a click lands on what you see.

use serde::{Deserialize, Serialize};

use crate::targets::Targets;

/// The most cutouts at once (as the GPU takes them).
pub const MAX_CUTOUTS: usize = 8;

/// The shape of a cutout.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shape {
    #[default]
    Box,
    Sphere,
    Cylinder,
}

impl Shape {
    pub const ALL: [Shape; 3] = [Shape::Box, Shape::Sphere, Shape::Cylinder];

    pub fn key(self) -> &'static str {
        match self {
            Shape::Box => "box",
            Shape::Sphere => "sphere",
            Shape::Cylinder => "cylinder",
        }
    }
}

/// One cutout (`cutout:<n>`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cutout {
    pub shape: Shape,
    /// Its centre.
    pub centre: [f64; 3],
    /// A box's lengths along its axes (the two across `axis`, then along
    /// it); a sphere's diameter (the first); a cylinder's diameter (the
    /// first) and length (the third).
    pub size: [f64; 3],
    /// A box's or a cylinder's main axis (unit); a box's other two axes
    /// follow from it ([`Cutout::frame`]).
    #[serde(default = "z_axis")]
    pub axis: [f64; 3],
    /// Keep only what lies inside, instead of taking it away.
    #[serde(default, skip_serializing_if = "is_false")]
    pub invert: bool,
    /// What it cuts: the geometries unless set (card 6).
    #[serde(default = "geometry", skip_serializing_if = "is_geometry")]
    pub targets: Targets,
    /// Its eye: off keeps it but cuts nothing.
    #[serde(default = "yes")]
    pub enabled: bool,
}

fn z_axis() -> [f64; 3] {
    [0.0, 0.0, 1.0]
}

fn geometry() -> Targets {
    Targets::Geometry
}

fn is_geometry(t: &Targets) -> bool {
    *t == Targets::Geometry
}

fn is_false(b: &bool) -> bool {
    !*b
}

fn yes() -> bool {
    true
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn unit(a: [f64; 3]) -> Option<[f64; 3]> {
    let l = dot(a, a).sqrt();
    (l > 0.0 && l.is_finite()).then(|| a.map(|x| x / l))
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

impl Cutout {
    /// A cutout of `shape` at `centre` of `size`, cutting the geometries.
    pub fn new(shape: Shape, centre: [f64; 3], size: [f64; 3]) -> Cutout {
        Cutout {
            shape,
            centre,
            size,
            axis: z_axis(),
            invert: false,
            targets: Targets::Geometry,
            enabled: true,
        }
    }

    /// Its axes `[u, v, w]`: `w` along `axis`, `u` the one across it
    /// nearest the x axis (else y), `v` to make a right-handed frame.
    pub fn frame(&self) -> [[f64; 3]; 3] {
        let w = unit(self.axis).unwrap_or([0.0, 0.0, 1.0]);
        let pick = if w[0].abs() < 0.9 {
            [1.0, 0.0, 0.0]
        } else {
            [0.0, 1.0, 0.0]
        };
        let d = dot(pick, w);
        let u = unit([0, 1, 2].map(|k| pick[k] - d * w[k])).unwrap_or([1.0, 0.0, 0.0]);
        let v = cross(w, u);
        [u, v, w]
    }

    /// Whether `p` lies inside the shape.
    pub fn holds(&self, p: [f64; 3]) -> bool {
        let d = [0, 1, 2].map(|k| p[k] - self.centre[k]);
        let h = self.size.map(|x| 0.5 * x.abs());
        match self.shape {
            Shape::Sphere => dot(d, d) <= h[0] * h[0],
            Shape::Box => {
                let f = self.frame();
                (0..3).all(|k| dot(d, f[k]).abs() <= h[k])
            }
            Shape::Cylinder => {
                let w = self.frame()[2];
                let along = dot(d, w);
                let across = dot(d, d) - along * along;
                along.abs() <= h[2] && across <= h[0] * h[0]
            }
        }
    }

    /// The signed distance of `p` from the shape's surface: negative
    /// inside (the exact distance of a box, sphere or capped cylinder, so
    /// it changes by at most the step from one point to the next).
    pub fn distance(&self, p: [f64; 3]) -> f64 {
        let d = [0, 1, 2].map(|k| p[k] - self.centre[k]);
        let h = self.size.map(|x| 0.5 * x.abs());
        // A box's distance from its sides' distances `q`.
        let boxed = |q: &[f64]| {
            let out = q.iter().map(|x| x.max(0.0).powi(2)).sum::<f64>().sqrt();
            let inside = q.iter().copied().fold(f64::NEG_INFINITY, f64::max).min(0.0);
            out + inside
        };
        match self.shape {
            Shape::Sphere => dot(d, d).sqrt() - h[0],
            Shape::Box => {
                let f = self.frame();
                let q: Vec<f64> = (0..3).map(|k| dot(d, f[k]).abs() - h[k]).collect();
                boxed(&q)
            }
            Shape::Cylinder => {
                let w = self.frame()[2];
                let along = dot(d, w);
                let across = (dot(d, d) - along * along).max(0.0).sqrt();
                boxed(&[across - h[0], along.abs() - h[2]])
            }
        }
    }

    /// Whether it takes `p` away (inside, or outside when inverted).
    pub fn removes(&self, p: [f64; 3]) -> bool {
        self.enabled && self.holds(p) != self.invert
    }

    /// What is wrong with it, if anything.
    pub fn problem(&self) -> Option<&'static str> {
        let finite = |a: &[f64; 3]| a.iter().all(|x| x.is_finite());
        if !finite(&self.centre) || !finite(&self.size) || !finite(&self.axis) {
            return Some("its centre, size and axis must be finite numbers");
        }
        let used: &[usize] = match self.shape {
            Shape::Sphere => &[0],
            Shape::Cylinder => &[0, 2],
            Shape::Box => &[0, 1, 2],
        };
        if used.iter().any(|&k| self.size[k] <= 0.0) {
            return Some("its size must be above zero");
        }
        if unit(self.axis).is_none() {
            return Some("its axis must not be zero");
        }
        None
    }

    /// Its box (world axes).
    pub fn bounds(&self) -> murmel_mesh::Bounds {
        let h = self.size.map(|x| 0.5 * x.abs());
        let reach: [f64; 3] = match self.shape {
            Shape::Sphere => [h[0]; 3],
            Shape::Box => {
                let f = self.frame();
                [0, 1, 2].map(|k| (0..3).map(|j| f[j][k].abs() * h[j]).sum())
            }
            Shape::Cylinder => {
                let w = self.frame()[2];
                [0, 1, 2].map(|k| w[k].abs() * h[2] + (1.0 - w[k] * w[k]).max(0.0).sqrt() * h[0])
            }
        };
        let mut b = murmel_mesh::Bounds::empty();
        b.add([0, 1, 2].map(|k| self.centre[k] - reach[k]));
        b.add([0, 1, 2].map(|k| self.centre[k] + reach[k]));
        b
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: a box, a sphere and a cylinder hold what lies within
    /// their size about their centre and nothing beyond, along their axis
    /// when turned; inverted, a cutout removes the outside; off, nothing.
    /// A default cutout cuts the geometries and writes neither its
    /// targets nor its invert. Breaks if the frame, the half sizes or the
    /// cylinder's radius go wrong.
    #[test]
    fn shapes_hold_their_inside() {
        let b = Cutout::new(Shape::Box, [1.0, 0.0, 0.0], [2.0, 4.0, 6.0]);
        assert!(b.holds([1.9, 1.9, 2.9]) && !b.holds([2.1, 0.0, 0.0]) && !b.holds([1.0, 0.0, 3.1]));
        let s = Cutout::new(Shape::Sphere, [0.0; 3], [2.0; 3]);
        assert!(s.holds([0.6, 0.6, 0.0]) && !s.holds([0.8, 0.8, 0.0]));
        let mut c = Cutout::new(Shape::Cylinder, [0.0; 3], [2.0, 0.0, 4.0]);
        c.axis = [1.0, 0.0, 0.0];
        assert!(c.holds([1.9, 0.9, 0.0]) && !c.holds([2.1, 0.0, 0.0]) && !c.holds([0.0, 0.0, 1.1]));
        assert!(c.problem().is_none());
        let bb = c.bounds();
        assert!((bb.max[0] - 2.0).abs() < 1e-12 && (bb.max[1] - 1.0).abs() < 1e-12);
        c.invert = true;
        assert!(c.removes([5.0, 0.0, 0.0]) && !c.removes([0.0; 3]));
        c.enabled = false;
        assert!(!c.removes([5.0, 0.0, 0.0]));
        let j = serde_json::to_string(&s).unwrap();
        assert!(!j.contains("targets") && !j.contains("invert"), "{j}");
        assert_eq!(serde_json::from_str::<Cutout>(&j).unwrap(), s);
        assert!(
            Cutout::new(Shape::Box, [0.0; 3], [1.0, 0.0, 1.0])
                .problem()
                .is_some()
        );
    }

    /// Invariant: the signed distance is negative inside, zero on the
    /// surface and the true distance outside, for each shape; the datum
    /// surfaces are its zero level. Breaks if a half size or the
    /// cylinder's caps go wrong.
    #[test]
    fn distance_is_signed_and_exact() {
        let b = Cutout::new(Shape::Box, [0.0; 3], [2.0, 4.0, 6.0]);
        assert!((b.distance([0.0; 3]) + 1.0).abs() < 1e-12);
        assert!((b.distance([2.0, 0.0, 0.0]) - 1.0).abs() < 1e-12);
        assert!((b.distance([2.0, 3.0, 0.0]) - 2f64.sqrt()).abs() < 1e-12);
        let s = Cutout::new(Shape::Sphere, [1.0, 0.0, 0.0], [2.0; 3]);
        assert!(s.distance([2.0, 0.0, 0.0]).abs() < 1e-12);
        assert!((s.distance([4.0, 0.0, 0.0]) - 2.0).abs() < 1e-12);
        let c = Cutout::new(Shape::Cylinder, [0.0; 3], [2.0, 0.0, 4.0]);
        assert!((c.distance([0.0, 0.0, 3.0]) - 1.0).abs() < 1e-12);
        assert!((c.distance([3.0, 0.0, 0.0]) - 2.0).abs() < 1e-12);
        assert!((c.distance([0.5, 0.0, 0.0]) + 0.5).abs() < 1e-12);
        for p in [[0.3, 0.2, 0.1], [5.0, 1.0, -2.0], [0.9, 0.0, 1.9]] {
            for x in [b, s, c] {
                assert_eq!(x.distance(p) <= 0.0, x.holds(p), "{:?} {p:?}", x.shape);
            }
        }
    }
}
