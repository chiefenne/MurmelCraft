//! Made-up test shapes (an airfoil, a duct bend in the plane, the same
//! bend as STL files) and two blockings built on them with the same
//! operations the window calls. The cloud check saves them and lets
//! KoflCraft's block mesher grid them.

use std::path::{Path, PathBuf};

use crate::curves::{Curve2, Frame3, P2, diagonal, dist};
use crate::model::{Ctx, Doc, Pick, Tie, add_quad, split};

/// A NACA four-digit section in Selig order with a sharp trailing edge.
pub fn naca4(code: &str, n: usize) -> Vec<P2> {
    let d: Vec<f64> = code.chars().filter_map(|c| c.to_digit(10)).map(f64::from).collect();
    let (m, p, t) = if d.len() == 4 {
        (d[0] / 100.0, d[1] / 10.0, (10.0 * d[2] + d[3]) / 100.0)
    } else {
        (0.02, 0.4, 0.12)
    };
    let side = |x: f64, upper: bool| {
        let yt = 5.0 * t * (0.2969 * x.sqrt() - 0.1260 * x - 0.3516 * x * x + 0.2843 * x.powi(3) - 0.1036 * x.powi(4));
        let (yc, slope) = if p <= 0.0 {
            (0.0, 0.0)
        } else if x < p {
            (m / (p * p) * (2.0 * p * x - x * x), 2.0 * m / (p * p) * (p - x))
        } else {
            (
                m / ((1.0 - p) * (1.0 - p)) * (1.0 - 2.0 * p + 2.0 * p * x - x * x),
                2.0 * m / ((1.0 - p) * (1.0 - p)) * (p - x),
            )
        };
        let th = slope.atan();
        if upper {
            [x - yt * th.sin(), yc + yt * th.cos()]
        } else {
            [x + yt * th.sin(), yc - yt * th.cos()]
        }
    };
    let x = |i: usize| 0.5 * (1.0 - (std::f64::consts::PI * i as f64 / n as f64).cos());
    let mut pts: Vec<P2> = (0..=n).rev().map(|i| side(x(i), true)).collect();
    pts.extend((1..=n).map(|i| side(x(i), false)));
    pts
}

const R_INNER: f64 = 1.0;
const R_OUTER: f64 = 1.6;
const LEG: f64 = 1.0;

/// The two walls of a duct bend in the plane, from inlet to outlet, with
/// the same number of points: a straight leg, a quarter circle, a leg.
pub fn elbow_walls(n: usize) -> (Vec<P2>, Vec<P2>) {
    let wall = |r: f64| {
        let mut w = vec![[-LEG, -r]];
        for i in 0..=n {
            let a = (270.0 + 90.0 * i as f64 / n as f64).to_radians();
            w.push([r * a.cos(), r * a.sin()]);
        }
        w.push([r, LEG]);
        w
    };
    (wall(R_INNER), wall(R_OUTER))
}

pub fn elbow_outline(n: usize) -> Vec<P2> {
    let (inner, outer) = elbow_walls(n);
    let mut pts = inner;
    pts.extend(outer.into_iter().rev());
    pts
}

type Tri = [[f64; 3]; 3];

fn quad(a: [f64; 3], b: [f64; 3], c: [f64; 3], d: [f64; 3]) -> [Tri; 2] {
    [[a, b, c], [a, c, d]]
}

/// The bend as a flat sheet (its outline is the 2D domain) or, with a
/// height, as a closed duct (a cut across z gives the same outline).
pub fn elbow_triangles(n: usize, height: Option<f64>) -> Vec<Tri> {
    let (inner, outer) = elbow_walls(n);
    let at = |p: P2, z: f64| [p[0], p[1], z];
    let mut t = Vec::new();
    let mut cap = |z: f64| {
        for i in 0..inner.len() - 1 {
            t.extend(quad(at(inner[i], z), at(inner[i + 1], z), at(outer[i + 1], z), at(outer[i], z)));
        }
    };
    cap(0.0);
    if let Some(h) = height {
        cap(h);
        let outline = elbow_outline(n);
        for i in 0..outline.len() {
            let (p, q) = (outline[i], outline[(i + 1) % outline.len()]);
            t.extend(quad(at(p, 0.0), at(q, 0.0), at(q, h), at(p, h)));
        }
    }
    t
}

fn stl_text(name: &str, tris: &[Tri]) -> String {
    let mut s = format!("solid {name}\n");
    for t in tris {
        let (u, v): ([f64; 3], [f64; 3]) = (
            std::array::from_fn(|k| t[1][k] - t[0][k]),
            std::array::from_fn(|k| t[2][k] - t[0][k]),
        );
        let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-300);
        s += &format!(" facet normal {} {} {}\n  outer loop\n", n[0] / l, n[1] / l, n[2] / l);
        for p in t {
            s += &format!("   vertex {} {} {}\n", p[0], p[1], p[2]);
        }
        s += "  endloop\n endfacet\n";
    }
    s + &format!("endsolid {name}\n")
}

/// Write the made-up shapes as files, to try every way in.
pub fn write_shapes(dir: &Path) -> Result<Vec<PathBuf>, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let pairs = |pts: &[P2]| pts.iter().map(|p| format!("{:.8} {:.8}\n", p[0], p[1])).collect::<String>();
    let mut closed = elbow_outline(18);
    closed.push(closed[0]);
    let files = [
        (
            "naca2412.dat",
            format!("NACA 2412 (made up for the blocking prototype)\n{}", pairs(&naca4("2412", 60))),
        ),
        ("elbow.txt", format!("elbow\n{}", pairs(&closed))),
        ("elbow-flat.stl", stl_text("elbow_flat", &elbow_triangles(18, None))),
        ("elbow-duct.stl", stl_text("elbow_duct", &elbow_triangles(18, Some(0.5)))),
    ];
    let mut out = Vec::new();
    for (name, text) in files {
        let p = dir.join(name);
        std::fs::write(&p, text).map_err(|e| format!("{}: {e}", p.display()))?;
        out.push(p);
    }
    Ok(out)
}

/// A built-in shape by name: its curves, the plane and what it is.
pub fn builtin(shape: &str, corner_deg: f64) -> Option<(Vec<Curve2>, Frame3, String)> {
    let (name, pts, closed) = match shape {
        "airfoil" => ("NACA 2412", naca4("2412", 60), false),
        "elbow" => ("elbow", elbow_outline(18), true),
        _ => return None,
    };
    let span = 0.1 * diagonal(&pts);
    let curve = Curve2::new(name, pts, closed, corner_deg)?;
    Some((vec![curve], Frame3::xy(span), format!("built-in shape {shape}")))
}

/// The tie of a point that should lie on curve 0: a corner of the curve
/// when one is there, else the closest point of the curve.
pub fn tie_near(curves: &[Curve2], p: P2) -> (P2, Tie) {
    let c = &curves[0];
    let tol = 1e-6 * c.length();
    if let Some(&i) = c.corners.iter().find(|&&i| dist(c.pts[i], p) < tol) {
        return (c.pts[i], Tie::Corner { curve: 0, point: i });
    }
    let (s, on, _) = c.closest(p);
    (on, Tie::Curve { curve: 0, s })
}

/// The corner of the blocking at a point.
pub fn corner_at(doc: &Doc, cx: &Ctx, p: P2) -> Option<usize> {
    doc.tops().keys().copied().find(|&v| dist(doc.p2(cx.frame, v), p) < 1e-9)
}

/// A corner that exists at that point, else a new one tied to the curve.
fn shared(doc: &Doc, cx: &Ctx, p: P2) -> Pick {
    let (on, tie) = tie_near(cx.curves, p);
    corner_at(doc, cx, on).map_or(Pick::New(on, tie), Pick::Old)
}

fn free(doc: &Doc, cx: &Ctx, p: P2) -> Pick {
    corner_at(doc, cx, p).map_or(Pick::New(p, Tie::Free), Pick::Old)
}

/// Four blocks along the bend, each with two corners on either wall, then
/// one split along the duct and one across it.
pub fn demo_elbow(cx: &Ctx) -> Result<Doc, String> {
    let (inner, outer) = elbow_walls(18);
    let stations = [0, 1, 10, 19, 20];
    let mut doc = Doc::empty();
    for w in stations.windows(2) {
        let picks = [
            shared(&doc, cx, inner[w[0]]),
            shared(&doc, cx, inner[w[1]]),
            shared(&doc, cx, outer[w[1]]),
            shared(&doc, cx, outer[w[0]]),
        ];
        doc = add_quad(&doc, cx, &picks)?;
    }
    let (i0, o0) = (corner_at(&doc, cx, inner[0]), corner_at(&doc, cx, outer[0]));
    let (i0, o0) = (i0.ok_or("no inlet corner")?, o0.ok_or("no inlet corner")?);
    doc = split(&doc, cx, i0, o0, 0.5)?;
    let a = corner_at(&doc, cx, inner[1]).ok_or("no corner at the start of the bend")?;
    let b = corner_at(&doc, cx, inner[10]).ok_or("no corner in the middle of the bend")?;
    split(&doc, cx, a, b, 0.5)
}

/// Five blocks round the airfoil: four with one edge on the section and a
/// fifth behind the trailing edge that closes the ring.
pub fn demo_airfoil(cx: &Ctx) -> Result<Doc, String> {
    let te = [1.0, 0.0];
    let (upper, nose, lower) = ([0.3, 0.3], [-0.2, 0.0], [0.3, -0.3]);
    let (far_ur, far_u, far_f) = ([1.8, 0.7], [0.3, 1.2], [-0.9, 0.0]);
    let (far_l, far_lr, wake) = ([0.3, -1.2], [1.8, -0.7], [2.6, 0.0]);
    let mut doc = Doc::empty();
    let rings = [
        (te, far_ur, far_u, upper),
        (upper, far_u, far_f, nose),
        (nose, far_f, far_l, lower),
        (lower, far_l, far_lr, te),
    ];
    for (a, b, c, d) in rings {
        let picks = [shared(&doc, cx, a), free(&doc, cx, b), free(&doc, cx, c), shared(&doc, cx, d)];
        doc = add_quad(&doc, cx, &picks)?;
    }
    let picks = [
        shared(&doc, cx, te),
        free(&doc, cx, far_lr),
        free(&doc, cx, wake),
        free(&doc, cx, far_ur),
    ];
    add_quad(&doc, cx, &picks)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{History, Route, Way, cycle_route, delete_block, move_corner, open, preview_grid, resolve, save, set_count, weld};
    use mesh_engine::block::check;

    fn ctx<'a>(curves: &'a [Curve2], frame: &'a Frame3) -> Ctx<'a> {
        Ctx {
            curves,
            frame,
            cells: 4,
            smart: true,
        }
    }

    /// The bend: wall edges follow the walls, cross edges stay straight,
    /// and both splits run through their whole chain.
    #[test]
    fn the_elbow_blocking_passes_koflcrafts_check() {
        let (curves, frame, _) = builtin("elbow", 30.0).unwrap();
        let cx = ctx(&curves, &frame);
        let doc = demo_elbow(&cx).unwrap();
        // 4 blocks, split along the duct (8), then one station across (10).
        assert_eq!(doc.file.blocks.len(), 10);
        let report = check(&doc.file).unwrap();
        assert_eq!(report["blocks"], 10);
        // The outline is one curve, inlet and outlet included, so every
        // outer edge lies on it: all of them are wall here.
        let names: Vec<&str> = doc.file.patches.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["wall", "symmetry_low", "symmetry_high"]);
        // Every block keeps its lower face in the plane.
        for b in &doc.file.blocks {
            assert!(b.vertices[..4].iter().all(|&v| frame.to2(doc.file.vertices[v]).1 == 0.0));
            assert!(b.vertices[4..].iter().all(|&v| frame.to2(doc.file.vertices[v]).1 == frame.span));
        }
        // The corner the second split made on the inner wall is tied to it.
        let on_wall = doc.ties.values().filter(|t| matches!(t, Tie::Curve { .. })).count();
        assert!(on_wall >= 8, "{on_wall}");
        // The split along the duct cut the inlet edge in two.
        let (i0, o0) = (
            corner_at(&doc, &cx, [-1.0, -1.0]).unwrap(),
            corner_at(&doc, &cx, [-1.0, -1.6]).unwrap(),
        );
        assert!(!doc.edges().contains(&crate::model::key(i0, o0)));
        // Six stations: five edges on either wall, two each on inlet and
        // outlet follow the curve; the cross edges inside stay straight.
        let follow = doc
            .edges()
            .into_iter()
            .filter(|&(a, b)| matches!(resolve(&doc, &cx, a, b), Way::Follow { .. }))
            .count();
        assert_eq!(follow, 14);
        assert_eq!(doc.edges().len() - follow, 5 + 8);
        assert!(!preview_grid(&doc, &cx, 0).is_empty());
    }

    /// The airfoil ring closes on itself: the last block reuses three
    /// corners and takes its counts from the ring.
    #[test]
    fn the_airfoil_ring_closes_and_saves() {
        let (curves, frame, source) = builtin("airfoil", 30.0).unwrap();
        let cx = ctx(&curves, &frame);
        let doc = demo_airfoil(&cx).unwrap();
        assert_eq!(doc.file.blocks.len(), 5);
        assert_eq!(doc.tops().len(), 10);
        check(&doc.file).unwrap();
        let dir = std::env::temp_dir().join(format!("blockproto-test-{}", std::process::id()));
        let path = dir.join("topo.json");
        save(&doc, &cx, &source, &path).unwrap();
        let (back, side) = open(&path).unwrap();
        assert_eq!(back, doc);
        assert_eq!(side.unwrap().frame, frame);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Two blocks started apart are joined by welding their corners; the
    /// counts of the joined chains agree afterwards.
    #[test]
    fn welding_joins_two_blocks() {
        let (curves, frame, _) = builtin("elbow", 30.0).unwrap();
        let mut cx = ctx(&curves, &frame);
        let free = |x: f64, y: f64| Pick::New([x, y], Tie::Free);
        let one = add_quad(
            &Doc::empty(),
            &cx,
            &[free(3.0, 0.0), free(4.0, 0.0), free(4.0, 1.0), free(3.0, 1.0)],
        )
        .unwrap();
        cx.cells = 6;
        let two = add_quad(&one, &cx, &[free(4.2, 0.0), free(5.0, 0.0), free(5.0, 1.0), free(4.2, 1.0)]).unwrap();
        assert_eq!(two.tops().len(), 8);
        let at = |d: &Doc, x: f64, y: f64| corner_at(d, &cx, [x, y]).unwrap();
        let w = weld(&two, &cx, at(&two, 4.2, 0.0), at(&two, 4.0, 0.0)).unwrap();
        let w = weld(&w, &cx, at(&w, 4.2, 1.0), at(&w, 4.0, 1.0)).unwrap();
        assert_eq!(w.tops().len(), 6);
        assert_eq!(check(&w.file).unwrap()["shared_block_faces"], 1);
        assert_eq!(w.file.blocks[1].cells[1], 4, "the joined chain takes the first block's count");
        // Welding two corners of one block is refused.
        assert!(weld(&w, &cx, at(&w, 3.0, 0.0), at(&w, 3.0, 1.0)).is_err());
        // A block between two blocks: four old corners.
        let gap = add_quad(
            &two,
            &cx,
            &[
                Pick::Old(at(&two, 4.0, 0.0)),
                Pick::Old(at(&two, 4.2, 0.0)),
                Pick::Old(at(&two, 4.2, 1.0)),
                Pick::Old(at(&two, 4.0, 1.0)),
            ],
        )
        .unwrap();
        assert_eq!(gap.file.blocks.len(), 3);
        assert_eq!(check(&gap.file).unwrap()["shared_block_faces"], 2);
        assert_eq!(gap.file.blocks[1].cells[1], 4, "the chain through the gap has one count");
    }

    /// Moves, routes, counts, deleting and the history.
    #[test]
    fn edits_and_undo() {
        let (curves, frame, _) = builtin("airfoil", 30.0).unwrap();
        let cx = ctx(&curves, &frame);
        let doc = demo_airfoil(&cx).unwrap();
        let te = corner_at(&doc, &cx, [1.0, 0.0]).unwrap();
        let far = corner_at(&doc, &cx, [1.8, 0.7]).unwrap();
        // A move that turns a block inside out is refused by KoflCraft's check.
        assert!(move_corner(&doc, &cx, far, [-3.0, -3.0], Tie::Free).is_err());
        let moved = move_corner(&doc, &cx, far, [1.9, 0.8], Tie::Free).unwrap();
        assert_eq!(moved.p2(&frame, far), [1.9, 0.8]);
        // The edge from the trailing edge along the upper side: straight,
        // then the default again.
        let (upper, _) = tie_near(&curves, [0.3, 0.3]);
        let u = corner_at(&doc, &cx, upper).unwrap();
        assert!(matches!(resolve(&doc, &cx, te, u), Way::Follow { .. }));
        // The long way round the section would fold the block, so Tab
        // passes it over and goes on to straight.
        let (s, passed_over) = cycle_route(&doc, &cx, te, u).unwrap();
        assert!(passed_over);
        assert_eq!(s.route(te, u), Route::Straight);
        assert_eq!(resolve(&s, &cx, te, u), Way::Straight);
        let (back, passed_over) = cycle_route(&s, &cx, te, u).unwrap();
        assert!(!passed_over);
        assert_eq!(back.route(te, u), Route::Auto);
        assert_eq!(back, doc);
        let more = set_count(&doc, &cx, te, far, 7).unwrap();
        assert!(more.file.blocks.iter().all(|b| b.cells[0] == 7 || b.cells[1] == 7));
        let less = delete_block(&doc, &cx, 4).unwrap();
        assert_eq!(less.file.blocks.len(), 4);
        assert_eq!(less.tops().len(), 9, "the wake corner went with its block");
        let mut h = History::new(Doc::empty());
        h.push(doc.clone());
        h.push(less);
        assert!(h.undo() && h.doc() == &doc);
        assert!(h.redo() && h.doc().file.blocks.len() == 4);
        assert!(!h.redo());
    }

    /// The STL ways in give the same outline as the curve file.
    #[test]
    fn stl_cut_and_outline_give_the_bend() {
        let dir = std::env::temp_dir().join(format!("blockproto-shapes-{}", std::process::id()));
        let files = write_shapes(&dir).unwrap();
        let want = Curve2::new("e", elbow_outline(18), true, 30.0).unwrap();
        for f in &files[1..] {
            let (curves, frame, how) = crate::curves::load(f, None, 30.0).unwrap();
            assert_eq!(curves.len(), 1, "{how}");
            let c = &curves[0];
            assert!(c.closed, "{how}");
            assert_eq!(c.corners.len(), 4, "{how}");
            assert!((c.length() - want.length()).abs() < 1e-6, "{how}: {} {}", c.length(), want.length());
            assert_eq!(frame.n, [0.0, 0.0, 1.0]);
        }
        let (foil, _, _) = crate::curves::load(&files[0], None, 30.0).unwrap();
        assert!(foil[0].closed && foil[0].corners.len() == 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
