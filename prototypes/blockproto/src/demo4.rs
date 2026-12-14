//! Round 4 without a window: an O-grid put into the duct, into a pipe of
//! one block per section and into the tee; the tee built from one leg by
//! a mirror; the cover of the wall. The cloud check saves them and lets
//! KoflCraft's block mesher grid them.

use std::collections::BTreeSet;

use crate::blocks4::{Motion, copy_blocks, ogrid};
use crate::demo3::{along, demo_duct, demo_tee, end_face, face_at, tee_leg, tee_legs};
use crate::model3::{Ctx3, Doc3, Pick3, block_on_face, connect, extrude, section_ring};
use crate::shapes3::{BEND_R, DUCT_H, LEG, PIPE_R, TEE_BRANCH, TEE_H};

/// Every block of a blocking.
pub fn all_blocks(doc: &Doc3) -> BTreeSet<usize> {
    (0..doc.file.blocks.len()).collect()
}

/// The duct with a ring of blocks along all four walls.
pub fn demo_duct_ogrid(cx: &Ctx3) -> Result<Doc3, String> {
    let doc = demo_duct(cx)?;
    ogrid(&doc, cx, &all_blocks(&doc), 0.3 * DUCT_H, 4)
}

/// The pipe as one block per section, swept from the inlet to the outlet.
pub fn pipe_chain(cx: &Ctx3) -> Result<Doc3, String> {
    let start = [-LEG + 0.03, -BEND_R, 0.0];
    let ring = section_ring(cx, start, [1.0, 0.0, 0.0], start).ok_or("no section by the inlet")?;
    // A block whose four corners sit on a round section has flat corners
    // on its end faces: KoflCraft's check refuses some of them. It is a
    // step on the way to the O-grid, so it is kept all the same.
    let cx = &cx.lenient();
    let mut doc = block_on_face(&Doc3::empty(), cx, &ring.map(|(p, t)| Pick3::New(p, t)), LEG, false)?;
    let third = BEND_R * std::f64::consts::FRAC_PI_2 / 3.0;
    for distance in [third, third, third, LEG + 0.05] {
        let face = end_face(&doc, cx, along).ok_or("no open face")?;
        doc = extrude(&doc, cx, &[face], distance, false)?;
    }
    Ok(doc)
}

/// The pipe: one block per section, then an O-grid into all of them. The
/// result is the core with four blocks round it that round 2 built by
/// hand, block by block.
pub fn demo_pipe_ogrid(cx: &Ctx3) -> Result<Doc3, String> {
    let doc = pipe_chain(cx)?;
    ogrid(&doc, cx, &all_blocks(&doc), 0.3 * PIPE_R, 4)
}

/// The tee with a ring of blocks along every wall, round its inside
/// corners too.
pub fn demo_tee_ogrid(cx: &Ctx3) -> Result<Doc3, String> {
    let doc = demo_tee(cx)?;
    ogrid(&doc, cx, &all_blocks(&doc), 0.3 * TEE_H, 4)
}

/// The tee from one leg: the left leg's block, its mirror image at the
/// plane through the middle of the tee, a bridge between the two and the
/// branch grown from the bridge.
pub fn demo_tee_mirror(cx: &Ctx3) -> Result<Doc3, String> {
    let (start, way, length) = tee_legs()[0];
    let doc = tee_leg(&Doc3::empty(), cx, start, way, length)?;
    let mirror = Motion::Mirror {
        origin: [0.0; 3],
        normal: [1.0, 0.0, 0.0],
    };
    let doc = copy_blocks(&doc, cx, &all_blocks(&doc), mirror)?;
    let left = face_at(&doc, [-TEE_H, 0.0, 0.0]).ok_or("no face at the left of the junction")?;
    let right = face_at(&doc, [TEE_H, 0.0, 0.0]).ok_or("no face at the right of the junction")?;
    let doc = connect(&doc, cx, left, right)?.0;
    let top = face_at(&doc, [0.0, TEE_H, 0.0]).ok_or("no face under the branch")?;
    extrude(&doc, cx, &[top], TEE_BRANCH + 0.05, false)
}

pub fn demo4(name: &str, cx: &Ctx3) -> Option<Result<Doc3, String>> {
    match name {
        "duct-ogrid" => Some(demo_duct_ogrid(cx)),
        "pipe-ogrid" | "finepipe-ogrid" => Some(demo_pipe_ogrid(cx)),
        "tee-ogrid" => Some(demo_tee_ogrid(cx)),
        "tee-mirror" => Some(demo_tee_mirror(cx)),
        _ => None,
    }
}

/// The shape a round 4 demo is built on.
pub fn shape_of(name: &str) -> &str {
    name.split('-').next().unwrap_or(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks4::{cover, folded};
    use crate::demo3::builtin;
    use crate::model3::{
        Tie3, Way3, add_hex_by_corners, add_via, delete_block3, edge_points3, on_wall, refused_by_check, resolve3, set_count3,
    };
    use crate::shapes3::TEE_HALF;
    use crate::surf::{Surf, V3, at_fraction3, dist3, mean3};

    fn ctx(surf: &Surf) -> Ctx3<'_> {
        Ctx3 {
            surf,
            cells: 6,
            smart: true,
            lenient: false,
        }
    }

    fn faces(doc: &Doc3, cx: &Ctx3) -> (usize, usize) {
        let wall = doc.boundary_faces().into_iter().filter(|f| on_wall(doc, cx, f.0)).count();
        (wall, doc.boundary_faces().len() - wall)
    }

    fn free(doc: &Doc3) -> Vec<usize> {
        doc.corners().into_iter().filter(|&v| doc.tie(v) == Tie3::Free).collect()
    }

    fn through(doc: &Doc3, cx: &Ctx3) -> Vec<(usize, usize)> {
        doc.edges()
            .into_iter()
            .filter(|&(a, b)| resolve3(doc, cx, a, b) == Way3::Through)
            .collect()
    }

    /// Invariant: an O-grid into every block of the duct puts one ring
    /// block on each of its twenty wall faces; every corner gets a copy
    /// that lies the ring's depth inside both walls it sat on, the copies
    /// at the two ends stay in the planes of the ends, and the inner edges
    /// round the bend bend with it, so the ring is as deep in the middle
    /// of a block as at its corners. Breaks if a ring is missed, the copies
    /// leave the end planes or the inner edges are left straight. The only
    /// test of the O-grid on walls that meet at sharp lines.
    #[test]
    fn an_ogrid_rings_every_wall_of_the_duct() {
        let (surf, _) = builtin("duct").unwrap();
        let cx = ctx(&surf);
        let doc = demo_duct_ogrid(&cx).unwrap();
        let depth = 0.3 * DUCT_H;
        assert_eq!((doc.file.blocks.len(), doc.corners().len()), (25, 48));
        assert_eq!(
            faces(&doc, &cx),
            (20, 10),
            "the walls, and a core face and four ring faces at each end"
        );
        let copies = free(&doc);
        assert_eq!(copies.len(), 24);
        for &v in &copies {
            let p = doc.p(v);
            assert!(
                (surf.closest(p).2 - depth).abs() < 1e-6,
                "copy {v} is {} off the wall",
                surf.closest(p).2
            );
            let at_end = (p[0] + LEG).abs() < 1e-9 || (p[1] - LEG).abs() < 1e-9;
            let inside = p[0] > -LEG + 0.5 && p[1] < LEG - 0.5;
            assert!(at_end || inside, "copy {v} left the plane of its end: {p:?}");
        }
        assert!(doc.file.blocks[5..].iter().all(|b| b.cells[2] == 4), "four cells through each ring");
        let bent = through(&doc, &cx);
        assert_eq!(bent.len(), 12, "the four inner edges of each of the three blocks round the bend");
        for (a, b) in bent {
            let middle = at_fraction3(&edge_points3(&doc, &cx, a, b), 0.5);
            let off = surf.closest(middle).2;
            assert!(
                (off - depth).abs() < 0.1 * depth,
                "the inner edge {a}-{b} is {off} off the wall at its middle"
            );
        }
    }

    /// Invariant: a round pipe blocked with one block per section, which
    /// KoflCraft's check refuses, becomes with one O-grid the core with
    /// four blocks round it that the check accepts; the core's edges across
    /// the pipe are straight although the wall edges they came from are
    /// arcs. Breaks if an inner edge copies its wall edge (the core would
    /// be round and its corners flat) or the step before the O-grid cannot
    /// be kept. The only test of an O-grid on a wall without sharp lines
    /// and of keeping a step the check refuses.
    #[test]
    fn an_ogrid_turns_one_block_per_section_into_a_core_and_four() {
        let (surf, _) = builtin("pipe").unwrap();
        let cx = ctx(&surf);
        let chain = pipe_chain(&cx).unwrap();
        assert_eq!(chain.file.blocks.len(), 5);
        assert!(refused_by_check(&chain).is_some(), "one block per round section has flat corners");
        let doc = demo_pipe_ogrid(&cx).unwrap();
        assert_eq!(refused_by_check(&doc), None);
        assert_eq!((doc.file.blocks.len(), doc.corners().len()), (25, 48));
        assert_eq!(faces(&doc, &cx), (20, 10));
        // Round the pipe the inner edges are straight; along it they bend
        // with the three blocks of the bend.
        let core: BTreeSet<usize> = free(&doc).into_iter().collect();
        let bent = through(&doc, &cx);
        assert_eq!(bent.len(), 12);
        for (a, b) in &bent {
            assert!(core.contains(a) && core.contains(b));
            assert!(
                dist3(doc.p(*a), doc.p(*b)) > PIPE_R,
                "edge {a}-{b} runs across the pipe, not along it"
            );
        }
    }

    /// Invariant: at an inside corner of the wall (the mouth of the tee's
    /// branch) the copy of the corner lies inside all the walls that meet
    /// there, in the junction's block, and the ring blocks of those walls
    /// all have the edge from the corner to its copy. Breaks if the copy is
    /// put outside the fluid or the rings of the walls are not joined. The only
    /// test of an O-grid round an inside corner and across blocks that
    /// touch the wall with three faces only.
    #[test]
    fn an_ogrid_goes_round_an_inside_corner() {
        let (surf, _) = builtin("tee").unwrap();
        let cx = ctx(&surf);
        let doc = demo_tee_ogrid(&cx).unwrap();
        let depth = 0.3 * TEE_H;
        // Fifteen wall faces: four on each leg, three on the junction.
        assert_eq!((doc.file.blocks.len(), doc.corners().len()), (19, 40));
        assert_eq!(faces(&doc, &cx), (15, 15));
        let near = |p: V3, q: V3| dist3(p, q) < 1e-9;
        for z in [-1.0, 1.0] {
            let corner: V3 = [-TEE_H, TEE_H, z * TEE_H];
            let copy: V3 = [-TEE_H + depth, TEE_H - depth, z * (TEE_H - depth)];
            let c = doc.corners().into_iter().find(|&v| near(doc.p(v), corner)).unwrap();
            let k = doc.corners().into_iter().find(|&v| near(doc.p(v), copy)).unwrap();
            let both = doc
                .file
                .blocks
                .iter()
                .filter(|b| b.vertices.contains(&c) && b.vertices.contains(&k))
                .count();
            // The left leg's top and side, the branch's two walls there
            // and the junction's side.
            assert_eq!(
                both, 5,
                "the ring blocks of the five wall faces at the corner meet in the edge {c}-{k}"
            );
        }
        assert!(doc.file.blocks.iter().all(|b| !folded(&b.vertices.map(|v| doc.p(v)))));
    }

    /// Invariant: an O-grid into some blocks only also rings their faces
    /// against the blocks that were not picked, so the blocking stays
    /// conforming; and an O-grid that has nothing to ring, or is deeper
    /// than the blocks, is refused with a reason. Breaks if the face
    /// against a neighbour is left without a ring block (the neighbour
    /// would then face two blocks) or a folded core is accepted. The other
    /// O-grid tests pick every block.
    #[test]
    fn an_ogrid_in_some_blocks_closes_against_the_others() {
        let (surf, _) = builtin("duct").unwrap();
        let cx = ctx(&surf);
        let duct = demo_duct(&cx).unwrap();
        let two: BTreeSet<usize> = [0, 1].into_iter().collect();
        let doc = ogrid(&duct, &cx, &two, 0.3 * DUCT_H, 3).unwrap();
        // Eight wall faces and the face against the third block.
        assert_eq!(doc.file.blocks.len(), 5 + 9);
        assert_eq!(refused_by_check(&doc), None);
        assert_eq!(faces(&doc, &cx), (20, 6), "the inlet's five faces and the outlet's one");
        assert!(ogrid(&duct, &cx, &BTreeSet::new(), 0.05, 3).is_err());
        let deep = ogrid(&duct, &cx, &two, 1.2 * DUCT_H, 3).unwrap_err();
        assert!(deep.contains("thinner"), "{deep}");
        // A block in the middle of the duct, off every wall.
        let at = |k: usize| {
            [
                -0.6 + 0.2 * (k / 4) as f64,
                -BEND_R + [0.1, 0.1, -0.1, -0.1][k % 4],
                [-0.1, 0.1, 0.1, -0.1][k % 4],
            ]
        };
        let picks: Vec<Pick3> = (0..8).map(|k| Pick3::New(at(k), Tie3::Free)).collect();
        let alone = add_hex_by_corners(&Doc3::empty(), &cx, &picks.try_into().unwrap()).unwrap();
        let nothing = ogrid(&alone, &cx, &all_blocks(&alone), 0.02, 3).unwrap_err();
        assert!(nothing.contains("nothing to put a ring on"), "{nothing}");
    }

    /// Invariant: an O-grid is refused, with the reason, where its ring
    /// would have to end in an edge: at the mouth of the tee's branch
    /// while the branch has no block, the junction block's open face lies
    /// in line with the wall faces of the legs beside it. Into the two
    /// legs alone it goes in, and into all blocks once the branch has its
    /// block. Breaks if the squeezed ring is accepted: KoflCraft then
    /// grids it without an error at a scaled Jacobian of a thousandth (the
    /// window test of the tee did exactly this before the refusal). No
    /// other test has an open face in line with a wall face.
    #[test]
    fn an_ogrid_is_refused_where_its_ring_would_end_in_an_edge() {
        let (surf, _) = builtin("tee").unwrap();
        let cx = ctx(&surf);
        let tee = demo_tee(&cx).unwrap();
        // The legs' blocks are 0 and 1, the branch's is 2, the junction's 3.
        let bare = delete_block3(&tee, &cx, 2).unwrap();
        assert_eq!(bare.file.blocks.len(), 3);
        let refused = ogrid(&bare, &cx, &all_blocks(&bare), 0.3 * TEE_H, 4).unwrap_err();
        assert_eq!(refused, crate::blocks4::SQUEEZED);
        let legs: BTreeSet<usize> = [0, 1].into_iter().collect();
        let doc = ogrid(&bare, &cx, &legs, 0.3 * TEE_H, 4).unwrap();
        // Four walls and the face against the junction's block, twice.
        assert_eq!(doc.file.blocks.len(), 3 + 10);
        assert_eq!(refused_by_check(&doc), None);
        assert!(ogrid(&tee, &cx, &all_blocks(&tee), 0.3 * TEE_H, 4).is_ok());
    }

    /// Invariant: the mirror image of the left leg's block at the tee's
    /// middle plane is the right leg's block: right-handed, its corners
    /// tied to the line corners and lines they land on as the originals
    /// are, and the tee completed from it equals the tee of round 3. A
    /// mirror at the plane of a face leaves copy and original joined in
    /// that face. Breaks if the copy keeps the original's turn (it would
    /// be left-handed), its corners stay free or corners in the mirror
    /// plane are doubled. The only test of the mirror.
    #[test]
    fn a_mirror_gives_the_other_leg_of_the_tee() {
        let (surf, _) = builtin("tee").unwrap();
        let cx = ctx(&surf);
        let doc = demo_tee_mirror(&cx).unwrap();
        assert_eq!((doc.file.blocks.len(), doc.corners().len()), (4, 20));
        assert_eq!(faces(&doc, &cx), (15, 3));
        let ties = |left: bool| {
            let side: Vec<usize> = doc.corners().into_iter().filter(|&v| (doc.p(v)[0] < 0.0) == left).collect();
            let fixed = side.iter().filter(|&&v| matches!(doc.tie(v), Tie3::Fixed { .. })).count();
            let line = side.iter().filter(|&&v| matches!(doc.tie(v), Tie3::Line { .. })).count();
            (side.len(), fixed, line)
        };
        assert_eq!(ties(true), ties(false));
        assert_eq!(
            ties(true).0,
            ties(true).1 + ties(true).2,
            "every corner is on a line or a line corner"
        );
        // At the plane of the leg's face by the junction.
        let (start, way, length) = tee_legs()[0];
        let leg = tee_leg(&Doc3::empty(), &cx, start, way, length).unwrap();
        let at_face = Motion::Mirror {
            origin: [-TEE_H, 0.0, 0.0],
            normal: [1.0, 0.0, 0.0],
        };
        let joined = copy_blocks(&leg, &cx, &all_blocks(&leg), at_face).unwrap();
        assert_eq!((joined.file.blocks.len(), joined.corners().len()), (2, 12));
        assert!(
            face_at(&joined, [-TEE_H, 0.0, 0.0]).is_none(),
            "the face in the mirror plane is inside now"
        );
    }

    /// Invariant: a copy moved by a vector lands on the geometry as its
    /// original sat on it, takes the original's cell counts and set edge
    /// ways with it, and is refused where it would land on itself or on a
    /// block that is there already. Breaks if the copy's corners stay
    /// free, the counts fall back to the default or a second block is put
    /// on the same corners. The only test of the copy by a vector.
    #[test]
    fn a_copy_moved_by_a_vector_lands_on_the_geometry() {
        let (surf, _) = builtin("tee").unwrap();
        let cx = ctx(&surf);
        let (start, way, length) = tee_legs()[0];
        let mut leg = tee_leg(&Doc3::empty(), &cx, start, way, length).unwrap();
        // Nine cells along the leg, and one edge along it led over the
        // wall through a must-pass point.
        let along_leg = leg
            .edges()
            .into_iter()
            .find(|&(a, b)| (leg.p(a)[0] - leg.p(b)[0]).abs() > 0.5)
            .unwrap();
        leg = set_count3(&leg, &cx, along_leg.0, along_leg.1, 9).unwrap();
        let middle = crate::surf::lerp3(leg.p(along_leg.0), leg.p(along_leg.1), 0.5);
        let via = [middle[0], 0.4 * middle[1], middle[2]];
        leg = add_via(&leg, &cx, along_leg.0, along_leg.1, via).unwrap();
        assert_eq!(resolve3(&leg, &cx, along_leg.0, along_leg.1), Way3::Wall);
        let by = [TEE_HALF + TEE_H, 0.0, 0.0];
        let doc = copy_blocks(&leg, &cx, &all_blocks(&leg), Motion::Shift { by }).unwrap();
        assert_eq!((doc.file.blocks.len(), doc.corners().len()), (2, 16));
        let right: Vec<usize> = doc.corners().into_iter().filter(|&v| doc.p(v)[0] > 0.0).collect();
        assert_eq!(right.len(), 8);
        let fixed = right.iter().filter(|&&v| matches!(doc.tie(v), Tie3::Fixed { .. })).count();
        let on_line = right.iter().filter(|&&v| matches!(doc.tie(v), Tie3::Line { .. })).count();
        assert_eq!(
            (fixed, on_line),
            (6, 2),
            "the rim's four corners, the branch mouth's two, and two on the lines across from it"
        );
        assert_eq!(doc.file.blocks[1].cells.iter().filter(|&&n| n == 9).count(), 1);
        let moved = |v: usize| {
            let p = crate::surf::add3(leg.p(v), by);
            doc.corners().into_iter().find(|&w| dist3(doc.p(w), p) < 1e-9).unwrap()
        };
        let (a, b) = (moved(along_leg.0), moved(along_leg.1));
        assert_eq!(resolve3(&doc, &cx, a, b), Way3::Wall);
        assert!(
            dist3(doc.via(a, b)[0], crate::surf::add3(via, by)) < 1e-9,
            "the must-pass point moved with the copy"
        );
        assert!(copy_blocks(&leg, &cx, &all_blocks(&leg), Motion::Shift { by: [0.0; 3] }).is_err());
        let again = copy_blocks(&doc, &cx, &[0].into_iter().collect(), Motion::Shift { by }).unwrap_err();
        assert!(again.contains("there already"), "{again}");
    }

    /// Invariant: every triangle of the wall under a wall face of a block
    /// is given to that block, and a wall with a block missing shows the
    /// triangles of that stretch, and only those, as not covered. Breaks
    /// if a flood runs past the end of its face, stops short of a corner
    /// (the pipe has a triangle at a corner of four faces none of whose
    /// neighbours lies on its face) or gives a triangle to a block further
    /// along. The only test of the cover.
    #[test]
    fn the_cover_shows_the_wall_no_block_is_on() {
        let (surf, _) = builtin("duct").unwrap();
        let cx = ctx(&surf);
        let doc = demo_duct(&cx).unwrap();
        let whole = cover(&doc, &cx);
        assert!(whole.block.iter().all(|b| b.is_some()));
        assert!((whole.share() - 1.0).abs() < 1e-12);
        // Each triangle belongs to the block whose stretch of the duct holds its middle.
        let stretch = |d: &Doc3, b: usize| {
            let s: Vec<f64> = d.file.blocks[b].vertices.iter().map(|&v| along(d.p(v))).collect();
            (
                s.iter().copied().fold(f64::INFINITY, f64::min),
                s.iter().copied().fold(0.0, f64::max),
            )
        };
        for (t, b) in whole.block.iter().enumerate() {
            let (lo, hi) = stretch(&doc, b.unwrap() as usize);
            let s = along(mean3(&surf.corners(t)));
            assert!(
                lo - 1e-6 < s && s < hi + 1e-6,
                "triangle {t} at {s} is given to the block from {lo} to {hi}"
            );
        }
        // The sections stand square to the duct within a few thousandths:
        // the hole surely holds what lies between its neighbours' ends.
        let (lo, hi) = (stretch(&doc, 1).1, stretch(&doc, 3).0);
        let (before, after) = (stretch(&doc, 2).0, stretch(&doc, 2).1);
        let holed = delete_block3(&doc, &cx, 2).unwrap();
        let part = cover(&holed, &cx);
        for (t, b) in part.block.iter().enumerate() {
            let s = along(mean3(&surf.corners(t)));
            if lo < s && s < hi {
                assert!(b.is_none(), "triangle {t} at {s} lies in the hole from {lo} to {hi}");
            }
            if s < before || s > after {
                assert!(b.is_some(), "triangle {t} at {s} lies under a block");
            }
        }
        assert!(part.share() > 0.7 && part.share() < 0.9, "{}", part.share());
        // The pipe with its O-grid: a corner triangle none of whose neighbours is on its face.
        let (surf, _) = builtin("pipe").unwrap();
        let cx = ctx(&surf);
        let pipe = demo_pipe_ogrid(&cx).unwrap();
        assert!(cover(&pipe, &cx).block.iter().all(|b| b.is_some()));
    }
}
