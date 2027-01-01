//! The level that follows the liquid: where a cell's liquid is thin its
//! share never comes near one half, and the surface of one half would
//! drop it. So the level varies from place to place, and is moved until
//! every stretch of the liquid (a window about three cells wide) encloses
//! the volume it has.

use murmel_mesh::fasthash::FastMap;
use murmel_mesh::par;

use super::net::{Net, WALL};

/// How much a cell's own share counts at its middle, against the mean of
/// its corners.
const OWN: f64 = 0.1;
/// The rounds at most, and the change of the level that ends them.
const ROUNDS: usize = 80;
const CLOSE: f64 = 0.004;
/// How many times a window is spread from cells to corners and back.
const WINDOW: usize = 4;
/// How much the level is evened out each round.
const LEAK: f64 = 0.1;
const NEAR: f64 = 0.3;
/// Two pieces are one when the way between them holds at least this part
/// of what the smaller holds at its fullest cell.
const TORN: f64 = 0.6;

/// The surface is where this is zero; liquid where it is above. At the
/// net's nodes, faces' middles and cells' middles.
pub(crate) struct Psi {
    pub node: Vec<f64>,
    pub face: Vec<f64>,
    pub cell: Vec<f64>,
}

/// The part of a tetrahedron where a linear function with these values at
/// its corners is above zero.
fn part_above(v: [f64; 4]) -> f64 {
    let (mut up, mut down) = ([0.0; 4], [0.0; 4]);
    let (mut n, mut m) = (0, 0);
    for x in v {
        if x > 0.0 {
            up[n] = x;
            n += 1;
        } else {
            down[m] = x;
            m += 1;
        }
    }
    let cut = |a: f64, b: f64| a / (a - b);
    match n {
        0 => 0.0,
        1 => cut(up[0], down[0]) * cut(up[0], down[1]) * cut(up[0], down[2]),
        2 => {
            let (x, y) = (cut(up[0], down[0]), cut(up[0], down[1]));
            let (z, w) = (cut(up[1], down[0]), cut(up[1], down[1]));
            z * w + x * y * (1.0 - w) + x * w * (1.0 - z)
        }
        3 => 1.0 - cut(down[0], up[0]) * cut(down[0], up[1]) * cut(down[0], up[2]),
        _ => 1.0,
    }
}

fn logistic(x: f64) -> f64 {
    1.0 / (1.0 + (-x).exp())
}

fn logit(x: f64) -> f64 {
    (x / (1.0 - x)).ln()
}

impl Psi {
    fn of(net: &Net, phi: &[f64], logits: &[f64]) -> Psi {
        // never exactly zero: a corner on the surface would make flat
        // triangles
        let off = |x: f64| if x == 0.0 { -1e-12 } else { x };
        let level = net.to_nodes(logits);
        let node: Vec<f64> = phi
            .iter()
            .zip(&level)
            .map(|(p, l)| off(p - logistic(*l)))
            .collect();
        let own: Vec<f64> = net
            .alpha
            .iter()
            .zip(logits)
            .map(|(a, l)| a - logistic(*l))
            .collect();
        let mean = |ids: &[u32]| {
            ids.iter().map(|&p| node[p as usize]).sum::<f64>() / ids.len().max(1) as f64
        };
        let face = par::collect(net.sides.len(), 1 << 12, |r| {
            r.map(|f| {
                let (mut s, mut k) = (0.0, 0.0);
                for &c in &net.sides[f] {
                    if let Some(x) = own.get(c as usize) {
                        s += x;
                        k += 1.0;
                    }
                }
                let corners = mean(net.face_nodes.get(f));
                off(if k > 0.0 {
                    (1.0 - OWN) * corners + OWN * s / k
                } else {
                    corners
                })
            })
            .collect()
        });
        let cell = par::collect(net.cells(), 1 << 12, |r| {
            r.map(|c| off((1.0 - OWN) * mean(net.cell_nodes.get(c)) + OWN * own[c]))
                .collect()
        });
        Psi { node, face, cell }
    }

    /// The part of each cell that is liquid.
    pub fn filled(&self, net: &Net) -> Vec<f64> {
        par::collect(net.cells(), 1 << 9, |r| {
            r.map(|c| {
                // (wholly on one side: nothing to add up)
                let up = self.cell[c] > 0.0;
                if net
                    .cell_nodes
                    .get(c)
                    .iter()
                    .all(|&p| (self.node[p as usize] > 0.0) == up)
                    && net
                        .cell_faces
                        .get(c)
                        .iter()
                        .all(|&f| (self.face[f as usize] > 0.0) == up)
                {
                    return f64::from(u8::from(up));
                }
                let mut at = net.tets.at(c);
                let mut sum = 0.0;
                for &f in net.cell_faces.get(c) {
                    let ring = net.face_nodes.get(f as usize);
                    for (j, &a) in ring.iter().enumerate() {
                        let b = ring[(j + 1) % ring.len()];
                        let v = [
                            self.cell[c],
                            self.face[f as usize],
                            self.node[a as usize],
                            self.node[b as usize],
                        ];
                        sum += f64::from(net.tet_share[at]) * part_above(v);
                        at += 1;
                    }
                }
                sum
            })
            .collect()
        })
    }
}

/// `x` spread over the window about each cell.
fn spread(net: &Net, x: &[f64]) -> Vec<f64> {
    let mut x = x.to_vec();
    for _ in 0..WINDOW {
        x = net.to_cells(&net.to_nodes(&x));
    }
    x
}

/// Where the liquid of `net` ends, and the part of each cell it fills.
pub(crate) fn find(net: &Net) -> (Psi, Vec<f64>) {
    let phi = net.to_nodes(&net.alpha);
    // To start with, half way between the most and the least liquid
    // about a cell.
    let about = |pick: fn(f64, f64) -> f64, x: &[f64]| -> Vec<f64> {
        let reach = |from: &super::net::Lists, x: &[f64]| -> Vec<f64> {
            (0..from.len())
                .map(|i| {
                    from.get(i)
                        .iter()
                        .map(|&j| x[j as usize])
                        .reduce(pick)
                        .unwrap_or(0.0)
                })
                .collect()
        };
        reach(&net.cell_nodes, &reach(&net.node_cells, x))
    };
    let (most, least) = (about(f64::max, &net.alpha), about(f64::min, &net.alpha));
    let mut l: Vec<f64> = most
        .iter()
        .zip(&least)
        .map(|(a, b)| logit((0.5 * (a + b)).clamp(0.02, 0.98)))
        .collect();
    l = spread(net, &l);
    let volume = spread(net, &net.volume);
    let liquid: Vec<f64> = net
        .alpha
        .iter()
        .zip(&net.volume)
        .map(|(a, v)| a * v)
        .collect();
    let want: Vec<f64> = spread(net, &liquid)
        .iter()
        .zip(&volume)
        .map(|(a, v)| a / v)
        .collect();
    // What counts of a cell where the level is evened out: the partly
    // filled ones, so the rim of a smeared thread takes the level of its
    // middle and not one of its own.
    let weight: Vec<f64> = net
        .alpha
        .iter()
        .zip(&net.volume)
        .map(|(a, v)| (a * (1.0 - a) + 1e-3) * v)
        .collect();
    let weights = spread(net, &weight);
    let even = |x: &[f64]| -> Vec<f64> {
        let x: Vec<f64> = x.iter().zip(&weight).map(|(x, w)| x * w).collect();
        spread(net, &x)
            .iter()
            .zip(&weights)
            .map(|(x, w)| x / w)
            .collect()
    };
    let volume1 = net.to_cells(&net.to_nodes(&net.volume));
    let want1: Vec<f64> = net
        .to_cells(&net.to_nodes(&liquid))
        .iter()
        .zip(&volume1)
        .map(|(a, v)| a / v)
        .collect();
    let mut psi = Psi::of(net, &phi, &l);
    let mut filled = psi.filled(net);
    for round in 0..ROUNDS {
        let now: Vec<f64> = filled.iter().zip(&net.volume).map(|(a, v)| a * v).collect();
        let close = net.to_cells(&net.to_nodes(&now));
        let now: Vec<f64> = spread(net, &now)
            .iter()
            .zip(&volume)
            .map(|(a, v)| a / v)
            .collect();
        let most = if round < ROUNDS / 2 { 0.25 } else { 0.06 };
        const E: f64 = 1e-4;
        let step: Vec<f64> = now
            .iter()
            .zip(&want)
            .map(|(n, w)| ((n + E) / (w + E)).ln() - ((1.0 - n + E) / (1.0 - w + E)).ln())
            .enumerate()
            .map(|(c, s)| {
                let (n, w) = (close[c] / volume1[c], want1[c]);
                s + NEAR
                    * (((n + E) / (w + E)).ln() - ((1.0 - n + E) / (1.0 - w + E)).ln())
                        .clamp(-2.0, 2.0)
            })
            .collect();
        let step = even(&step);
        let smooth = even(&l);
        let mut off = 0.0_f64;
        for c in 0..l.len() {
            let d = (0.3 * step[c]).clamp(-most, most) + LEAK * (smooth[c] - l[c]);
            l[c] = (l[c] + d).clamp(-5.5, 5.5);
            if net.alpha[c] > 0.0 && net.alpha[c] < 1.0 {
                off = off.max(d.abs());
            }
        }
        psi = Psi::of(net, &phi, &l);
        filled = psi.filled(net);
        if off < CLOSE {
            break;
        }
    }
    mend(net, &phi, &mut l, &mut psi, &mut filled);
    (psi, filled)
}

/// Liquid that hangs together in the result and not in the surface is
/// joined again: where the way from one piece to the next through the
/// cells never holds much less liquid than the smaller piece does at its
/// fullest, the level is lowered along that way until the surface goes
/// through.
fn mend(net: &Net, phi: &[f64], l: &mut [f64], psi: &mut Psi, filled: &mut Vec<f64>) {
    let mut way: Vec<u32> = Vec::new();
    for _ in 0..25 {
        way.extend(torn(net, psi));
        way.sort_unstable();
        way.dedup();
        // (joined, and not only by a hair)
        let thin: Vec<u32> = way
            .iter()
            .copied()
            .filter(|&c| filled[c as usize] < 0.7 * net.alpha[c as usize])
            .collect();
        if thin.is_empty() {
            return;
        }
        let mut about: Vec<u32> = thin
            .iter()
            .flat_map(|&c| net.cell_nodes.get(c as usize))
            .flat_map(|&p| net.node_cells.get(p as usize))
            .copied()
            .collect();
        about.sort_unstable();
        about.dedup();
        about
            .iter()
            .for_each(|&c| l[c as usize] = (l[c as usize] - 0.25).max(-5.5));
        *psi = Psi::of(net, phi, l);
        *filled = psi.filled(net);
    }
}

fn root(up: &mut [u32], mut i: u32) -> u32 {
    while up[i as usize] != i {
        up[i as usize] = up[up[i as usize] as usize];
        i = up[i as usize];
    }
    i
}

/// The cells on the ways between pieces that should be one.
fn torn(net: &Net, psi: &Psi) -> Vec<u32> {
    let n = net.cells();
    let across = |c: u32| {
        net.cell_faces
            .get(c as usize)
            .iter()
            .flat_map(|&f| net.sides[f as usize])
            .filter(move |&o| (o as usize) < n && o != c)
    };
    // The pieces of the surface: the corners inside the liquid, joined
    // along the edges of the tetrahedra, as the surface itself is.
    let faces = net.points.len();
    let cells = faces + net.sides.len();
    let wet = |i: usize| {
        let v = if i < faces {
            psi.node[i]
        } else if i < cells {
            psi.face[i - faces]
        } else {
            psi.cell[i - cells]
        };
        v > 0.0
    };
    let mut up: Vec<u32> = (0..(cells + n) as u32).collect();
    let mut join = |i: usize, j: usize| {
        if wet(i) && wet(j) {
            let (a, b) = (root(&mut up, i as u32), root(&mut up, j as u32));
            up[a.max(b) as usize] = a.min(b);
        }
    };
    for f in 0..net.sides.len() {
        let ring = net.face_nodes.get(f);
        for (j, &a) in ring.iter().enumerate() {
            join(a as usize, ring[(j + 1) % ring.len()] as usize);
            join(a as usize, faces + f);
        }
    }
    for c in 0..n {
        net.cell_faces
            .get(c)
            .iter()
            .for_each(|&f| join(cells + c, faces + f as usize));
        net.cell_nodes
            .get(c)
            .iter()
            .for_each(|&p| join(cells + c, p as usize));
    }
    let mut number: FastMap<u32, u32> = FastMap::default();
    let mut most: Vec<f64> = Vec::new();
    let mut piece = vec![u32::MAX; n];
    // (two pieces in one cell)
    let mut inside: Vec<(u32, u32, u32)> = Vec::new();
    for c in 0..n {
        let corners = std::iter::once(cells + c)
            .chain(net.cell_faces.get(c).iter().map(|&f| faces + f as usize))
            .chain(net.cell_nodes.get(c).iter().map(|&p| p as usize));
        for i in corners.filter(|&i| wet(i)) {
            let k = *number.entry(root(&mut up, i as u32)).or_insert_with(|| {
                most.push(0.0);
                most.len() as u32 - 1
            });
            most[k as usize] = most[k as usize].max(net.alpha[c]);
            if piece[c] == u32::MAX {
                piece[c] = k;
            } else if piece[c] != k {
                inside.push((c as u32, piece[c], k));
            }
        }
    }
    if most.len() < 2 {
        return Vec::new();
    }
    // From the pieces' cells out over the dry ones, along the fullest
    // way first: where the lands of two pieces meet, the way between them
    // holds as much as the emptier of the two ends there.
    let mut from = vec![u32::MAX; n];
    let mut land = piece.clone();
    let key = |x: f64| (x * 1e9) as u64;
    let mut heap: std::collections::BinaryHeap<(u64, std::cmp::Reverse<u32>)> = (0..n as u32)
        .filter(|&c| piece[c as usize] != u32::MAX)
        .map(|c| (key(net.alpha[c as usize]), std::cmp::Reverse(c)))
        .collect();
    let mut level = net.alpha.clone();
    let mut joined: Vec<u32> = (0..most.len() as u32).collect();
    let mut way = Vec::new();
    for (c, a, b) in inside {
        let (a, b) = (root(&mut joined, a), root(&mut joined, b));
        if a != b && net.alpha[c as usize] >= TORN * most[a as usize].min(most[b as usize]) {
            joined[a.max(b) as usize] = a.min(b);
            most[a.min(b) as usize] = most[a as usize].max(most[b as usize]);
            way.push(c);
        }
    }
    while let Some((_, std::cmp::Reverse(c))) = heap.pop() {
        for o in across(c) {
            if land[o as usize] == u32::MAX {
                if net.alpha[o as usize] <= 0.0 {
                    continue;
                }
                land[o as usize] = land[c as usize];
                from[o as usize] = c;
                level[o as usize] = level[c as usize].min(net.alpha[o as usize]);
                heap.push((key(level[o as usize]), std::cmp::Reverse(o)));
                continue;
            }
            let (a, b) = (
                root(&mut joined, land[c as usize]),
                root(&mut joined, land[o as usize]),
            );
            if a == b {
                continue;
            }
            let least = level[c as usize].min(level[o as usize]);
            if least < TORN * most[a as usize].min(most[b as usize]) {
                continue;
            }
            joined[a.max(b) as usize] = a.min(b);
            most[a.min(b) as usize] = most[a as usize].max(most[b as usize]);
            for mut i in [c, o] {
                way.push(i);
                while piece[i as usize] == u32::MAX {
                    i = from[i as usize];
                    way.push(i);
                }
            }
        }
    }
    way
}

/// Whether face `f` of the net is on the boundary of the mesh.
pub(crate) fn on_wall(net: &Net, f: usize) -> bool {
    net.sides[f].contains(&WALL)
}
