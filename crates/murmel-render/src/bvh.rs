//! The search tree the ray tracer (trace.rs) finds its surfaces with: a
//! binary tree of boxes, two children to a node.
//!
//! Goldsmith and Salmon 1987, "Automatic creation of object hierarchies
//! for ray tracing" (IEEE Computer Graphics and Applications 7 (5)),
//! give what a tree costs a ray: each box as often as its surface area
//! says. MacDonald and Booth 1990, "Heuristics for ray tracing using
//! space subdivision" (The Visual Computer 6), take the best of a few
//! planes across a node by that cost. Here the planes lie evenly across
//! the middles of a node's shapes, on the axis they spread along most; a
//! node no plane divides, or one deep down, is halved by count (Kay and
//! Kajiya 1986, "Ray tracing complex scenes", SIGGRAPH). Nothing is split
//! or moved afterwards (docs/liquid.md, Patents).

use bytemuck::{Pod, Zeroable};

/// A box of the tree, as the shader reads it. `count` 0: its children
/// are `first` and `first + 1`; else the shapes `first..first + count`
/// of the order.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub(crate) struct Node {
    pub lo: [f32; 3],
    pub first: u32,
    pub hi: [f32; 3],
    pub count: u32,
}

/// The smallest and largest corner of a shape's box.
pub(crate) type Bounds = [[f32; 3]; 2];

/// The most shapes of a leaf a node may end in.
const LEAF: usize = 4;
/// The planes tried across a node, one less than its parts.
const PARTS: usize = 16;
/// Below this depth nodes are halved by count, which bounds the depth of
/// the whole tree: 2^32 shapes reach 20 + 32.
const SORTED_BELOW: u32 = 20;
/// The deepest a tree gets, so the shader's stack holds.
pub(crate) const DEEPEST: u32 = SORTED_BELOW + 32;
/// Shapes below which a part of the tree is not worth a thread.
const GRAIN: usize = 20_000;

const NOTHING: Bounds = [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]];

fn join(a: &mut Bounds, b: &Bounds) {
    for k in 0..3 {
        a[0][k] = a[0][k].min(b[0][k]);
        a[1][k] = a[1][k].max(b[1][k]);
    }
}

/// Half the surface of a box.
fn area(b: &Bounds) -> f32 {
    let d: [f32; 3] = std::array::from_fn(|k| (b[1][k] - b[0][k]).max(0.0));
    d[0] * d[1] + d[1] * d[2] + d[2] * d[0]
}

/// The middle of a box, twice.
fn middle(b: &Bounds, k: usize) -> f32 {
    b[0][k] + b[1][k]
}

/// The tree over `boxes` and the order its leaves name them in.
pub(crate) fn build(boxes: &[Bounds]) -> (Vec<Node>, Vec<u32>) {
    let mut order: Vec<u32> = (0..boxes.len() as u32).collect();
    if boxes.is_empty() {
        let nothing = Node {
            lo: [0.0; 3],
            first: 0,
            hi: [0.0; 3],
            count: 0,
        };
        return (vec![nothing], order);
    }
    let threads = murmel_mesh::par::threads().max(1);
    let nodes = part(boxes, &mut order, 0, 0, threads);
    (nodes, order)
}

/// The box of `ids` and that of their middles (twice them).
fn extent(boxes: &[Bounds], ids: &[u32]) -> (Bounds, Bounds) {
    let (mut all, mut mid) = (NOTHING, NOTHING);
    for &i in ids {
        let b = &boxes[i as usize];
        join(&mut all, b);
        let m = std::array::from_fn(|k| middle(b, k));
        join(&mut mid, &[m, m]);
    }
    (all, mid)
}

/// How many of `ids` go to the first child, after putting them first;
/// none for a leaf.
fn split(
    boxes: &[Bounds],
    ids: &mut [u32],
    all: &Bounds,
    mid: &Bounds,
    depth: u32,
) -> Option<usize> {
    let n = ids.len();
    if n <= 1 {
        return None;
    }
    let size: [f32; 3] = std::array::from_fn(|k| mid[1][k] - mid[0][k]);
    let k = (0..3).fold(0, |a, b| if size[b] > size[a] { b } else { a });
    if size[k] > 0.0 && size[k].is_finite() && depth < SORTED_BELOW {
        let to = PARTS as f32 / size[k];
        let of = |i: u32| {
            let t = (middle(&boxes[i as usize], k) - mid[0][k]) * to;
            (t as usize).min(PARTS - 1)
        };
        let mut parts = [(0usize, NOTHING); PARTS];
        for &i in ids.iter() {
            let p = &mut parts[of(i)];
            p.0 += 1;
            join(&mut p.1, &boxes[i as usize]);
        }
        // What lies on the far side of each plane, then on the near.
        let mut far = [(0usize, 0.0f32); PARTS];
        let mut sum = (0, NOTHING);
        for p in (1..PARTS).rev() {
            sum.0 += parts[p].0;
            join(&mut sum.1, &parts[p].1);
            far[p] = (sum.0, area(&sum.1));
        }
        let mut best: Option<(f32, usize)> = None;
        let mut sum = (0, NOTHING);
        for p in 1..PARTS {
            sum.0 += parts[p - 1].0;
            join(&mut sum.1, &parts[p - 1].1);
            if sum.0 == 0 || far[p].0 == 0 {
                continue;
            }
            let cost = area(&sum.1) * sum.0 as f32 + far[p].1 * far[p].0 as f32;
            if best.is_none_or(|b| cost < b.0) {
                best = Some((cost, p));
            }
        }
        if let Some((cost, p)) = best {
            let whole = area(all);
            if n <= LEAF && cost + whole >= whole * n as f32 {
                return None;
            }
            let mut at = 0;
            for j in 0..n {
                if of(ids[j]) < p {
                    ids.swap(at, j);
                    at += 1;
                }
            }
            return Some(at);
        }
    }
    if n <= LEAF {
        return None;
    }
    let half = n / 2;
    ids.select_nth_unstable_by(half, |&a, &b| {
        middle(&boxes[a as usize], k).total_cmp(&middle(&boxes[b as usize], k))
    });
    Some(half)
}

/// The tree of `ids`, which start at `base` of the order; its root is
/// its first node and its indices are its own.
fn part(boxes: &[Bounds], ids: &mut [u32], base: u32, depth: u32, threads: usize) -> Vec<Node> {
    if threads > 1 && ids.len() > GRAIN {
        let (all, mid) = extent(boxes, ids);
        if let Some(at) = split(boxes, ids, &all, &mid, depth) {
            let (a, b) = ids.split_at_mut(at);
            let half = threads / 2;
            let (l, r) = std::thread::scope(|s| {
                let far = s.spawn(|| part(boxes, b, base + at as u32, depth + 1, half));
                let l = part(boxes, a, base, depth + 1, threads - half);
                (l, far.join().unwrap_or_default())
            });
            return both(&all, l, r);
        }
    }
    let mut nodes = Vec::with_capacity(ids.len());
    nodes.push(Node::zeroed());
    let mut open = vec![(0usize, 0usize, ids.len(), depth)];
    while let Some((at, from, to, depth)) = open.pop() {
        let some = &mut ids[from..to];
        let (all, mid) = extent(boxes, some);
        let cut = split(boxes, some, &all, &mid, depth);
        let (first, count) = match cut {
            Some(k) => {
                let child = nodes.len();
                nodes.push(Node::zeroed());
                nodes.push(Node::zeroed());
                open.push((child, from, from + k, depth + 1));
                open.push((child + 1, from + k, to, depth + 1));
                (child as u32, 0)
            }
            None => (base + from as u32, (to - from) as u32),
        };
        nodes[at] = Node {
            lo: all[0],
            first,
            hi: all[1],
            count,
        };
    }
    nodes
}

/// A node of box `all` over the trees `l` and `r`.
fn both(all: &Bounds, l: Vec<Node>, r: Vec<Node>) -> Vec<Node> {
    let mut nodes = Vec::with_capacity(l.len() + r.len() + 1);
    nodes.push(Node {
        lo: all[0],
        first: 1,
        hi: all[1],
        count: 0,
    });
    let moved = |n: &Node, by: usize| Node {
        first: n.first + if n.count == 0 { by as u32 } else { 0 },
        ..*n
    };
    let (by_l, by_r) = (2, l.len() + 1);
    nodes.extend(l.first().map(|n| moved(n, by_l)));
    nodes.extend(r.first().map(|n| moved(n, by_r)));
    nodes.extend(l.iter().skip(1).map(|n| moved(n, by_l)));
    nodes.extend(r.iter().skip(1).map(|n| moved(n, by_r)));
    nodes
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Numbers that look random and are the same in every run.
    fn noise(n: usize) -> Vec<f32> {
        let mut s = 7u32;
        (0..n)
            .map(|_| {
                s = s.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
                (s >> 8) as f32 / (1u32 << 24) as f32
            })
            .collect()
    }

    /// Keep: every shape is in exactly one leaf, every box holds what is
    /// under it, and the tree is no deeper than the shader's stack, for
    /// shapes that are scattered, that all lie at one place, and that
    /// crowd towards a point so that each plane takes off only a few.
    /// Breaks if the threads' parts are put together with wrong indices
    /// or a split puts shapes on neither side; pictures would only show
    /// it as a missing face here or there.
    #[test]
    fn a_tree_holds_every_shape_once() {
        let x = noise(6 * 60_000);
        let scattered: Vec<Bounds> = x
            .chunks(6)
            .map(|c| {
                let lo = [c[0], c[1], c[2]];
                [lo, std::array::from_fn(|k| lo[k] + 0.01 * c[3 + k])]
            })
            .collect();
        let one = vec![[[1.0; 3], [2.0; 3]]; 5000];
        let crowd: Vec<Bounds> = (0..3000)
            .map(|i| {
                let p = [0.9f32.powi(i % 800), 0.0, 0.0];
                [p, p]
            })
            .collect();
        for boxes in [scattered, one, crowd, vec![[[0.0; 3], [1.0; 3]]]] {
            let (nodes, order) = build(&boxes);
            let mut seen = vec![0u32; boxes.len()];
            let mut open = vec![(0usize, 1u32)];
            let mut visited = 0;
            while let Some((at, depth)) = open.pop() {
                visited += 1;
                assert!(depth <= DEEPEST, "{depth}");
                let n = nodes[at];
                let holds = |b: &Bounds| (0..3).all(|k| n.lo[k] <= b[0][k] && n.hi[k] >= b[1][k]);
                if n.count == 0 {
                    for c in [n.first as usize, n.first as usize + 1] {
                        assert!(c > at);
                        assert!(holds(&[nodes[c].lo, nodes[c].hi]));
                        open.push((c, depth + 1));
                    }
                } else {
                    for &i in &order[n.first as usize..(n.first + n.count) as usize] {
                        seen[i as usize] += 1;
                        assert!(holds(&boxes[i as usize]));
                    }
                }
            }
            assert_eq!(visited, nodes.len());
            assert!(seen.iter().all(|&n| n == 1));
        }
    }
}
