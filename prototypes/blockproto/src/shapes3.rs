//! The made-up shapes of the 3D rounds: a square duct and a round pipe,
//! each a straight leg, a quarter bend and a straight leg, open at both
//! ends. Nothing here comes from a real part.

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

pub fn builtin(shape: &str) -> Option<Vec<[V3; 3]>> {
    match shape {
        "duct" => Some(duct(16)),
        "pipe" => Some(pipe(48, 32)),
        _ => None,
    }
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
