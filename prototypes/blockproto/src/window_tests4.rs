//! Round 4 in the window, driven through egui_kittest as the 3D tests of
//! rounds 2 and 3 are: the Blocks tool (O-grid, mirror, copy) and the wall
//! coloured by the block on it. Needs a GPU or Mesa lavapipe.

use egui::Key;
use egui_kittest::kittest::Queryable;

use crate::app3::{BlocksDo, Tool3};
use crate::model3::{Doc3, Tie3};
use crate::shapes3::{BEND_R, PIPE_R, TEE_H, TEE_HALF};
use crate::window_tests3::{at, blocks, click, drag, keep_for_kofl, look, picture, pictures, said, shift_click, window};

/// Invariant: on the round pipe a person sweeps one block from a section,
/// which the check would refuse at once were steps on the way not kept,
/// picks it with the Blocks tool, sees the O-grid before it is applied
/// and gets the core with four blocks round it with Enter; the check
/// accepts that, and the wall coloured by block shows what is not blocked
/// yet. Breaks if the Blocks tool does not pick the block under the
/// pointer, the preview is not what Enter applies or the cover's colours
/// do not reach MurmelCraft's renderer. The only test of the O-grid, of
/// kept steps and of the wall's colours as the window offers them.
#[test]
#[ignore = "needs a GPU or Mesa lavapipe"]
fn the_pipe_gets_its_o_grid_in_the_window() {
    let (big, r) = (BEND_R, PIPE_R);
    let mut h = window("pipe", |_| Doc3::empty());
    look(&mut h, -110.0, 60.0);
    h.state_mut().set_lenient(true);
    // One block: the section under the pointer, swept along the leg.
    h.key_press(Key::X);
    h.run_steps(1);
    click(&mut h, [-0.8, -big, r]);
    assert_eq!(h.state().picks.len(), 4, "{}", said(&h));
    drag(&mut h, [-0.8, -big, 0.0], [-0.2, -big, 0.0], None);
    assert_eq!(blocks(&h), 1, "{}", said(&h));
    // The Blocks tool: the block is picked, the O-grid shows.
    h.key_press(Key::O);
    h.run_steps(1);
    assert_eq!(h.state().tool, Tool3::Blocks);
    click(&mut h, [-0.5, -big, r]);
    assert_eq!(h.state().picked.iter().copied().collect::<Vec<_>>(), [0], "{}", said(&h));
    h.run_steps(2);
    assert!(said(&h).starts_with("Shown: 4 blocks more"), "{}", said(&h));
    h.state_mut().close_up([-0.5, -big, 0.0], 0.45);
    h.run_steps(2);
    picture(&mut h, "4-1-an-o-grid-shown-before-it-is-applied");
    h.key_press(Key::Enter);
    h.run_steps(2);
    assert_eq!(blocks(&h), 5, "{}", said(&h));
    assert!(said(&h).starts_with("O-grid put"), "{}", said(&h));
    assert!(h.state().picked.is_empty());
    assert_eq!(h.state().refused, None);
    {
        let doc = h.state().history.doc();
        let core = doc.corners().into_iter().filter(|&v| doc.tie(v) == Tie3::Free).count();
        assert_eq!((doc.corners().len(), core), (16, 8));
    }
    // The wall coloured by the block on it: most of the pipe is bare yet.
    look(&mut h, -110.0, 60.0);
    h.state_mut().set_cover(true);
    h.state_mut().cues.tint = false;
    h.state_mut().set_opacity(0.7);
    h.run_steps(3);
    {
        let cover = h.state().cover.as_ref().expect("the cover");
        assert!(cover.share() > 0.1 && cover.share() < 0.3, "{}", cover.share());
        let owners: std::collections::BTreeSet<u32> = cover.block.iter().flatten().copied().collect();
        assert_eq!(owners.len(), 4, "the four ring blocks: {owners:?}");
    }
    h.get_by_label_contains("% of the wall is under a block");
    picture(&mut h, "4-2-the-wall-coloured-by-the-block-on-it");
    keep_for_kofl(&mut h, "pipe-ogrid-by-hand");
}

/// Invariant: on the tee a person makes one block by the rim, copies it
/// along the leg, mirrors both at the work plane, bridges the two halves,
/// sees by the wall's colours that the branch is not blocked, sweeps the
/// branch's block and puts an O-grid into all of it, each step shown
/// before Enter applies it; a copy onto blocks that are there, and an
/// O-grid whose ring would end in an edge at the branch's mouth, are
/// refused in words. Breaks if the copy's or the mirror's corners do not
/// land on the lines and corners of the geometry, Shift + click does not
/// take the blocks that hang together, the work plane is not the mirror
/// or the squeezed ring is accepted. The only test of copy and mirror as
/// the window offers them.
#[test]
#[ignore = "needs a GPU or Mesa lavapipe"]
fn the_tee_is_built_from_one_block_by_copy_and_mirror() {
    let (half, length) = (TEE_H, TEE_HALF);
    let mut h = window("tee", |_| Doc3::empty());
    look(&mut h, -115.0, 40.0);
    // One block: the section half a leg in, swept out to the rim.
    h.key_press(Key::X);
    h.run_steps(1);
    click(&mut h, [-0.75, 0.0, half]);
    assert_eq!(h.state().picks.len(), 4, "{}", said(&h));
    drag(&mut h, [-0.75, 0.0, 0.0], [-length - 0.1, 0.0, 0.0], None);
    assert_eq!(blocks(&h), 1, "{}", said(&h));
    // Copied along the leg by its own length.
    h.key_press(Key::O);
    h.run_steps(1);
    click(&mut h, [-1.0, 0.0, half]);
    assert_eq!(h.state().picked.len(), 1, "{}", said(&h));
    h.state_mut().blocks_do = BlocksDo::Copy;
    h.state_mut().copy_by = [0.5, 0.0, 0.0];
    h.run_steps(2);
    assert!(said(&h).starts_with("Shown: 1 block more"), "{}", said(&h));
    picture(&mut h, "4-3-a-copy-shown-before-it-is-applied");
    h.key_press(Key::Enter);
    h.run_steps(2);
    assert_eq!((blocks(&h), h.state().history.doc().corners().len()), (2, 12), "{}", said(&h));
    {
        let doc = h.state().history.doc();
        assert!(
            doc.corners().into_iter().all(|v| doc.tie(v).on_surface()),
            "the copy sits on the lines"
        );
        // The section under the pointer stands square to the duct within
        // half a degree, and the copy keeps that: two corners are drawn
        // onto the junction's corners, the two across go along with them.
        let on_corners = doc.corners().into_iter().filter(|&v| (doc.p(v)[0] + half).abs() < 1e-9).count();
        let at_junction = doc.corners().into_iter().filter(|&v| (doc.p(v)[0] + half).abs() < 0.01).count();
        assert_eq!((on_corners, at_junction), (2, 4));
    }
    // The same copy again would land on the second block.
    click(&mut h, [-1.0, 0.0, half]);
    h.run_steps(2);
    assert!(said(&h).starts_with("Not possible: A block is there already"), "{}", said(&h));
    h.key_press(Key::Escape);
    h.run_steps(1);
    // Mirrored at the work plane through the middle of the tee.
    h.state_mut().set_plane(true, Some([0.0; 3]));
    h.state_mut().set_plane_axis(0);
    h.state_mut().blocks_do = BlocksDo::Mirror;
    h.run_steps(2);
    shift_click(&mut h, [-1.0, 0.0, half]);
    assert_eq!(h.state().picked.len(), 2, "Shift + click takes both: {}", said(&h));
    h.run_steps(2);
    assert!(said(&h).starts_with("Shown: 2 blocks more"), "{}", said(&h));
    picture(&mut h, "4-4-the-mirror-image-at-the-work-plane");
    h.key_press(Key::Enter);
    h.run_steps(2);
    assert_eq!((blocks(&h), h.state().history.doc().corners().len()), (4, 24), "{}", said(&h));
    h.state_mut().set_plane(false, None);
    h.run_steps(2);
    // The two halves bridged.
    h.key_press(Key::B);
    h.run_steps(1);
    click(&mut h, [-half, 0.0, 0.0]);
    click(&mut h, [half, 0.0, 0.0]);
    assert!(said(&h).starts_with("Bridged"), "{}", said(&h));
    assert_eq!((blocks(&h), h.state().history.doc().corners().len()), (5, 24));
    // The wall coloured by block: the main duct is done, the branch is bare.
    h.state_mut().set_cover(true);
    h.state_mut().cues.tint = false;
    h.state_mut().set_opacity(0.7);
    h.run_steps(3);
    {
        let cover = h.state().cover.as_ref().expect("the cover");
        assert!(cover.share() > 0.6 && cover.share() < 0.8, "{}", cover.share());
        let surf = &h.state().surf;
        for (t, b) in cover.block.iter().enumerate() {
            let in_branch = crate::surf::mean3(&surf.corners(t))[1] > half + 1e-6;
            assert_eq!(b.is_none(), in_branch, "triangle {t}");
        }
    }
    picture(&mut h, "4-5-the-branch-shows-as-not-blocked");
    h.state_mut().set_cover(false);
    h.state_mut().cues.tint = true;
    h.state_mut().set_opacity(0.35);
    h.run_steps(2);
    // An O-grid into all five: its ring would end in an edge at the mouth
    // of the branch, where the junction's open face lies in line with the
    // legs' wall faces. It is refused in words.
    h.key_press(Key::O);
    h.run_steps(1);
    h.state_mut().blocks_do = BlocksDo::OGrid;
    shift_click(&mut h, [-1.0, 0.0, half]);
    assert_eq!(h.state().picked.len(), 5, "{}", said(&h));
    h.run_steps(2);
    assert!(said(&h).starts_with("Not possible: The ring would be squeezed"), "{}", said(&h));
    h.key_press(Key::Escape);
    h.run_steps(1);
    // So the branch first: the junction's open face swept to the rim.
    h.key_press(Key::E);
    h.run_steps(1);
    drag(&mut h, [0.0, half, 0.0], [0.0, half + crate::shapes3::TEE_BRANCH + 0.05, 0.0], None);
    assert_eq!((blocks(&h), h.state().history.doc().corners().len()), (6, 28), "{}", said(&h));
    // Now the O-grid goes into all six.
    h.key_press(Key::O);
    h.run_steps(1);
    shift_click(&mut h, [-1.0, 0.0, half]);
    assert_eq!(h.state().picked.len(), 6, "{}", said(&h));
    h.run_steps(2);
    // Four wall faces on each of the four leg blocks and on the branch's,
    // three on the junction's.
    assert!(said(&h).starts_with("Shown: 23 blocks more"), "{}", said(&h));
    picture(&mut h, "4-6-an-o-grid-shown-in-every-block");
    h.key_press(Key::Enter);
    h.run_steps(2);
    assert_eq!(blocks(&h), 6 + 23, "{}", said(&h));
    assert_eq!(h.state().refused, None);
    // The whole wall is under a block now.
    h.state_mut().set_cover(true);
    h.run_steps(3);
    {
        let cover = h.state().cover.as_ref().expect("the cover");
        assert!(cover.block.iter().all(Option::is_some), "{}", cover.share());
    }
    h.get_by_label_contains("The whole wall is under a block.");
    keep_for_kofl(&mut h, "tee-ogrid-by-hand");
}

/// Invariant: on a surface of a million triangles the window does what it
/// does on the small pipe: the section shows under the pointer (above
/// 200 000 triangles it was switched off until the cut went down the
/// tree), a sweep makes a block, the O-grid goes in, the wall's colours
/// reach the renderer through a patch table of a million entries and the
/// blocking is saved. Breaks if a step walks all triangles for every
/// corner again and the test runs out of time, or if MurmelCraft's patch
/// editor refuses a table of that size. The only test of the window at
/// real size; what each step took is written beside the pictures.
#[test]
#[ignore = "needs a GPU or Mesa lavapipe"]
fn a_million_triangles_stay_workable_in_the_window() {
    use std::time::Instant;
    let (big, r) = (BEND_R, PIPE_R);
    let mut times: Vec<(&str, f64)> = Vec::new();
    let mut clock = Instant::now();
    let mut lap = |name: &'static str, clock: &mut Instant| {
        times.push((name, clock.elapsed().as_secs_f64()));
        *clock = Instant::now();
    };
    let mut h = window("finepipe", |_| Doc3::empty());
    assert_eq!(h.state().surf.tris.len(), 1_008_000);
    lap("open: the STL written and read twice, three frames", &mut clock);
    look(&mut h, -110.0, 60.0);
    h.state_mut().set_lenient(true);
    h.key_press(Key::X);
    h.run_steps(1);
    lap("turn the view, three frames", &mut clock);
    // Pointing with the Section tool: the section under the pointer.
    let s = at(&h, [-0.8, -big, r]);
    h.hover_at(s);
    h.run_steps(2);
    let pointing = h.state().frame_ms;
    lap("point with the Section tool, two frames", &mut clock);
    click(&mut h, [-0.8, -big, r]);
    assert_eq!(h.state().picks.len(), 4, "{}", said(&h));
    lap("click: a face across the pipe", &mut clock);
    drag(&mut h, [-0.8, -big, 0.0], [-0.2, -big, 0.0], None);
    assert_eq!(blocks(&h), 1, "{}", said(&h));
    lap("drag: the face swept along the pipe, twelve frames", &mut clock);
    h.key_press(Key::O);
    h.run_steps(1);
    click(&mut h, [-0.5, -big, r]);
    assert_eq!(h.state().picked.len(), 1, "{}", said(&h));
    h.key_press(Key::Enter);
    h.run_steps(2);
    assert_eq!(blocks(&h), 5, "{}", said(&h));
    assert_eq!(h.state().refused, None);
    lap("Blocks tool: pick, O-grid shown and applied", &mut clock);
    h.state_mut().set_cover(true);
    h.state_mut().cues.tint = false;
    h.state_mut().set_opacity(0.7);
    lap("the wall's colours worked out and handed to the renderer", &mut clock);
    h.run_steps(3);
    lap("three frames with the wall's colours", &mut clock);
    {
        let cover = h.state().cover.as_ref().expect("the cover");
        assert!(cover.share() > 0.1 && cover.share() < 0.3, "{}", cover.share());
        let owners: std::collections::BTreeSet<u32> = cover.block.iter().flatten().copied().collect();
        assert_eq!(owners.len(), 4, "the four ring blocks: {owners:?}");
    }
    h.get_by_label_contains("% of the wall is under a block");
    h.state_mut().close_up([-0.5, -big, 0.0], 0.6);
    h.run_steps(2);
    picture(&mut h, "4-7-a-million-triangles-with-an-o-grid");
    lap("a picture", &mut clock);
    h.key_press_modifiers(egui::Modifiers::COMMAND, Key::S);
    h.run_steps(2);
    assert!(h.state().out.exists(), "{}", said(&h));
    lap("save, corners put on KoflCraft's curved wall", &mut clock);
    let still = h.state().frame_ms;
    let mut text = String::from("blockproto: the window on finepipe (1 008 000 triangles), software rendering\n");
    for (name, seconds) in &times {
        text.push_str(&format!("{name:<58} {seconds:>8.2} s\n"));
    }
    text.push_str(&format!(
        "a frame while pointing with the Section tool: {:.0} ms, of that {:.0} ms the geometry's picture\n",
        pointing[0], pointing[1]
    ));
    text.push_str(&format!(
        "the last frame: {:.0} ms, of that {:.0} ms the geometry's picture\n",
        still[0], still[1]
    ));
    println!("{text}");
    if let Some(dir) = pictures() {
        std::fs::write(std::path::Path::new(&dir).join("4-times-in-the-window.txt"), text).unwrap();
    }
}
