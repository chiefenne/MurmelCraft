//! The surface itself: naive surface nets on the lattice, one vertex for
//! each loop of the surface through a cell, so that two pieces that share
//! a cell stay two; smoothed, and each piece given the volume of its
//! particles.

use super::lattice::{At, EDGE, Lattice, NEXT, NONE, PADDED, POINTS, block_of, cube, in_padded};
use super::{Facts, Liquid};
use crate::fasthash::FastMap;
use crate::par;

/// The rounds of smoothing where a particle is one cell wide; four times
/// as many when the cells are half as wide, which smooths as far.
const ROUNDS: usize = 6;
/// Larger particles of a run with several sizes have larger bumps, and
/// more rounds: the square of their size, up to this many times as many.
const MOST: usize = 4;
/// More than any particle's size in steps of the lattice.
const NEVER: f32 = 1e9;
/// Corrections of the volume at most, and the error that ends them.
const VOLUME_ROUNDS: usize = 5;
const VOLUME_ERROR: f64 = 1e-3;
/// Vertices, quads a thread takes at least.
const GRAIN: usize = 1 << 13;

/// The edges of a cell: the corner each starts from (bits: along x, y,
/// z) and its axis.
const EDGES: [(usize, usize); 12] = [
    (0, 0),
    (2, 0),
    (4, 0),
    (6, 0),
    (0, 1),
    (1, 1),
    (4, 1),
    (5, 1),
    (0, 2),
    (1, 2),
    (2, 2),
    (3, 2),
];

fn edge(corner: usize, axis: usize) -> usize {
    let (u, w) = ([1, 0, 0][axis], [2, 2, 1][axis]);
    4 * axis + (corner >> u & 1) + 2 * (corner >> w & 1)
}

/// How the surface goes through a cell whose wet corners are the bits of
/// the index: how many loops, and the loop of each edge it cuts.
#[derive(Clone, Copy)]
struct Loops {
    n: u8,
    of: [u8; 12],
}

/// On each face of the cell the surface joins the edges it cuts two by
/// two, where a face is cut four times round the wet corners: liquid that
/// only touches along an edge is not joined.
fn loops() -> Vec<Loops> {
    fn root(up: &[usize; 12], mut i: usize) -> usize {
        while up[i] != i {
            i = up[i];
        }
        i
    }
    (0..256usize)
        .map(|s| {
            let wet = |c: usize| s >> c & 1 == 1;
            let cut = |e: usize| wet(EDGES[e].0) != wet(EDGES[e].0 | 1 << EDGES[e].1);
            let mut up: [usize; 12] = std::array::from_fn(|i| i);
            for face in 0..6 {
                let (a, near) = (face / 2, (face % 2) << (face / 2));
                let (u, w) = ((a + 1) % 3, (a + 2) % 3);
                let (cu, cw) = (near | 1 << u, near | 1 << w);
                // the corners round the face, each with the edge to the next
                let ring = [
                    (near, edge(near, u)),
                    (cu, edge(cu, w)),
                    (cu | cw, edge(cw, u)),
                    (cw, edge(near, w)),
                ];
                let cuts: Vec<usize> = (0..4).filter(|&i| cut(ring[i].1)).collect();
                let mut join = |x: usize, y: usize| {
                    let (x, y) = (root(&up, x), root(&up, y));
                    up[x.max(y)] = x.min(y);
                };
                match cuts.len() {
                    2 => join(ring[cuts[0]].1, ring[cuts[1]].1),
                    4 => (0..4)
                        .filter(|&i| wet(ring[i].0))
                        .for_each(|i| join(ring[i].1, ring[(i + 3) % 4].1)),
                    _ => {}
                }
            }
            let mut out = Loops {
                n: 0,
                of: [u8::MAX; 12],
            };
            for e in (0..12).filter(|&e| cut(e)) {
                let r = root(&up, e);
                if r == e {
                    out.of[e] = out.n;
                    out.n += 1;
                } else {
                    out.of[e] = out.of[r];
                }
            }
            out
        })
        .collect()
}

/// The cells of one block the surface goes through.
#[derive(Default)]
struct Cells {
    /// For each cell its wet corners and its first vertex; empty when the
    /// block has none.
    first: Vec<(u8, u32)>,
    list: Vec<u16>,
    points: Vec<[f32; 3]>,
    /// A wet corner beside each vertex: the cell and its corner.
    wet: Vec<(u16, u8)>,
}

/// The points of the lattice in the liquid that hang together.
struct Pieces {
    up: Vec<u32>,
}

impl Pieces {
    fn root(&mut self, mut i: u32) -> u32 {
        while self.up[i as usize] != i {
            self.up[i as usize] = self.up[self.up[i as usize] as usize];
            i = self.up[i as usize];
        }
        i
    }

    fn join(&mut self, a: usize, b: usize) {
        let (a, b) = (self.root(a as u32), self.root(b as u32));
        self.up[a.max(b) as usize] = a.min(b);
    }

    /// Joined along the edges of the lattice, as the surface is. The
    /// blocks deep inside come after all points.
    fn of(l: &Lattice, above: &[f32]) -> Pieces {
        let points = l.blocks.len() * POINTS;
        let mut p = Pieces {
            up: (0..(points + l.inside.len()) as u32).collect(),
        };
        let steps = [1, EDGE, EDGE * EDGE];
        for (k, around) in l.around.iter().enumerate() {
            for j in 0..POINTS {
                let i = k * POINTS + j;
                if above[i] <= 0.0 {
                    continue;
                }
                let at = [j % EDGE, j / EDGE % EDGE, j / EDGE / EDGE];
                for a in 0..3 {
                    if at[a] + 1 < EDGE {
                        if above[i + steps[a]] > 0.0 {
                            p.join(i, i + steps[a]);
                        }
                        if at[a] > 0 {
                            continue;
                        }
                    }
                    // (the block before only when that is deep inside: it
                    // has no points that look this way)
                    let next = at[a] + 1 == EDGE;
                    let side = if next {
                        13 + [1, 3, 9][a]
                    } else {
                        13 - [1, 3, 9][a]
                    };
                    match around[side] {
                        At::Block(b) if next => {
                            let o = b as usize * POINTS + j - (EDGE - 1) * steps[a];
                            if above[o] > 0.0 {
                                p.join(i, o);
                            }
                        }
                        At::Inside(n) => p.join(i, points + n as usize),
                        _ => {}
                    }
                }
            }
        }
        for (c, &n) in &l.inside {
            for a in 0..3 {
                let mut d = *c;
                d[a] += 1;
                if let Some(&m) = l.inside.get(&d) {
                    p.join(points + n as usize, points + m as usize);
                }
            }
        }
        p
    }
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn square(a: [f32; 3]) -> f32 {
    a[0] * a[0] + a[1] * a[1] + a[2] * a[2]
}

/// The surface where `above` changes its sign, in metres about the
/// particles' origin.
pub(super) fn surface(l: &Lattice, above: &[f32]) -> Liquid {
    let table = loops();
    let blocks = l.blocks.len();
    let cells: Vec<Cells> = par::collect(blocks, 16, |r| {
        let mut p = [0.0f32; PADDED];
        r.map(|k| {
            l.padded(k, above, &mut p);
            cut(&p, l.corner(k), &table)
        })
        .collect()
    });
    let mut first = Vec::with_capacity(blocks + 1);
    let mut total = 0u32;
    for c in &cells {
        first.push(total);
        total += c.points.len() as u32;
    }
    first.push(total);
    let quads: Vec<[u32; 4]> = par::collect(blocks, 16, |r| {
        let mut out = Vec::new();
        for k in r {
            sew(l, &cells, &first, &table, k, &mut out);
        }
        out
    });
    // The piece each vertex belongs to, and the volume of the particles
    // in each.
    let mut pieces = Pieces::of(l, above);
    let points = blocks * POINTS;
    let place = |at: At, p: [usize; 3]| match at {
        At::Block(b) => Some(b as usize * POINTS + (p[2] * EDGE + p[1]) * EDGE + p[0]),
        At::Inside(n) => Some(points + n as usize),
        At::Dry => None,
    };
    let mut number: FastMap<u32, u32> = FastMap::default();
    let mut piece: Vec<u32> = Vec::with_capacity(total as usize);
    for (k, c) in cells.iter().enumerate() {
        for &(j, corner) in &c.wet {
            let j = j as usize;
            let mut p = [j % EDGE, j / EDGE % EDGE, j / EDGE / EDGE];
            let mut side = 13;
            for a in 0..3 {
                p[a] += usize::from(corner >> a & 1);
                if p[a] == EDGE {
                    p[a] = 0;
                    side += [1, 3, 9][a];
                }
            }
            let i = place(l.around[k][side], p).unwrap_or(k * POINTS + j);
            let root = pieces.root(i as u32);
            let n = number.len() as u32;
            piece.push(*number.entry(root).or_insert(n));
        }
    }
    let near: Vec<u32> = par::collect(l.alone, 1 << 12, |r| {
        r.map(|i| {
            let c = l.at[i].map(|x| x.round() as i32);
            let w = l.size[i].ceil() as i32 + 1;
            // the nearest wet point
            for ring in [0, 1, w] {
                let best = cube(c.map(|x| x - ring), c.map(|x| x + ring))
                    .filter_map(|q| {
                        let b = block_of(q);
                        let p = std::array::from_fn(|k| (q[k] - b[k] * EDGE as i32) as usize);
                        let i2 = place(l.place(b), p)?;
                        (i2 >= points || above[i2] > 0.0)
                            .then(|| (square(sub(q.map(|x| x as f32), l.at[i])), i2 as u32))
                    })
                    .min_by(|a, b| a.0.total_cmp(&b.0));
                if let Some((_, i)) = best {
                    return i;
                }
            }
            NONE
        })
        .collect()
    });
    let mut want = vec![0.0f64; number.len()];
    let mut lost = 0.0;
    for (i, &n) in near.iter().enumerate() {
        let v = f64::from(l.volume[i]);
        if n == NONE {
            lost += v;
        } else if let Some(&p) = number.get(&pieces.root(n)) {
            want[p as usize] += v;
        }
    }
    drop((pieces, near));
    let raw: Vec<[f32; 3]> = cells
        .iter()
        .flat_map(|c| c.points.iter().copied())
        .collect();
    drop(cells);
    let blocks: Vec<(u32, u32)> = first
        .windows(2)
        .enumerate()
        .filter(|(_, w)| w[0] < w[1])
        .map(|(k, w)| (k as u32, w[0]))
        .collect();
    let mut m = Mesh::of(raw.clone(), quads, piece, want);
    let least = ROUNDS * l.cells * l.cells;
    let large = l.size[..l.alone].iter().fold(0.0f32, |a, &b| a.max(b));
    let rounds = (large > 1.25 * l.cells as f32).then(|| {
        super::mean(l, &raw, &blocks, NEVER, |i| l.size[i])
            .iter()
            .map(|&s| {
                if s < NEVER {
                    (ROUNDS as f32 * s * s) as usize
                } else {
                    least
                }
            })
            .map(|n| n.clamp(least, MOST * least) as u16)
            .collect::<Vec<u16>>()
    });
    m.smooth(least, rounds.as_deref());
    m.match_volume();
    let step = l.step;
    let cubed = step * step * step;
    let shells = m.shells();
    let mut facts = Facts {
        volume: l.volume.iter().map(|v| f64::from(*v)).sum::<f64>() * cubed,
        drawn: m.volumes().iter().sum::<f64>() * cubed,
        lost: lost * cubed,
        pieces: m.want.len(),
        bubbles: shells - m.want.len().min(shells),
        thin: 0.0,
    };
    let (mut normals, _) = m.normals();
    let mut triangles: Vec<[u32; 3]> = m.triangles();
    let mut at = m.points;
    for i in l.alone..l.at.len() {
        let r = (f64::from(l.volume[i]) * 0.75 / std::f64::consts::PI).cbrt() as f32;
        let v = drop_at(l.at[i], r, &mut at, &mut normals, &mut triangles);
        facts.drawn += f64::from(v) * cubed;
        facts.pieces += 1;
    }
    let s = step as f32;
    par::chunks_mut(&mut at, GRAIN, |_, c| {
        c.iter_mut().for_each(|p| *p = p.map(|x| x * s));
    });
    Liquid {
        points: at,
        normals,
        triangles,
        facts,
        raw,
        blocks,
    }
}

/// The cells of a block the surface goes through and a vertex for each
/// loop in them: the middle of its cuts.
fn cut(p: &[f32; PADDED], corner: [i32; 3], table: &[Loops]) -> Cells {
    let mut out = Cells::default();
    let step: [usize; 8] =
        std::array::from_fn(|c| (0..3).map(|a| (c >> a & 1) * NEXT[a]).sum::<usize>());
    for j in 0..POINTS {
        let at = [j % EDGE, j / EDGE % EDGE, j / EDGE / EDGE];
        let o = in_padded(at[0], at[1], at[2]);
        let c: [f32; 8] = std::array::from_fn(|i| p[o + step[i]]);
        let wet = c
            .iter()
            .enumerate()
            .fold(0usize, |s, (i, v)| s | usize::from(*v > 0.0) << i);
        if wet == 0 || wet == 255 {
            continue;
        }
        if out.first.is_empty() {
            out.first = vec![(0, NONE); POINTS];
        }
        out.first[j] = (wet as u8, out.points.len() as u32);
        out.list.push(j as u16);
        let t = &table[wet];
        for n in 0..t.n {
            let (mut sum, mut cuts, mut inside) = ([0.0f32; 3], 0.0f32, 0);
            for (e, _) in t.of.iter().enumerate().filter(|(_, x)| **x == n) {
                let (from, axis) = EDGES[e];
                let to = from | 1 << axis;
                let x = c[from] / (c[from] - c[to]);
                for (k, s) in sum.iter_mut().enumerate() {
                    *s += (from >> k & 1) as f32 + if k == axis { x } else { 0.0 };
                }
                cuts += 1.0;
                inside = if c[from] > 0.0 { from } else { to };
            }
            out.points.push(std::array::from_fn(|k| {
                (corner[k] + at[k] as i32) as f32 + sum[k] / cuts
            }));
            out.wet.push((j as u16, inside as u8));
        }
    }
    out
}

/// One quad for each cut edge that starts at the first corner of a cell
/// of block `k`: the vertices of the four cells round it, turned to face
/// out of the liquid.
fn sew(
    l: &Lattice,
    cells: &[Cells],
    first: &[u32],
    table: &[Loops],
    k: usize,
    out: &mut Vec<[u32; 4]>,
) {
    for &j in &cells[k].list {
        let j = j as usize;
        let at = [j % EDGE, j / EDGE % EDGE, j / EDGE / EDGE];
        let wet = usize::from(cells[k].first[j].0);
        for a in 0..3 {
            if (wet & 1 == 1) == (wet >> (1 << a) & 1 == 1) {
                continue;
            }
            let (u, w) = ((a + 1) % 3, (a + 2) % 3);
            let vertex = |du: usize, dw: usize| -> Option<u32> {
                let mut p = at;
                let mut side = 13;
                for (axis, d) in [(u, du), (w, dw)] {
                    if p[axis] < d {
                        p[axis] += EDGE;
                        side -= [1, 3, 9][axis];
                    }
                    p[axis] -= d;
                }
                let At::Block(b) = l.around[k][side] else {
                    return None;
                };
                let b = b as usize;
                let &(wet, v) = cells[b].first.get((p[2] * EDGE + p[1]) * EDGE + p[0])?;
                let n = table[usize::from(wet)].of[edge(du << u | dw << w, a)];
                (v != NONE && n != u8::MAX).then(|| first[b] + v + u32::from(n))
            };
            let round = (vertex(0, 0), vertex(1, 0), vertex(1, 1), vertex(0, 1));
            if let (Some(x), Some(y), Some(z), Some(t)) = round {
                out.push(if wet & 1 == 1 {
                    [x, y, z, t]
                } else {
                    [x, t, z, y]
                });
            }
        }
    }
}

/// The surface while it is shaped, in steps of the lattice.
struct Mesh {
    points: Vec<[f32; 3]>,
    quads: Vec<[u32; 4]>,
    /// The quads at each vertex: `at[start[i]..start[i + 1]]`, four times
    /// the quad and its corner.
    start: Vec<u32>,
    at: Vec<u32>,
    piece: Vec<u32>,
    want: Vec<f64>,
}

impl Mesh {
    fn of(points: Vec<[f32; 3]>, quads: Vec<[u32; 4]>, piece: Vec<u32>, want: Vec<f64>) -> Mesh {
        let n = points.len();
        let mut start = vec![0u32; n + 1];
        quads
            .iter()
            .flatten()
            .for_each(|&i| start[i as usize + 1] += 1);
        for i in 0..n {
            start[i + 1] += start[i];
        }
        let mut next = start.clone();
        let mut at = vec![0u32; 4 * quads.len()];
        for (c, &i) in quads.iter().flatten().enumerate() {
            let x = &mut next[i as usize];
            at[*x as usize] = c as u32;
            *x += 1;
        }
        Mesh {
            points,
            quads,
            start,
            at,
            piece,
            want,
        }
    }

    fn corners(&self, i: usize) -> &[u32] {
        &self.at[self.start[i] as usize..self.start[i + 1] as usize]
    }

    /// Even the bumps of the single particles out: the umbrella operator
    /// (Kobbelt et al. 1998). Smoothing draws a round drop in. What it
    /// moved is smoothed too, which leaves the drawing in and not the
    /// bumps, and is given back, twice (after Vollmer, Mencl and Müller
    /// 1999, "Improved Laplacian smoothing of noisy surface meshes").
    ///
    /// `own` gives the vertices rounds of their own, `rounds` at least.
    fn smooth(&mut self, rounds: usize, own: Option<&[u16]>) {
        let n = self.points.len();
        // (the neighbour after it in each quad: every one comes up once)
        let next: Vec<u32> = par::collect(self.at.len(), GRAIN, |r| {
            self.at[r]
                .iter()
                .map(|&c| self.quads[c as usize / 4][(c as usize + 1) % 4])
                .collect()
        });
        let most = own.map_or(rounds, |o| {
            o.iter().fold(rounds, |a, &b| a.max(usize::from(b)))
        });
        let run = |mut x: Vec<[f32; 3]>| {
            for round in 0..most {
                x = par::collect(n, GRAIN, |r| {
                    r.map(|i| {
                        if own.is_some_and(|o| round >= usize::from(o[i])) {
                            return x[i];
                        }
                        let about = &next[self.start[i] as usize..self.start[i + 1] as usize];
                        let mut s = [0.0f32; 3];
                        for &j in about {
                            let q = x[j as usize];
                            (0..3).for_each(|k| s[k] += q[k]);
                        }
                        let t = 0.5 / about.len().max(1) as f32;
                        std::array::from_fn(|k| 0.5 * x[i][k] + t * s[k])
                    })
                    .collect()
                });
            }
            x
        };
        let mut p = run(self.points.clone());
        for _ in 0..2 {
            let back = run(par::collect(n, GRAIN, |r| {
                r.map(|i| sub(self.points[i], p[i])).collect()
            }));
            par::chunks_mut(&mut p, GRAIN, |first, c| {
                for (p, b) in c.iter_mut().zip(&back[first..]) {
                    (0..3).for_each(|k| p[k] += b[k]);
                }
            });
        }
        self.points = p;
    }

    /// The two triangles of a quad, along its shorter diagonal.
    fn halves(&self, q: [u32; 4]) -> [[u32; 3]; 2] {
        let p = q.map(|i| self.points[i as usize]);
        if square(sub(p[0], p[2])) <= square(sub(p[1], p[3])) {
            [[q[0], q[1], q[2]], [q[0], q[2], q[3]]]
        } else {
            [[q[0], q[1], q[3]], [q[1], q[2], q[3]]]
        }
    }

    fn triangles(&self) -> Vec<[u32; 3]> {
        par::collect(self.quads.len(), GRAIN, |r| {
            self.quads[r].iter().flat_map(|&q| self.halves(q)).collect()
        })
    }

    /// The outward normal at each vertex and the area about it.
    fn normals(&self) -> (Vec<[f32; 3]>, Vec<f32>) {
        par::collect(self.points.len(), GRAIN, |r| {
            r.map(|i| {
                let (mut n, mut area) = ([0.0f32; 3], 0.0);
                for &c in self.corners(i) {
                    for t in self.halves(self.quads[c as usize / 4]) {
                        if !t.contains(&(i as u32)) {
                            continue;
                        }
                        let [a, b, c] = t.map(|i| self.points[i as usize]);
                        let x = cross(sub(b, a), sub(c, a));
                        area += square(x).sqrt() / 6.0;
                        (0..3).for_each(|k| n[k] += x[k]);
                    }
                }
                let l = square(n).sqrt();
                let n = if l > 0.0 {
                    n.map(|x| x / l)
                } else {
                    [0.0, 0.0, 1.0]
                };
                (n, area)
            })
            .collect()
        })
        .into_iter()
        .unzip()
    }

    /// The volume each piece encloses, by the divergence theorem.
    fn volumes(&self) -> Vec<f64> {
        // about a vertex of its own, so no digits are lost far away
        let mut about = vec![[0.0f32; 3]; self.want.len()];
        for (p, &k) in self.points.iter().zip(&self.piece).rev() {
            about[k as usize] = *p;
        }
        let parts: Vec<(u32, f64)> = par::collect(self.quads.len(), GRAIN, |r| {
            let mut out: Vec<(u32, f64)> = Vec::new();
            for &q in &self.quads[r] {
                let k = self.piece[q[0] as usize];
                let v: f32 = self
                    .halves(q)
                    .into_iter()
                    .map(|t| {
                        let [a, b, c] = t.map(|i| sub(self.points[i as usize], about[k as usize]));
                        let n = cross(b, c);
                        a[0] * n[0] + a[1] * n[1] + a[2] * n[2]
                    })
                    .sum();
                match out.last_mut() {
                    Some(o) if o.0 == k => o.1 += f64::from(v) / 6.0,
                    _ => out.push((k, f64::from(v) / 6.0)),
                }
            }
            out
        });
        let mut v = vec![0.0f64; self.want.len()];
        parts.iter().for_each(|(k, x)| v[*k as usize] += x);
        v
    }

    /// How many closed shells there are: the pieces' outsides and the
    /// bubbles in them.
    fn shells(&self) -> usize {
        let mut p = Pieces {
            up: (0..self.points.len() as u32).collect(),
        };
        for q in &self.quads {
            p.join(q[0] as usize, q[1] as usize);
            p.join(q[0] as usize, q[2] as usize);
            p.join(q[0] as usize, q[3] as usize);
        }
        (0..self.points.len() as u32)
            .filter(|&i| p.up[i as usize] == i)
            .count()
    }

    /// Move each piece's surface along its normal until the piece has the
    /// volume of its particles.
    fn match_volume(&mut self) {
        for _ in 0..VOLUME_ROUNDS {
            let now = self.volumes();
            if now
                .iter()
                .zip(&self.want)
                .all(|(n, w)| (n - w).abs() <= VOLUME_ERROR * w)
            {
                return;
            }
            let (normal, area) = self.normals();
            let mut free = vec![0.0f64; now.len()];
            for (a, &k) in area.iter().zip(&self.piece) {
                free[k as usize] += f64::from(*a);
            }
            let move_by: Vec<f32> = (0..now.len())
                .map(|k| ((self.want[k] - now[k]) / free[k].max(1e-9)).clamp(-0.5, 0.5) as f32)
                .collect();
            let piece = &self.piece;
            par::chunks_mut(&mut self.points, GRAIN, |first, c| {
                for (i, p) in c.iter_mut().enumerate().map(|(n, p)| (first + n, p)) {
                    let d = move_by[piece[i] as usize];
                    (0..3).for_each(|k| p[k] += d * normal[i][k]);
                }
            });
        }
    }
}

/// The vertices of a particle alone.
pub(super) const DROP: usize = 26;

/// A particle alone: a ball of its volume about it, as a cube with each
/// face in four, blown up. Returns its volume.
fn drop_at(
    at: [f32; 3],
    r: f32,
    points: &mut Vec<[f32; 3]>,
    normals: &mut Vec<[f32; 3]>,
    triangles: &mut Vec<[u32; 3]>,
) -> f32 {
    let first = points.len() as u32;
    let mut of = [NONE; 27];
    for (n, o) in of.iter_mut().enumerate().filter(|(n, _)| *n != 13) {
        *o = normals.len() as u32;
        let d = [n % 3, n / 3 % 3, n / 9].map(|x| x as f32 - 1.0);
        let l = square(d).sqrt();
        normals.push(d.map(|x| x / l));
    }
    let from = triangles.len();
    for face in 0..6 {
        let (a, side) = (face / 2, face % 2);
        let steps = [1usize, 3, 9];
        let (u, w) = (steps[(a + 1) % 3], steps[(a + 2) % 3]);
        for q in 0..4 {
            let o = 2 * side * steps[a] + q % 2 * u + q / 2 * w;
            let c = [o, o + u, o + u + w, o + w].map(|i| of[i]);
            let c = if side == 1 {
                c
            } else {
                [c[0], c[3], c[2], c[1]]
            };
            // (the diagonal from the middle of the face out)
            let t = if q == 0 || q == 3 {
                [[c[0], c[1], c[2]], [c[0], c[2], c[3]]]
            } else {
                [[c[0], c[1], c[3]], [c[1], c[2], c[3]]]
            };
            triangles.extend(t);
        }
    }
    // The faces cut the ball short: blown up until the volume is right.
    let unit: f32 = triangles[from..]
        .iter()
        .map(|t| {
            let [a, b, c] = t.map(|i| normals[i as usize]);
            let n = cross(b, c);
            (a[0] * n[0] + a[1] * n[1] + a[2] * n[2]) / 6.0
        })
        .sum();
    let ball = 4.0 / 3.0 * std::f32::consts::PI;
    let r = r * (ball / unit).cbrt();
    points.extend(
        normals[first as usize..]
            .iter()
            .map(|n| std::array::from_fn(|k| at[k] + r * n[k])),
    );
    unit * r * r * r
}
