//! Render test (UI spec, Principles: every view testable in CI by image
//! comparison). The channel fixture is opened, framed in the iso view and
//! rendered headless; the image must match the stored reference within a
//! tolerance that absorbs rasteriser differences between GPU drivers.
//!
//! Keep rule: the invariant is the picture of the default view (shaded
//! with edges, the solid default colour, gradient, fit). A change to the camera, the
//! shader, the tokens or the reader that moves pixels fails here and
//! nowhere else. To accept an intended change, run with MURMEL_BLESS=1 and
//! commit the new reference with the reason in the pull request.

#![allow(clippy::unwrap_used)]

use std::path::{Path, PathBuf};

use murmel_engine::{
    Clip, ClipMode, ColorBy, Item, RenderMode, ScreenAxis, Session, StandardView, Tokens,
    Visibility,
};
use murmel_render::overlay::{self, Overlays, Placement};
use murmel_render::{Shoot, diff_share, read_png, render_session, render_session_with, write_png};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn session(view: StandardView) -> Session {
    let mut s = Session::new(Tokens::builtin().unwrap());
    s.viewport = [480.0, 320.0];
    s.open(&root().join("test-fixtures/channel/foehncraft.vtu"))
        .unwrap();
    s.camera.set_standard(view);
    s.fit();
    s
}

fn check(name: &str, view: StandardView) {
    check_session(name, &session(view));
}

fn check_session(name: &str, s: &Session) {
    let shot = render_session(s, 480, 320).unwrap();
    check_shot(name, &shot);
}

fn check_shot(name: &str, shot: &murmel_render::Shot) {
    let reference =
        Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/reference/{name}.png"));
    let out = root().join(format!("target/render-test/{name}.png"));
    std::fs::create_dir_all(out.parent().unwrap()).unwrap();
    write_png(&out, shot.width, shot.height, &shot.rgba).unwrap();
    if std::env::var_os("MURMEL_BLESS").is_some() {
        write_png(&reference, shot.width, shot.height, &shot.rgba).unwrap();
        return;
    }
    let (w, h, want) = read_png(&reference).unwrap();
    assert_eq!((w, h), (shot.width, shot.height));
    let share = diff_share(&shot.rgba, &want, 24);
    assert!(
        share < 0.01,
        "{name}: {:.2} % of pixels differ (adapter {}); actual image in {}",
        100.0 * share,
        shot.adapter,
        out.display()
    );
}

#[test]
fn channel_iso_shaded_with_edges() {
    check("channel-iso", StandardView::ISO);
}

#[test]
fn channel_front_orthographic() {
    check("channel-front", StandardView::FRONT);
}

/// V0.2 display: colour by patch role with the walls hidden shows the
/// inlet (blue) and outlet (orange) ends and nothing else.
#[test]
fn channel_roles_without_walls() {
    let mut s = session(StandardView::ISO);
    s.display.color_by = ColorBy::Role;
    let walls = Item::parse("patch:walls", &s.mesh.as_ref().unwrap().mesh).unwrap();
    let m = s.mesh.as_ref().unwrap().mesh.clone();
    s.display.set_visibility(Visibility::Hide, &[walls], &m);
    s.redraw();
    check_session("channel-roles-no-walls", &s);
}

/// V0.2 display: colour by cell type (prism layers amber, the core
/// polyhedra teal) with the outlet selected (tinted, edges in the
/// selection colour).
#[test]
fn channel_cell_types_outlet_selected() {
    let mut s = session(StandardView::ISO);
    s.display.color_by = ColorBy::CellType;
    s.display.selection = Item::parse("patch:outlet", &s.mesh.as_ref().unwrap().mesh)
        .into_iter()
        .collect();
    s.redraw();
    check_session("channel-cell-types-selected", &s);
}

/// V0.3 render modes 2 to 4 (shaded, wireframe, feature edges) in the
/// cell-type colours, so prism layers and core read in each.
#[test]
fn channel_render_modes() {
    for mode in [
        RenderMode::Shaded,
        RenderMode::Wireframe,
        RenderMode::FeatureEdges,
    ] {
        let mut s = session(StandardView::ISO);
        s.display.color_by = ColorBy::CellType;
        s.display.render_mode = mode;
        s.redraw();
        check_session(&format!("channel-mode-{}", mode.key()), &s);
    }
}

/// V0.3 views: an edge view and a corner view of the cube, and the front
/// view rolled by 90 degrees (the inlet end on top) through
/// `Camera::rotate`.
#[test]
fn channel_cube_views_and_roll() {
    let edge = StandardView::parse("front_top").unwrap();
    check("channel-front-top", edge);
    check(
        "channel-back-left-bottom",
        StandardView::parse("back_left_bottom").unwrap(),
    );
    let mut s = session(StandardView::FRONT);
    s.camera.rotate(ScreenAxis::Z, 90.0);
    s.fit();
    check_session("channel-front-rolled", &s);
}

/// V0.4 clip plane: the channel cut at x = centre and coloured by cell
/// type, seen from the iso view (the cut faces the camera). The crinkle cut shows whole cells (the
/// amber prism layers along the walls, the teal core between them); the
/// flat cut shows the cells' sections in the plane.
#[test]
fn channel_clip_by_cell_type() {
    for mode in ClipMode::ALL {
        let mut s = session(StandardView::ISO);
        s.display.color_by = ColorBy::CellType;
        let b = s.mesh.as_ref().unwrap().mesh.bounds();
        s.display.clips = vec![Clip {
            targets: Default::default(),
            origin: b.center(),
            normal: [1.0, 0.0, 0.0],
            mode,
            enabled: true,
        }];
        s.redraw();
        check_session(&format!("channel-clip-{}", mode.key()), &s);
    }
}

/// Several clip planes: a flat cut along x and a flat cut along y
/// take a quarter out of the channel, so the corner where the two
/// sections meet shows (cells by type, iso view).
#[test]
fn channel_two_flat_clips() {
    let mut s = session(StandardView::ISO);
    s.display.color_by = ColorBy::CellType;
    let b = s.mesh.as_ref().unwrap().mesh.bounds();
    // Normals towards the eye, as clip.set by axis gives them.
    let e = s.camera.to_eye();
    s.display.clips = [[e.x.signum(), 0.0, 0.0], [0.0, e.y.signum(), 0.0]]
        .map(|normal| Clip {
            targets: Default::default(),
            origin: b.center(),
            normal,
            mode: ClipMode::Flat,
            enabled: true,
        })
        .to_vec();
    s.redraw();
    check_session("channel-two-flat-clips", &s);
}

/// V0.4 picking: a crinkle cut by cell type with one core polyhedron
/// picked in the middle of the view: tinted, and outlined in the
/// selection colour over everything (its hidden edges too).
#[test]
fn channel_picked_cell() {
    let mut s = session(StandardView::ISO);
    s.display.color_by = ColorBy::CellType;
    let b = s.mesh.as_ref().unwrap().mesh.bounds();
    s.display.clips = vec![Clip {
        targets: Default::default(),
        origin: b.center(),
        normal: [1.0, 0.0, 0.0],
        mode: ClipMode::Crinkle,
        enabled: true,
    }];
    s.redraw();
    let m = s.mesh.as_ref().unwrap();
    let hit = murmel_engine::pick::pick(&m.surface, &s.camera, [0.0, 0.0], s.aspect()).unwrap();
    s.display.selection = vec![Item::Cell(hit.cell)];
    s.redraw();
    check_session("channel-picked-cell", &s);
}

/// V0.4 cell types: with the prism layers hidden the core's polyhedra
/// show as a closed block (V0.2 left holes where the layers were).
#[test]
fn channel_prisms_hidden_show_the_core() {
    let mut s = session(StandardView::ISO);
    s.display.color_by = ColorBy::CellType;
    let m = s.mesh.as_ref().unwrap().mesh.clone();
    s.display.set_visibility(
        Visibility::Hide,
        &[Item::Kind(murmel_mesh::CellKind::Prism)],
        &m,
    );
    s.redraw();
    check_session("channel-prisms-hidden", &s);
}

/// V0.5 quality: colour by non-orthogonality on the quality ramp, with
/// the threshold at a third of the range, so the best cells are gone and
/// the faces they lay open show the colours of the cells behind.
#[test]
fn channel_quality_threshold() {
    let mut s = session(StandardView::ISO);
    s.display.color_by = ColorBy::Quality;
    s.display.metric = murmel_engine::Metric::NonOrthogonality;
    s.redraw();
    let (lo, hi) = s.display.quality_range().unwrap();
    s.display.threshold = Some(lo + (hi - lo) / 3.0);
    s.redraw();
    check_session("channel-quality-threshold", &s);
}

/// The image is not a blank gradient: the mesh covers a good part of the
/// view and its edges are darker than its faces.
#[test]
fn the_mesh_fills_the_view() {
    let shot = render_session(&session(StandardView::ISO), 240, 160).unwrap();
    let bg = render_session(&Session::new(Tokens::builtin().unwrap()), 240, 160).unwrap();
    let covered = diff_share(&shot.rgba, &bg.rgba, 8);
    assert!(covered > 0.15, "mesh covers only {:.1} %", 100.0 * covered);
}

/// Invariant: offscreen renders from several threads at once share the
/// one device (`Gpu::shared` hands out the same one) and all give the same
/// picture. Each render used to create and drop its own Vulkan instance;
/// Mesa 26 lavapipe crashed the test process (SIGSEGV) when that happened
/// on several threads at once, which no single-threaded test shows.
#[test]
fn renders_on_many_threads_share_one_device() {
    let a = murmel_render::Gpu::shared().unwrap() as *const _;
    let b = murmel_render::Gpu::shared().unwrap() as *const _;
    assert_eq!(a, b);
    let s = session(StandardView::ISO);
    let first = render_session(&s, 160, 120).unwrap().rgba;
    std::thread::scope(|scope| {
        let runs: Vec<_> = (0..6)
            .map(|_| scope.spawn(|| render_session(&s, 160, 120).unwrap().rgba))
            .collect();
        for r in runs {
            assert!(r.join().unwrap() == first);
        }
    });
}

/// V1.0 OpenFOAM reader: the 81 dual polyhedra of FoehnCraft's
/// `polyDualMesh` case, colour by cell type with a flat clip through the
/// middle, so the cut polyhedra show that the reversed neighbour faces
/// close every cell. A reader that left a face the wrong way round or
/// lost a patch would open holes or change the section.
#[test]
fn openfoam_dual_polyhedra_clipped() {
    let mut s = Session::new(Tokens::builtin().unwrap());
    s.viewport = [480.0, 320.0];
    s.open(&root().join("test-fixtures/openfoam/dual_polyhedra"))
        .unwrap();
    s.camera.set_standard(StandardView::ISO);
    s.fit();
    s.display.color_by = ColorBy::CellType;
    let b = s.mesh.as_ref().unwrap().mesh.bounds();
    s.display.clips = vec![Clip {
        targets: Default::default(),
        normal: [1.0, 0.0, 0.0],
        origin: b.center(),
        mode: ClipMode::Flat,
        enabled: true,
    }];
    s.redraw();
    check_session("openfoam-dual-clip-flat", &s);
}

/// The channel's FoehnCraft result (`fields.vtkhdf` layout), framed in
/// the iso view.
fn field_session(name: &str, component: murmel_mesh::Component) -> Session {
    let mut s = Session::new(Tokens::builtin().unwrap());
    s.viewport = [480.0, 320.0];
    s.open(&root().join("test-fixtures/vtkhdf/channel_fields.vtkhdf"))
        .unwrap();
    s.camera.set_standard(StandardView::ISO);
    s.fit();
    s.display.color_by = ColorBy::Field;
    s.display.field = Some(murmel_engine::FieldChoice {
        name: name.into(),
        component,
    });
    // The results beside the faint outline, as these pictures were made;
    // the see-through geometry has a picture of its own.
    s.display.mesh_look = murmel_engine::MeshLook::Outline;
    s.redraw();
    s
}

/// Stage 1 field colouring, the first look (decided 2026-11-24): the
/// channel's pressure in smooth colours on viridis over the whole
/// field's range, mesh edges dark over the colours. A wrong node value,
/// range, colour table or texel lookup moves the colours here.
#[test]
fn field_pressure_smooth() {
    let s = field_session("pressure", murmel_mesh::Component::Magnitude);
    check_session("field-pressure-smooth", &s);
}

/// Flat colours (one per cell, the solver's values) on a flat cut along
/// x, so the sections show the cells' own values; the speed (velocity
/// magnitude) without edges.
#[test]
fn field_speed_flat_clipped() {
    let mut s = field_session("velocity", murmel_mesh::Component::Magnitude);
    s.display.render_mode = RenderMode::Shaded;
    s.display.field_styles.insert(
        "velocity".into(),
        murmel_engine::FieldStyle {
            mode: murmel_engine::FieldMode::Flat,
            ..Default::default()
        },
    );
    let b = s.mesh.as_ref().unwrap().mesh.bounds();
    s.display.clips = vec![Clip {
        targets: Default::default(),
        origin: b.center(),
        normal: [1.0, 0.0, 0.0],
        mode: ClipMode::Flat,
        enabled: true,
    }];
    s.redraw();
    check_session("field-speed-flat-clip", &s);
}

/// Banded colours with contour lines: 12 bands of the pressure with 11
/// lines on their edges, on the reversed turbo map, shaded without
/// edges. Lines that lost their anti-aliasing, sat off the band edges or
/// vanished would show here.
#[test]
fn field_pressure_banded_lines() {
    let mut s = field_session("pressure", murmel_mesh::Component::Magnitude);
    s.display.render_mode = RenderMode::Shaded;
    s.display.field_styles.insert(
        "pressure".into(),
        murmel_engine::FieldStyle {
            mode: murmel_engine::FieldMode::Banded,
            bands: 12,
            lines: true,
            line_count: 11,
            map: Some("turbo".into()),
            reverse: true,
            ..Default::default()
        },
    );
    s.redraw();
    check_session("field-pressure-banded-lines", &s);
}

/// An exported picture of a field (the movie and picture exports draw
/// the legend with [`overlay`], the window with egui): the speed in 8
/// bands with 7 contour lines, and its colour bar with the field's name,
/// unit, ticks and the line marks. A ramp legend drawn upside down, with
/// the wrong bands or without the marks would show here.
#[test]
fn field_export_with_legend() {
    let mut s = field_session("velocity", murmel_mesh::Component::Magnitude);
    s.display.field_styles.insert(
        "velocity".into(),
        murmel_engine::FieldStyle {
            mode: murmel_engine::FieldMode::Banded,
            bands: 8,
            lines: true,
            line_count: 7,
            ..Default::default()
        },
    );
    s.redraw();
    let mut shot = render_session_with(&s, &Shoot::new(480, 320)).unwrap();
    let legend = murmel_engine::Legend::of(&s).unwrap();
    let i18n = murmel_engine::i18n::I18n::english().unwrap();
    overlay::draw(
        &mut shot.rgba,
        480,
        320,
        &Overlays {
            legend: Some(&legend),
            own_bars: &[],
            triad: None,
            caption: None,
            texts: &[],
            place: Placement::default(),
            logo: None,
            watermark: None,
            i18n: &i18n,
            tokens: &s.tokens,
            dark: true,
            scale: 1.0,
        },
    )
    .unwrap();
    check_shot("field-export-legend", &shot);
}

/// Overlays moved and turned (the maintainer's card of 2026-12-13,
/// "Anchors, legend turn, size"): the legend lying at the bottom, the
/// triad top right, the time top left under a bare title at the top, a
/// two-line text in a panel at the right, all 1.25 times the window's
/// size. A placement that ignores an anchor, stacks blocks over each
/// other or draws the lying bar upright shows here; the window layout
/// stays checked by `field_export_with_legend`.
#[test]
fn export_overlays_anchored_and_lying() {
    use murmel_engine::export_look::{Anchor, Orientation};
    use murmel_render::overlay::TextBlock;
    let mut s = field_session("velocity", murmel_mesh::Component::Magnitude);
    s.redraw();
    let mut shot = render_session_with(&s, &Shoot::new(480, 320)).unwrap();
    let legend = murmel_engine::Legend::of(&s).unwrap();
    let i18n = murmel_engine::i18n::I18n::english().unwrap();
    let texts = [
        TextBlock {
            text: "Channel flow".into(),
            at: Anchor::Top,
            pt: 18.0,
            color: None,
            opacity: 1.0,
            panel: false,
        },
        TextBlock {
            text: "Re 167\nlaminar".into(),
            at: Anchor::Right,
            pt: 12.0,
            color: None,
            opacity: 0.8,
            panel: true,
        },
    ];
    overlay::draw(
        &mut shot.rgba,
        480,
        320,
        &Overlays {
            legend: Some(&legend),
            own_bars: &[],
            triad: Some(&s.camera),
            caption: Some("t = 0.25 s · step 50"),
            texts: &texts,
            place: Placement {
                legend: Anchor::Bottom,
                orientation: Orientation::Horizontal,
                triad: Anchor::TopRight,
                caption: Anchor::TopLeft,
            },
            logo: None,
            watermark: None,
            i18n: &i18n,
            tokens: &s.tokens,
            dark: true,
            scale: 1.25,
        },
    )
    .unwrap();
    check_shot("export-overlays-anchored", &shot);
}

/// A logo and watermarks (the maintainer's cards of 2026-12-13, "PNG and
/// SVG" and "Corner, diagonal choice"): a 64 px two-colour logo top right
/// above nothing else, half opaque; a text watermark repeated across the
/// picture turned 30 degrees; then the logo itself as a corner watermark
/// bottom left beside the legend's place. A logo drawn blurred, off its
/// corner, without its alpha, or a watermark not covering the picture
/// shows here; the tool test checks the files.
#[test]
fn export_logo_and_watermarks() {
    use murmel_engine::export_look::{Anchor, WatermarkMode};
    use murmel_render::overlay::{Logo, Mark, Picture, Watermark};
    let s = field_session("velocity", murmel_mesh::Component::Magnitude);
    let i18n = murmel_engine::i18n::I18n::english().unwrap();
    // A square, left half magenta, right half white, a transparent ring
    // round it.
    let mut rgba = vec![0u8; 64 * 64 * 4];
    for y in 4..60 {
        for x in 4..60 {
            let i = 4 * (y * 64 + x);
            let c = if x < 32 {
                [230, 0, 126, 255]
            } else {
                [255, 255, 255, 255]
            };
            rgba[i..i + 4].copy_from_slice(&c);
        }
    }
    let pic = Picture {
        rgba,
        width: 64,
        height: 64,
    };
    for (name, watermark) in [
        (
            "export-logo-diagonal",
            Watermark {
                mark: Mark::Text {
                    text: "DRAFT",
                    pt: 36.0,
                    color: None,
                },
                mode: WatermarkMode::Diagonal,
                at: Anchor::BottomRight,
                opacity: 0.3,
            },
        ),
        (
            "export-logo-corner",
            Watermark {
                mark: Mark::Picture(&pic),
                mode: WatermarkMode::Corner,
                at: Anchor::BottomLeft,
                opacity: 0.4,
            },
        ),
    ] {
        let mut shot = render_session_with(&s, &Shoot::new(480, 320)).unwrap();
        overlay::draw(
            &mut shot.rgba,
            480,
            320,
            &Overlays {
                legend: None,
                own_bars: &[],
                triad: None,
                caption: None,
                texts: &[],
                place: Placement::default(),
                logo: Some(Logo {
                    picture: &pic,
                    at: Anchor::TopRight,
                    opacity: 0.5,
                }),
                watermark: Some(watermark),
                i18n: &i18n,
                tokens: &s.tokens,
                dark: true,
                scale: 1.0,
            },
        )
        .unwrap();
        check_shot(name, &shot);
    }
}

/// Tiles (the maintainer's card of 2026-12-13, "Tiles up to 32768 px"):
/// a picture drawn as four uneven tiles through off-axis projections,
/// each with its part of the overlays (legend, triad, title, logo, a
/// diagonal watermark) and of a turned gradient, laid side by side, is
/// the picture drawn whole. A seam, a tile framing its own view, a
/// gradient restarting in each tile or an overlay laid out per tile
/// shows here; nothing else draws tiles.
#[test]
fn tiles_make_the_whole_picture() {
    use murmel_engine::export_look::{Anchor, Backdrop, WatermarkMode};
    use murmel_render::Tile;
    use murmel_render::overlay::{Logo, Mark, Picture, TextBlock, Watermark};
    let mut s = field_session("velocity", murmel_mesh::Component::Magnitude);
    s.redraw();
    let legend = murmel_engine::Legend::of(&s).unwrap();
    let i18n = murmel_engine::i18n::I18n::english().unwrap();
    let pic = Picture {
        rgba: [230u8, 0, 126, 255].repeat(40 * 20),
        width: 40,
        height: 20,
    };
    let texts = [TextBlock {
        text: "Channel".into(),
        at: Anchor::Top,
        pt: 18.0,
        color: None,
        opacity: 1.0,
        panel: false,
    }];
    let backdrop = Backdrop {
        top: [0.8, 0.1, 0.1],
        bottom: [0.1, 0.1, 0.8],
        angle: 30.0,
    };
    let (w, h) = (480u32, 320u32);
    let draw = |shot: &mut murmel_render::Shot, tile: Option<Tile>| {
        overlay::draw_tile(
            &mut shot.rgba,
            shot.width,
            shot.height,
            tile,
            &Overlays {
                legend: Some(&legend),
                own_bars: &[],
                triad: Some(&s.camera),
                caption: None,
                texts: &texts,
                place: Placement::default(),
                logo: Some(Logo {
                    picture: &pic,
                    at: Anchor::TopRight,
                    opacity: 0.8,
                }),
                watermark: Some(Watermark {
                    mark: Mark::Text {
                        text: "DRAFT",
                        pt: 36.0,
                        color: None,
                    },
                    mode: WatermarkMode::Diagonal,
                    at: Anchor::BottomRight,
                    opacity: 0.3,
                }),
                i18n: &i18n,
                tokens: &s.tokens,
                dark: true,
                scale: 1.0,
            },
        )
        .unwrap();
    };
    let whole_shoot = Shoot {
        backdrop: Some(backdrop),
        line_width: 2.0,
        ..Shoot::new(w, h)
    };
    let mut whole = render_session_with(&s, &whole_shoot).unwrap();
    draw(&mut whole, None);
    let mut stitched = vec![0u8; whole.rgba.len()];
    let (xs, ys) = ([0u32, 200, w], [0u32, 130, h]);
    for j in 0..2 {
        for i in 0..2 {
            let (x0, y0) = (xs[i], ys[j]);
            let (tw, th) = (xs[i + 1] - x0, ys[j + 1] - y0);
            let tile = Tile {
                full: [w, h],
                origin: [x0, y0],
            };
            let mut part = render_session_with(
                &s,
                &Shoot {
                    tile: Some(tile),
                    ..Shoot {
                        width: tw,
                        height: th,
                        ..whole_shoot
                    }
                },
            )
            .unwrap();
            draw(&mut part, Some(tile));
            for y in 0..th {
                let from = (4 * y * tw) as usize;
                let to = (4 * ((y0 + y) * w + x0)) as usize;
                stitched[to..to + 4 * tw as usize]
                    .copy_from_slice(&part.rgba[from..from + 4 * tw as usize]);
            }
        }
    }
    let out = root().join("target/render-test/tiles-stitched.png");
    write_png(&out, w, h, &stitched).unwrap();
    let share = diff_share(&stitched, &whole.rgba, 24);
    assert!(
        share < 0.001,
        "{:.3} % of pixels differ; stitched in {}",
        100.0 * share,
        out.display()
    );
}

/// Stage 2 slices (decided 2026-11-24: placed like clip planes, the mesh
/// a faint outline, the mesh's field style, a series with count and
/// spacing): three cross-sections of the channel's speed spread along
/// the flow, in smooth colours, inside the mesh's faint feature edges.
/// The duct's peak shows in the middle of each section although the core
/// is one cell across: slices cut the cells' tetrahedra, whose centroid
/// carries the cell's own value. A wrong section, series spacing, value
/// inside a cell or outline colour moves pixels here.
#[test]
fn field_slice_series() {
    let mut s = field_session("velocity", murmel_mesh::Component::Magnitude);
    let b = s.mesh.as_ref().unwrap().mesh.bounds();
    let mut slice = murmel_engine::Slice::new(b.center(), [1.0, 0.0, 0.0]);
    slice.spread(&b, 3);
    s.display.slices = vec![slice];
    s.redraw();
    check_session("field-slice-series", &s);
}

/// Stage 2 iso-surfaces (decided 2026-11-24: one value each, solid or
/// coloured by the field shown): the tube where the speed is 1.2 m/s in
/// its own colour, and the plane where the pressure is 0 Pa (half way
/// along the duct) coloured by the speed, over the faint outline.
/// Marching tetrahedra that leave holes, flip normals or lose the colour
/// mode would show here.
#[test]
fn field_iso_surfaces() {
    let mut s = field_session("velocity", murmel_mesh::Component::Magnitude);
    let choice = |name: &str| murmel_engine::FieldChoice {
        name: name.into(),
        component: murmel_mesh::Component::Magnitude,
    };
    s.display.isos = vec![
        murmel_engine::Iso {
            field: choice("speed"),
            value: 1.2,
            enabled: true,
            color: murmel_engine::IsoColor::Solid,
        },
        murmel_engine::Iso {
            field: choice("pressure"),
            value: 0.0,
            enabled: true,
            color: murmel_engine::IsoColor::Field,
        },
    ];
    s.redraw();
    check_session("field-iso-surfaces", &s);
}

/// Stage 3 of the plan of 2026-12-01 (card 8): y+ as surface values on
/// the duct's wall patch only, from the file's own wall values, over the
/// faint outline of the geometry; the inlet and outlet stay open.
/// Surface values that lose the wall values (the
/// cells' y+ is empty), paint every patch, or sink into the geometry
/// move pixels here.
#[test]
fn field_surface_values_on_the_wall() {
    let mut s = field_session("y_plus", murmel_mesh::Component::Magnitude);
    let m = &s.mesh.as_ref().unwrap().mesh;
    let wall = m
        .patches
        .iter()
        .find(|p| p.name.contains("wall"))
        .map_or_else(|| m.patches[0].name.clone(), |p| p.name.clone());
    s.display.surfaces = vec![murmel_engine::surface_values::SurfaceValues {
        patches: vec![wall],
        enabled: true,
    }];
    s.redraw();
    check_session("field-surface-values", &s);
}

/// Stage 4 of the plan of 2026-12-01: two STLs added beside the duct's
/// see-through faces: a cylinder through its inlet corner, lit in the
/// added-geometry colour, and a unit box see-through at 40 % with its
/// feature edges. Added geometries that stop drawing, lose their colour,
/// their edges or their opacity move pixels here.
#[test]
fn field_added_geometries() {
    let mut s = field_session("pressure", murmel_mesh::Component::Magnitude);
    s.display.geometry.look = murmel_engine::MeshLook::SeeThrough;
    s.display.geometry.switched = true;
    s.display.geometry.opacity = 0.35;
    s.display.geometry.switched = true;
    let stl = |name: &str| {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-fixtures/stl")
            .join(name)
    };
    for (file, look, opacity) in [
        ("cylinder.stl", murmel_engine::MeshLook::Faces, 1.0),
        (
            "koflcraft-unit-box.stl",
            murmel_engine::MeshLook::SeeThrough,
            0.4,
        ),
    ] {
        let shape = murmel_engine::geometry::read_shape(&stl(file)).unwrap();
        let mut g = murmel_engine::geometry::Added::new(stl(file), shape);
        g.look = look;
        g.opacity = opacity;
        s.display.added.push(g);
    }
    s.redraw();
    check_session("field-added-geometries", &s);
}

/// Stage 6 of the plan of 2026-12-01 (card 7): a sphere datum surface
/// in the middle of the duct, coloured by the pressure on its shape
/// (the field cut through the cells' tetrahedra where the sphere's
/// distance is zero), beside a cylinder datum along the duct, inside
/// the faint outline. A datum drawn off its shape, uncoloured or with
/// its normals turned inside out (dark lit side) moves pixels here.
#[test]
fn field_datum_surfaces() {
    use murmel_engine::cutout::Shape;
    use murmel_engine::datum::Datum;
    let mut s = field_session("pressure", murmel_mesh::Component::Magnitude);
    let b = s.mesh.as_ref().unwrap().mesh.bounds();
    let c = b.center();
    let side = [0, 1, 2].map(|k| b.max[k] - b.min[k]);
    let small = side.iter().copied().fold(f64::INFINITY, f64::min);
    let mut ball = Datum::new(
        Shape::Sphere,
        [c[0] - 0.2 * side[0], c[1], c[2]],
        [0.8 * small; 3],
    );
    ball.enabled = true;
    let mut tube = Datum::new(
        Shape::Cylinder,
        [c[0] + 0.2 * side[0], c[1], c[2]],
        [0.6 * small, 0.0, 0.3 * side[0]],
    );
    tube.axis = [1.0, 0.0, 0.0];
    s.display.datums = vec![ball, tube];
    s.redraw();
    check_session("field-datum-surfaces", &s);
}

/// Stage 5 of the plan of 2026-12-01 (card 6): a box cutout over the
/// duct's near half takes the opaque geometry away there and leaves the
/// pressure slice through the middle whole, the cut open (no cap), and a
/// sphere cutout set to cut the results takes a round bite out of the
/// slice only. A cutout that cuts the results when it should not, keeps
/// the geometry, caps its cut or loses its shape moves pixels here.
#[test]
fn field_cutouts() {
    use murmel_engine::cutout::{Cutout, Shape};
    let mut s = field_session("pressure", murmel_mesh::Component::Magnitude);
    s.display.geometry.look = murmel_engine::MeshLook::Faces;
    s.display.geometry.switched = true;
    let b = s.mesh.as_ref().unwrap().mesh.bounds();
    let c = b.center();
    s.display.slices = vec![murmel_engine::Slice::new(c, [0.0, 0.0, 1.0])];
    let side = [0, 1, 2].map(|k| b.max[k] - b.min[k]);
    let mut near = Cutout::new(
        Shape::Box,
        [c[0], c[1] - 0.25 * side[1], c[2] + 0.25 * side[2]],
        [1.2 * side[0], 0.55 * side[1], 0.55 * side[2]],
    );
    near.axis = [0.0, 0.0, 1.0];
    let mut bite = Cutout::new(
        Shape::Sphere,
        [c[0] + 0.25 * side[0], c[1], c[2]],
        [0.4 * side[1]; 3],
    );
    bite.targets = murmel_engine::targets::Targets::Results;
    s.display.cutouts = vec![near, bite];
    s.redraw();
    check_session("field-cutouts", &s);
}

/// Stage 5 of the plan of 2026-12-01 (card 5): a clip plane that cuts
/// only the geometries opens the duct down its middle while the pressure
/// iso-surface stays whole; the iso is built on the CPU from a view of
/// the display without that plane. A plane that cuts the iso too, or not
/// the geometry, moves pixels here.
#[test]
fn field_clip_targets_geometry() {
    let mut s = field_session("pressure", murmel_mesh::Component::Magnitude);
    s.display.geometry.look = murmel_engine::MeshLook::Faces;
    s.display.geometry.switched = true;
    let b = s.mesh.as_ref().unwrap().mesh.bounds();
    s.display.isos = vec![murmel_engine::Iso {
        field: murmel_engine::FieldChoice {
            name: "speed".into(),
            component: murmel_mesh::Component::Magnitude,
        },
        value: 1.2,
        enabled: true,
        color: murmel_engine::IsoColor::Field,
    }];
    s.display.clips = vec![Clip {
        targets: murmel_engine::targets::Targets::Geometry,
        origin: b.center(),
        normal: [0.0, 0.0, 1.0],
        mode: ClipMode::Flat,
        enabled: true,
    }];
    s.redraw();
    check_session("field-clip-targets", &s);
}

/// The maintainer's report of 2026-12-26: a flat clip plane that cuts
/// only the geometry, and a slice in the same plane. The section that
/// closes the geometry lies at the slice's depth; the picture must be
/// that of the slice with the geometry cut a hair below it, opaque and
/// see-through, along an axis and askew. With one depth bias for both,
/// the section shows through in patches. No other test has the two in
/// one plane.
#[test]
fn a_slice_in_the_plane_of_a_geometry_clip_shows_whole() {
    use murmel_engine::MeshLook;
    for look in [MeshLook::Faces, MeshLook::SeeThrough] {
        for normal in [[0.0, 0.0, 1.0], [0.3, -0.5, 0.8]] {
            let mut s = field_session("speed", murmel_mesh::Component::Magnitude);
            s.display.geometry.look = look;
            s.display.geometry.switched = true;
            // (the edges of both lie on each other: faces alone)
            s.display.render_mode = murmel_engine::RenderMode::Shaded;
            let b = s.mesh.as_ref().unwrap().mesh.bounds();
            let n = murmel_engine::Slice::new(b.center(), normal).normal;
            let hair = 1e-3 * b.radius();
            let picture = |s: &mut Session, below: f64| {
                s.display.slices = vec![murmel_engine::Slice::new(b.center(), n)];
                s.display.clips = vec![Clip {
                    targets: murmel_engine::targets::Targets::Geometry,
                    origin: [0, 1, 2].map(|k| b.center()[k] - below * n[k]),
                    normal: n,
                    mode: ClipMode::Flat,
                    enabled: true,
                }];
                s.redraw();
                render_session(s, 480, 320).unwrap().rgba
            };
            let (same, apart) = (picture(&mut s, 0.0), picture(&mut s, hair));
            let share = diff_share(&same, &apart, 24);
            assert!(share < 0.002, "{look:?} {normal:?}: {share:.4} differ");
        }
    }
}

/// The liquid of a two-phase result (the cards of 2027-01-01, stage 1):
/// a jet 1.3 cells thick in one unbroken thread, two drops ahead of it and
/// a flat pool, closed at the walls, where the liquid is thinner than the
/// cells in its own colour. A thread that parts, a pool whose rim climbs
/// the walls, open ends or normals turned inwards move pixels here.
#[test]
fn liquid_of_a_two_phase_result() {
    let mut s = Session::new(Tokens::builtin().unwrap());
    s.viewport = [480.0, 320.0];
    s.open(&root().join("test-fixtures/two-phase/jet.vtu"))
        .unwrap();
    s.camera.set_standard(StandardView::ISO);
    s.fit();
    s.display.mesh_look = murmel_engine::MeshLook::Outline;
    let mut l = murmel_engine::liquid::Liquid::new("volume_fraction");
    l.thin = true;
    s.display.liquid = Some(l);
    s.redraw();
    check_session("liquid", &s);
}

/// Stage 2 of the plan of 2026-12-01 (cards 2 to 4): the geometry
/// see-through at its 25 % with its feature edges, the iso-surface of
/// speed inside it opaque and the one of pressure at half opacity,
/// blended by weighted blended order-independent transparency. Losing
/// the blend (an opaque duct hides both), its weights (the far faces
/// win) or a result's own opacity moves pixels here.
#[test]
fn field_see_through_geometry_and_iso() {
    let mut s = field_session("velocity", murmel_mesh::Component::Magnitude);
    let choice = |name: &str| murmel_engine::FieldChoice {
        name: name.into(),
        component: murmel_mesh::Component::Magnitude,
    };
    s.display.mesh_look = murmel_engine::MeshLook::SeeThrough;
    s.display.isos = vec![
        murmel_engine::Iso {
            field: choice("speed"),
            value: 1.2,
            enabled: true,
            color: murmel_engine::IsoColor::Solid,
        },
        murmel_engine::Iso {
            field: choice("pressure"),
            value: 0.0,
            enabled: true,
            color: murmel_engine::IsoColor::Field,
        },
    ];
    s.display.set_opacity(murmel_engine::Item::Iso(1), 0.5);
    s.redraw();
    assert!(s.display.see_through());
    check_session("field-see-through", &s);
}

/// Stage 3 vector arrows with the defaults of the review of 2026-11-24
/// (the maintainer's card: a floor on the length, coloured by their own
/// magnitude): the duct's velocity on its horizontal mid-plane over the
/// pressure, 20 across the slice, longest in the core, the slow ones at
/// the side walls a quarter of that and dark in the colour map. Arrows
/// that leave the grid, lose their length or floor, turn inside out
/// (dark on the lit side) or lose their own colours move pixels here.
#[test]
fn field_arrows_on_a_slice() {
    let mut s = field_session("pressure", murmel_mesh::Component::Magnitude);
    let b = s.mesh.as_ref().unwrap().mesh.bounds();
    let mut slice = murmel_engine::Slice::new(b.center(), [0.0, 0.0, 1.0]);
    slice.origin[2] += 0.013;
    s.display.slices = vec![slice];
    let mut a = murmel_engine::Arrows::new("velocity");
    a.density = 20;
    s.display.arrows = Some(a);
    s.redraw();
    check_session("field-arrows-slice", &s);
}

/// Arrows all the same length (the maintainer's card of 2026-11-24),
/// coloured by their own magnitude, at the default density of 40 across
/// the slice: the industrial look, where the colour alone carries the
/// speed. Lengths that follow the magnitude or a grid that thins out
/// move pixels here.
#[test]
fn field_arrows_equal_length() {
    let mut s = field_session("pressure", murmel_mesh::Component::Magnitude);
    let b = s.mesh.as_ref().unwrap().mesh.bounds();
    let mut slice = murmel_engine::Slice::new(b.center(), [0.0, 0.0, 1.0]);
    slice.origin[2] += 0.013;
    s.display.slices = vec![slice];
    let mut a = murmel_engine::Arrows::new("velocity");
    a.length = murmel_engine::glyph::Length::Equal;
    s.display.arrows = Some(a);
    s.redraw();
    check_session("field-arrows-equal", &s);
}

/// Stage 3 vector arrows on the surface (on request), coloured by the
/// field on the colour bar: one arrow per cube of a 12-across grid on
/// the duct's faces, over the speed-coloured mesh. Thinning that keeps
/// every face, arrows on hidden sides, or a lost field colour move
/// pixels here; the slice picture has neither.
#[test]
fn field_arrows_on_the_surface() {
    let mut s = field_session("speed", murmel_mesh::Component::Magnitude);
    let mut a = murmel_engine::Arrows::new("velocity");
    a.density = 12;
    a.surface = true;
    a.length = murmel_engine::glyph::Length::Magnitude;
    a.color = murmel_engine::glyph::ArrowColor::Field;
    s.display.arrows = Some(a);
    s.redraw();
    check_session("field-arrows-surface", &s);
}

/// Stage 4 streamlines (decided 2026-11-24: thin lines by default,
/// traced both ways, coloured by their own field with their own colour
/// bar): 24 seeds on the default line across the duct near its inlet,
/// coloured by |velocity| over the mesh drawn as its faint outline, with
/// the exported picture's legend and the streamlines' bar beside it. A
/// trace that stops early, leaves the duct, loses its colours or its
/// depth test, or a bar laid over the legend moves pixels here.
#[test]
fn field_streamlines_lines() {
    let mut s = field_session("pressure", murmel_mesh::Component::Magnitude);
    s.display.color_by = ColorBy::Solid;
    let mesh = s.mesh.as_ref().unwrap().mesh.clone();
    let mut st = murmel_engine::Stream::new(
        "velocity",
        murmel_engine::Seed::default_for("line", &mesh).unwrap(),
    );
    st.count = 24;
    s.display.streams = vec![st];
    s.redraw();
    let mut shot = render_session(&s, 480, 320).unwrap();
    let legend = murmel_engine::Legend::of(&s);
    let streams: Vec<_> = murmel_engine::Legend::own_bars(&s)
        .into_iter()
        .map(|(_, l)| l)
        .collect();
    assert_eq!(streams.len(), 1, "one bar of its own");
    let i18n = murmel_engine::i18n::I18n::english().unwrap();
    overlay::draw(
        &mut shot.rgba,
        480,
        320,
        &Overlays {
            legend: legend.as_ref(),
            own_bars: &streams,
            triad: None,
            caption: None,
            texts: &[],
            place: Placement::default(),
            logo: None,
            watermark: None,
            i18n: &i18n,
            tokens: &s.tokens,
            dark: true,
            scale: 1.0,
        },
    )
    .unwrap();
    check_shot("field-streamlines-lines", &shot);
}

/// Stage 4 streamlines as shaded tubes with arrowheads (on request), in
/// their solid colour token, from a ball of 12 seeds in the middle of the
/// duct, inside the mesh's faint outline: tubes that twist (frames by
/// double reflection), turn inside out, lose their heads or take the
/// field's colours instead of the token move pixels here.
#[test]
fn field_streamlines_tubes() {
    let mut s = field_session("pressure", murmel_mesh::Component::Magnitude);
    let mesh = s.mesh.as_ref().unwrap().mesh.clone();
    let mut st = murmel_engine::Stream::new(
        "velocity",
        murmel_engine::Seed::default_for("sphere", &mesh).unwrap(),
    );
    st.count = 12;
    st.look = murmel_engine::Look::Tubes;
    st.radius = Some(0.015 * mesh.bounds().radius());
    st.arrowheads = true;
    st.color = None;
    s.display.streams = vec![st];
    s.redraw();
    check_session("field-streamlines-tubes", &s);
}

/// On the ride along the first of 12 tubes through the duct, `object` in
/// front of the view.
fn on_a_ride(object: murmel_engine::rider::Rider) -> Session {
    let mut s = field_session("pressure", murmel_mesh::Component::Magnitude);
    let mesh = s.mesh.as_ref().unwrap().mesh.clone();
    let mut st = murmel_engine::Stream::new(
        "velocity",
        murmel_engine::Seed::default_for("sphere", &mesh).unwrap(),
    );
    st.count = 12;
    st.look = murmel_engine::Look::Tubes;
    st.radius = Some(0.015 * mesh.bounds().radius());
    st.arrowheads = true;
    st.color = None;
    s.display.streams = vec![st];
    s.redraw();
    s.display.geometry.look = murmel_engine::MeshLook::Faces;
    s.display.ride = Some(murmel_engine::ride::Ride {
        track: murmel_engine::ride::Track::Line { stream: 1, line: 1 },
        how: Default::default(),
        stops: Vec::new(),
        object,
        value: None,
    });
    s.redraw();
    let way = s.ride_start().unwrap();
    if let Some(r) = &mut s.riding {
        r.time = 0.4 * way.timeline.total;
    }
    s.ride_look(&way);
    s
}

/// The view of a ride along a streamline: inside the duct, looking down
/// it from behind, the line ridden left out and the other lines as thin
/// tubes. Breaks if the ridden line fills the middle of the view, the
/// tubes keep the width they have from outside, or the camera leaves the
/// duct; the tests without a picture see none of the drawing.
#[test]
fn ride_along_a_streamline() {
    let s = on_a_ride(murmel_engine::rider::Rider {
        shown: false,
        ..Default::default()
    });
    check_session("ride-along-a-streamline", &s);
}

/// The jet in front of the ride: nose ahead, right side up, lit in its own
/// metal, whole although a cutout takes the geometry and the results away
/// all round it. Breaks if the object's matrix or its normals are wrong,
/// if a cut reaches it or its material is taken from the items' table; the
/// picture without it above sees none of that.
#[test]
fn ride_behind_the_jet() {
    let mut s = on_a_ride(Default::default());
    let at = s.rider_drawn().unwrap().at;
    let size = 0.1 * s.mesh.as_ref().unwrap().mesh.bounds().radius();
    s.display.cutouts = vec![murmel_engine::cutout::Cutout {
        targets: murmel_engine::targets::Targets::All,
        ..murmel_engine::cutout::Cutout::new(murmel_engine::cutout::Shape::Sphere, at, [size; 3])
    }];
    s.look.environment = murmel_engine::look::Environment::Studio;
    s.redraw();
    check_session("ride-behind-the-jet", &s);
}

/// Spray parcels (D268): 300 parcels of a jet that enters the duct from
/// its upper wall and bends downstream, as shaded spheres sized by their
/// diameter and coloured by it on inferno with a colour bar of their
/// own, inside the mesh's faint outline. A sphere turned inside out, a
/// wrong size or colour, a parcel outside the duct or a lost bar moves
/// pixels here.
#[test]
fn spray_parcels_by_diameter() {
    let mut s = field_session("pressure", murmel_mesh::Component::Magnitude);
    s.display.color_by = ColorBy::Solid;
    let b = s.mesh.as_ref().unwrap().mesh.bounds();
    let at = |t: [f64; 3]| [0, 1, 2].map(|k| b.min[k] + t[k] * (b.max[k] - b.min[k]));
    // A jet from (0.1, 0.95) bending along x, spread by a fixed pattern
    // (the golden ratio's fractions), diameters 20 to 200 µm.
    let n = 300;
    let mut points = Vec::with_capacity(n);
    let mut diameter = Vec::with_capacity(n);
    for i in 0..n {
        let u = i as f64 / n as f64;
        let f = |k: f64| (k * 0.618_033_988_749_895 * (i + 1) as f64).fract();
        let x = 0.08 + 0.85 * u;
        let y = 0.95 - 0.75 * (1.0 - (-4.0 * u).exp()) + 0.12 * (f(1.0) - 0.5);
        let z = 0.5 + 0.6 * (f(2.0) - 0.5);
        points.push(at([x, y, z]));
        diameter.push(20e-6 + 180e-6 * f(3.0));
    }
    let p = murmel_mesh::Parcels {
        points,
        fields: vec![murmel_mesh::Field {
            name: "diameter".into(),
            unit: Some("m".into()),
            location: murmel_mesh::Location::Point,
            components: 1,
            values: diameter,
        }],
        ..Default::default()
    };
    let mut v = murmel_engine::parcel::ParcelView::new("parcels.vtkhdf".into());
    v.color = murmel_engine::parcel::ParcelView::default_color(&p);
    v.size = murmel_engine::parcel::Size::Diameter;
    v.scale = 3.0;
    v.map = Some("inferno".into());
    s.display.parcels = Some(v);
    s.display.parcel_data = Some(std::sync::Arc::new(p));
    s.redraw();
    assert_eq!(s.mesh.as_ref().unwrap().surface.parcels, n);
    let mut shot = render_session(&s, 480, 320).unwrap();
    let bars: Vec<_> = murmel_engine::Legend::own_bars(&s)
        .into_iter()
        .map(|(_, l)| l)
        .collect();
    assert_eq!(bars.len(), 1, "one bar of their own");
    let i18n = murmel_engine::i18n::I18n::english().unwrap();
    overlay::draw(
        &mut shot.rgba,
        480,
        320,
        &Overlays {
            legend: None,
            own_bars: &bars,
            triad: None,
            caption: None,
            texts: &[],
            place: Placement::default(),
            logo: None,
            watermark: None,
            i18n: &i18n,
            tokens: &s.tokens,
            dark: true,
            scale: 1.0,
        },
    )
    .unwrap();
    check_shot("spray-parcels-by-diameter", &shot);
}

/// Injector devices (FoehnCraft D345, plan stage ID2m): a nozzle in the
/// upper wall of the duct pointing down, drawn as FoehnCraft's
/// devices.vtu holds it: a cylinder of 24 facets with a flat end
/// (triangles, shaded round on the side by the crease angle, sharp at
/// the rim), five hole axes 30 degrees from its axis and the cone of one
/// injector, inside the mesh's faint outline. Facets shaded flat, a soft
/// rim, a lost line or a wrong colour moves pixels here.
#[test]
fn spray_device_nozzle() {
    use murmel_mesh::devices::{DeviceCell, Devices, Part};
    let mut s = field_session("pressure", murmel_mesh::Component::Magnitude);
    s.display.color_by = ColorBy::Solid;
    let b = s.mesh.as_ref().unwrap().mesh.bounds();
    let at = |t: [f64; 3]| [0, 1, 2].map(|k| b.min[k] + t[k] * (b.max[k] - b.min[k]));
    let size = b.radius();
    let tip = at([0.35, 0.8, 0.5]);
    let (r, h) = (0.06 * size, 0.25 * size);
    let ring = |y: f64, k: usize| {
        let a = std::f64::consts::TAU * k as f64 / 24.0;
        [tip[0] + r * a.cos(), y, tip[2] + r * a.sin()]
    };
    let mut points = Vec::new();
    let mut cells = Vec::new();
    let mut add = |pts: &[[f64; 3]], part: Part, hole: i64, points: &mut Vec<[f64; 3]>| {
        let start = points.len();
        points.extend_from_slice(pts);
        cells.push(DeviceCell {
            part,
            device: 0,
            hole,
            injector: if part == Part::Cone { 0 } else { -1 },
            points: start..points.len(),
        });
    };
    for k in 0..24 {
        let (a, b2) = (ring(tip[1], k), ring(tip[1], k + 1));
        let (c, d) = (ring(tip[1] + h, k), ring(tip[1] + h, k + 1));
        // The side, facing out; the end, facing down (-y).
        add(&[a, c, b2], Part::Surface, -1, &mut points);
        add(&[b2, c, d], Part::Surface, -1, &mut points);
        add(&[tip, a, b2], Part::Surface, -1, &mut points);
    }
    let len = 0.3 * size;
    let polar = 30f64.to_radians();
    let mut axis_end = tip;
    for k in 0..5 {
        let a = std::f64::consts::TAU * (k as f64 + 0.3) / 5.0;
        let n = [polar.sin() * a.cos(), -polar.cos(), polar.sin() * a.sin()];
        let e = [0, 1, 2].map(|i| tip[i] + 0.5 * r * [a.cos(), 0.0, a.sin()][i]);
        let end = [0, 1, 2].map(|i| e[i] + len * n[i]);
        if k == 0 {
            axis_end = end;
        }
        add(&[e, end], Part::Axis, k, &mut points);
    }
    let cone: Vec<[f64; 3]> = (0..=36)
        .map(|k| {
            let a = std::f64::consts::TAU * k as f64 / 36.0;
            [
                axis_end[0] + 0.05 * size * a.cos(),
                axis_end[1],
                axis_end[2] + 0.05 * size * a.sin(),
            ]
        })
        .collect();
    add(&cone, Part::Cone, 0, &mut points);
    let d = Devices {
        points,
        cells,
        ..Default::default()
    };
    s.display.devices = Some(murmel_engine::device::DeviceView::new("devices.vtu".into()));
    s.display.device_data = Some(std::sync::Arc::new(d));
    s.redraw();
    let sf = &s.mesh.as_ref().unwrap().surface;
    assert_eq!(sf.device_triangles, 72);
    assert_eq!(sf.device_segments, 5 + 36);
    check_session("spray-device-nozzle", &s);
}

/// Export (the maintainer's cards of 2026-11-24, "same look as on
/// screen"): the channel coloured by patch at 1.5 times a 320 x 213
/// viewport, edges 1.5 pixels wide, with the patch legend top left and
/// the axis triad bottom left drawn over it at 1.5 times the window's size.
/// A change to the wide-line shader, the overlay layout, its font or its
/// tokens moves pixels here and in no other test (the window paints its
/// legend with egui).
#[test]
fn export_scaled_with_legend_and_triad() {
    let mut s = session(StandardView::ISO);
    s.display.color_by = ColorBy::Patch;
    s.redraw();
    let mut shot = render_session_with(
        &s,
        &Shoot {
            width: 480,
            height: 320,
            transparent: false,
            line_width: 1.5,
            backdrop: None,
            tile: None,
            trace: None,
        },
    )
    .unwrap();
    let legend = murmel_engine::Legend::of(&s).unwrap();
    let i18n = murmel_engine::i18n::I18n::english().unwrap();
    overlay::draw(
        &mut shot.rgba,
        480,
        320,
        &Overlays {
            legend: Some(&legend),
            own_bars: &[],
            triad: Some(&s.camera),
            caption: None,
            texts: &[],
            place: Placement::default(),
            logo: None,
            watermark: None,
            i18n: &i18n,
            tokens: &s.tokens,
            dark: true,
            scale: 1.5,
        },
    )
    .unwrap();
    check_shot("channel-export-scaled", &shot);
}

/// Invariant: a transparent export has alpha 0 where nothing is drawn,
/// 255 on the faces, and its anti-aliased silhouette keeps the faces'
/// colour (divided by alpha in linear light, not darkened towards the
/// black it was cleared to). Breaks when the background is drawn anyway or
/// the edge pixels stay premultiplied; the reference images are opaque.
#[test]
fn transparent_background() {
    let mut s = session(StandardView::ISO);
    s.display.render_mode = RenderMode::Shaded;
    s.redraw();
    let shot = render_session_with(
        &s,
        &Shoot {
            width: 240,
            height: 160,
            transparent: true,
            line_width: 1.0,
            backdrop: None,
            tile: None,
            trace: None,
        },
    )
    .unwrap();
    let px = |x: u32, y: u32| {
        let i = 4 * (y * 240 + x) as usize;
        [
            shot.rgba[i],
            shot.rgba[i + 1],
            shot.rgba[i + 2],
            shot.rgba[i + 3],
        ]
    };
    assert_eq!(px(0, 0)[3], 0);
    assert_eq!(px(239, 159)[3], 0);
    assert_eq!(px(120, 80)[3], 255);
    let edge: Vec<[u8; 4]> = shot
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .copied()
        .filter(|p| p[3] > 32 && p[3] < 224)
        .collect();
    assert!(!edge.is_empty(), "no anti-aliased silhouette");
    let lum = |p: &[u8; 4]| p[0] as u32 + p[1] as u32 + p[2] as u32;
    let darkest_face = shot
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[3] == 255)
        .map(lum)
        .min()
        .unwrap();
    let dark_edges = edge.iter().filter(|p| lum(p) + 24 < darkest_face).count();
    assert!(
        dark_edges * 10 < edge.len(),
        "{dark_edges} of {} edge pixels darker than every face",
        edge.len()
    );
}

/// Invariant: lines two pixels wide cover clearly more of the picture
/// (summed alpha) than one-pixel lines, and the feature edges are still
/// drawn: the quads of
/// `vs_wide` widen every segment. Breaks when the width uniform or the
/// instance layout is wrong (lines vanish or stay thin).
#[test]
fn wide_lines_are_wider() {
    let mut s = session(StandardView::ISO);
    s.display.render_mode = RenderMode::FeatureEdges;
    s.redraw();
    let shoot = |w: f32| {
        render_session_with(
            &s,
            &Shoot {
                width: 240,
                height: 160,
                transparent: true,
                line_width: w,
                backdrop: None,
                tile: None,
                trace: None,
            },
        )
        .unwrap()
    };
    let covered = |shot: &murmel_render::Shot| {
        shot.rgba
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| p[3] > 0)
            .count()
    };
    let (thin, wide) = (covered(&shoot(1.0)), covered(&shoot(2.0)));
    assert!(thin > 300, "the edges are missing: {thin}");
    assert!(wide as f64 > 1.5 * thin as f64, "thin {thin}, wide {wide}");
}

/// The clip preview (the window's clip drag) cuts on the GPU: a flat
/// plane moved from near the far end to the middle, before its exact cut
/// is built, looks from the front (the plane seen edge-on) like the exact
/// cut at the middle, and unlike the cut it left. Breaks when the shader
/// ignores the preview planes, puts them in the wrong place or cuts the
/// wrong side away.
#[test]
fn clip_preview_cuts_on_the_gpu() {
    let at = |s: &Session, f: f64| {
        let b = s.mesh.as_ref().unwrap().mesh.bounds();
        let c = b.center();
        Clip {
            targets: Default::default(),
            origin: [b.min[0] + f * (b.max[0] - b.min[0]), c[1], c[2]],
            normal: [1.0, 0.0, 0.0],
            mode: ClipMode::Flat,
            enabled: true,
        }
    };
    let mut exact = session(StandardView::FRONT);
    exact.display.clips = vec![at(&exact, 0.5)];
    exact.redraw();
    let mut moving = session(StandardView::FRONT);
    moving.display.clips = vec![at(&moving, 0.9)];
    moving.redraw();
    moving.defer_clips = true;
    moving.preview_grids_wait = true;
    moving.display.clips = vec![at(&moving, 0.5)];
    moving.redraw();
    assert!(moving.preview.is_some());
    let want = render_session(&exact, 480, 320).unwrap();
    let preview = render_session(&moving, 480, 320).unwrap();
    let share = diff_share(&preview.rgba, &want.rgba, 24);
    assert!(share < 0.01, "{:.2} % of pixels differ", 100.0 * share);
    moving.preview = None;
    let left = render_session(&moving, 480, 320).unwrap();
    assert!(diff_share(&left.rgba, &want.rgba, 24) > 0.05);
}

/// The live cut of a clip drag (the maintainer's card of 2026-11-25): a
/// crinkle plane moved from near the far end to the middle, drawn as the
/// surface cut on the GPU with the thin layer of the cells it crosses
/// over it, looks from an oblique view like the exact crinkle cut, cell
/// for cell; without the layer (the cut seen hollow) it does not. Breaks
/// when the layer is not drawn, the planes cut it, or it sits elsewhere.
#[test]
fn clip_drag_draws_the_exact_cut_live() {
    let at = |s: &Session, f: f64| {
        let b = s.mesh.as_ref().unwrap().mesh.bounds();
        let c = b.center();
        let n = [0.8f64, 0.0, 0.6];
        Clip {
            targets: Default::default(),
            origin: [b.min[0] + f * (b.max[0] - b.min[0]), c[1], c[2]],
            normal: n,
            mode: ClipMode::Crinkle,
            enabled: true,
        }
    };
    let mut exact = session(StandardView::ISO);
    exact.display.clips = vec![at(&exact, 0.5)];
    exact.redraw();
    let drag = || {
        let mut s = session(StandardView::ISO);
        s.display.clips = vec![at(&s, 0.9)];
        s.redraw();
        s.defer_clips = true;
        s.display.clips = vec![at(&s, 0.5)];
        s.redraw();
        s
    };
    let want = render_session(&exact, 480, 320).unwrap();
    // Before the first layer: the cut seen hollow.
    let hollow = drag();
    assert!(hollow.drawn().unwrap().layer.is_none());
    let shot = render_session(&hollow, 480, 320).unwrap();
    assert!(diff_share(&shot.rgba, &want.rgba, 24) > 0.02);
    // The layer comes long before the exact cut (built once the plane
    // rests for 120 ms).
    let mut moving = drag();
    let start = std::time::Instant::now();
    while moving.drawn().unwrap().layer.is_none() {
        assert!(start.elapsed().as_secs() < 60, "no layer");
        moving.poll_surface();
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert!(moving.preview.is_some());
    let live = render_session(&moving, 480, 320).unwrap();
    let share = diff_share(&live.rgba, &want.rgba, 24);
    assert!(share < 0.01, "{:.2} % of pixels differ", 100.0 * share);
}

/// The slice preview (the window's slice drag) draws the moving slice
/// from the field's grid on the GPU: a slice through the channel moved
/// from near one end to the middle, before its exact faces are built,
/// looks like the exact slice at the middle (the speed, wall to core) in
/// flat and in smooth colours, and unlike the surface with the slice where it was. Breaks
/// when the shader reads the wrong grid cell or value, leaves the old
/// slice in, or draws the plane outside the mesh.
#[test]
fn slice_preview_draws_from_the_grid() {
    for mode in [
        murmel_engine::FieldMode::Flat,
        murmel_engine::FieldMode::Smooth,
    ] {
        let make = |f: f64| {
            let mut s = field_session("velocity", murmel_mesh::Component::Magnitude);
            s.display.render_mode = RenderMode::Shaded;
            s.display.field_styles.insert(
                "velocity".into(),
                murmel_engine::FieldStyle {
                    mode,
                    ..Default::default()
                },
            );
            let b = s.mesh.as_ref().unwrap().mesh.bounds();
            let c = b.center();
            let at = [b.min[0] + f * (b.max[0] - b.min[0]), c[1], c[2]];
            s.display
                .slices
                .push(murmel_engine::Slice::new(at, [1.0, 0.0, 0.0]));
            s.redraw();
            s
        };
        let exact = make(0.5);
        let mut moving = make(0.9);
        moving.defer_clips = true;
        moving.preview_grids_wait = true;
        let b = moving.mesh.as_ref().unwrap().mesh.bounds();
        moving.display.slices[0].origin[0] = b.min[0] + 0.5 * (b.max[0] - b.min[0]);
        moving.redraw();
        assert!(moving.extras_preview.is_some());
        let want = render_session(&exact, 480, 320).unwrap();
        let preview = render_session(&moving, 480, 320).unwrap();
        let out = root().join("target/render-test");
        std::fs::create_dir_all(&out).unwrap();
        let name = format!("slice-preview-{mode:?}").to_lowercase();
        write_png(&out.join(format!("{name}.png")), 480, 320, &preview.rgba).unwrap();
        write_png(&out.join(format!("{name}-exact.png")), 480, 320, &want.rgba).unwrap();
        let share = diff_share(&preview.rgba, &want.rgba, 24);
        // Smooth colours mix the cells' and nodes' values otherwise than
        // the exact slice's tetrahedra do.
        assert!(
            share < 0.04,
            "{mode:?}: {:.2} % of pixels differ",
            100.0 * share
        );
        moving.extras_preview = None;
        let left = render_session(&moving, 480, 320).unwrap();
        assert!(diff_share(&left.rgba, &want.rgba, 24) > 0.02);
    }
}

/// The iso preview (a new iso value in the window) ray casts the
/// iso-surface through its field's grid on the GPU: the speed's
/// iso-surface moved from one value to another, before its exact faces
/// are built, looks like the exact surface at the new value, solid and
/// coloured by the pressure shown, and unlike the surface at the old
/// value. Breaks when the rays start or stop in the wrong place, the
/// level is on another scale than the grid, the depth is wrong (the mesh
/// would hide it or it would hide the mesh) or the old surface stays.
#[test]
fn iso_preview_ray_casts_the_grid() {
    for color in [
        murmel_engine::IsoColor::Solid,
        murmel_engine::IsoColor::Field,
    ] {
        let make = |f: f64| {
            let mut s = field_session("pressure", murmel_mesh::Component::Magnitude);
            s.display.render_mode = RenderMode::Shaded;
            let speed = murmel_engine::FieldChoice {
                name: "velocity".into(),
                component: murmel_mesh::Component::Magnitude,
            };
            let (lo, hi) = s
                .fields()
                .unwrap()
                .values_cached(&s.mesh.as_ref().unwrap().mesh, &speed)
                .unwrap()
                .range
                .unwrap();
            s.display.isos.push(murmel_engine::Iso {
                field: speed,
                value: lo + f * (hi - lo),
                enabled: true,
                color,
            });
            s.redraw();
            (s, lo, hi)
        };
        let (exact, lo, hi) = make(0.5);
        let (mut moving, _, _) = make(0.8);
        moving.defer_clips = true;
        moving.preview_grids_wait = true;
        moving.display.isos[0].value = lo + 0.5 * (hi - lo);
        moving.redraw();
        assert!(moving.iso_drawn().is_some());
        let want = render_session(&exact, 480, 320).unwrap();
        let preview = render_session(&moving, 480, 320).unwrap();
        let out = root().join("target/render-test");
        std::fs::create_dir_all(&out).unwrap();
        let name = format!("iso-preview-{color:?}").to_lowercase();
        write_png(&out.join(format!("{name}.png")), 480, 320, &preview.rgba).unwrap();
        write_png(&out.join(format!("{name}-exact.png")), 480, 320, &want.rgba).unwrap();
        moving.extras_preview = None;
        let left = render_session(&moving, 480, 320).unwrap();
        // On this coarse mesh the grid's values between cells and nodes
        // differ from the exact surface's tetrahedra: the preview is
        // nearer the new surface than the old surface is, by far.
        let share = diff_share(&preview.rgba, &want.rgba, 24);
        let old = diff_share(&left.rgba, &want.rgba, 24);
        assert!(
            share < 0.1 && share < 0.4 * old,
            "{color:?}: {:.2} % of pixels differ ({:.2} % for the old value)",
            100.0 * share,
            100.0 * old
        );
    }
}

/// Colour by category and the exploded view (KoflCraft's block meshes):
/// the tetrahedron of four hexahedral blocks, each block in its own
/// patch-palette colour by `BlockId` and moved out from the centre, its
/// faces to the other blocks drawn, so four closed pieces show apart.
/// A lost shift, an open piece or a wrong category colour moves pixels
/// here and nowhere else.
#[test]
fn blocks_exploded_by_category() {
    let mut s = Session::new(Tokens::builtin().unwrap());
    s.viewport = [480.0, 320.0];
    s.open(&root().join("test-fixtures/blocks/tetrahedron.vtu"))
        .unwrap();
    s.display.color_by = ColorBy::Category;
    s.display.category = Some("BlockId".into());
    s.display.explode = Some(murmel_engine::display::Explode {
        factor: 0.5,
        field: Some("BlockId".into()),
    });
    s.camera.set_standard(StandardView::ISO);
    s.redraw();
    s.fit();
    check_session("blocks-exploded", &s);
}

/// The analytic oblique shock of test-fixtures/vtkhdf/shock_fields.vtkhdf
/// seen from above (its 2-D plane), shaded without edges, with the
/// schlieren image `look` made across the plane.
fn shock_session(look: murmel_engine::schlieren::Look) -> Session {
    let mut s = Session::new(Tokens::builtin().unwrap());
    s.config_dir = None;
    s.viewport = [480.0, 320.0];
    s.open(&root().join("test-fixtures/vtkhdf/shock_fields.vtkhdf"))
        .unwrap();
    s.camera.set_standard(StandardView::TOP);
    s.fit();
    s.display.render_mode = RenderMode::Shaded;
    let mut image = s.start_schlieren();
    image.look = look;
    image.angle = 90.0;
    s.set_schlieren(image, true).unwrap();
    s
}

/// The schlieren image of the maintainer's cards of 2026-12-09, card 3:
/// the exponential look (Quirk and Karni) draws the shock black on white
/// and the hot bubble behind it in soft grey, the calm inflow white. A
/// gradient taken along the light, a wrong scale or the grey map reversed
/// moves pixels here.
#[test]
fn field_schlieren_exponential() {
    use murmel_engine::schlieren::Look;
    check_session(
        "field-schlieren-exponential",
        &shock_session(Look::Exponential),
    );
}

/// Card 3, the knife edge at 90° (the gradient along the image's up): the
/// shock, where the density falls upward, is dark on grey; the bubble is
/// light below its centre and dark above. A knife edge on the wrong axis
/// or with the wrong sign moves pixels here.
#[test]
fn field_schlieren_knife_edge() {
    use murmel_engine::schlieren::Look;
    check_session(
        "field-schlieren-knife-edge",
        &shock_session(Look::KnifeEdge),
    );
}

/// Card 3, the shadowgraph: a dark line before the shock and a bright one
/// behind it, a ring about the bubble. The Laplacian taken with the light's
/// part, or its sign flipped, moves pixels here.
#[test]
fn field_schlieren_shadowgraph() {
    use murmel_engine::schlieren::Look;
    check_session(
        "field-schlieren-shadowgraph",
        &shock_session(Look::Shadowgraph),
    );
}

/// Card 3, colour schlieren with its legend: the shock magenta (the
/// gradient points down-right in the image), the bubble a ring of every
/// hue, dark grey where the flow is even; the colour wheel in the corner.
/// The per-vertex hues lost (the grey ramp instead), the wheel turned or
/// the hue of a direction changed moves pixels here.
#[test]
fn field_schlieren_colour_with_wheel() {
    use murmel_engine::schlieren::Look;
    let s = shock_session(Look::Colour);
    let mut shot = render_session_with(&s, &Shoot::new(480, 320)).unwrap();
    let legend = murmel_engine::Legend::of(&s).unwrap();
    let i18n = murmel_engine::i18n::I18n::english().unwrap();
    overlay::draw(
        &mut shot.rgba,
        480,
        320,
        &Overlays {
            legend: Some(&legend),
            own_bars: &[],
            triad: None,
            caption: None,
            texts: &[],
            place: Placement::default(),
            logo: None,
            watermark: None,
            i18n: &i18n,
            tokens: &s.tokens,
            dark: true,
            scale: 1.0,
        },
    )
    .unwrap();
    check_shot("field-schlieren-colour", &shot);
}

/// Card 1, stage 1 on a 3-D result: colour schlieren of the channel's
/// speed (a field named as the source) on a slice along the duct, the
/// light along the view: the duct's profile turns the hue from the walls
/// to the core. Slices that lose the image's hues, or take them from
/// another field, move pixels here.
#[test]
fn field_schlieren_on_a_slice() {
    use murmel_engine::schlieren::Look;
    let mut s = field_session("pressure", murmel_mesh::Component::Magnitude);
    let b = s.mesh.as_ref().unwrap().mesh.bounds();
    let mut slice = murmel_engine::Slice::new(b.center(), [0.0, 0.0, 1.0]);
    slice.enabled = true;
    s.display.slices = vec![slice];
    let mut image = s.start_schlieren();
    image.look = Look::Colour;
    image.source = Some("speed".into());
    image.line_of_sight = false;
    s.set_schlieren(image, true).unwrap();
    check_session("field-schlieren-slice", &s);
}

/// The blast wave about a cube of test-fixtures/vtkhdf/blast_fields.vtkhdf
/// seen along -z through its windows, with the schlieren image `look`
/// along the line of sight (stage 2, cards 6 and 7): the exact image,
/// summed cell by cell.
fn blast_session(look: murmel_engine::schlieren::Look) -> Session {
    let mut s = Session::new(Tokens::builtin().unwrap());
    s.config_dir = None;
    s.viewport = [480.0, 320.0];
    s.open(&root().join("test-fixtures/vtkhdf/blast_fields.vtkhdf"))
        .unwrap();
    s.camera.set_standard(StandardView::TOP);
    s.fit();
    let mut image = s.start_schlieren();
    assert!(
        image.line_of_sight,
        "a 3-D result starts along the line of sight"
    );
    image.look = look;
    s.set_schlieren(image, true).unwrap();
    s
}

/// Stage 2, the exponential look along the line of sight: the shell of
/// the blast wave a dark ring, darkest at its rim where the light grazes
/// it longest; the cube a black square in its middle; the light wake a
/// grey band to the right; the windows (walls the light passes) do not
/// block it, and the view turned orthographic. A face's sign or depth
/// wrong, the windows taken for bodies, or the body lost moves pixels
/// here; no other picture integrates through a volume.
#[test]
fn field_schlieren_line_of_sight() {
    use murmel_engine::schlieren::Look;
    let s = blast_session(Look::Exponential);
    assert_eq!(
        s.camera.projection,
        murmel_engine::camera::Projection::Orthographic
    );
    check_session("field-schlieren-sight", &s);
}

/// Stage 2, the shadowgraph along the line of sight: the shell's rim a
/// bright ring with a dark one inside it, the wake's edges two lines.
/// The Laplacian across the light taken with the light's own part, or its
/// sign flipped, moves pixels here.
#[test]
fn field_schlieren_line_of_sight_shadowgraph() {
    use murmel_engine::schlieren::Look;
    check_session(
        "field-schlieren-sight-shadowgraph",
        &blast_session(Look::Shadowgraph),
    );
}

/// Card 6: the GPU preview through the grid agrees with the exact image
/// it stands in for: the two pictures of the blast wave seen from the
/// iso view, drawn by the same renderer, differ in under 3 % of the
/// pixels (0.4 % when made; the preview's cells are constant, the exact
/// image's linear). A preview marched with the image's up turned
/// differs in 30 %, one drawn to three times the scale in 12 %.
#[test]
fn line_of_sight_preview_matches_the_exact_image() {
    use murmel_engine::schlieren::Look;
    let mut s = blast_session(Look::Exponential);
    s.camera.set_standard(StandardView::ISO);
    s.fit();
    s.redraw();
    let exact = render_session(&s, 240, 160).unwrap();
    let grid = s.sight_grid_now().unwrap();
    let mut d = s.sight_exact([240, 160]).unwrap();
    d.image = None;
    d.grid = Some(grid);
    let preview = murmel_render::render_sight(&s, &d, 240, 160).unwrap();
    let share = diff_share(&exact.rgba, &preview.rgba, 24);
    assert!(share < 0.03, "{share} of the pixels differ");
}

/// Problem zones (the maintainer's cards of 2026-12-11): the slotted box
/// kofl proposed at cell size 2 shows, as soon as it is open and seen
/// from the top, its thin gap capped as a preview: the cap in teal where
/// the slot opens, the slot's walls as grey ghost lines over it, and the
/// chamfer's narrow face in yellow, poor cells likely, over the solid
/// green mesh with its kept and relaxed lines. A cap drawn from
/// the wrong triangles, the slot's facets left visible under the cap, a
/// ghost that stops drawing, or a zone painted in the wrong colour moves
/// pixels here, and so do zones that wait for a later redraw; the tool
/// tests check the numbers, not the picture.
#[test]
fn surface_problem_zones_with_a_cap_preview() {
    let mut s = Session::new(Tokens::builtin().unwrap());
    s.viewport = [480.0, 320.0];
    s.open(&root().join("test-fixtures/surface/slotted-chamfered-box-proposed.vtkhdf"))
        .unwrap();
    assert!(
        s.display.zones.paint.is_some(),
        "the zones are painted on open"
    );
    s.camera.set_standard(StandardView::TOP);
    s.fit();
    check_session("surface-problem-zones", &s);
}

/// The outline of an item of the Heal step (PM-17): the rim of the box
/// without its top, thick in the selection colour, framed by `heal_go`. An outline that is not drawn after the
/// jump, that keeps the model's triangles in place of the rim, or a frame
/// that misses the item moves pixels here; the engine's test counts the
/// lines, not the picture.
#[test]
fn surface_heal_item_outlined() {
    let mut s = Session::new(Tokens::builtin().unwrap());
    s.viewport = [480.0, 320.0];
    s.open(&root().join("test-fixtures/stl/box-open.stl"))
        .unwrap();
    s.camera.set_standard(StandardView::ISO);
    s.heal_go(1).unwrap();
    check_session("surface-heal-item", &s);
}

/// The slice that shows what the solver takes as solid (PM-22), through
/// the box without its top: once as solid and open with the mouth of the
/// hole in the colour of doubt, once as the distance with its contour
/// lines, the box see-through around it. A slice hidden by the model, a
/// wall that is not drawn across the hole, or contours in the wrong place
/// move pixels here; the engine's tests check the areas, not the picture.
#[test]
fn surface_solid_slice() {
    use murmel_engine::solid::Show;
    let mut s = Session::new(Tokens::builtin().unwrap());
    s.viewport = [480.0, 320.0];
    s.open(&root().join("test-fixtures/stl/box-open.stl"))
        .unwrap();
    s.camera.set_standard(StandardView::FRONT);
    s.solid_set(1, None, Show::Inside).unwrap();
    s.fit();
    check_session("surface-solid-inside", &s);
    s.solid_set(1, None, Show::Distance).unwrap();
    s.camera.set_standard(StandardView::ISO);
    s.fit();
    check_session("surface-solid-distance", &s);
}

/// A porous structure's starter shown alone (no mesh), framed in the
/// iso view, changed by `change` (porous.set's fields).
fn porous_session(family: &str, change: serde_json::Value) -> Session {
    let mut s = Session::new(Tokens::builtin().unwrap());
    s.viewport = [480.0, 320.0];
    let mut p = murmel_engine::porous::Porous::starter(family).unwrap();
    p.apply(&serde_json::from_value(change).unwrap()).unwrap();
    s.porous = Some(p);
    s.camera.set_standard(StandardView::ISO);
    s.fit();
    s
}

/// Keep rule: the invariant is the picture of the porous preview, a
/// gyroid sheet of 2 × 2 × 2 cells ray cast through KoflCraft's field
/// with nothing else open: its walls, the box's caps where the walls meet
/// it, the shading and the ambient occlusion. A change of the generated
/// WGSL, of `porous.wgsl` (steps, bisection, caps, normals) or of the
/// porous token moves pixels here and nowhere else; the engine's tests
/// see only numbers.
#[test]
fn porous_gyroid_sheet_alone() {
    check_session(
        "porous_gyroid_sheet_alone",
        &porous_session("tpms", serde_json::json!({})),
    );
}

/// Keep rule: the invariant is the picture of a honeycomb preview
/// turned by its frame (hexagonal channels with fillets along the
/// lattice z axis, the lattice turned 20 degrees about z, seen in the iso
/// view): the honeycomb half of the library, the box's caps over the
/// channels and the frame's rotation of the ray. A slip in the folding
/// of the cell or in the frame's rows shows here; the gyroid test does
/// not reach the honeycomb code, nor a frame other than the identity.
#[test]
fn porous_hexagon_honeycomb_turned() {
    let mut s = porous_session(
        "honeycomb",
        serde_json::json!({"shape": "hexagon", "fillet": 0.1}),
    );
    let p = s.porous.as_mut().unwrap();
    let text = p.text().unwrap().replace(
        "[zone.generator]",
        "[zone.frame]\nrotate = { axis = [0.0, 0.0, 1.0], angle_deg = 20.0 }\n\n[zone.generator]",
    );
    *p = murmel_engine::porous::Porous::from_text(&text, None).unwrap();
    p.apply(&serde_json::from_value(serde_json::json!({"cells": [4, 3, 2]})).unwrap())
        .unwrap();
    s.fit();
    check_session("porous_hexagon_honeycomb_turned", &s);
}

/// Keep rule: the invariant is the picture of a graded structure: walls
/// that thicken along x, cells that shrink round a point (solved phases,
/// so the texture is read), turning into Schwarz P towards the top. The
/// field test compares numbers at points; it does not march rays, so
/// steps too long for the small cells, a cap that ignores the grading or
/// a phase texture bound to the wrong group shows here only.
#[test]
fn porous_graded_walls_cells_and_type() {
    let mut s = porous_session("tpms", serde_json::json!({"cells": [4, 4, 3]}));
    let p = s.porous.as_mut().unwrap();
    let grade = serde_json::json!({
        "thickness": {"x": {"kind": "linear", "over": [0, 20], "from": 0.7, "to": 2.0}},
        "cell": {"formula": "0.6 + 0.6 * smoothstep(0, 18, d_corner)"},
        "blend": {"type": "schwarz_p",
            "weight": {"z": {"kind": "smooth", "over": [6, 13], "from": 0, "to": 1}}},
        "datums": [{"name": "corner", "point": [20, 0, 0]}],
    });
    p.apply(&murmel_engine::porous::Change {
        grade: Some(serde_json::from_value(grade).unwrap()),
        ..Default::default()
    })
    .unwrap();
    s.fit();
    check_session("porous_graded_walls_cells_and_type", &s);
}

/// The solid field of `s`'s structure on the CPU (KoflCraft's
/// `Lattice::solid`) and on the GPU (the code the preview draws) at
/// points spread through the box shown; the largest difference and the
/// smallest period.
fn gpu_and_cpu(s: &Session) -> (f64, f64, usize) {
    let p = s.porous.as_ref().unwrap();
    let d = s.porous_drawn().unwrap();
    let zone = p.zone().unwrap();
    let lattice = p.lattice.as_ref().unwrap();
    let mut points = Vec::new();
    // A lattice of points that never lines up with the cells (steps of
    // irrational fractions of the box).
    let n = 1500;
    for i in 0..n {
        let f = |k: f64| ((i as f64 + 0.5) * k).fract();
        let q = [f(0.618_034), f(0.414_214), f(0.732_051)];
        let local: [f64; 3] =
            std::array::from_fn(|k| d.lo[k] as f64 + q[k] * (d.hi[k] as f64 - d.lo[k] as f64));
        points.push(zone.frame.to_world(local));
    }
    let drawn: Vec<[f32; 3]> = points
        .iter()
        .map(|p| std::array::from_fn(|k| (p[k] - d.shift[k] as f64) as f32))
        .collect();
    let gpu = murmel_render::porous::field_on_gpu(&d, &drawn).unwrap();
    let period = zone
        .generator
        .period()
        .iter()
        .flatten()
        .fold(f64::INFINITY, |a, &b| a.min(b));
    let mut worst = 0.0_f64;
    let mut near = 0;
    for (p, g) in points.iter().zip(&gpu) {
        let c = lattice.solid(zone.frame.to_local(*p), None);
        // Near the walls, where the preview finds them; far from them
        // the TPMS forms' value is only a step size.
        if c.abs() < 0.25 * period {
            near += 1;
            worst = worst.max((c - *g as f64).abs());
        }
    }
    (worst, period, near)
}

/// Keep rule (PS-39): the preview's field is the CPU's. For each of the
/// nine TPMS types in their three forms, a typed formula, and each
/// honeycomb shape in a turned frame, the GPU's value of the generated
/// WGSL at 1500 points matches `Lattice::solid` within a thousandth of
/// the smallest period near the walls. A coefficient changed in the CPU
/// form only, a frame row transposed in the WGSL, or a honeycomb fold
/// that differs shows the preview another surface than KoflCraft meshes;
/// KoflCraft's own tests only parse and validate the WGSL, and the
/// render tests compare pictures with pictures.
#[test]
fn the_preview_field_is_the_cpu_field() {
    let types = [
        "gyroid",
        "schwarz_p",
        "schwarz_d",
        "iwp",
        "neovius",
        "fischer_koch_s",
        "frd",
        "lidinoid",
        "split_p",
    ];
    let mut cases: Vec<(&str, serde_json::Value)> = Vec::new();
    for t in types {
        cases.push(("tpms", serde_json::json!({"type": t})));
        cases.push((
            "tpms",
            serde_json::json!({"type": t, "form": "network", "level": 0.2}),
        ));
        cases.push((
            "tpms",
            serde_json::json!({"type": t, "form": "surface", "cell": [4.0, 5.0, 6.0]}),
        ));
    }
    cases.push((
        "tpms",
        serde_json::json!({"formula": "sin(X)*cos(Y) + 0.5*cos(Z)^3 - 0.1"}),
    ));
    for shape in ["square", "rectangle", "hexagon", "triangle"] {
        cases.push((
            "honeycomb",
            serde_json::json!({"shape": shape, "fillet": 0.05, "cells": [3, 3, 1]}),
        ));
    }
    let tpms_text =
        |s: &Session| format!("{:?}", s.porous.as_ref().unwrap().file.zones[0].generator);
    for (family, change) in cases {
        let mut s = porous_session(family, change.clone());
        // A turned frame and a shift, so the frame's rows and origin
        // count too.
        {
            let p = s.porous.as_mut().unwrap();
            let text = p.text().unwrap().replace(
                "[zone.generator]",
                "[zone.frame]\norigin = [1.5, -2.0, 0.25]\nrotate = { axis = [1.0, 2.0, 3.0], angle_deg = 33.0 }\n\n[zone.generator]",
            );
            *p = murmel_engine::porous::Porous::from_text(&text, None).unwrap();
        }
        let (worst, period, near) = gpu_and_cpu(&s);
        assert!(near > 100, "{change}: only {near} points near the walls");
        assert!(
            worst < 1e-3 * period,
            "{change}: the GPU's field differs by {worst} (period {period}) in {}",
            tpms_text(&s)
        );
    }
}

/// Keep rule (PS-39 of the grading stage): graded walls and cells are
/// drawn where KoflCraft makes them. For every kind of curve, formulas
/// with distances to datums, cells by integral and by the solved phases,
/// cells round an axis, blended types and each honeycomb shape, the GPU's
/// field matches `Lattice::solid` within a thousandth of the smallest
/// period near the walls. The curves' numbers travel in a uniform and the
/// solved phases in a texture whose layouts only the two sides together
/// define: a row off by one, a transposed axis or a spline read half a
/// node away draws another part than the one that is printed.
#[test]
fn the_graded_preview_field_is_the_cpu_field() {
    let linear = |over: [f64; 2], from: f64, to: f64| serde_json::json!({"kind": "linear", "over": over, "from": from, "to": to});
    let every = serde_json::json!({
        "x": {"kind": "table", "points": [[0, 1.0], [3, 2.0], [7, 0.8], [12, 1.5]]},
        "y": {"kind": "power", "over": [1, 9], "from": 1.0, "to": 1.8, "exponent": 2.5},
        "z": {"kind": "smooth", "over": [2, 8], "from": 0.7, "to": 1.4},
        "r": linear([0.0, 14.0], 1.2, 0.9),
        "formula": "1 + 0.2*sin(x)*cos(y/2) + 0.1*smoothstep(1, 5, z)",
    });
    let datums = serde_json::json!([
        {"name": "Corner", "point": [2.0, 1.0, 0.0]},
        {"name": "rod", "axis": {"through": [3.0, 0.0, 1.0], "along": [0.0, 1.0, 1.0]}},
        {"name": "hot plate", "plane": {"through": [0.0, 0.0, 1.0], "normal": [1.0, 0.0, 2.0]}},
    ]);
    let far = "clamp(0.6 + 0.05*d_corner + 0.04*d_rod + 0.03*d_hot_plate, 0.5, 2)";
    let mut cases = vec![
        ("tpms", serde_json::json!({"thickness": every})),
        (
            "tpms",
            serde_json::json!({"thickness": {"formula": far}, "datums": datums}),
        ),
        (
            "tpms",
            serde_json::json!({"cell": {"x": linear([0.0, 10.0], 1.0, 0.5),
                "z": {"kind": "table", "points": [[0, 1.0], [4, 0.6], [9, 1.3]]}}}),
        ),
        (
            "tpms",
            serde_json::json!({"cell": {"formula": "0.8 + 0.04*y + 0.02*x"}}),
        ),
        (
            "tpms",
            serde_json::json!({"cell": {"y": linear([0.0, 10.0], 1.0, 0.7),
                "formula": {"x": far, "z": "1 + 0.03*x"}}, "thickness": {"formula": "1 + 0.05*d_rod"},
                "datums": datums}),
        ),
        (
            "tpms",
            serde_json::json!({"around": 18, "cell": {"r": linear([0.0, 14.0], 1.0, 0.6)}}),
        ),
        (
            "tpms",
            serde_json::json!({"around": 18, "cell": {"formula": {"r": "1 - 0.02*z", "z": "1 + r/30"}}}),
        ),
        (
            "tpms",
            serde_json::json!({"blend": {"type": "schwarz_p", "weight": {"x": linear([2.0, 8.0], 0.0, 1.0),
                "formula": "smoothstep(0, 6, y)"}}}),
        ),
        (
            "tpms",
            serde_json::json!({"blend": {"type": "formula", "formula": "sin(X)*cos(Y) + 0.5*cos(Z)",
                "weight": {"combine": "sum", "z": linear([0.0, 10.0], 0.1, 1.2)}},
                "cell": {"formula": "1 - 0.03*x"}}),
        ),
    ];
    let comb = serde_json::json!({"thickness": {"x": linear([0.0, 5.0], 1.0, 3.0), "formula": "1 + y/9"},
        "cell": {"x": linear([0.0, 5.0], 1.0, 0.6), "y": linear([0.0, 5.0], 0.8, 1.2)}});
    let bent = serde_json::json!({"cell": {"formula": "1 + 0.06*x - 0.05*y"}});
    for shape in ["square", "rectangle", "hexagon", "triangle"] {
        for grade in [
            &comb,
            &bent,
            &serde_json::json!({"around": 24, "thickness": {"r": linear([0.0, 7.0], 1.0, 2.0)}}),
        ] {
            cases.push((shape, grade.clone()));
        }
    }
    for (kind, grade) in cases {
        let (family, set) = match kind {
            "tpms" => ("tpms", serde_json::json!({})),
            shape => (
                "honeycomb",
                serde_json::json!({"shape": shape, "fillet": 0.05, "cells": [4, 4, 1]}),
            ),
        };
        let mut s = porous_session(family, set);
        let p = s.porous.as_mut().unwrap();
        let text = p.text().unwrap().replace(
            "[zone.generator]",
            "[zone.frame]\norigin = [1.5, -2.0, 0.25]\nrotate = { axis = [1.0, 2.0, 3.0], angle_deg = 33.0 }\n\n[zone.generator]",
        );
        let cells = p.cells;
        *p = murmel_engine::porous::Porous::from_text(&text, None).unwrap();
        p.apply(&murmel_engine::porous::Change {
            cells: Some(cells),
            grade: Some(serde_json::from_value(grade.clone()).unwrap()),
            ..Default::default()
        })
        .unwrap_or_else(|e| panic!("{kind} {grade}: {e}"));
        let (worst, period, near) = gpu_and_cpu(&s);
        assert!(
            near > 100,
            "{kind} {grade}: only {near} points near the walls"
        );
        assert!(
            worst < 1e-3 * period,
            "{kind} {grade}: the GPU's field differs by {worst} (period {period})"
        );
    }
}

/// The T-junction surface alone, shaded without edges in solid colour,
/// framed in the iso view, under `env` with every surface `preset`.
fn look_session(
    env: murmel_engine::look::Environment,
    preset: murmel_engine::look::Preset,
) -> Session {
    let mut s = Session::new(Tokens::builtin().unwrap());
    s.viewport = [480.0, 320.0];
    s.open(&root().join("test-fixtures/surface/tjunction.vtkhdf"))
        .unwrap();
    s.display.color_by = ColorBy::Solid;
    s.display.render_mode = RenderMode::Shaded;
    s.redraw();
    s.camera.set_standard(StandardView::ISO);
    s.fit();
    s.look.environment = env;
    s.look.material = preset.material();
    s
}

/// Keep rule: the invariant is the picture of a metal in the studio
/// (render settings, the maintainer's cards of 2026-12-21): the T-junction
/// in chrome under the studio's soft boxes, the strip light along the
/// pipe and the grey room in its sides. A change of look.wgsl (the
/// environment, its pre-filtering, the split sum, the tone mapping) or of
/// the chrome preset moves pixels here; the engine's tests see numbers
/// and the head light pictures do not reach this code.
#[test]
fn look_studio_chrome_tee() {
    let s = look_session(
        murmel_engine::look::Environment::Studio,
        murmel_engine::look::Preset::Chrome,
    );
    check_session("look-studio-chrome-tee", &s);
}

/// Keep rule: the invariant is the picture of a dielectric outdoors
/// with a clear coat: the T-junction in its own green as plastic under
/// the sky and the sun, lit by the sun's disc and the sky's gradient. A
/// slip in the Lambert part, the clear coat's share or the outdoor light
/// shows here, not in the chrome picture (a metal has no Lambert part).
#[test]
fn look_outdoor_plastic_tee() {
    let s = look_session(
        murmel_engine::look::Environment::Outdoor,
        murmel_engine::look::Preset::Plastic,
    );
    check_session("look-outdoor-plastic-tee", &s);
}

/// Keep rule: the invariant is smooth shading (the maintainer's cards
/// of 2026-12-22): under the head light too, the faces of a curved
/// surface blend into one another, with no light rim where the blended
/// normal turns from the light; switched off, or with edges sharper
/// than the angle set, each face is flat. A lost or wrong corner normal
/// (smooth.rs), its side, the switch (mesh.wgsl) or an angle that does
/// not reach the renderer moves pixels here; the unit tests of
/// smooth.rs see the normals but not the picture.
#[test]
fn smooth_shading_on_a_sphere() {
    let mut s = Session::new(Tokens::builtin().unwrap());
    s.viewport = [480.0, 320.0];
    s.open(&root().join("test-fixtures/surface/vtk-sphere.vtkhdf"))
        .unwrap();
    s.display.color_by = ColorBy::Solid;
    s.display.render_mode = RenderMode::Shaded;
    s.redraw();
    s.camera.set_standard(StandardView::ISO);
    s.fit();
    assert!(s.look.smooth, "smooth shading is on unless switched off");
    // this coarse sphere folds by up to 45 degrees from face to face
    s.look.crease_deg = 60.0;
    check_session("smooth-sphere", &s);
    let smooth = render_session(&s, 480, 320).unwrap();
    let differs = |s: &Session| {
        let other = render_session(s, 480, 320).unwrap();
        diff_share(&smooth.rgba, &other.rgba, 4)
    };
    s.look.smooth = false;
    let off = differs(&s);
    assert!(off > 0.02, "switched off, {:.2} % differ", 100.0 * off);
    s.look.smooth = true;
    s.look.crease_deg = 5.0;
    let sharp = differs(&s);
    assert!(
        sharp > 0.02,
        "all edges sharp, {:.2} % differ",
        100.0 * sharp
    );
}

/// Keep rule: the invariant is "results stay matte, items keep their
/// own material" (cards 2 and 5 of 2026-12-21): of the channel's two
/// iso-surfaces, the speed tube in its own colour takes its own gold
/// over the chrome look, while the pressure plane coloured by the speed
/// is drawn as under the head light, in the soft box. A material
/// leaking onto a field's colours, or an item's slot not reaching its
/// faces (the material slots of face_pieces), shows here.
#[test]
fn look_field_colours_stay_matte_beside_a_gold_iso() {
    let mut s = field_session("velocity", murmel_mesh::Component::Magnitude);
    let choice = |name: &str| murmel_engine::FieldChoice {
        name: name.into(),
        component: murmel_mesh::Component::Magnitude,
    };
    s.display.isos = vec![
        murmel_engine::Iso {
            field: choice("speed"),
            value: 1.2,
            enabled: true,
            color: murmel_engine::IsoColor::Solid,
        },
        murmel_engine::Iso {
            field: choice("pressure"),
            value: 0.0,
            enabled: true,
            color: murmel_engine::IsoColor::Field,
        },
    ];
    s.look.environment = murmel_engine::look::Environment::SoftBox;
    s.look.material = murmel_engine::look::Preset::Chrome.material();
    s.display
        .materials
        .insert(Item::Iso(0), murmel_engine::look::Preset::Gold.material());
    s.redraw();
    check_session("look-field-matte-gold-iso", &s);
}

/// A box from `lo` to `hi` as an added geometry, its faces drawn.
fn added_box(name: &str, lo: [f32; 3], hi: [f32; 3]) -> murmel_engine::geometry::Added {
    let c = |i: usize| -> [f32; 3] {
        std::array::from_fn(|k| if i >> k & 1 == 1 { hi[k] } else { lo[k] })
    };
    let mut text = String::from("solid box\n");
    for f in [
        [0, 2, 3, 1],
        [4, 5, 7, 6],
        [0, 1, 5, 4],
        [2, 6, 7, 3],
        [0, 4, 6, 2],
        [1, 3, 7, 5],
    ] {
        for t in [[f[0], f[1], f[2]], [f[0], f[2], f[3]]] {
            text.push_str("facet normal 0 0 0\nouter loop\n");
            for i in t {
                let [x, y, z] = c(i);
                text.push_str(&format!("vertex {x} {y} {z}\n"));
            }
            text.push_str("endloop\nendfacet\n");
        }
    }
    text.push_str("endsolid box\n");
    let dir = root().join("target/render-test");
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join(format!("{name}.stl"));
    std::fs::write(&file, text).unwrap();
    let shape = murmel_engine::geometry::read_shape(&file).unwrap();
    let mut g = murmel_engine::geometry::Added::new(file, shape);
    g.look = murmel_engine::MeshLook::Faces;
    g
}

/// Keep rule: the invariant is that shadows cover everything drawn, not
/// only the mesh, and that the ambient occlusion fades with distance: a
/// floor and a post far outside the T-junction. The post throws its
/// shadow on the floor, and under the pipe the floor darkens smoothly,
/// without the stepped silhouettes of the occlusion's 24 directions.
/// Maps or a ground sized to the mesh (lib.rs) lose the post's shadow;
/// occlusion reaching without end (look.wgsl) draws the steps. The other
/// pictures have nothing beyond their mesh.
#[test]
fn shadows_reach_beyond_the_mesh() {
    let mut s = look_session(
        murmel_engine::look::Environment::Studio,
        murmel_engine::look::Preset::Matte,
    );
    s.display
        .added
        .push(added_box("floor", [-9.0, -6.0, -1.0], [9.0, 8.0, -0.9]));
    s.display
        .added
        .push(added_box("post", [5.5, -2.5, -0.9], [6.5, -1.5, 2.5]));
    s.redraw();
    s.camera.fit(
        &murmel_mesh::Bounds {
            min: [-4.0, -4.0, -1.0],
            max: [7.0, 3.0, 2.5],
        },
        1.5,
    );
    check_session("shadows-beyond-mesh", &s);
}

/// Keep rule: the invariant is the visible floor (the maintainer's card
/// of 2026-12-22): a plane across the model's up direction under its
/// lowest point, lit and shadowed, gone seen from below. The floor's
/// plane, its shadows or its place for another up direction (lib.rs,
/// mesh.wgsl) move pixels here; no other picture shows a floor.
#[test]
fn floor_under_the_tee() {
    let mut s = look_session(
        murmel_engine::look::Environment::Studio,
        murmel_engine::look::Preset::Matte,
    );
    s.look.floor.shown = true;
    check_session("floor-tee", &s);
    let with = render_session(&s, 480, 320).unwrap();
    let differs = |s: &Session| {
        let other = render_session(s, 480, 320).unwrap();
        diff_share(&with.rgba, &other.rgba, 4)
    };
    // up is -Z: the floor lies over the model, so it is seen from below
    // and fades away
    s.look.up = murmel_engine::look::UpAxis::MinusZ;
    let below = differs(&s);
    assert!(
        below > 0.3,
        "seen from below, {:.2} % differ",
        100.0 * below
    );
    s.look.up = murmel_engine::look::UpAxis::Z;
    s.look.floor.height = -1.0;
    let lower = differs(&s);
    assert!(lower > 0.01, "lowered, {:.2} % differ", 100.0 * lower);
}

/// Keep rule: the invariant is the porous preview with a material: the
/// gyroid sheet in copper in the studio, with its own ambient occlusion
/// on the light from the surround. porous.wgsl's material path (its
/// uniform, the walls' normal into shade_pbr) shows here and nowhere
/// else; the head light porous pictures keep the flat look.
#[test]
fn look_porous_copper_studio() {
    let mut s = porous_session("tpms", serde_json::json!({}));
    s.look.environment = murmel_engine::look::Environment::Studio;
    s.porous_material = Some(murmel_engine::look::Preset::Copper.material());
    check_session("look-porous-copper-studio", &s);
}

/// Keep rule: the invariant is the picture of the sun's shadows (the
/// maintainer's card of 2026-12-21, "also real shadows"): the T-junction
/// in plastic in the studio seen from the top, the sun low in front and
/// fixed to the model, so the main pipe throws its shadow over the
/// branch and onto the ground, with the occlusion in the junction. A change of
/// shadow.rs (the maps' matrices, the passes), of the soft filter, the
/// ground or the occlusion in look.wgsl moves pixels here; the other
/// look pictures keep the default sun, which throws little shadow on
/// the parts.
#[test]
fn look_sun_shadows_between_parts_and_on_the_ground() {
    let mut s = look_session(
        murmel_engine::look::Environment::Studio,
        murmel_engine::look::Preset::Plastic,
    );
    s.look.follow_view = false;
    s.look.shadows.azimuth = 15.0;
    s.look.shadows.elevation = 20.0;
    s.camera.set_standard(StandardView::TOP);
    s.fit();
    check_session("look-sun-shadows", &s);
}

/// Invariant: the sun's shadows darken the parts themselves, not only
/// the ground, and turning them off takes them away: with the ground
/// and the occlusion off, the picture with the sun's shadows has a
/// share of darker pixels on the mesh the one without has not, and the
/// head light draws the same whatever the shadows are set to. Breaks
/// when the shadow map is never drawn or never read (a wrong matrix, a
/// pass skipped by its key), or when the head light starts reading the
/// maps; the reference pictures would be blessed over such a slip.
#[test]
fn the_sun_shadows_the_parts_and_the_head_light_has_none() {
    use murmel_engine::look::{Environment, Preset};
    let mut s = look_session(Environment::Outdoor, Preset::Plastic);
    s.look.follow_view = false;
    s.look.shadows.azimuth = 15.0;
    s.look.shadows.elevation = 20.0;
    s.camera.set_standard(StandardView::TOP);
    s.fit();
    // close enough that the shadow on the branch alone makes the share:
    // with the outside drawn over the inside (sides.rs) no dark fringe
    // along the outline counts any more
    s.camera.zoom(0.6, None, 1.5);
    s.look.shadows.ground = false;
    s.look.shadows.occlusion = 0.0;
    let lit = render_session(&s, 480, 320).unwrap();
    s.look.shadows.sun = false;
    let unlit = render_session(&s, 480, 320).unwrap();
    let darker = lit
        .rgba
        .chunks(4)
        .zip(unlit.rgba.chunks(4))
        .filter(|(a, b)| u32::from(a[1]) + 30 < u32::from(b[1]))
        .count();
    let share = darker as f64 / (480.0 * 320.0);
    assert!(share > 0.005, "only {:.3} % darker", 100.0 * share);

    let mut h = look_session(Environment::HeadLight, Preset::Matte);
    let plain = render_session(&h, 480, 320).unwrap();
    h.look.shadows.azimuth = 120.0;
    h.look.shadows.occlusion = 1.0;
    let again = render_session(&h, 480, 320).unwrap();
    assert_eq!(plain.rgba, again.rgba);
}

/// Keep rule: the invariant is scenery (the maintainer's card of
/// 2026-12-22): drawn whole in the floor's colour and in the shadows
/// while a cutout cuts the case and leaves the scenery. The
/// vertex class that keeps it whole (lib.rs, mesh.wgsl) or its colour
/// (extract.rs) move pixels here; no other picture shows scenery.
#[test]
fn scenery_is_not_cut() {
    let mut s = look_session(
        murmel_engine::look::Environment::Studio,
        murmel_engine::look::Preset::Matte,
    );
    for mut g in [
        added_box("scenery-table", [-1.0, -3.0, -1.0], [5.0, 3.0, -0.9]),
        added_box("scenery-post", [3.5, -1.5, -0.9], [4.0, -1.0, 1.5]),
    ] {
        g.scenery = true;
        s.display.added.push(g);
    }
    s.display.cutouts.push(murmel_engine::cutout::Cutout {
        shape: murmel_engine::cutout::Shape::Box,
        centre: [4.0, -1.0, 0.5],
        size: [2.5, 2.5, 2.5],
        axis: [0.0, 0.0, 1.0],
        invert: false,
        targets: murmel_engine::targets::Targets::All,
        enabled: true,
    });
    s.redraw();
    s.camera.fit(
        &murmel_mesh::Bounds {
            min: [-1.0, -3.0, -1.0],
            max: [5.0, 3.0, 1.5],
        },
        1.5,
    );
    check_session("scenery-uncut", &s);
}

/// A made-up splash of SPH particles, shown as `view` says, in the iso
/// view; with `mesh`, inside the clipped channel.
fn particle_session(
    name: &str,
    mesh: bool,
    view: impl FnOnce(&mut murmel_engine::particles::ParticleView),
) -> Session {
    use murmel_engine::particles::{ParticleView, Particles};
    let path = std::env::temp_dir().join(format!("murmel-{name}-{}.vtkhdf", std::process::id()));
    let made = murmel_mesh::particles::splash(8000, 0.1);
    murmel_mesh::particles::write_particles(&path, &made).unwrap();
    let file = murmel_mesh::particles::Particles::read(&path).unwrap();
    let mut v = ParticleView::new(path.clone());
    v.color = ParticleView::default_color(&file);
    view(&mut v);
    let mut s = if mesh {
        session(StandardView::ISO)
    } else {
        let mut s = Session::new(Tokens::builtin().unwrap());
        s.viewport = [480.0, 320.0];
        s
    };
    s.set_particles(Some(Particles::new(file, v).unwrap()));
    let _ = std::fs::remove_file(&path);
    s.camera.set_standard(StandardView::ISO);
    s.fit();
    s
}

/// Keep rule: the invariant is the picture of SPH particles with nothing
/// else open: round shaded spheres that hide each other, coloured by
/// speed. A change of `particles.wgsl` (the ray, the depth, the edges)
/// or of the colour table's upload shows here and nowhere else.
#[test]
fn particles_alone() {
    check_session("particles_alone", &particle_session("alone", false, |_| {}));
}

/// Keep rule: the invariant is the picture of a coupled run: particles
/// and the mesh hide each other by depth, and the slab cuts the
/// particles alone. A wrong origin shift between the two or a slab that
/// reached the mesh shows here; the picture without a mesh has neither.
#[test]
fn particles_slab_with_a_mesh() {
    let s = particle_session("slab", true, |v| {
        v.slab = Some(murmel_engine::particles::Slab {
            normal: [0.0, 1.0, 0.0],
            at: 0.5,
            thickness: 0.2,
        });
        v.show = murmel_engine::particles::Show::All;
    });
    check_session("particles_slab_with_a_mesh", &s);
}

/// Keep rule: the invariant is the picture of the liquid's surface cut
/// open at its section, with the walls as spheres: the surface is cut by
/// the section's plane, the section itself is not, both in the colours
/// of the field. A wrong index of the section's plane empties the cut or
/// hides it; the sphere pictures do not use the sheets' pipeline.
#[test]
fn particles_surface_and_section() {
    use murmel_engine::particles::{Cut, Form, Section, Show};
    let s = particle_session("surface", false, |v| {
        v.thin = true;
        v.form = Form::Surface;
        v.show = Show::All;
        v.section = Some(Section {
            normal: [0.0, 1.0, 0.0],
            at: 0.5,
            cut: Cut::Below,
        });
    });
    check_session("particles_surface_and_section", &s);
}

/// Keep rule: the invariant is that with no mesh open a housing beside a
/// porous structure is drawn, and that a cutout and a clip plane cut
/// both on the picture: the closed box around a gyroid hides it, a
/// cutout of the geometries alone opens the box and lays the gyroid
/// bare, and a clip plane then takes half of everything away. Breaks when the
/// renderer is given no surface without a mesh (the box is missing), or
/// the cuts reach only the mesh's faces. The tests of cutouts and added
/// geometries above draw them beside a mesh, and the porous ones draw
/// the structure uncut.
#[test]
fn a_housing_and_a_porous_structure_without_a_mesh() {
    use murmel_engine::cutout::{Cutout, Shape};
    let mut s = porous_session("tpms", serde_json::json!({}));
    let b = s.scene_bounds();
    let (c, side) = (b.center(), b.max[0] - b.min[0]);
    // pixels of `a` that `b` shows otherwise, as a share
    let differ = |a: &murmel_render::Shot, b: &murmel_render::Shot| {
        let n = a
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .zip(b.rgba.as_chunks::<4>().0)
            .filter(|(p, q)| (0..3).any(|k| p[k].abs_diff(q[k]) > 12))
            .count();
        n as f64 / f64::from(a.width * a.height)
    };
    let shot = |s: &Session| murmel_render::render_session(s, 480, 320).unwrap();
    let alone = shot(&s);

    let stl = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-fixtures/stl/box-named.stl");
    let shape = murmel_engine::geometry::read_shape(&stl).unwrap();
    let b = shape.bounds;
    let mut g = murmel_engine::geometry::Added::new(stl, shape);
    // a little larger than the structure's box, about the same corner
    assert_eq!(b.min, [0.0; 3]);
    g.set_scale(1.05 * side / (b.max[0] - b.min[0]));
    s.display.added.push(g);
    s.redraw();
    let housed = shot(&s);
    assert!(differ(&alone, &housed) > 0.1, "the housing is drawn");

    let mut hole = Cutout::new(Shape::Box, c, [2.0 * side, 2.0 * side, 0.6 * side]);
    hole.targets = murmel_engine::targets::Targets::Geometry;
    s.display.cutouts = vec![hole];
    s.redraw();
    let open = shot(&s);
    assert!(differ(&housed, &open) > 0.05, "the cutout opens it");

    s.display.clips.push(murmel_engine::Clip {
        origin: c,
        normal: [1.0, 0.0, 0.0],
        mode: murmel_engine::ClipMode::Flat,
        enabled: true,
        targets: Default::default(),
    });
    s.redraw();
    assert!(differ(&open, &shot(&s)) > 0.05, "the plane cuts it");
}

/// Keep rule (stage 4 of the porous plan, PS-39 in a housing): the solid
/// the preview draws inside a housing is KoflCraft's joined solid, with
/// its fillet, ramp, ports and free space, also where the housing is
/// shown in other units than the structure's file. The uniforms and the
/// texture are laid out here, the formulas there: a swapped binding, a
/// texture axis transposed or a shift in the wrong units shows a
/// structure beside its housing, which no test of either side sees. The
/// same with walls that follow the distance to the housing and the inlet
/// and cells that change with their place (stage 3).
#[test]
fn the_preview_in_a_housing_is_the_joined_solid() {
    use murmel_engine::porous::mesh_porous::HouseOptions;
    let stl = root().join("test-fixtures/porous/can.stl");
    // Taken as centimetres: the file's millimetres are ten times these.
    let mut s = Session::new(Tokens::builtin().unwrap());
    s.open(&stl).unwrap();
    let mut p = murmel_engine::porous::Porous::starter("tpms").unwrap();
    let options = HouseOptions {
        units: Some("cm".into()),
        ..Default::default()
    };
    p.house(&stl, &options).unwrap();
    let change = serde_json::json!({"show": "solid", "port": {"name": "inlet", "clear": 20.0}, "cell": 50.0, "wall": 5.0, "join": {"fillet": 3.0}});
    p.apply(&serde_json::from_value(change).unwrap()).unwrap();
    s.porous = Some(p);
    the_drawn_solid_is_the_joined_one(&s);
    let grade = serde_json::json!({
        "thickness": {"formula": "mix(1.6, 1, smoothstep(0, 40, d_housing)) + d_inlet/900"},
        "cell": {"formula": "1 - z/900 + x/600"},
    });
    let change = murmel_engine::porous::Change {
        grade: Some(serde_json::from_value(grade).unwrap()),
        ..Default::default()
    };
    s.porous.as_mut().unwrap().apply(&change).unwrap();
    the_drawn_solid_is_the_joined_one(&s);
}

/// The field drawn against KoflCraft's joined field, for a can shown in
/// centimetres.
fn the_drawn_solid_is_the_joined_one(s: &Session) {
    use murmel_engine::porous::mesh_porous::Housed;
    let d = s.porous_drawn().unwrap();
    assert!((d.view - 10.0).abs() < 1e-6);
    let b = s.porous_bounds().unwrap();
    assert!(
        b.min[2] < 0.0 && b.max[2] > 30.0 && b.max[2] < 33.0,
        "{b:?}"
    );
    let p = s.porous.as_ref().unwrap();
    let shell = p.housing.as_ref().unwrap().shell.as_ref().unwrap();
    let housed = Housed::new(&p.structure, p.lattice.as_ref().unwrap(), shell).unwrap();
    let (mut points, mut drawn) = (Vec::new(), Vec::new());
    for i in 0..4000 {
        let f = |k: f64| ((i as f64 + 0.5) * k).fract();
        let q = [f(0.618_034), f(0.414_214), f(0.732_051)];
        let v: [f64; 3] = std::array::from_fn(|k| b.min[k] + q[k] * (b.max[k] - b.min[k]));
        points.push(v.map(|x| 10.0 * x));
        drawn.push(std::array::from_fn(|k| {
            (10.0 * (v[k] - d.shift[k] as f64)) as f32
        }));
    }
    let gpu = murmel_render::porous::field_on_gpu(&d, &drawn).unwrap();
    let (mut worst, mut near, mut inside) = (0.0f64, 0, 0);
    for (p, g) in points.iter().zip(&gpu) {
        let c = housed.solid_baked(*p);
        if c.abs() < 5.0 {
            near += 1;
            worst = worst.max((c - *g as f64).abs());
        }
        inside += usize::from(c < 0.0);
    }
    assert!(near > 500 && inside > 200, "{near} near, {inside} inside");
    // The texture's filter weights have eight bits.
    assert!(worst < 0.05 * shell.baked.step, "{worst}");
}

/// Invariant (Blocking editor M1, cards 13 and 14 of the plan): a
/// blocking draws its edges as wide lines over the see-through wall
/// (35 %), the edges in front of the wall full, those behind it dimmed
/// and dashed, with halos in the background's colour and a depth fade;
/// the corners are marks; the selected block is lit over everything.
/// The made-up tee of the fixture, from the iso view. Breaks when the
/// wall's depth no longer splits the edges, the selection hides behind
/// the wall, or the block pass stops drawing; no other test draws a
/// blocking.
#[test]
fn blocking_tee_in_its_wall() {
    let mut s = Session::new(Tokens::builtin().unwrap());
    s.viewport = [480.0, 320.0];
    s.open_blocking(&root().join("test-fixtures/blocking/tee/topo.json"))
        .unwrap();
    s.camera.set_standard(StandardView::ISO);
    s.fit();
    if let Some(b) = s.blocking.as_mut() {
        b.select(Some(murmel_engine::blocking::Pick::Block(1)), false);
    }
    check_session("blocking-tee", &s);
}

/// Invariant (Blocking editor M2, BE-31 and BE-52): corner marks show
/// their tie by their shape (a square free, a dot on the wall, a diamond
/// on a line, a triangle on a fixed point), shaded towards the rim and
/// smaller with distance, and a corner in no block yet is hollow; the
/// corner under the pointer is larger. The made-up tee from the front,
/// marks at 14 pixels. Breaks when the shape flags are lost on the way
/// to the shader, the hollow rim fills, or the halo of a round mark is
/// square; the engine's tests check the shapes the engine asks for, not
/// what is drawn.
#[test]
fn blocking_corner_marks_by_tie() {
    use murmel_engine::blocking::{FixedPoint, Target, Tie};
    let mut s = Session::new(Tokens::builtin().unwrap());
    s.viewport = [480.0, 320.0];
    s.open_blocking(&root().join("test-fixtures/blocking/tee/topo.json"))
        .unwrap();
    s.camera.set_standard(StandardView::FRONT);
    s.fit();
    let b = s.blocking.as_mut().unwrap();
    b.look.corner_px = 14.0;
    let wall = || "wall".to_string();
    b.set_tie(0, Some(Tie::Wall { surface: wall() })).unwrap();
    b.set_tie(
        1,
        Some(Tie::Line {
            surface: wall(),
            line: 0,
        }),
    )
    .unwrap();
    b.set_tie(
        2,
        Some(Tie::Fixed {
            surface: wall(),
            at: FixedPoint::LineCorner,
        }),
    )
    .unwrap();
    let c = b.size();
    let p = b.file.vertices[3];
    let loose = b
        .add_corner([p[0] + 0.08 * c, p[1], p[2] + 0.12 * c], None)
        .unwrap();
    b.hover = Some(Target::Corner {
        corner: 4,
        at: b.file.vertices[4],
    });
    b.touch();
    assert_eq!(loose, b.file.vertices.len() - 1);
    check_session("blocking-corners", &s);
}

/// Invariant (2D blocks in the flat view): the 2D blocks of a section are
/// drawn straight from its front in parallel projection, with no mesh in
/// the scene: the cells thin and grey, the block edges wide over them,
/// round marks on the outline and square ones inside, the selected block
/// with its cells in the selection's colour. The duct with a step of the
/// fixture. Breaks when the cells hide the block edges, the lines lose
/// their own width, or the view is not straight; no other test draws 2D
/// blocks.
#[test]
fn blocks_of_a_section_lie_flat() {
    let mut s = Session::new(Tokens::builtin().unwrap());
    s.viewport = [480.0, 320.0];
    s.open_blocking(&root().join("test-fixtures/blocking/duct2d/blocks.json"))
        .unwrap();
    let f = s.flat.as_mut().unwrap();
    f.select(Some(murmel_engine::flat::FlatPick::Block(3)), false);
    check_session("blocks-flat", &s);
}

/// How many pixels of `s` are red (the inside colour) and grey (the
/// outside colour of geometries), background and edges left out.
fn red_and_grey(s: &Session) -> (usize, usize) {
    let shot = render_session(s, 480, 320).unwrap();
    let mut n = (0, 0);
    for p in shot.rgba.as_chunks::<4>().0 {
        let [r, g, b] = [p[0], p[1], p[2]].map(i32::from);
        if r > 90 && r > g + 35 && r > b + 35 {
            n.0 += 1;
        } else if r > 90 && (r - g).abs() < 14 && (g - b).abs() < 14 {
            n.1 += 1;
        }
    }
    n
}

/// Keep rule: the invariant is the inside colour (the maintainer's cards
/// of 2026-12-30): a box is grey all over from outside, with no red
/// fringe along its silhouette; cut open it is red inside; swapped it is
/// red outside; switched off it is grey throughout. The side test, the
/// swap flag and the second pass over the fronts (mesh.wgsl, lib.rs) are
/// tested nowhere else.
#[test]
fn a_cut_geometry_shows_its_inside_colour() {
    let mut s = Session::new(Tokens::builtin().unwrap());
    s.viewport = [480.0, 320.0];
    s.display.render_mode = RenderMode::Shaded;
    s.display
        .added
        .push(added_box("two-sided", [-2.0, -1.5, -1.0], [2.0, 1.5, 1.0]));
    s.redraw();
    s.camera.set_standard(StandardView::ISO);
    s.fit();
    let (red, grey) = red_and_grey(&s);
    assert!(red == 0 && grey > 20_000, "whole: {red} red, {grey} grey");
    s.display.sides.swapped.insert(Item::Geometry(0));
    s.redraw();
    let (red, grey) = red_and_grey(&s);
    assert!(grey == 0 && red > 20_000, "swapped: {red} red, {grey} grey");
    s.display.sides.swapped.clear();
    // open towards the eye: the far walls from inside
    s.display.clips = vec![Clip {
        targets: Default::default(),
        origin: [0.0; 3],
        normal: [1.0, -1.0, 1.0].map(|x: f64| x / 3f64.sqrt()),
        mode: ClipMode::Flat,
        enabled: true,
    }];
    s.redraw();
    let (red, grey) = red_and_grey(&s);
    assert!(red > 10_000 && grey > 500, "open: {red} red, {grey} grey");
    s.display.render_mode = RenderMode::ShadedEdges;
    s.redraw();
    check_session("geometry-inside-colour", &s);
    s.display.render_mode = RenderMode::Shaded;
    s.display.sides.on = false;
    s.redraw();
    let (red, grey) = red_and_grey(&s);
    assert!(red == 0 && grey > 10_000, "off: {red} red, {grey} grey");
}

/// Keep rule: the invariant is the inside colour of a volume mesh: off
/// at the start; on, the wall and the inlet are red seen through the
/// hidden outlet and the outside keeps its colour without a red pixel.
/// `Sides::mesh` and the turned faces reach the picture only here.
#[test]
fn a_volume_mesh_shows_its_inside_colour_when_asked() {
    let mut s = session(StandardView::ISO);
    s.display.render_mode = RenderMode::Shaded;
    let mesh = s.mesh.as_ref().unwrap().mesh.clone();
    s.display.sides.mesh = true;
    s.redraw();
    assert_eq!(red_and_grey(&s).0, 0, "from outside");
    let outlet = Item::parse("patch:outlet", &mesh).unwrap();
    s.display.hidden.insert(outlet);
    s.camera
        .set_standard(StandardView::parse("back_right_top").unwrap());
    s.redraw();
    s.fit();
    let open = red_and_grey(&s).0;
    s.display.sides.mesh = false;
    s.redraw();
    let shut = red_and_grey(&s).0;
    assert!(open > 500 && shut == 0, "{open} red pixels, {shut} without");
}

/// Keep rule: the invariant is the picture of a volume mesh's surface
/// (the maintainer's cards of 2026-12-30): grey outside, a flat cut open
/// and red inside, without lines; the mesh cut the same way is closed
/// and shows no red. `Display::surface_view` and the section left out reach
/// the picture only here; the engine's tests count faces and see none.
#[test]
fn the_surface_of_a_volume_mesh_is_cut_hollow() {
    let mut s = session(StandardView::ISO);
    let b = s.mesh.as_ref().unwrap().mesh.bounds();
    let at = |f: f64| [0, 1, 2].map(|k| b.min[k] + f * (b.max[k] - b.min[k]));
    s.display.clips.push(murmel_engine::Clip {
        origin: at(0.5),
        normal: [0.0, 0.0, 1.0],
        mode: murmel_engine::ClipMode::Flat,
        enabled: true,
        targets: Default::default(),
    });
    s.display.show_mesh_surface(true);
    s.redraw();
    let (red, grey) = red_and_grey(&s);
    assert!(red > 2_000 && grey > 2_000, "{red} red, {grey} grey");
    check_session("mesh-surface-cut", &s);
    s.display.show_mesh(true);
    s.redraw();
    assert_eq!(red_and_grey(&s).0, 0, "the mesh is closed by its cells");
}

/// Triangles as a binary STL file in the test's own folder.
fn stl_file(name: &str, tris: &[[[f32; 3]; 3]]) -> PathBuf {
    static CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("murmel-clear-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut out = vec![0u8; 80];
    out.extend((tris.len() as u32).to_le_bytes());
    for t in tris {
        out.extend([0u8; 12]);
        out.extend(t.iter().flatten().flat_map(|x| x.to_le_bytes()));
        out.extend([0u8; 2]);
    }
    let path = dir.join(name);
    std::fs::write(&path, out).unwrap();
    path
}

/// A ball of radius 1 about the origin, `n` strips from pole to pole.
fn ball(n: usize) -> Vec<[[f32; 3]; 3]> {
    use std::f64::consts::PI;
    let at = |i: usize, j: usize| {
        let (a, b) = (
            PI * i as f64 / n as f64,
            PI * (j % (2 * n)) as f64 / n as f64,
        );
        [a.sin() * b.cos(), a.sin() * b.sin(), a.cos()].map(|x| x as f32)
    };
    let mut out = Vec::new();
    for i in 0..n {
        for j in 0..2 * n {
            let (a, b, c, d) = (at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
            if i + 1 < n {
                out.push([a, b, c]);
            }
            if i > 0 {
                out.push([a, c, d]);
            }
        }
    }
    out
}

/// Half the width of a line of the grid behind the ball, the gap between
/// two lines' middles, and how far behind the ball's middle it stands.
const LINE: [f64; 3] = [0.06, 0.4, 2.5];

/// A ball of clear material `index` before a grid of red lines in the
/// plane y = 2.5, seen from the front.
fn ball_before_a_grid(index: f32, projection: murmel_engine::Projection) -> Session {
    use murmel_engine::look::{Material, Preset};
    let [half, gap, y] = LINE.map(|x| x as f32);
    let mut lines = Vec::new();
    for k in -12..=12 {
        let m = k as f32 * gap;
        for across in [false, true] {
            let p = |u: f32, v: f32| {
                let (a, b) = (m + u * half, v * 12.0 * gap);
                if across { [b, y, a] } else { [a, y, b] }
            };
            lines.push([p(-1.0, -1.0), p(1.0, -1.0), p(1.0, 1.0)]);
            lines.push([p(-1.0, -1.0), p(1.0, 1.0), p(-1.0, 1.0)]);
        }
    }
    let glass = Material {
        refraction: Some(index),
        ..Preset::Glass.material()
    };
    let mut s = lit_shapes(vec![
        ("ball.stl", ball(160), glass),
        ("grid.stl", lines, red()),
    ]);
    s.camera.projection = projection;
    s.camera.set_standard(StandardView::FRONT);
    s.redraw();
    s.fit();
    s.camera.zoom(0.28, None, 1.5);
    s
}

fn red() -> murmel_engine::look::Material {
    murmel_engine::look::Material {
        color: Some(murmel_engine::theme::Rgb([0xFF, 0x00, 0x00])),
        ..Default::default()
    }
}

/// Triangles as geometries beside one another in the studio's light
/// without shadows, each in its material.
type Shape<'a> = (&'a str, Vec<[[f32; 3]; 3]>, murmel_engine::look::Material);

fn lit_shapes(shapes: Vec<Shape<'_>>) -> Session {
    let mut s = Session::new(Tokens::builtin().unwrap());
    s.viewport = [480.0, 320.0];
    for (k, (name, tris, material)) in shapes.into_iter().enumerate() {
        let path = stl_file(name, &tris);
        let shape = murmel_engine::geometry::read_shape(&path).unwrap();
        let mut g = murmel_engine::geometry::Added::new(path, shape);
        g.look = murmel_engine::MeshLook::Faces;
        s.display.added.push(g);
        let item = murmel_engine::Item::Geometry(k as u32);
        s.display.materials.insert(item, material);
    }
    s.look.environment = murmel_engine::look::Environment::Studio;
    s.display.render_mode = RenderMode::Shaded;
    s.look.shadows.sun = false;
    s.look.shadows.ground = false;
    s.look.shadows.occlusion = 0.0;
    s
}

/// The share of the ball's pixels (within nine tenths of its radius, and
/// not where they see the edge of a line) that show a line of the grid, or none, as a ray traced through a ball
/// of `index` by Snell's law does.
fn agreement(s: &Session, rgba: &[u8], index: f64) -> f64 {
    use glam::{DVec3, DVec4};
    let origin = DVec3::from(s.surface().unwrap().origin);
    let frame = s.camera.frame(origin.to_array(), 20.0, 480.0 / 320.0);
    let back = frame.view_proj.as_dmat4().inverse();
    let at = |x: f64, y: f64, z: f64| {
        let w = back * DVec4::new(x, y, z, 1.0);
        origin + w.truncate() / w.w
    };
    let bend = |d: DVec3, n: DVec3, k: f64| {
        let c = -d.dot(n);
        d * k + n * (k * c - (1.0 - k * k * (1.0 - c * c)).sqrt())
    };
    let on_line = |x: f64, more: f64| {
        let m = (x / LINE[1]).round();
        (x - m * LINE[1]).abs() < LINE[0] + more && m.abs() <= 12.0
    };
    // what one and a half pixels cover at the grid: no nearer to an edge
    // can the picture say
    let blur = 0.02;
    let (mut same, mut all) = (0, 0);
    for j in 0..320 {
        for i in 0..480 {
            let (x, y) = (
                (i as f64 + 0.5) / 240.0 - 1.0,
                1.0 - (j as f64 + 0.5) / 160.0,
            );
            let (a, b) = (at(x, y, 0.2), at(x, y, 0.8));
            let d = (b - a).normalize();
            let near = a - d * a.dot(d);
            if near.length() > 0.9 {
                continue;
            }
            let p = near - d * (1.0 - near.length_squared()).sqrt();
            let t = bend(d, p, 1.0 / index);
            let q = p - t * (2.0 * p.dot(t));
            let out = bend(t, -q, index);
            let hit = q + out * ((LINE[2] - q.y) / out.y);
            let c = &rgba[4 * (j * 480 + i)..];
            // (more red light than blue, whatever the ball mirrors over it)
            let light = |x: u8| (f64::from(x) / 255.0).powf(2.2);
            let red = light(c[0]) - light(c[2]) > 0.12;
            let edge = |x: f64| on_line(x, blur) && !on_line(x, -blur);
            let to = frame.view_proj.as_dmat4() * (hit - origin).extend(1.0);
            // what lies outside the picture is the lit surround instead
            let outside = to.x.abs().max(to.y.abs()) > to.w;
            if outside || edge(hit.x) || edge(hit.z) {
                continue;
            }
            all += 1;
            let want = on_line(hit.x, 0.0) || on_line(hit.z, 0.0);
            same += usize::from(red == want);
        }
    }
    assert!(all > 5000, "the ball covers only {all} pixels");
    same as f64 / all as f64
}

/// Invariant: a clear ball bends the lines behind it as Snell's law says:
/// pixel by pixel the picture shows a line where a ray traced through
/// the ball by hand meets one. Breaks when the way out of the body is
/// found wrong (refract.wgsl's steps), when a normal, an index or a
/// matrix is the wrong one, or when the picture behind is read beside
/// its place. No reference picture would tell a wrong bend from a right
/// one; that the same picture does not fit another index shows the check
/// can fail.
#[test]
fn a_glass_ball_bends_the_lines_behind_it_as_snell_says() {
    use murmel_engine::Projection;
    for (projection, index) in [
        (Projection::Perspective, 1.5),
        (Projection::Orthographic, 1.5),
        (Projection::Perspective, 1.333),
    ] {
        let s = ball_before_a_grid(index as f32, projection);
        let shot = render_session(&s, 480, 320).unwrap();
        let right = agreement(&s, &shot.rgba, index);
        let wrong = agreement(&s, &shot.rgba, index + 0.1);
        println!(
            "{projection:?} {index}: {right:.4}, as {}: {wrong:.4}",
            index + 0.1
        );
        assert!(right > 0.95, "{projection:?} {index}: {right:.4}");
        assert!(wrong < right - 0.03, "{wrong:.4} as {}", index + 0.1);
    }
}

/// Invariant: clear bodies behind one another all show, each through the
/// ones before it, and so does what is see-through behind them: of three
/// balls in a row, clear, amber and clear, with a white sheet at 40 %
/// last, the first one's disc shows amber as light as the sheet makes it; the head light bends
/// nothing and draws them by their opacity; and on a see-through
/// background the first ball lets the background through in the middle
/// and mirrors light at its rim. Breaks when the layers behind the
/// nearest are lost (their depths are not told apart, the pictures are
/// taken in the wrong order), when the see-through faces are drawn after
/// the clear ones, or when the background is filled in. The ball before
/// a grid has one clear body and a background.
#[test]
fn clear_bodies_show_through_one_another() {
    use murmel_engine::look::{Environment, Material, Preset};
    let moved = |y: f32, r: f32| {
        let mut b = ball(64);
        for p in b.iter_mut().flatten() {
            *p = [p[0] * r, p[1] * r + y, p[2] * r];
        }
        b
    };
    let sheet = {
        let c = |x: f32, z: f32| [1.5 * x, 7.0, 1.5 * z];
        vec![
            [c(-1.0, -1.0), c(1.0, -1.0), c(1.0, 1.0)],
            [c(-1.0, -1.0), c(1.0, 1.0), c(-1.0, 1.0)],
        ]
    };
    // plates and not balls would do for the order; balls also turn the
    // picture about, so a layer drawn unbent shows
    let glass = Preset::Glass.material();
    let amber = Material {
        tint_depth: Some(2.0),
        ..Preset::Syrup.material()
    };
    let faint = Material {
        opacity: 0.4,
        color: Some(murmel_engine::theme::Rgb([0xFF; 3])),
        ..Material::default()
    };
    let scene = |back: bool| {
        let mut shapes = vec![("first.stl", moved(0.0, 1.0), glass)];
        if back {
            shapes.push(("second.stl", moved(2.5, 0.5), amber));
            shapes.push(("third.stl", moved(4.5, 0.5), glass));
            shapes.push(("sheet.stl", sheet.clone(), faint));
        }
        let mut s = lit_shapes(shapes);
        s.display.render_mode = RenderMode::Shaded;
        s.camera.set_standard(StandardView::FRONT);
        s.redraw();
        s.fit();
        s
    };
    let mut s = scene(true);
    check_session("clear-bodies", &s);
    let shot = render_session(&s, 480, 320).unwrap();
    let share = |shot: &murmel_render::Shot, f: &dyn Fn(&[u8; 4]) -> bool| {
        let all = shot.rgba.as_chunks::<4>().0;
        all.iter().filter(|p| f(p)).count() as f64 / all.len() as f64
    };
    // amber, and lit from behind: the background alone is under 70
    let amber = |p: &[u8; 4]| {
        let [r, g, b, _] = p.map(i32::from);
        r > 100 && r > g + 20 && g > b + 15
    };
    let seen = share(&shot, &amber);
    assert!(seen > 0.004, "amber on {:.2} %", 100.0 * seen);

    s.look.environment = Environment::HeadLight;
    let flat = render_session(&s, 480, 320).unwrap();
    s.look.environment = Environment::Studio;
    for m in s.display.materials.values_mut() {
        m.refraction = None;
    }
    s.look.environment = Environment::HeadLight;
    let same = render_session(&s, 480, 320).unwrap();
    assert_eq!(flat.rgba, same.rgba, "the head light bends nothing");

    let alone = render_session_with(
        &scene(false),
        &Shoot {
            transparent: true,
            ..Shoot::new(480, 320)
        },
    )
    .unwrap();
    let alpha = |x: usize, y: usize| alone.rgba[4 * (y * 480 + x) + 3];
    assert_eq!(alpha(2, 2), 0);
    assert!(alpha(240, 160) < 90, "{} in the middle", alpha(240, 160));
    let most = (0..480).map(|x| alpha(x, 160)).max().unwrap();
    assert!(most > 200, "{most} at the rim");
}

/// Keep rule: the invariant is the picture of liquids in their materials:
/// the two-phase jet and pool as water in the studio with their thread
/// whole, and the SPH liquid as oil beside its walls. The mesh's faces
/// and the particles' sheet have pipelines of their own, and only here
/// is a liquid drawn clear; a pool with no light through it, a lost
/// thread or a flat oil move pixels.
#[test]
fn liquids_as_water_and_oil() {
    use murmel_engine::look::{Environment, Preset};
    let mut s = Session::new(Tokens::builtin().unwrap());
    s.viewport = [480.0, 320.0];
    s.open(&root().join("test-fixtures/two-phase/jet.vtu"))
        .unwrap();
    s.camera.set_standard(StandardView::ISO);
    s.fit();
    s.display.mesh_look = murmel_engine::MeshLook::Outline;
    let l = murmel_engine::liquid::Liquid::new("volume_fraction");
    s.display.liquid = Some(l);
    s.look.environment = Environment::Studio;
    s.display
        .materials
        .insert(murmel_engine::Item::Liquid, Preset::Water.material());
    s.redraw();
    assert!(s.clear_bodies());
    check_session("liquid-water", &s);

    let mut p = particle_session("oil", false, |v| {
        v.form = murmel_engine::particles::Form::Surface;
        v.show = murmel_engine::particles::Show::All;
        v.color = None;
        v.material = Some(Preset::Oil.material());
    });
    p.look.environment = Environment::Studio;
    check_session("particles-oil", &p);
}

/// `s` ray traced at 480 x 320.
fn traced(s: &Session, trace: murmel_render::Trace) -> murmel_render::Shot {
    let shoot = murmel_render::Shoot {
        trace: Some(trace),
        ..murmel_render::Shoot::new(480, 320)
    };
    render_session_with(s, &shoot).unwrap()
}

/// Invariant: a traced picture neither loses nor makes light: everything
/// white in light that is white from everywhere stays white to 1 %,
/// whatever it is made of: matte, plastic, rough and polished metal, a
/// clear coat, glass, frosted glass, a floor, and each of them in the
/// light of the others. Breaks when a lobe is weighted by the wrong
/// chance, when what the facets lose is not given back, when light ends
/// in a corner or an interface, or when a path stops too early; a
/// picture in the studio's light would only look a little darker.
#[test]
fn a_white_scene_in_white_light_stays_white() {
    use murmel_engine::look::{Material, Preset};
    let made = [
        Preset::Matte.material(),
        Preset::Plastic.material(),
        Preset::Chrome.material(),
        Material {
            metallic: 1.0,
            roughness: 0.8,
            ..Material::default()
        },
        Material {
            metallic: 1.0,
            roughness: 0.35,
            ..Material::default()
        },
        Material {
            metallic: 0.5,
            roughness: 0.5,
            clearcoat: 1.0,
            clearcoat_roughness: 0.2,
            ..Material::default()
        },
        Preset::Glass.material(),
        Material {
            roughness: 0.5,
            ..Preset::Glass.material()
        },
    ];
    let names: Vec<String> = (0..made.len()).map(|k| format!("white-{k}.stl")).collect();
    let shapes = made
        .into_iter()
        .enumerate()
        .map(|(k, m)| {
            let mut b = ball(48);
            for p in b.iter_mut().flatten() {
                *p = [
                    p[0] + 2.2 * (k % 4) as f32,
                    p[1],
                    p[2] + 2.2 * (k / 4) as f32,
                ];
            }
            (names[k].as_str(), b, m)
        })
        .collect();
    let mut s = lit_shapes(shapes);
    s.look.smooth = true;
    s.look.floor.shown = true;
    s.camera.set_standard(StandardView::FRONT);
    s.redraw();
    s.fit();
    let white = murmel_render::Trace {
        white: true,
        ..murmel_render::Trace::new(64)
    };
    let shot = traced(&s, white);
    // an eighth of the light goes to the screen
    let linear = |c: u8| ((f64::from(c) / 255.0 + 0.055) / 1.055).powf(2.4) / 0.125;
    let mut worst: f64 = 0.0;
    for (j, i) in (0..8).flat_map(|j| (0..12).map(move |i| (j, i))) {
        let mut sum = 0.0;
        for y in 40 * j..40 * (j + 1) {
            for x in 40 * i..40 * (i + 1) {
                sum += linear(shot.rgba[4 * (y * 480 + x) + 1]);
            }
        }
        let mean: f64 = sum / 1600.0;
        if (mean - 1.0).abs() > (worst - 1.0).abs() || worst == 0.0 {
            worst = mean;
        }
    }
    println!("farthest from white: {worst:.4}");
    assert!((worst - 1.0).abs() < 0.01, "{worst:.4}");
}

/// Invariant: traced, a glass ball bends the lines behind it as Snell's
/// law says, in both projections and for glass and water. Breaks when an
/// index is taken the wrong way round, a ray starts on the wrong side of
/// its face, or the eye's rays are not the live picture's. The live
/// picture's own test cannot see it: the tracer finds the way by itself.
#[test]
fn a_traced_glass_ball_bends_light_as_snell_says() {
    use murmel_engine::Projection;
    for (projection, index) in [
        (Projection::Perspective, 1.5),
        (Projection::Orthographic, 1.333),
    ] {
        let s = ball_before_a_grid(index as f32, projection);
        let shot = traced(&s, murmel_render::Trace::new(16));
        let right = agreement(&s, &shot.rgba, index);
        let wrong = agreement(&s, &shot.rgba, index + 0.1);
        println!(
            "{projection:?} {index}: {right:.4}, as {}: {wrong:.4}",
            index + 0.1
        );
        assert!(right > 0.98, "{projection:?} {index}: {right:.4}");
        assert!(wrong < right - 0.03, "{wrong:.4} as {}", index + 0.1);
    }
}

/// Invariant: traced, every face coloured by a field shows the very
/// colour it has in the live picture, which the legend names, whatever
/// the light (the studio's here), cut faces included; and off the model
/// a picture with a transparent background holds nothing. Breaks when
/// such faces are lit or tone mapped, or when a cut is not taken into
/// the search tree. The live field pictures do not see the tracer.
#[test]
fn a_traced_field_keeps_the_colours_of_the_live_picture() {
    let mut s = field_session("velocity", murmel_mesh::Component::Magnitude);
    s.look.environment = murmel_engine::look::Environment::Studio;
    s.look.shadows.ground = false;
    s.display.render_mode = RenderMode::Shaded;
    s.display.mesh_look = murmel_engine::MeshLook::Faces;
    s.display.field_styles.insert(
        "velocity".into(),
        murmel_engine::FieldStyle {
            mode: murmel_engine::FieldMode::Flat,
            map: Some("viridis".into()),
            ..Default::default()
        },
    );
    let b = s.mesh.as_ref().unwrap().mesh.bounds();
    s.display.clips = vec![Clip {
        targets: Default::default(),
        origin: b.center(),
        normal: [1.0, 0.0, 0.0],
        mode: ClipMode::Flat,
        enabled: true,
    }];
    s.redraw();
    let shoot = Shoot {
        transparent: true,
        trace: Some(murmel_render::Trace::new(4)),
        ..Shoot::new(480, 320)
    };
    let traced = render_session_with(&s, &shoot).unwrap();
    let live = render_session_with(
        &s,
        &Shoot {
            trace: None,
            ..shoot
        },
    )
    .unwrap();
    let (mut on, mut off, mut right) = (0, 0, 0);
    let pixels = |shot: &'_ murmel_render::Shot| shot.rgba.as_chunks::<4>().0.to_vec();
    for (t, l) in pixels(&traced).iter().zip(&pixels(&live)) {
        match (t[3], l[3]) {
            (0, 0) => off += 1,
            (255, 255) => {
                on += 1;
                right += usize::from((0..3).all(|k| t[k].abs_diff(l[k]) <= 3));
            }
            _ => {}
        }
    }
    assert!(on > 10_000 && off > 20_000, "{on} on, {off} off the model");
    let share = f64::from(right as u32) / f64::from(on);
    // the rest lies across an edge between two cells
    assert!(share > 0.9, "{:.1} % in the live colours", 100.0 * share);
}

/// Invariant: a traced picture drawn in parts is the picture drawn
/// whole, pixel by pixel, and one that is told to stop ends with
/// RENDER008. Breaks when the random numbers or the eye's rays go by the
/// part's own pixels (seams in large pictures), or when Stop is only
/// asked at the end. The live picture's tiles are drawn another way.
#[test]
fn a_traced_picture_in_tiles_has_no_seams_and_stops() {
    let s = ball_before_a_grid(1.5, murmel_engine::Projection::Perspective);
    let (w, h) = (240u32, 160u32);
    let shoot = Shoot {
        trace: Some(murmel_render::Trace::new(4)),
        ..Shoot::new(w, h)
    };
    let whole = render_session_with(&s, &shoot).unwrap();
    let mut others = 0;
    for (x, wide) in [(0, 130), (130, 110)] {
        let part = Shoot {
            width: wide,
            tile: Some(murmel_render::Tile {
                full: [w, h],
                origin: [x, 0],
            }),
            ..shoot
        };
        let part = render_session_with(&s, &part).unwrap();
        for y in 0..h {
            let at = |x: u32, w: u32| (4 * (y * w + x)) as usize;
            let here = &part.rgba[at(0, wide)..at(wide, wide)];
            let there = &whole.rgba[at(x, w)..at(x, w) + here.len()];
            let far = |(a, b): (&[u8; 4], &[u8; 4])| (0..3).any(|k| a[k].abs_diff(b[k]) > 2);
            others += here
                .as_chunks::<4>()
                .0
                .iter()
                .zip(there.as_chunks::<4>().0)
                .filter(|p| far(*p))
                .count();
        }
    }
    // rays that only just meet or miss an edge may fall otherwise
    println!("{others} of {} pixels differ", w * h);
    assert!(others < (w * h / 200) as usize, "{others} pixels differ");
    let mut asked = 0;
    let stopped = murmel_render::with_offscreen(|o| {
        o.shoot_watched(&s, &shoot, &mut |_| {
            asked += 1;
            false
        })
        .map(|_| ())
    })
    .unwrap();
    assert_eq!(stopped.unwrap_err().code, "RENDER008");
    assert_eq!(asked, 1, "asked again after it was told to stop");
}

/// Two balls, matte and mirror, under a sky of the test's own: red to
/// the left, blue to the right, brighter above, with a sun to the front
/// left.
fn under_a_sky(name: &str, sun: f32) -> Session {
    use murmel_engine::look::{Environment, Preset};
    let beside = |x: f32| {
        let mut b = ball(64);
        b.iter_mut().flatten().for_each(|p| p[0] += x);
        b
    };
    let mut s = lit_shapes(vec![
        ("sky-matte.stl", beside(-1.1), Preset::Matte.material()),
        ("sky-mirror.stl", beside(1.1), Preset::Chrome.material()),
    ]);
    let size = [512usize, 256usize];
    let (a, e) = (-40.0f32.to_radians(), 35.0f32.to_radians());
    let at = [a.sin() * e.cos(), e.sin(), a.cos() * e.cos()];
    let texels: Vec<[f32; 3]> = (0..size[0] * size[1])
        .map(|i| {
            let a = ((i % size[0]) as f32 + 0.5) / size[0] as f32 * std::f32::consts::TAU
                - std::f32::consts::PI;
            let t = ((i / size[0]) as f32 + 0.5) / size[1] as f32 * std::f32::consts::PI;
            let d = [t.sin() * a.sin(), t.cos(), -t.sin() * a.cos()];
            let near = d[0] * at[0] + d[1] * at[1] + d[2] * at[2];
            if near > 1.5f32.to_radians().cos() {
                return [sun; 3];
            }
            let up = 1.0 + 0.5 * d[1];
            [up * (0.5 - 0.35 * d[0]), 0.4 * up, up * (0.5 + 0.35 * d[0])]
        })
        .collect();
    let dir = std::env::temp_dir().join(format!("murmel-sky-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("own.hdr");
    murmel_engine::sky::write(&path, size, &texels).unwrap();
    s.sky = Some(std::sync::Arc::new(
        murmel_engine::sky::Sky::read(&path).unwrap(),
    ));
    std::fs::remove_dir_all(&dir).unwrap();
    s.look.environment = Environment::Sky;
    s.look.smooth = true;
    s.look.sky_behind = true;
    s.look.exposure = -0.5;
    s.camera.set_standard(StandardView::FRONT);
    s.redraw();
    s.fit();
    s
}

/// Invariant: a sky of your own lights the live and the ray-traced
/// picture alike: matte and mirror surfaces take the same colours from
/// it, with a sun and without, the mirror shows the side it faces, and
/// the sky behind the model is the same picture. Breaks when the sky is
/// turned or mirrored in one of them, when the sun counts twice or not
/// at all, or when rays are weighted by another chance than they were
/// sent with; each picture alone would look plausible.
#[test]
fn an_own_sky_lights_both_pictures_alike() {
    for sun in [0.4, 900.0] {
        let s = under_a_sky(&format!("{sun}"), sun);
        assert_eq!(s.sky.as_ref().unwrap().sun.is_some(), sun > 1.0);
        let live = render_session(&s, 480, 320).unwrap();
        let far = traced(&s, murmel_render::Trace::new(64));
        let mean = |p: &murmel_render::Shot, i: usize, j: usize| -> [f64; 3] {
            let mut sum = [0.0; 3];
            for y in 20 * j..20 * (j + 1) {
                for x in 20 * i..20 * (i + 1) {
                    (0..3).for_each(|k| sum[k] += f64::from(p.rgba[4 * (y * 480 + x) + k]));
                }
            }
            sum.map(|s| s / 400.0)
        };
        // (not where the traced balls see each other, which the live
        // picture leaves out)
        let mut worst = (0.0f64, 0, 0);
        for (j, i) in (0..16).flat_map(|j| (0..24).map(move |i| (j, i))) {
            let (a, b) = (mean(&live, i, j), mean(&far, i, j));
            let off = (0..3).map(|k| (a[k] - b[k]).abs()).fold(0.0, f64::max);
            if off > worst.0 && !(9..=14).contains(&i) {
                worst = (off, i, j);
            }
        }
        println!("sun {sun}: farthest apart {worst:?}");
        assert!(worst.0 < 12.0, "sun {sun}: {worst:?}");
        // red from the left, blue from the right, in the mirror too
        let (left, right) = (mean(&live, 14, 8), mean(&live, 21, 8));
        assert!(left[0] > 1.5 * left[2] && right[2] > 1.5 * right[0]);
    }
}

/// Invariant: particles drawn as a clear liquid show in the live picture
/// under a sky of their own: the pipelines of clear particles hold every
/// texture they name on a graphics card of the smallest limits. Breaks
/// when a texture is added to the picture's first bind group and not left
/// out of the clear bodies' (`CLEAR_LEAVES_OUT`); clear meshes need one
/// texture less and the traced picture none of them.
#[test]
fn clear_particles_hold_their_textures_under_a_sky() {
    let sky = under_a_sky("clear", 900.0);
    let mut s = particle_session("clear", false, |v| {
        v.form = murmel_engine::particles::Form::Surface;
        v.color = None;
    });
    s.sky = sky.sky;
    s.look = sky.look;
    s.redraw();
    let of = |s: &Session| render_session(s, 240, 160).unwrap().rgba;
    let solid = of(&s);
    let m = murmel_engine::look::Preset::Water.material();
    s.particles.as_mut().unwrap().set_material(Some(m));
    s.redraw();
    let other = (solid.as_chunks::<4>().0.iter())
        .zip(of(&s).as_chunks::<4>().0)
        .filter(|(a, b)| a[..3] != b[..3])
        .count();
    assert!(other > 1000, "{other} pixels of the liquid changed");
}

/// Invariant: a spray parcel is a whole sphere in a traced picture: its
/// outline covers a disc's pixels, where the twenty facets of the window
/// leave out a tenth of them. Breaks when the parcels' triangles are
/// traced, or a sphere takes the wrong centre, radius or colour; the
/// parcels' own test only draws the live picture.
#[test]
fn a_traced_parcel_is_a_whole_sphere() {
    let mut s = Session::new(Tokens::builtin().unwrap());
    s.viewport = [480.0, 320.0];
    let p = murmel_mesh::Parcels {
        points: vec![[0.0; 3], [0.1, 0.0, 0.0]],
        ..Default::default()
    };
    let mut v = murmel_engine::parcel::ParcelView::new("two.vtkhdf".into());
    v.scale = 60.0;
    s.display.parcels = Some(v);
    s.display.parcel_data = Some(std::sync::Arc::new(p));
    s.look.environment = murmel_engine::look::Environment::SoftBox;
    s.look.shadows.ground = false;
    s.camera.projection = murmel_engine::Projection::Orthographic;
    s.camera.set_standard(StandardView::FRONT);
    s.redraw();
    s.fit();
    let radius = {
        let (d, m) = (&s.display, s.mesh_or_empty());
        let (v, p) = (d.parcels.as_ref().unwrap(), d.parcel_data.as_ref().unwrap());
        v.radius(m, p)
    };
    s.camera.zoom(3.0, None, 1.5);
    let half = s.camera.half_height();
    assert!(2.0 * radius < 0.1, "the two stand apart");
    let count = |trace: bool| {
        let shoot = murmel_render::Shoot {
            trace: trace.then(|| murmel_render::Trace::new(16)),
            transparent: true,
            ..murmel_render::Shoot::new(480, 320)
        };
        let shot = render_session_with(&s, &shoot).unwrap();
        let cover: f64 = shot
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| f64::from(p[3]) / 255.0)
            .sum();
        cover * (2.0 * half / 320.0).powi(2) / (2.0 * std::f64::consts::PI * radius * radius)
    };
    let (live, far) = (count(false), count(true));
    println!("of two discs: live {live:.3}, traced {far:.3}");
    assert!((far - 1.0).abs() < 0.01, "{far:.3}");
    assert!(live < 0.95);
}

/// A flame with smoke above it from two fields, as the live picture
/// shows them: the flame's colour goes from red at its rim to orange
/// inside, the smoke darkens what is behind it, and the box's
/// edges before the gas stay sharp. The tests of the law of light use an
/// even gas and no colour of a temperature; the wrong place of the grid,
/// a mirrored axis or a lost black body colour moves pixels only here.
#[test]
fn a_flame_and_its_smoke() {
    use murmel_engine::calc::Formula;
    use murmel_engine::gas::{Detail, Gas, Kind, Part, Start};
    let mut s = Session::new(Tokens::builtin().unwrap());
    s.viewport = [480.0, 320.0];
    s.open(&root().join("test-fixtures/two-phase/jet.vtu"))
        .unwrap();
    let wide = "((z - 0.006) ^ 2 + (y - 0.005) ^ 2)";
    for (name, formula) in [
        (
            "temperature",
            format!("300 + 1900 * exp(-{wide} / (0.001 + 0.1 * x) ^ 2) * max(0, 1 - x / 0.02)"),
        ),
        (
            "soot",
            format!("exp(-{wide} / (0.001 + 0.13 * x) ^ 2) * max(0, x - 0.01) / 0.01"),
        ),
    ] {
        s.calculate(Formula {
            name: name.into(),
            formula,
            unit: None,
        })
        .unwrap();
    }
    let mut g = Gas::new(Detail::Normal);
    for (k, name, from, to) in [
        (Kind::Fire, "temperature", 900.0, 2200.0),
        (Kind::Smoke, "soot", 0.0, 1.0),
    ] {
        let (amount, power, color) = Start::default().of(k);
        *g.part_mut(k) = Some(Part {
            field: murmel_engine::FieldChoice {
                name: name.into(),
                component: murmel_mesh::Component::Magnitude,
            },
            from,
            to,
            enabled: true,
            power,
            amount,
            color,
            temperature: None,
        });
    }
    s.display.gas = Some(g);
    s.display.mesh_look = murmel_engine::MeshLook::Outline;
    s.camera.set_standard(StandardView::ISO);
    s.fit();
    s.redraw();
    check_session("flame-and-smoke", &s);
}

/// The channel of `field_session` seen from the front in parallel light,
/// full of a gas that is as strong everywhere.
fn gas_session(kind: murmel_engine::gas::Kind, amount: f64, color: [u8; 3]) -> Session {
    use murmel_engine::gas::{Detail, Gas, Part};
    let mut s = field_session("pressure", murmel_mesh::Component::Magnitude);
    s.display.color_by = ColorBy::Solid;
    let mut g = Gas::new(Detail::Normal);
    *g.part_mut(kind) = Some(Part {
        field: s.display.field.clone().unwrap(),
        from: -1e9,
        to: -1e8,
        enabled: true,
        power: 1.0,
        amount,
        color: murmel_engine::theme::Rgb(color),
        temperature: None,
    });
    s.display.gas = Some(g);
    s.camera.projection = murmel_engine::Projection::Orthographic;
    s.camera.set_standard(StandardView::FRONT);
    s.redraw();
    s.fit();
    s
}

/// `s` with a gas that is nowhere.
fn without_gas(s: &Session) -> Session {
    let mut s = s.clone();
    for k in murmel_engine::gas::Kind::ALL {
        if let Some(p) = s.display.gas.as_mut().unwrap().part_mut(k) {
            (p.from, p.to) = (1e8, 1e9);
        }
    }
    s
}

/// The mean of the picture's middle, in linear light.
fn middle(rgba: &[u8]) -> [f64; 3] {
    let linear = |c: u8| ((f64::from(c) / 255.0 + 0.055) / 1.055).powf(2.4);
    let mut sum = [0.0; 3];
    for y in 152..168 {
        for x in 226..254 {
            for (k, to) in sum.iter_mut().enumerate() {
                *to += linear(rgba[4 * (y * 480 + x) + k]);
            }
        }
    }
    sum.map(|v| v / (16.0 * 28.0))
}

/// How deep the channel is from the front, in lengths of its longest
/// side.
fn depth_of(s: &Session) -> f64 {
    let b = s.mesh.as_ref().unwrap().mesh.bounds();
    let side = [0, 1, 2].map(|k| b.max[k] - b.min[k]);
    side[1] / side[0].max(side[1]).max(side[2])
}

/// Invariant: an even gas lets through the share of light the law of
/// Beer and Lambert says, and shines as its light summed over the way
/// says, in the live picture and the traced one alike. Breaks when a
/// density is taken per step or per grid cell, when a collision is thrown
/// with the wrong chance, or when light given before one counts twice. A
/// reference picture would only show that nothing changed.
#[test]
fn an_even_gas_follows_the_law_of_light() {
    use murmel_engine::gas::Kind;
    let amount = 0.3;
    let smoke = gas_session(Kind::Smoke, amount, [0; 3]);
    let bare = without_gas(&smoke);
    let trace = || murmel_render::Trace::new(64);
    let live = |s: &Session| middle(&render_session(s, 480, 320).unwrap().rgba);
    let lets = (-10.0 * amount * depth_of(&smoke)).exp();
    println!("lets {lets:.3} through");
    assert!((0.1..0.9).contains(&lets));
    let (before, want) = (live(&bare), live(&bare).map(|v| v * lets));
    assert!(before[2] > 0.001);
    for (name, got) in [
        ("live", live(&smoke)),
        ("traced", middle(&traced(&smoke, trace()).rgba)),
    ] {
        for k in 0..3 {
            let off = got[k] / want[k] - 1.0;
            assert!(off.abs() < 0.08, "{name} {k}: {got:?} {want:?}");
        }
    }
    // a faint light is shown as it is, over the backdrop
    let bright = 0.05;
    let glow = gas_session(Kind::Glow, bright, [0, 255, 0]);
    let want = before[1] + 10.0 * bright * depth_of(&glow);
    for (name, got) in [
        ("live", live(&glow)),
        ("traced", middle(&traced(&glow, trace()).rgba)),
    ] {
        println!("{name}: glow {:.4}, {want:.4} wanted", got[1]);
        assert!((got[1] / want - 1.0).abs() < 0.12, "{name}: {got:?} {want}");
        assert!((got[0] / before[0] - 1.0).abs() < 0.05, "{name}: {got:?}");
    }
}

/// Invariant: a white fog in light that is white from everywhere cannot
/// be seen, however dense it is, and no light is lost where it meets
/// walls and glass. Breaks when the phase function and its chance differ,
/// when a path ends in the fog, or when fog between a surface and a lamp
/// is counted wrongly.
#[test]
fn white_fog_in_white_light_stays_white() {
    let mut s = gas_session(murmel_engine::gas::Kind::Fog, 8.0, [255; 3]);
    s.camera.projection = murmel_engine::Projection::Perspective;
    s.camera.set_standard(StandardView::ISO);
    s.look.floor.shown = true;
    s.display.render_mode = RenderMode::Shaded;
    s.redraw();
    s.fit();
    let white = murmel_render::Trace {
        white: true,
        ..murmel_render::Trace::new(36)
    };
    let shot = traced(&s, white);
    let linear = |c: u8| ((f64::from(c) / 255.0 + 0.055) / 1.055).powf(2.4) / 0.125;
    let mean = (shot.rgba.as_chunks::<4>().0.iter())
        .map(|p| linear(p[1]))
        .sum::<f64>()
        / (480.0 * 320.0);
    println!("mean {mean:.4}");
    assert!((mean - 1.0).abs() < 0.01, "{mean}");
}

/// Invariant: thin fog looks the same live, where light is sent on once,
/// and traced; a plane that cuts the gas cuts it in both pictures.
/// Breaks when the live picture weighs a lamp or the sky otherwise than
/// the rays find them, or a cut is turned round in one of the two.
#[test]
fn thin_fog_is_lit_and_cut_alike_live_and_traced() {
    let mut s = gas_session(murmel_engine::gas::Kind::Fog, 0.1, [255; 3]);
    s.look.environment = murmel_engine::look::Environment::SoftBox;
    s.look.shadows.ground = false;
    s.redraw();
    let live = middle(&render_session(&s, 480, 320).unwrap().rgba);
    let rays = middle(&traced(&s, murmel_render::Trace::new(100)).rgba);
    println!("live {live:?} traced {rays:?}");
    for k in 0..3 {
        assert!((live[k] / rays[k] - 1.0).abs() < 0.2, "{live:?} {rays:?}");
    }
    let bare = without_gas(&s);
    let without = middle(&render_session(&bare, 480, 320).unwrap().rgba);
    assert!(live[1] > 1.3 * without[1], "{live:?} {without:?}");
    // cut at the middle of the channel: the right half goes
    let b = s.mesh.as_ref().unwrap().mesh.bounds();
    let c = [0, 1, 2].map(|k| 0.5 * (b.min[k] + b.max[k]) - if k == 0 { 0.2 } else { 0.0 });
    s.display.clips.push(murmel_engine::Clip {
        targets: murmel_engine::targets::Targets::All,
        origin: c,
        normal: [1.0, 0.0, 0.0],
        mode: murmel_engine::ClipMode::Crinkle,
        enabled: true,
    });
    s.redraw();
    let without = middle(&render_session(&without_gas(&s), 480, 320).unwrap().rgba);
    for got in [
        middle(&render_session(&s, 480, 320).unwrap().rgba),
        middle(&traced(&s, murmel_render::Trace::new(64)).rgba),
    ] {
        assert!(
            (got[1] / without[1] - 1.0).abs() < 0.05,
            "{got:?} {without:?}"
        );
    }
}
