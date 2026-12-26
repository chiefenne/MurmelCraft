//! The wall distance of [`crate::derive`]: the exact distance of each
//! cell centroid to the nearest face of the wall patches, as FoehnCraft
//! writes `wall_distance` (its decisions D48 and D108).
//!
//! The wall faces are split into triangles (a fan about each face's
//! node mean, so a warped polygon is covered as the renderer draws it)
//! and put in the search tree of `mesh-query`, the crate FoehnCraft takes
//! its distances from. The cells are queried on all threads.
//!
//! The walls are the patches the result's case gives a `wall` condition
//! (FoehnCraft's `[boundary.<name>] type = "wall"` in
//! `case.resolved.toml` beside the result), else the patches whose role
//! is wall, or those you choose.

use std::path::Path;

use mesh_query::{Bvh, SurfaceFaces};
use murmel_mesh::{Mesh, PatchRole};

/// The wall patches FoehnCraft's case beside `result` names: those of
/// `[boundary.<name>]` with `type = "wall"`. `None` without the case or
/// a boundary table.
pub fn case_walls(result: &Path) -> Option<Vec<String>> {
    let file = result.parent()?.join("case.resolved.toml");
    let text = std::fs::read_to_string(file).ok()?;
    let case: toml::Table = toml::from_str(&text).ok()?;
    let b = case.get("boundary")?.as_table()?;
    Some(
        b.iter()
            .filter(|(_, t)| t.get("type").and_then(|v| v.as_str()) == Some("wall"))
            .map(|(n, _)| n.clone())
            .collect(),
    )
}

/// The wall patches of `mesh` when none are named: those of the case
/// beside `result` that the mesh has, else the patches whose role is
/// wall.
pub fn find_walls(mesh: &Mesh, result: Option<&Path>) -> Vec<String> {
    if let Some(named) = result.and_then(case_walls) {
        let have: Vec<String> = named
            .into_iter()
            .filter(|n| mesh.patches.iter().any(|p| &p.name == n))
            .collect();
        if !have.is_empty() {
            return have;
        }
    }
    mesh.patches
        .iter()
        .filter(|p| p.role == PatchRole::Wall)
        .map(|p| p.name.clone())
        .collect()
}

/// The triangles of the walls in a bounding volume hierarchy.
pub struct WallTree(Bvh);

impl WallTree {
    /// The tree of the boundary faces of `mesh` on the patches `walls`;
    /// `None` when they have no face.
    pub fn new(mesh: &Mesh, walls: &[String]) -> Option<WallTree> {
        let on: Vec<bool> = mesh
            .patches
            .iter()
            .map(|p| walls.iter().any(|w| w == &p.name))
            .collect();
        let mut tris: Vec<[[f64; 3]; 3]> = Vec::new();
        for b in 0..mesh.boundary.len() {
            let Some(&p) = mesh.boundary_patch.get(b) else {
                continue;
            };
            if !on.get(p as usize).copied().unwrap_or(false) {
                continue;
            }
            let nodes = mesh.boundary.get(b);
            let at = |i: u32| mesh.points[i as usize];
            match nodes.len() {
                0..=2 => {}
                3 => tris.push([at(nodes[0]), at(nodes[1]), at(nodes[2])]),
                n => {
                    let mut c = [0.0; 3];
                    for &i in nodes {
                        for (d, x) in c.iter_mut().zip(at(i)) {
                            *d += x / n as f64;
                        }
                    }
                    for k in 0..n {
                        tris.push([c, at(nodes[k]), at(nodes[(k + 1) % n])]);
                    }
                }
            }
        }
        if tris.is_empty() {
            return None;
        }
        Some(WallTree(Bvh::build(SurfaceFaces::of_triangles(tris))))
    }

    /// The distance of `x` to the nearest wall triangle.
    pub fn distance(&self, x: [f64; 3]) -> f64 {
        self.0.closest(x).map_or(f64::INFINITY, |c| c.distance)
    }
}

/// The distance of each of `points` to the nearest face of the patches
/// `walls` of `mesh`, on all threads; `None` when those patches have no
/// face.
pub fn wall_distance(mesh: &Mesh, walls: &[String], points: &[[f64; 3]]) -> Option<Vec<f64>> {
    let tree = WallTree::new(mesh, walls)?;
    Some(
        murmel_mesh::par::map(points.len(), 2048, |r| {
            r.map(|i| tree.distance(points[i])).collect::<Vec<_>>()
        })
        .concat(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use mesh_query::closest_on_triangle;

    /// Invariant: the nearest point of a triangle is a vertex, an edge
    /// point or the foot on the face, whichever region the point is in.
    /// Breaks when a region test has its sign the wrong way.
    #[test]
    fn closest_points_of_a_triangle() {
        let t = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
        let near = |p: [f64; 3], want: [f64; 3]| {
            let got = closest_on_triangle(p, &t);
            let off = (0..3).map(|k| (got[k] - want[k]).abs()).fold(0.0, f64::max);
            assert!(off < 1e-12, "{p:?}: {got:?} not {want:?}");
        };
        near([0.2, 0.2, 3.0], [0.2, 0.2, 0.0]);
        near([-1.0, -1.0, 0.0], [0.0; 3]);
        near([2.0, -1.0, 1.0], [1.0, 0.0, 0.0]);
        near([0.5, -2.0, 0.0], [0.5, 0.0, 0.0]);
        near([1.0, 1.0, 0.0], [0.5, 0.5, 0.0]);
        near([-1.0, 0.5, 0.0], [0.0, 0.5, 0.0]);
        // A sliver.
        let s = [[0.0; 3], [1.0, 0.0, 0.0], [2.0, 0.0, 0.0]];
        assert_eq!(closest_on_triangle([1.5, 1.0, 0.0], &s), [1.5, 0.0, 0.0]);
    }

    /// Invariant: the tree finds the same nearest distance as trying
    /// every triangle. Breaks when a box is skipped too early or a
    /// child range is lost in the split.
    #[test]
    fn tree_matches_brute_force() {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-fixtures/openfoam/dual_polyhedra");
        let m = murmel_mesh::read(&p).unwrap();
        let all: Vec<String> = m.patches.iter().map(|p| p.name.clone()).collect();
        let tree = WallTree::new(&m, &all).unwrap();
        let mut seed = 7u64;
        let mut next = || {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (seed >> 11) as f64 / (1u64 << 53) as f64 * 3.0 - 1.0
        };
        for _ in 0..200 {
            let x = [next(), next(), next()];
            let brute = tree.0.brute_force(x).unwrap().distance;
            assert!((tree.distance(x) - brute).abs() < 1e-12, "{x:?}");
        }
    }
}
