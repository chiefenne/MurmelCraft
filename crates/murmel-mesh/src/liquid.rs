//! The surface of the liquid that SPH particles stand for: a triangle
//! mesh made from the particles alone.
//!
//! 1. The particles are weighed with a cubic B-spline, a product over the
//!    axes, on a grid that exists only near the surface: a particle's
//!    weights along each axis are worked out once and its rows added up
//!    in order, with no search for neighbours (as Shinar and co-workers
//!    2025 do for their network's input). The sum `n` counts the
//!    particles about a place: 1 inside, about 2/3 at a flat surface,
//!    0.3 at a droplet alone.
//! 2. Each particle counts `1 / n`, so a droplet alone is as dense as the
//!    pool and does not vanish (it shows at 0.4 of its volume). The liquid is where the sum of these is
//!    above [`LEVEL`] (the colour field of Müller, Charypar and Gross
//!    2003 with the normalisation of Akinci et al. 2012).
//! 3. Naive surface nets (Gibson 1998, "Constrained elastic surface nets";
//!    one vertex per cut cell, one quad per cut edge) make the mesh.
//! 4. The bumps of the single particles are smoothed away, more where
//!    many particles are and not at all at a droplet: the weighted
//!    Laplacian smoothing of Löschner, Böttcher, Rhys Jeske and Bender
//!    2023, "Weighted Laplacian Smoothing for Surface Reconstruction of
//!    Particle-based Fluids", VMV. The weight is taken from `n`, and what
//!    the smoothing draws in is given back, so a small drop keeps its
//!    volume.
//!
//! The pool's inside costs next to nothing: a block of the grid whose
//! particles have full neighbours on every side is never weighed.

use std::collections::HashMap;
use std::ops::Range;

use crate::par;

/// A block and the runs of sorted particles that reach it.
type Work = (usize, Vec<Range<usize>>);

/// Where the liquid ends in the field, between 0 and 1: the value that
/// keeps the volume of a ball of particles.
pub const LEVEL: f32 = 0.6;
/// Rounds of smoothing on a grid of one cell a spacing; four times as
/// many when the cells are half as wide, which smooths as far.
const ROUNDS: usize = 8;
/// Bins along a block's edge; a bin is two spacings wide, the reach of
/// the kernel.
const BINS: usize = 4;
/// Particles in a bin that make it full; a lattice has 8.
const FULL: u32 = 5;
/// The least particles a thread takes.
const GRAIN: usize = 1 << 15;

/// The surface.
#[derive(Clone, Debug, Default)]
pub struct Liquid {
    /// The vertices, about the particles' origin.
    pub points: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    /// Corners seen from outside the liquid anticlockwise.
    pub triangles: Vec<[u32; 3]>,
    /// The vertices before they were smoothed, in spacings, and the
    /// first one of each block that has any: where values are read.
    raw: Vec<[f32; 3]>,
    blocks: Vec<(u32, u32)>,
}

impl Liquid {
    /// The volume it encloses.
    pub fn volume(&self) -> f64 {
        par::map(self.triangles.len(), GRAIN, |r| {
            self.triangles[r]
                .iter()
                .map(|t| {
                    let [a, b, c] = t.map(|i| self.points[i as usize].map(f64::from));
                    a[0] * (b[1] * c[2] - b[2] * c[1])
                        + a[1] * (b[2] * c[0] - b[0] * c[2])
                        + a[2] * (b[0] * c[1] - b[1] * c[0])
                })
                .sum::<f64>()
        })
        .iter()
        .sum::<f64>()
            / 6.0
    }
}

/// A plane through the liquid.
#[derive(Clone, Debug, Default)]
pub struct Section {
    pub points: Vec<[f32; 3]>,
    pub values: Vec<f32>,
    pub triangles: Vec<[u32; 3]>,
}

/// The particles sorted into the bins of the blocks.
#[derive(Debug)]
pub struct Grid {
    spacing: f64,
    /// The blocks' places, sorted, and where to find each.
    blocks: Vec<[i32; 3]>,
    find: HashMap<[i32; 3], u32>,
    /// Bin `b` of block `k` holds `starts[k * 64 + b]..starts[k * 64 + b + 1]`.
    starts: Vec<u32>,
    /// Places in spacings from the grid's origin, and the particle each
    /// is.
    at: Vec<[f32; 3]>,
    of: Vec<u32>,
    /// What each counts (step 2), and `n` at it.
    count: Vec<f32>,
    near: Vec<f32>,
    /// Bins with full neighbours all round.
    deep: Vec<bool>,
}

const PER_BLOCK: usize = BINS * BINS * BINS;

fn bin_of(c: [i32; 3]) -> usize {
    let r = c.map(|x| x.rem_euclid(BINS as i32) as usize);
    (r[2] * BINS + r[1]) * BINS + r[0]
}

fn block_of(c: [i32; 3]) -> [i32; 3] {
    c.map(|x| x.div_euclid(BINS as i32))
}

/// The cubic B-spline of unit spacing.
fn spline(x: f32) -> f32 {
    let x = x.abs();
    if x < 1.0 {
        2.0 / 3.0 + x * x * (0.5 * x - 1.0)
    } else if x < 2.0 {
        let y = 2.0 - x;
        y * y * y / 6.0
    } else {
        0.0
    }
}

/// Values on the nodes of one block, its far faces included. A row along
/// x has room beside the block for the whole width of a particle, so a
/// row of a particle is always added whole, `W` numbers at once.
struct Nodes {
    /// Cells per spacing, nodes along an edge, numbers in a row.
    cells: usize,
    n: usize,
    row: usize,
}

/// Room for the nodes a particle reaches along one axis: 4 spacings of
/// up to 4 cells.
const REACH: usize = 16;

impl Nodes {
    fn new(cells: usize) -> Self {
        let n = 2 * BINS * cells + 1;
        Self {
            cells,
            n,
            row: n + 8 * cells,
        }
    }

    fn len(&self) -> usize {
        self.n * self.n * self.row
    }

    /// Where node `(x, y, z)` is kept.
    fn at(&self, x: usize, y: usize, z: usize) -> usize {
        (z * self.n + y) * self.row + x + 4 * self.cells
    }

    /// Add the particle at `u` (spacings from the block's corner) with
    /// the amounts `q`; `W` is `4 * cells`.
    fn add<const W: usize>(&self, u: [f32; 3], q: [f32; 2], out: &mut [[f32; 2]]) {
        let m = self.cells as f32;
        let mut w = [[0.0f32; W]; 3];
        let mut lo = [0i32; 3];
        for k in 0..3 {
            let a = (u[k] * m).floor() as i32 - 2 * self.cells as i32 + 1;
            lo[k] = a;
            for (i, w) in w[k].iter_mut().enumerate() {
                *w = spline((a + i as i32) as f32 / m - u[k]);
            }
        }
        let start = lo[0] + 4 * self.cells as i32;
        let n = self.n as i32;
        if start < 0 || start as usize + W > self.row {
            return;
        }
        let span = |k: usize| (-lo[k]).max(0)..(n - lo[k]).min(W as i32);
        for z in span(2) {
            for y in span(1) {
                let s = w[2][z as usize] * w[1][y as usize];
                let t = [s * q[0], s * q[1]];
                let row = ((lo[2] + z) * n + lo[1] + y) as usize * self.row + start as usize;
                for (o, w) in out[row..row + W].iter_mut().zip(&w[0]) {
                    o[0] += t[0] * w;
                    o[1] += t[1] * w;
                }
            }
        }
    }

    /// The value at `u` (spacings from the block's corner) between the
    /// nodes.
    fn read(&self, u: [f32; 3], v: &[[f32; 2]]) -> [f32; 2] {
        let mut i = [0usize; 3];
        let mut f = [0.0f32; 3];
        for k in 0..3 {
            let x = (u[k] * self.cells as f32).clamp(0.0, (self.n - 1) as f32);
            i[k] = (x as usize).min(self.n - 2);
            f[k] = x - i[k] as f32;
        }
        let at = self.at(i[0], i[1], i[2]);
        let (y, z) = (self.row, self.row * self.n);
        let mix =
            |a: [f32; 2], b: [f32; 2], t: f32| [a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])];
        let row = |o: usize| mix(v[at + o], v[at + o + 1], f[0]);
        mix(
            mix(row(0), row(y), f[1]),
            mix(row(z), row(z + y), f[1]),
            f[2],
        )
    }
}

impl Grid {
    /// Sort the particles of `points` that `keep` names, `spacing` apart
    /// about `[0; 3]`.
    pub fn new(points: &[[f32; 3]], keep: impl Fn(usize) -> bool + Sync, spacing: f64) -> Grid {
        let inv = 1.0 / spacing;
        let place = |p: [f32; 3]| p.map(|x| (f64::from(x) * inv) as f32);
        let cell = |p: [f32; 3]| p.map(|x| (f64::from(x) * inv * 0.5).floor() as i32);
        // The blocks with particles, and those the kernel reaches from
        // them: a particle's neighbours are close by, so a block just
        // marked is remembered.
        let marked = par::map(points.len(), GRAIN, |r| {
            let mut set: HashMap<[i32; 3], u64> = HashMap::new();
            let mut last = ([i32::MAX; 3], 0u64);
            for i in r {
                if !keep(i) || !points[i].iter().all(|x| x.is_finite()) {
                    continue;
                }
                let c = cell(points[i]);
                let (b, bit) = (block_of(c), 1u64 << bin_of(c));
                if last.0 != b {
                    if last.1 != 0 {
                        *set.entry(last.0).or_default() |= last.1;
                    }
                    last = (b, 0);
                }
                last.1 |= bit;
            }
            if last.1 != 0 {
                *set.entry(last.0).or_default() |= last.1;
            }
            set
        });
        let mut bins: HashMap<[i32; 3], u64> = HashMap::new();
        for set in marked {
            for (b, bits) in set {
                *bins.entry(b).or_default() |= bits;
            }
        }
        let mut blocks: Vec<[i32; 3]> = Vec::with_capacity(2 * bins.len());
        for (b, bits) in &bins {
            blocks.push(*b);
            for (d, reach) in halo() {
                if bits & reach != 0 {
                    blocks.push([b[0] + d[0], b[1] + d[1], b[2] + d[2]]);
                }
            }
        }
        blocks.sort_unstable_by_key(|b| [b[2], b[1], b[0]]);
        blocks.dedup();
        let find: HashMap<[i32; 3], u32> = blocks
            .iter()
            .enumerate()
            .map(|(i, b)| (*b, i as u32))
            .collect();
        // Sort by counting.
        let slots: Vec<Vec<(u32, u32)>> = par::map(points.len(), GRAIN, |r| {
            let mut out = Vec::with_capacity(r.len());
            let mut last = ([i32::MAX; 3], 0u32);
            for i in r {
                if !keep(i) || !points[i].iter().all(|x| x.is_finite()) {
                    continue;
                }
                let c = cell(points[i]);
                let b = block_of(c);
                if last.0 != b {
                    last = (b, find.get(&b).copied().unwrap_or(0));
                }
                out.push((last.1 * PER_BLOCK as u32 + bin_of(c) as u32, i as u32));
            }
            out
        });
        let mut starts = vec![0u32; blocks.len() * PER_BLOCK + 1];
        for (s, _) in slots.iter().flatten() {
            starts[*s as usize + 1] += 1;
        }
        for i in 1..starts.len() {
            starts[i] += starts[i - 1];
        }
        let total = starts[starts.len() - 1] as usize;
        let mut next = starts.clone();
        let mut of = vec![0u32; total];
        for (s, i) in slots.iter().flatten() {
            let n = &mut next[*s as usize];
            of[*n as usize] = *i;
            *n += 1;
        }
        drop(slots);
        let at = par::collect(total, GRAIN, |r| {
            of[r].iter().map(|&i| place(points[i as usize])).collect()
        });
        let mut g = Grid {
            spacing,
            blocks,
            find,
            starts,
            at,
            of,
            count: vec![1.0; total],
            near: vec![1.0; total],
            deep: Vec::new(),
        };
        let full = |k: usize, b: usize| {
            let i = k * PER_BLOCK + b;
            g.starts[i + 1] - g.starts[i] >= FULL
        };
        g.deep = par::collect(g.blocks.len(), 16, |r| {
            let mut out = Vec::with_capacity(r.len() * PER_BLOCK);
            for k in r {
                let around = g.around(k);
                let all: Vec<bool> = around
                    .iter()
                    .map(|a| a.is_some_and(|(k, b)| full(k, b)))
                    .collect();
                for z in 0..BINS {
                    for y in 0..BINS {
                        for x in 0..BINS {
                            out.push((0..27).all(|d| {
                                let (dx, dy, dz) = (d % 3, d / 3 % 3, d / 9);
                                all[((z + dz) * WIDE + y + dy) * WIDE + x + dx]
                            }));
                        }
                    }
                }
            }
            out
        });
        g
    }

    /// The bins of block `k` and the ring of bins round it, `WIDE` along
    /// an edge.
    fn around(&self, k: usize) -> Vec<Option<(usize, usize)>> {
        let b = self.blocks[k];
        let mut near = [None; 27];
        for (d, slot) in near.iter_mut().enumerate() {
            let d = d as i32;
            let at = [b[0] + d % 3 - 1, b[1] + d / 3 % 3 - 1, b[2] + d / 9 - 1];
            *slot = self.find.get(&at).map(|&x| x as usize);
        }
        let mut out = Vec::with_capacity(WIDE * WIDE * WIDE);
        let split = |x: usize| match x {
            0 => (0, BINS - 1),
            x if x <= BINS => (1, x - 1),
            _ => (2, 0),
        };
        for z in 0..WIDE {
            for y in 0..WIDE {
                for x in 0..WIDE {
                    let ((bx, ix), (by, iy), (bz, iz)) = (split(x), split(y), split(z));
                    out.push(
                        near[(bz * 3 + by) * 3 + bx].map(|k| (k, (iz * BINS + iy) * BINS + ix)),
                    );
                }
            }
        }
        out
    }

    fn bin(&self, k: usize, b: usize) -> Range<usize> {
        let i = k * PER_BLOCK + b;
        self.starts[i] as usize..self.starts[i + 1] as usize
    }

    /// Whether every bin of block `k` is deep inside.
    fn inside(&self, k: usize) -> bool {
        self.deep[k * PER_BLOCK..(k + 1) * PER_BLOCK]
            .iter()
            .all(|d| *d)
    }

    /// The corner of block `k` in spacings.
    fn corner(&self, k: usize) -> [f32; 3] {
        self.blocks[k].map(|x| (x * 2 * BINS as i32) as f32)
    }

    /// The particles that reach a bin of block `k` that is not deep
    /// inside, as ranges.
    fn reaching(&self, k: usize) -> Vec<Range<usize>> {
        let deep = &self.deep[k * PER_BLOCK..(k + 1) * PER_BLOCK];
        let mut want = [false; WIDE * WIDE * WIDE];
        for (b, _) in deep.iter().enumerate().filter(|(_, d)| !**d) {
            let at = [b % BINS, b / BINS % BINS, b / BINS / BINS];
            for d in 0..27 {
                let (x, y, z) = (at[0] + d % 3, at[1] + d / 3 % 3, at[2] + d / 9);
                want[(z * WIDE + y) * WIDE + x] = true;
            }
        }
        self.around(k)
            .into_iter()
            .zip(want)
            .filter(|(_, want)| *want)
            .filter_map(|(a, _)| a.map(|(k, b)| self.bin(k, b)))
            .filter(|r| !r.is_empty())
            .collect()
    }

    /// Weigh the particles of `from` on the nodes of block `k`, each with
    /// the amounts `q` gives.
    fn weigh(
        &self,
        k: usize,
        from: &[Range<usize>],
        nodes: &Nodes,
        out: &mut Vec<[f32; 2]>,
        q: impl Fn(usize) -> [f32; 2],
    ) {
        out.clear();
        out.resize(nodes.len(), [0.0; 2]);
        let o = self.corner(k);
        for i in from.iter().cloned().flatten() {
            let p = self.at[i];
            let u = [p[0] - o[0], p[1] - o[1], p[2] - o[2]];
            match nodes.cells {
                1 => nodes.add::<4>(u, q(i), out),
                2 => nodes.add::<8>(u, q(i), out),
                _ => nodes.add::<REACH>(u, q(i), out),
            }
        }
    }

    /// The blocks near the surface with the particles that reach them,
    /// shared out in runs of like work, more runs than threads.
    fn work(&self) -> Vec<Vec<Work>> {
        let near: Vec<Work> = par::collect(self.blocks.len(), 16, |r| {
            r.filter(|&k| !self.inside(k))
                .map(|k| (k, self.reaching(k)))
                .collect()
        });
        let cost = |w: &(usize, Vec<Range<usize>>)| {
            64 + w.1.iter().map(ExactSizeIterator::len).sum::<usize>()
        };
        let share = near.iter().map(cost).sum::<usize>() / par::threads() + 1;
        let mut out: Vec<Vec<_>> = Vec::new();
        let mut room = 0;
        for w in near {
            let c = cost(&w);
            if room < c && out.len() < par::threads() {
                out.push(Vec::new());
                room = share.max(c);
            }
            room = room.saturating_sub(c);
            if let Some(last) = out.last_mut() {
                last.push(w);
            }
        }
        out
    }

    /// Step 1 and 2: `n` at each particle that is not deep inside.
    fn normalize(&mut self, nodes: &Nodes, work: &[Vec<Work>]) {
        let found = par::each(work.iter().collect(), |w| {
            let mut v = Vec::new();
            let mut out: Vec<(u32, f32)> = Vec::new();
            for (k, from) in w {
                let k = *k;
                if self.bin(k, 0).start == self.bin(k, PER_BLOCK - 1).end {
                    continue;
                }
                self.weigh(k, from, nodes, &mut v, |_| [1.0, 0.0]);
                let o = self.corner(k);
                for b in (0..PER_BLOCK).filter(|b| !self.deep[k * PER_BLOCK + b]) {
                    for i in self.bin(k, b) {
                        let p = self.at[i];
                        let u = [p[0] - o[0], p[1] - o[1], p[2] - o[2]];
                        out.push((i as u32, nodes.read(u, &v)[0]));
                    }
                }
            }
            out
        });
        for (i, n) in found.into_iter().flatten() {
            self.near[i as usize] = n;
            self.count[i as usize] = 1.0 / n.max(0.1);
        }
    }

    /// The surface of the liquid on a grid of `cells` (1, 2 or 4) along a
    /// spacing.
    pub fn surface(&mut self, cells: usize) -> Liquid {
        self.surface_with(cells, LEVEL, ROUNDS * cells * cells)
    }

    /// [`Grid::surface`] with the level and the rounds of smoothing.
    pub fn surface_with(&mut self, cells: usize, level: f32, rounds: usize) -> Liquid {
        let cells = match cells {
            0 | 1 => 1,
            2 => 2,
            _ => 4,
        };
        let nodes = Nodes::new(cells);
        let work = self.work();
        self.normalize(&nodes, &work);
        let g = &*self;
        let cut = par::each(work, |w| {
            let mut v = Vec::new();
            w.into_iter()
                .map(|(k, from)| {
                    g.weigh(k, &from, &nodes, &mut v, |i| {
                        [g.count[i], g.count[i] * g.near[i]]
                    });
                    (k, g.cut(k, &nodes, &v, level))
                })
                .collect::<Vec<_>>()
        });
        let mut parts: Vec<Part> = Vec::new();
        parts.resize_with(g.blocks.len(), Part::default);
        for (k, p) in cut.into_iter().flatten() {
            parts[k] = p;
        }
        let mut first = Vec::with_capacity(parts.len());
        let mut total = 0usize;
        for p in &parts {
            first.push(total as u32);
            total += p.cells.len();
        }
        // The vertex of a cell `d` cells from cell `c` of block `k`.
        let per = 2 * BINS * cells;
        let vertex = |k: usize, c: usize, d: [i32; 3]| -> Option<u32> {
            let mut b = g.blocks[k];
            let mut at = [c % per, c / per % per, c / per / per];
            let mut same = true;
            for a in 0..3 {
                let x = at[a] as i32 + d[a];
                if x < 0 || x >= per as i32 {
                    b[a] += x.signum();
                    same = false;
                }
                at[a] = x.rem_euclid(per as i32) as usize;
            }
            let k = if same { k } else { *g.find.get(&b)? as usize };
            let id = (at[2] * per + at[1]) * per + at[0];
            let i = parts[k].cells.binary_search(&(id as u16)).ok()?;
            Some(first[k] + i as u32)
        };
        let made = par::map(parts.len(), 32, |r| {
            let mut quads = Vec::new();
            let mut ring = Vec::new();
            for k in r {
                let p = &parts[k];
                for (i, &c) in p.cells.iter().enumerate() {
                    let me = first[k] + i as u32;
                    let s = p.signs[i];
                    let c = c as usize;
                    // One quad for each cut edge from the cell's near
                    // corner.
                    for a in 0..3 {
                        let far = s >> (1 << a) & 1;
                        if s & 1 == far {
                            continue;
                        }
                        let (u, w) = ((a + 1) % 3, (a + 2) % 3);
                        let mut du = [0; 3];
                        du[u] = -1;
                        let mut dw = [0; 3];
                        dw[w] = -1;
                        let duw = [du[0] + dw[0], du[1] + dw[1], du[2] + dw[2]];
                        if let (Some(x), Some(y), Some(z)) =
                            (vertex(k, c, du), vertex(k, c, duw), vertex(k, c, dw))
                        {
                            quads.push(if s & 1 == 1 {
                                [me, x, y, z]
                            } else {
                                [me, z, y, x]
                            });
                        }
                    }
                    // The vertices it hangs together with, through the
                    // faces that are cut.
                    let mut to = [me; 6];
                    for (f, mask) in FACES.iter().enumerate() {
                        let on = s & mask;
                        if on != 0 && on != *mask {
                            let mut d = [0; 3];
                            d[f / 2] = if f % 2 == 0 { -1 } else { 1 };
                            to[f] = vertex(k, c, d).unwrap_or(me);
                        }
                    }
                    ring.push(to);
                }
            }
            (quads, ring)
        });
        let mut quads = Vec::with_capacity(total);
        let mut ring = Vec::with_capacity(total);
        for (q, r) in made {
            quads.extend(q);
            ring.extend(r);
        }
        let blocks = parts
            .iter()
            .enumerate()
            .filter(|(_, p)| !p.cells.is_empty())
            .map(|(k, _)| (k as u32, first[k]))
            .collect();
        let mut raw: Vec<[f32; 3]> = Vec::with_capacity(total);
        let mut soft: Vec<f32> = Vec::with_capacity(total);
        for p in parts {
            raw.extend(p.points);
            soft.extend(p.soft);
        }
        let smooth = |mut x: Vec<[f32; 3]>| {
            for _ in 0..rounds {
                x = par::collect(total, GRAIN, |r| {
                    r.map(|i| {
                        let p = x[i];
                        let (mut sum, mut n) = ([0.0f32; 3], 0.0f32);
                        for &j in &ring[i] {
                            if j as usize != i {
                                let q = x[j as usize];
                                for k in 0..3 {
                                    sum[k] += q[k] - p[k];
                                }
                                n += 1.0;
                            }
                        }
                        let t = soft[i] / n.max(1.0);
                        [p[0] + t * sum[0], p[1] + t * sum[1], p[2] + t * sum[2]]
                    })
                    .collect()
                });
            }
            x
        };
        // Smoothing draws a round drop in. What it moved is smoothed too,
        // which leaves the drawing in and not the bumps, and is given
        // back (after Vollmer, Mencl and Müller 1999, "Improved Laplacian
        // smoothing of noisy surface meshes").
        let mut points = smooth(raw.clone());
        let back = smooth(par::collect(total, GRAIN, |r| {
            r.map(|i| std::array::from_fn(|k| raw[i][k] - points[i][k]))
                .collect()
        }));
        for (p, b) in points.iter_mut().zip(back) {
            for k in 0..3 {
                p[k] += b[k];
            }
        }
        let h = self.spacing as f32;
        par::chunks_mut(&mut points, GRAIN, |_, c| {
            for p in c {
                *p = p.map(|x| x * h);
            }
        });
        // Each quad along its shorter diagonal.
        let triangles: Vec<[u32; 3]> = par::collect(quads.len(), GRAIN, |r| {
            let far = |a: u32, b: u32| {
                let (a, b) = (points[a as usize], points[b as usize]);
                (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f32>()
            };
            quads[r]
                .iter()
                .flat_map(|&[a, b, c, d]| {
                    if far(a, c) <= far(b, d) {
                        [[a, b, c], [a, c, d]]
                    } else {
                        [[a, b, d], [b, c, d]]
                    }
                })
                .collect()
        });
        let mut normals = vec![[0.0f32; 3]; total];
        for t in &triangles {
            let [a, b, c] = t.map(|i| points[i as usize]);
            let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
            let n = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            for &i in t {
                for k in 0..3 {
                    normals[i as usize][k] += n[k];
                }
            }
        }
        par::chunks_mut(&mut normals, GRAIN, |_, c| {
            for n in c {
                let l = n.iter().map(|x| x * x).sum::<f32>().sqrt();
                *n = if l > 0.0 {
                    n.map(|x| x / l)
                } else {
                    [0.0, 0.0, 1.0]
                };
            }
        });
        Liquid {
            points,
            normals,
            triangles,
            raw,
            blocks,
        }
    }

    /// The values `value` gives the particles at the vertices of
    /// `surface`, which this grid made: the mean of the particles about
    /// each, weighed as the surface was. `none` marks a particle without
    /// a value, and a vertex with no other about it.
    pub fn values(&self, of: &Liquid, value: &[f32], none: f32) -> Vec<f32> {
        let nodes = Nodes::new(1);
        let parts = par::map(of.blocks.len(), 8, |r| {
            let mut v = Vec::new();
            let mut out = Vec::new();
            for b in r {
                let (k, first) = of.blocks[b];
                let end = of.blocks.get(b + 1).map_or(of.raw.len(), |n| n.1 as usize);
                let k = k as usize;
                self.weigh(k, &self.reaching(k), &nodes, &mut v, |i| {
                    match value[self.of[i] as usize] {
                        x if x >= none => [0.0; 2],
                        x => [self.count[i], self.count[i] * x],
                    }
                });
                let o = self.corner(k);
                out.extend(of.raw[first as usize..end].iter().map(|p| {
                    let [w, x] = nodes.read([p[0] - o[0], p[1] - o[1], p[2] - o[2]], &v);
                    if w > 1e-3 { x / w } else { none }
                }));
            }
            out
        });
        parts.concat()
    }

    /// The liquid cut by the plane `normal · x = at` (`normal` of unit
    /// length, `at` about the particles' origin), with the values of the
    /// particles on it. Call after [`Grid::surface`], which weighs them.
    pub fn section(
        &self,
        normal: [f64; 3],
        at: f64,
        cells: usize,
        value: Option<&[f32]>,
        none: f32,
    ) -> Section {
        let n = normal.map(|x| x as f32);
        let d = (at / self.spacing) as f32;
        let (u, w) = across(n);
        let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        // The kernel is a box of 2 spacings either side.
        let reach = 2.0 * n.iter().map(|x| x.abs()).sum::<f32>();
        let near: Vec<u32> = par::collect(self.at.len(), GRAIN, |r| {
            r.filter(|&i| (dot(n, self.at[i]) - d).abs() < reach)
                .map(|i| i as u32)
                .collect()
        });
        let mut lo = [f32::MAX; 2];
        let mut hi = [f32::MIN; 2];
        for &i in &near {
            let p = self.at[i as usize];
            for (k, a) in [u, w].into_iter().enumerate() {
                lo[k] = lo[k].min(dot(a, p) - 2.0);
                hi[k] = hi[k].max(dot(a, p) + 2.0);
            }
        }
        if near.is_empty() {
            return Section::default();
        }
        // Coarser when the plane is so wide that the grid would not fit.
        let mut m = cells.max(1) as f32;
        let size = |m: f32| [0, 1].map(|k| ((hi[k] - lo[k]) * m).ceil() as usize + 2);
        while size(m)[0].saturating_mul(size(m)[1]) > 1 << 25 {
            m *= 0.5;
        }
        let [nx, ny] = size(m);
        let place = |i: usize, j: usize| -> [f32; 3] {
            let (a, b) = (lo[0] + i as f32 / m, lo[1] + j as f32 / m);
            std::array::from_fn(|k| n[k] * d + u[k] * a + w[k] * b)
        };
        // Rows are shared out; each thread takes the particles that reach
        // its rows.
        let v: Vec<[f32; 3]> = par::collect(ny, 32, |rows| {
            let mut v = vec![[0.0f32; 3]; nx * rows.len()];
            let wide = |a: [f32; 3]| 2.0 * a.iter().map(|x| x.abs()).sum::<f32>();
            let (ru, rw) = (wide(u), wide(w));
            for &i in &near {
                let i = i as usize;
                let p = self.at[i];
                let (a, b) = (dot(u, p) - lo[0], dot(w, p) - lo[1]);
                let from = (((b - rw) * m).ceil().max(0.0) as usize).max(rows.start);
                let to = (((b + rw) * m).floor().max(0.0) as usize + 1).min(rows.end);
                let left = ((a - ru) * m).ceil().max(0.0) as usize;
                let right = (((a + ru) * m).floor().max(0.0) as usize + 1).min(nx);
                let x = value.map_or(none, |v| v[self.of[i] as usize]);
                for j in from..to {
                    for i2 in left..right {
                        let q = place(i2, j);
                        let s = self.count[i]
                            * spline(q[0] - p[0])
                            * spline(q[1] - p[1])
                            * spline(q[2] - p[2]);
                        let o = &mut v[(j - rows.start) * nx + i2];
                        o[0] += s;
                        if x < none {
                            o[1] += s;
                            o[2] += s * x;
                        }
                    }
                }
            }
            v
        });
        // Two triangles a cell, cut where the liquid ends.
        let h = self.spacing as f32;
        let mut out = Section::default();
        let mut on = vec![u32::MAX; nx * ny];
        let mut edge: HashMap<(u32, u32), u32> = HashMap::new();
        let mut push = |q: [f32; 3], v: [f32; 3]| {
            out.points.push(q.map(|x| x * h));
            out.values
                .push(if v[1] > 1e-3 { v[2] / v[1] } else { none });
            (out.points.len() - 1) as u32
        };
        for j in 0..ny - 1 {
            for i in 0..nx - 1 {
                let c = [
                    j * nx + i,
                    j * nx + i + 1,
                    (j + 1) * nx + i + 1,
                    (j + 1) * nx + i,
                ];
                if c.iter().all(|&c| v[c][0] <= LEVEL) {
                    continue;
                }
                for t in [[c[0], c[1], c[2]], [c[0], c[2], c[3]]] {
                    let mut ring = [0u32; 4];
                    let mut len = 0;
                    for k in 0..3 {
                        let (a, b) = (t[k], t[(k + 1) % 3]);
                        let (fa, fb) = (v[a][0], v[b][0]);
                        if fa > LEVEL {
                            if on[a] == u32::MAX {
                                on[a] = push(place(a % nx, a / nx), v[a]);
                            }
                            ring[len] = on[a];
                            len += 1;
                        }
                        if (fa > LEVEL) != (fb > LEVEL) {
                            let key = (a.min(b) as u32, a.max(b) as u32);
                            ring[len] = *edge.entry(key).or_insert_with(|| {
                                let s = (LEVEL - fa) / (fb - fa);
                                let mix = |p: [f32; 3], q: [f32; 3]| {
                                    std::array::from_fn(|k| p[k] + s * (q[k] - p[k]))
                                };
                                push(
                                    mix(place(a % nx, a / nx), place(b % nx, b / nx)),
                                    mix(v[a], v[b]),
                                )
                            });
                            len += 1;
                        }
                    }
                    if len >= 3 {
                        out.triangles.push([ring[0], ring[1], ring[2]]);
                    }
                    if len == 4 {
                        out.triangles.push([ring[0], ring[2], ring[3]]);
                    }
                }
            }
        }
        out
    }

    /// The cut cells of block `k` and a vertex in each: the middle of the
    /// cuts through its edges.
    fn cut(&self, k: usize, nodes: &Nodes, v: &[[f32; 2]], level: f32) -> Part {
        let per = nodes.n - 1;
        let o = self.corner(k);
        let inv = 1.0 / nodes.cells as f32;
        let step = CORNERS.map(|c| (c[2] * nodes.n + c[1]) * nodes.row + c[0]);
        let mut out = Part::default();
        for z in 0..per {
            for y in 0..per {
                let row = nodes.at(0, y, z);
                for x in 0..per {
                    let at = row + x;
                    let c = step.map(|d| v[at + d][0]);
                    let mut s = 0u8;
                    for (i, f) in c.iter().enumerate() {
                        s |= u8::from(*f > level) << i;
                    }
                    if s == 0 || s == 255 {
                        continue;
                    }
                    let bin = |a: usize| a / (2 * nodes.cells);
                    if self.deep[k * PER_BLOCK + (bin(z) * BINS + bin(y)) * BINS + bin(x)] {
                        continue;
                    }
                    let (mut sum, mut cuts) = ([0.0f32; 3], 0.0f32);
                    for (a, b) in EDGES {
                        if (s >> a & 1) != (s >> b & 1) {
                            let t = (level - c[a]) / (c[b] - c[a]);
                            for q in 0..3 {
                                let (p, r) = (CORNERS[a][q] as f32, CORNERS[b][q] as f32);
                                sum[q] += p + t * (r - p);
                            }
                            cuts += 1.0;
                        }
                    }
                    let u = [x, y, z];
                    let p: [f32; 3] = std::array::from_fn(|q| (u[q] as f32 + sum[q] / cuts) * inv);
                    let [sum, near] = nodes.read(p, v);
                    out.cells.push(((z * per + y) * per + x) as u16);
                    out.signs.push(s);
                    out.points.push([p[0] + o[0], p[1] + o[1], p[2] + o[2]]);
                    out.soft.push(softness(near / sum.max(1e-6)));
                }
            }
        }
        out
    }
}

/// Two directions across `n` that make a right-handed set with it.
fn across(n: [f32; 3]) -> ([f32; 3], [f32; 3]) {
    let least = (0..3).fold(0, |m, k| if n[k].abs() < n[m].abs() { k } else { m });
    let mut e = [0.0f32; 3];
    e[least] = 1.0;
    let cross = |a: [f32; 3], b: [f32; 3]| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let u = cross(e, n);
    let l = u.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-12);
    let u = u.map(|x| x / l);
    (u, cross(n, u))
}

/// Bins along the edge of a block with the ring round it.
const WIDE: usize = BINS + 2;

/// How much a vertex is smoothed: nothing at a droplet alone (`n` is
/// 0.3), fully at a flat surface (about 0.65) and inside. Smooth between
/// (Perlin's quintic).
fn softness(near: f32) -> f32 {
    let x = ((near - 0.32) / (0.62 - 0.32)).clamp(0.0, 1.0);
    x * x * x * (x * (6.0 * x - 15.0) + 10.0)
}

/// The cut cells of one block, in order.
#[derive(Default)]
struct Part {
    cells: Vec<u16>,
    signs: Vec<u8>,
    points: Vec<[f32; 3]>,
    soft: Vec<f32>,
}

const CORNERS: [[usize; 3]; 8] = [
    [0, 0, 0],
    [1, 0, 0],
    [0, 1, 0],
    [1, 1, 0],
    [0, 0, 1],
    [1, 0, 1],
    [0, 1, 1],
    [1, 1, 1],
];

const EDGES: [(usize, usize); 12] = [
    (0, 1),
    (2, 3),
    (4, 5),
    (6, 7),
    (0, 2),
    (1, 3),
    (4, 6),
    (5, 7),
    (0, 4),
    (1, 5),
    (2, 6),
    (3, 7),
];

/// The corners of the faces: near and far along x, y and z.
const FACES: [u8; 6] = [
    0b0101_0101,
    0b1010_1010,
    0b0011_0011,
    0b1100_1100,
    0b0000_1111,
    0b1111_0000,
];

/// The 26 blocks round one, and the bins from which the kernel reaches
/// each.
fn halo() -> Vec<([i32; 3], u64)> {
    let mut out = Vec::with_capacity(26);
    for d in 0..27i32 {
        let d = [d % 3 - 1, d / 3 % 3 - 1, d / 9 - 1];
        if d == [0; 3] {
            continue;
        }
        let mut bits = 0u64;
        for b in 0..PER_BLOCK {
            let at = [b % BINS, b / BINS % BINS, b / BINS / BINS];
            let touches = (0..3).all(|k| match d[k] {
                -1 => at[k] == 0,
                1 => at[k] == BINS - 1,
                _ => true,
            });
            if touches {
                bits |= 1 << b;
            }
        }
        out.push((d, bits));
    }
    out
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    const NONE: f32 = f32::MAX;

    /// A ball of radius 1 about `at`, particles `d` apart and up to a
    /// fifth of that off their places (a fixed made-up disorder).
    fn ball(d: f32, at: [f32; 3]) -> Vec<[f32; 3]> {
        let m = (1.0 / d) as i32 + 1;
        let mut seed = 7u32;
        let mut off = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            ((seed >> 16) as f32 / 65_536.0 - 0.5) * 0.4 * d
        };
        let mut out = Vec::new();
        for z in -m..=m {
            for y in -m..=m {
                for x in -m..=m {
                    let p = [x, y, z].map(|x| x as f32 * d);
                    if p.iter().map(|x| x * x).sum::<f32>() < 1.0 {
                        out.push(std::array::from_fn(|k| at[k] + p[k] + off()));
                    }
                }
            }
        }
        out
    }

    /// Every edge has one triangle on each side, turned the same way.
    fn closed(t: &[[u32; 3]]) -> bool {
        let mut edges: HashMap<(u32, u32), i32> = HashMap::new();
        for t in t {
            for k in 0..3 {
                *edges.entry((t[k], t[(k + 1) % 3])).or_default() += 1;
            }
        }
        edges
            .iter()
            .all(|((a, b), n)| edges.get(&(*b, *a)) == Some(n))
    }

    /// Invariant: the surface of a ball of particles is closed, faces
    /// outward, is a sphere to a sixth of a spacing (rms) and holds the
    /// particles' volume to 3 %, at every detail, also across blocks at
    /// negative places. Breaks if blocks are stitched wrongly, the level
    /// is off, or the smoothing shrinks it; the pictures cannot tell a
    /// percent.
    #[test]
    fn a_ball_keeps_its_volume() {
        let d = 0.08f32;
        let at = [-3.0, 0.1, 5.0];
        let p = ball(d, at);
        let volume = p.len() as f64 * f64::from(d).powi(3);
        for cells in [1, 2, 4] {
            let l = Grid::new(&p, |_| true, f64::from(d)).surface(cells);
            assert!(closed(&l.triangles), "{cells}");
            let ratio = l.volume() / volume;
            assert!((ratio - 1.0).abs() < 0.03, "{cells}: {ratio}");
            let r: Vec<f32> = l
                .points
                .iter()
                .map(|p| (0..3).map(|k| (p[k] - at[k]).powi(2)).sum::<f32>().sqrt())
                .collect();
            let mean = r.iter().sum::<f32>() / r.len() as f32;
            let rms = (r.iter().map(|r| (r - mean).powi(2)).sum::<f32>() / r.len() as f32).sqrt();
            assert!(rms < d / 6.0, "{cells}: {}", rms / d);
            for (p, n) in l.points.iter().zip(&l.normals) {
                assert!((0..3).map(|k| (p[k] - at[k]) * n[k]).sum::<f32>() > 0.9);
            }
        }
    }

    /// Invariant: a particle alone is a closed drop of a third to all of
    /// its volume, not nothing, and particles left out leave none. Breaks if
    /// the count of neighbours stopped being divided out or the
    /// smoothing took the drops.
    #[test]
    fn a_droplet_does_not_vanish() {
        let p = [[0.0; 3], [100.0, 0.0, 0.0], [f32::NAN, 0.0, 0.0]];
        let l = Grid::new(&p, |i| i != 1, 1.0).surface(2);
        assert!(closed(&l.triangles));
        let v = l.volume();
        assert!(v > 0.3 && v < 1.0, "{v}");
        assert!(l.points.iter().all(|p| p[0] < 2.0));
        let l = Grid::new(&p, |_| false, 1.0).surface(2);
        assert!(l.points.is_empty() && l.triangles.is_empty());
    }

    /// Invariant: values on the surface and the section are means of the
    /// particles near: a uniform field stays uniform, a linear one is
    /// right inside to half a spacing, a particle without a
    /// value is passed over; the section covers the disc where the plane
    /// cuts the ball. Breaks if the weights of the values and of the
    /// surface came apart.
    #[test]
    fn values_and_the_section() {
        let d = 0.08f32;
        let p = ball(d, [0.0; 3]);
        let mut g = Grid::new(&p, |_| true, f64::from(d));
        let l = g.surface(2);
        let mut same = vec![4.0f32; p.len()];
        same[5] = NONE;
        assert!(
            g.values(&l, &same, NONE)
                .iter()
                .all(|v| (v - 4.0).abs() < 1e-4)
        );
        assert!(
            g.values(&l, &vec![NONE; p.len()], NONE)
                .iter()
                .all(|v| *v == NONE)
        );
        let x: Vec<f32> = p.iter().map(|p| p[0] + 2.0 * p[1]).collect();
        let s = g.section([0.6, 0.0, 0.8], 0.3, 2, Some(&x), NONE);
        let mut area = 0.0;
        for t in &s.triangles {
            let [a, b, c] = t.map(|i| s.points[i as usize]);
            let u: [f32; 3] = std::array::from_fn(|k| b[k] - a[k]);
            let v: [f32; 3] = std::array::from_fn(|k| c[k] - a[k]);
            area += 0.5 * (0.6 * (u[1] * v[2] - u[2] * v[1]) + 0.8 * (u[0] * v[1] - u[1] * v[0]));
        }
        let disc = std::f32::consts::PI * 0.91;
        assert!((area / disc - 1.0).abs() < 0.03, "{}", area / disc);
        for (q, v) in s.points.iter().zip(&s.values) {
            assert!((0.6 * q[0] + 0.8 * q[2] - 0.3).abs() < 1e-5);
            if q.iter().map(|x| x * x).sum::<f32>().sqrt() < 1.0 - 3.0 * d {
                assert!((v - q[0] - 2.0 * q[1]).abs() < 0.5 * d, "{v} at {q:?}");
            }
        }
    }

    /// Invariant: the surface is the same on one thread as on several.
    /// Breaks if a vertex's number depended on how the blocks are shared
    /// out.
    #[test]
    fn threads_agree() {
        let p = ball(0.1, [0.0; 3]);
        let on = |n| par::with_threads(n, || Grid::new(&p, |_| true, 0.1).surface(2));
        let (a, b) = (on(1), on(3));
        assert_eq!((a.points, a.triangles), (b.points, b.triangles));
    }
}
