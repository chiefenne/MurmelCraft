//! The liquid cut by a plane, with the values of the particles on it.

use super::lattice::spline;
use super::level::logistic;
use super::{Grid, Section};
use crate::fasthash::FastMap;
use crate::par;

/// Particles a thread takes at least.
const GRAIN: usize = 1 << 15;

impl Grid {
    /// The liquid cut by the plane `normal · x = at` (`normal` of unit
    /// length, `at` about the particles' origin), with the values of the
    /// particles on it: the same liquid as the surface, cut where its
    /// level says.
    pub fn section(&self, normal: [f64; 3], at: f64, value: Option<&[f32]>, none: f32) -> Section {
        let n = normal.map(|x| x as f32);
        let l = &self.lattice;
        let d = (at / l.step) as f32;
        let (u, w) = across(n);
        let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        // The kernel is a box of 2 sizes either side.
        let wide = |a: [f32; 3]| 2.0 * a.iter().map(|x| x.abs()).sum::<f32>();
        let reach = wide(n);
        let near: Vec<u32> = par::collect(l.at.len(), GRAIN, |r| {
            r.filter(|&i| (dot(n, l.at[i]) - d).abs() < reach * l.size[i])
                .map(|i| i as u32)
                .collect()
        });
        let mut lo = [f32::MAX; 2];
        let mut hi = [f32::MIN; 2];
        for &i in &near {
            let (p, size) = (l.at[i as usize], l.size[i as usize]);
            for (k, a) in [u, w].into_iter().enumerate() {
                lo[k] = lo[k].min(dot(a, p) - 2.0 * size);
                hi[k] = hi[k].max(dot(a, p) + 2.0 * size);
            }
        }
        if near.is_empty() {
            return Section::default();
        }
        // Coarser when the plane is so wide that the grid would not fit.
        let mut m = if l.cells == 1 { 2.0f32 } else { 1.0 };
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
            let mut v = vec![[0.0f32; 4]; nx * rows.len()];
            for &i in &near {
                let i = i as usize;
                let (p, size) = (l.at[i], l.size[i]);
                let (ru, rw) = (wide(u) * size, wide(w) * size);
                let amount = l.volume[i] / (size * size * size);
                let (a, b) = (dot(u, p) - lo[0], dot(w, p) - lo[1]);
                let from = (((b - rw) * m).ceil().max(0.0) as usize).max(rows.start);
                let to = (((b + rw) * m).floor().max(0.0) as usize + 1).min(rows.end);
                let left = ((a - ru) * m).ceil().max(0.0) as usize;
                let right = (((a + ru) * m).floor().max(0.0) as usize + 1).min(nx);
                let x = value.map_or(none, |v| v[l.of[i] as usize]);
                for j in from..to {
                    for i2 in left..right {
                        let q = place(i2, j);
                        let s = amount
                            * spline((q[0] - p[0]) / size)
                            * spline((q[1] - p[1]) / size)
                            * spline((q[2] - p[2]) / size);
                        let o = &mut v[(j - rows.start) * nx + i2];
                        o[0] += s;
                        o[1] += s * self.level[i];
                        if x < none {
                            o[2] += s;
                            o[3] += s * x;
                        }
                    }
                }
            }
            // above zero in the liquid
            v.into_iter()
                .map(|[v, l, a, x]| {
                    let level = if v > 1e-6 { l / v } else { 0.0 };
                    [v - logistic(level), a, x]
                })
                .collect()
        });
        // Two triangles a cell, cut where the liquid ends.
        let h = l.step as f32;
        let mut out = Section::default();
        let mut on = vec![u32::MAX; nx * ny];
        let mut edge: FastMap<(u32, u32), u32> = FastMap::default();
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
                if c.iter().all(|&c| v[c][0] <= 0.0) {
                    continue;
                }
                for t in [[c[0], c[1], c[2]], [c[0], c[2], c[3]]] {
                    let mut ring = [0u32; 4];
                    let mut len = 0;
                    for k in 0..3 {
                        let (a, b) = (t[k], t[(k + 1) % 3]);
                        let (fa, fb) = (v[a][0], v[b][0]);
                        if fa > 0.0 {
                            if on[a] == u32::MAX {
                                on[a] = push(place(a % nx, a / nx), v[a]);
                            }
                            ring[len] = on[a];
                            len += 1;
                        }
                        if (fa > 0.0) != (fb > 0.0) {
                            let key = (a.min(b) as u32, a.max(b) as u32);
                            ring[len] = *edge.entry(key).or_insert_with(|| {
                                let s = fa / (fa - fb);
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
