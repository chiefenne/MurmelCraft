use std::path::{Path, PathBuf};

use mesh_blocking::{BlockFile, PatchFile, TOPOLOGY_FORMAT, TopologyFile};

use super::*;
use mesh_blocking::build::{Corner, GrowWay as GrowWayKey};

/// The made-up tee of the prototype's round 3, blocked by hand (5
/// blocks on `tee.stl`; `test-fixtures/blocking/tee`).
pub(crate) fn tee_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-fixtures/blocking/tee/topo.json")
}

/// Two unit cubes side by side along x, the first block's faces
/// numbered as KoflCraft numbers them; no wall.
pub(crate) fn two_boxes() -> TopologyFile {
    let mut vertices = Vec::new();
    for z in [0.0, 1.0] {
        for (x, y) in [
            (0.0, 0.0),
            (1.0, 0.0),
            (1.0, 1.0),
            (0.0, 1.0),
            (2.0, 0.0),
            (2.0, 1.0),
        ] {
            vertices.push([x, y, z]);
        }
    }
    let b = |q: [usize; 4]| {
        [
            q[0],
            q[1],
            q[2],
            q[3],
            q[0] + 6,
            q[1] + 6,
            q[2] + 6,
            q[3] + 6,
        ]
    };
    let blocks = vec![
        BlockFile {
            vertices: b([0, 1, 2, 3]),
            cells: [2, 2, 2],
            domain: "fluid".into(),
            name: None,
        },
        BlockFile {
            vertices: b([1, 4, 5, 2]),
            cells: [2, 2, 2],
            domain: "fluid".into(),
            name: None,
        },
    ];
    let mut faces = Vec::new();
    for blk in &blocks {
        for q in block_faces(blk) {
            faces.push(q);
        }
    }
    // every face but the shared one (1-2-8-7) is a wall
    let shared = model::face_key([1, 2, 8, 7]);
    faces.retain(|q| model::face_key(*q) != shared);
    TopologyFile {
        units: None,
        format: TOPOLOGY_FORMAT.into(),
        format_version: "1.0".into(),
        vertices,
        ties: Default::default(),
        edges: Vec::new(),
        blocks,
        zones: Default::default(),
        patches: vec![PatchFile {
            name: "walls".into(),
            role: None,
            periodic: None,
            faces,
        }],
        surfaces: Vec::new(),
        junctions: Vec::new(),
        interfaces: Vec::new(),
        revolutions: Vec::new(),
        reference: None,
        proposal: None,
        meshes: Vec::new(),
        exact: Vec::new(),
    }
}

/// Invariant: a blocking opens with its STL wall read into the crate's
/// meshes, and the crate's check passes on it with its cell count.
/// Breaks when the wall is not handed to the crate (the check refuses a
/// topology whose STL surface is not read) or the file is not read as
/// KoflCraft writes it. The contract test runs kofl mesh on the saved
/// file; this one checks the open alone.
#[test]
fn the_tee_opens_with_its_wall_and_passes_the_check() {
    let b = Blocking::open(&tee_path(), Look::default()).expect("opens");
    assert_eq!(b.file.blocks.len(), 5);
    assert!(b.notes.is_empty(), "{:?}", b.notes);
    assert_eq!(b.file.meshes.len(), 1, "the tee's STL is read");
    assert!(b.file.meshes[0].2.len() > 100, "its triangles");
    assert!(b.check.passed, "{:?}", b.check.issues);
    assert!(b.check.cells > 0);
    assert_eq!(b.wall_files().len(), 1);
}

/// Invariant: a file that is not a block topology, or of another format
/// version, is refused with BLOCKING001 and says why. Breaks when any
/// JSON opens as an empty blocking. No other test feeds a wrong file.
#[test]
fn a_wrong_file_is_refused() {
    let dir = std::env::temp_dir().join(format!("murmel-blocking-wrong-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let p = dir.join("x.json");
    std::fs::write(&p, r#"{"format": "something", "format_version": "1.0", "vertices": [], "blocks": [], "patches": []}"#).expect("write");
    let e = Blocking::open(&p, Look::default()).expect_err("refused");
    assert_eq!(e.code, "BLOCKING001");
    assert!(
        e.message.contains("koflcraft.block-topology"),
        "{}",
        e.message
    );
    let mut f = two_boxes();
    f.format_version = "9.9".into();
    std::fs::write(&p, serde_json::to_string(&f).expect("json")).expect("write");
    let e = Blocking::open(&p, Look::default()).expect_err("refused");
    assert!(e.message.contains("9.9"), "{}", e.message);
}

/// Invariant: save writes a file that reads back as the same topology,
/// and the new place becomes the blocking's path. Breaks when the
/// file's entries are lost on the way (a field not written) or the
/// walls' triangles leak into the file. The contract test grids the
/// saved file.
#[test]
fn save_round_trips() {
    let mut b = Blocking::open(&tee_path(), Look::default()).expect("opens");
    let dir = std::env::temp_dir().join(format!("murmel-blocking-save-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let out = dir.join("again.json");
    b.save(&out).expect("saved");
    assert_eq!(b.path, out);
    let text = std::fs::read_to_string(&out).expect("read");
    assert!(!text.contains("meshes"), "the wall is not part of the file");
    let back = parse(text.as_bytes()).expect("parses");
    let mut before = b.file.clone();
    before.meshes.clear();
    assert_eq!(back, before);
}

/// Invariant: every block edge is drawn once (a shared edge once), each
/// corner a block uses has one mark, and a selected block lights its
/// twelve edges in the selection colour. Breaks when shared edges are
/// drawn twice (they would darken and double the halos) or the
/// selection is not passed to the renderer. The render test checks the
/// picture; this one the lines handed over.
#[test]
fn draw_lists_each_edge_once_and_lights_the_selection() {
    let tokens = crate::theme::Tokens::builtin().expect("tokens");
    let mut b = Blocking::from_file(Path::new("/x/topo.json"), two_boxes(), Look::default());
    assert!(b.check.passed, "{:?}", b.check.issues);
    let d = b.draw(&tokens);
    // 2 cubes sharing a face: 12 + 12 - 4 edges, straight
    assert_eq!(d.lines.len(), 20);
    assert_eq!(d.marks.len(), 12);
    assert!(d.lines.iter().all(|l| !l.selected));
    b.select(Some(Pick::Block(1)), false);
    let d2 = b.draw(&tokens);
    assert_eq!(d2.lines.iter().filter(|l| l.selected).count(), 12);
    assert!(d2.revision > d.revision, "a new selection is drawn again");
    assert_eq!(d.lo, [0.0, 0.0, 0.0]);
    assert_eq!(d.hi, [2.0, 1.0, 1.0]);
}

/// Invariant: a curved edge of the file is drawn along its curve, as the
/// crate's evaluator gives it, ends on its corners. Breaks when arcs and
/// splines are drawn straight or the samples run from the wrong end. The
/// tee's edges are splines; no other test looks at their points.
#[test]
fn curved_edges_follow_their_curve() {
    let mut f = two_boxes();
    f.edges.push(mesh_blocking::EdgeFile {
        vertices: [1, 0],
        curve: mesh_blocking::CurveFile::Arc {
            through: [0.5, -0.2, 0.0],
        },
        distribution: mesh_blocking::DistributionFile::Uniform,
        way: None,
        must_pass: Vec::new(),
    });
    let b = Blocking::from_file(Path::new("/x/t.json"), f, Look::default());
    let pts = b.edge_points([0, 1]);
    assert_eq!(pts.len(), CURVE_SAMPLES + 1);
    assert_eq!(pts[0], [0.0, 0.0, 0.0]);
    assert_eq!(pts[CURVE_SAMPLES], [1.0, 0.0, 0.0]);
    let mid = pts[CURVE_SAMPLES / 2];
    assert!(
        (mid[1] + 0.2).abs() < 1e-9,
        "through the arc's point: {mid:?}"
    );
}

/// Invariant: a broken topology opens and its check lists the issues,
/// naming the blocks it can (the live check warns, never refuses,
/// BE-40). Breaks when a failed check refuses the open or loses the
/// issues. The panel shows this list.
#[test]
fn a_failed_check_lists_its_issues() {
    let mut f = two_boxes();
    // block 1 asks for 3 cells where block 0 has 2 on the shared edges
    f.blocks[1].cells = [2, 3, 2];
    let b = Blocking::from_file(Path::new("/x/t.json"), f, Look::default());
    assert!(!b.check.passed);
    assert!(!b.check.issues.is_empty());
    assert!(
        b.check.issues.iter().any(|i| !i.message.is_empty()),
        "{:?}",
        b.check.issues
    );
}

/// Invariant: ids round-trip and only name items of the blocking: a
/// shared edge and face have one id whichever way they are written.
/// Breaks when the corner order of an id matters or an id outside the
/// blocking is taken. block.select relies on it.
#[test]
fn ids_name_items_of_the_blocking() {
    let b = Blocking::from_file(Path::new("/x/t.json"), two_boxes(), Look::default());
    for id in ["corner:3", "edge:2-1", "face:8-7-2-1", "block:1"] {
        let p = Pick::parse(id, &b).unwrap_or_else(|| panic!("{id}"));
        assert_eq!(Pick::parse(&p.id(), &b), Some(p));
    }
    assert_eq!(Pick::parse("edge:2-1", &b), Some(Pick::Edge([1, 2])));
    assert_eq!(
        Pick::parse("face:8-7-2-1", &b),
        Some(Pick::Face([1, 2, 7, 8]))
    );
    for bad in [
        "corner:99",
        "edge:0-2",
        "block:2",
        "face:0-1-2-4",
        "cell:1",
        "corner:x",
    ] {
        assert_eq!(Pick::parse(bad, &b), None, "{bad}");
    }
}

/// Invariant: a click picks what is in front: on a corner the corner, on
/// the middle of an edge the edge, inside a face the front face (not the
/// one behind it), and with the filter Blocks that face's block. Breaks
/// when the depth order is turned (the back face would win) or the
/// filter is ignored. The window test clicks through the same tool.
#[test]
fn a_click_picks_the_front_item() {
    let mut b = Blocking::from_file(Path::new("/x/t.json"), two_boxes(), Look::default());
    let mut cam = Camera::default();
    cam.set_standard(crate::camera::StandardView::FRONT);
    cam.projection = crate::camera::Projection::Orthographic;
    let bounds = murmel_mesh::Bounds {
        min: [0.0, 0.0, 0.0],
        max: [2.0, 1.0, 1.0],
    };
    let px = [800.0, 600.0];
    cam.fit(&bounds, px[0] / px[1]);
    let (o, r) = ([1.0, 0.5, 0.5], 1.5);
    let ndc_of = |p: [f64; 3]| cam.project(o, r, px[0] / px[1], p).expect("in front");
    // the front view looks along +y: the face y = 0 of block 0 is in front
    let corner = ndc_of([0.0, 0.0, 0.0]);
    assert_eq!(b.pick(&cam, corner, px, o, r), Some(Pick::Corner(0)));
    let edge_mid = ndc_of([0.5, 0.0, 0.0]);
    assert_eq!(b.pick(&cam, edge_mid, px, o, r), Some(Pick::Edge([0, 1])));
    let face_mid = ndc_of([0.5, 0.0, 0.5]);
    assert_eq!(
        b.pick(&cam, face_mid, px, o, r),
        Some(Pick::Face(model::face_key([0, 1, 7, 6])))
    );
    b.filter = Filter::Blocks;
    let second = ndc_of([1.5, 0.0, 0.5]);
    assert_eq!(b.pick(&cam, second, px, o, r), Some(Pick::Block(1)));
    b.filter = Filter::Edges;
    assert_eq!(
        b.pick(&cam, face_mid, px, o, r),
        None,
        "no edge near the face's middle"
    );
}

/// Invariant: the look's limits hold, its defaults are the cards'
/// (hidden dimmed, fade, halos and rock view on, wall at 35 %), and a
/// look that breaks a limit is refused. Breaks when a default drifts
/// from the maintainer's cards 13 and 14 or a limit is lost.
#[test]
fn the_look_starts_as_the_cards_say() {
    let l = Look::default();
    assert_eq!(l.hidden, Hidden::Dimmed);
    assert!(l.fade > 0.0 && l.halos && l.rock);
    assert!((l.wall_opacity - 0.35).abs() < 1e-6);
    assert!(l.check().is_ok());
    let bad = Look { line_px: 40.0, ..l };
    assert!(bad.check().is_err());
}

/// Invariant: the block numbers a check message names are found, and
/// numbers past the blocking are not. Breaks when "block 3" is missed
/// (the panel could not mark the block) or a count is taken for a block.
#[test]
fn check_messages_name_their_blocks() {
    assert_eq!(named_blocks("block 3 is inverted", 5), vec![3]);
    assert_eq!(named_blocks("blocks 1 and 4 share a face", 5), vec![1, 4]);
    assert_eq!(named_blocks("block 9 of 12 cells", 5), Vec::<usize>::new());
}

// ---- stage M2 "Corners" --------------------------------------------------------

/// Invariant (BE-07, BE-40): corners placed in an empty blocking are
/// edits of the shared crate, each one step; the moves of one gesture
/// are one step; undo and redo walk the steps and bring back the
/// selection; the unsaved mark follows the history (back at the saved
/// state it goes). Breaks when the history records every move of a drag,
/// an undo loses the wall's triangles, or the mark ignores undo. The
/// tool tests run the same through the registry.
#[test]
fn corners_are_steps_and_a_gesture_is_one() {
    let dir = std::env::temp_dir().join(format!("murmel-blocking-steps-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let path = dir.join("new.json");
    let mut b = Blocking::empty(
        &path,
        Look::default(),
        None,
        murmel_mesh::units::Units::Metres,
    )
    .expect("empty");
    assert!(!b.check.passed, "an empty blocking has no blocks: listed");
    b.save(&path).expect("saved");
    assert!(!b.unsaved);
    for (k, p) in [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0]]
        .into_iter()
        .enumerate()
    {
        assert_eq!(b.add_corner(p, None).expect("placed"), k);
    }
    assert_eq!(b.history.undo_steps().len(), 3);
    assert!(b.unsaved);
    b.history.group(true);
    for x in [1.1, 1.2, 1.3] {
        b.move_corner(2, Some([x, 1.0, 0.0]), None, false)
            .expect("moved");
    }
    b.history.group(false);
    assert_eq!(b.history.undo_steps().len(), 4, "one drag, one step");
    assert_eq!(b.file.vertices[2], [1.3, 1.0, 0.0]);
    b.selection = vec![Pick::Corner(2)];
    assert_eq!(b.undo().expect("undo"), "block.move_vertex");
    assert_eq!(b.file.vertices[2], [1.0, 1.0, 0.0], "back before the drag");
    assert_eq!(b.redo().expect("redo"), "block.move_vertex");
    assert_eq!(b.file.vertices[2], [1.3, 1.0, 0.0]);
    for _ in 0..4 {
        b.undo().expect("undo");
    }
    assert!(b.file.vertices.is_empty());
    assert!(!b.unsaved, "back at the saved state");
    let e = b.undo().expect_err("nothing left");
    assert_eq!(e.code, "BLOCKING008");
    b.redo().expect("redo");
    assert!(b.unsaved);
    let text = std::fs::read_to_string(&path).expect("written");
    assert!(text.contains("\"format_version\": \"1.0\""), "{text}");
}

/// Invariant (BE-40, KoflCraft's Gate::Sound): an edit the whole check
/// refuses (a block turned left-handed) stands and the live check lists
/// it; an edit that would break the file (a corner a block uses removed)
/// is refused with BLOCKING007 and changes nothing. Breaks when the
/// editor runs the crate's strict gate again, or a refused edit leaves a
/// half-done file or a history step. KoflCraft's own tests check the
/// gate; this one checks the editor's use of it.
#[test]
fn an_edit_the_check_refuses_stands_and_a_broken_file_is_refused() {
    let mut b = Blocking::from_file(Path::new("/x/t.json"), two_boxes(), Look::default());
    assert!(b.check.passed);
    // corner 6 of block 0 (0, 0, 1) pulled through to z = -1 turns it
    b.move_corner(6, Some([0.0, 0.0, -1.0]), None, false)
        .expect("stands");
    assert!(!b.check.passed, "the check lists it");
    assert_eq!(b.history.undo_steps().len(), 1);
    let before = b.file.clone();
    let e = b.remove_corners(&[0]).expect_err("used by block 0");
    assert_eq!(e.code, "BLOCKING007");
    assert_eq!(b.file, before, "nothing changed");
    assert_eq!(b.history.undo_steps().len(), 1, "no step");
    b.undo().expect("undo");
    assert!(b.check.passed);
}

/// Invariant (BE-26 in part): two loose corners welded become one, the
/// kept one selected and renumbered; a weld of two corners of one block
/// is refused. Breaks when the kept corner's number is not moved down
/// past the removed one, or the crate's refusal is lost.
#[test]
fn a_weld_keeps_the_second_corner() {
    let mut b = Blocking::from_file(Path::new("/x/t.json"), two_boxes(), Look::default());
    let a = b.add_corner([5.0, 5.0, 5.0], None).expect("placed");
    let c = b.add_corner([6.0, 5.0, 5.0], None).expect("placed");
    assert_eq!((a, c), (12, 13));
    let kept = b.weld_corners(&[[a, c]]).expect("welded");
    assert_eq!(kept, vec![12], "13 moves down to 12");
    assert_eq!(b.file.vertices.len(), 13);
    assert_eq!(
        b.file.vertices[12],
        [6.0, 5.0, 5.0],
        "the second stays where it is"
    );
    assert_eq!(b.selection, vec![Pick::Corner(12)]);
    let e = b.weld_corners(&[[0, 1]]).expect_err("one block's corners");
    assert_eq!(e.code, "BLOCKING007");
}

/// Invariant (BE-31, BE-52): every corner is drawn, a corner in no block
/// hollow, each in the shape of its tie, and a tied corner makes the
/// file 1.3 while a file without ties stays 1.0; both read back. Breaks
/// when loose corners are not drawn (a placed corner would not show),
/// the shape ignores the tie, or the editor writes 1.3 without a recipe
/// (older KoflCraft builds would refuse it).
#[test]
fn marks_show_ties_and_loose_corners_and_ties_make_1_1() {
    let mut b = Blocking::open(&tee_path(), Look::default()).expect("opens");
    let n = b.file.vertices.len();
    let loose = b.add_corner([0.0, 0.0, 0.0], None).expect("placed");
    b.set_tie(
        0,
        Some(Tie::Wall {
            surface: "wall".into(),
        }),
    )
    .expect("tied");
    b.set_tie(
        1,
        Some(Tie::Line {
            surface: "wall".into(),
            line: 0,
        }),
    )
    .expect("tied");
    let tokens = crate::theme::Tokens::builtin().expect("tokens");
    let d = b.draw(&tokens);
    assert_eq!(d.marks.len(), n + 1, "every corner, the loose one too");
    assert_eq!(d.marks[0].shape, MarkShape::Wall);
    assert_eq!(d.marks[1].shape, MarkShape::Line);
    assert_eq!(d.marks[2].shape, MarkShape::Free);
    assert!(d.marks[loose].loose && !d.marks[0].loose);
    let dir = std::env::temp_dir().join(format!("murmel-blocking-ties-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    std::fs::copy(tee_path().with_file_name("tee.stl"), dir.join("tee.stl")).expect("wall");
    let p = dir.join("tied.json");
    b.save(&p).expect("saved");
    let text = std::fs::read_to_string(&p).expect("written");
    assert!(text.contains("\"format_version\": \"1.3\""), "tied: 1.3");
    let again = Blocking::open(&p, Look::default()).expect("1.3 opens");
    assert_eq!(again.file.ties.len(), 2);
    b.set_tie(0, None).expect("freed");
    b.set_tie(1, None).expect("freed");
    b.save(&p).expect("saved");
    let text = std::fs::read_to_string(&p).expect("written");
    assert!(text.contains("\"format_version\": \"1.0\""), "no ties: 1.0");
}

/// Invariant (BE-30, BE-38, BE-62): a click lands on the front corner
/// within PICK_PX, else on the work plane (the clip plane that cuts),
/// else on KoflCraft's curved wall where the pointer's ray meets it,
/// else nowhere; with Ctrl (wall only) and Alt (nothing) the corner is
/// not taken; a dragged free corner stays in its plane across the view,
/// or in the work plane when it lies on it. Breaks when the work plane
/// is ignored (corners could not be placed inside the volume), the wall
/// hit is not the crate's, or a drag changes the corner's depth. The
/// tool tests click through the same.
#[test]
fn a_click_lands_on_a_corner_the_work_plane_or_the_wall() {
    let mut s = tee_session();
    let (o, r) = scene(&s);
    let aspect = s.aspect();
    let b = s.blocking.as_ref().expect("blocking");
    // the front corner at a corner's place; Ctrl and Alt pass it by and
    // take the wall behind it
    let at = s
        .camera
        .project(o, r, aspect, b.file.vertices[0])
        .expect("in view");
    let t = s.block_target(at, None, SnapMode::All).expect("lands");
    assert_eq!(t.key(), "corner", "{t:?}");
    for mode in [SnapMode::Wall, SnapMode::None] {
        let t = s.block_target(at, None, mode);
        assert!(
            t.as_ref().is_none_or(|t| t.corner().is_none()),
            "{mode:?}: {t:?}"
        );
    }
    // over the wall: with Alt the point the crate's ray finds, free, on
    // the triangle MurmelCraft draws there (the curve lifts it a little)
    let mut walls = 0;
    for i in -8..=8 {
        for j in -8..=8 {
            let n = [i as f64 / 10.0, j as f64 / 10.0];
            let Some(Target::Wall { at, tie }) = s.block_target(n, None, SnapMode::None) else {
                continue;
            };
            assert_eq!(tie, None);
            let (start, dir) = s.camera.ray(n, aspect);
            let b = s.blocking.as_ref().expect("b");
            let (_, hit) = b.walls.ray(v3(start.into()), v3(dir.into())).expect("hit");
            assert_eq!(a3(hit.point), at);
            let m = s.mesh.as_ref().expect("wall");
            let flat = crate::pick::pick(&m.surface, &s.camera, n, aspect).expect("drawn");
            assert!(dist3(flat.point, at) < 0.02 * r, "{:?} {at:?}", flat.point);
            walls += 1;
        }
    }
    assert!(walls > 10, "{walls} clicks on the wall");
    assert_eq!(
        s.block_target([0.99, 0.99], None, SnapMode::All),
        None,
        "empty space"
    );
    // a clip plane across the view through the middle: the work plane
    let mid = s
        .mesh
        .as_ref()
        .and_then(|m| m.surface.bounds)
        .expect("bounds")
        .center();
    s.display.clips.push(crate::clip::Clip {
        origin: mid,
        normal: [0.0, 1.0, 0.0],
        mode: crate::clip::ClipMode::default(),
        enabled: true,
        targets: Default::default(),
    });
    match s.block_target([0.99, 0.99], None, SnapMode::All) {
        Some(Target::WorkPlane { at }) => assert!((at[1] - mid[1]).abs() < 1e-9, "{at:?}"),
        t => panic!("the work plane: {t:?}"),
    }
    // a corner on the work plane slides in it; off it, across the view
    let s2 = &mut s;
    let k = s2
        .blocking
        .as_mut()
        .expect("b")
        .add_corner(mid, None)
        .expect("placed");
    let q = s2.block_drag_point(k, [0.3, -0.2], false).expect("moves");
    assert!(
        (q[1] - mid[1]).abs() < 1e-9,
        "stays in the work plane: {q:?}"
    );
    s2.display.clips.clear();
    let before = s2.blocking.as_ref().expect("b").file.vertices[k];
    let q = s2.block_drag_point(k, [0.3, -0.2], false).expect("moves");
    let view = s2.camera.to_eye();
    let depth = |p: [f64; 3]| glam::DVec3::from(p).dot(view);
    assert!((depth(q) - depth(before)).abs() < 1e-9, "same depth");
}

/// The tee (a square duct) open in a session of 800 x 600 pixels, seen
/// from the iso corner, so its sharp lines show.
fn tee_session() -> crate::Session {
    let mut s = crate::Session::new(crate::theme::Tokens::builtin().expect("tokens"));
    s.config_dir = None;
    s.viewport = [800.0, 600.0];
    s.open_blocking(&tee_path()).expect("opens");
    s.camera.set_standard(crate::camera::StandardView::ISO);
    s.fit();
    s
}

fn scene(s: &crate::Session) -> ([f64; 3], f64) {
    let m = s.mesh.as_ref().expect("wall");
    (m.surface.origin, m.surface.radius)
}

/// Invariant (BE-30, BE-31, card 7): a click on the wall snaps, in this
/// order, to a corner of sharp lines, a triangle corner, a sharp line
/// within PICK_PX, else lies on the wall, and the corner placed there is
/// tied to what it snapped to and lies on it (the tie check finds
/// nothing); Ctrl ties to the wall only. Breaks when a snapped corner is
/// left free, gets the wrong kind of tie, or lies off its target (the
/// grid would pull it away). KoflCraft's own tests check the snap
/// itself; this one checks the editor's order and ties.
#[test]
fn a_click_on_the_wall_snaps_and_ties() {
    let mut s = tee_session();
    let (o, r) = scene(&s);
    let aspect = s.aspect();
    let walls = s.blocking.as_ref().expect("b").walls.clone();
    let wall = walls.get("wall").expect("the tee's wall is read");
    assert!(!wall.lines().is_empty(), "the tee has sharp lines");
    let mut kinds = std::collections::BTreeMap::new();
    let mut placed = Vec::new();
    for i in -12..=12 {
        for j in -12..=12 {
            let n = [i as f64 / 15.0, j as f64 / 15.0];
            let Some(t) = s.block_target(n, None, SnapMode::All) else {
                continue;
            };
            let Target::Wall { at, tie } = &t else {
                continue;
            };
            let tie = tie.clone().expect("a snapped corner is tied");
            let gap = wall.gap(&tie, v3(*at)).expect("its target");
            assert!(gap <= wall.tolerance(), "{t:?} lies {gap} off");
            *kinds.entry(t.key()).or_insert(0) += 1;
            if placed.len() < 6 {
                placed.push((*at, tie));
            }
            let w = s.block_target(n, None, SnapMode::Wall).expect("Ctrl");
            assert_eq!(w.key(), "wall", "Ctrl: the wall only");
        }
    }
    assert!(kinds.contains_key("triangle_corner"), "{kinds:?}");
    // on a sharp line, half way between its triangle corners: the line
    let mut on_line = 0;
    let samples = wall.lines().iter().flat_map(|line| {
        (0..line.curve.segment_count()).map(move |k| line.curve.at(k as f64 + 0.5))
    });
    for q in samples {
        let Some(at) = s.camera.project(o, r, aspect, a3(q)) else {
            continue;
        };
        let (start, dir) = s.camera.ray(at, aspect);
        let front = walls.ray(v3(start.into()), v3(dir.into()));
        if front.is_none_or(|(_, h)| (h.point - q).length() > 1e-3 * r) {
            continue; // hidden behind the front of the wall
        }
        let t = s.block_target(at, None, SnapMode::All).expect("lands");
        if t.key() == "corner" {
            continue; // a block corner within reach comes first
        }
        assert_eq!(t.key(), "line", "on a sharp line: {t:?}");
        on_line += 1;
    }
    assert!(on_line > 0, "a line in front");
    // the corners placed there keep their ties: no tie warning
    let b = s.blocking.as_mut().expect("b");
    for (at, tie) in placed {
        b.add_corner(at, Some(tie)).expect("placed");
    }
    assert!(
        b.check.ties.iter().all(|i| i.kind != "tie"),
        "{:?}",
        b.check.ties
    );
}

/// Invariant (BE-38, BE-31 "Alt lifts it off"): with an inset set, a
/// click on the wall lands that far inside the duct, free; a corner tied
/// to the wall slides on it when dragged, and Alt frees it. Breaks if
/// the inset goes outwards, a tied corner leaves its wall in a drag, or
/// Alt keeps the tie. The only engine test of the inset; the prototype's
/// round 3 test was the model.
#[test]
fn an_inset_puts_corners_inside_and_tied_corners_slide() {
    let mut s = tee_session();
    let (o, r) = scene(&s);
    let aspect = s.aspect();
    let walls = s.blocking.as_ref().expect("b").walls.clone();
    let wall = walls.get("wall").expect("wall");
    // a click on the middle of the wall, tied to it
    let n = (-8..=8)
        .flat_map(|i| (-8..=8).map(move |j| [i as f64 / 10.0, j as f64 / 10.0]))
        .find(|n| {
            s.block_target(*n, None, SnapMode::Wall)
                .is_some_and(|t| t.key() == "wall")
        })
        .expect("the wall under the pointer");
    let Some(Target::Wall { at, tie }) = s.block_target(n, None, SnapMode::Wall) else {
        panic!("the wall");
    };
    let by = 0.05 * r;
    s.blocking.as_mut().expect("b").look.inset = by;
    match s.block_target(n, None, SnapMode::Wall) {
        Some(Target::Inside {
            at: inside,
            wall: on,
            by: d,
        }) => {
            assert_eq!((on, d), (at, by));
            assert!((dist3(inside, at) - by).abs() < 1e-9 * r, "by the inset");
            // inside the duct: the wall's closest point is the clicked one
            let c = wall.closest(v3(inside)).expect("closest");
            assert!(c.distance > 0.5 * by, "{}", c.distance);
            // the ray from the inside point away from the clicked wall
            // meets the wall again: it is inside the duct
            let out = v3(inside) - v3(at);
            assert!(wall.ray(v3(inside), out * -1.0).is_some());
            assert!(wall.ray(v3(inside), out).is_some(), "between two walls");
        }
        t => panic!("inside: {t:?}"),
    }
    s.blocking.as_mut().expect("b").look.inset = 0.0;
    let k = s
        .blocking
        .as_mut()
        .expect("b")
        .add_corner(at, tie.clone())
        .expect("placed");
    // dragged across the wall it stays on it
    let to = [n[0] + 0.1, n[1] + 0.05];
    let q = s.block_drag_point(k, to, false).expect("slides");
    let gap = wall.gap(tie.as_ref().expect("tied"), v3(q)).expect("gap");
    assert!(gap <= wall.tolerance(), "on the wall: {gap}");
    assert!(dist3(q, at) > 1e-3 * r, "it moved");
    // Alt: free, across the view, and the move frees it
    let lifted = s.block_drag_point(k, to, true).expect("lifted");
    let view = s.camera.to_eye();
    let depth = |p: [f64; 3]| glam::DVec3::from(p).dot(view);
    assert!((depth(lifted) - depth(at)).abs() < 1e-9 * r.max(1.0));
    let b = s.blocking.as_mut().expect("b");
    b.move_corner(k, Some(lifted), None, true).expect("moved");
    assert!(!b.file.ties.contains_key(&k), "Alt lifts it off");
    let _ = (o, aspect);
}

// ---- stage M3 "Build" -------------------------------------------------------

/// A new, empty blocking on a copy of the tee's wall (surface `wall`),
/// open in a session of 800 x 600 pixels seen from the iso corner.
fn new_on_tee(name: &str) -> crate::Session {
    let from = tee_path().parent().expect("dir").join("tee.stl");
    let dir = std::env::temp_dir().join(format!("murmel-build-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    std::fs::copy(&from, dir.join("tee.stl")).expect("copy");
    let mut s = crate::Session::new(crate::theme::Tokens::builtin().expect("tokens"));
    s.config_dir = None;
    s.viewport = [800.0, 600.0];
    s.open_as(&dir.join("tee.stl"), s.budget_fit())
        .expect("wall");
    s.new_blocking(&dir.join("topo.json")).expect("new");
    s.camera.set_standard(crate::camera::StandardView::ISO);
    s.fit();
    s
}

/// The patches of a blocking with their face counts.
fn patch_faces(b: &Blocking) -> Vec<(String, usize)> {
    b.file
        .patches
        .iter()
        .map(|p| (p.name.clone(), p.faces.len()))
        .collect()
}

/// Invariant (BE-21, KoflCraft BS-40): eight corners, the four of one
/// face clicked in any order and then the four across, make one
/// right-handed block that passes the check, in one step after the
/// corners; its six faces go to `open`, the ring clears, and an undo
/// takes the block back alone. Breaks when the editor hands the crate
/// the corners in the wrong order (a left-handed or twisted block fails
/// the check), the block is no step of its own, or the ring outlives
/// it. KoflCraft's tests check the ordering; this one the editor's ring.
#[test]
fn eight_clicked_corners_make_a_block() {
    let dir = std::env::temp_dir().join(format!("murmel-build-ring-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let mut b = Blocking::empty(
        &dir.join("cube.json"),
        Look::default(),
        None,
        murmel_mesh::units::Units::Metres,
    )
    .expect("empty");
    let clicks = [
        [1.0, 1.0, 0.0],
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, 1.0, 1.0],
        [1.0, 0.0, 1.0],
        [0.0, 0.0, 1.0],
        [1.0, 1.0, 1.0],
    ];
    for p in clicks {
        let v = b.add_corner(p, None).expect("placed");
        b.ring_add(v);
    }
    assert_eq!(b.ring.len(), 8);
    let corners: [Corner; 8] = std::array::from_fn(|k| Corner::Old { corner: b.ring[k] });
    let g = b.add_block(&corners).expect("built");
    assert_eq!(g.blocks, vec![0]);
    assert!(b.ring.is_empty());
    assert!(b.check.passed, "{:?}", b.check.issues);
    assert_eq!(b.file.blocks[0].cells, [8, 8, 8], "the look's cells");
    assert_eq!(patch_faces(&b), vec![("open".to_string(), 6)]);
    assert_eq!(b.selection, vec![Pick::Block(0)]);
    assert_eq!(b.history.undo_steps().len(), 9);
    assert_eq!(b.undo().expect("undo"), "block.add_block");
    assert!(b.file.blocks.is_empty());
    assert_eq!(b.file.vertices.len(), 8, "the corners stay");
    // a ring of a corner twice or past the corners is refused
    assert_eq!(b.ring_set(&[0, 0]).expect_err("twice").code, "BLOCKING007");
    assert_eq!(b.ring_set(&[9]).expect_err("none").code, "BLOCKING004");
}

/// Invariant (BE-24, BE-23, BE-25, BE-27, BE-35; Final design M3): on
/// the tee, the section under a wall point gives four corners tied to
/// the wall's lines; swept towards the open end it makes a block whose
/// four wall faces go to the patch `wall` on the surface and whose two
/// ends go to `open`; a drag is one step however often it builds again;
/// its end face extruded makes a second block that takes the counts of
/// the first along their shared edges; a split adds a block with its
/// corners on the wall; the cells of a chain change for all of it; and
/// the last block can be removed. Every result passes the check. Breaks
/// when a gesture builds from its own last result instead of where it
/// began (the block runs away), wall faces stay on `open`, counts clash
/// across blocks, or the editor refuses to remove its last block.
#[test]
fn the_tee_is_built_the_editors_ways() {
    let mut s = new_on_tee("ways");
    let section = s
        .block_section_at([-0.6, -0.25, 0.0])
        .expect("a section of the duct at x = -0.6");
    let corners: Vec<[f64; 3]> = section
        .iter()
        .map(|c| match c {
            Corner::New { at, tie } => {
                assert!(matches!(tie, Some(Tie::Line { .. })), "{tie:?}");
                *at
            }
            Corner::Old { .. } => panic!("new corners"),
        })
        .collect();
    assert!(
        corners.iter().all(|p| (p[0] + 0.6).abs() < 1e-4),
        "{corners:?}"
    );
    // the face's normal by its corners' order: towards the open end at
    // x = -1 the distance is 0.4 in -x
    let n: f64 = (0..4)
        .map(|k| {
            let (p, q) = (corners[k], corners[(k + 1) % 4]);
            p[1] * q[2] - p[2] * q[1]
        })
        .sum();
    let towards_end = if n < 0.0 { 0.4 } else { -0.4 };
    let b = s.blocking.as_mut().expect("b");
    b.history.group(true);
    for d in [0.1_f64, 0.25, towards_end] {
        let d = if towards_end < 0.0 { -d.abs() } else { d.abs() };
        let g = b.grow_face(&section, d, false).expect("swept");
        assert_eq!(g.blocks, vec![0], "built again from the gesture's start");
        assert_eq!(g.way, Some(GrowWayKey::Sweep));
    }
    b.history.group(false);
    assert_eq!(b.history.undo_steps(), vec!["block.grow"], "one step");
    assert_eq!(b.file.blocks.len(), 1);
    assert_eq!(b.file.vertices.len(), 8);
    assert!(b.check.passed, "{:?}", b.check.issues);
    let lo = b
        .file
        .vertices
        .iter()
        .map(|p| p[0])
        .fold(f64::INFINITY, f64::min);
    assert!(
        (lo + 1.0).abs() < 1e-3,
        "the far face at the open end: {lo}"
    );
    let mut patches = patch_faces(b);
    patches.sort();
    assert_eq!(
        patches,
        vec![("open".to_string(), 2), ("wall".to_string(), 4)]
    );
    let surface = b
        .file
        .surfaces
        .iter()
        .find(|x| x.name == "wall")
        .expect("wall");
    assert_eq!(surface.faces.len(), 4, "the wall faces lie on the wall");
    // the end face at x = -0.6 extruded by 0.2 towards the junction
    let face = mesh_blocking::build::boundary_faces(&b.file)
        .into_iter()
        .map(|(_, f)| f)
        .find(|f| {
            f.iter()
                .all(|v| (b.file.vertices[*v][0] + 0.6).abs() < 1e-4)
        })
        .expect("the end face");
    let g = b.extrude_faces(&[face], 0.2, false).expect("extruded");
    assert_eq!(g.blocks, vec![1]);
    assert_eq!(b.file.blocks[1].cells, [8, 8, 8]);
    assert!(b.check.passed, "{:?}", b.check.issues);
    let hi = b
        .file
        .vertices
        .iter()
        .map(|p| p[0])
        .fold(f64::NEG_INFINITY, f64::max);
    assert!((hi + 0.4).abs() < 1e-3, "{hi}");
    // split the first block across the duct at the middle of an edge along x
    let along = (0..b.file.vertices.len())
        .flat_map(|a| (0..b.file.vertices.len()).map(move |c| [a, c]))
        .find(|[a, c]| {
            let (p, q) = (b.file.vertices[*a], b.file.vertices[*c]);
            p[0] < -0.99
                && (q[0] + 0.6).abs() < 1e-4
                && (p[1] - q[1]).abs() < 1e-4
                && (p[2] - q[2]).abs() < 1e-4
        })
        .expect("an edge along the duct");
    let cut = b.split_edge(along, 0.5).expect("split");
    assert_eq!(b.file.blocks.len(), 3);
    assert!(b.check.passed, "{:?}", b.check.issues);
    assert!(
        cut.corners
            .iter()
            .all(|v| matches!(b.file.ties.get(v), Some(Tie::Line { .. }))),
        "the new corners on the duct's corner lines"
    );
    // the cells of the chain across the duct, for every block on it
    let across = [b.file.blocks[0].vertices[0], b.file.blocks[0].vertices[1]];
    b.set_count(across, 5).expect("counted");
    assert_eq!(b.chain_cells(across), Some(5));
    assert!(b.check.passed, "{:?}", b.check.issues);
    // remove two blocks, then the last
    b.remove_blocks(&[0, 1]).expect("removed");
    assert_eq!(b.file.blocks.len(), 1);
    assert!(b.check.passed, "{:?}", b.check.issues);
    b.remove_blocks(&[0]).expect("the last block goes too");
    assert!(b.file.blocks.is_empty());
    assert!(
        b.file.surfaces.iter().any(|x| x.name == "wall"),
        "the wall stays"
    );
    b.undo().expect("undo");
    assert_eq!(b.file.blocks.len(), 1);
}

/// Invariant (Final design: "the pointer is read against the normal in
/// space", "the cut ... shows at the nearest cell border"): over the
/// tee the Section tool's preview is the squared section with four
/// corners, a drag read along a face's normal gives the distance the
/// pointer moved along it whichever way the view looks, the Extrude
/// tool's preview names the outside face under the pointer and the
/// Split tool's the cut through the edge under it. Breaks when the
/// pointer is read in the screen plane (a pull along the view gives
/// nothing), or a preview names a face or an edge that is not under the
/// pointer.
#[test]
fn the_pointer_previews_and_pulls() {
    let mut s = new_on_tee("pointer");
    let (o, r) = scene(&s);
    let aspect = s.aspect();
    s.blocking.as_mut().expect("b").tool = Tool::Section;
    let at = s
        .camera
        .project(o, r, aspect, [-0.6, -0.25, 0.0])
        .expect("in view");
    let Some(Preview::Section {
        corners, outline, ..
    }) = s.block_preview(at, false)
    else {
        panic!("a section under the pointer");
    };
    assert!(corners.iter().all(|p| (p[0] + 0.6).abs() < 1e-4));
    assert!(outline.len() >= 4);
    // a face pulled from the wall point to the duct's far side
    let face = s.block_section_at([-0.6, -0.25, 0.0]).expect("section");
    let along = |s: &mut crate::Session, p: [f64; 3], q: [f64; 3]| {
        let a = s.camera.project(o, r, aspect, p).expect("p");
        let b = s.camera.project(o, r, aspect, q).expect("q");
        s.block_grow_distance(&face, true, a, b).expect("read")
    };
    let d = along(&mut s, [-0.6, 0.0, 0.0], [-0.9, 0.0, 0.0]);
    assert!(
        (d.abs() - 0.3).abs() < 1e-4,
        "straight: along x by 0.3: {d}"
    );
    // build a block, then its outside face and a cut under the pointer
    let b = s.blocking.as_mut().expect("b");
    let g = b
        .grow_face(&face, if d > 0.0 { 0.3 } else { -0.3 }, true)
        .expect("grown");
    assert_eq!(g.blocks, vec![0]);
    b.tool = Tool::Extrude;
    let end = s
        .camera
        .project(o, r, aspect, [-0.6, 0.0, 0.0])
        .expect("end face");
    let Some(Preview::Faces { faces, .. }) = s.block_preview(end, false) else {
        panic!("a face under the pointer");
    };
    assert_eq!(faces.len(), 1);
    s.blocking.as_mut().expect("b").tool = Tool::Split;
    let b = s.blocking.as_ref().expect("b");
    let (e, mid) = b
        .edges()
        .into_iter()
        .map(|e| {
            let (p, q) = (b.file.vertices[e[0]], b.file.vertices[e[1]]);
            (e, std::array::from_fn::<f64, 3, _>(|k| 0.5 * (p[k] + q[k])))
        })
        .find(|(_, m)| s.camera.project(o, r, aspect, *m).is_some())
        .expect("an edge");
    let at = s.camera.project(o, r, aspect, mid).expect("mid");
    let Some(Preview::Cut { edge, at: t, quads }) = s.block_preview(at, false) else {
        panic!("a cut under the pointer");
    };
    assert!(edge == e || !quads.is_empty(), "{edge:?} {e:?}");
    assert!((0.0..=1.0).contains(&t));
    assert_eq!(quads.len(), 1, "one block cut");
}

// ---- stage M4 "Connect" -----------------------------------------------------

/// The outside face with these corners, wound as its block has it.
fn outside(b: &Blocking, corners: [usize; 4]) -> [usize; 4] {
    b.outside_face(model::face_key(corners))
        .unwrap_or_else(|| panic!("{corners:?} is an outside face"))
}

/// The corners of block `k`, sorted.
fn sorted_corners(b: &Blocking, k: usize) -> Vec<usize> {
    let mut c = b.file.blocks[k].vertices.to_vec();
    c.sort_unstable();
    c
}

/// Invariant (BE-26, Final design M4, KoflCraft BS-41): with the tee's
/// junction removed, the Connect tool's first click picks the left arm's
/// end face (the selection carries it), a click on the branch's bottom
/// face fills the corner between them with a block whose far corners
/// settle on the right arm's corners (no new corner, and it shares its
/// faces with all three arms), a click on the right arm's end face
/// instead bridges the gap, and a weld that would flatten the branch is
/// refused with nothing changed; each build is one step named after its
/// tool and passes the check. Breaks when the editor hands the crate the
/// faces wound wrongly (a twisted or left-handed block fails the check),
/// the far corners are not settled on corners that are there (the block
/// stands beside the arm), or a refusal leaves a half edit.
#[test]
fn the_tee_junction_is_connected_back() {
    let mut b = Blocking::open(&tee_path(), Look::default()).expect("opens");
    b.remove_blocks(&[2]).expect("junction removed");
    assert!(b.check.passed, "{:?}", b.check.issues);
    let left = outside(&b, [1, 3, 5, 7]);
    let right = outside(&b, [9, 11, 13, 15]);
    let branch = outside(&b, [7, 5, 13, 15]);
    // corner fill: the left arm's end, then the branch's bottom
    let c = b.connect_click(left, false).expect("picked");
    assert_eq!(c.action, Action::Pick);
    assert_eq!(c.gap, None, "the gap is open below");
    assert_eq!(b.first_face(), Some(left), "the selection carries it");
    let Preview::Connect { action, quads, .. } = b.connect_preview(branch, false) else {
        panic!("a connect preview");
    };
    assert_eq!(action, Action::Corner);
    assert_eq!(quads.len(), 6, "the block's six faces show");
    let c = b.connect_click(branch, false).expect("corner filled");
    assert_eq!(c.action, Action::Corner);
    let g = c.built.expect("built");
    assert!(g.corners.is_empty(), "the far corners settle on 9 and 11");
    assert_eq!(b.file.blocks.len(), 5);
    assert_eq!(
        sorted_corners(&b, g.blocks[0]),
        vec![1, 3, 5, 7, 9, 11, 13, 15]
    );
    assert!(b.check.passed, "{:?}", b.check.issues);
    for f in [left, right, branch] {
        assert!(
            b.outside_face(model::face_key(f)).is_none(),
            "{f:?} is shared now"
        );
    }
    assert_eq!(
        b.history.undo_steps().last().copied(),
        Some("block.connect")
    );
    assert_eq!(b.undo().expect("undo"), "block.connect");
    // bridge: the left arm's end, then the right arm's
    b.selection.clear();
    b.connect_click(left, false).expect("picked");
    let c = b.connect_click(right, false).expect("bridged");
    assert_eq!(c.action, Action::Bridge);
    let g = c.built.expect("built");
    assert!(g.corners.is_empty());
    assert_eq!(
        sorted_corners(&b, g.blocks[0]),
        vec![1, 3, 5, 7, 9, 11, 13, 15]
    );
    assert!(b.check.passed, "{:?}", b.check.issues);
    b.undo().expect("undo");
    // the right arm's end welded onto the left's would flatten the branch
    b.selection.clear();
    b.connect_click(right, false).expect("picked");
    let Preview::Connect {
        action, refused, ..
    } = b.connect_preview(left, true)
    else {
        panic!("a connect preview");
    };
    assert_eq!(action, Action::Refused);
    assert!(refused.is_some());
    let before = b.file.clone();
    let e = b.connect_click(left, true).expect_err("refused");
    assert_eq!(e.code, "BLOCKING007");
    assert_eq!(b.file.vertices, before.vertices, "nothing changed");
    assert_eq!(b.file.blocks.len(), before.blocks.len());
}

/// Invariant (BE-26, Final design M4: "Shift + click welds the first
/// face onto the second, one WeldVertices edit"): with only the tee's
/// two arms left, Shift + click welds the right arm's end face onto the
/// left arm's: four corners go in one step, the arms share a face and
/// keep the left arm's counts across it, and the check passes; an undo
/// brings the corners back. Breaks when the weld is several steps (an
/// undo leaves half a weld), pairs the corners so a block turns
/// left-handed, or leaves a count clash across the welded face.
#[test]
fn a_face_is_welded_onto_another_in_one_step() {
    let mut b = Blocking::open(&tee_path(), Look::default()).expect("opens");
    b.remove_blocks(&[2, 3, 4]).expect("only the arms left");
    let left = outside(&b, [1, 3, 5, 7]);
    let right = outside(&b, [9, 11, 13, 15]);
    let steps = b.history.undo_steps().len();
    b.connect_click(right, false).expect("picked");
    let Preview::Connect { action, quads, .. } = b.connect_preview(left, true) else {
        panic!("a connect preview");
    };
    assert_eq!(action, Action::Weld);
    assert_eq!(quads.len(), 2, "both faces show");
    let c = b.connect_click(left, true).expect("welded");
    assert_eq!(c.action, Action::Weld);
    assert_eq!(c.welded, Some(4));
    assert_eq!(b.file.vertices.len(), 20);
    assert_eq!(b.history.undo_steps().len(), steps + 1, "one step");
    assert!(b.check.passed, "{:?}", b.check.issues);
    assert!(b.selection.is_empty(), "the corners are numbered anew");
    let shared = block_faces(&b.file.blocks[0])
        .into_iter()
        .filter(|f| {
            block_faces(&b.file.blocks[1])
                .iter()
                .any(|g| model::face_key(*g) == model::face_key(*f))
        })
        .count();
    assert_eq!(shared, 1, "the arms share the welded face");
    assert_eq!(b.undo().expect("undo"), "block.weld_faces");
    assert_eq!(b.file.vertices.len(), 24);
}

/// A plate of 3 x 3 unit cubes without the middle one: the gap in the
/// middle is closed (its twelve edges are edges of the cubes around it).
fn plate_with_a_hole() -> TopologyFile {
    let v = |i: usize, j: usize, k: usize| k * 16 + j * 4 + i;
    let mut vertices = Vec::new();
    for k in 0..2 {
        for j in 0..4 {
            for i in 0..4 {
                vertices.push([i as f64, j as f64, k as f64]);
            }
        }
    }
    let mut blocks = Vec::new();
    for j in 0..3 {
        for i in 0..3 {
            if (i, j) == (1, 1) {
                continue;
            }
            blocks.push(BlockFile {
                vertices: [
                    v(i, j, 0),
                    v(i + 1, j, 0),
                    v(i + 1, j + 1, 0),
                    v(i, j + 1, 0),
                    v(i, j, 1),
                    v(i + 1, j, 1),
                    v(i + 1, j + 1, 1),
                    v(i, j + 1, 1),
                ],
                cells: [2, 2, 2],
                domain: "fluid".into(),
                name: None,
            });
        }
    }
    let all: Vec<[usize; 4]> = blocks.iter().flat_map(block_faces).collect();
    let faces = all
        .iter()
        .copied()
        .filter(|f| {
            all.iter()
                .filter(|g| model::face_key(**g) == model::face_key(*f))
                .count()
                == 1
        })
        .collect();
    let mut f = two_boxes();
    f.vertices = vertices;
    f.blocks = blocks;
    f.patches = vec![PatchFile {
        name: "open".into(),
        role: None,
        periodic: None,
        faces,
    }];
    f
}

/// Invariant (BE-26, the card of 14 December 2026: "click the face a
/// second time"): a first click on a face of a closed gap picks it and
/// says that a gap lies behind it, the preview of a second click on the
/// same face is the gap's block, and the second click fills the gap with
/// one block of the corners around it (no new corner, the counts of its
/// neighbours) in one step; on a face with nothing closed behind it the
/// second click is refused and nothing changes. Breaks when the gap is
/// filled on the first click, a second click on an open face builds
/// something, or the gap's block takes new corners.
#[test]
fn a_closed_gap_is_filled_by_a_second_click() {
    let dir = std::env::temp_dir().join(format!("murmel-connect-gap-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let mut b = Blocking::from_file(
        &dir.join("plate.json"),
        plate_with_a_hole(),
        Look::default(),
    );
    assert!(b.check.passed, "{:?}", b.check.issues);
    // block 3 is the cube at (0, 1); its face at x = 1 looks into the gap
    let face = outside(&b, [5, 9, 25, 21]);
    let c = b.connect_click(face, false).expect("picked");
    assert_eq!(c.action, Action::Pick);
    let gap = c.gap.expect("a closed gap behind it");
    let mut far = gap.to_vec();
    far.sort_unstable();
    assert_eq!(far, vec![6, 10, 22, 26], "the corners at x = 2");
    let Preview::Connect { action, quads, .. } = b.connect_preview(face, false) else {
        panic!("a connect preview");
    };
    assert_eq!(action, Action::Fill);
    assert_eq!(quads.len(), 6);
    assert_eq!(b.file.blocks.len(), 8, "nothing built on the first click");
    let c = b.connect_click(face, false).expect("filled");
    assert_eq!(c.action, Action::Fill);
    let g = c.built.expect("built");
    assert_eq!(g.blocks, vec![8]);
    assert!(g.corners.is_empty());
    assert_eq!(b.file.blocks[8].cells, [2, 2, 2], "its neighbours' counts");
    assert_eq!(b.file.vertices.len(), 32);
    assert!(b.check.passed, "{:?}", b.check.issues);
    assert_eq!(b.history.undo_steps(), vec!["block.fill_gap"]);
    // an outer face has nothing closed behind it
    let outer = outside(&b, [0, 16, 20, 4]);
    b.selection.clear();
    b.connect_click(outer, false).expect("picked");
    let Preview::Connect { action, .. } = b.connect_preview(outer, false) else {
        panic!("a connect preview");
    };
    assert_eq!(action, Action::Refused);
    let e = b.connect_click(outer, false).expect_err("no gap");
    assert_eq!(e.code, "BLOCKING007");
    assert_eq!(b.file.blocks.len(), 9);
}

/// Invariant (Final design: what a click would build shows under the
/// pointer first): over the tee with its junction removed, the Connect
/// tool's preview names the outside face under the pointer, and with a
/// first face picked it is the connecting block. Breaks when the tool
/// previews a face that is not under the pointer or the window gets no
/// preview for the Connect tool.
#[test]
fn the_connect_tool_previews_under_the_pointer() {
    let mut s = tee_session();
    let (o, r) = scene(&s);
    let aspect = s.aspect();
    let b = s.blocking.as_mut().expect("b");
    b.remove_blocks(&[2]).expect("junction removed");
    b.tool = Tool::Connect;
    // the left arm's end face at x = -0.25, seen from the iso corner
    let at = s
        .camera
        .project(o, r, aspect, [-0.25, 0.1, 0.0])
        .expect("in view");
    let Some(Preview::Connect {
        face,
        first,
        action,
        ..
    }) = s.block_preview(at, false)
    else {
        panic!("a connect preview under the pointer");
    };
    assert_eq!(model::face_key(face), model::face_key([1, 3, 5, 7]));
    assert_eq!(first, None);
    assert_eq!(action, Action::Pick);
    let b = s.blocking.as_mut().expect("b");
    let right = outside(b, [9, 11, 13, 15]);
    b.pick_first(right);
    let Some(Preview::Connect { action, quads, .. }) = s.block_preview(at, false) else {
        panic!("a connect preview");
    };
    assert_eq!(action, Action::Bridge);
    assert_eq!(quads.len(), 6);
}
