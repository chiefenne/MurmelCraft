//! Three blockings in 3D built without a window, with the calls the
//! window makes: the square duct by a section and sweeps, the round pipe
//! as a core with four blocks round it (quads on the wall pulled inwards,
//! the core corner by corner, then the whole front swept), and the tee as
//! three blocks built apart and connected by a bridge. The cloud check
//! saves them and lets KoflCraft's block mesher grid them.

use std::path::Path;

use crate::model3::{
    Ctx3, Doc3, Pick3, add_hex_by_corners, block_on_face, connect, extrude, front_of, on_wall, ring_normal, section_ring, tie_at,
};
use crate::shapes3::{BEND_R, LEG, PIPE_R, TEE_BRANCH, TEE_H, TEE_HALF};
use crate::surf::{Surf, V3, dist3, dot3, mean3, sub3};

pub const CORNER_DEG: f64 = 30.0;

/// The surface of a built-in shape and the name of its STL file.
pub fn builtin(shape: &str) -> Result<(Surf, String), String> {
    let tris = crate::shapes3::builtin(shape).ok_or(format!("the shape is {}", crate::shapes3::SHAPES))?;
    Ok((Surf::new(&tris, CORNER_DEG)?, format!("{shape}.stl")))
}

/// Writes a built-in shape's STL into `dir`, where the topology names it.
pub fn write_builtin(shape: &str, dir: &Path) -> Result<(), String> {
    let tris = crate::shapes3::builtin(shape).ok_or(format!("the shape is {}", crate::shapes3::SHAPES))?;
    crate::shapes3::write_stl_sized(&dir.join(format!("{shape}.stl")), shape, &tris)
}

/// A pick at a point of the surface: the block corner there, else a new
/// corner with the tie the surface gives it.
pub fn pick_at(doc: &Doc3, cx: &Ctx3, p: V3) -> Pick3 {
    let tol = 1e-6 * cx.surf.diag;
    match doc.corners().into_iter().find(|&v| dist3(doc.p(v), p) < tol) {
        Some(v) => Pick3::Old(v),
        None => {
            let (q, tie) = tie_at(cx.surf, p, tol);
            Pick3::New(q, tie)
        }
    }
}

/// The outside face off the wall whose middle lies furthest along `way`.
pub fn end_face(doc: &Doc3, cx: &Ctx3, way: impl Fn(V3) -> f64) -> Option<[usize; 4]> {
    doc.boundary_faces()
        .into_iter()
        .map(|f| f.0)
        .filter(|r| !on_wall(doc, cx, *r))
        .max_by(|a, b| way(mean3(&a.map(|v| doc.p(v)))).total_cmp(&way(mean3(&b.map(|v| doc.p(v))))))
}

/// How far along the duct a point is: the inlet leg, the bend, the outlet leg.
pub fn along(p: V3) -> f64 {
    if p[0] < 0.0 && p[1] < 0.0 {
        p[0]
    } else if p[1] <= 0.0 || p[0] < BEND_R - 0.5 * BEND_R {
        BEND_R * p[0].atan2(-p[1])
    } else {
        BEND_R * std::f64::consts::FRAC_PI_2 + p[1]
    }
}

/// The square duct: a face on the section by the inlet (it snaps to the
/// rim), a block to the start of the bend, three round it, one to the
/// outlet rim.
pub fn demo_duct(cx: &Ctx3) -> Result<Doc3, String> {
    let start = [-LEG + 0.03, -BEND_R, 0.0];
    let ring = section_ring(cx, start, [1.0, 0.0, 0.0], start).ok_or("no section by the inlet")?;
    let mut doc = block_on_face(&Doc3::empty(), cx, &ring.map(|(p, t)| Pick3::New(p, t)), LEG, false)?;
    let third = BEND_R * std::f64::consts::FRAC_PI_2 / 3.0;
    for distance in [third, third, third, LEG + 0.05] {
        let face = end_face(&doc, cx, along).ok_or("no open face")?;
        doc = extrude(&doc, cx, &[face], distance, false)?;
    }
    Ok(doc)
}

/// The round pipe: four quads on the wall by the inlet, each pulled
/// inwards; the core between them corner by corner; then the front of all
/// five swept to the outlet.
pub fn demo_pipe(cx: &Ctx3) -> Result<Doc3, String> {
    let on_wall_at = |x: f64, quarter: usize| {
        let a = std::f64::consts::FRAC_PI_4 + std::f64::consts::FRAC_PI_2 * quarter as f64;
        [x, -BEND_R - PIPE_R * a.cos(), PIPE_R * a.sin()]
    };
    let (x0, x1) = (-LEG, -0.5);
    let mut doc = Doc3::empty();
    for q in 0..4 {
        let quad = [on_wall_at(x0, q), on_wall_at(x0, q + 1), on_wall_at(x1, q + 1), on_wall_at(x1, q)];
        let picks = quad.map(|p| pick_at(&doc, cx, p));
        // Inwards: against the quad's own normal or with it.
        let inwards = sub3([0.5 * (x0 + x1), -BEND_R, 0.0], mean3(&quad));
        let sign = dot3(ring_normal(&quad), inwards).signum();
        doc = block_on_face(&doc, cx, &picks, sign * 0.4 * PIPE_R, false)?;
    }
    let inner: Vec<usize> = doc.corners().into_iter().filter(|&v| !doc.tie(v).on_surface()).collect();
    let eight: [usize; 8] = inner
        .as_slice()
        .try_into()
        .map_err(|_| format!("the core has {} corners, not 8", inner.len()))?;
    doc = add_hex_by_corners(&doc, cx, &eight.map(Pick3::Old))?;
    let quarter = BEND_R * std::f64::consts::FRAC_PI_2;
    for distance in [0.5, quarter / 3.0, quarter / 3.0, quarter / 3.0, LEG + 0.05] {
        let face = end_face(&doc, cx, along).ok_or("no open face")?;
        let front = front_of(&doc, cx, face);
        doc = extrude(&doc, cx, &front, distance, false)?;
    }
    Ok(doc)
}

/// The outside face whose middle lies at `middle`.
pub fn face_at(doc: &Doc3, middle: V3) -> Option<[usize; 4]> {
    let side = |r: &[usize; 4]| dist3(doc.p(r[0]), doc.p(r[1]));
    doc.boundary_faces()
        .into_iter()
        .map(|f| f.0)
        .find(|r| dist3(mean3(&r.map(|v| doc.p(v))), middle) < 0.05 * side(r))
}

/// A block in one leg of the tee: from the section by the rim at `start`
/// (it snaps to the rim) by `length` along `way`, into the duct.
pub fn tee_leg(doc: &Doc3, cx: &Ctx3, start: V3, way: V3, length: f64) -> Result<Doc3, String> {
    let ring = section_ring(cx, start, way, start).ok_or("no section by the rim")?;
    let sign = dot3(ring_normal(&ring.map(|r| r.0)), way).signum();
    block_on_face(doc, cx, &ring.map(|(p, t)| Pick3::New(p, t)), sign * length, false)
}

/// Where the three legs of the tee start, which way they run and how long
/// they are up to the junction: left, right, branch.
pub fn tee_legs() -> [(V3, V3, f64); 3] {
    let (h, l, b) = (TEE_H, TEE_HALF, TEE_BRANCH);
    [
        ([-l + 0.03, 0.0, 0.0], [1.0, 0.0, 0.0], l - h),
        ([l - 0.03, 0.0, 0.0], [-1.0, 0.0, 0.0], l - h),
        ([0.0, h + b - 0.03, 0.0], [0.0, -1.0, 0.0], b),
    ]
}

/// The tee: a block in each leg, built apart from the section by its rim
/// up to the junction; then the two blocks of the main duct are bridged.
/// The bridge is the junction's block, and the branch's block shares its
/// face because its corners landed on the same corners of the lines.
pub fn demo_tee(cx: &Ctx3) -> Result<Doc3, String> {
    let mut doc = Doc3::empty();
    for (start, way, length) in tee_legs() {
        doc = tee_leg(&doc, cx, start, way, length)?;
    }
    let left = face_at(&doc, [-TEE_H, 0.0, 0.0]).ok_or("no face at the left of the junction")?;
    let right = face_at(&doc, [TEE_H, 0.0, 0.0]).ok_or("no face at the right of the junction")?;
    Ok(connect(&doc, cx, left, right)?.0)
}

pub fn demo3(shape: &str, cx: &Ctx3) -> Result<Doc3, String> {
    match shape {
        "duct" => demo_duct(cx),
        "pipe" => demo_pipe(cx),
        "tee" => demo_tee(cx),
        _ => Err(format!("demo3: the shape is {}", crate::shapes3::SHAPES)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model3::{Joint, weld_faces};
    use crate::model3::{
        Route3, Tie3, Way3, add_via, cycle_route3, delete_block3, move_corner3, open3, resolve3, save3, set_count3, split3, weld3,
    };
    use crate::shapes3::DUCT_H;

    fn ctx(surf: &Surf) -> Ctx3<'_> {
        Ctx3 {
            surf,
            cells: 6,
            smart: true,
            lenient: false,
        }
    }

    /// Invariant: the duct swept from one section gives five blocks whose
    /// corners sit on the four creases and end on both rims, with the four
    /// sides of every block on the wall. Breaks if the sweep leaves the
    /// lines, misses the rim or the wall test fails. The only test of the
    /// section tool and the sweep on a shape with sharp lines.
    #[test]
    fn the_duct_is_swept_from_one_section() {
        let (surf, _) = builtin("duct").unwrap();
        let cx = ctx(&surf);
        let doc = demo_duct(&cx).unwrap();
        assert_eq!(doc.file.blocks.len(), 5);
        assert_eq!(doc.corners().len(), 24);
        let fixed = doc
            .corners()
            .into_iter()
            .filter(|&v| matches!(doc.tie(v), Tie3::Fixed { .. }))
            .count();
        assert_eq!(fixed, 8, "the eight rim corners");
        assert!(
            doc.corners()
                .into_iter()
                .all(|v| matches!(doc.tie(v), Tie3::Fixed { .. } | Tie3::Line { .. }))
        );
        let wall = doc.file.patches.iter().find(|p| p.name == "wall").unwrap();
        let open = doc.file.patches.iter().find(|p| p.name == "open").unwrap();
        assert_eq!((wall.faces.len(), open.faces.len()), (20, 2));
        // The sections stand square to the duct: the corners of the third
        // block's far face are the same way along it.
        let face = end_face(&doc, &cx, |p| -(along(p) - BEND_R * std::f64::consts::FRAC_PI_4).abs()).unwrap();
        let s: Vec<f64> = face.iter().map(|&v| along(doc.p(v))).collect();
        assert!(s.iter().all(|x| (x - s[0]).abs() < 0.02), "{s:?}");
        // Edges along the creases follow them round the bend.
        let curved = doc
            .edges()
            .into_iter()
            .filter(|&(a, b)| matches!(resolve3(&doc, &cx, a, b), Way3::Line { .. }))
            .count();
        assert!(curved >= 20, "{curved}");
    }

    /// Invariant: four wall quads pulled inwards meet in eight shared
    /// corners, the core closes on them, and the front of five faces is
    /// swept to the outlet rim as one. Breaks if the pulled corners of
    /// neighbours do not land on each other, the front is not found or the
    /// sweep loses the wall. The only test of pull, corner by corner and
    /// the front sweep.
    #[test]
    fn the_pipe_gets_a_core_and_four_blocks_round_it() {
        let (surf, _) = builtin("pipe").unwrap();
        let cx = ctx(&surf);
        let doc = demo_pipe(&cx).unwrap();
        assert_eq!(doc.file.blocks.len(), 30);
        // Seven sections of eight corners each.
        assert_eq!(doc.corners().len(), 56);
        let wall = doc.file.patches.iter().find(|p| p.name == "wall").unwrap();
        assert_eq!(wall.faces.len(), 24);
        let on_rims = doc
            .corners()
            .into_iter()
            .filter(|&v| matches!(doc.tie(v), Tie3::Line { .. }))
            .count();
        assert_eq!(on_rims, 8);
        for v in doc.corners() {
            let d = surf.closest(doc.p(v)).2;
            assert!(!doc.tie(v).on_surface() || d < 1e-9, "corner {v} is {d} off the wall");
        }
        // The core keeps its size round the bend.
        let core_side = |x: f64| {
            let near: Vec<V3> = doc
                .corners()
                .into_iter()
                .filter(|&v| !doc.tie(v).on_surface())
                .map(|v| doc.p(v))
                .filter(|p| (along(*p) - x).abs() < 0.05)
                .collect();
            assert_eq!(near.len(), 4, "at {x}");
            near.iter().map(|p| dist3(*p, mean3(&near))).sum::<f64>() / 4.0
        };
        let (a, b) = (
            core_side(-0.5),
            core_side(BEND_R * std::f64::consts::FRAC_PI_4 * 4.0 / 3.0 * 0.5 + 0.0),
        );
        assert!((a - b).abs() < 0.05 * a, "{a} against {b}");
    }

    /// Invariant: eight clicks in any order within each face make the same
    /// block. Breaks if the pairing of the two faces twists the block.
    /// The duct and pipe demos click in good order only.
    #[test]
    fn eight_corners_in_any_order_make_a_block() {
        let (surf, _) = builtin("duct").unwrap();
        let cx = ctx(&surf);
        let h = DUCT_H;
        let at = |x: f64, k: usize| [x, -BEND_R + [h, h, -h, -h][k], [-h, h, h, -h][k]];
        let good = [0, 1, 2, 3].map(|k| at(-LEG, k));
        let far = [0, 1, 2, 3].map(|k| at(0.0, k));
        let block = |first: [usize; 4], second: [usize; 4]| {
            let picks: Vec<Pick3> = first
                .iter()
                .map(|&k| good[k])
                .chain(second.iter().map(|&k| far[k]))
                .map(|p| pick_at(&Doc3::empty(), &cx, p))
                .collect();
            add_hex_by_corners(&Doc3::empty(), &cx, &picks.try_into().unwrap()).unwrap()
        };
        let a = block([0, 1, 2, 3], [0, 1, 2, 3]);
        let b = block([2, 0, 3, 1], [1, 3, 0, 2]);
        assert_eq!(a.file.blocks.len(), 1);
        let volume = |d: &Doc3| {
            let p = d.file.blocks[0].vertices.map(|v| d.p(v));
            dot3(crate::surf::cross3(sub3(p[1], p[0]), sub3(p[3], p[0])), sub3(p[4], p[0]))
        };
        assert!((volume(&a) - 4.0 * h * h * LEG).abs() < 1e-9, "{}", volume(&a));
        assert!((volume(&b) - volume(&a)).abs() < 1e-9, "{} against {}", volume(&b), volume(&a));
        assert_eq!(b.file.patches.iter().find(|p| p.name == "wall").unwrap().faces.len(), 4);
    }

    /// Invariant: split, count, move, weld, delete and the edge ways keep
    /// a blocking KoflCraft's check accepts, and the ties follow. Breaks
    /// if a split forgets to tie its new corners or a weld leaves a stale
    /// way behind. The demos only add blocks.
    #[test]
    fn edits_keep_the_ties() {
        let (surf, _) = builtin("duct").unwrap();
        let cx = ctx(&surf);
        let doc = demo_duct(&cx).unwrap();
        // An edge along the inlet leg, split in the middle.
        let (a, b) = doc
            .edges()
            .into_iter()
            .find(|&(a, b)| doc.p(a)[0] < -0.9 && doc.p(b)[0].abs() < 1e-6 && doc.p(b)[1] < 0.0)
            .unwrap();
        let split = split3(&doc, &cx, a, b, 0.5).unwrap();
        assert_eq!(split.file.blocks.len(), 6);
        let new: Vec<usize> = split
            .corners()
            .into_iter()
            .filter(|&v| (split.p(v)[0] + 0.5).abs() < 1e-6)
            .collect();
        assert_eq!(new.len(), 4);
        assert!(
            new.iter().all(|&v| matches!(split.tie(v), Tie3::Line { .. })),
            "{:?}",
            new.iter().map(|&v| split.tie(v)).collect::<Vec<_>>()
        );
        let counted = set_count3(&split, &cx, a, new[0], 9).unwrap();
        assert!(counted.file.blocks.iter().any(|b| b.cells.contains(&9)));
        // A corner slides along its crease.
        let v = new[0];
        let Tie3::Line { line, s } = split.tie(v) else { unreachable!() };
        let moved = move_corner3(&split, &cx, v, surf.lines[line].at(s + 0.1), Tie3::Line { line, s: s + 0.1 }).unwrap();
        assert!((dist3(moved.p(v), split.p(v)) - 0.1).abs() < 1e-9);
        // A crease edge set straight, and back by the default rule.
        let bend = doc
            .edges()
            .into_iter()
            .find(|&(a, b)| {
                doc.p(a)[0] > 0.05 && doc.p(b)[0] > 0.05 && doc.p(a)[1] < -0.05 && matches!(resolve3(&doc, &cx, a, b), Way3::Line { .. })
            })
            .unwrap();
        let (straight, _) = cycle_route3(&doc, &cx, bend.0, bend.1).unwrap();
        assert_eq!(straight.route(bend.0, bend.1), Route3::Straight);
        assert_eq!(resolve3(&straight, &cx, bend.0, bend.1), Way3::Straight);
        // Removing the middle block leaves two parts; four blocks stay.
        let fewer = delete_block3(&doc, &cx, 2).unwrap();
        assert_eq!(fewer.file.blocks.len(), 4);
        // Welding a corner onto its neighbour in the same block is refused.
        let blk = doc.file.blocks[0].vertices;
        assert!(weld3(&doc, &cx, blk[0], blk[1]).is_err());
    }

    /// Invariant: a must-pass point bends a wall edge through it and a
    /// saved blocking opens again with ties, ways and points. Breaks if
    /// the sidecar loses a field or the point is not on the path. No
    /// other test has a must-pass point or reads a file.
    #[test]
    fn must_pass_points_and_files() {
        let (surf, _) = builtin("pipe").unwrap();
        let cx = ctx(&surf);
        let doc = demo_pipe(&cx).unwrap();
        // An edge round the inlet rim; a point pulled along the pipe.
        let (a, b) = doc
            .edges()
            .into_iter()
            .find(|&(a, b)| matches!(doc.tie(a), Tie3::Line { .. }) && matches!(doc.tie(b), Tie3::Line { .. }))
            .unwrap();
        let before = crate::model3::edge_points3(&doc, &cx, a, b);
        let mid = crate::surf::at_fraction3(&before, 0.5);
        let via = surf.closest([mid[0] + 0.08, mid[1], mid[2]]).0;
        let with = add_via(&doc, &cx, a, b, via).unwrap();
        let path = crate::model3::edge_points3(&with, &cx, a, b);
        assert!(path.iter().any(|p| dist3(*p, via) < 1e-9));
        assert!(path.iter().all(|p| surf.closest(*p).2 < 1e-9));
        let dir = std::env::temp_dir().join(format!("blockproto-3d-{}", std::process::id()));
        let file = dir.join("pipe.json");
        write_builtin("pipe", &dir).unwrap();
        save3(&with, &cx, "pipe.stl", &file).unwrap();
        let back = open3(&file).unwrap();
        assert_eq!(back.ties, with.ties);
        assert_eq!(back.vias, with.vias);
        assert_eq!(back.file.blocks.len(), with.file.blocks.len());
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("\"pipe.stl\""));
        std::fs::remove_dir_all(&dir).ok();
    }
    /// Invariant: the tee's three leg blocks, built apart, end on the
    /// junction's corners and share them, and a bridge between the two
    /// blocks of the main duct is the junction's block: four blocks on
    /// twenty corners, three open faces, every other outside face on the
    /// wall. Breaks if a leg misses the corners of the lines, the bridge
    /// pairs the corners with a twist or the branch does not share the
    /// bridge's face. The only test of the bridge and of the tee.
    #[test]
    fn the_tee_is_bridged() {
        let (surf, _) = builtin("tee").unwrap();
        let cx = ctx(&surf);
        let doc = demo_tee(&cx).unwrap();
        assert_eq!(doc.file.blocks.len(), 4);
        assert_eq!(doc.corners().len(), 20);
        let open = doc.boundary_faces().into_iter().filter(|f| !on_wall(&doc, &cx, f.0)).count();
        assert_eq!(open, 3, "the three ends");
        let junction = doc.file.blocks[3].vertices;
        let fixed = junction.iter().filter(|&&v| matches!(doc.tie(v), Tie3::Fixed { .. })).count();
        let on_line = junction.iter().filter(|&&v| matches!(doc.tie(v), Tie3::Line { .. })).count();
        assert_eq!((fixed, on_line), (4, 4), "four on the junction's corners, four on the long lines");
        for v in junction {
            let p = doc.p(v);
            assert!(
                (p[0].abs() - TEE_H).abs() < 1e-9 && (p[1].abs() - TEE_H).abs() < 1e-9 && (p[2].abs() - TEE_H).abs() < 1e-9,
                "{p:?}"
            );
        }
    }

    /// Invariant: two faces that share an edge are connected by a block in
    /// the corner between them; its two new corners complete the
    /// parallelograms and are tied to the sharp line they land on. Breaks
    /// if the rings are matched the wrong way round the shared edge or the
    /// new corners stay free. The only test of the corner fill.
    #[test]
    fn a_corner_gap_is_filled() {
        let (surf, _) = builtin("tee").unwrap();
        let cx = ctx(&surf);
        let legs = tee_legs();
        let mut doc = Doc3::empty();
        for (start, way, length) in [legs[0], legs[2]] {
            doc = tee_leg(&doc, &cx, start, way, length).unwrap();
        }
        assert_eq!(
            (doc.file.blocks.len(), doc.corners().len()),
            (2, 14),
            "left and branch share an edge"
        );
        let left = face_at(&doc, [-TEE_H, 0.0, 0.0]).unwrap();
        let branch = face_at(&doc, [0.0, TEE_H, 0.0]).unwrap();
        let (filled, joint) = connect(&doc, &cx, left, branch).unwrap();
        assert_eq!(joint, Joint::Corner);
        assert_eq!((filled.file.blocks.len(), filled.corners().len()), (3, 16));
        let at = |v: usize, x: f64, y: f64| (filled.p(v)[0] - x).abs() < 1e-9 && (filled.p(v)[1] - y).abs() < 1e-9;
        let new: Vec<usize> = filled.corners().into_iter().filter(|&v| at(v, TEE_H, -TEE_H)).collect();
        assert_eq!(new.len(), 2, "the two corners that complete the parallelograms");
        for v in new {
            assert!((filled.p(v)[2].abs() - TEE_H).abs() < 1e-9, "{:?}", filled.p(v));
            assert!(matches!(filled.tie(v), Tie3::Line { .. }), "{:?}", filled.tie(v));
        }
        // The same face twice and two faces of one block are refused.
        assert!(connect(&doc, &cx, left, left).is_err());
        let rim = face_at(&doc, [-TEE_HALF, 0.0, 0.0]).unwrap();
        assert!(connect(&doc, &cx, left, rim).is_err(), "both are faces of the left block");
    }

    /// Invariant: welding one outside face onto another merges its four
    /// corners into the other's, each into the one across, and the blocks
    /// then share the face. Breaks if the corners are paired crosswise or
    /// only some are merged. The only test of the weld of faces.
    #[test]
    fn two_faces_are_welded() {
        let (surf, _) = builtin("tee").unwrap();
        let cx = ctx(&surf);
        let legs = tee_legs();
        let mut doc = tee_leg(&Doc3::empty(), &cx, legs[0].0, legs[0].1, legs[0].2).unwrap();
        doc = tee_leg(&doc, &cx, legs[1].0, legs[1].1, legs[1].2).unwrap();
        // The left block grows towards the right one and stops short of it.
        let left = face_at(&doc, [-TEE_H, 0.0, 0.0]).unwrap();
        doc = extrude(&doc, &cx, &[left], 2.0 * TEE_H - 0.1, true).unwrap();
        assert_eq!((doc.file.blocks.len(), doc.corners().len()), (3, 20));
        let short = face_at(&doc, [TEE_H - 0.1, 0.0, 0.0]).unwrap();
        let right = face_at(&doc, [TEE_H, 0.0, 0.0]).unwrap();
        let welded = weld_faces(&doc, &cx, short, right).unwrap();
        assert_eq!((welded.file.blocks.len(), welded.corners().len()), (3, 16));
        assert!(face_at(&welded, [TEE_H, 0.0, 0.0]).is_none(), "the face is inside now");
        assert!(weld_faces(&welded, &cx, right, right).is_err());
    }
}
