//! The surface of the liquid that SPH particles stand for: a triangle
//! mesh made from the particles alone, which keeps their volume however
//! thin the liquid is.
//!
//! 1. Each particle's volume is laid out on the points of a lattice that
//!    exists only near the surface ([`lattice`]), with a cubic B-spline as
//!    wide as the particle, a product over the axes (Monaghan 1992,
//!    "Smoothed particle hydrodynamics"). The sum is the liquid's share at
//!    a point: 1 inside, one half at a flat surface, 0.3 at most at a
//!    particle alone. Particles of several sizes each have their own width.
//! 2. The surface is where the share falls below a level, and the level
//!    follows the liquid ([`level`]): each particle has one, moved until
//!    the liquid the surface takes in about it has the particle's volume.
//! 3. Naive surface nets (Gibson 1998, "Constrained elastic surface nets")
//!    make the mesh ([`nets`]), with one vertex for each loop of the
//!    surface through a cell (after Nielson 2004, "Dual marching cubes"),
//!    so that pieces which share a cell stay apart.
//! 4. The bumps of the single particles are smoothed away, what that draws
//!    in is given back, and each piece is moved along its normal to the
//!    volume of its particles.
//!
//! A particle with no other near enough to touch is a round drop of its
//! volume and needs no lattice: a spray has many. The pool's inside costs
//! next to nothing: a block full on every side has no points. Method,
//! limits and the patent search: docs/liquid.md.

mod lattice;
mod level;
mod nets;
mod section;
#[cfg(test)]
mod tests;

use lattice::{EDGE, Lattice, rows};

use crate::par;

/// The most blocks of the lattice. One has 512 points, 2 KB for each of
/// the three values kept while the level is looked for: about 3 GB in
/// all. Where more would be needed the lattice is made coarser.
const MOST_BLOCKS: usize = 1 << 19;

/// The surface.
#[derive(Clone, Debug, Default)]
pub struct Liquid {
    /// The vertices, about the particles' origin.
    pub points: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    /// Corners seen from outside the liquid anticlockwise.
    pub triangles: Vec<[u32; 3]>,
    pub facts: Facts,
    /// The vertices before they were smoothed, in steps of the lattice,
    /// and the first one of each block that has any: where values are
    /// read. The drops of the particles alone come after them.
    raw: Vec<[f32; 3]>,
    blocks: Vec<(u32, u32)>,
}

/// What the liquid holds and how well the surface keeps it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Facts {
    /// The sum of the particles' volumes.
    pub volume: f64,
    /// What the drawn surface encloses.
    pub drawn: f64,
    /// The volume of particles the surface leaves out.
    pub lost: f64,
    /// The pieces that do not touch each other, and the empty spaces
    /// closed in by them.
    pub pieces: usize,
    pub bubbles: usize,
    /// The share of the liquid that is thinner than two particles.
    pub thin: f64,
}

/// A plane through the liquid: where it lies in the liquid.
#[derive(Clone, Debug, Default)]
pub struct Section {
    pub points: Vec<[f32; 3]>,
    pub values: Vec<f32>,
    pub triangles: Vec<[u32; 3]>,
}

/// The particles on their lattice, with the level of each.
#[derive(Debug)]
pub struct Grid {
    lattice: Lattice,
    level: Vec<f32>,
    thin: Vec<bool>,
    above: Vec<f32>,
}

impl Grid {
    /// Lay out the particles of `points` (about `[0; 3]`) that `keep`
    /// names, each with its `volume`, and find the level of each. The
    /// lattice has `cells` (1, 2 or 4) steps along the smallest particle,
    /// fewer when that would take too much memory.
    pub fn new(
        points: &[[f32; 3]],
        keep: impl Fn(usize) -> bool + Sync,
        volume: impl Fn(usize) -> f32 + Sync,
        cells: usize,
    ) -> Grid {
        let of: Vec<u32> = par::collect(points.len(), 1 << 15, |r| {
            r.filter(|&i| {
                let v = volume(i);
                keep(i) && points[i].iter().all(|x| x.is_finite()) && v.is_finite() && v > 0.0
            })
            .map(|i| i as u32)
            .collect()
        });
        let mut cells = match cells {
            0 | 1 => 1,
            2 | 3 => 2,
            _ => 4,
        };
        let lattice = loop {
            let most = if cells == 1 { usize::MAX } else { MOST_BLOCKS };
            match Lattice::new(points, &of, &volume, cells, most) {
                Some(l) => break l,
                None => cells /= 2,
            }
        };
        let found = level::find(&lattice);
        Grid {
            lattice,
            level: found.level,
            thin: found.thin,
            above: found.above,
        }
    }

    /// The steps of the lattice along the smallest particle.
    pub fn cells(&self) -> usize {
        self.lattice.cells
    }

    /// The surface of the liquid.
    pub fn surface(&self) -> Liquid {
        let mut l = nets::surface(&self.lattice, &self.above);
        let (mut thin, mut all) = (0.0f64, 0.0f64);
        for (v, t) in self.lattice.volume.iter().zip(&self.thin) {
            all += f64::from(*v);
            thin += if *t { f64::from(*v) } else { 0.0 };
        }
        l.facts.thin = if all > 0.0 { thin / all } else { 0.0 };
        l
    }

    /// The values `value` gives the particles at the vertices of
    /// `surface`, which this grid made: the mean of the particles about
    /// each, weighed as the surface was. `none` marks a particle without
    /// a value, and a vertex with no other about it.
    pub fn values(&self, surface: &Liquid, value: &[f32], none: f32) -> Vec<f32> {
        let l = &self.lattice;
        self.mean(surface, none, |i| value[l.of[i] as usize])
    }

    /// Whether each vertex of `surface` lies on liquid thinner than two
    /// particles.
    pub fn thin(&self, surface: &Liquid) -> Vec<bool> {
        self.mean(surface, 2.0, |i| f32::from(u8::from(self.thin[i])))
            .into_iter()
            .map(|x| x > 0.5)
            .collect()
    }

    fn mean(&self, surface: &Liquid, none: f32, value: impl Fn(usize) -> f32 + Sync) -> Vec<f32> {
        let l = &self.lattice;
        let mut out = mean(l, &surface.raw, &surface.blocks, none, &value);
        // the drops of the particles alone
        for i in l.alone..l.at.len() {
            let x = value(i).min(none);
            out.extend(std::iter::repeat_n(x, nets::DROP));
        }
        out
    }
}

/// The mean of what `value` gives the particles at the points `raw` in
/// the cells of `blocks`, each by the liquid it lays there.
fn mean(
    l: &Lattice,
    raw: &[[f32; 3]],
    blocks: &[(u32, u32)],
    none: f32,
    value: impl Fn(usize) -> f32 + Sync,
) -> Vec<f32> {
    // The points of a block and the next ones, so that every vertex
    // in its cells lies between eight.
    const SIDE: usize = EDGE + 1;
    let parts = par::map(blocks.len(), 8, |r| {
        let mut v = vec![[0.0f32; 2]; SIDE * SIDE * SIDE];
        let mut out = Vec::new();
        for b in r {
            let (k, first) = blocks[b];
            let end = blocks.get(b + 1).map_or(raw.len(), |n| n.1 as usize);
            let corner = l.corner(k as usize);
            v.fill([0.0; 2]);
            for i in l.reaching(k as usize, SIDE) {
                let x = value(i);
                if x >= none {
                    continue;
                }
                let q = l.volume[i];
                l.weights(i, |a| {
                    rows(a, corner, SIDE, |at, w, f| {
                        let f = f * q;
                        for (o, w) in v[at..at + w.len()].iter_mut().zip(w) {
                            o[0] += f * w;
                            o[1] += f * w * x;
                        }
                    });
                });
            }
            out.extend(raw[first as usize..end].iter().map(|p| {
                let u: [f32; 3] = std::array::from_fn(|d| p[d] - corner[d] as f32);
                let at = u.map(|x| (x.max(0.0) as usize).min(EDGE - 1));
                let (mut w, mut x) = (0.0, 0.0);
                for c in 0..8usize {
                    let q: [usize; 3] = std::array::from_fn(|d| at[d] + (c >> d & 1));
                    let t: f32 = (0..3)
                        .map(|d| 1.0 - (u[d] - q[d] as f32).abs().min(1.0))
                        .product();
                    let o = v[(q[2] * SIDE + q[1]) * SIDE + q[0]];
                    w += t * o[0];
                    x += t * o[1];
                }
                if w > 1e-5 { x / w } else { none }
            }));
        }
        out
    });
    parts.concat()
}
