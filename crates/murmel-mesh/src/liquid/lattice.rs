//! The particles laid out on a lattice that exists only near the liquid's
//! surface: blocks of points, each point with the liquid about it.

use std::ops::Range;

use crate::fasthash::FastMap;
use crate::par;

/// Points along the edge of a block, and in a block.
pub(super) const EDGE: usize = 8;
pub(super) const POINTS: usize = EDGE * EDGE * EDGE;
/// A block with one more layer of points on each side.
const WIDE: usize = EDGE + 2;
pub(super) const PADDED: usize = WIDE * WIDE * WIDE;
/// The most a particle is larger than the lattice's size; larger ones
/// make the lattice coarser.
const RATIO: f32 = 4.0;
/// The particles a thread takes at least.
const GRAIN: usize = 1 << 14;
/// No block, no vertex.
pub(super) const NONE: u32 = u32::MAX;

/// The cubic B-spline of unit spacing.
pub(super) fn spline(x: f32) -> f32 {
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

pub(super) fn block_of(c: [i32; 3]) -> [i32; 3] {
    c.map(|x| x.div_euclid(EDGE as i32))
}

/// What lies at a place of the lattice: a block with points, a block
/// deep inside the liquid (numbered), or nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum At {
    Block(u32),
    Inside(u32),
    Dry,
}

/// The particles of one block, as a range of all, and the blocks they
/// reach, from the first to the last.
#[derive(Debug)]
struct Home {
    range: Range<u32>,
    low: [i32; 3],
    high: [i32; 3],
}

/// The weights of a particle along one axis: at `low`, `low + 1`, ….
#[derive(Clone, Copy)]
pub(super) struct Axis<'a> {
    pub low: i32,
    pub w: &'a [f32],
}

/// Room for the weights along one axis: 4 sizes of up to [`RATIO`] times
/// 4 points, and both ends.
pub(super) const ROOM: usize = 4 * 4 * RATIO as usize + 2;

/// The weights along one axis of a particle at `x` that is `size` wide.
/// They add up to one, so a particle's volume is on the lattice whole.
fn weigh(x: f32, size: f32, out: &mut [f32; ROOM]) -> (i32, usize) {
    let low = (x - 2.0 * size).ceil() as i32;
    let high = (x + 2.0 * size).floor() as i32;
    let n = ((high - low + 1).max(1) as usize).min(ROOM);
    let mut sum = 0.0;
    for (i, w) in out[..n].iter_mut().enumerate() {
        *w = spline(((low - x.floor() as i32) as f32 + i as f32 - (x - x.floor())) / size);
        sum += *w;
    }
    if sum > 0.0 {
        out[..n].iter_mut().for_each(|w| *w /= sum);
    } else {
        out[0] = 1.0;
    }
    (low, n)
}

/// Call `f` for every row along x of a particle's weights that lies in
/// the cube of `n` points along an edge at `corner`: the row's first
/// point, the weights along it, and the factor of them all.
#[inline(always)]
pub(super) fn rows(
    a: [Axis; 3],
    corner: [i32; 3],
    n: usize,
    mut f: impl FnMut(usize, &[f32], f32),
) {
    let mut r = [(0, 0, 0); 3];
    for k in 0..3 {
        let low = a[k].low - corner[k];
        r[k] = (low.max(0), (low + a[k].w.len() as i32).min(n as i32), low);
        if r[k].0 >= r[k].1 {
            return;
        }
    }
    let [(x0, x1, xl), (y0, y1, yl), (z0, z1, zl)] = r;
    let along = &a[0].w[(x0 - xl) as usize..(x1 - xl) as usize];
    for z in z0..z1 {
        let wz = a[2].w[(z - zl) as usize];
        for y in y0..y1 {
            let at = (z as usize * n + y as usize) * n + x0 as usize;
            f(at, along, wz * a[1].w[(y - yl) as usize]);
        }
    }
}

/// The particles and the blocks of the lattice about them. Lengths are in
/// steps of the lattice, `step` metres each.
#[derive(Debug)]
pub(super) struct Lattice {
    pub step: f64,
    /// Steps along the smallest particle size.
    pub cells: usize,
    /// The particles in the order of the blocks they lie in, and which
    /// one of the file each is; then those alone.
    pub of: Vec<u32>,
    pub at: Vec<[f32; 3]>,
    pub volume: Vec<f32>,
    /// How wide each one's weights are: the edge of a cube of its volume,
    /// no less than a step.
    pub size: Vec<f32>,
    /// From here on the particles are alone: no other near enough to
    /// touch. They are drops by themselves and not on the lattice.
    pub alone: usize,
    homes: Vec<Home>,
    pub blocks: Vec<[i32; 3]>,
    /// The homes whose particles may reach each block.
    from: Vec<Vec<u32>>,
    pub find: FastMap<[i32; 3], u32>,
    pub inside: FastMap<[i32; 3], u32>,
    /// What lies round each block (itself at 13).
    pub around: Vec<[At; 27]>,
    /// The liquid's share at each point.
    pub share: Vec<f32>,
}

impl Lattice {
    /// Lay the particles `of` out, `cells` steps along the smallest.
    /// `None` when that takes more than `most` blocks.
    pub fn new(
        points: &[[f32; 3]],
        of: &[u32],
        volume: impl Fn(usize) -> f32 + Sync,
        cells: usize,
        most: usize,
    ) -> Option<Lattice> {
        let (small, large) = of.iter().fold((f32::MAX, 0.0f32), |(a, b), &i| {
            let v = volume(i as usize);
            (a.min(v), b.max(v))
        });
        let step = if of.is_empty() {
            1.0
        } else {
            f64::from(small.cbrt().max(large.cbrt() / RATIO)) / cells as f64
        };
        let inv = 1.0 / step;
        let place = |i: u32| points[i as usize].map(|x| (f64::from(x) * inv) as f32);
        let keyed = sorted(of.len(), |n| {
            let b = block_of(place(of[n]).map(|x| x.floor() as i32));
            ([b[2], b[1], b[0]], of[n])
        });
        let mut runs: Vec<Range<usize>> = Vec::new();
        for (i, k) in keyed.iter().enumerate() {
            match runs.last_mut() {
                Some(r) if keyed[r.start].0 == k.0 => r.end = i + 1,
                _ => runs.push(i..i + 1),
            }
        }
        let inv3 = inv * inv * inv;
        let sized = |i: u32| {
            let v = (f64::from(volume(i as usize)) * inv3) as f32;
            (v, v.cbrt().max(1.0))
        };
        let alone = lonely(&keyed, &runs, |i| (place(i), sized(i).1), cells);
        let mut order: Vec<u32> = Vec::with_capacity(keyed.len());
        let mut ranges: Vec<Range<u32>> = Vec::with_capacity(runs.len());
        for r in runs {
            let from = order.len() as u32;
            order.extend(
                r.filter(|&i| !alone.get(i).is_some_and(|a| *a))
                    .map(|i| keyed[i].1),
            );
            if order.len() as u32 > from {
                ranges.push(from..order.len() as u32);
            }
        }
        let kept = order.len();
        order.extend(
            keyed
                .iter()
                .zip(&alone)
                .filter(|(_, a)| **a)
                .map(|(k, _)| k.1),
        );
        drop(keyed);
        let at: Vec<[f32; 3]> = par::collect(order.len(), GRAIN, |r| {
            order[r].iter().map(|&i| place(i)).collect()
        });
        let (volume, size): (Vec<f32>, Vec<f32>) = order.iter().map(|&i| sized(i)).unzip();
        let homes: Vec<Home> = par::collect(ranges.len(), 64, |r| {
            r.map(|h| {
                let range = ranges[h].clone();
                let (mut low, mut high) = ([f32::MAX; 3], [f32::MIN; 3]);
                for i in range.start as usize..range.end as usize {
                    for k in 0..3 {
                        low[k] = low[k].min(at[i][k] - 2.0 * size[i]);
                        high[k] = high[k].max(at[i][k] + 2.0 * size[i]);
                    }
                }
                Home {
                    range,
                    low: block_of(low.map(|x| x.ceil() as i32)),
                    high: block_of(high.map(|x| x.floor() as i32)),
                }
            })
            .collect()
        });
        let inside = deep(&at[..kept], &volume, &size);
        let mut find: FastMap<[i32; 3], u32> = FastMap::default();
        let mut blocks: Vec<[i32; 3]> = Vec::new();
        let mut from: Vec<Vec<u32>> = Vec::new();
        for (n, h) in homes.iter().enumerate() {
            for c in cube(h.low, h.high) {
                if inside.contains_key(&c) {
                    continue;
                }
                let k = *find.entry(c).or_insert_with(|| {
                    blocks.push(c);
                    from.push(Vec::new());
                    blocks.len() as u32 - 1
                });
                from[k as usize].push(n as u32);
            }
            if blocks.len() > most {
                return None;
            }
        }
        let around = par::collect(blocks.len(), 64, |r| {
            r.map(|k| {
                std::array::from_fn(|d| {
                    let d = [d % 3, d / 3 % 3, d / 9];
                    let c: [i32; 3] = std::array::from_fn(|i| blocks[k][i] + d[i] as i32 - 1);
                    match (find.get(&c), inside.get(&c)) {
                        (Some(&k), _) => At::Block(k),
                        (None, Some(&i)) => At::Inside(i),
                        _ => At::Dry,
                    }
                })
            })
            .collect()
        });
        let mut l = Lattice {
            step,
            cells,
            of: order,
            at,
            volume,
            size,
            alone: kept,
            homes,
            blocks,
            from,
            find,
            inside,
            around,
            share: Vec::new(),
        };
        l.share = l.laid_out();
        Some(l)
    }

    /// The first point of block `k`.
    pub fn corner(&self, k: usize) -> [i32; 3] {
        self.blocks[k].map(|x| x * EDGE as i32)
    }

    pub fn place(&self, b: [i32; 3]) -> At {
        match self.find.get(&b) {
            Some(&k) => At::Block(k),
            None => self.inside.get(&b).map_or(At::Dry, |&i| At::Inside(i)),
        }
    }

    /// Give `f` the weights of particle `i` along the three axes.
    #[inline(always)]
    pub fn weights<R>(&self, i: usize, f: impl FnOnce([Axis; 3]) -> R) -> R {
        let mut w = [[0.0f32; ROOM]; 3];
        let mut ends = [(0, 0); 3];
        for k in 0..3 {
            ends[k] = weigh(self.at[i][k], self.size[i], &mut w[k]);
        }
        f(std::array::from_fn(|k| Axis {
            low: ends[k].0,
            w: &w[k][..ends[k].1],
        }))
    }

    /// The particles that reach the cube of `n` points at block `k`'s
    /// corner.
    pub fn reaching(&self, k: usize, n: usize) -> impl Iterator<Item = usize> + '_ {
        let low = self.corner(k).map(|x| x as f32);
        let high = low.map(|x| x + n as f32 - 1.0);
        self.from[k]
            .iter()
            .flat_map(|&h| {
                let r = &self.homes[h as usize].range;
                r.start as usize..r.end as usize
            })
            .filter(move |&i| {
                let (p, w) = (self.at[i], 2.0 * self.size[i]);
                (0..3).all(|d| p[d] + w > low[d] && p[d] - w < high[d])
            })
    }

    /// The blocks particle `i` reaches that have points.
    pub fn reached(&self, i: usize) -> impl Iterator<Item = u32> + '_ {
        let w = 2.0 * self.size[i];
        let low = block_of(self.at[i].map(|x| (x - w).ceil() as i32));
        let high = block_of(self.at[i].map(|x| (x + w).floor() as i32));
        cube(low, high).filter_map(|c| self.find.get(&c).copied())
    }

    /// Every particle's volume on the points about it.
    fn laid_out(&self) -> Vec<f32> {
        let mut out = vec![0.0f32; self.blocks.len() * POINTS];
        let mut each: Vec<&mut [f32]> = out.chunks_mut(POINTS).collect();
        par::chunks_mut(&mut each, 4, |first, part| {
            for (k, s) in part.iter_mut().enumerate().map(|(n, s)| (first + n, s)) {
                let corner = self.corner(k);
                for i in self.reaching(k, EDGE) {
                    let v = self.volume[i];
                    self.weights(i, |a| {
                        rows(a, corner, EDGE, |at, w, f| {
                            let f = f * v;
                            for (o, w) in s[at..at + w.len()].iter_mut().zip(w) {
                                *o += f * w;
                            }
                        });
                    });
                }
            }
        });
        out
    }

    /// The values `x` of block `k` and of the layer of points round it;
    /// 0.5 deep inside the liquid, −0.5 where there is none.
    pub fn padded(&self, k: usize, x: &[f32], out: &mut [f32; PADDED]) {
        let around = &self.around[k];
        for z in 0..WIDE {
            for y in 0..WIDE {
                for x0 in [0, 1, WIDE - 1] {
                    let c = [x0, y, z];
                    let d = c.map(|c| usize::from(c > 0) + usize::from(c > EDGE));
                    let l = c.map(|c| (c + EDGE - 1) % EDGE);
                    let n = if x0 == 1 { EDGE } else { 1 };
                    let to = (z * WIDE + y) * WIDE + x0;
                    let to = &mut out[to..to + n];
                    match around[(d[2] * 3 + d[1]) * 3 + d[0]] {
                        At::Block(b) => {
                            let from = b as usize * POINTS + (l[2] * EDGE + l[1]) * EDGE + l[0];
                            to.copy_from_slice(&x[from..from + n]);
                        }
                        At::Inside(_) => to.fill(0.5),
                        At::Dry => to.fill(-0.5),
                    }
                }
            }
        }
    }
}

/// Where point `(x, y, z)` of a block is in the padded one.
pub(super) fn in_padded(x: usize, y: usize, z: usize) -> usize {
    ((z + 1) * WIDE + y + 1) * WIDE + x + 1
}

/// The steps to the next point along each axis in the padded block.
pub(super) const NEXT: [usize; 3] = [1, WIDE, WIDE * WIDE];

pub(super) fn cube(low: [i32; 3], high: [i32; 3]) -> impl Iterator<Item = [i32; 3]> {
    (low[2]..=high[2]).flat_map(move |z| {
        (low[1]..=high[1]).flat_map(move |y| (low[0]..=high[0]).map(move |x| [x, y, z]))
    })
}

type Keyed = ([i32; 3], u32);

/// `0..n` with the keys of `key`, sorted by them: each thread sorts its
/// own part, then the parts are merged two by two.
fn sorted(n: usize, key: impl Fn(usize) -> Keyed + Sync) -> Vec<Keyed> {
    let mut parts = par::map(n, GRAIN, |r| {
        let mut v: Vec<Keyed> = r.map(&key).collect();
        v.sort_unstable();
        v
    });
    while parts.len() > 1 {
        let mut pairs: Vec<(Vec<Keyed>, Vec<Keyed>)> = Vec::new();
        let mut it = parts.into_iter();
        while let Some(a) = it.next() {
            pairs.push((a, it.next().unwrap_or_default()));
        }
        parts = par::each(pairs, |(a, b)| {
            let mut out = Vec::with_capacity(a.len() + b.len());
            let (mut i, mut j) = (0, 0);
            while i < a.len() && j < b.len() {
                if a[i] <= b[j] {
                    out.push(a[i]);
                    i += 1;
                } else {
                    out.push(b[j]);
                    j += 1;
                }
            }
            out.extend_from_slice(&a[i..]);
            out.extend_from_slice(&b[j..]);
            out
        });
    }
    parts.pop().unwrap_or_default()
}

/// Which of the sorted particles have no other within two sizes: a spray
/// has many, and a block each would fill the memory. Looked for where few
/// are about; one missed goes on the lattice like the others.
fn lonely(
    keyed: &[Keyed],
    runs: &[Range<usize>],
    at: impl Fn(u32) -> ([f32; 3], f32) + Sync,
    cells: usize,
) -> Vec<bool> {
    let few = ((EDGE / cells).pow(3) / 16).max(1);
    let find: FastMap<[i32; 3], u32> = runs
        .iter()
        .enumerate()
        .map(|(n, r)| (keyed[r.start].0, n as u32))
        .collect();
    // How many blocks away another may be: two sizes of the largest.
    let most = keyed.iter().map(|k| at(k.1).1).fold(1.0f32, f32::max);
    let far = (2.0 * most / EDGE as f32).ceil() as i32;
    let found = par::collect(runs.len(), 64, |r| {
        let mut out = Vec::new();
        for run in &runs[r] {
            if run.len() > few {
                continue;
            }
            'next: for i in run.clone() {
                let (p, w) = at(keyed[i].1);
                let b = keyed[run.start].0;
                for c in cube(b.map(|x| x - far), b.map(|x| x + far)) {
                    let Some(&n) = find.get(&c) else { continue };
                    for j in runs[n as usize].clone() {
                        let (q, u) = at(keyed[j].1);
                        let d: f32 = (0..3).map(|k| (p[k] - q[k]).powi(2)).sum();
                        if i != j && d < (w + u).powi(2) {
                            continue 'next;
                        }
                    }
                }
                out.push(i as u32);
            }
        }
        out
    });
    let mut alone = vec![false; keyed.len()];
    found.iter().for_each(|&i| alone[i as usize] = true);
    alone
}

/// The blocks so deep inside the liquid that every point of theirs, and of
/// what the surface needs of the blocks beside them, is full: they and all
/// about them are filled by the cubes of the particles.
fn deep(at: &[[f32; 3]], volume: &[f32], size: &[f32]) -> FastMap<[i32; 3], u32> {
    let edge = EDGE as f32;
    let parts = par::map(at.len(), GRAIN, |r| {
        let mut fill: FastMap<[i32; 3], (f32, f32)> = FastMap::default();
        for i in r {
            let half = 0.5 * volume[i].cbrt();
            let low = at[i].map(|x| ((x - half) / edge).floor() as i32);
            let high = at[i].map(|x| ((x + half) / edge).floor() as i32);
            for c in cube(low, high) {
                let mut part = volume[i] / (8.0 * half * half * half);
                for k in 0..3 {
                    let from = c[k] as f32 * edge;
                    part *= (at[i][k] + half).min(from + edge) - (at[i][k] - half).max(from);
                }
                let e = fill.entry(c).or_default();
                e.0 += part;
                e.1 = e.1.max(2.0 * half);
            }
        }
        fill
    });
    let mut fill: FastMap<[i32; 3], (f32, f32)> = FastMap::default();
    for p in parts {
        if fill.is_empty() {
            fill = p;
            continue;
        }
        for (c, (v, s)) in p {
            let e = fill.entry(c).or_default();
            e.0 += v;
            e.1 = e.1.max(s);
        }
    }
    // (a block of few large particles is filled less evenly than one of
    // many small ones)
    let full = |c: [i32; 3]| {
        fill.get(&c)
            .is_some_and(|(v, s)| v / (edge * edge * edge) > 1.0 - 0.5 * (s / edge).min(1.0))
    };
    let most = size.iter().copied().fold(0.0f32, f32::max);
    let ring = (2.5 * most / edge).ceil() as i32;
    let mut out: Vec<[i32; 3]> = fill
        .keys()
        .copied()
        .filter(|c| cube(c.map(|x| x - ring), c.map(|x| x + ring)).all(full))
        .collect();
    out.sort_unstable();
    out.into_iter()
        .enumerate()
        .map(|(i, c)| (c, i as u32))
        .collect()
}
