use std::path::{Path, PathBuf};

use mesh_blocking::{BlockFile, PatchFile, TOPOLOGY_FORMAT, TOPOLOGY_FORMAT_VERSION, TopologyFile};

use super::*;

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
        },
        BlockFile {
            vertices: b([1, 4, 5, 2]),
            cells: [2, 2, 2],
            domain: "fluid".into(),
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
        format: TOPOLOGY_FORMAT.into(),
        format_version: TOPOLOGY_FORMAT_VERSION.into(),
        vertices,
        edges: Vec::new(),
        blocks,
        patches: vec![PatchFile {
            name: "walls".into(),
            role: None,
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
