//! The made-up shapes of the 3D rounds: a square duct and a round pipe,
//! each a straight leg, a quarter bend and a straight leg, open at both
//! ends, and a tee of square ducts, open at its three ends. Nothing here
//! comes from a real part.

use std::f64::consts::FRAC_PI_2;
use std::path::Path;

use crate::surf::{V3, add3, mul3};

/// Radius of the bend's centre line, half the duct's side, the pipe's
/// radius, and the length of each straight leg.
pub const BEND_R: f64 = 1.3;
pub const DUCT_H: f64 = 0.3;
pub const PIPE_R: f64 = 0.3;
pub const LEG: f64 = 1.0;

/// The centre, the outward direction in the bend's plane and the way
/// along the duct at each station: inlet leg along +x, a quarter turn
/// about the z axis, outlet leg along +y.
pub fn stations(n_leg: usize, n_bend: usize) -> Vec<(V3, V3, V3)> {
    let mut out = Vec::new();
    for k in 0..n_leg {
        out.push((
            [-LEG + LEG * k as f64 / n_leg as f64, -BEND_R, 0.0],
            [0.0, -1.0, 0.0],
            [1.0, 0.0, 0.0],
        ));
    }
    for k in 0..=n_bend {
        let t = FRAC_PI_2 * k as f64 / n_bend as f64;
        out.push((
            [BEND_R * t.sin(), -BEND_R * t.cos(), 0.0],
            [t.sin(), -t.cos(), 0.0],
            [t.cos(), t.sin(), 0.0],
        ));
    }
    for k in 1..=n_leg {
        out.push(([BEND_R, LEG * k as f64 / n_leg as f64, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]));
    }
    out
}

/// A tube whose section is the closed polygon `section` (outward, up).
fn tube(section: &[[f64; 2]], n_leg: usize, n_bend: usize) -> Vec<[V3; 3]> {
    let rings: Vec<Vec<V3>> = stations(n_leg, n_bend)
        .into_iter()
        .map(|(c, e, _)| section.iter().map(|s| add3(c, add3(mul3(e, s[0]), [0.0, 0.0, s[1]]))).collect())
        .collect();
    let m = section.len();
    let mut tris = Vec::new();
    for w in rings.windows(2) {
        for i in 0..m {
            let j = (i + 1) % m;
            tris.push([w[0][i], w[1][i], w[1][j]]);
            tris.push([w[0][i], w[1][j], w[0][j]]);
        }
    }
    tris
}

/// The square duct; `n_bend` steps round the bend.
pub fn duct(n_bend: usize) -> Vec<[V3; 3]> {
    let h = DUCT_H;
    tube(&[[h, -h], [h, h], [-h, h], [-h, -h]], 4, n_bend)
}

/// The round pipe; `n_round` points on its section.
pub fn pipe(n_round: usize, n_bend: usize) -> Vec<[V3; 3]> {
    let section: Vec<[f64; 2]> = (0..n_round)
        .map(|k| {
            let a = std::f64::consts::TAU * k as f64 / n_round as f64;
            [PIPE_R * a.cos(), PIPE_R * a.sin()]
        })
        .collect();
    tube(&section, 6, n_bend)
}

/// Half the side of the tee's ducts, half the length of its main duct
/// and the length of its branch. All are whole steps of `TEE_STEP`, the
/// side of the squares its walls are cut into.
pub const TEE_H: f64 = 0.25;
pub const TEE_HALF: f64 = 1.25;
pub const TEE_BRANCH: f64 = 1.0;
const TEE_STEP: f64 = 0.25;

/// A flat wall from `o`, spanned by `u` and `v` (outwards is u x v), cut
/// into squares so that walls that meet share their points.
fn wall(o: V3, u: V3, v: V3, tris: &mut Vec<[V3; 3]>) {
    let count = |w: V3| (crate::surf::len3(w) / TEE_STEP).round().max(1.0) as usize;
    let (nu, nv) = (count(u), count(v));
    let at = |i: usize, j: usize| add3(o, add3(mul3(u, i as f64 / nu as f64), mul3(v, j as f64 / nv as f64)));
    for i in 0..nu {
        for j in 0..nv {
            tris.push([at(i, j), at(i + 1, j), at(i + 1, j + 1)]);
            tris.push([at(i, j), at(i + 1, j + 1), at(i, j + 1)]);
        }
    }
}

/// The tee: the main duct along x, the branch along +y from its middle.
pub fn tee() -> Vec<[V3; 3]> {
    let (h, l, b) = (TEE_H, TEE_HALF, TEE_BRANCH);
    let mut t = Vec::new();
    // Top and bottom, each a T.
    wall([-l, -h, h], [2.0 * l, 0.0, 0.0], [0.0, 2.0 * h, 0.0], &mut t);
    wall([-h, h, h], [2.0 * h, 0.0, 0.0], [0.0, b, 0.0], &mut t);
    wall([-l, -h, -h], [0.0, 2.0 * h, 0.0], [2.0 * l, 0.0, 0.0], &mut t);
    wall([-h, h, -h], [0.0, b, 0.0], [2.0 * h, 0.0, 0.0], &mut t);
    // The main duct's side away from the branch, and the two parts beside it.
    wall([-l, -h, -h], [2.0 * l, 0.0, 0.0], [0.0, 0.0, 2.0 * h], &mut t);
    wall([-l, h, -h], [0.0, 0.0, 2.0 * h], [l - h, 0.0, 0.0], &mut t);
    wall([h, h, -h], [0.0, 0.0, 2.0 * h], [l - h, 0.0, 0.0], &mut t);
    // The branch's two sides.
    wall([-h, h, -h], [0.0, 0.0, 2.0 * h], [0.0, b, 0.0], &mut t);
    wall([h, h, -h], [0.0, b, 0.0], [0.0, 0.0, 2.0 * h], &mut t);
    t
}

/// The round pipe at the size of a real surface: the same pipe, cut into
/// about a million triangles (720 round it, 700 rings along it). Round 4
/// times every step of the prototype on it.
pub fn pipe_fine() -> Vec<[V3; 3]> {
    let section: Vec<[f64; 2]> = (0..720)
        .map(|k| {
            let a = std::f64::consts::TAU * f64::from(k) / 720.0;
            [PIPE_R * a.cos(), PIPE_R * a.sin()]
        })
        .collect();
    tube(&section, 220, 260)
}

pub const SHAPES: &str = "duct, pipe, tee or finepipe";

pub fn builtin(shape: &str) -> Option<Vec<[V3; 3]>> {
    match shape {
        "duct" => Some(duct(16)),
        "pipe" => Some(pipe(48, 32)),
        "tee" => Some(tee()),
        "finepipe" => Some(pipe_fine()),
        _ => None,
    }
}

/// Writes triangles as an STL: as text up to fifty thousand triangles (a
/// person can read it), as a binary file above (a million triangles are
/// 50 MB binary and five times that as text).
pub fn write_stl_sized(path: &Path, name: &str, tris: &[[V3; 3]]) -> Result<(), String> {
    if tris.len() <= 50_000 {
        return write_stl(path, name, tris);
    }
    let count = u32::try_from(tris.len()).map_err(|_| "too many triangles for an STL")?;
    let mut bytes = Vec::with_capacity(84 + 50 * tris.len());
    let mut header = [0u8; 80];
    let title = format!("binary stl, made-up shape: {name}");
    header[..title.len().min(80)].copy_from_slice(&title.as_bytes()[..title.len().min(80)]);
    bytes.extend_from_slice(&header);
    bytes.extend_from_slice(&count.to_le_bytes());
    for t in tris {
        let n = crate::surf::unit3(crate::surf::cross3(crate::surf::sub3(t[1], t[0]), crate::surf::sub3(t[2], t[0])));
        for v in std::iter::once(&n).chain(t.iter()) {
            for x in v {
                bytes.extend_from_slice(&(*x as f32).to_le_bytes());
            }
        }
        bytes.extend_from_slice(&[0, 0]);
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    std::fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))
}

/// Writes triangles as an ASCII STL.
pub fn write_stl(path: &Path, name: &str, tris: &[[V3; 3]]) -> Result<(), String> {
    use std::fmt::Write as _;
    let mut text = format!("solid {name}\n");
    for t in tris {
        let n = crate::surf::unit3(crate::surf::cross3(crate::surf::sub3(t[1], t[0]), crate::surf::sub3(t[2], t[0])));
        let _ = writeln!(text, " facet normal {} {} {}\n  outer loop", n[0], n[1], n[2]);
        for p in t {
            let _ = writeln!(text, "   vertex {} {} {}", p[0], p[1], p[2]);
        }
        text.push_str("  endloop\n endfacet\n");
    }
    let _ = writeln!(text, "endsolid {name}");
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
}
