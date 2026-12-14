//! The window driven like a person would: clicks, drags and keys through
//! egui_kittest, on the built-in shapes. Needs a GPU or Mesa lavapipe, so
//! the tests are ignored in a plain `cargo test`; `check.sh` runs them.
//! With `BLOCKPROTO_PICTURES=DIR` they also write pictures of the window.

use egui::{Key, Modifiers};
use egui_kittest::Harness;

use crate::app::{App, ColourMode, Selection, Tool};
use crate::curves::P2;
use crate::model::{Doc, Tie, Way, resolve};
use crate::{CORNER_DEG, Domain, demo};

fn window(shape: &str, doc: Doc) -> Harness<'static, App> {
    let (curves, frame, source) = demo::builtin(shape, CORNER_DEG).unwrap();
    let out = std::env::temp_dir().join(format!("blockproto-window-{}-{shape}/topo.json", std::process::id()));
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .with_pixels_per_point(2.0)
        .with_render_cursor(false)
        .with_theme(egui::Theme::Dark)
        .wgpu()
        .build_eframe(move |cc| {
            cc.egui_ctx.set_fonts(crate::app::fonts());
            App::new(Domain { curves, frame, source }, doc, out)
        });
    h.run_steps(3);
    h
}

fn at(h: &Harness<'static, App>, p: P2) -> egui::Pos2 {
    h.state().screen_of(p).unwrap()
}

fn click(h: &mut Harness<'static, App>, p: P2) {
    let s = at(h, p);
    h.hover_at(s);
    h.run_steps(2);
    h.drag_at(s);
    h.run_steps(1);
    h.event(egui::Event::PointerButton {
        pos: s,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    h.run_steps(2);
}

fn drag(h: &mut Harness<'static, App>, from: P2, to: P2) {
    let (a, b) = (at(h, from), at(h, to));
    h.hover_at(a);
    h.run_steps(2);
    h.drag_at(a);
    h.run_steps(1);
    for k in 1..=8 {
        h.hover_at(a + (b - a) * (k as f32 / 8.0));
        h.run_steps(1);
    }
    h.event(egui::Event::PointerButton {
        pos: b,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    h.run_steps(2);
}

/// Where the pictures go, when they are asked for.
fn pictures() -> Option<String> {
    std::env::var("BLOCKPROTO_PICTURES").ok().filter(|d| !d.is_empty())
}

fn picture(h: &mut Harness<'static, App>, name: &str) {
    let Some(dir) = pictures() else {
        return;
    };
    h.run_steps(3);
    let img = h.render().unwrap();
    std::fs::create_dir_all(&dir).unwrap();
    let path = std::path::Path::new(&dir).join(name);
    img.save(&path).unwrap();
    eprintln!("wrote {}", path.display());
}

fn blocks(h: &Harness<'static, App>) -> usize {
    h.state().history.doc().file.blocks.len()
}

/// The bend, built by hand: four clicks, an extrude along the walls, a
/// split, a corner dragged along its wall, Tab, undo and save.
#[test]
#[ignore = "needs a GPU or Mesa lavapipe"]
fn the_bend_is_blocked_with_clicks_and_drags() {
    let mut h = window("elbow", Doc::empty());
    assert_eq!(h.state().tool, Tool::Quad);
    // Clicks a little off their targets: the snap puts them on.
    click(&mut h, [-1.01, -1.01]);
    click(&mut h, [0.01, -1.01]);
    h.hover_at(at(&h, [0.01, -1.59]));
    picture(&mut h, "1-placing-a-quad.png");
    click(&mut h, [0.01, -1.59]);
    assert_eq!(h.state().picks.len(), 3);
    click(&mut h, [-0.99, -1.61]);
    assert_eq!(blocks(&h), 1, "{:?}", h.state().message);
    {
        let doc = h.state().history.doc();
        let ties: Vec<Tie> = doc.ties.values().copied().collect();
        assert_eq!(ties.iter().filter(|t| matches!(t, Tie::Corner { .. })).count(), 2, "{ties:?}");
        assert_eq!(ties.iter().filter(|t| matches!(t, Tie::Point { .. })).count(), 2, "{ties:?}");
    }

    // Extrude the cross edge at the start of the bend along the duct: the
    // new corners stay on the two walls, the new wall edges follow them.
    h.key_press(Key::E);
    h.run_steps(2);
    assert_eq!(h.state().tool, Tool::Extrude);
    drag(&mut h, [0.0, -1.3], [0.85, -0.95]);
    assert_eq!(blocks(&h), 2, "{:?}", h.state().message);
    {
        let (curves, frame, _) = demo::builtin("elbow", CORNER_DEG).unwrap();
        let cx = crate::model::Ctx {
            curves: &curves,
            frame: &frame,
            cells: 8,
            smart: true,
        };
        let doc = h.state().history.doc();
        assert_eq!(doc.ties.values().filter(|t| matches!(t, Tie::Curve { .. })).count(), 2);
        let follow = doc
            .edges()
            .into_iter()
            .filter(|&(a, b)| matches!(resolve(doc, &cx, a, b), Way::Follow { .. }))
            .count();
        // Inlet, two on the inner wall, two on the outer wall.
        assert_eq!(follow, 5);
    }
    // The far edge of the new block is square to both walls at the pointer.
    {
        let doc = h.state().history.doc();
        let (i, o) = (far_corner(doc, 1.0), far_corner(doc, 1.6));
        let (ai, ao) = (i[0].atan2(-i[1]), o[0].atan2(-o[1]));
        assert!((ai - ao).abs() < 0.02, "inner at {ai}, outer at {ao}");
    }
    let mid = |h: &Harness<'static, App>| {
        let doc = h.state().history.doc();
        let (i, o) = (far_corner(doc, 1.0), far_corner(doc, 1.6));
        [0.5 * (i[0] + o[0]), 0.5 * (i[1] + o[1])]
    };
    let from = mid(&h);
    drag(&mut h, from, [1.3, 0.0]);
    assert_eq!(blocks(&h), 3, "{:?}", h.state().message);
    // The last block ends on the two corners of the outlet.
    let from = mid(&h);
    drag(&mut h, from, [1.3, 0.985]);
    assert_eq!(blocks(&h), 4, "{:?}", h.state().message);
    {
        let doc = h.state().history.doc();
        assert_eq!(
            doc.ties.values().filter(|t| matches!(t, Tie::Corner { .. })).count(),
            4,
            "{:?}",
            doc.ties
        );
    }
    picture(&mut h, "2-grown-along-the-walls.png");

    // Split: a cut along the duct through all four blocks.
    h.key_press(Key::S);
    h.run_steps(2);
    h.hover_at(at(&h, [-1.0, -1.3]));
    h.run_steps(3);
    picture(&mut h, "3-split-preview.png");
    click(&mut h, [-1.0, -1.3]);
    assert_eq!(blocks(&h), 8, "{:?}", h.state().message);

    // Select: drag a corner on the inner wall; it slides on the wall.
    h.key_press(Key::V);
    h.run_steps(2);
    let before = h.state().history.doc().clone();
    drag(&mut h, [0.0, -1.0], [-0.4, -0.9]);
    assert!(h.state().message.as_ref().is_none_or(|m| !m.1), "{:?}", h.state().message);
    {
        let doc = h.state().history.doc();
        assert_ne!(doc, &before, "{:?}", h.state().message);
        let frame = elbow_frame();
        let moved = doc
            .tops()
            .keys()
            .map(|&v| doc.p2(&frame, v))
            .any(|p| (p[0] + 0.4).abs() < 2e-3 && (p[1] + 1.0).abs() < 1e-9);
        assert!(moved, "the corner slid along the straight leg to x = -0.4");
    }

    // Undo and redo with the keys.
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run_steps(2);
    assert_eq!(h.state().history.doc(), &before);
    h.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z);
    h.run_steps(2);
    assert_ne!(h.state().history.doc(), &before);

    // An edge is selected by a click; + raises the count of its chain.
    click(&mut h, [-1.0, -1.15]);
    assert!(matches!(h.state().selection, Selection::Edge(..)), "{:?}", h.state().selection);
    let cells = |h: &Harness<'static, App>| {
        h.state()
            .history
            .doc()
            .file
            .blocks
            .iter()
            .map(|b| b.cells[0] * b.cells[1])
            .sum::<usize>()
    };
    let n = cells(&h);
    h.key_press(Key::Plus);
    h.run_steps(2);
    assert!(cells(&h) > n, "{:?}", h.state().message);

    h.state_mut().grid = true;
    picture(&mut h, "4-by-tie-with-grid.png");
    h.state_mut().colour = ColourMode::PerBlock;
    h.state_mut().shrink = true;
    h.state_mut().grid = false;
    picture(&mut h, "5-per-block-shrunk.png");
    h.state_mut().shrink = false;
    h.state_mut().colour = ColourMode::ByChain;
    picture(&mut h, "6-by-chain.png");

    h.key_press_modifiers(Modifiers::COMMAND, Key::S);
    h.run_steps(2);
    let out = h.state().out.clone();
    assert!(out.exists(), "{:?}", h.state().message);
    assert!(crate::model::sidecar_path(&out).exists());
    if let Some(dir) = pictures() {
        std::fs::copy(&out, std::path::Path::new(&dir).join("elbow-by-hand.json")).unwrap();
    }
    std::fs::remove_dir_all(out.parent().unwrap()).unwrap();
}

/// The corner of the newest cross edge on the wall of radius `r` of the
/// bend: the one furthest round the bend.
fn far_corner(doc: &Doc, r: f64) -> P2 {
    let frame = elbow_frame();
    doc.tops()
        .keys()
        .map(|&v| doc.p2(&frame, v))
        .filter(|p| p[0] > 1e-6 && p[1] < 1e-6 && ((p[0] * p[0] + p[1] * p[1]).sqrt() - r).abs() < 0.01)
        .max_by(|a, b| a[0].total_cmp(&b[0]))
        .unwrap()
}

fn elbow_frame() -> crate::curves::Frame3 {
    demo::builtin("elbow", CORNER_DEG).unwrap().1
}

/// Blocks started apart are joined: a gap is filled by a block on four
/// corners that are there, and a block is welded on by dropping its corners
/// on another's. Tab steps an edge on the airfoil through its ways.
#[test]
#[ignore = "needs a GPU or Mesa lavapipe"]
fn blocks_are_joined_and_tab_steps_the_way() {
    let (curves, frame, _) = demo::builtin("airfoil", CORNER_DEG).unwrap();
    let cx = crate::model::Ctx {
        curves: &curves,
        frame: &frame,
        cells: 8,
        smart: true,
    };
    let doc = demo::demo_airfoil(&cx).unwrap();
    let mut h = window("airfoil", doc);
    picture(&mut h, "7-airfoil-ring-by-tie.png");

    // Two free blocks beside the ring, a gap between them.
    let quad = |h: &mut Harness<'static, App>, x0: f64, x1: f64| {
        for p in [[x0, 1.15], [x1, 1.15], [x1, 1.45], [x0, 1.45]] {
            click(h, p);
        }
    };
    quad(&mut h, 1.9, 2.1);
    quad(&mut h, 2.3, 2.5);
    assert_eq!(blocks(&h), 7, "{:?}", h.state().message);
    let corners = h.state().history.doc().tops().len();
    // The gap is filled by a block on four corners that are there already.
    quad(&mut h, 2.1, 2.3);
    assert_eq!(blocks(&h), 8, "{:?}", h.state().message);
    assert_eq!(h.state().history.doc().tops().len(), corners);
    // A third block is joined by dropping its corners on the second one's.
    quad(&mut h, 2.65, 2.85);
    assert_eq!(blocks(&h), 9, "{:?}", h.state().message);
    h.key_press(Key::V);
    h.run_steps(2);
    drag(&mut h, [2.65, 1.15], [2.5, 1.15]);
    drag(&mut h, [2.65, 1.45], [2.5, 1.45]);
    assert_eq!(h.state().history.doc().tops().len(), corners + 2, "{:?}", h.state().message);
    picture(&mut h, "8-gap-filled-and-welded.png");

    // Tab on the edge along the upper side. The other way round the section
    // would fold the block: it is passed over, the edge goes straight, and
    // the next Tab brings the default rule back.
    let (upper, _) = demo::tie_near(&curves, [0.3, 0.3]);
    let doc = h.state().history.doc().clone();
    let (te, u) = (
        demo::corner_at(&doc, &cx, [1.0, 0.0]).unwrap(),
        demo::corner_at(&doc, &cx, upper).unwrap(),
    );
    assert!(matches!(resolve(&doc, &cx, te, u), Way::Follow { .. }));
    let on_edge = curves[0].at(0.5 * curves[0].closest(upper).0);
    h.hover_at(at(&h, on_edge));
    h.run_steps(3);
    h.key_press(Key::Tab);
    h.run_steps(2);
    assert_eq!(
        resolve(h.state().history.doc(), &cx, te, u),
        Way::Straight,
        "{:?}",
        h.state().message
    );
    assert!(
        h.state().message.as_ref().is_some_and(|m| m.0.contains("passed over")),
        "{:?}",
        h.state().message
    );
    picture(&mut h, "9-an-edge-set-straight.png");
    h.key_press(Key::Tab);
    h.run_steps(2);
    assert_eq!(h.state().history.doc().route(te, u), crate::model::Route::Auto);
    assert!(matches!(resolve(h.state().history.doc(), &cx, te, u), Way::Follow { .. }));
}
