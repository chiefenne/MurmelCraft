//! The level that follows the liquid: where the liquid is thin its share
//! never comes near one half, and a surface at one half would drop it. So
//! every particle has a level of its own, moved until the liquid about it
//! has the particle's volume.

use super::lattice::{Axis, EDGE, Lattice, NEXT, PADDED, POINTS, ROOM, in_padded, rows};
use crate::par;

/// A particle is near the surface when it reaches a point with less
/// liquid than this; the others keep the level of one half.
const NEAR: f32 = 0.6;
/// How far a level moves for a volume that is off (on the logarithm of
/// both), at most how far at once, and how much it is evened out with
/// those about it.
const MOVE: f32 = 0.3;
const MOST: f32 = 0.25;
const EVEN: f32 = 0.2;
/// The rounds at most, and the move that ends them.
const ROUNDS: usize = 40;
const CLOSE: f32 = 0.02;
/// Liquid that nowhere within a particle's reach fills the lattice more
/// than this is thinner than two particles: a sheet of one fills it to
/// 0.67, one of two to 0.96, a thread of two by two to 0.92.
const THICK: f32 = 0.85;

pub(super) fn logistic(x: f32) -> f32 {
    1.0 / (1.0 + (-x).exp())
}

/// The level at each particle, as its logit (0 is one half), whether the
/// liquid is thin there, and where the surface is: above zero in the
/// liquid.
pub(super) struct Levels {
    pub level: Vec<f32>,
    pub thin: Vec<bool>,
    pub above: Vec<f32>,
}

/// The weights of the particles near the surface, worked out once.
struct Near {
    of: Vec<u32>,
    /// The first weight of each, and for each axis where it starts and
    /// how many there are.
    at: Vec<u32>,
    low: Vec<[i32; 3]>,
    n: Vec<[u8; 3]>,
    w: Vec<f32>,
    /// The blocks each reaches: `blocks[to[i]..to[i + 1]]`.
    to: Vec<u32>,
    blocks: Vec<u32>,
    /// The most liquid at a point within reach.
    top: Vec<f32>,
    /// The particles of `of` that reach each block.
    from: Vec<Vec<u32>>,
}

impl Near {
    fn of(l: &Lattice) -> Near {
        let near: Vec<bool> = par::collect(l.blocks.len(), 64, |r| {
            r.map(|k| {
                l.share[k * POINTS..(k + 1) * POINTS]
                    .iter()
                    .any(|&v| v < NEAR)
            })
            .collect()
        });
        let parts = par::map(l.alone, 1 << 12, |r| {
            let mut out = Near {
                of: Vec::new(),
                at: Vec::new(),
                low: Vec::new(),
                n: Vec::new(),
                w: Vec::new(),
                to: Vec::new(),
                blocks: Vec::new(),
                top: Vec::new(),
                from: Vec::new(),
            };
            let mut reached: Vec<u32> = Vec::new();
            for i in r {
                reached.clear();
                reached.extend(l.reached(i));
                if !reached.iter().any(|&k| near[k as usize]) {
                    continue;
                }
                l.weights(i, |a| {
                    let (mut least, mut top) = (f32::MAX, 0.0f32);
                    for &k in &reached {
                        let k = k as usize;
                        let s = &l.share[k * POINTS..(k + 1) * POINTS];
                        rows(a, l.corner(k), EDGE, |at, w, _| {
                            for &v in &s[at..at + w.len()] {
                                least = least.min(v);
                                top = top.max(v);
                            }
                        });
                    }
                    if least >= NEAR {
                        return;
                    }
                    out.of.push(i as u32);
                    out.at.push(out.w.len() as u32);
                    out.low.push(a.map(|a| a.low));
                    out.n.push(a.map(|a| a.w.len() as u8));
                    a.iter().for_each(|a| out.w.extend_from_slice(a.w));
                    out.to.push(out.blocks.len() as u32);
                    out.blocks.extend_from_slice(&reached);
                    out.top.push(top);
                });
            }
            out
        });
        let mut parts = parts.into_iter();
        let mut all = parts.next().unwrap_or_else(|| Near {
            of: Vec::new(),
            at: Vec::new(),
            low: Vec::new(),
            n: Vec::new(),
            w: Vec::new(),
            to: Vec::new(),
            blocks: Vec::new(),
            top: Vec::new(),
            from: Vec::new(),
        });
        for p in parts {
            let (w, b) = (all.w.len() as u32, all.blocks.len() as u32);
            all.of.extend(p.of);
            all.at.extend(p.at.iter().map(|x| x + w));
            all.low.extend(p.low);
            all.n.extend(p.n);
            all.w.extend(p.w);
            all.to.extend(p.to.iter().map(|x| x + b));
            all.blocks.extend(p.blocks);
            all.top.extend(p.top);
        }
        all.to.push(all.blocks.len() as u32);
        all.from = vec![Vec::new(); l.blocks.len()];
        for s in 0..all.of.len() {
            for b in all.to[s]..all.to[s + 1] {
                all.from[all.blocks[b as usize] as usize].push(s as u32);
            }
        }
        all
    }

    fn weights(&self, s: usize) -> [Axis<'_>; 3] {
        let n = self.n[s].map(usize::from);
        debug_assert!(n.iter().all(|n| *n <= ROOM));
        let a = self.at[s] as usize;
        let from = [a, a + n[0], a + n[0] + n[1]];
        std::array::from_fn(|k| Axis {
            low: self.low[s][k],
            w: &self.w[from[k]..from[k] + n[k]],
        })
    }

    fn reached(&self, s: usize) -> &[u32] {
        &self.blocks[self.to[s] as usize..self.to[s + 1] as usize]
    }
}

/// `f` for each of the `live` blocks of `x`, shared out.
fn each(x: &mut [f32], live: &[bool], f: impl Fn(usize, &mut [f32]) + Sync) {
    let mut all: Vec<(usize, &mut [f32])> = x
        .chunks_mut(POINTS)
        .enumerate()
        .filter(|(k, _)| live[*k])
        .collect();
    par::chunks_mut(&mut all, 4, |_, c| {
        c.iter_mut().for_each(|(k, s)| f(*k, s));
    });
}

/// The level at the points of the `live` blocks, and where the surface is
/// with it.
fn lay(
    l: &Lattice,
    near: &Near,
    level: &[f32],
    live: &[bool],
    about: &mut [f32],
    above: &mut [f32],
) {
    // The level at each point, the mean of the particles about it.
    each(about, live, |k, s| {
        s.fill(0.0);
        for &p in &near.from[k] {
            let p = p as usize;
            let q = l.volume[near.of[p] as usize] * level[p];
            rows(near.weights(p), l.corner(k), EDGE, |at, w, f| {
                let f = f * q;
                for (o, w) in s[at..at + w.len()].iter_mut().zip(w) {
                    *o += f * w;
                }
            });
        }
        for (o, v) in s.iter_mut().zip(&l.share[k * POINTS..]) {
            *o = if *v > 1e-6 { *o / v } else { 0.0 };
        }
    });
    each(above, live, |k, s| {
        let r = k * POINTS..(k + 1) * POINTS;
        for ((o, v), x) in s.iter_mut().zip(&l.share[r.clone()]).zip(&about[r]) {
            // (never zero: a point on the surface has no side)
            let d = v - logistic(*x);
            *o = if d == 0.0 { -1e-9 } else { d };
        }
    });
}

/// Every particle keeps a point near it in the liquid: on a coarse lattice a thin
/// thread lies between the points, and a level that came out just above
/// them all would drop it. Returns whether all had one.
fn hold(l: &Lattice, near: &Near, level: &mut [f32], above: &[f32]) -> bool {
    let low: Vec<Option<f32>> = par::collect(near.of.len(), 1 << 10, |r| {
        r.map(|p| {
            // (the point where it counts most, the share there, and how
            // much it counts at a point in the liquid)
            let (mut most, mut share, mut wet) = (0.0f32, 0.0f32, 0.0f32);
            for &k in near.reached(p) {
                let k = k as usize;
                rows(near.weights(p), l.corner(k), EDGE, |at, w, f| {
                    for (i, w) in w.iter().enumerate() {
                        let i = k * POINTS + at + i;
                        if f * w > most {
                            (most, share) = (f * w, l.share[i]);
                        }
                        if above[i] > 0.0 {
                            wet = wet.max(f * w);
                        }
                    }
                });
            }
            (wet < 0.3 * most).then(|| {
                let t = (0.7 * share).clamp(0.011, 0.5);
                (t / (1.0 - t)).ln()
            })
        })
        .collect()
    });
    let mut all = true;
    for (x, low) in level.iter_mut().zip(low) {
        if let Some(low) = low {
            *x = (*x - MOST).min(low);
            all = false;
        }
    }
    all
}

pub(super) fn find(l: &Lattice) -> Levels {
    let near = Near::of(l);
    let points = l.blocks.len() * POINTS;
    // To start with, half the most liquid about a particle.
    let mut level: Vec<f32> = near
        .top
        .iter()
        .map(|t| {
            let t = (0.5 * t).clamp(0.02, 0.5);
            (t / (1.0 - t)).ln()
        })
        .collect();
    let mut live = vec![true; l.blocks.len()];
    let mut above = vec![0.0f32; points];
    let mut about = vec![0.0f32; points];
    let mut rate = vec![0.0f32; points];
    let mut todo: Vec<u32> = (0..near.of.len() as u32).collect();
    for round in 0..=ROUNDS {
        lay(l, &near, &level, &live, &mut about, &mut above);
        if round == ROUNDS || todo.is_empty() {
            break;
        }
        // The liquid of each point's box that the surface takes in, for
        // each part of the share there.
        each(&mut rate, &live, |k, s| {
            let mut p = [0.0f32; PADDED];
            l.padded(k, &above, &mut p);
            for z in 0..EDGE {
                for y in 0..EDGE {
                    for x in 0..EDGE {
                        let j = (z * EDGE + y) * EDGE + x;
                        let v = l.share[k * POINTS + j];
                        s[j] = if v > 1e-6 {
                            filled(&p, in_padded(x, y, z)) / v
                        } else {
                            0.0
                        };
                    }
                }
            }
        });
        // What each particle has of it, and the level about it.
        let found: Vec<(f32, f32)> = par::collect(todo.len(), 1 << 9, |r| {
            todo[r]
                .iter()
                .map(|&p| {
                    let p = p as usize;
                    let (mut has, mut mean) = (0.0f32, 0.0f32);
                    for &k in near.reached(p) {
                        let k = k as usize;
                        let r = k * POINTS..(k + 1) * POINTS;
                        let (rate, about) = (&rate[r.clone()], &about[r]);
                        rows(near.weights(p), l.corner(k), EDGE, |at, w, f| {
                            let (mut a, mut b) = (0.0, 0.0);
                            let r = at..at + w.len();
                            for ((x, y), w) in rate[r.clone()].iter().zip(&about[r]).zip(w) {
                                a += x * w;
                                b += y * w;
                            }
                            has += a * f;
                            mean += b * f;
                        });
                    }
                    (has, mean)
                })
                .collect()
        });
        let mut next = vec![false; live.len()];
        for (&p, (has, mean)) in todo.iter().zip(found) {
            let p = p as usize;
            let d = (MOVE * (has + 1e-3).ln()).clamp(-MOST, MOST) + EVEN * (mean - level[p]);
            level[p] = (level[p] + d).clamp(-4.5, 3.0);
            if d.abs() > CLOSE {
                near.reached(p)
                    .iter()
                    .for_each(|&k| next[k as usize] = true);
            }
        }
        live = next;
        // (the particles of a block that still moves go on together)
        todo = (0..near.of.len() as u32)
            .filter(|&p| near.reached(p as usize).iter().any(|&k| live[k as usize]))
            .collect();
    }
    live.fill(true);
    for _ in 0..10 {
        if hold(l, &near, &mut level, &above) {
            break;
        }
        lay(l, &near, &level, &live, &mut about, &mut above);
    }
    let mut out = Levels {
        level: vec![0.0; l.at.len()],
        thin: vec![false; l.at.len()],
        above,
    };
    for (s, &i) in near.of.iter().enumerate() {
        out.level[i as usize] = level[s];
        out.thin[i as usize] = near.top[s] < THICK;
    }
    for i in l.alone..l.at.len() {
        out.level[i] = ALONE;
        out.thin[i] = true;
    }
    out
}

/// The level of a particle alone, where its own share ends at the sphere
/// of its volume: the logit of the spline at 0.62 sizes from its middle.
const ALONE: f32 = -1.53;

/// The part of a point's box that lies above zero, for a function that
/// is linear in it: exactly half at zero, all or nothing at a corner.
#[inline(always)]
fn filled(p: &[f32; PADDED], at: usize) -> f32 {
    let across: f32 = NEXT
        .iter()
        .map(|&n| (p[at + n] - p[at - n]).abs())
        .sum::<f32>();
    (0.5 + p[at] / (0.5 * across).max(1e-6)).clamp(0.0, 1.0)
}
