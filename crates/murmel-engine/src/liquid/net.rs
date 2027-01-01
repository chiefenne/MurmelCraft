//! The cells a liquid surface may pass through, cut out of a mesh: their
//! liquid, corners, faces and tetrahedra, numbered by themselves so the
//! work is on the few cells near the surface and not on the whole mesh.

use murmel_mesh::{Mesh, NO_CELL, par};

/// Lists of ids, one after the other.
#[derive(Default)]
pub(crate) struct Lists {
    start: Vec<u32>,
    ids: Vec<u32>,
}

impl Lists {
    fn new() -> Lists {
        Lists {
            start: vec![0],
            ids: Vec::new(),
        }
    }

    fn push(&mut self, ids: impl IntoIterator<Item = u32>) {
        self.ids.extend(ids);
        self.start.push(self.ids.len() as u32);
    }

    pub fn get(&self, i: usize) -> &[u32] {
        &self.ids[self.start[i] as usize..self.start[i + 1] as usize]
    }

    /// Where list `i` starts among all ids.
    pub fn at(&self, i: usize) -> usize {
        self.start[i] as usize
    }

    pub fn len(&self) -> usize {
        self.start.len() - 1
    }

    /// The lists the other way round: for each id below `n`, the lists
    /// that hold it.
    fn turned(&self, n: usize) -> Lists {
        let mut start = vec![0u32; n + 1];
        for &i in &self.ids {
            start[i as usize + 1] += 1;
        }
        for i in 0..n {
            start[i + 1] += start[i];
        }
        let mut at = start.clone();
        let mut ids = vec![0u32; self.ids.len()];
        for l in 0..self.len() {
            for &i in self.get(l) {
                ids[at[i as usize] as usize] = l as u32;
                at[i as usize] += 1;
            }
        }
        Lists { start, ids }
    }
}

/// No cell on that side of a face: the boundary of the mesh.
pub(crate) const WALL: u32 = u32::MAX;
/// A cell that is not in the net: full or empty like its neighbours here.
pub(crate) const REST: u32 = u32::MAX - 1;

pub(crate) struct Net {
    /// The mesh's own numbers of the net's nodes, faces and cells.
    pub node_id: Vec<u32>,
    pub face_id: Vec<u32>,
    pub cell_id: Vec<u32>,
    pub points: Vec<[f64; 3]>,
    /// The liquid's share of each cell, the cell's volume and middle.
    pub alpha: Vec<f64>,
    pub volume: Vec<f64>,
    pub centre: Vec<[f64; 3]>,
    pub face_centre: Vec<[f64; 3]>,
    /// The cells on the two sides of each face ([`WALL`], [`REST`]).
    pub sides: Vec<[u32; 2]>,
    pub face_nodes: Lists,
    pub cell_faces: Lists,
    pub cell_nodes: Lists,
    pub node_cells: Lists,
    /// How much each cell counts at each of its nodes (by
    /// `cell_nodes`), and the same by `node_cells`, which add up to 1.
    pub node_weight: Vec<f64>,
    /// The tetrahedra of each cell (its middle, a face's middle, an edge
    /// of that face), face by face: each one's share of the cell.
    pub tets: Lists,
    pub tet_share: Vec<f32>,
}

/// Cells with less liquid than this hold none, and those with less gas
/// are full: what a solver's rounding leaves.
pub(crate) const TRACE: f64 = 1e-3;

pub(crate) fn clean(a: f64) -> f64 {
    if !a.is_finite() || a < TRACE {
        0.0
    } else if a > 1.0 - TRACE {
        1.0
    } else {
        a
    }
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [0, 1, 2].map(|d| a[d] - b[d])
}

fn tet_volume(o: [f64; 3], a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> f64 {
    let (a, b, c) = (sub(a, o), sub(b, o), sub(c, o));
    (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
        + a[2] * (b[0] * c[1] - b[1] * c[0]))
        .abs()
        / 6.0
}

/// The cells of `mesh` within `rings` corners of one the surface may
/// pass through: one partly filled, or a full one beside an empty one.
fn near(mesh: &Mesh, alpha: &[f64], rings: usize) -> Vec<bool> {
    let n = mesh.cell_count();
    let class = |c: u32| match alpha[c as usize] {
        0.0 => 0u8,
        1.0 => 2,
        _ => 1,
    };
    let mut on: Vec<bool> = alpha.iter().map(|&a| a > 0.0 && a < 1.0).collect();
    for (&o, &k) in mesh.face_owner.iter().zip(&mesh.face_neighbour) {
        if o != NO_CELL && k != NO_CELL && class(o) != class(k) {
            on[o as usize] = true;
            on[k as usize] = true;
        }
    }
    let mut node = vec![false; mesh.points.len()];
    for _ in 0..rings {
        for c in (0..n).filter(|&c| on[c]) {
            mesh.cell_points(c).for_each(|p| node[p as usize] = true);
        }
        let more = par::collect(n, 1 << 12, |r| {
            r.filter(|&c| !on[c] && mesh.cell_points(c).any(|p| node[p as usize]))
                .collect()
        });
        more.into_iter().for_each(|c: usize| on[c] = true);
    }
    on
}

impl Net {
    /// The net of the liquid `alpha` (by cell, [`clean`]ed) in `mesh`.
    pub fn of(mesh: &Mesh, alpha: &[f64]) -> Net {
        let on = near(mesh, alpha, 3);
        let cell_id: Vec<u32> = (0..mesh.cell_count() as u32)
            .filter(|&c| on[c as usize])
            .collect();
        let mut cell_of = vec![REST; mesh.cell_count()];
        for (i, &c) in cell_id.iter().enumerate() {
            cell_of[c as usize] = i as u32;
        }
        let mut node_of = vec![NO_CELL; mesh.points.len()];
        let mut face_of = vec![NO_CELL; mesh.unique_faces];
        let (mut node_id, mut face_id) = (Vec::new(), Vec::new());
        let (mut face_nodes, mut cell_faces, mut cell_nodes) =
            (Lists::new(), Lists::new(), Lists::new());
        let mut sides = Vec::new();
        for &c in &cell_id {
            let mut faces: Vec<u32> = Vec::new();
            let mut nodes: Vec<u32> = Vec::new();
            for f in mesh.cell(c as usize) {
                if f.len() < 3 || f.id as usize >= face_of.len() {
                    continue;
                }
                let u = f.id as usize;
                for &p in f.nodes {
                    let slot = &mut node_of[p as usize];
                    if *slot == NO_CELL {
                        *slot = node_id.len() as u32;
                        node_id.push(p);
                    }
                    if !nodes.contains(slot) {
                        nodes.push(*slot);
                    }
                }
                if face_of[u] == NO_CELL {
                    face_of[u] = face_id.len() as u32;
                    face_id.push(u as u32);
                    face_nodes.push(f.nodes.iter().map(|&p| node_of[p as usize]));
                    sides.push([mesh.face_owner[u], mesh.face_neighbour[u]].map(|c| {
                        if c == NO_CELL {
                            WALL
                        } else {
                            cell_of[c as usize]
                        }
                    }));
                }
                faces.push(face_of[u]);
            }
            cell_faces.push(faces);
            cell_nodes.push(nodes);
        }
        let points: Vec<[f64; 3]> = node_id.iter().map(|&p| mesh.points[p as usize]).collect();
        let mean = |ids: &[u32]| {
            let k = ids.len().max(1) as f64;
            [0, 1, 2].map(|d| ids.iter().map(|&i| points[i as usize][d]).sum::<f64>() / k)
        };
        let face_centre: Vec<[f64; 3]> = (0..face_nodes.len())
            .map(|f| mean(face_nodes.get(f)))
            .collect();
        let (mut volume, mut centre) = (Vec::new(), Vec::new());
        let mut tet_share: Vec<f32> = Vec::new();
        let mut tets = Lists::new();
        for (i, &c) in cell_id.iter().enumerate() {
            let m = crate::inspect::cell_centroid(mesh, c as usize);
            let from = tet_share.len();
            for &f in cell_faces.get(i) {
                let ring = face_nodes.get(f as usize);
                for (j, &a) in ring.iter().enumerate() {
                    let b = ring[(j + 1) % ring.len()];
                    tet_share.push(tet_volume(
                        m,
                        face_centre[f as usize],
                        points[a as usize],
                        points[b as usize],
                    ) as f32);
                }
            }
            let sum: f64 = tet_share[from..].iter().map(|&v| f64::from(v)).sum();
            if sum > 0.0 {
                tet_share[from..]
                    .iter_mut()
                    .for_each(|v| *v = (f64::from(*v) / sum) as f32);
            }
            tets.start.push(tet_share.len() as u32);
            volume.push(crate::inspect::cell_volume(mesh, c as usize));
            centre.push(m);
        }
        let node_cells = cell_nodes.turned(points.len());
        // The nearer a cell's middle, the more it counts at a node.
        let mut node_weight = vec![0.0; node_cells.ids.len()];
        for (p, at) in points.iter().enumerate() {
            let r = node_cells.at(p)..node_cells.at(p + 1);
            let w = |c: u32| {
                let d = sub(centre[c as usize], *at);
                1.0 / (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-300)
            };
            let sum: f64 = node_cells.get(p).iter().map(|&c| w(c)).sum();
            for (x, &c) in node_weight[r].iter_mut().zip(node_cells.get(p)) {
                *x = w(c) / sum;
            }
        }
        let alpha = cell_id.iter().map(|&c| alpha[c as usize]).collect();
        Net {
            node_id,
            face_id,
            cell_id,
            points,
            alpha,
            volume,
            centre,
            face_centre,
            sides,
            face_nodes,
            cell_faces,
            cell_nodes,
            node_cells,
            node_weight,
            tets,
            tet_share,
        }
    }

    pub fn cells(&self) -> usize {
        self.alpha.len()
    }

    /// The values `cell` at the nodes, each from the cells around it.
    pub fn to_nodes(&self, cell: &[f64]) -> Vec<f64> {
        par::collect(self.points.len(), 1 << 12, |r| {
            r.map(|p| {
                let at = self.node_cells.at(p);
                self.node_cells
                    .get(p)
                    .iter()
                    .enumerate()
                    .map(|(k, &c)| self.node_weight[at + k] * cell[c as usize])
                    .sum()
            })
            .collect()
        })
    }

    /// The plain mean of the nodes' values at each cell.
    pub fn to_cells(&self, node: &[f64]) -> Vec<f64> {
        par::collect(self.cells(), 1 << 12, |r| {
            r.map(|c| {
                let ns = self.cell_nodes.get(c);
                ns.iter().map(|&p| node[p as usize]).sum::<f64>() / ns.len().max(1) as f64
            })
            .collect()
        })
    }
}
