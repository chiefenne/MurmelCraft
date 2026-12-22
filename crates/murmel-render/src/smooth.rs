//! Smooth shading (the maintainer's cards of 2026-12-22: Phong shading
//! with sharp edges kept, always on with a switch): the normal of each
//! face corner from the faces that meet at its point.
//!
//! Phong's interpolation (Phong 1975, "Illumination for computer
//! generated pictures") lights every pixel with a normal blended
//! between the corners; the fragment shader already lights per pixel,
//! so only the corners' normals are missing. The faces round a point
//! fall into smooth groups: two belong together when they share an edge
//! there and are within the crease angle of each other. Each group gets
//! one normal, the mean of its faces' weighted by their corner angles
//! (Thürmer and Wüthrich 1998, "Computing vertex normals from
//! polygonal facets"), so a sharp edge stays sharp and a curved surface
//! has no seams where two faces of a group meet only at the point.

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, DefaultHasher};

/// The smooth normals of `positions` with face normals `normals` (one
/// per corner, the same length) drawn by the triangles `indices` (into
/// them), corners at the same point being one point of the surface and
/// an edge whose faces are more than `crease_deg` apart staying sharp.
pub(crate) fn smooth_normals(
    positions: &[[f32; 3]],
    normals: &[[f32; 3]],
    indices: &[u32],
    crease_deg: f32,
) -> Vec<[f32; 3]> {
    let n = positions.len().min(normals.len());
    // the point of each corner (corners at one place share it) and the
    // corners at each point, as linked lists
    const END: u32 = u32::MAX;
    let mut head: HashMap<[u32; 3], u32, BuildHasherDefault<DefaultHasher>> =
        HashMap::with_capacity_and_hasher(n, Default::default());
    let mut next = vec![END; n];
    let mut point = vec![0u32; n];
    let key = |p: [f32; 3]| p.map(|x| (x + 0.0).to_bits()); // -0 as 0
    for i in 0..n {
        let k = key(positions[i]);
        let before = head.insert(k, i as u32);
        next[i] = before.unwrap_or(END);
        point[i] = before.map_or(i as u32, |b| point[b as usize]);
    }
    // each corner's angle (a polygon's fan of triangles adds up to it)
    // and the points it has edges to
    let mut angle = vec![0.0f32; n];
    let mut start = vec![0u32; n + 1];
    let triangles = || {
        indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| [t[0] as usize, t[1] as usize, t[2] as usize])
            .filter(|c| c.iter().all(|&i| i < n))
    };
    for c in triangles() {
        for k in 0..3 {
            start[c[k] + 1] += 2;
            let p = positions[c[k]];
            let a = sub(positions[c[(k + 1) % 3]], p);
            let b = sub(positions[c[(k + 2) % 3]], p);
            let l = dot(a, a).sqrt() * dot(b, b).sqrt();
            if l > 0.0 {
                angle[c[k]] += (dot(a, b) / l).clamp(-1.0, 1.0).acos();
            }
        }
    }
    for i in 0..n {
        start[i + 1] += start[i];
    }
    let mut to = vec![0u32; start[n] as usize];
    let mut filled = start.clone();
    for c in triangles() {
        for k in 0..3 {
            for other in [c[(k + 1) % 3], c[(k + 2) % 3]] {
                to[filled[c[k]] as usize] = point[other];
                filled[c[k]] += 1;
            }
        }
    }
    let neighbours = |i: usize| &to[start[i] as usize..start[i + 1] as usize];
    let cos = crease_deg.clamp(0.0, 180.0).to_radians().cos();
    let mut out = normals[..n].to_vec();
    let mut group: Vec<usize> = Vec::new();
    let mut root: Vec<usize> = Vec::new();
    for &first in head.values() {
        group.clear();
        let mut i = first;
        while i != END {
            group.push(i as usize);
            i = next[i as usize];
        }
        if group.len() < 2 {
            continue;
        }
        // union the faces that share an edge here and are near enough
        root.clear();
        root.extend(0..group.len());
        fn find(root: &mut [usize], mut a: usize) -> usize {
            while root[a] != a {
                root[a] = root[root[a]];
                a = root[a];
            }
            a
        }
        for a in 0..group.len() {
            for b in a + 1..group.len() {
                let (i, j) = (group[a], group[b]);
                if crease_deg > 0.0
                    && dot(normals[i], normals[j]) >= cos
                    && neighbours(i).iter().any(|x| neighbours(j).contains(x))
                {
                    let (x, y) = (find(&mut root, a), find(&mut root, b));
                    root[x] = y;
                }
            }
        }
        // each smooth group's weighted sum and size, at its root
        let mut sum = vec![([0.0f32; 3], 0usize); group.len()];
        for (a, &i) in group.iter().enumerate() {
            let r = find(&mut root, a);
            let (s, faces) = &mut sum[r];
            *s = std::array::from_fn(|k| s[k] + angle[i] * normals[i][k]);
            *faces += 1;
        }
        for (a, &i) in group.iter().enumerate() {
            let (s, faces) = sum[find(&mut root, a)];
            let len = dot(s, s).sqrt();
            // a face on its own keeps its normal as it is
            if faces > 1 && len > 1e-6 {
                out[i] = s.map(|x| x / len);
            }
        }
    }
    out
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|k| a[k] - b[k])
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: corners at one point blend the normals of faces joined
    /// by edges within the crease angle, weighted by their corner angles,
    /// and faces beyond it keep their own: two quads folded by 20 degrees blend
    /// along the fold to the normal halfway, folded by 90 degrees they
    /// stay flat, and a crease angle of 0 leaves every normal. Breaks
    /// when the crease test or the grouping by point is wrong; the
    /// render tests only see pictures of it.
    #[test]
    fn folds_blend_below_the_crease_angle_only() {
        let fold = |deg: f32| {
            let (s, c) = deg.to_radians().sin_cos();
            // a quad in z = 0 for x in 0..1, a second turned up by `deg`
            let p = vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [1.0, 1.0, 0.0],
                [0.0, 1.0, 0.0],
                [1.0, 0.0, 0.0],
                [1.0 + c, 0.0, s],
                [1.0 + c, 1.0, s],
                [1.0, 1.0, 0.0],
            ];
            let n: Vec<[f32; 3]> = (0..8)
                .map(|i| if i < 4 { [0.0, 0.0, 1.0] } else { [-s, 0.0, c] })
                .collect();
            let tri = vec![0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7];
            (p, n, tri)
        };
        let (p, n, t) = fold(20.0);
        let out = smooth_normals(&p, &n, &t, 30.0);
        let half = 10f32.to_radians();
        for i in [1, 2, 4, 7] {
            assert!((out[i][0] + half.sin()).abs() < 1e-5, "{:?}", out[i]);
            assert!((out[i][2] - half.cos()).abs() < 1e-5);
        }
        assert_eq!(out[0], n[0], "a point of one face keeps its normal");
        assert_eq!(smooth_normals(&p, &n, &t, 0.0), n);
        let (p, n, t) = fold(90.0);
        assert_eq!(smooth_normals(&p, &n, &t, 30.0), n);
    }

    /// Invariant: faces that meet only at a point share its normal when a
    /// chain of near enough edges joins them (the four faces of a flat
    /// pyramid at its apex: neighbours 29 degrees apart, opposite ones 42,
    /// past a crease of 35). Breaks when each face takes only the faces
    /// near its own normal, which draws seams over a curved surface.
    #[test]
    fn a_group_round_a_point_has_one_normal() {
        let (apex, h) = ([0.0f32, 0.0, 0.27], 1.0f32);
        let base = [[h, 0.0, 0.0], [0.0, h, 0.0], [-h, 0.0, 0.0], [0.0, -h, 0.0]];
        let (mut p, mut n, mut t) = (Vec::new(), Vec::new(), Vec::new());
        for k in 0..4 {
            let (a, b) = (base[k], base[(k + 1) % 4]);
            let (u, v) = (sub(a, apex), sub(b, apex));
            let c = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            let l = dot(c, c).sqrt();
            let start = p.len() as u32;
            p.extend([apex, a, b]);
            n.extend([c.map(|x| x / l); 3]);
            t.extend([start, start + 1, start + 2]);
        }
        let opposite = dot(n[0], n[6]).acos().to_degrees();
        let neighbour = dot(n[0], n[3]).acos().to_degrees();
        assert!(
            neighbour < 35.0 && opposite > 35.0,
            "{neighbour} {opposite}"
        );
        let out = smooth_normals(&p, &n, &t, 35.0);
        for k in 0..4 {
            assert!((out[3 * k][2] - 1.0).abs() < 1e-5, "{:?}", out[3 * k]);
        }
    }
}
