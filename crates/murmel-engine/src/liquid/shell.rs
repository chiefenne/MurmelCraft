//! The closed surface of the liquid: cut out of the cells' tetrahedra,
//! with lids where the liquid touches the boundary of the mesh, its
//! bumps evened out and each of its shells given back the volume of the
//! liquid about it.

use murmel_mesh::fasthash::FastMap;
use murmel_mesh::{Mesh, NO_CELL};

use super::level::{Psi, on_wall};
use super::net::{Net, REST, WALL};

/// How often the surface is evened out, and how far each time (the plain
/// umbrella operator: L. Kobbelt et al., "Interactive multi-resolution
/// modeling on arbitrary meshes", SIGGRAPH 1998).
const EVEN: usize = 8;
const STEP: f64 = 0.5;
/// The widest angle between walls that count as one (its cosine).
const SAME_WALL: f64 = 0.9;

/// A point of the surface: on the line between two corners of a
/// tetrahedron ([`Corners`]), or at one of them when both are the same.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Source {
    pub a: u32,
    pub b: u32,
    pub t: f64,
}

/// The surface before it is drawn: points, triangles (outward from the
/// liquid) with the cell each lies in, and the shell of each.
#[derive(Debug, Default)]
pub(crate) struct Shell {
    pub corners: Corners,
    pub points: Vec<[f64; 3]>,
    pub source: Vec<Source>,
    pub tris: Vec<[u32; 3]>,
    pub cell: Vec<u32>,
    /// Whether the triangle is a lid on the boundary of the mesh.
    pub lid: Vec<bool>,
    /// The shell of each point.
    pub shell: Vec<u32>,
    pub shells: usize,
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [0, 1, 2].map(|d| a[d] - b[d])
}

fn add(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    [0, 1, 2].map(|d| a[d] + t * b[d])
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn unit(a: [f64; 3]) -> [f64; 3] {
    let n = dot(a, a).sqrt();
    if n > 0.0 { a.map(|x| x / n) } else { a }
}

/// Twice the area of a triangle, along its normal.
fn area2(p: &[[f64; 3]], t: [u32; 3]) -> [f64; 3] {
    let [a, b, c] = t.map(|i| p[i as usize]);
    cross(sub(b, a), sub(c, a))
}

/// The corners of a mesh's tetrahedra under one numbering: nodes, then
/// faces' middles, then cells' middles.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Corners {
    pub faces: u32,
    pub cells: u32,
}

/// A corner of the mesh's tetrahedra.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Corner {
    Node(u32),
    Face(u32),
    Cell(u32),
}

impl Corners {
    fn of(mesh: &Mesh) -> Corners {
        let faces = mesh.points.len() as u32;
        Corners {
            faces,
            cells: faces + mesh.unique_faces as u32,
        }
    }

    pub fn corner(&self, i: u32) -> Corner {
        if i < self.faces {
            Corner::Node(i)
        } else if i < self.cells {
            Corner::Face(i - self.faces)
        } else {
            Corner::Cell(i - self.cells)
        }
    }
}

impl Shell {
    /// Cut the liquid of `net` out along `psi`, and close it where full
    /// cells of `mesh` outside the net (`full`) lie on the boundary.
    pub fn cut(mesh: &Mesh, net: &Net, psi: &Psi, full: impl Fn(u32) -> bool) -> Shell {
        let id = Corners::of(mesh);
        let mut s = Shell {
            corners: id,
            ..Shell::default()
        };
        // a corner: its number, its place, and the surface's function
        type At = (u32, [f64; 3], f64);
        let mut made: FastMap<(u32, u32), u32> = FastMap::default();
        let mut point = |s: &mut Shell, p: At, q: At| {
            let (p, q) = if p.0 <= q.0 { (p, q) } else { (q, p) };
            *made.entry((p.0, q.0)).or_insert_with(|| {
                let t = if p.0 == q.0 { 0.0 } else { p.2 / (p.2 - q.2) };
                s.points.push(add(p.1, sub(q.1, p.1), t));
                s.source.push(Source { a: p.0, b: q.0, t });
                (s.points.len() - 1) as u32
            })
        };
        for c in 0..net.cells() {
            let own = net.cell_id[c];
            let m: At = (id.cells + own, net.centre[c], psi.cell[c]);
            for &f in net.cell_faces.get(c) {
                let f = f as usize;
                let ring = net.face_nodes.get(f);
                let fm: At = (id.faces + net.face_id[f], net.face_centre[f], psi.face[f]);
                let wall = on_wall(net, f);
                let node = |j: usize| -> At {
                    let p = ring[j % ring.len()] as usize;
                    (net.node_id[p], net.points[p], psi.node[p])
                };
                for j in 0..ring.len() {
                    let (a, b) = (node(j), node(j + 1));
                    let (mut up, mut down) = (Vec::with_capacity(4), Vec::with_capacity(4));
                    for i in [m, fm, a, b] {
                        if i.2 > 0.0 {
                            up.push(i);
                        } else {
                            down.push(i);
                        }
                    }
                    let ring: Vec<u32> = match (up.len(), down.len()) {
                        (1, 3) => down.iter().map(|&d| point(&mut s, up[0], d)).collect(),
                        (3, 1) => up.iter().map(|&u| point(&mut s, u, down[0])).collect(),
                        (2, 2) => [(0, 0), (0, 1), (1, 1), (1, 0)]
                            .map(|(u, d)| point(&mut s, up[u], down[d]))
                            .to_vec(),
                        _ => Vec::new(),
                    };
                    if !ring.is_empty() {
                        let mean = |at: &[At]| {
                            let k = at.len() as f64;
                            [0, 1, 2].map(|d| at.iter().map(|i| i.1[d]).sum::<f64>() / k)
                        };
                        s.fan(&ring, sub(mean(&down), mean(&up)), own, false);
                    }
                    if !wall {
                        continue;
                    }
                    // the part of the wall the liquid touches
                    let tri = [fm, a, b];
                    let mut lid: Vec<u32> = Vec::with_capacity(4);
                    for k in 0..3 {
                        let (p, q) = (tri[k], tri[(k + 1) % 3]);
                        if p.2 > 0.0 {
                            lid.push(point(&mut s, p, p));
                        }
                        if (p.2 > 0.0) != (q.2 > 0.0) {
                            lid.push(point(&mut s, p, q));
                        }
                    }
                    if lid.len() >= 3 {
                        s.fan(&lid, sub(fm.1, m.1), own, true);
                    }
                }
            }
        }
        for (u, (&c, &n)) in mesh.face_owner.iter().zip(&mesh.face_neighbour).enumerate() {
            if n != NO_CELL || c == NO_CELL || !full(c) {
                continue;
            }
            let ring = mesh.face_nodes(u);
            if ring.len() < 3 {
                continue;
            }
            let fm: At = (
                id.faces + u as u32,
                crate::tets::face_centre(mesh, ring),
                1.0,
            );
            let out = sub(fm.1, crate::inspect::cell_centroid(mesh, c as usize));
            let mid = point(&mut s, fm, fm);
            let rim: Vec<u32> = ring
                .iter()
                .map(|&p| {
                    let at: At = (p, mesh.points[p as usize], 1.0);
                    point(&mut s, at, at)
                })
                .collect();
            for (j, &a) in rim.iter().enumerate() {
                s.fan(&[mid, a, rim[(j + 1) % rim.len()]], out, c, true);
            }
        }
        s
    }

    /// The triangles of a polygon, facing `out`.
    pub fn fan(&mut self, ring: &[u32], out: [f64; 3], cell: u32, lid: bool) {
        for k in 1..ring.len() - 1 {
            let mut t = [ring[0], ring[k], ring[k + 1]];
            if dot(area2(&self.points, t), out) < 0.0 {
                t.swap(1, 2);
            }
            self.tris.push(t);
            self.cell.push(cell);
            self.lid.push(lid);
        }
    }

    /// Number the shells: the parts of the surface that hang together.
    pub fn part(&mut self) {
        let mut root: Vec<u32> = (0..self.points.len() as u32).collect();
        fn find(root: &mut [u32], mut i: u32) -> u32 {
            while root[i as usize] != i {
                root[i as usize] = root[root[i as usize] as usize];
                i = root[i as usize];
            }
            i
        }
        for t in &self.tris {
            for k in 1..3 {
                let (a, b) = (find(&mut root, t[0]), find(&mut root, t[k]));
                root[a.max(b) as usize] = a.min(b);
            }
        }
        let mut number: FastMap<u32, u32> = FastMap::default();
        self.shell = (0..self.points.len() as u32)
            .map(|i| {
                let r = find(&mut root, i);
                let n = number.len() as u32;
                *number.entry(r).or_insert(n)
            })
            .collect();
        self.shells = number.len();
    }

    /// The volume each shell encloses (below zero for a bubble in the
    /// liquid), by the divergence theorem.
    pub fn volumes(&self) -> Vec<f64> {
        let mut v = vec![0.0; self.shells];
        // about a point of its own, so no digits are lost far from the
        // origin
        let mut about = vec![[0.0; 3]; self.shells];
        for (i, &k) in self.shell.iter().enumerate().rev() {
            about[k as usize] = self.points[i];
        }
        for t in &self.tris {
            let k = self.shell[t[0] as usize] as usize;
            let [a, b, c] = t.map(|i| sub(self.points[i as usize], about[k]));
            v[k] += dot(a, cross(b, c)) / 6.0;
        }
        v
    }

    /// Even out the bumps the cells leave, then bring each shell to the
    /// volume `want`. A point on a wall slides along it. `size` is the
    /// size of the cell about each point.
    pub fn even(&mut self, want: &[f64], size: &[f64]) {
        let n = self.points.len();
        let walls = self.walls();
        let held = |i: usize, d: [f64; 3]| -> [f64; 3] {
            match walls[i].as_slice() {
                [] => d,
                [n] => add(d, *n, -dot(d, *n)),
                [n, m] => {
                    let u = unit(cross(*n, *m));
                    u.map(|x| x * dot(d, u))
                }
                _ => [0.0; 3],
            }
        };
        // the neighbours of each point
        let mut start = vec![0u32; n + 1];
        for t in &self.tris {
            t.iter().for_each(|&i| start[i as usize + 1] += 2);
        }
        for i in 0..n {
            start[i + 1] += start[i];
        }
        let mut at = start.clone();
        let mut next = vec![0u32; start[n] as usize];
        for t in &self.tris {
            for k in 0..3 {
                let i = t[k] as usize;
                next[at[i] as usize] = t[(k + 1) % 3];
                next[at[i] as usize + 1] = t[(k + 2) % 3];
                at[i] += 2;
            }
        }
        // A point on the rim, where the free surface meets a wall, looks
        // along the rim only: its neighbours inside the liquid's lid
        // would pull the rim down the wall.
        let rim = self.rim();
        for i in (0..n).filter(|&i| rim[i]) {
            let from = start[i] as usize;
            let own = next[from..at[i] as usize].to_vec();
            let along: Vec<u32> = own.into_iter().filter(|&j| rim[j as usize]).collect();
            if along.is_empty() {
                continue;
            }
            next[from..from + along.len()].copy_from_slice(&along);
            at[i] = start[i] + along.len() as u32;
        }
        let about = |i: usize| &next[start[i] as usize..at[i] as usize];
        let spread = |x: &[f64]| -> Vec<f64> {
            (0..n)
                .map(|i| {
                    let k = about(i).len().max(1) as f64;
                    0.5 * x[i] + 0.5 * about(i).iter().map(|&j| x[j as usize]).sum::<f64>() / k
                })
                .collect()
        };
        for _ in 0..EVEN {
            let moved: Vec<[f64; 3]> = (0..n)
                .map(|i| {
                    let k = about(i).len().max(1) as f64;
                    let p = self.points[i];
                    let m = [0, 1, 2].map(|d| {
                        about(i)
                            .iter()
                            .map(|&j| self.points[j as usize][d])
                            .sum::<f64>()
                            / k
                    });
                    held(i, sub(m, p).map(|x| STEP * x))
                })
                .collect();
            // What the step takes from the liquid about a point is given
            // back along the surface's normal, so a stretch of it keeps
            // its volume and only the bumps go.
            let (normal, area) = self.normals();
            let mut lost: Vec<f64> = (0..n).map(|i| dot(moved[i], normal[i]) * area[i]).collect();
            let mut over = area.clone();
            for _ in 0..6 {
                lost = spread(&lost);
                over = spread(&over);
            }
            for i in 0..n {
                let back = if over[i] > 0.0 {
                    lost[i] / over[i]
                } else {
                    0.0
                };
                let d = add(moved[i], normal[i], -back);
                self.points[i] = add(self.points[i], held(i, d), 1.0);
            }
        }
        // Each shell to its volume: the free surface moves along its
        // normal, as far as half a cell and never through the liquid.
        let mut gone = vec![0.0; self.shells];
        for _ in 0..6 {
            let (normal, area) = self.normals();
            let now = self.volumes();
            let (mut free, mut small) = (vec![0.0; self.shells], vec![f64::INFINITY; self.shells]);
            for i in 0..n {
                let k = self.shell[i] as usize;
                free[k] += area[i];
                small[k] = small[k].min(size[i]);
            }
            let step: Vec<f64> = (0..self.shells)
                .map(|k| {
                    if free[k] <= 0.0 {
                        return 0.0;
                    }
                    let most = (0.5 * small[k]).min(0.5 * now[k].abs() / free[k]);
                    let s = ((want[k] - now[k]) / free[k]).clamp(-most, most);
                    (gone[k] + s).clamp(-0.5 * small[k], 0.5 * small[k]) - gone[k]
                })
                .collect();
            for k in 0..self.shells {
                gone[k] += step[k];
            }
            for i in 0..n {
                let d = held(i, normal[i]);
                // along a wall far enough that the surface itself moves
                // by the step
                let along = dot(d, normal[i]).max(0.25);
                let step = step[self.shell[i] as usize];
                self.points[i] = add(self.points[i], d, step / along);
            }
        }
    }

    /// The normal at each corner of each triangle: smooth over the free
    /// surface and along a wall, with an edge where they meet.
    pub fn shading(&self) -> Vec<[[f32; 3]; 3]> {
        let (free, _) = self.normals();
        let walls = self.walls();
        let mut lids = vec![[0.0; 3]; self.points.len()];
        for (t, _) in self.tris.iter().zip(&self.lid).filter(|(_, lid)| **lid) {
            let a = area2(&self.points, *t);
            for &i in t {
                lids[i as usize] = add(lids[i as usize], a, 1.0);
            }
        }
        self.tris
            .iter()
            .zip(&self.lid)
            .map(|(t, &lid)| {
                let flat = unit(area2(&self.points, *t));
                t.map(|i| {
                    let i = i as usize;
                    let n = match (lid, walls[i].len()) {
                        (false, _) => free[i],
                        (true, 1) => unit(lids[i]),
                        _ => flat,
                    };
                    (if dot(n, n) > 0.5 { n } else { flat }).map(|x| x as f32)
                })
            })
            .collect()
    }

    /// Which points lie where the free surface meets a wall.
    fn rim(&self) -> Vec<bool> {
        let mut on = vec![0u8; self.points.len()];
        for (t, &lid) in self.tris.iter().zip(&self.lid) {
            t.iter().for_each(|&i| on[i as usize] |= 1 << u8::from(lid));
        }
        on.into_iter().map(|x| x == 3).collect()
    }

    /// The outward normal at each point and the area about it, of the
    /// free surface where the point is on it.
    pub fn normals(&self) -> (Vec<[f64; 3]>, Vec<f64>) {
        let n = self.points.len();
        let (mut free, mut lids) = (vec![[0.0; 3]; n], vec![[0.0; 3]; n]);
        let mut area = vec![0.0; n];
        for (t, &lid) in self.tris.iter().zip(&self.lid) {
            let a = area2(&self.points, *t);
            let size = dot(a, a).sqrt() / 6.0;
            for &i in t {
                let i = i as usize;
                if lid {
                    lids[i] = add(lids[i], a, 1.0);
                } else {
                    free[i] = add(free[i], a, 1.0);
                    area[i] += size;
                }
            }
        }
        let normal = (0..n)
            .map(|i| unit(if area[i] > 0.0 { free[i] } else { lids[i] }))
            .collect();
        (normal, area)
    }

    /// The directions of the walls each point lies on, walls that turn
    /// only a little taken as one.
    fn walls(&self) -> Vec<Vec<[f64; 3]>> {
        let mut walls: Vec<Vec<[f64; 3]>> = vec![Vec::new(); self.points.len()];
        for (t, _) in self.tris.iter().zip(&self.lid).filter(|(_, lid)| **lid) {
            let a = area2(&self.points, *t);
            if dot(a, a) == 0.0 {
                continue;
            }
            let u = unit(a);
            for &i in t {
                let w = &mut walls[i as usize];
                if w.iter().all(|&x| dot(x, u) < SAME_WALL) {
                    w.push(u);
                }
            }
        }
        walls
    }
}

/// The volume each shell should enclose: what it encloses as cut, and
/// what the cells about it hold more than it fills. Each cell counts for
/// the nearest shell, no more than `reach` cells away; the second result
/// is the liquid too far from any, which is not drawn.
pub(crate) fn wanted(net: &Net, shell: &Shell, filled: &[f64], reach: usize) -> (Vec<f64>, f64) {
    let mut of = vec![u32::MAX; net.cells()];
    for (t, &c) in shell.tris.iter().zip(&shell.cell) {
        // (the net's cells are in the order of the mesh's)
        let Ok(c) = net.cell_id.binary_search(&c) else {
            continue;
        };
        if let Some(x) = of.get_mut(c) {
            *x = (*x).min(shell.shell[t[0] as usize]);
        }
    }
    let mut front: Vec<u32> = (0..net.cells() as u32)
        .filter(|&c| of[c as usize] != u32::MAX)
        .collect();
    for _ in 0..reach {
        let mut more = Vec::new();
        for &c in &front {
            for &f in net.cell_faces.get(c as usize) {
                for o in net.sides[f as usize] {
                    if o != WALL && o != REST && of[o as usize] == u32::MAX {
                        of[o as usize] = of[c as usize];
                        more.push(o);
                    }
                }
            }
        }
        front = more;
    }
    let mut want = shell.volumes();
    let mut lost = 0.0;
    for c in 0..net.cells() {
        let more = (net.alpha[c] - filled[c]) * net.volume[c];
        match want.get_mut(of[c] as usize) {
            Some(w) => *w += more,
            None => lost += more.max(0.0),
        }
    }
    (want, lost)
}
