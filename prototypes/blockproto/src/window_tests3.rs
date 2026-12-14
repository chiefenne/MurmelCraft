//! The 3D window driven like a person would, through egui_kittest, on the
//! built-in duct, pipe and tee. Needs a GPU or Mesa lavapipe, so the tests are
//! ignored in a plain `cargo test`; `check.sh` runs them. With
//! `BLOCKPROTO_PICTURES=DIR` they also write pictures of the window.

use egui::{Key, Modifiers};
use egui_kittest::Harness;

use crate::app3::{App3, Colour3, Tool3};
use crate::demo3;
use crate::model3::{Ctx3, Doc3, Pick3, Route3, Tie3, edge_points3};
use crate::shapes3::{BEND_R, DUCT_H, PIPE_R, TEE_BRANCH, TEE_H, TEE_HALF};
use crate::surf::V3;

pub(crate) fn window(shape: &str, doc: impl FnOnce(&Ctx3) -> Doc3) -> Harness<'static, App3> {
    let dir = std::env::temp_dir().join(format!("blockproto-window3-{}-{shape}", std::process::id()));
    demo3::write_builtin(shape, &dir).unwrap();
    let stl = dir.join(format!("{shape}.stl"));
    let (surf, _) = demo3::builtin(shape).unwrap();
    let doc = doc(&Ctx3 {
        surf: &surf,
        cells: 6,
        smart: true,
        lenient: false,
    });
    let mut app = App3::new(surf, &stl, doc, dir.join("topo.json")).unwrap();
    app.cues.rock_idle = false;
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .with_pixels_per_point(2.0)
        .with_render_cursor(false)
        .with_theme(egui::Theme::Dark)
        .wgpu()
        .build_eframe(move |cc| {
            cc.egui_ctx.set_fonts(crate::app::fonts());
            app
        });
    h.run_steps(3);
    h
}

pub(crate) fn at(h: &Harness<'static, App3>, p: V3) -> egui::Pos2 {
    h.state().screen_of(p).unwrap()
}

pub(crate) fn click_at(h: &mut Harness<'static, App3>, s: egui::Pos2) {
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

pub(crate) fn pictures() -> Option<String> {
    std::env::var("BLOCKPROTO_PICTURES").ok().filter(|d| !d.is_empty())
}

pub(crate) fn picture(h: &mut Harness<'static, App3>, name: &str) {
    let Some(dir) = pictures() else {
        return;
    };
    h.run_steps(3);
    let img = h.render().unwrap();
    std::fs::create_dir_all(&dir).unwrap();
    img.save(std::path::Path::new(&dir).join(format!("{name}.png"))).unwrap();
}

pub(crate) fn look(h: &mut Harness<'static, App3>, yaw: f64, pitch: f64) {
    h.state_mut().look_from(yaw, pitch);
    h.run_steps(3);
}

pub(crate) fn click(h: &mut Harness<'static, App3>, p: V3) {
    let s = at(h, p);
    click_at(h, s);
}

pub(crate) fn blocks(h: &Harness<'static, App3>) -> usize {
    h.state().history.doc().file.blocks.len()
}

pub(crate) fn said(h: &Harness<'static, App3>) -> String {
    h.state().message.clone().map(|m| m.0).unwrap_or_default()
}

/// A drag in steps, with a picture of the preview before the release.
pub(crate) fn drag(h: &mut Harness<'static, App3>, from: V3, to: V3, shot: Option<&str>) {
    let (a, b) = (at(h, from), at(h, to));
    h.hover_at(a);
    h.run_steps(2);
    h.drag_at(a);
    h.run_steps(1);
    for k in 1..=8 {
        h.hover_at(a + (b - a) * (k as f32 / 8.0));
        h.run_steps(1);
    }
    if let Some(name) = shot {
        picture(h, name);
    }
    h.event(egui::Event::PointerButton {
        pos: b,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    h.run_steps(2);
}

/// Saves the blocking with its STL where the check script finds it for
/// KoflCraft's mesher.
pub(crate) fn keep_for_kofl(h: &mut Harness<'static, App3>, name: &str) {
    h.key_press_modifiers(Modifiers::COMMAND, Key::S);
    h.run_steps(2);
    let out = h.state().out.clone();
    assert!(out.exists(), "{}", said(h));
    let Some(dir) = pictures() else { return };
    let to = std::path::Path::new(&dir).join(name);
    std::fs::create_dir_all(&to).unwrap();
    for entry in std::fs::read_dir(out.parent().unwrap()).unwrap() {
        let path = entry.unwrap().path();
        std::fs::copy(&path, to.join(path.file_name().unwrap())).unwrap();
    }
}

/// Invariant: a person can block the duct by hand: a first block corner by
/// corner (eight clicks, the view turned in between), a second swept round
/// the bend by dragging its face, a split, an edge set straight with Tab,
/// a corner slid along its crease, undo, redo and save. Breaks if a click
/// misses its snap target, the sweep's distance does not follow the
/// pointer or an edit loses a tie. The only test of these tools as the
/// window offers them; the model tests call the functions directly.
#[test]
#[ignore = "needs a GPU or Mesa lavapipe"]
fn the_duct_is_blocked_by_hand() {
    let (r, d) = (BEND_R, DUCT_H);
    let mut h = window("duct", |_| Doc3::empty());
    assert_eq!(h.state().tool, Tool3::Corners);
    // From above: the four corners of the top face, clicked a little off.
    look(&mut h, -110.0, 55.0);
    click(&mut h, [-1.0, -r - d, d]);
    click(&mut h, [-1.0, -r + d, d]);
    click(&mut h, [-0.4, -r + d - 0.02, d]);
    assert_eq!(h.state().picks.len(), 3, "{}", said(&h));
    h.hover_at(at(&h, [-0.4, -r - d + 0.02, d]));
    picture(&mut h, "3d-3-corner-by-corner");
    click(&mut h, [-0.4, -r - d + 0.02, d]);
    assert_eq!(h.state().picks.len(), 4);
    assert!(said(&h).starts_with("A face."), "{}", said(&h));
    // From below: the four corners across.
    look(&mut h, -110.0, -55.0);
    click(&mut h, [-1.0, -r - d, -d]);
    click(&mut h, [-1.0, -r + d, -d]);
    click(&mut h, [-0.4, -r + d - 0.02, -d]);
    click(&mut h, [-0.4, -r - d + 0.02, -d]);
    assert_eq!(blocks(&h), 1, "{}", said(&h));
    {
        let doc = h.state().history.doc();
        let ties: Vec<Tie3> = doc.corners().into_iter().map(|v| doc.tie(v)).collect();
        assert_eq!(ties.iter().filter(|t| matches!(t, Tie3::Fixed { .. })).count(), 4, "{ties:?}");
        assert_eq!(ties.iter().filter(|t| matches!(t, Tie3::Line { .. })).count(), 4, "{ties:?}");
        // The clicks were two hundredths off: the snap put them on the creases.
        assert!(doc.corners().into_iter().all(|v| ((doc.p(v)[1] + r).abs() - d).abs() < 1e-9));
    }
    // Extrude: the far face dragged into the bend is swept along the duct.
    look(&mut h, -110.0, 55.0);
    h.key_press(Key::E);
    h.run_steps(1);
    let a = 0.2 / r;
    drag(
        &mut h,
        [-0.4, -r, 0.0],
        [r * a.sin(), -r * a.cos(), 0.0],
        Some("3d-4-a-face-swept-into-the-bend"),
    );
    assert_eq!(blocks(&h), 2, "{}", said(&h));
    assert!(said(&h).starts_with("Swept"), "{}", said(&h));
    {
        let doc = h.state().history.doc();
        let far: Vec<V3> = doc.corners().into_iter().map(|v| doc.p(v)).filter(|p| p[0] > 0.05).collect();
        assert_eq!(far.len(), 4, "{far:?}");
        for p in &far {
            let turn = p[0].atan2(-p[1]);
            assert!((turn - a).abs() < 0.03, "{turn} against {a}");
        }
        assert!(doc.corners().into_iter().all(|v| doc.tie(v).on_surface()));
    }
    // Split the first block across its length.
    h.key_press(Key::S);
    h.run_steps(1);
    click(&mut h, [-0.7, -r - d, d]);
    assert_eq!(blocks(&h), 3, "{}", said(&h));
    // Move: Tab sets the bent crease edge straight; a corner slides on its crease.
    h.key_press(Key::V);
    h.run_steps(1);
    let on_bend = [
        r * (0.5 * a).sin() - d * (0.5 * a).sin(),
        -r * (0.5 * a).cos() - d * (0.5 * a).cos(),
        d,
    ];
    let on_bend = [on_bend[0] * (r + d) / r, on_bend[1], on_bend[2]];
    let on_edge = {
        let doc = h.state().history.doc();
        let cx = Ctx3 {
            surf: &h.state().surf,
            cells: 6,
            smart: true,
            lenient: false,
        };
        let (a, b) = doc
            .edges()
            .into_iter()
            .find(|&(a, b)| {
                doc.p(a)[2] > 0.0 && doc.p(b)[2] > 0.0 && doc.p(b)[0].max(doc.p(a)[0]) > 0.05 && doc.p(a)[1].min(doc.p(b)[1]) < -r
            })
            .unwrap();
        let _ = on_bend;
        (a, b, crate::surf::at_fraction3(&edge_points3(doc, &cx, a, b), 0.5))
    };
    h.hover_at(at(&h, on_edge.2));
    h.run_steps(2);
    h.key_press(Key::Tab);
    h.run_steps(2);
    assert_eq!(
        h.state().history.doc().route(on_edge.0, on_edge.1),
        Route3::Straight,
        "{}",
        said(&h)
    );
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run_steps(2);
    assert_eq!(h.state().history.doc().route(on_edge.0, on_edge.1), Route3::Auto);
    let corner = h.state().history.doc().corners().into_iter().find(|&v| {
        let p = h.state().history.doc().p(v);
        (p[0] + 0.7).abs() < 0.02 && p[1] < -r && p[2] > 0.0
    });
    let corner = corner.expect("the split made a corner on the near top crease");
    drag(&mut h, [-0.7, -r - d, d], [-0.6, -r - d, d], None);
    {
        let doc = h.state().history.doc();
        assert!((doc.p(corner)[0] + 0.6).abs() < 0.01, "{:?} {}", doc.p(corner), said(&h));
        assert!(matches!(doc.tie(corner), Tie3::Line { .. }));
        assert!(((doc.p(corner)[1] + r).abs() - d).abs() < 1e-9 && (doc.p(corner)[2] - d).abs() < 1e-9);
    }
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z);
    h.run_steps(2);
    assert_eq!(blocks(&h), 3);
    h.state_mut().colour = Colour3::PerBlock;
    h.state_mut().cues.flat_faces = true;
    look(&mut h, -125.0, 35.0);
    picture(&mut h, "3d-5-a-colour-per-block");
    keep_for_kofl(&mut h, "duct-by-hand");
}

/// Invariant: on the round pipe a quad clicked on the wall is pulled
/// inwards along the wall's normals, the work plane cuts the pipe open and
/// takes a corner inside, and the Section tool finds the section through
/// a point of the bend and sweeps it. Breaks if the pull goes outwards,
/// the plane's inside is not found on an open cut, or the section tool
/// loses the pipe's direction. The only test of pull, work plane and
/// Section as the window offers them.
#[test]
#[ignore = "needs a GPU or Mesa lavapipe"]
fn the_pipe_takes_a_pulled_quad_a_work_plane_and_a_section() {
    let (big, r) = (BEND_R, PIPE_R);
    let on_wall = |x: f64, deg: f64| [x, -big - r * deg.to_radians().cos(), r * deg.to_radians().sin()];
    let mut h = window("pipe", |_| Doc3::empty());
    look(&mut h, -110.0, 60.0);
    // A quad on the wall: two corners on the rim, two on triangle corners.
    for p in [on_wall(-1.0, 45.0), on_wall(-1.0, 135.0), on_wall(-0.5, 135.0), on_wall(-0.5, 45.0)] {
        click(&mut h, p);
    }
    assert_eq!(h.state().picks.len(), 4, "{}", said(&h));
    let ties: Vec<Tie3> = h
        .state()
        .picks
        .iter()
        .map(|p| if let Pick3::New(_, t) = p { *t } else { Tie3::Free })
        .collect();
    assert_eq!(ties.iter().filter(|t| matches!(t, Tie3::Line { .. })).count(), 2, "{ties:?}");
    assert_eq!(ties.iter().filter(|t| matches!(t, Tie3::Vertex { .. })).count(), 2, "{ties:?}");
    let middle = [-0.75, -big, r * 45f64.to_radians().sin()];
    drag(
        &mut h,
        middle,
        [middle[0], middle[1], middle[2] - 0.12],
        Some("3d-6-a-wall-quad-pulled-inwards"),
    );
    assert_eq!(blocks(&h), 1, "{}", said(&h));
    assert!(said(&h).starts_with("Pulled off the wall"), "{}", said(&h));
    {
        let doc = h.state().history.doc();
        let inner: Vec<V3> = doc
            .corners()
            .into_iter()
            .filter(|&v| !doc.tie(v).on_surface())
            .map(|v| doc.p(v))
            .collect();
        assert_eq!(inner.len(), 4);
        for p in inner {
            let radius = ((p[1] + big).powi(2) + p[2].powi(2)).sqrt();
            assert!((radius - (r - 0.12)).abs() < 0.02, "{radius}");
        }
    }
    // The work plane cuts the pipe open along its length; a click inside
    // lands on the plane, a click by its outline on the wall.
    h.state_mut().set_plane(true, Some([0.0, -big, 0.0]));
    h.run_steps(3);
    assert_eq!(h.state().plane.normal, [0.0, 0.0, 1.0]);
    click(&mut h, [-0.3, -big + 0.05, 0.0]);
    click(&mut h, [-0.3, -big + r - 0.01, 0.0]);
    {
        let picks = &h.state().picks;
        assert_eq!(picks.len(), 2, "{}", said(&h));
        assert!(matches!(picks[0], Pick3::New(p, Tie3::Free) if p[2].abs() < 1e-9), "{:?}", picks[0]);
        assert!(
            matches!(picks[1], Pick3::New(p, Tie3::Wall) if p[2].abs() < 1e-9 && (p[1] + big - r).abs() < 1e-3),
            "{:?}",
            picks[1]
        );
    }
    h.hover_at(at(&h, [0.2, -big - 0.1, 0.0]));
    picture(&mut h, "3d-7-work-plane-for-corners-inside");
    h.key_press(Key::Escape);
    h.state_mut().set_plane(false, None);
    h.run_steps(3);
    // Section: point at the wall in the bend, take the section, sweep it.
    h.key_press(Key::X);
    h.run_steps(1);
    let turn = 45f64.to_radians();
    let on_bend = [big * turn.sin(), -big * turn.cos(), r];
    h.hover_at(at(&h, on_bend));
    picture(&mut h, "3d-8-the-section-under-the-pointer");
    click(&mut h, on_bend);
    assert_eq!(h.state().picks.len(), 4, "{}", said(&h));
    let further = 70f64.to_radians();
    drag(
        &mut h,
        [big * turn.sin(), -big * turn.cos(), 0.0],
        [big * further.sin(), -big * further.cos(), 0.0],
        Some("3d-9-the-section-swept-along-the-pipe"),
    );
    assert_eq!(blocks(&h), 2, "{}", said(&h));
    assert!(said(&h).starts_with("Swept"), "{}", said(&h));
    {
        let doc = h.state().history.doc();
        let swept = doc.file.blocks[1].vertices;
        for v in swept {
            assert!(doc.tie(v).on_surface());
            assert!(h.state().surf.closest(doc.p(v)).2 < 1e-9);
        }
        let turns: Vec<f64> = swept.iter().map(|&v| doc.p(v)[0].atan2(-doc.p(v)[1]).to_degrees()).collect();
        let near = turns.iter().filter(|t| (**t - 45.0).abs() < 4.0).count();
        let far = turns.iter().filter(|t| (**t - 70.0).abs() < 4.0).count();
        assert_eq!((near, far), (4, 4), "{turns:?}");
    }
    keep_for_kofl(&mut h, "pipe-by-hand");
}

/// Invariant: the window opens on both built-in shapes with their demo
/// blockings, draws the geometry through MurmelCraft's renderer and the
/// block layer over it. Breaks if the session, the renderer or the
/// overlay's projection fall apart. The first thing to look at when the
/// other window tests fail.
#[test]
#[ignore = "needs a GPU or Mesa lavapipe"]
fn the_demo_blockings_show() {
    let mut h = window("pipe", |cx| demo3::demo_pipe(cx).unwrap());
    assert_eq!(h.state().history.doc().file.blocks.len(), 30);
    let p = at(&h, [0.0, -crate::shapes3::BEND_R, 0.0]);
    assert!(p.x > 0.0 && p.x < 1110.0 && p.y > 0.0 && p.y < 872.0, "{p:?}");
    picture(&mut h, "3d-1-pipe-with-core");
    let mut h = window("duct", |cx| demo3::demo_duct(cx).unwrap());
    picture(&mut h, "3d-2-duct-swept");
}

/// A click with Shift held.
pub(crate) fn shift_click(h: &mut Harness<'static, App3>, p: V3) {
    h.event(egui::Event::ModifiersChanged(Modifiers::SHIFT));
    h.run_steps(1);
    click(h, p);
    h.event(egui::Event::ModifiersChanged(Modifiers::NONE));
    h.run_steps(1);
}

/// Invariant: on the tee a person builds a block in each leg apart from
/// the others, and connects them: a sweep towards the junction stops at
/// it and lands on its corners, two clicks with the Connect tool bridge
/// the two blocks of the main duct, a Shift + click welds the face of
/// the branch's block onto the junction's block, and focus and shrink
/// show the result. Breaks if a sweep runs into the junction, the bridge
/// takes the wrong faces or pairs their corners with a twist, or the weld
/// leaves corners apart. The only test of the Connect tool, of focus and
/// of shrink as the window offers them.
#[test]
#[ignore = "needs a GPU or Mesa lavapipe"]
fn the_tee_is_connected_by_hand() {
    let (half, length) = (TEE_H, TEE_HALF);
    let mut h = window("tee", |_| Doc3::empty());
    look(&mut h, -115.0, 40.0);
    // A block in each leg of the main duct: the section under the pointer,
    // swept towards the junction.
    for side in [-1.0, 1.0] {
        h.key_press(Key::X);
        h.run_steps(1);
        click(&mut h, [side * 1.0, 0.0, half]);
        assert_eq!(h.state().picks.len(), 4, "{}", said(&h));
        drag(&mut h, [side * 1.0, 0.0, 0.0], [side * half, 0.0, 0.0], None);
        assert!(said(&h).starts_with("Swept"), "{}", said(&h));
    }
    {
        let doc = h.state().history.doc();
        assert_eq!((doc.file.blocks.len(), doc.corners().len()), (2, 16), "{}", said(&h));
        let at_junction = doc
            .corners()
            .into_iter()
            .filter(|&v| (doc.p(v)[0].abs() - half).abs() < 1e-9)
            .count();
        assert_eq!(at_junction, 8, "both sweeps stop at the junction");
        let fixed = doc
            .corners()
            .into_iter()
            .filter(|&v| matches!(doc.tie(v), Tie3::Fixed { .. }))
            .count();
        assert_eq!(fixed, 4, "on the junction's four corners of lines");
    }
    // Connect: the first face, then the second; a block bridges them.
    h.key_press(Key::B);
    h.run_steps(1);
    assert_eq!(h.state().tool, Tool3::Connect);
    click(&mut h, [-half, 0.0, 0.0]);
    assert!(h.state().connect_from.is_some(), "{}", said(&h));
    h.hover_at(at(&h, [half, 0.0, 0.0]));
    picture(&mut h, "3d-10-a-bridge-between-two-blocks");
    click(&mut h, [half, 0.0, 0.0]);
    assert!(said(&h).starts_with("Bridged"), "{}", said(&h));
    assert_eq!((blocks(&h), h.state().history.doc().corners().len()), (3, 16));
    // The branch: a block that stops short of the junction.
    h.key_press(Key::X);
    h.run_steps(1);
    click(&mut h, [0.0, 0.9, half]);
    assert_eq!(h.state().picks.len(), 4, "{}", said(&h));
    drag(&mut h, [0.0, 0.9, 0.0], [0.0, 0.4, 0.0], None);
    assert_eq!((blocks(&h), h.state().history.doc().corners().len()), (4, 24), "{}", said(&h));
    // Its lower face is welded onto the junction block's face: the click
    // near the upper side of the face, where the junction's face does not
    // lie in front of it.
    h.key_press(Key::B);
    h.run_steps(1);
    click(&mut h, [0.0, 0.4, 0.2]);
    let first = h.state().connect_from.expect("the branch block's lower face");
    {
        let doc = h.state().history.doc();
        assert!(
            first.iter().all(|&v| (doc.p(v)[1] - 0.4).abs() < 0.02),
            "{:?}",
            first.map(|v| doc.p(v))
        );
    }
    h.hover_at(at(&h, [0.0, half, 0.0]));
    picture(&mut h, "3d-11-two-faces-about-to-be-welded");
    shift_click(&mut h, [0.0, half, 0.0]);
    assert!(said(&h).starts_with("Faces welded"), "{}", said(&h));
    assert_eq!((blocks(&h), h.state().history.doc().corners().len()), (4, 20));
    // The branch's block grows on to the rim.
    h.key_press(Key::E);
    h.run_steps(1);
    drag(&mut h, [0.0, 0.9, 0.0], [0.0, half + TEE_BRANCH + 0.05, 0.0], None);
    assert_eq!((blocks(&h), h.state().history.doc().corners().len()), (5, 24), "{}", said(&h));
    {
        let doc = h.state().history.doc();
        let rim = doc
            .corners()
            .into_iter()
            .filter(|&v| (doc.p(v)[1] - (half + TEE_BRANCH)).abs() < 1e-9)
            .count();
        assert_eq!(rim, 4, "the last block ends on the branch's rim");
        assert!(doc.corners().into_iter().all(|v| doc.p(v)[0].abs() <= length + 1e-9));
    }
    // Focus: the junction's block is selected, all but it and its
    // neighbours are ghosts. Then every block shrunk, a colour each.
    h.key_press(Key::V);
    h.run_steps(1);
    // A point of the junction block's top face with no edge behind it.
    click(&mut h, [-0.1, -0.05, half]);
    assert_eq!(h.state().selection, crate::app3::Selection3::Block(2), "{}", said(&h));
    h.key_press(Key::G);
    h.run_steps(2);
    assert!(h.state().cues.focus);
    picture(&mut h, "3d-12-focus-on-one-block-the-rest-are-ghosts");
    h.key_press(Key::G);
    h.key_press(Key::Escape);
    h.key_press(Key::H);
    h.state_mut().colour = Colour3::PerBlock;
    h.run_steps(2);
    assert!(h.state().cues.shrink > 0.0);
    picture(&mut h, "3d-13-every-block-shrunk");
    keep_for_kofl(&mut h, "tee-by-hand");
}

/// Invariant: with an inset set, a corner clicked on the wall lands that
/// far inside it, on the side of the wall where the duct is, and is free.
/// Breaks if the inset goes outwards or a tied corner is made. The only
/// test of the inset.
#[test]
#[ignore = "needs a GPU or Mesa lavapipe"]
fn a_corner_lands_inside_the_wall_by_the_inset() {
    let (big, r) = (BEND_R, PIPE_R);
    let mut h = window("pipe", |_| Doc3::empty());
    look(&mut h, -110.0, 60.0);
    h.state_mut().inset = 0.1;
    let on_top = [-0.75, -big, r];
    h.hover_at(at(&h, on_top));
    picture(&mut h, "3d-14-a-corner-inside-the-wall");
    click(&mut h, on_top);
    let picks = h.state().picks.clone();
    assert_eq!(picks.len(), 1, "{}", said(&h));
    let Pick3::New(p, tie) = picks[0] else { panic!("{:?}", picks[0]) };
    assert_eq!(tie, Tie3::Free);
    let radius = ((p[1] + big).powi(2) + p[2].powi(2)).sqrt();
    assert!((radius - (r - 0.1)).abs() < 0.01, "{radius}");
}
