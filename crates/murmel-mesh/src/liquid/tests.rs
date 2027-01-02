#![allow(clippy::unwrap_used)]
use super::*;
use std::collections::HashMap;

const NONE: f32 = f32::MAX;

/// A ball of radius 1 about `at`, particles `d` apart and up to a
/// fifth of that off their places (a fixed made-up disorder).
fn ball(d: f32, at: [f32; 3]) -> Vec<[f32; 3]> {
    let m = (1.0 / d) as i32 + 1;
    let mut seed = 7u32;
    let mut off = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        ((seed >> 16) as f32 / 65_536.0 - 0.5) * 0.4 * d
    };
    let mut out = Vec::new();
    for z in -m..=m {
        for y in -m..=m {
            for x in -m..=m {
                let p = [x, y, z].map(|x| x as f32 * d);
                if p.iter().map(|x| x * x).sum::<f32>() < 1.0 {
                    out.push(std::array::from_fn(|k| at[k] + p[k] + off()));
                }
            }
        }
    }
    out
}

/// Particles `d` apart in the box of half widths `half`, off their places
/// by up to 0.15 `d`, those `inside` says.
fn fill(d: f32, half: [f32; 3], inside: impl Fn([f32; 3]) -> bool) -> Vec<[f32; 3]> {
    let m = half.map(|h| (h / d).round() as i32);
    let mut seed = 7u32;
    let mut off = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        ((seed >> 16) as f32 / 65_536.0 - 0.5) * 0.3 * d
    };
    lattice::cube(m.map(|m| -m), m.map(|m| m - 1))
        .map(|c| c.map(|x| (x as f32 + 0.5) * d))
        .filter(|p| inside(*p))
        .map(|p| p.map(|x| x + off()))
        .collect()
}

fn round(p: [f32; 3]) -> f32 {
    p.iter().map(|x| x * x).sum::<f32>()
}

/// The volume the triangles enclose.
fn enclosed(l: &Liquid) -> f64 {
    l.triangles
        .iter()
        .map(|t| {
            let [a, b, c] = t.map(|i| l.points[i as usize].map(f64::from));
            (a[0] * (b[1] * c[2] - b[2] * c[1])
                + a[1] * (b[2] * c[0] - b[0] * c[2])
                + a[2] * (b[0] * c[1] - b[1] * c[0]))
                / 6.0
        })
        .sum()
}

/// Every edge has one triangle on each side, turned the same way.
fn closed(t: &[[u32; 3]]) -> bool {
    let mut edges: HashMap<(u32, u32), i32> = HashMap::new();
    for t in t {
        for k in 0..3 {
            *edges.entry((t[k], t[(k + 1) % 3])).or_default() += 1;
        }
    }
    edges
        .iter()
        .all(|((a, b), n)| edges.get(&(*b, *a)) == Some(n))
}

/// Invariant: whatever the liquid's shape, down to a thread one particle
/// thick, the surface is closed, encloses the particles' volume to 1 %,
/// and has as many pieces as the liquid: what hangs together is not torn,
/// what is apart is not joined, a hole inside stays one. Breaks if the
/// level stopped following the liquid (a thread of two kept a third of
/// its volume at one fixed level), pieces that share a cell were joined,
/// or blocks were stitched wrongly; no other test has thin liquid.
#[test]
fn thin_liquid_keeps_its_volume_and_its_pieces() {
    let all = |_: [f32; 3]| true;
    let ball = |p: [f32; 3]| round(p) < 12.0;
    let mut two = fill(1.0, [4.0; 3], ball);
    let n = two.len();
    for i in 0..n {
        two.push([two[i][0] + 9.0, two[i][1], two[i][2]]);
    }
    let line = |p: [f32; 3]| p[1] > 0.0 && p[2] > 0.0;
    // (name, particles, pieces, bubbles, whether it is thin)
    let cases = [
        ("drop of 8", fill(1.0, [1.0; 3], all), 1, 0, None),
        ("line", fill(1.0, [20.0, 1.0, 1.0], line), 1, 0, Some(true)),
        ("thread", fill(1.0, [20.0, 1.0, 1.0], all), 1, 0, None),
        (
            "film",
            fill(1.0, [15.0, 15.0, 1.0], |p| p[2] > 0.0),
            1,
            0,
            Some(true),
        ),
        (
            "sheet",
            fill(1.0, [15.0, 15.0, 2.0], all),
            1,
            0,
            Some(false),
        ),
        ("two balls", two, 2, 0, Some(false)),
        (
            "ball with a hole",
            fill(1.0, [9.0; 3], |p| round(p) < 80.0 && round(p) > 6.0),
            1,
            1,
            Some(false),
        ),
    ];
    for (name, p, pieces, bubbles, thin) in cases {
        for cells in [1, 2, 4] {
            let l = Grid::new(&p, |_| true, |_| 1.0, cells).surface();
            assert!(closed(&l.triangles), "{name} {cells}");
            let v = enclosed(&l) / p.len() as f64;
            assert!((v - 1.0).abs() < 0.01, "{name} {cells}: {v}");
            let f = l.facts;
            assert!((f.drawn - enclosed(&l)).abs() < 0.01 * f.volume, "{name}");
            // (a lattice as coarse as the particles may tear a thread of one)
            if cells > 1 || thin != Some(true) {
                assert_eq!((f.pieces, f.bubbles), (pieces, bubbles), "{name} {cells}");
            }
            assert_eq!(f.lost, 0.0);
            if let Some(thin) = thin {
                assert_eq!(f.thin > 0.5, thin, "{name}: {}", f.thin);
            }
        }
    }
}

/// Invariant: with particles of two sizes, eight times the volume each on
/// one side, the surface holds both sides' volume and runs on flat from
/// one to the other. Breaks if one width or one volume were taken for
/// all, which would pinch or swell one side; every other test has one
/// size.
#[test]
fn two_sizes_of_particles() {
    let half = [20.0, 8.0, 8.0];
    let mut p = fill(2.0, half, |p| p[0] > 0.0);
    let large = p.len();
    p.extend(fill(1.0, half, |p| p[0] < 0.0));
    let volume = |i: usize| if i < large { 8.0 } else { 1.0 };
    let l = Grid::new(&p, |_| true, volume, 2).surface();
    assert!(closed(&l.triangles));
    let want = 40.0 * 16.0 * 16.0;
    assert!((enclosed(&l) / want - 1.0).abs() < 0.01);
    assert_eq!((l.facts.pieces, l.facts.bubbles), (1, 0));
    // the top, away from its edges
    for q in &l.points {
        if q[0].abs() < 15.0 && q[1].abs() < 4.0 && q[2] > 0.0 {
            assert!((q[2] - 8.0).abs() < 0.45, "{q:?}");
        }
    }
    // The large particles' bumps are smoothed further than the small
    // ones' (0.061; 0.093 with the same rounds for both).
    let top = l
        .points
        .iter()
        .filter(|q| (4.0..15.0).contains(&q[0]) && q[1].abs() < 4.0 && q[2] > 0.0);
    let (n, sum) = top.fold((0.0f32, 0.0), |(n, s), q| {
        (n + 1.0, s + (q[2] - 8.0).powi(2))
    });
    let rms = (sum / n).sqrt();
    assert!(rms < 0.075, "{rms}");
}

/// Invariant: the surface of a ball of loose particles is a sphere to a
/// sixth of a spacing (rms), its normals point outward, at every detail,
/// also across blocks at negative places. Breaks if the smoothing left
/// the particles' bumps or the normals turned; the volume alone cannot
/// tell.
#[test]
fn a_ball_is_round() {
    let d = 0.08f32;
    let at = [-3.0, 0.1, 5.0];
    let p = ball(d, at);
    for cells in [1, 2, 4] {
        let l = Grid::new(&p, |_| true, |_| d * d * d, cells).surface();
        let r: Vec<f32> = l
            .points
            .iter()
            .map(|p| (0..3).map(|k| (p[k] - at[k]).powi(2)).sum::<f32>().sqrt())
            .collect();
        let mean = r.iter().sum::<f32>() / r.len() as f32;
        let rms = (r.iter().map(|r| (r - mean).powi(2)).sum::<f32>() / r.len() as f32).sqrt();
        assert!(rms < d / 6.0, "{cells}: {}", rms / d);
        for (p, n) in l.points.iter().zip(&l.normals) {
            assert!((0..3).map(|k| (p[k] - at[k]) * n[k]).sum::<f32>() > 0.9);
        }
    }
}

/// Invariant: a particle alone is a closed round drop of its volume, and
/// particles left out, without a place or without a volume leave none.
/// Breaks if a spray's single particles vanished or were left open.
#[test]
fn a_particle_alone_is_a_drop() {
    let p = [
        [0.0; 3],
        [100.0, 0.0, 0.0],
        [f32::NAN, 0.0, 0.0],
        [0.0, 50.0, 0.0],
    ];
    let volume = |i: usize| if i == 3 { 0.0 } else { 2.0 };
    let g = Grid::new(&p, |i| i != 1, volume, 2);
    let l = g.surface();
    assert!(closed(&l.triangles));
    assert!((enclosed(&l) - 2.0).abs() < 1e-3, "{}", enclosed(&l));
    let far = l.points.iter().map(|p| round(*p).sqrt());
    assert!(far.clone().all(|r| (r - 0.84).abs() < 0.05));
    assert_eq!((l.facts.pieces, l.facts.thin), (1, 1.0));
    assert_eq!(
        g.values(&l, &[7.0, 1.0, 1.0, 1.0], NONE),
        vec![7.0; l.points.len()]
    );
    let l = Grid::new(&p, |_| false, volume, 2).surface();
    assert!(l.points.is_empty() && l.triangles.is_empty());
}

/// Invariant: values on the surface and the section are means of the
/// particles near: a uniform field stays uniform, a linear one is
/// right inside to half a spacing, a particle without a
/// value is passed over; the section covers the disc where the plane
/// cuts the ball. Breaks if the weights of the values and of the
/// surface came apart.
#[test]
fn values_and_the_section() {
    let d = 0.08f32;
    let p = ball(d, [0.0; 3]);
    let g = Grid::new(&p, |_| true, |_| d * d * d, 2);
    let l = g.surface();
    let mut same = vec![4.0f32; p.len()];
    same[5] = NONE;
    assert!(
        g.values(&l, &same, NONE)
            .iter()
            .all(|v| (v - 4.0).abs() < 1e-4)
    );
    assert!(
        g.values(&l, &vec![NONE; p.len()], NONE)
            .iter()
            .all(|v| *v == NONE)
    );
    let x: Vec<f32> = p.iter().map(|p| p[0] + 2.0 * p[1]).collect();
    let s = g.section([0.6, 0.0, 0.8], 0.3, Some(&x), NONE);
    let mut area = 0.0;
    for t in &s.triangles {
        let [a, b, c] = t.map(|i| s.points[i as usize]);
        let u: [f32; 3] = std::array::from_fn(|k| b[k] - a[k]);
        let v: [f32; 3] = std::array::from_fn(|k| c[k] - a[k]);
        area += 0.5 * (0.6 * (u[1] * v[2] - u[2] * v[1]) + 0.8 * (u[0] * v[1] - u[1] * v[0]));
    }
    let disc = std::f32::consts::PI * 0.91;
    assert!((area / disc - 1.0).abs() < 0.03, "{}", area / disc);
    for (q, v) in s.points.iter().zip(&s.values) {
        assert!((0.6 * q[0] + 0.8 * q[2] - 0.3).abs() < 1e-5);
        if q.iter().map(|x| x * x).sum::<f32>().sqrt() < 1.0 - 3.0 * d {
            assert!((v - q[0] - 2.0 * q[1]).abs() < 0.5 * d, "{v} at {q:?}");
        }
    }
}

/// Invariant: the surface is the same on one thread as on several.
/// Breaks if a vertex's number depended on how the blocks are shared
/// out.
#[test]
fn threads_agree() {
    let p = ball(0.1, [0.0; 3]);
    let on = |n| par::with_threads(n, || Grid::new(&p, |_| true, |_| 1e-3, 2).surface());
    let (a, b) = (on(1), on(3));
    assert_eq!((a.points, a.triangles), (b.points, b.triangles));
}
