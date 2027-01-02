use std::path::{Path, PathBuf};

use murmel_engine::{Session, Tokens};
use serde_json::json;

use crate::{call, codes, markdown, tools};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn session() -> Session {
    let mut s = Session::new(Tokens::builtin().unwrap());
    s.config_dir = None;
    s
}

/// Invariant: docs/tools.md is what `murmel commands --markdown` prints.
/// Regenerate with `cargo run -p murmel-cli -- commands --markdown > docs/tools.md`.
#[test]
fn tools_md_is_up_to_date() {
    let doc = std::fs::read_to_string(root().join("docs/tools.md")).unwrap_or_default();
    assert!(
        doc == markdown(),
        "docs/tools.md is out of date; run `cargo run -p murmel-cli -- commands --markdown > docs/tools.md`"
    );
}

/// Invariant: ids are unique `area.verb`, and every code a crate can report
/// is registered once (the mesh and render codes join the tools' own).
#[test]
fn ids_and_codes_are_unique() {
    let mut ids: Vec<_> = tools().iter().map(|t| t.id).collect();
    assert!(ids.iter().all(|i| i.split('.').count() == 2));
    ids.sort_unstable();
    let n = ids.len();
    ids.dedup();
    assert_eq!(ids.len(), n);
    let mut c: Vec<_> = codes().iter().map(|c| c.code).collect();
    c.sort_unstable();
    let n = c.len();
    c.dedup();
    assert_eq!(c.len(), n);
    for src in [
        include_str!("tools.rs"),
        include_str!("patch.rs"),
        include_str!("porous.rs"),
        include_str!("particles.rs"),
        include_str!("look.rs"),
        include_str!("../../murmel-engine/src/patches.rs"),
        include_str!("../../murmel-mesh/src/vtu.rs"),
        include_str!("../../murmel-mesh/src/vtkhdf.rs"),
        include_str!("../../murmel-mesh/src/hdf5.rs"),
        include_str!("../../murmel-mesh/src/evidence.rs"),
        include_str!("../../murmel-render/src/lib.rs"),
    ] {
        for part in src.split('"').skip(1).step_by(2) {
            // Codes are an upper-case area and three digits: SET001,
            // TOOL001, FIELD001.
            let is_code = (6..=8).contains(&part.len())
                && part[..part.len() - 3]
                    .chars()
                    .all(|ch| ch.is_ascii_uppercase())
                && part[part.len() - 3..].chars().all(|ch| ch.is_ascii_digit());
            if is_code {
                assert!(crate::code(part).is_some(), "{part} is not registered");
            }
        }
    }
}

/// Invariant: an unknown tool and a bad input fail with TOOL001 and
/// TOOL002 and exit code 2; a tool that needs a mesh says VIEW001.
#[test]
fn failures_have_codes() {
    let mut s = session();
    let e = call("view.spin", json!({}), &mut s);
    assert_eq!((e.exit_code, e.diagnostics[0].code), (2, "TOOL001"));
    let e = call("view.zoom", json!({"factor": "big"}), &mut s);
    assert_eq!((e.exit_code, e.diagnostics[0].code), (2, "TOOL002"));
    let e = call("view.orbit", json!({"yaw": 3}), &mut s);
    assert_eq!(e.diagnostics[0].code, "TOOL002");
    let e = call("view.fit", json!({}), &mut s);
    assert_eq!((e.exit_code, e.diagnostics[0].code), (1, "VIEW001"));
    let e = call("mesh.open", json!({"path": "/no/such.vtu"}), &mut s);
    assert_eq!(e.diagnostics[0].code, "MESH001");
    let e = call("settings.set_theme", json!({"theme": "light"}), &mut s);
    assert_eq!(e.diagnostics[0].code, "SET001");
}

/// Invariant: the camera tools compose as the mouse uses them: open fits,
/// orbit turns, zoom scales the distance, a face view is orthographic.
#[test]
fn open_and_navigate() {
    let mut s = session();
    let path = root().join("test-fixtures/channel/foehncraft.vtu");
    let e = call("mesh.open", json!({"path": path}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["summary"]["cells"], 776);
    assert_eq!(e.result["evidence"]["cells"], 776);
    let d0 = s.camera.distance;
    let e = call(
        "view.zoom",
        json!({"factor": 0.5, "cursor_ndc": [0.2, 0.1]}),
        &mut s,
    );
    assert!(e.ok());
    assert!((s.camera.distance - 0.5 * d0).abs() < 1e-9);
    let y0 = s.camera.yaw_deg;
    let turntable = json!({"yaw_deg": 10, "style": "turntable"});
    assert!(call("view.orbit", turntable, &mut s).ok());
    assert!((s.camera.yaw_deg - y0 - 10.0).abs() < 1e-9);
    // The free orbit (the default) tilts over the top; the turntable
    // stops there.
    call("view.standard", json!({"view": "top"}), &mut s);
    assert!(call("view.orbit", json!({"pitch_deg": 20}), &mut s).ok());
    assert!(
        (s.camera.pitch_deg - 70.0).abs() < 1e-9,
        "{}",
        s.camera.pitch_deg
    );
    call("view.standard", json!({"view": "top"}), &mut s);
    let turntable = json!({"pitch_deg": 20, "style": "turntable"});
    assert!(call("view.orbit", turntable, &mut s).ok());
    assert_eq!(s.camera.pitch_deg, 90.0);
    let e = call("view.standard", json!({"view": "top"}), &mut s);
    assert_eq!(e.result["orthographic"], true);
    assert!(call("view.orbit", json!({"pitch_deg": -5}), &mut s).ok());
    assert!(!s.camera.is_orthographic());
    let e = call(
        "view.set_camera",
        json!({"projection": "orthographic"}),
        &mut s,
    );
    assert_eq!(e.result["orthographic"], true);
}

/// Invariant: settings tools write their files in the config folder and
/// refuse a binding table that binds one input twice.
#[test]
fn settings_write_files() {
    let dir = std::env::temp_dir().join(format!("murmel-settings-{}", std::process::id()));
    let mut s = session();
    s.config_dir = Some(dir.clone());
    let e = call("settings.set_bindings", json!({"preset": "apple"}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(s.navigation.preset, "apple");
    let text = std::fs::read_to_string(dir.join("navigation.toml")).unwrap();
    assert!(text.contains("apple"));
    let twice = json!({"bindings": [
        {"action": "orbit", "gesture": "drag", "button": "primary"},
        {"action": "pan", "gesture": "drag", "button": "primary"}
    ]});
    let e = call("settings.set_bindings", twice, &mut s);
    assert_eq!(e.diagnostics[0].code, "SET002");
    assert_eq!(s.navigation.preset, "apple");
    assert!(call("settings.set_theme", json!({"theme": "system"}), &mut s).ok());
    assert!(
        std::fs::read_to_string(dir.join("settings.toml"))
            .unwrap()
            .contains("system")
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// Invariant: settings.set_view_cube changes only the fields it is given,
/// is saved in settings.toml beside the theme and loads back, and refuses
/// an unknown placement or a distance out of range without a change.
/// Breaks when the cube's settings drop the theme (or the other way) or a
/// bad distance is stored; the engine tests check placement geometry only.
#[test]
fn view_cube_placement_is_saved() {
    let dir = std::env::temp_dir().join(format!("murmel-cube-{}", std::process::id()));
    let mut s = session();
    s.config_dir = Some(dir.clone());
    assert!(call("settings.set_theme", json!({"theme": "light"}), &mut s).ok());
    let e = call(
        "settings.set_view_cube",
        json!({"placement": "floating", "position": [40.0, 50.0]}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["view_cube"]["placement"], "floating");
    let e = call(
        "settings.set_view_cube",
        json!({"auto_hide": true, "distance_px": 80.0}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(s.view_cube.placement, murmel_engine::Placement::Floating);
    assert_eq!(s.view_cube.position, Some([40.0, 50.0]));
    let (st, _, problems) = murmel_engine::settings::load(&dir, false);
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(st.theme, murmel_engine::Theme::Light);
    assert_eq!(st.view_cube, s.view_cube);
    for bad in [
        json!({"placement": "middle"}),
        json!({"distance_px": -1.0}),
        json!({"distance_px": 5000.0}),
        json!({"position": [1.0]}),
        json!({"size": 3}),
    ] {
        let e = call("settings.set_view_cube", bad.clone(), &mut s);
        assert_eq!(e.diagnostics[0].code, "TOOL002", "{bad}");
        assert_eq!(s.view_cube, st.view_cube, "{bad}");
    }
    let e = call("settings.get", json!({}), &mut s);
    assert_eq!(e.result["view_cube"]["distance_px"], 80.0);
    let _ = std::fs::remove_dir_all(dir);
}

/// Invariant (the maintainer's words of 2026-11-24, "each configurable
/// value can be set interactively as default"): values saved by
/// settings.set_default, from an item (its values now; one at its
/// built-in value forgets the default) or given, are where new items of
/// their kind start, while items already open keep theirs; they are
/// saved in settings.toml beside the theme and load back; a field shown
/// for the first time takes the default field style, the view starts
/// from the default view; values tied to one mesh or field, items of the
/// mesh, unknown kinds and keys are refused; nothing here is an undo
/// step; reset forgets one value, a kind or all. Breaks when a tool that
/// adds items skips the defaults or a settings write drops them.
#[test]
fn defaults_start_new_items() {
    use murmel_engine::defaults::Kind;
    let dir = std::env::temp_dir().join(format!("murmel-defaults-{}", std::process::id()));
    let mut s = session();
    s.config_dir = Some(dir.clone());
    let path = root().join("test-fixtures/vtkhdf/channel_fields.vtkhdf");
    assert!(call("mesh.open", json!({ "path": path }), &mut s).ok());
    assert!(call("slice.set", json!({"axis": "z"}), &mut s).ok());
    let e = call(
        "arrows.set",
        json!({"density": 60, "length": "equal"}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    let steps = s.journal.undo.len();
    let e = call("settings.set_default", json!({"item": "arrows"}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["saved"]["density"], 60);
    assert_eq!(e.result["saved"]["length"], "equal");
    assert_eq!(e.result["saved"]["color"], "magnitude");
    assert!(
        e.result["forgot"]
            .as_array()
            .unwrap()
            .contains(&json!("scale"))
    );
    assert_eq!(s.journal.undo.len(), steps, "not an undo step");
    // New arrows start from them; the open ones keep theirs.
    assert!(call("arrows.clear", json!({}), &mut s).ok());
    let e = call("arrows.set", json!({}), &mut s);
    assert_eq!(e.result["arrows"]["density"], 60);
    assert_eq!(e.result["arrows"]["length"], "equal");
    let given = json!({"kind": "slice", "values": {"count": 3}});
    assert!(call("settings.set_default", given, &mut s).ok());
    assert_eq!(
        s.display.slices[0].count, 1,
        "an open slice keeps its count"
    );
    assert!(call("slice.set", json!({"new": true, "axis": "x"}), &mut s).ok());
    let new = s.display.slices[1];
    assert!(new.count == 3 && new.spacing > 0.0, "{new:?}");
    let given = json!({"kind": "clip", "values": {"mode": "flat"}});
    assert!(call("settings.set_default", given, &mut s).ok());
    assert!(call("clip.set", json!({"new": true, "axis": "y"}), &mut s).ok());
    assert_eq!(s.display.clips[0].mode, murmel_engine::ClipMode::Flat);
    // A field shown for the first time takes the default style; a field
    // with a style keeps it.
    let style = json!({"field": "pressure", "bands": 5, "mode": "banded"});
    assert!(call("field.style", style, &mut s).ok());
    let given = json!({"kind": "field_style", "values": {"mode": "banded", "bands": 9}});
    assert!(call("settings.set_default", given, &mut s).ok());
    let by = json!({"by": "field", "field": "k"});
    assert!(call("display.color_by", by, &mut s).ok());
    assert_eq!(s.display.style_of("k").bands, 9);
    let by = json!({"by": "field", "field": "pressure"});
    assert!(call("display.color_by", by, &mut s).ok());
    assert_eq!(s.display.style_of("pressure").bands, 5);
    // The view: taken from the session now.
    assert!(call("display.render_mode", json!({"mode": "wireframe"}), &mut s).ok());
    let e = call("settings.set_default", json!({"kind": "view"}), &mut s);
    assert_eq!(
        e.result["saved"]["render_mode"], "wireframe",
        "{:?}",
        e.result
    );
    // Saved beside the theme, and back.
    assert!(call("settings.set_theme", json!({"theme": "light"}), &mut s).ok());
    let (st, _, problems) = murmel_engine::settings::load(&dir, false);
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(st.defaults, s.defaults);
    assert_eq!(st.defaults.get(Kind::Arrows, "density"), Some(&json!(60)));
    let mut t = session();
    t.defaults = st.defaults.clone();
    murmel_engine::defaults::start_view(&mut t);
    assert_eq!(t.display.render_mode, murmel_engine::RenderMode::Wireframe);
    let e = call("settings.get", json!({}), &mut s);
    assert_eq!(e.result["defaults"]["slice"]["count"], 3);
    assert!(
        e.result["defaultable"]["arrows"]
            .as_array()
            .unwrap()
            .contains(&json!("density"))
    );
    // Refused, with nothing changed.
    for (bad, code) in [
        (
            json!({"kind": "arrows", "values": {"field": "pressure"}}),
            "SET003",
        ),
        (
            json!({"kind": "arrows", "values": {"density": 500}}),
            "SET003",
        ),
        (json!({"kind": "lava", "values": {}}), "SET003"),
        (json!({"item": "patch:inlet"}), "SET003"),
        (json!({"item": "arrows", "keys": ["field"]}), "SET003"),
        (json!({"item": "arrows", "kind": "arrows"}), "TOOL002"),
        (json!({"item": "stream:4"}), "TOOL002"),
        (json!({"kind": "slice"}), "TOOL002"),
        (json!({}), "TOOL002"),
    ] {
        let e = call("settings.set_default", bad.clone(), &mut s);
        assert_eq!(e.diagnostics[0].code, code, "{bad}");
        assert_eq!(s.defaults, st.defaults, "{bad}");
    }
    let e = call("settings.reset_default", json!({"key": "count"}), &mut s);
    assert_eq!(e.diagnostics[0].code, "TOOL002");
    let e = call(
        "settings.reset_default",
        json!({"kind": "arrows", "key": "density"}),
        &mut s,
    );
    assert_eq!(e.result["forgot"], 1);
    assert!(s.defaults.get(Kind::Arrows, "density").is_none());
    let e = call("settings.reset_default", json!({}), &mut s);
    assert!(e.ok() && s.defaults.is_empty());
    let (st, _, _) = murmel_engine::settings::load(&dir, false);
    assert!(st.defaults.is_empty());
    let _ = std::fs::remove_dir_all(dir);
}

/// Invariant: user mesh colours reach the tokens, are saved in
/// settings.toml beside the theme (neither setting drops the other) and
/// load back; a reset returns to the built-in colours; bad input is
/// refused without a change.
#[test]
fn colours_are_configurable_and_saved() {
    let dir = std::env::temp_dir().join(format!("murmel-colours-{}", std::process::id()));
    let mut s = session();
    s.config_dir = Some(dir.clone());
    let builtin = Tokens::builtin().unwrap();
    assert!(call("settings.set_theme", json!({"theme": "light"}), &mut s).ok());
    let e = call(
        "settings.set_colors",
        json!({"solid": "#112233", "role": {"inlet": "#445566"}}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(s.tokens.mesh.solid.hex(), "#112233");
    assert!(call("settings.set_theme", json!({"theme": "dark"}), &mut s).ok());
    let (st, _, problems) = murmel_engine::settings::load(&dir, false);
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(st.theme, murmel_engine::Theme::Dark);
    assert_eq!(st.colors.solid.map(|c| c.hex()).as_deref(), Some("#112233"));
    assert_eq!(st.colors.role["inlet"].hex(), "#445566");
    for bad in [
        json!({"solid": "green"}),
        json!({"role": {"door": "#000000"}}),
        json!({"edge_darken": 2.0}),
        json!({"solids": "#000000"}),
        json!({"reset": "yes"}),
    ] {
        let e = call("settings.set_colors", bad.clone(), &mut s);
        assert_eq!(e.diagnostics[0].code, "TOOL002", "{bad}");
        assert_eq!(s.tokens.mesh.solid.hex(), "#112233", "{bad}");
    }
    assert!(call("settings.set_colors", json!({"reset": true}), &mut s).ok());
    assert_eq!(s.tokens, builtin);
    let _ = std::fs::remove_dir_all(dir);
}

/// Invariant: display.set_color colours one item of the open mesh, shows
/// in the surface and in the display state, and null takes it back.
#[test]
fn item_colours_reach_the_surface() {
    let mut s = session();
    let channel = root().join("test-fixtures/channel/foehncraft.vtu");
    assert!(call("mesh.open", json!({"path": channel}), &mut s).ok());
    let solid = murmel_engine::Rgb::linear(s.tokens.mesh.solid);
    let red = murmel_engine::Rgb([255, 0, 0]).linear();
    let colours = |s: &murmel_engine::Session| s.mesh.as_ref().unwrap().surface.colors.clone();
    assert!(colours(&s).iter().all(|c| *c == solid));
    let e = call(
        "display.set_color",
        json!({"item": "patch:outlet", "color": "#FF0000"}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["colors"]["patch:outlet"], "#FF0000");
    let n = colours(&s).iter().filter(|c| **c == red).count();
    assert!(n > 0 && n < colours(&s).len());
    let e = call(
        "display.set_color",
        json!({"item": "patch:outlet", "color": null}),
        &mut s,
    );
    assert!(e.ok());
    assert!(colours(&s).iter().all(|c| *c == solid));
    let e = call(
        "display.set_color",
        json!({"item": "patch:nope", "color": "#FF0000"}),
        &mut s,
    );
    assert_eq!(e.diagnostics[0].code, "VIEW002");
}

/// Invariant: in colour mode patch every patch has a colour; one switched
/// off (display.color_switch) is drawn in the plain mesh colour and on
/// again in its own; a colour set on a patch is remembered by name, so
/// the next mesh with that patch starts from it; settings.patch_colors
/// lists and forgets the names. Breaks if the switch stops reaching the
/// surface, a toggle without `on` stops flipping, or the memory stops
/// carrying a colour from mesh to mesh.
#[test]
fn patch_colours_switch_off_and_carry_by_name() {
    let mut s = session();
    let channel = root().join("test-fixtures/channel/foehncraft.vtu");
    assert!(call("mesh.open", json!({"path": channel}), &mut s).ok());
    assert!(call("display.color_by", json!({"by": "patch"}), &mut s).ok());
    let solid = murmel_engine::Rgb::linear(s.tokens.mesh.solid);
    let colours = |s: &murmel_engine::Session| s.mesh.as_ref().unwrap().surface.colors.clone();
    let plain = |s: &murmel_engine::Session| colours(s).iter().filter(|c| **c == solid).count();
    assert_eq!(plain(&s), 0, "every patch has its own colour");
    let e = call(
        "display.color_switch",
        json!({"items": ["patch:outlet"], "on": false}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["color_off"], json!(["patch:outlet"]));
    assert!(e.result["patch_colors"]["patch:outlet"].is_string());
    let off = plain(&s);
    assert!(off > 0 && off < colours(&s).len());
    // Without `on`, each flips: back on.
    let e = call(
        "display.color_switch",
        json!({"items": ["patch:outlet"]}),
        &mut s,
    );
    assert_eq!(e.result["color_off"], json!([]));
    assert_eq!(plain(&s), 0);
    // By role and all; only patches switch.
    let e = call(
        "display.color_switch",
        json!({"all": true, "on": false}),
        &mut s,
    );
    assert_eq!(colours(&s).iter().filter(|c| **c != solid).count(), 0);
    assert!(e.result["switched"].as_u64().unwrap() > 1);
    // Undo puts the colours back.
    assert!(call("journal.undo", json!({}), &mut s).ok());
    assert_eq!(plain(&s), 0);
    for (bad, code) in [
        (json!({"items": ["mesh"]}), "VIEW002"),
        (json!({"role": "lava"}), "TOOL002"),
        (json!({}), "TOOL002"),
        (json!({"all": true, "role": "wall"}), "TOOL002"),
    ] {
        let e = call("display.color_switch", bad.clone(), &mut s);
        assert_eq!(e.diagnostics[0].code, code, "{bad}");
    }
    // A colour set is remembered by the patch's name...
    let e = call(
        "display.set_color",
        json!({"item": "patch:outlet", "color": "#123456"}),
        &mut s,
    );
    assert!(e.ok());
    let e = call("settings.patch_colors", json!({}), &mut s);
    assert_eq!(e.result["colors"]["outlet"], "#123456");
    assert!(e.result["file"].is_null(), "no file without the window");
    // ...and the next mesh with that patch starts from it.
    assert!(call("mesh.open", json!({"path": channel}), &mut s).ok());
    assert!(s.display.colors.is_empty());
    let e = call(
        "display.color_switch",
        json!({"items": ["patch:outlet"], "on": true}),
        &mut s,
    );
    assert_eq!(e.result["patch_colors"]["patch:outlet"], "#123456");
    // Forgotten, by name.
    let e = call(
        "settings.patch_colors",
        json!({"forget": ["outlet"]}),
        &mut s,
    );
    assert_eq!(e.result["forgotten"], 1);
    assert!(e.result["colors"].get("outlet").is_none());
}

/// Headless screenshot through the registry, as `murmel call` runs it.
#[test]
fn screenshot_writes_a_png() {
    let mut s = session();
    let out = root().join("target/render-test/tool-screenshot.png");
    std::fs::create_dir_all(out.parent().unwrap()).unwrap();
    let e = call(
        "view.screenshot",
        json!({"path": out, "width": 64, "height": 48,
               "mesh": root().join("test-fixtures/box/foehncraft.vtu"), "view": "iso"}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["files"][0], json!(out));
    let (w, h, _) = murmel_render::read_png(&out).unwrap();
    assert_eq!((w, h), (64, 48));
    let e = call("view.screenshot", json!({"path": out, "width": 0}), &mut s);
    assert_eq!(e.diagnostics[0].code, "RENDER003");
}

/// Invariant (export.image, the maintainer's cards of 2026-11-24): the
/// picture is the viewport times the scale; the legend (top left) and the
/// triad (bottom left) are drawn only when asked; a transparent picture
/// has alpha 0 where no mesh is and 255 on the mesh; the dpi is stored in
/// the PNG; the view is unchanged afterwards; bad settings and a missing
/// mesh are refused with their codes. Breaks when an option is ignored or
/// the overlays move; the render test checks how the overlays look.
#[test]
fn export_image_options() {
    let mut s = session();
    let dir = root().join("target/render-test");
    std::fs::create_dir_all(&dir).unwrap();
    let out = |n: &str| dir.join(format!("tool-export-{n}.png"));
    let e = call("export.image", json!({"path": out("none")}), &mut s);
    assert_eq!(e.diagnostics[0].code, "VIEW001");
    let channel = root().join("test-fixtures/channel/foehncraft.vtu");
    assert!(call("mesh.open", json!({"path": channel}), &mut s).ok());
    assert!(call("display.color_by", json!({"by": "patch"}), &mut s).ok());
    s.viewport = [320.0, 200.0];
    let camera = s.camera.clone();

    let e = call(
        "export.image",
        json!({"path": out("plain"), "scale": 2, "legend": false, "axes": false, "dpi": 300}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(
        (e.result["width"].clone(), e.result["height"].clone()),
        (json!(640), json!(400))
    );
    assert_eq!(e.result["line_width"], 2.0);
    let (_, _, plain) = murmel_render::read_png(&out("plain")).unwrap();
    let file = std::fs::File::open(out("plain")).unwrap();
    let info = png::Decoder::new(std::io::BufReader::new(file))
        .read_info()
        .unwrap();
    let dims = info.info().pixel_dims.unwrap();
    assert_eq!((dims.xppu, dims.unit), (11811, png::Unit::Meter));

    let e = call(
        "export.image",
        json!({"path": out("overlays"), "scale": 2}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    let (w, _, over) = murmel_render::read_png(&out("overlays")).unwrap();
    let px = |img: &[u8], x: u32, y: u32| {
        let i = 4 * (y * w + x) as usize;
        [img[i], img[i + 1], img[i + 2], img[i + 3]]
    };
    let differs = |x0: u32, y0: u32, x1: u32, y1: u32| {
        (y0..y1).any(|y| (x0..x1).any(|x| px(&plain, x, y) != px(&over, x, y)))
    };
    // The legend panel at (16, 16) points, the triad 48 points in from
    // the bottom left; the top right corner stays as it was.
    assert!(differs(40, 40, 80, 60), "no legend");
    assert!(differs(60, 400 - 140, 140, 400 - 60), "no triad");
    assert!(!differs(560, 0, 640, 40), "the top right changed");

    let e = call(
        "export.image",
        json!({"path": out("transparent"), "width": 400, "transparent": true, "legend": false}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["height"], 250);
    let (tw, th, t) = murmel_render::read_png(&out("transparent")).unwrap();
    assert_eq!((tw, th), (400, 250));
    assert_eq!(t[3], 0, "corner not transparent");
    let mid = 4 * ((th / 2) * tw + tw / 2) as usize;
    assert_eq!(t[mid + 3], 255, "mesh not opaque");

    assert_eq!(s.camera, camera, "the view moved");
    let bad = call(
        "export.image",
        json!({"path": out("x"), "scale": 20}),
        &mut s,
    );
    assert_eq!(bad.diagnostics[0].code, "EXPORT001");
    let bad = call(
        "export.image",
        json!({"path": out("x"), "line_width": 0.5}),
        &mut s,
    );
    assert_eq!(bad.diagnostics[0].code, "EXPORT001");
    let bad = call(
        "export.image",
        json!({"path": out("x"), "width": 40000}),
        &mut s,
    );
    assert_eq!(bad.diagnostics[0].code, "RENDER003");
}

/// Invariant (export.image backgrounds, presets and defaults; the
/// maintainer's cards of 2026-12-13): a solid background fills the
/// corners with its colour (white unless picked); your own gradient runs
/// from its first colour at the top to its last at the bottom, or left to
/// right at 90 degrees; a preset saved by export.preset_save sets what
/// the call leaves out, the call's own values win over it, and your
/// defaults (settings.set_default, kind export) lie under both; presets
/// and defaults reach settings.toml; deleting a preset and naming a
/// missing one say EXPORT009. Breaks if a layer were laid the wrong way
/// round or a background fell back to the theme; the engine's own test
/// checks the layers without pictures.
#[test]
fn export_backgrounds_presets_and_defaults() {
    let dir = std::env::temp_dir().join(format!("murmel-export-look-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut s = session();
    s.config_dir = Some(dir.clone());
    let channel = root().join("test-fixtures/channel/foehncraft.vtu");
    assert!(call("mesh.open", json!({"path": channel}), &mut s).ok());
    s.viewport = [160.0, 100.0];
    let out = |n: &str| dir.join(format!("{n}.png"));
    let corner = |path: &Path, x: u32, y: u32| {
        let (w, _, img) = murmel_render::read_png(path).unwrap();
        let i = 4 * (y * w + x) as usize;
        [img[i], img[i + 1], img[i + 2], img[i + 3]]
    };
    let near = |a: [u8; 4], b: [u8; 4]| a.iter().zip(b).all(|(x, y)| x.abs_diff(y) <= 2);
    let flat = json!({"legend": false, "axes": false});
    let with = |extra: serde_json::Value, name: &str| {
        let mut v = flat.clone();
        for (k, x) in extra.as_object().unwrap() {
            v[k.as_str()] = x.clone();
        }
        v["path"] = json!(out(name));
        v
    };

    let e = call(
        "export.image",
        with(json!({"background": "solid"}), "white"),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["background"], "solid");
    assert_eq!(corner(&out("white"), 0, 0), [255, 255, 255, 255]);
    let e = call(
        "export.image",
        with(json!({"background": "solid", "color": "#336699"}), "blue"),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(corner(&out("blue"), 159, 99), [0x33, 0x66, 0x99, 255]);

    let grad = json!({"background": "gradient", "top": "#FF0000", "bottom": "#0000FF"});
    let e = call("export.image", with(grad.clone(), "down"), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    let (top, bottom) = (corner(&out("down"), 80, 0), corner(&out("down"), 80, 99));
    assert!(top[0] > 240 && top[2] < 40, "top {top:?}");
    assert!(bottom[2] > 240 && bottom[0] < 40, "bottom {bottom:?}");
    let mut side = grad.clone();
    side["angle"] = json!(90);
    assert!(call("export.image", with(side, "side"), &mut s).ok());
    let (left, right) = (corner(&out("side"), 0, 50), corner(&out("side"), 159, 50));
    assert!(left[0] > 240 && right[2] > 240, "{left:?} {right:?}");
    let e = call(
        "export.image",
        with(json!({"background": "solid", "transparent": true}), "x"),
        &mut s,
    );
    assert_eq!(e.diagnostics[0].code, "TOOL002");

    // Your defaults lie under a preset, the preset under the call.
    let e = call(
        "settings.set_default",
        json!({"kind": "export", "values": {"background": "solid", "color": "#00FF00", "legend": false, "axes": false}}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert!(call("export.image", json!({"path": out("default")}), &mut s).ok());
    assert!(near(corner(&out("default"), 0, 0), [0, 255, 0, 255]));
    let e = call(
        "export.preset_save",
        json!({"name": "Paper", "values": {"color": "#FF00FF", "dpi": 300}}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    let e = call(
        "export.image",
        json!({"path": out("paper"), "preset": "Paper"}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["dpi"], 300.0);
    assert_eq!(e.result["preset"], "Paper");
    assert!(near(corner(&out("paper"), 0, 0), [255, 0, 255, 255]));
    let e = call(
        "export.image",
        json!({"path": out("call"), "preset": "Paper", "color": "#FFFF00"}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert!(near(corner(&out("call"), 0, 0), [255, 255, 0, 255]));
    let text = std::fs::read_to_string(dir.join("settings.toml")).unwrap();
    assert!(text.contains("[export_presets.Paper]"), "{text}");
    assert!(text.contains("[defaults.export]"), "{text}");
    let st = murmel_engine::settings::load(&dir, false).0;
    assert_eq!(st.export_presets.len(), 1);
    let l = call("export.preset_list", json!({}), &mut s);
    assert_eq!(l.result["presets"]["Paper"]["dpi"], 300);
    let bad = call(
        "export.preset_save",
        json!({"name": "x", "values": {"scale": 99}}),
        &mut s,
    );
    assert_eq!(bad.diagnostics[0].code, "EXPORT001");
    let bad = call(
        "export.image",
        json!({"path": out("x"), "preset": "Poster"}),
        &mut s,
    );
    assert_eq!(bad.diagnostics[0].code, "EXPORT009");
    assert!(call("export.preset_delete", json!({"name": "Paper"}), &mut s).ok());
    let bad = call("export.preset_delete", json!({"name": "Paper"}), &mut s);
    assert_eq!(bad.diagnostics[0].code, "EXPORT009");
    // transparent: false turns a transparent default back to the theme.
    assert!(
        call(
            "settings.set_default",
            json!({"kind": "export", "values": {"background": "transparent"}}),
            &mut s
        )
        .ok()
    );
    assert!(call("export.image", json!({"path": out("clear")}), &mut s).ok());
    assert_eq!(corner(&out("clear"), 0, 0)[3], 0);
    assert!(
        call(
            "export.image",
            json!({"path": out("opaque"), "transparent": false}),
            &mut s
        )
        .ok()
    );
    assert_eq!(corner(&out("opaque"), 0, 0)[3], 255);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Invariant (layering): the mesh and engine crates have no window and no
/// GPU, so everything they do runs headless; only murmel-render touches
/// wgpu and only murmel-app touches egui. The MCP server, like the CLI,
/// reaches the renderer only through the tools.
#[test]
fn engine_has_no_window_or_gpu() {
    for (krate, banned) in [
        (
            "murmel-mesh",
            &["wgpu", "egui", "eframe", "murmel-engine", "murmel-render"][..],
        ),
        (
            "murmel-engine",
            &["wgpu", "egui", "eframe", "murmel-render"][..],
        ),
        ("murmel-render", &["egui", "eframe"][..]),
        ("murmel-tools", &["egui", "eframe"][..]),
        ("murmel-cli", &["egui", "eframe", "wgpu"][..]),
        (
            "murmel-mcp",
            &["egui", "eframe", "wgpu", "murmel-render"][..],
        ),
        // the chat's core is shared with the standalone chat window: none
        // of the viewer's crates; egui only behind its `panel` feature
        (
            "murmel-chat",
            &[
                "eframe",
                "wgpu",
                "murmel-mesh",
                "murmel-engine",
                "murmel-render",
                "murmel-tools",
            ][..],
        ),
        // Ratsch, the standalone chat window, drives MurmelCraft through
        // its MCP server like KoflCraft and FoehnCraft: a window of its
        // own, none of the viewer's crates
        (
            "ratsch",
            &[
                "murmel-mesh",
                "murmel-engine",
                "murmel-render",
                "murmel-tools",
            ][..],
        ),
        // the busy indicator is made to be shared with Ratsch and Kraxn
        // (the maintainer's card of 2026-12-25): none of the viewer's
        // crates
        (
            "murmel-busy",
            &[
                "eframe",
                "wgpu",
                "murmel-mesh",
                "murmel-engine",
                "murmel-render",
                "murmel-tools",
            ][..],
        ),
        // Kraxn, the installer, stands apart from the viewer: no window
        // in its core, and none of the viewer's crates (it must build
        // and run where MurmelCraft does not)
        (
            "kraxn-core",
            &[
                "egui",
                "eframe",
                "wgpu",
                "murmel-mesh",
                "murmel-engine",
                "murmel-render",
                "murmel-tools",
            ][..],
        ),
    ] {
        let toml =
            std::fs::read_to_string(root().join(format!("crates/{krate}/Cargo.toml"))).unwrap();
        let deps = toml.split("[dependencies]").nth(1).unwrap_or("");
        let deps = deps.split("\n[").next().unwrap_or("");
        for b in banned {
            let found = deps
                .lines()
                .any(|l| l.split(['=', ' ', '.']).next() == Some(b));
            assert!(!found, "{krate} must not depend on {b}");
        }
    }
}

/// Invariant: the display tools drive what the viewport draws. Isolating
/// the walls draws only their 256 faces, the selection is reported by id,
/// colour by cell type is accepted, an unknown item says VIEW002, and the
/// properties of the mesh and of a patch come back as rows.
#[test]
fn display_selection_and_properties() {
    let mut s = session();
    let channel = root().join("test-fixtures/channel/foehncraft.vtu");
    let e = call("mesh.open", json!({"path": channel}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["validity"], "valid");
    assert!(
        e.result["items"]
            .as_array()
            .unwrap()
            .contains(&json!("kind:prism"))
    );

    let e = call(
        "display.visibility",
        json!({"action": "isolate", "items": ["patch:walls"]}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["visible_faces"], 256);
    assert_eq!(s.mesh.as_ref().unwrap().surface.faces, 256);
    let e = call(
        "display.visibility",
        json!({"action": "hide", "items": ["patch:nope"]}),
        &mut s,
    );
    assert_eq!(e.diagnostics[0].code, "VIEW002");
    let e = call("display.visibility", json!({"action": "hide"}), &mut s);
    assert_eq!(e.diagnostics[0].code, "TOOL002");
    let e = call("display.visibility", json!({"action": "show_all"}), &mut s);
    assert_eq!(e.result["visible_faces"], 426);

    let e = call("display.color_by", json!({"by": "cell_type"}), &mut s);
    assert_eq!(e.result["color_by"], "cell_type");
    let e = call("display.color_by", json!({"by": "speed"}), &mut s);
    assert_eq!(e.diagnostics[0].code, "TOOL002");

    let e = call("select.item", json!({"item": "patch:inlet"}), &mut s);
    assert_eq!(e.result["selection"], json!(["patch:inlet"]));
    let e = call("inspect.item", json!({}), &mut s);
    assert_eq!(e.result["item"], "patch:inlet");
    let rows = e.result["rows"].as_array().unwrap();
    let get = |k: &str| {
        rows.iter()
            .find(|r| r["key"] == k)
            .map(|r| r["value"].clone())
    };
    assert_eq!(get("faces"), Some(json!(85)));
    assert_eq!(get("foehncraft_type"), Some(json!("velocity-inlet")));
    let e = call("view.fit", json!({"item": "patch:inlet"}), &mut s);
    assert!(e.ok());

    call("select.clear", json!({}), &mut s);
    let e = call("inspect.item", json!({}), &mut s);
    assert_eq!(e.result["item"], "mesh");
    let rows = e.result["rows"].as_array().unwrap();
    let get = |k: &str| {
        rows.iter()
            .find(|r| r["key"] == k)
            .map(|r| r["value"].clone())
    };
    assert_eq!(get("faces_interior"), Some(json!(1747)));
    assert_eq!(get("validity"), Some(json!("valid")));
}

/// Invariant (V0.4 clip plane): `clip.set` by axis cuts the channel
/// through its centre and keeps whole cells (more than half, fewer than
/// all); flip keeps the other side, so the two sides cover every cell
/// with the crossed cells in both; an offset at the end of the range keeps
/// everything or almost nothing; a zero normal or axis plus normal is
/// refused; `clip.clear` and opening a mesh bring back every cell.
#[test]
fn clip_plane_tools() {
    let mut s = session();
    let ch = root().join("test-fixtures/channel/foehncraft.vtu");
    assert!(!call("clip.set", json!({"axis": "x"}), &mut s).ok());
    assert!(call("mesh.open", json!({"path": ch}), &mut s).ok());
    let e = call("clip.set", json!({"axis": "x"}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    let clip = &e.result["clip"];
    // The home view looks from +x (right, front, top), so the +x half
    // (towards the eye) goes; from the left the -x half goes.
    assert_eq!(clip["normal"], json!([1.0, 0.0, 0.0]));
    assert!(call("view.standard", json!({"view": "left"}), &mut s).ok());
    let e = call("clip.set", json!({"axis": "x"}), &mut s);
    assert_eq!(e.result["clip"]["normal"], json!([-1.0, 0.0, 0.0]));
    let e = call("clip.set", json!({"axis": "x", "flip": true}), &mut s);
    assert_eq!(clip["mode"], "crinkle");
    let a = e.result["visible_cells"].as_u64().unwrap();
    assert!(a > 388 && a < 776, "{a}");
    let e = call("clip.set", json!({"flip": true}), &mut s);
    let b = e.result["visible_cells"].as_u64().unwrap();
    assert!(a + b > 776, "{a} + {b}");
    let range = e.result["clip"]["range"].clone();
    let (lo, hi) = (range[0].as_f64().unwrap(), range[1].as_f64().unwrap());
    // The plane moves along its normal (-x now) by the offset: at the high
    // end it sits at the low x end and cuts nothing away; at the low end
    // only the cells it crosses stay.
    let e = call("clip.set", json!({"offset": hi, "mode": "flat"}), &mut s);
    assert_eq!(e.result["clip"]["mode"], "flat");
    assert_eq!(e.result["visible_cells"], 776);
    let e = call("clip.set", json!({"offset": lo}), &mut s);
    let few = e.result["visible_cells"].as_u64().unwrap();
    assert!(few > 0 && few < 200, "{few}");
    for bad in [
        json!({"normal": [0, 0, 0]}),
        json!({"axis": "y", "normal": [0, 1, 0]}),
        json!({"origin": [0, 0, 0], "offset": 1}),
    ] {
        let e = call("clip.set", bad.clone(), &mut s);
        assert_eq!(e.diagnostics[0].code, "TOOL002", "{bad}");
    }
    let e = call("clip.set", json!({"enabled": false}), &mut s);
    assert_eq!(e.result["visible_cells"], 776);
    assert_eq!(e.result["clip"]["enabled"], false);
    let e = call("clip.clear", json!({}), &mut s);
    assert_eq!(e.result["clip"], serde_json::Value::Null);
    assert!(call("clip.set", json!({"axis": "view"}), &mut s).ok());
    assert!(call("mesh.open", json!({"path": ch}), &mut s).ok());
    let e = call("inspect.item", json!({}), &mut s);
    assert!(e.ok());
    assert!(s.display.clips.is_empty());
}

/// Invariant (V1.0 clip handle): `clip.rotate` tilts the plane about a
/// world vector or a screen axis through the pivot (by default inside
/// the mesh, so cells stay on both sides), a drag of many small steps in
/// one undo group is one undo step back to the plane before it, and the
/// Alt + arrow commands send screen-axis tilts that turn the normal the
/// way they say (left: towards the screen's left). Without a plane, a
/// zero axis or a non-finite angle it is refused. Breaks if the rotation
/// sense, the pivot or the journal entry change; the engine test checks
/// the geometry only, not the tool, the keys or the undo.
#[test]
fn clip_rotate_tool() {
    let mut s = session();
    let ch = root().join("test-fixtures/channel/foehncraft.vtu");
    assert!(call("mesh.open", json!({"path": ch}), &mut s).ok());
    let e = call("clip.rotate", json!({"axis": "y", "deg": 5}), &mut s);
    assert_eq!(e.diagnostics[0].code, "TOOL002", "no plane yet");
    assert!(call("view.standard", json!({"view": "front"}), &mut s).ok());
    assert!(call("clip.set", json!({"normal": [1, 0, 0]}), &mut s).ok());
    let e = call("clip.rotate", json!({"axis": [0, 0, 1], "deg": 90}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    let n = s.display.clip().unwrap().normal;
    assert!((n[1] - 1.0).abs() < 1e-9, "x turns to y about z: {n:?}");
    let shown = e.result["visible_cells"].as_u64().unwrap();
    assert!(shown > 100 && shown < 776, "{shown}");
    for bad in [
        json!({"axis": [0, 0, 0], "deg": 5}),
        json!({"axis": "y"}),
        json!({"axis": "w", "deg": 5}),
        json!({"axis": "x", "deg": 5, "pivot": [0, 0]}),
    ] {
        let e = call("clip.rotate", bad.clone(), &mut s);
        assert!(!e.ok(), "{bad}");
    }
    // A drag: many small tilts in one group, undone in one step.
    assert!(call("clip.set", json!({"normal": [1, 0, 0]}), &mut s).ok());
    let start = *s.display.clip().unwrap();
    assert!(call("journal.group", json!({"open": true}), &mut s).ok());
    let pivot = start.pivot(&s.mesh.as_ref().unwrap().mesh.bounds());
    for _ in 0..12 {
        let e = call(
            "clip.rotate",
            json!({"axis": [0, 1, 0], "deg": 2.5, "pivot": pivot}),
            &mut s,
        );
        assert!(e.ok());
    }
    assert!(call("journal.group", json!({"open": false}), &mut s).ok());
    let tilted = *s.display.clip().unwrap();
    let cos: f64 = (0..3).map(|k| tilted.normal[k] * start.normal[k]).sum();
    assert!((cos - 30f64.to_radians().cos()).abs() < 1e-9, "{cos}");
    assert!(
        tilted.distance(pivot).abs() < 1e-9,
        "the pivot stays on the plane"
    );
    assert!(call("journal.undo", json!({}), &mut s).ok());
    assert_eq!(s.display.clip().copied(), Some(start));
    // Keys: Alt + Left turns the normal towards the screen's left,
    // Alt + Up towards its top.
    let cmds = crate::commands::commands();
    let run = |id: &str, s: &mut Session| {
        let c = cmds.iter().find(|c| c.id == id).unwrap();
        let (tool, input) = c.input(s).unwrap();
        assert!(call(tool, input, s).ok());
    };
    let (right, up) = s.camera.basis();
    let (right, up) = (right.to_array(), up.to_array());
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let n0 = s.display.clip().unwrap().normal;
    run("clip.rotate:left", &mut s);
    let n1 = s.display.clip().unwrap().normal;
    assert!(dot(n1, right) < dot(n0, right), "left: {n0:?} -> {n1:?}");
    run("clip.rotate:up", &mut s);
    let n2 = s.display.clip().unwrap().normal;
    assert!(dot(n2, up) > dot(n1, up), "up: {n1:?} -> {n2:?}");
}

/// Invariant: quality colouring and its threshold go through tools only.
/// A threshold hides the cells below it (fewer cells shown, and exactly as
/// many as inspect.quality counts at or above it), null shows them all
/// again, and changing the metric drops the threshold. Breaks when the
/// threshold is applied to another metric or not to the visible counts;
/// the engine tests check the values, not the tools.
#[test]
fn quality_colouring_and_threshold() {
    let mut s = session();
    let channel = root().join("test-fixtures/channel/foehncraft.vtu");
    assert!(call("mesh.open", json!({"path": channel}), &mut s).ok());
    let e = call(
        "display.color_by",
        json!({"by": "quality", "metric": "volume_ratio"}),
        &mut s,
    );
    assert_eq!(e.result["color_by"], "quality");
    assert_eq!(e.result["quality"]["metric"], "volume_ratio");
    let range = e.result["quality"]["range"].as_array().unwrap().clone();
    assert!(range[0].as_f64().unwrap() >= 1.0);
    let all = e.result["visible_cells"].as_u64().unwrap();
    let q = call("inspect.quality", json!({"bins": 8}), &mut s);
    assert_eq!(q.result["cells"].as_u64(), Some(all));
    assert_eq!(q.result["histogram"].as_array().unwrap().len(), 8);
    let mid = (q.result["min"].as_f64().unwrap() + q.result["max"].as_f64().unwrap()) / 2.0;
    let q = call("inspect.quality", json!({"above": mid}), &mut s);
    let above = q.result["above"]["cells"].as_u64().unwrap();
    let e = call("display.threshold", json!({"value": mid}), &mut s);
    let shown = e.result["visible_cells"].as_u64().unwrap();
    assert_eq!(shown, above);
    assert!(shown < all, "{shown} of {all}");
    assert_eq!(e.result["quality"]["threshold"], json!(mid));
    let e = call("display.threshold", json!({"value": null}), &mut s);
    assert_eq!(e.result["visible_cells"].as_u64(), Some(all));
    call("display.threshold", json!({"value": mid}), &mut s);
    let e = call(
        "display.color_by",
        json!({"by": "quality", "metric": "skewness"}),
        &mut s,
    );
    assert_eq!(e.result["quality"]["threshold"], serde_json::Value::Null);
    assert_eq!(e.result["visible_cells"].as_u64(), Some(all));
    let e = call("inspect.quality", json!({"bins": 0}), &mut s);
    assert_eq!(e.diagnostics[0].code, "TOOL002");
}

/// Invariant: a mouse drag with the free orbit, mapped as the window
/// maps it (Camera::drag_orbit, upside_down from the drag's start), goes
/// over either pole and on: every step turns the eye by the same angle
/// about the same axis, so it never bounces back off the pole; and a
/// sideways drag moves the near side of the model with the pointer,
/// upright and upside down. Breaks when the window turns the free drag by
/// the roll (180 degrees past a pole sends the view back: the flicker at
/// the poles seen on the Mac on 2026-12-06) or the turn is reversed twice.
#[test]
fn free_orbit_drag_crosses_the_poles() {
    use murmel_engine::navigation::OrbitStyle;
    let drag = |s: &mut Session, dx: f64, dy: f64, steps: usize| {
        let upside = s.camera.upside_down();
        let mut eyes = vec![s.camera.to_eye()];
        for _ in 0..steps {
            let (yaw, pitch) = s.camera.drag_orbit(OrbitStyle::Free, dx, dy, 0.4);
            let input = json!({"yaw_deg": yaw, "pitch_deg": pitch,
                "style": "free", "upside_down": upside});
            assert!(call("view.orbit", input, s).ok());
            eyes.push(s.camera.to_eye());
        }
        eyes
    };
    for (pitch, dy) in [(60.0, 4.0), (-60.0, -4.0), (30.0, 4.0)] {
        let mut s = session();
        let start = json!({"yaw_deg": 20.0, "pitch_deg": pitch, "roll_deg": 0.0});
        assert!(call("view.set_camera", start, &mut s).ok());
        // 120 steps of 1.6 degrees: 192 degrees, over a pole and on.
        let eyes = drag(&mut s, 0.0, dy, 120);
        let axis = eyes[0].cross(eyes[1]).normalize();
        let mut over = false;
        for w in eyes.windows(2) {
            let step = w[0].angle_between(w[1]).to_degrees();
            assert!((step - 1.6).abs() < 1e-6, "step {step} from pitch {pitch}");
            let a = w[0].cross(w[1]).normalize();
            assert!(a.dot(axis) > 1.0 - 1e-9, "turned back near {:?}", w[1]);
            over |= w[1].z.abs() < 0.999 && s.camera.upside_down();
        }
        assert!(s.camera.upside_down(), "ended upright from pitch {pitch}");
        assert!(over);
        // Upside down now, and upright after the drag back: a drag to the
        // right moves the near side of the model to the right on screen.
        for back in [true, false] {
            let near = s.camera.to_eye() * 0.5;
            let x0 = near.dot(s.camera.basis().0);
            drag(&mut s, 4.0, 0.0, 5);
            let x1 = near.dot(s.camera.basis().0);
            assert!(x1 - x0 > 1e-3, "sideways {x0} -> {x1}");
            if back {
                drag(&mut s, -4.0, 0.0, 5);
                drag(&mut s, 0.0, -dy, 120);
                assert!(!s.camera.upside_down());
            }
        }
    }
}

/// Invariant: view.orbit about a pivot moves the target (the eye turns
/// about the pivot), about the target it does not, and a pivot that is
/// not finite is refused. Breaks when the pivot is ignored by the tool;
/// the camera test checks only the engine.
#[test]
fn orbit_about_a_pivot() {
    let mut s = session();
    let e = call("view.orbit", json!({"yaw_deg": 30.0}), &mut s);
    let target = e.result["target"].clone();
    let e = call(
        "view.orbit",
        json!({"yaw_deg": 30.0, "pivot": target}),
        &mut s,
    );
    assert_eq!(e.result["target"], target);
    let e = call(
        "view.orbit",
        json!({"yaw_deg": 30.0, "pivot": [5.0, 0.0, 0.0]}),
        &mut s,
    );
    assert_ne!(e.result["target"], target);
    let e = call(
        "view.orbit",
        json!({"yaw_deg": 1.0, "pivot": [1.0, 2.0]}),
        &mut s,
    );
    assert_eq!(e.diagnostics[0].code, "TOOL002");
}

/// Invariant: `axis` is the axis of the turn: two calls with the axis of
/// the press leave it upright on the screen after a tilt between them,
/// and an axis without a direction is refused. A preset keeps the orbit's
/// style and turning point. Breaks when the tool drops the axis or a
/// preset resets the orbit; the window test needs the window.
#[test]
fn orbit_about_the_axis_of_a_press() {
    let mut s = session();
    let style = "screen_at_press";
    let set = json!({"orbit": style, "orbit_pivot": "model"});
    call("settings.set_bindings", set, &mut s);
    call("settings.set_bindings", json!({"preset": "fusion"}), &mut s);
    assert_eq!(s.navigation.orbit.key(), style);
    assert_eq!(s.navigation.orbit_pivot.key(), "model");
    let up = s.camera.basis().1;
    let axis: [f64; 3] = up.into();
    for (yaw, pitch) in [(0.0, 30.0), (50.0, 0.0)] {
        let input = json!({"style": style, "yaw_deg": yaw, "pitch_deg": pitch, "axis": axis});
        assert!(call("view.orbit", input, &mut s).ok());
    }
    assert!(s.camera.basis().0.dot(up).abs() < 1e-9);
    // Without a style a turn is about the up axis, so a script and the
    // arrow keys keep the horizon whatever the mouse is set to.
    call("view.standard", json!({"view": "iso"}), &mut s);
    assert!(call("view.orbit", json!({"yaw_deg": 40.0}), &mut s).ok());
    assert_eq!(s.camera.roll_deg, 0.0);
    let none = json!({"yaw_deg": 5.0, "axis": [0.0, 0.0, 0.0]});
    assert_eq!(
        call("view.orbit", none, &mut s).diagnostics[0].code,
        "TOOL002"
    );
}

/// Invariant: `inspect.at` with `opaque` looks through the geometry the
/// first results fade to the slice inside it; without, it names the wall
/// in front; faded itself, or with the geometry as solid faces, the slice
/// no longer comes first, and with nothing opaque there the wall answers.
/// Breaks when the opacity is read for the wrong part of the surface or
/// the fallback is missing.
#[test]
fn inspect_at_looks_through_what_is_faded() {
    let mut s = session();
    let path = root().join("test-fixtures/channel/foehncraft.vtu");
    assert!(call("mesh.open", json!({ "path": path }), &mut s).ok());
    assert!(call("slice.set", json!({"axis": "y"}), &mut s).ok());
    call("view.standard", json!({"view": "front"}), &mut s);
    assert!(s.display.see_through(), "the first slice fades the mesh");
    let b = s.mesh.as_ref().unwrap().mesh.bounds();
    let (wall, mid) = (b.min[1], b.center()[1]);
    let y = |s: &mut Session, opaque: bool| {
        let e = call(
            "inspect.at",
            json!({"ndc": [0.01, 0.02], "opaque": opaque}),
            s,
        );
        e.result["hit"]["point"][1].as_f64().unwrap()
    };
    let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
    assert!(near(y(&mut s, false), wall));
    assert!(near(y(&mut s, true), mid), "the slice");
    let fade = json!({"item": "slice:1", "opacity": 0.5});
    assert!(call("display.opacity", fade, &mut s).ok());
    assert!(near(y(&mut s, true), wall), "nothing opaque");
    let fade = json!({"item": "slice:1", "opacity": 1.0});
    assert!(call("display.opacity", fade, &mut s).ok());
    assert!(call("display.mesh_look", json!({"look": "faces"}), &mut s).ok());
    assert!(near(y(&mut s, true), wall), "a solid wall hides the slice");
}

/// Invariant: every tool is either a journal step (JOURNALED) or listed
/// in NOT_JOURNALED with a reason, never both. Breaks when a new tool
/// that changes the view is added without deciding whether undo covers
/// it.
#[test]
fn every_tool_decides_on_the_journal() {
    for t in crate::tools() {
        let j = crate::JOURNALED.contains(&t.id);
        let n = crate::NOT_JOURNALED.iter().any(|(id, _)| *id == t.id);
        assert!(j != n, "{}: journalled {j}, not journalled {n}", t.id);
    }
    for id in crate::JOURNALED
        .iter()
        .chain(crate::NOT_JOURNALED.iter().map(|(id, _)| id))
    {
        assert!(crate::find(id).is_some(), "{id} is no tool");
    }
}

/// Invariant: through the registry, undo and redo walk the camera and
/// display steps, keep the selection, make one step of a group (a mouse
/// drag), and a new mesh starts an empty journal. Breaks when a tool call
/// stops recording its step, when a drag needs one undo per frame, or
/// when undo drops the selection; the engine journal tests call the
/// journal directly, not through the tools.
#[test]
fn undo_and_redo_through_the_tools() {
    let mut s = session();
    let path = root().join("test-fixtures/channel/foehncraft.vtu");
    assert!(call("mesh.open", json!({"path": path}), &mut s).ok());
    let cam0 = s.camera.clone();
    assert!(call("journal.group", json!({"open": true}), &mut s).ok());
    for _ in 0..20 {
        assert!(
            call(
                "view.orbit",
                json!({"yaw_deg": 2.0, "pitch_deg": 1.0}),
                &mut s
            )
            .ok()
        );
    }
    assert!(call("journal.group", json!({"open": false}), &mut s).ok());
    let cam1 = s.camera.clone();
    assert!(call("display.color_by", json!({"by": "patch"}), &mut s).ok());
    assert!(call("select.item", json!({"item": "patch:inlet"}), &mut s).ok());
    let selection = s.display.selection.clone();
    let e = call("journal.list", json!({}), &mut s);
    assert_eq!(e.result["undo"], json!(["view.orbit", "display.color_by"]));
    let e = call("journal.undo", json!({}), &mut s);
    assert_eq!(e.result["undone"], "display.color_by");
    assert_eq!(s.display.color_by, murmel_engine::ColorBy::Solid);
    assert_eq!(s.display.selection, selection);
    let e = call("journal.undo", json!({}), &mut s);
    assert_eq!(e.result["undone"], "view.orbit");
    assert_eq!(s.camera, cam0);
    let e = call("journal.undo", json!({}), &mut s);
    assert!(e.ok());
    assert_eq!(e.result["undone"], serde_json::Value::Null);
    let e = call("journal.redo", json!({}), &mut s);
    assert_eq!(e.result["redone"], "view.orbit");
    assert_eq!(s.camera, cam1);
    assert_eq!(e.result["redo"], 1);
    assert!(call("mesh.open", json!({"path": path}), &mut s).ok());
    let e = call("journal.list", json!({}), &mut s);
    assert_eq!(e.result["undo"], json!([]));
    assert_eq!(e.result["redo"], json!([]));
}

/// Invariant: `mesh.open` opens an OpenFOAM case folder through the same
/// tool as a .vtu, and the viewer's tools work on it: patch and zone ids,
/// quality colouring, the clip plane and the properties (format and
/// OpenFOAM patch type). Breaks when a front end needs another tool for
/// polyMesh, or when the polyMesh topology is not what the clip and the
/// quality walk; the reader tests check the mesh, not the tools.
#[test]
fn opens_an_openfoam_case() {
    let mut s = session();
    let case = root().join("test-fixtures/openfoam/channel_binary");
    let e = call("mesh.open", json!({"path": case}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["format"], "openfoam");
    assert_eq!(e.result["summary"]["cells"], 16);
    assert_eq!(e.result["files"].as_array().map(Vec::len), Some(6));
    let items = e.result["items"].as_array().unwrap();
    for id in ["patch:walls", "patch:sides", "zone:left", "zone:right"] {
        assert!(items.contains(&json!(id)), "{id}");
    }
    let e = call("display.color_by", json!({"by": "quality"}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    let q = call("inspect.quality", json!({}), &mut s);
    assert_eq!(q.result["cells"], 16);
    let e = call("clip.set", json!({"axis": "x"}), &mut s);
    let shown = e.result["visible_cells"].as_u64().unwrap();
    assert!(shown > 0 && shown < 16, "{shown}");
    call("clip.clear", json!({}), &mut s);
    let e = call("inspect.item", json!({"item": "patch:sides"}), &mut s);
    let rows = e.result["rows"].as_array().unwrap();
    let get = |k: &str| {
        rows.iter()
            .find(|r| r["key"] == k)
            .map(|r| r["value"].clone())
    };
    assert_eq!(get("openfoam_type"), Some(json!("empty")));
    assert_eq!(get("faces"), Some(json!(16)));
    let e = call("inspect.item", json!({"item": "mesh"}), &mut s);
    let rows = e.result["rows"].as_array().unwrap();
    let get = |k: &str| {
        rows.iter()
            .find(|r| r["key"] == k)
            .map(|r| r["value"].clone())
    };
    assert_eq!(
        get("format"),
        Some(json!("OpenFOAM polyMesh (binary), imported"))
    );
    assert_eq!(get("validity"), Some(json!("no_evidence")));
    let e = call(
        "mesh.open",
        json!({"path": root().join("test-fixtures")}),
        &mut s,
    );
    assert_eq!(e.diagnostics[0].code, "MESH013");
}

/// Invariant: every input field that names a file or folder is declared,
/// in `reads` (read) or `outputs` (written), and every declared field is in
/// the tool's schema. The MCP server confines exactly these fields to its
/// roots; a new path field left undeclared would let an agent read or
/// write anywhere, and no other test looks at the schemas this way.
#[test]
fn every_path_field_is_declared() {
    const PATH_NAMES: &[&str] = &["path", "mesh", "file", "folder", "dir", "output"];
    for t in tools() {
        let schema = t.input_schema();
        let props = schema["properties"]
            .as_object()
            .cloned()
            .unwrap_or_default();
        for name in props.keys() {
            let pathlike = PATH_NAMES
                .iter()
                .any(|p| name == p || name.ends_with(&format!("_{p}")));
            if pathlike {
                assert!(
                    t.reads.contains(&name.as_str()) || t.outputs.contains(&name.as_str()),
                    "{}: field {name} names a path but is in neither reads nor outputs",
                    t.id
                );
            }
        }
        for f in t.reads.iter().chain(t.outputs) {
            assert!(
                props.contains_key(*f),
                "{}: declared field {f} is not in the schema",
                t.id
            );
            assert_eq!(
                props[*f]["type"], "string",
                "{}: {f} must be a string",
                t.id
            );
        }
        assert!(
            t.reads.iter().all(|f| !t.outputs.contains(f)),
            "{}: a field is both read and written",
            t.id
        );
    }
}

/// Invariant: a tool marked reads only (the MCP server tells clients it is
/// read-only and idempotent) changes neither the camera, the display, the
/// selection nor the journal, and writes no file. Breaks when such a tool
/// starts changing the session while its reason still says reads only.
#[test]
fn reads_only_tools_change_nothing() {
    let mut s = session();
    let channel = root().join("test-fixtures/channel/foehncraft.vtu");
    assert!(call("mesh.open", json!({"path": channel}), &mut s).ok());
    assert!(call("select.item", json!({"item": "patch:walls"}), &mut s).ok());
    assert!(
        call(
            "view.orbit",
            json!({"yaw_deg": 10.0, "pitch_deg": 5.0}),
            &mut s
        )
        .ok()
    );
    // A run's tables, for the chart tools that read them.
    let run = root().join("test-fixtures/spray-run");
    assert!(call("charts.open", json!({"path": run}), &mut s).ok());
    // A run in the Run monitor, for runs.data.
    let cavity = root().join("test-fixtures/runs/cavity-32");
    assert!(call("runs.open", json!({"path": cavity}), &mut s).ok());
    let mut ran = 0;
    for t in tools().iter().filter(|t| crate::reads_only(t.id)) {
        assert_eq!(t.action, crate::Action::Read, "{}", t.id);
        assert!(t.outputs.is_empty(), "{}", t.id);
        let before = (
            murmel_engine::Snapshot::of(&s),
            s.display.selection.clone(),
            s.journal.clone(),
        );
        // Inputs that need a point take the centre of the view.
        let input = match t.id {
            "inspect.at" | "measure.snap" => json!({"ndc": [0.0, 0.0]}),
            "probe.at" => json!({"at": {"ndc": [0.0, 0.0]}}),
            "patch.preview" | "patch.at" => json!({"seed": {"facet": 0}}),
            "help.get" => json!({"id": "view.fit"}),
            "flow.at" => json!({"at": {"edge": 0}}),
            _ => json!({}),
        };
        let e = call(t.id, input, &mut s);
        // This mesh has no results, so no probe history: refused, and
        // still nothing changed.
        let no_results = t.id == "probe.history"
            && s.fields()
                .is_none_or(murmel_engine::field::FieldSet::is_empty)
            && e.diagnostics.first().is_some_and(|d| d.code == "PROBE001");
        // No series is open, so no range over its steps.
        let no_series = t.id == "series.range"
            && s.series.is_none()
            && e.diagnostics.first().is_some_and(|d| d.code == "SERIES002");
        // The channel is a volume mesh: it has no feature lines nor
        // problem zones, nor a Heal step.
        let no_surface = matches!(t.id, "edge.list" | "zone.list" | "heal.check")
            && e.diagnostics.first().is_some_and(|d| d.code == "PATCH005");
        // Nor is it a CAD part with openings.
        let no_part = matches!(t.id, "flow.find" | "flow.at")
            && e.diagnostics.first().is_some_and(|d| d.code == "FLOW001");
        // No blocking is open: the block tools say so (their own tests
        // read one).
        let no_blocking = matches!(t.id, "block.info" | "block.check")
            && e.diagnostics
                .first()
                .is_some_and(|d| d.code == "BLOCKING002");
        assert!(
            e.ok() || no_results || no_series || no_surface || no_part || no_blocking,
            "{}: {:?}",
            t.id,
            e.diagnostics
        );
        let after = (
            murmel_engine::Snapshot::of(&s),
            s.display.selection.clone(),
            s.journal.clone(),
        );
        assert!(before == after, "{} changed the session", t.id);
        ran += 1;
    }
    assert!(ran >= 10, "only {ran} reads-only tools");
}

/// Invariant: `mesh.open` names the tool that wrote each file from its
/// marks, and only a file of another tool's format is `imported`:
/// KoflCraft's .vtu and blocked .vtkhdf, FoehnCraft's results and
/// MurmelCraft's own blocked copy are ours; a polyMesh is imported (a
/// KoflCraft export with its evidence stays KoflCraft's); a .vtu without
/// any mark is a VTK file of another tool. Breaks if File ▸ Open recent
/// or an agent could no longer tell ours from imports (the maintainer's
/// cards of 2026-11-25).
#[test]
fn mesh_open_names_the_origin() {
    let mut s = session();
    let dir = scratch("origin");
    let open = |p: PathBuf, s: &mut Session| {
        let e = call("mesh.open", json!({ "path": p }), s);
        assert!(e.ok(), "{p:?}: {:?}", e.diagnostics);
        (
            e.result["format"].as_str().unwrap().to_string(),
            e.result["origin"].as_str().unwrap().to_string(),
            e.result["imported"].as_bool().unwrap(),
        )
    };
    let t = |f: &str, o: &str, i: bool| (f.to_string(), o.to_string(), i);
    let fx = root().join("test-fixtures");
    assert_eq!(
        open(fx.join("box/foehncraft.vtu"), &mut s),
        t("vtu", "koflcraft", false)
    );
    assert_eq!(
        open(fx.join("vtkhdf/koflcraft/box4.vtkhdf"), &mut s),
        t("vtkhdf", "koflcraft", false)
    );
    assert_eq!(
        open(fx.join("vtkhdf/channel_fields.vtkhdf"), &mut s),
        t("vtkhdf", "foehncraft", false)
    );
    assert_eq!(
        open(fx.join("openfoam/box"), &mut s),
        t("openfoam", "koflcraft", true)
    );
    assert_eq!(
        open(fx.join("openfoam/channel_binary"), &mut s),
        t("openfoam", "openfoam", true)
    );
    // A blocked copy MurmelCraft writes of an OpenFOAM mesh is ours.
    let blocked = dir.join("channel.blocked.vtkhdf");
    let e = call("blocks.make", json!({ "out": blocked }), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(open(blocked, &mut s), t("vtkhdf", "murmelcraft", false));
    // The same .vtu without KoflCraft's marks and evidence: another tool's.
    let text = std::fs::read_to_string(fx.join("box/foehncraft.vtu")).unwrap();
    let plain: String = text
        .lines()
        .filter(|l| !l.contains("Name=\"koflcraft_"))
        .map(|l| format!("{l}\n"))
        .collect();
    let vtk = dir.join("plain.vtu");
    std::fs::write(&vtk, plain).unwrap();
    assert_eq!(open(vtk, &mut s), t("vtu", "vtk", true));
    let e = call("inspect.item", json!({"item": "mesh"}), &mut s);
    let format = e.result["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["key"] == "format")
        .map(|r| r["value"].clone());
    assert_eq!(format, Some(json!("VTK file (.vtu), imported")));
}

fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("murmel-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// A copy of the channel and its evidence in `dir`.
fn channel_case(dir: &Path) -> PathBuf {
    std::fs::create_dir_all(dir).unwrap();
    for f in ["foehncraft.vtu", "mesh-evidence.json"] {
        std::fs::copy(root().join("test-fixtures/channel").join(f), dir.join(f)).unwrap();
    }
    dir.join("foehncraft.vtu")
}

/// Invariant: session.load in a fresh session gives back what
/// session.save wrote: camera, display (colour mode, quality metric and
/// threshold, render mode, hidden, isolated and coloured items, clip,
/// measurements and probes), the selection, the mesh colours and the view cube placement, with an
/// empty journal; saving again writes the same file. Breaks when a field
/// of the display is added to the session but not to the file, or when
/// loading leaves a part of the state at its default; no other test
/// reads a session file back.
#[test]
fn sessions_round_trip() {
    let dir = scratch("session-trip");
    let mesh = channel_case(&dir.join("case"));
    let file = dir.join("case/view.murmel");
    let mut s = session();
    for (tool, input) in [
        ("mesh.open", json!({"path": mesh})),
        ("view.orbit", json!({"yaw_deg": 33.0, "pitch_deg": -12.5})),
        ("view.zoom", json!({"factor": 0.7})),
        ("views.save", json!({"name": "Close up"})),
        ("view.standard", json!({"view": "top"})),
        ("views.save", json!({})),
        ("view.orbit", json!({"yaw_deg": 5.0})),
        ("display.render_mode", json!({"mode": "shaded"})),
        (
            "display.color_by",
            json!({"by": "quality", "metric": "skewness"}),
        ),
        ("display.threshold", json!({"value": 0.2})),
        (
            "display.visibility",
            json!({"action": "hide", "items": ["patch:walls"]}),
        ),
        (
            "display.set_color",
            json!({"item": "patch:outlet", "color": "#123456"}),
        ),
        (
            "display.color_switch",
            json!({"items": ["patch:inlet"], "on": false}),
        ),
        (
            "clip.set",
            json!({"axis": "x", "mode": "flat", "offset": 0.01}),
        ),
        (
            "measure.add",
            json!({"kind": "angle", "points": [{"node": 0}, {"face": 3}, {"point": [0.1, 0.2, 0.3]}], "name": "Corner"}),
        ),
        (
            "measure.add",
            json!({"kind": "distance", "points": [{"node": 0}, {"cell": 5}]}),
        ),
        (
            "display.visibility",
            json!({"action": "hide", "items": ["measure:2"]}),
        ),
        ("probe.add", json!({"at": {"point": [0.5, 0.25, 0.25]}})),
        ("select.item", json!({"item": "patch:inlet"})),
        ("select.item", json!({"item": "cell:7", "add": true})),
        ("select.item", json!({"item": "probe:1", "add": true})),
        (
            "settings.set_view_cube",
            json!({"placement": "bottom_left"}),
        ),
        ("settings.set_colors", json!({"solid": "#336699"})),
    ] {
        let e = call(tool, input, &mut s);
        // The settings tools have no config folder here (SET001) but
        // apply to the session.
        assert!(
            e.ok() || e.diagnostics[0].code == "SET001",
            "{tool}: {:?}",
            e.diagnostics
        );
    }
    let e = call("session.save", json!({"path": file}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["session"]["mesh"]["path"], "foehncraft.vtu");
    assert_eq!(s.display.views.len(), 2);

    let mut t = session();
    let e = call("session.load", json!({"path": file}), &mut t);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["warnings"], json!([]));
    assert_eq!(
        murmel_engine::Snapshot::of(&t),
        murmel_engine::Snapshot::of(&s)
    );
    assert_eq!(t.display.selection, s.display.selection);
    assert_eq!(t.display.pick, s.display.pick);
    assert_eq!(t.view_cube, s.view_cube);
    assert_eq!(t.colors, s.colors);
    assert_eq!(t.tokens.mesh.solid, s.tokens.mesh.solid);
    assert_eq!(t.display.views, s.display.views, "saved views come back");
    assert_eq!(t.display.measurements.len(), 2, "measurements come back");
    assert_eq!(t.display.probes, s.display.probes, "probes come back");
    assert!(t.display.quality.is_some(), "quality colouring computes it");
    assert!(t.journal.undo.is_empty());
    let again = dir.join("again.murmel");
    assert!(call("session.save", json!({"path": again}), &mut t).ok());
    let a: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    let mut b: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&again).unwrap()).unwrap();
    // Saved one folder up, so only the relative path differs.
    assert_eq!(b["mesh"]["path"], "case/foehncraft.vtu");
    b["mesh"]["path"] = a["mesh"]["path"].clone();
    assert_eq!(a, b);

    // A session loaded over the same mesh keeps it open (no re-read)
    // and still puts the view back.
    assert!(call("view.orbit", json!({"yaw_deg": 90.0}), &mut t).ok());
    let rev = t.surface_revision;
    assert!(call("session.load", json!({"path": file}), &mut t).ok());
    assert_eq!(t.camera, s.camera);
    assert_eq!(t.surface_revision, rev + 1, "one redraw, no new mesh");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Invariant: a case folder moved as a whole opens through the relative
/// path, a session file moved on its own through the absolute one.
/// Breaks when only one of the two paths is kept or tried; the round
/// trip test never moves a file.
#[test]
fn moved_sessions_find_their_mesh() {
    let dir = scratch("session-moved");
    let mesh = channel_case(&dir.join("a"));
    let mut s = session();
    assert!(call("mesh.open", json!({"path": mesh}), &mut s).ok());
    assert!(
        call(
            "session.save",
            json!({"path": dir.join("a/s.murmel")}),
            &mut s
        )
        .ok()
    );
    std::fs::copy(dir.join("a/s.murmel"), dir.join("alone.murmel")).unwrap();
    std::fs::rename(dir.join("a"), dir.join("b")).unwrap();

    let mut t = session();
    let e = call(
        "session.load",
        json!({"path": dir.join("b/s.murmel")}),
        &mut t,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(t.mesh.as_ref().unwrap().path, dir.join("b/foehncraft.vtu"));

    // The absolute path (now gone) is the only one left: MESH001 names
    // the session's mesh, and the session is unchanged.
    let e = call(
        "session.load",
        json!({"path": dir.join("alone.murmel")}),
        &mut t,
    );
    assert_eq!(e.diagnostics[0].code, "MESH001", "{:?}", e.diagnostics);
    assert!(e.diagnostics[0].message.starts_with("the session's mesh"));
    assert_eq!(t.mesh.as_ref().unwrap().path, dir.join("b/foehncraft.vtu"));
    std::fs::rename(dir.join("b"), dir.join("a")).unwrap();
    let e = call(
        "session.load",
        json!({"path": dir.join("alone.murmel")}),
        &mut t,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(t.mesh.as_ref().unwrap().path, dir.join("a/foehncraft.vtu"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Invariant: a mesh changed since the save warns SESS003, items it no
/// longer has are skipped with SESS004 and listed, and the rest of the
/// session still loads; a broken or foreign file fails SESS001 and an
/// unwritable path SESS002. Breaks when a stale session loads silently,
/// or when one unknown id fails the whole load.
#[test]
fn stale_and_broken_sessions() {
    let dir = scratch("session-stale");
    let mesh = channel_case(&dir);
    let file = dir.join("s.murmel");
    let mut s = session();
    assert!(call("mesh.open", json!({"path": mesh}), &mut s).ok());
    assert!(
        call(
            "display.visibility",
            json!({"action": "hide", "items": ["patch:walls"]}),
            &mut s
        )
        .ok()
    );
    assert!(call("session.save", json!({"path": file}), &mut s).ok());
    let mut v: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    v["mesh"]["sha256"] = "00".into();
    v["display"]["hidden"] = json!(["patch:walls", "patch:gone", "cell:999999"]);
    std::fs::write(&file, v.to_string()).unwrap();

    let mut t = session();
    let e = call("session.load", json!({"path": file}), &mut t);
    assert!(e.ok(), "{:?}", e.diagnostics);
    let codes: Vec<_> = e.result["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w["code"].clone())
        .collect();
    assert_eq!(codes, [json!("SESS003"), json!("SESS004")]);
    assert_eq!(e.result["skipped"], json!(["patch:gone", "cell:999999"]));
    assert_eq!(e.result["display"]["hidden"], json!(["patch:walls"]));

    let e = call("session.load", json!({"path": mesh}), &mut t);
    assert_eq!(e.diagnostics[0].code, "SESS001");
    let e = call(
        "session.load",
        json!({"path": dir.join("none.murmel")}),
        &mut t,
    );
    assert_eq!(e.diagnostics[0].code, "SESS001");
    let e = call(
        "session.save",
        json!({"path": dir.join("no/such/dir.murmel")}),
        &mut t,
    );
    assert_eq!(e.diagnostics[0].code, "SESS002");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Invariant: a session names the mesh digest by its hash: `blake3` for a
/// mesh without evidence (or with KoflCraft's evidence 1.1), `sha256` for
/// one whose evidence 1.0 recorded SHA-256; a session saved before 1.15
/// (`sha256` of a mesh now checked with BLAKE3) still recognises its mesh,
/// and warns SESS003 only when that SHA-256 differs. Breaks when loading
/// compares digests of two hashes (every older session would warn its
/// mesh changed) or skips the check for older sessions.
#[test]
fn sessions_name_the_hash_of_their_mesh() {
    use murmel_mesh::FileHash;
    let dir = scratch("session-hash");
    let mesh = dir.join("box.vtu");
    std::fs::copy(root().join("test-fixtures/box/foehncraft.vtu"), &mesh).unwrap();
    let file = dir.join("s.murmel");
    let mut s = session();
    let open = call("mesh.open", json!({"path": mesh}), &mut s);
    assert_eq!(open.result["hash"], "blake3");
    assert_eq!(
        open.result["files"][0]["blake3"],
        FileHash::Blake3
            .of_bytes(&std::fs::read(&mesh).unwrap())
            .as_str()
    );
    assert!(call("session.save", json!({"path": file}), &mut s).ok());
    let mut v: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(v["mesh"]["blake3"], open.result["digest"]);
    assert!(v["mesh"].get("sha256").is_none());

    // As saved before 1.15.
    let sha = FileHash::Sha256.of_bytes(&std::fs::read(&mesh).unwrap());
    v["format_version"] = "1.14".into();
    v["mesh"].as_object_mut().unwrap().remove("blake3");
    v["mesh"]["sha256"] = sha.into();
    std::fs::write(&file, v.to_string()).unwrap();
    for fresh in [true, false] {
        let mut t = if fresh { session() } else { s.clone() };
        let e = call("session.load", json!({"path": file}), &mut t);
        assert!(e.ok(), "{:?}", e.diagnostics);
        assert_eq!(e.result["warnings"], json!([]), "fresh: {fresh}");
    }
    v["mesh"]["sha256"] = FileHash::Sha256.of_bytes(b"other").into();
    std::fs::write(&file, v.to_string()).unwrap();
    let e = call("session.load", json!({"path": file}), &mut session());
    assert_eq!(e.result["warnings"][0]["code"], "SESS003");

    // A mesh whose evidence (1.0) recorded SHA-256 is saved with it.
    let channel = channel_case(&dir.join("channel"));
    assert!(call("mesh.open", json!({"path": channel}), &mut s).ok());
    assert!(call("session.save", json!({"path": file}), &mut s).ok());
    let v: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(
        v["mesh"]["sha256"],
        FileHash::Sha256
            .of_bytes(&std::fs::read(&channel).unwrap())
            .as_str()
    );
    assert!(v["mesh"].get("blake3").is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Invariant: saved views are named cameras of the open mesh: views.save
/// names a new one "View N" or updates the one with the name given,
/// views.go puts its camera back, rename refuses a taken or empty name
/// (VIEW004) and an unknown view is VIEW003; save, rename and delete are
/// undo steps that do not rebuild the surface, and opening a mesh drops
/// them. The V and Shift + V commands cycle through them. Breaks when a
/// view keeps a copy of the camera that later moves with it, when the
/// journal leaves views out, or when undoing a bookmark redraws the
/// mesh; the session round trip only checks they are saved.
#[test]
fn saved_views() {
    let mut s = session();
    let path = root().join("test-fixtures/channel/foehncraft.vtu");
    // A view of a porous structure or a geometry alone can be saved too;
    // it goes with the first mesh.
    assert!(call("views.save", json!({}), &mut s).ok());
    assert!(call("mesh.open", json!({"path": path}), &mut s).ok());
    assert!(s.display.views.is_empty());
    let home = s.camera.clone();
    let e = call("views.save", json!({}), &mut s);
    assert_eq!(e.result["name"], "View 1");
    assert_eq!(e.result["updated"], false);
    assert!(call("view.standard", json!({"view": "top"}), &mut s).ok());
    let top = s.camera.clone();
    let e = call("views.save", json!({"name": "  Top  "}), &mut s);
    assert_eq!(e.result["name"], "Top");
    assert_eq!(e.result["views"], json!(["View 1", "Top"]));
    assert_eq!(
        call("views.save", json!({}), &mut s).result["name"],
        "View 2"
    );
    assert!(call("view.orbit", json!({"yaw_deg": 40.0}), &mut s).ok());
    let e = call("views.save", json!({"name": "View 2"}), &mut s);
    assert_eq!(e.result["updated"], true);
    assert_eq!(s.display.view("View 2").unwrap().camera, s.camera);

    let e = call("views.go", json!({"name": "View 1"}), &mut s);
    assert!(e.ok());
    assert_eq!(s.camera, home);
    assert_eq!(
        call("views.go", json!({"name": "nope"}), &mut s).diagnostics[0].code,
        "VIEW003"
    );
    let clash = call(
        "views.rename",
        json!({"name": "Top", "to": "View 1"}),
        &mut s,
    );
    assert_eq!(clash.diagnostics[0].code, "VIEW004");
    let empty = call("views.save", json!({"name": " "}), &mut s);
    assert_eq!(empty.diagnostics[0].code, "VIEW004");
    let long = call("views.save", json!({"name": "x".repeat(65)}), &mut s);
    assert_eq!(long.diagnostics[0].code, "VIEW004");
    assert!(call("views.rename", json!({"name": "Top", "to": "Plan"}), &mut s).ok());
    assert!(call("views.go", json!({"name": "Plan"}), &mut s).ok());
    assert_eq!(s.camera, top);

    // The commands step from the view the camera is at.
    let next = crate::commands::commands()
        .into_iter()
        .find(|c| c.id == "views.go:next")
        .unwrap();
    assert_eq!(next.input(&s).unwrap().1, json!({"name": "View 2"}));
    let prev = crate::commands::commands()
        .into_iter()
        .find(|c| c.id == "views.go:previous")
        .unwrap();
    assert_eq!(prev.input(&s).unwrap().1, json!({"name": "View 1"}));

    let rev = s.surface_revision;
    assert!(call("views.delete", json!({"name": "Plan"}), &mut s).ok());
    assert!(s.display.view("Plan").is_none());
    let e = call("journal.undo", json!({}), &mut s);
    assert_eq!(e.result["undone"], "views.delete");
    assert!(s.display.view("Plan").is_some());
    assert_eq!(s.surface_revision, rev, "a bookmark is not a redraw");
    let e = call("views.list", json!({}), &mut s);
    assert_eq!(e.result["views"].as_array().unwrap().len(), 3);
    assert_eq!(e.result["views"][1]["view"], "top");

    assert!(call("mesh.open", json!({"path": path}), &mut s).ok());
    assert!(
        s.display.views.is_empty(),
        "views are cameras of the old mesh"
    );
    assert!(next.input(&s).is_none());
}

/// Invariant: colour mode zone gives each cell zone of an OpenFOAM case
/// (cellZones) its own colour on the boundary and in the tree, and a
/// colour set on a zone wins. Breaks when the zone mode falls back to the
/// solid colour or ignores display.set_color; no other test colours by
/// zone.
#[test]
fn colour_by_cell_zone() {
    let mut s = session();
    let path = root().join("test-fixtures/openfoam/channel_ascii");
    assert!(call("mesh.open", json!({"path": path}), &mut s).ok());
    assert!(call("display.color_by", json!({"by": "zone"}), &mut s).ok());
    let m = &s.mesh.as_ref().unwrap().mesh;
    let left = murmel_engine::Item::parse("zone:left", m).unwrap();
    let right = murmel_engine::Item::parse("zone:right", m).unwrap();
    let d = &s.display;
    let (cl, cr) = (
        d.item_color(m, &s.tokens, left).unwrap(),
        d.item_color(m, &s.tokens, right).unwrap(),
    );
    assert_ne!(cl, cr);
    let colours: std::collections::BTreeSet<[u8; 3]> = (0..m.boundary.len())
        .map(|f| d.face_color(m, &s.tokens, f).0)
        .collect();
    assert!(
        colours.contains(&cl.0) && colours.contains(&cr.0),
        "{colours:?}"
    );
    assert!(
        call(
            "display.set_color",
            json!({"item": "zone:left", "color": "#102030"}),
            &mut s
        )
        .ok()
    );
    let m = &s.mesh.as_ref().unwrap().mesh;
    assert_eq!(
        s.display.item_color(m, &s.tokens, left).unwrap().hex(),
        "#102030"
    );
}

/// Invariant: a display holds several clip planes. clip.set with new adds
/// one (it becomes the current plane), plane picks one by its number,
/// and without plane the selected clip plane, else the last added,
/// changes; every enabled plane cuts, so two planes show fewer cells
/// than one; the eye (display.visibility) turns one plane off; clip.clear
/// removes one plane and renumbers the rest; undo brings it back; at
/// most MAX_CLIPS planes (CLIP002), unknown numbers are CLIP001 or
/// VIEW002. Breaks when tools act on the wrong plane, when a plane stops
/// cutting, or when removing one leaves the selection pointing at the
/// wrong plane; the surface tests check the geometry, not the tools.
#[test]
fn several_clip_planes() {
    let mut s = session();
    let path = root().join("test-fixtures/channel/foehncraft.vtu");
    assert!(call("mesh.open", json!({"path": path}), &mut s).ok());
    let all = s.mesh.as_ref().unwrap().mesh.cell_count();
    let e = call("clip.set", json!({"axis": "x"}), &mut s);
    let one = e.result["visible_cells"].as_u64().unwrap() as usize;
    assert_eq!(e.result["clip"]["id"], "clip:1");
    let e = call(
        "clip.set",
        json!({"new": true, "axis": "y", "mode": "flat"}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["clips"].as_array().unwrap().len(), 2);
    assert_eq!(e.result["clip"]["id"], "clip:2", "the new plane is current");
    let two = e.result["visible_cells"].as_u64().unwrap() as usize;
    assert!(two < one && one < all, "{two} < {one} < {all}");

    // A selected plane is the current one.
    assert!(call("select.item", json!({"item": "clip:1"}), &mut s).ok());
    let n1 = s.display.clips[0].normal;
    assert!(call("clip.set", json!({"flip": true}), &mut s).ok());
    assert_eq!(s.display.clips[0].normal, n1.map(|v| -v));
    assert_eq!(s.display.clips[1].mode, murmel_engine::ClipMode::Flat);
    let e = call("clip.set", json!({"plane": 2, "mode": "crinkle"}), &mut s);
    assert!(e.ok());
    assert_eq!(s.display.clips[1].mode, murmel_engine::ClipMode::Crinkle);
    assert_eq!(
        call("clip.set", json!({"plane": 3}), &mut s).diagnostics[0].code,
        "CLIP001"
    );
    assert_eq!(
        call("select.item", json!({"item": "clip:5"}), &mut s).diagnostics[0].code,
        "VIEW002"
    );
    let e = call("inspect.item", json!({"item": "clip:2"}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert!(
        e.result["rows"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["key"] == "offset")
    );
    assert!(call("view.fit", json!({"item": "clip:2"}), &mut s).ok());

    // The eye turns one plane off; the other still cuts.
    let e = call(
        "display.visibility",
        json!({"action": "hide", "items": ["clip:2"]}),
        &mut s,
    );
    assert!(!s.display.clips[1].enabled);
    assert!(e.result["hidden"].as_array().unwrap().is_empty());
    assert_eq!(e.result["visible_cells"].as_u64().unwrap() as usize, one);

    // Removing plane 1 renumbers plane 2; the selection forgets plane 1.
    assert!(call("clip.clear", json!({"plane": 1}), &mut s).ok());
    assert_eq!(s.display.clips.len(), 1);
    assert!(s.display.selection.is_empty());
    assert!(
        !s.display.clips[0].enabled,
        "the old plane 2 is now plane 1"
    );
    let e = call("journal.undo", json!({}), &mut s);
    assert_eq!(e.result["undone"], "clip.clear");
    assert_eq!(s.display.clips.len(), 2);

    // clip.rotate (the viewport's tilt arcs) tilts the plane named.
    let before = s.display.clips.clone();
    let e = call(
        "clip.rotate",
        json!({"plane": 2, "axis": "x", "deg": 30.0}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(s.display.clips[0], before[0]);
    assert_ne!(s.display.clips[1].normal, before[1].normal);
    let e = call(
        "clip.rotate",
        json!({"plane": 9, "axis": "x", "deg": 3.0}),
        &mut s,
    );
    assert_eq!(e.diagnostics[0].code, "CLIP001");

    for _ in 2..crate::tools::MAX_CLIPS {
        assert!(call("clip.set", json!({"new": true}), &mut s).ok());
    }
    let e = call("clip.set", json!({"new": true}), &mut s);
    assert_eq!(e.diagnostics[0].code, "CLIP002");
    assert!(call("clip.clear", json!({"all": true}), &mut s).ok());
    assert!(s.display.clips.is_empty());
}

/// Invariant: session files keep every clip plane in order (format
/// 1.2, `clips`), and a 1.1 file's single `clip` loads as plane 1.
/// Breaks when only the current plane is saved, or when older files
/// lose their plane; the round trip test saves one plane.
#[test]
fn sessions_keep_every_clip_plane() {
    let dir = scratch("session-clips");
    let mesh = channel_case(&dir.join("case"));
    let file = dir.join("case/clips.murmel");
    let mut s = session();
    assert!(call("mesh.open", json!({"path": mesh}), &mut s).ok());
    assert!(call("clip.set", json!({"axis": "x"}), &mut s).ok());
    assert!(
        call(
            "clip.set",
            json!({"new": true, "axis": "z", "mode": "flat"}),
            &mut s
        )
        .ok()
    );
    assert!(call("select.item", json!({"item": "clip:1"}), &mut s).ok());
    assert!(call("session.save", json!({"path": file}), &mut s).ok());
    let mut t = session();
    assert!(call("session.load", json!({"path": file}), &mut t).ok());
    assert_eq!(t.display.clips, s.display.clips);
    assert_eq!(t.display.current_clip(), Some(0));

    let mut v: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(
        v["format_version"],
        murmel_engine::session_file::SESSION_VERSION
    );
    let first = v["display"]["clips"][0].clone();
    let d = v["display"].as_object_mut().unwrap();
    d.remove("clips");
    d.insert("clip".into(), first);
    d.insert("selection".into(), json!([]));
    v["format_version"] = json!("1.1");
    let old = dir.join("case/old.murmel");
    std::fs::write(&old, v.to_string()).unwrap();
    let mut u = session();
    let e = call("session.load", json!({"path": old}), &mut u);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(u.display.clips, s.display.clips[..1]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Invariant (measuring, 2026-11-24): measure.add keeps a distance
/// between two points (the node-to-node length, with dx, dy, dz) and an
/// angle at its middle point as tree items measure:1, measure:2; a probe
/// at typed coordinates finds the cell holding them, one at a screen
/// point the cell under it; probe.at reads the same rows without keeping
/// anything. Rename, hide, select, fit and remove work on the ids, every
/// change is one undo step, and bad input fails with its code. Breaks
/// when a measuring tool skips the journal, a point is resolved against
/// the wrong mesh entity, or the ids stop matching the tree's; the engine
/// tests check the geometry, not the tools.
#[test]
fn measuring_tools() {
    let mut s = session();
    let channel = root().join("test-fixtures/channel/foehncraft.vtu");
    assert!(call("mesh.open", json!({"path": channel}), &mut s).ok());
    let m = s.mesh.as_ref().unwrap().mesh.clone();
    let (p0, p1) = (m.points[0], m.points[1]);
    let len: f64 = (0..3).map(|k| (p1[k] - p0[k]).powi(2)).sum::<f64>().sqrt();
    let e = call(
        "measure.add",
        json!({"kind": "distance", "points": [{"node": 0}, {"node": 1}]}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["id"], "measure:1");
    assert!((e.result["value"].as_f64().unwrap() - len).abs() < 1e-12);
    assert_eq!(e.result["points"][0]["snap"], "node");
    let e = call(
        "measure.add",
        json!({"kind": "angle", "points": [
            {"point": [1.0, 0.0, 0.0]}, {"point": [0.0, 0.0, 0.0]}, {"point": [0.0, 1.0, 0.0]}
        ]}),
        &mut s,
    );
    assert_eq!(e.result["id"], "measure:2");
    assert!((e.result["value"].as_f64().unwrap() - 90.0).abs() < 1e-9);
    assert_eq!(e.result["unit"], "°");
    assert_eq!(s.journal.undo.len(), 2, "each measurement is a step");

    // A probe at a cell's centroid finds that cell.
    let c = 123usize;
    let centre = murmel_engine::inspect::cell_centroid(&m, c);
    let e = call("probe.add", json!({"at": {"point": centre}}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["id"], "probe:1");
    assert_eq!(e.result["at"]["cell"], c);
    let rows = e.result["rows"].as_array().unwrap();
    let row = |k: &str| {
        rows.iter()
            .find(|r| r["key"] == k)
            .map(|r| r["value"].clone())
    };
    assert_eq!(row("cell"), Some(json!(format!("cell:{c}"))));
    assert_eq!(row("distance_to_centroid"), Some(json!(0.0)));
    // At the centre of the view: the cell under it, as inspect.at says.
    let under = call("inspect.at", json!({"ndc": [0.0, 0.0]}), &mut s);
    let e = call("probe.at", json!({"at": {"ndc": [0.0, 0.0]}}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(
        format!("cell:{}", e.result["at"]["cell"]),
        under.result["hit"]["cell"].as_str().unwrap()
    );
    assert_eq!(s.display.probes.len(), 1, "probe.at keeps nothing");
    let outside = call(
        "probe.at",
        json!({"at": {"point": [99.0, 0.0, 0.0]}}),
        &mut s,
    );
    assert_eq!(outside.result["rows"][2]["key"], "inside");
    assert_eq!(outside.result["rows"][2]["value"], false);

    // Rename, hide, select, properties, fit.
    assert!(
        call(
            "measure.rename",
            json!({"item": "measure:1", "name": "Inlet gap"}),
            &mut s
        )
        .ok()
    );
    assert_eq!(
        s.display.measurement(1).unwrap().name.as_deref(),
        Some("Inlet gap")
    );
    let bad = call(
        "measure.rename",
        json!({"item": "measure:1", "name": " "}),
        &mut s,
    );
    assert_eq!(bad.diagnostics[0].code, "MEAS003");
    let not = call(
        "measure.rename",
        json!({"item": "patch:inlet", "name": "x"}),
        &mut s,
    );
    assert_eq!(not.diagnostics[0].code, "VIEW002");
    assert!(
        call(
            "display.visibility",
            json!({"action": "hide", "items": ["measure:2", "probe:1"]}),
            &mut s
        )
        .ok()
    );
    assert!(!s.display.measurement(2).unwrap().visible);
    assert!(!s.display.probe(1).unwrap().visible);
    assert!(s.display.hidden.is_empty(), "not hidden as mesh items");
    assert!(call("display.visibility", json!({"action": "show_all"}), &mut s).ok());
    assert!(s.display.measurement(2).unwrap().visible);
    assert!(call("select.item", json!({"item": "measure:1"}), &mut s).ok());
    let e = call("inspect.item", json!({}), &mut s);
    assert_eq!(e.result["item"], "measure:1");
    let rows = e.result["rows"].as_array().unwrap();
    assert!(
        rows.iter()
            .any(|r| r["key"] == "distance" && r["unit"] == "m")
    );
    let cam = s.camera.clone();
    assert!(call("view.fit", json!({"item": "probe:1"}), &mut s).ok());
    assert_ne!(s.camera, cam, "fit frames the probe's cell");

    // Remove, undo, redo; the ids are not reused.
    let steps = s.journal.undo.len();
    let e = call("measure.remove", json!({"items": ["measure:1"]}), &mut s);
    assert_eq!(e.result["removed"], 1);
    assert!(s.display.selection.is_empty(), "the selection forgets it");
    assert!(call("journal.undo", json!({}), &mut s).ok());
    assert!(s.display.measurement(1).is_some(), "undo brings it back");
    assert!(call("journal.redo", json!({}), &mut s).ok());
    assert!(s.display.measurement(1).is_none());
    let e = call(
        "measure.add",
        json!({"kind": "distance", "points": [{"edge": [0, 1]}, {"cell": 0}]}),
        &mut s,
    );
    assert_eq!(e.result["id"], "measure:3", "the next after the highest");
    assert_eq!(e.result["points"][0]["snap"], "edge_midpoint");
    assert_eq!(s.journal.undo.len(), steps + 2);
    let e = call("measure.remove", json!({"all": true}), &mut s);
    assert_eq!(e.result["removed"], 3);

    // Bad input; the whole mesh in view again, so a corner is empty.
    assert!(call("view.standard", json!({"view": "front"}), &mut s).ok());
    let code = |s: &mut Session, tool: &str, input: serde_json::Value| {
        call(tool, input, s).diagnostics[0].code
    };
    let two = json!({"kind": "distance", "points": [{"node": 0, "cell": 1}, {"node": 1}]});
    assert_eq!(code(&mut s, "measure.add", two), "TOOL002");
    let short = json!({"kind": "angle", "points": [{"node": 0}, {"node": 1}]});
    assert_eq!(code(&mut s, "measure.add", short), "TOOL002");
    let far = json!({"kind": "distance", "points": [{"node": 0}, {"node": 999999}]});
    assert_eq!(code(&mut s, "measure.add", far), "MEAS002");
    let empty = json!({"at": {"ndc": [0.99, 0.99]}});
    assert_eq!(code(&mut s, "probe.add", empty), "MEAS001");
    let snap = call("measure.snap", json!({"ndc": [0.99, 0.99]}), &mut s);
    assert!(snap.ok() && snap.result["anchor"].is_null(), "empty space");
    assert_eq!(code(&mut s, "measure.remove", json!({})), "TOOL002");
    let e = call("measure.list", json!({}), &mut s);
    assert_eq!(e.result["measurements"], json!([]));
    assert_eq!(e.result["probes"], json!([]));
}

/// Invariant (stage 1 of field results): a FoehnCraft result opens with
/// its fields; colour by field takes the file's first field unless one
/// is named, keeps a vector's component, refuses a component of a
/// scalar (FIELD003), an unknown field (FIELD002) and a mesh without
/// fields (FIELD001); field.style validates every value (FIELD004),
/// keeps one style per field, fixes the range shown now when no bounds
/// are given, and is an undo step. A front end calling these tools with
/// a field the file does not have would otherwise colour nothing and
/// report success.
#[test]
fn field_tools() {
    let mut s = session();
    let e = call(
        "mesh.open",
        json!({"path": root().join("test-fixtures/channel/foehncraft.vtu")}),
        &mut s,
    );
    assert!(e.ok());
    let e = call("display.color_by", json!({"by": "field"}), &mut s);
    assert_eq!(e.diagnostics[0].code, "FIELD001");
    let path = root().join("test-fixtures/vtkhdf/channel_fields.vtkhdf");
    let e = call("mesh.open", json!({ "path": path }), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["format"], "vtkhdf");
    assert_eq!(e.result["fields"][0], "velocity");

    let e = call("field.list", json!({}), &mut s);
    assert_eq!(e.result["iteration"], 250);
    assert_eq!(e.result["fields"][0]["components"], 3);
    assert_eq!(e.result["fields"][0]["unit"], "m/s");
    assert!(e.result["fields"][0]["ranges"]["x"].is_array());
    assert_eq!(e.result["colormaps"][0]["id"], "rainbow_desaturated");
    assert!(e.result["shown"].is_null());

    let e = call("display.color_by", json!({"by": "field"}), &mut s);
    assert_eq!(e.result["color_by"], "field");
    assert_eq!(e.result["field"]["field"], "velocity");
    assert_eq!(e.result["field"]["title"], "|velocity|");
    assert_eq!(e.result["field"]["style"]["mode"], "smooth");
    let e = call(
        "display.color_by",
        json!({"by": "field", "component": "x"}),
        &mut s,
    );
    assert_eq!(e.result["field"]["title"], "velocity_x");
    let e = call("display.color_by", json!({"by": "solid"}), &mut s);
    assert!(e.result["field"].is_null());
    // Back to the field: the component chosen before stays.
    let e = call("display.color_by", json!({"by": "field"}), &mut s);
    assert_eq!(e.result["field"]["component"], "x");
    let e = call(
        "display.color_by",
        json!({"by": "field", "field": "pressure", "component": "y"}),
        &mut s,
    );
    assert_eq!(e.diagnostics[0].code, "FIELD003");
    let e = call(
        "display.color_by",
        json!({"by": "field", "field": "nope"}),
        &mut s,
    );
    assert_eq!(e.diagnostics[0].code, "FIELD002");
    let e = call(
        "display.color_by",
        json!({"by": "patch", "field": "pressure"}),
        &mut s,
    );
    assert_eq!(e.diagnostics[0].code, "TOOL002");
    let e = call(
        "display.color_by",
        json!({"by": "field", "field": "pressure"}),
        &mut s,
    );
    assert_eq!(e.result["field"]["title"], "pressure");
    let whole = e.result["field"]["range"].clone();

    for bad in [
        json!({"bands": 1}),
        json!({"bands": 65}),
        json!({"line_count": 0}),
        json!({"map": "jet2"}),
        json!({"range": "fixed", "min": 2.0, "max": 1.0}),
    ] {
        let e = call("field.style", bad.clone(), &mut s);
        assert_eq!(e.diagnostics[0].code, "FIELD004", "{bad}");
    }
    let before = s.journal.undo.len();
    let e = call(
        "field.style",
        json!({"mode": "banded", "bands": 8, "lines": true, "line_count": 7, "map": "turbo", "reverse": true}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["style"]["bands"], 8);
    assert_eq!(e.result["map"], "turbo");
    assert_eq!(s.journal.undo.len(), before + 1);
    // A fixed range without bounds keeps the range shown now.
    let e = call("field.style", json!({"range": "fixed"}), &mut s);
    assert_eq!(e.result["range"], whole);
    assert_eq!(e.result["style"]["range"]["fixed"]["min"], whole[0]);
    let e = call("field.style", json!({"min": -1.0, "max": 1.0}), &mut s);
    assert_eq!(e.result["range"], json!([-1.0, 1.0]));
    // Each field keeps its own style.
    let e = call("field.style", json!({"field": "k", "mode": "flat"}), &mut s);
    assert!(e.ok());
    assert_eq!(e.result["style"]["mode"], "banded");
    let e = call("field.list", json!({}), &mut s);
    let k = e.result["fields"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["name"] == "k")
        .unwrap()
        .clone();
    assert_eq!(k["style"]["mode"], "flat");
    let e = call(
        "field.style",
        json!({"field": "nope", "mode": "flat"}),
        &mut s,
    );
    assert_eq!(e.diagnostics[0].code, "FIELD002");
    let e = call("journal.undo", json!({}), &mut s);
    assert_eq!(e.result["undone"], "field.style");
    let e = call("field.style", json!({"reset": true}), &mut s);
    assert_eq!(e.result["style"]["mode"], "smooth");
    assert_eq!(e.result["range"], whole);
    // Properties and probes read the fields: a cell its own values, a
    // probe the values interpolated at its point (same names, in file
    // order; the boundary-only y+ only on a boundary face).
    let e = call("inspect.item", json!({"item": "cell:3"}), &mut s);
    let names: Vec<&str> = e.result["fields"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|f| f["name"].as_str())
        .collect();
    assert_eq!(
        names,
        ["velocity", "speed", "pressure", "k", "omega", "nu_t"]
    );
    let e = call("probe.at", json!({"at": {"cell": 3}}), &mut s);
    assert_eq!(e.result["fields"].as_array().unwrap().len(), 6);
    assert_eq!(e.result["fields"][0]["value"].as_array().unwrap().len(), 3);
    let m = s.mesh.as_ref().unwrap();
    let wall = m.mesh.boundary_face_id[0];
    let e = call(
        "inspect.item",
        json!({"item": format!("face:{wall}")}),
        &mut s,
    );
    assert!(
        e.result["fields"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["name"] == "y_plus" && f["location"] == "boundary"),
        "{}",
        e.result["fields"]
    );
}

/// Invariant (session format 1.4): the field shown, its component and
/// every field's style come back from a session file, and loading draws
/// the same field paint (range, map, bands, lines) as before; a file
/// naming a field the result does not have falls back to solid colour
/// and reports it as skipped. Without the field in the file a saved
/// result view would come back in the mesh colour.
#[test]
fn field_sessions_round_trip() {
    let dir = std::env::temp_dir().join(format!("murmel-field-session-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("fields.murmel");
    let path = root().join("test-fixtures/vtkhdf/channel_fields.vtkhdf");
    let mut s = session();
    assert!(call("mesh.open", json!({ "path": path }), &mut s).ok());
    let by = json!({"by": "field", "field": "velocity", "component": "z"});
    assert!(call("display.color_by", by, &mut s).ok());
    let style =
        json!({"mode": "banded", "bands": 6, "lines": true, "map": "magma", "range": "symmetric"});
    assert!(call("field.style", style, &mut s).ok());
    let k = json!({"field": "k", "range": "fixed", "min": 0.0, "max": 0.5});
    assert!(call("field.style", k, &mut s).ok());
    let e = call("session.save", json!({"path": file}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    let mut t = session();
    let e = call("session.load", json!({"path": file}), &mut t);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(t.display.field, s.display.field);
    assert_eq!(t.display.field_styles, s.display.field_styles);
    assert_eq!(t.field_paint(), s.field_paint());
    assert!(t.field_paint().is_some());

    let text = std::fs::read_to_string(&file)
        .unwrap()
        .replace("\"velocity\"", "\"vorticity\"");
    std::fs::write(&file, text).unwrap();
    let mut u = session();
    let e = call("session.load", json!({"path": file}), &mut u);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["skipped"], json!(["field:vorticity"]));
    assert_eq!(u.display.color_by, murmel_engine::ColorBy::Solid);
}

/// Invariant (stage 2 of field results, the maintainer's cards of
/// 2026-11-24): slice.set adds slices along an axis (normal towards the
/// eye), moves them by offset, spreads a series through the mesh from a
/// count alone or takes count and spacing, and refuses an unknown slice
/// (SLICE001), a ninth slice (SLICE002) and a bad series (SLICE003);
/// slice.rotate tilts the current slice about its pivot; iso.set takes
/// the field shown and the middle of its range by default, refuses a
/// mesh without fields (FIELD001), an unknown field (FIELD002), a ninth
/// iso-surface (ISO002) and an unknown one (ISO001); display.mesh_look
/// switches the geometry's faint outline while they show; each is one undo step, and the clear
/// tools remove one or all. A front end that called these with bad
/// input would otherwise draw nothing and report success.
#[test]
fn slice_and_iso_tools() {
    let mut s = session();
    let e = call(
        "mesh.open",
        json!({"path": root().join("test-fixtures/channel/foehncraft.vtu")}),
        &mut s,
    );
    assert!(e.ok());
    // Slices work without fields (in the cell colours); iso-surfaces
    // need them.
    let e = call("slice.set", json!({"axis": "x"}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["slices"].as_array().unwrap().len(), 1);
    let e = call("iso.set", json!({"value": 1.0}), &mut s);
    assert_eq!(e.diagnostics[0].code, "FIELD001");

    let path = root().join("test-fixtures/vtkhdf/channel_fields.vtkhdf");
    assert!(call("mesh.open", json!({ "path": path }), &mut s).ok());
    assert!(s.display.slices.is_empty(), "a new mesh starts without");
    let b = s.mesh.as_ref().unwrap().mesh.bounds();
    let before = s.journal.undo.len();
    let e = call("slice.set", json!({"axis": "y"}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    let sl = &e.result["slices"][0];
    assert_eq!(sl["id"], "slice:1");
    assert_eq!(sl["normal"][0], 0.0);
    assert_eq!(sl["normal"][1].as_f64().unwrap().abs(), 1.0);
    assert_eq!(s.journal.undo.len(), before + 1, "one undo step");
    let e = call("slice.set", json!({"offset": 0.01}), &mut s);
    assert!((e.result["slices"][0]["offset"].as_f64().unwrap() - 0.01).abs() < 1e-9);
    // A count alone spreads the series through the mesh.
    let e = call("slice.set", json!({"count": 4}), &mut s);
    let sl = &e.result["slices"][0];
    assert_eq!(sl["count"], 4);
    let height = (b.max[1] - b.min[1]) / 4.0;
    assert!((sl["spacing"].as_f64().unwrap() - height).abs() < 1e-9);
    let e = call("slice.set", json!({"count": 3, "spacing": 0.002}), &mut s);
    assert_eq!(e.result["slices"][0]["spacing"], 0.002);
    for (bad, code) in [
        (json!({"slice": 5}), "SLICE001"),
        (json!({"count": 0}), "SLICE003"),
        (json!({"count": 65}), "SLICE003"),
        (json!({"spacing": -1.0}), "SLICE003"),
        (json!({"new": true, "slice": 1}), "TOOL002"),
        (json!({"axis": "x", "normal": [1.0, 0.0, 0.0]}), "TOOL002"),
        (json!({"normal": [0.0, 0.0, 0.0]}), "TOOL002"),
    ] {
        let e = call("slice.set", bad.clone(), &mut s);
        assert_eq!(e.diagnostics[0].code, code, "{bad}");
    }
    for _ in 1..murmel_engine::extract::MAX_SLICES {
        assert!(call("slice.set", json!({"new": true, "axis": "z"}), &mut s).ok());
    }
    let e = call("slice.set", json!({"new": true, "axis": "z"}), &mut s);
    assert_eq!(e.diagnostics[0].code, "SLICE002");
    let e = call("slice.clear", json!({"slice": 2}), &mut s);
    assert_eq!(
        e.result["slices"].as_array().unwrap().len(),
        murmel_engine::extract::MAX_SLICES - 1
    );
    // slice.rotate tilts the slice selected.
    assert!(call("select.item", json!({"item": "slice:1"}), &mut s).ok());
    let n0 = s.display.slices[0].normal;
    let e = call(
        "slice.rotate",
        json!({"axis": [0.0, 0.0, 1.0], "deg": 90.0}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    let n1 = s.display.slices[0].normal;
    assert!((n0[1] - n1[0]).abs() < 1e-9 || (n0[1] + n1[0]).abs() < 1e-9);
    assert!(n1[1].abs() < 1e-9, "{n1:?}");
    let e = call("slice.clear", json!({"all": true}), &mut s);
    assert!(e.result["slices"].as_array().unwrap().is_empty());

    // Iso-surfaces: the field shown, the middle of its range.
    let by = json!({"by": "field", "field": "pressure"});
    let range = call("display.color_by", by, &mut s).result["field"]["range"].clone();
    let e = call("iso.set", json!({}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    let iso = &e.result["isos"][0];
    assert_eq!(iso["id"], "iso:1");
    assert_eq!(iso["field"], "pressure");
    assert_eq!(iso["unit"], "Pa");
    assert_eq!(iso["color"], "solid");
    let mid = 0.5 * (range[0].as_f64().unwrap() + range[1].as_f64().unwrap());
    assert!((iso["value"].as_f64().unwrap() - mid).abs() < 1e-9);
    let e = call(
        "iso.set",
        json!({"new": true, "field": "velocity", "component": "x", "value": 1.5, "color": "field"}),
        &mut s,
    );
    let iso = &e.result["isos"][1];
    assert_eq!(iso["title"], "velocity_x");
    assert_eq!(iso["color"], "field");
    for (bad, code) in [
        (json!({"iso": 9}), "ISO001"),
        (json!({"field": "nope"}), "FIELD002"),
        (json!({"field": "pressure", "component": "y"}), "FIELD003"),
    ] {
        let e = call("iso.set", bad.clone(), &mut s);
        assert_eq!(e.diagnostics[0].code, code, "{bad}");
    }
    for _ in 2..murmel_engine::extract::MAX_ISOS {
        assert!(call("iso.set", json!({"new": true}), &mut s).ok());
    }
    let e = call("iso.set", json!({"new": true}), &mut s);
    assert_eq!(e.diagnostics[0].code, "ISO002");
    // The surface draws them, the mesh see-through (card 2 of
    // 2026-12-01).
    assert!(s.display.see_through());
    let e = call("display.mesh_look", json!({"look": "faces"}), &mut s);
    assert_eq!(e.result["mesh_look"], "faces");
    let e = call("journal.undo", json!({}), &mut s);
    assert_eq!(e.result["undone"], "display.mesh_look");
    assert!(s.display.see_through());
    // Properties of each.
    let e = call("inspect.item", json!({"item": "iso:1"}), &mut s);
    let keys: Vec<&str> = e.result["rows"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|r| r["key"].as_str())
        .collect();
    assert!(
        keys.contains(&"field") && keys.contains(&"value"),
        "{keys:?}"
    );
    let e = call("iso.clear", json!({"iso": 1}), &mut s);
    assert_eq!(e.result["isos"][0]["field"], "velocity");
    let e = call("iso.clear", json!({"all": true}), &mut s);
    assert!(e.result["isos"].as_array().unwrap().is_empty());
    // The geometry took the outline once and keeps it (card of
    // 2026-12-01: "turn once").
    assert!(s.display.see_through());
}

/// Invariant: arrows.set takes the field shown when it is a vector (else
/// the file's first vector), draws arrows on the slices shown and, with
/// surface, on the mesh; it refuses a mesh without fields (FIELD001), a
/// scalar (ARROW001), an unknown field (FIELD002) and a density or scale
/// out of range (ARROW002); a change is one undo step; Alt + V shows and
/// hides them; arrows.clear removes them with their colour. A front end
/// that called it with bad input would otherwise draw nothing and report
/// success.
#[test]
fn arrow_tools() {
    let mut s = session();
    let vtu = root().join("test-fixtures/channel/foehncraft.vtu");
    assert!(call("mesh.open", json!({ "path": vtu }), &mut s).ok());
    let e = call("arrows.set", json!({}), &mut s);
    assert_eq!(e.diagnostics[0].code, "FIELD001");

    let path = root().join("test-fixtures/vtkhdf/channel_fields.vtkhdf");
    assert!(call("mesh.open", json!({ "path": path }), &mut s).ok());
    let by = json!({"by": "field", "field": "pressure"});
    assert!(call("display.color_by", by, &mut s).ok());
    // The field shown is a scalar: the file's first vector.
    let before = s.journal.undo.len();
    let e = call("arrows.set", json!({}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(s.journal.undo.len(), before + 1);
    let a = &e.result["arrows"];
    assert_eq!(a["field"], "velocity");
    assert_eq!(a["density"], 40);
    assert_eq!(a["length"], "floor");
    assert_eq!(a["color"], "magnitude");
    assert_eq!(a["id"], "arrows");
    // No slice and not on the surface: none drawn yet, and no colour
    // range of the arrows drawn.
    assert_eq!(a["drawn"], 0);
    assert!(a["range"].is_null());
    assert!(call("slice.set", json!({"axis": "z"}), &mut s).ok());
    // Coloured by their magnitude: over the field's whole range; the
    // slice's own spacing (the duct is 4 long: 40 along it).
    let e = call("arrows.set", json!({}), &mut s);
    let a = &e.result["arrows"];
    let spacing = a["slice_spacing"][0].as_f64().unwrap();
    assert!((spacing - 0.1).abs() < 1e-9, "{spacing}");
    let (lo, hi) = (
        a["range"][0].as_f64().unwrap(),
        a["range"][1].as_f64().unwrap(),
    );
    // Each component is kept within its cells' values, so a vector
    // rebuilt between cells may peak a hair above the largest cell's
    // magnitude, never by more.
    let top = a["color_range"][1].as_f64().unwrap();
    assert!(lo < hi && hi <= top * (1.0 + 1e-4), "{a}");
    let e = call(
        "arrows.set",
        json!({"length": "equal", "color": "field"}),
        &mut s,
    );
    assert_eq!(e.result["arrows"]["length"], "equal");
    assert!(e.result["arrows"]["color_range"].is_null());
    let drawn = e.result["arrows"]["drawn"].as_u64().unwrap();
    assert!(drawn > 100, "{drawn}");
    let e = call("arrows.set", json!({"surface": true}), &mut s);
    assert!(e.result["arrows"]["drawn"].as_u64().unwrap() > drawn);
    let e = call("arrows.set", json!({"in_plane": true}), &mut s);
    assert!(e.result["arrows"]["longest"].as_f64().unwrap() > 0.0);
    for (bad, code) in [
        (json!({"field": "pressure"}), "ARROW001"),
        (json!({"field": "lava"}), "FIELD002"),
        (json!({"density": 3}), "ARROW002"),
        (json!({"density": 201}), "ARROW002"),
        (json!({"scale": 0.0}), "ARROW002"),
        (json!({"scale": 101.0}), "ARROW002"),
        (json!({"length": "long"}), "TOOL002"),
        (json!({"shape": "cone"}), "TOOL002"),
    ] {
        let e = call("arrows.set", bad.clone(), &mut s);
        assert_eq!(e.diagnostics[0].code, code, "{bad}");
    }
    // Alt + V hides and shows them.
    let toggle = crate::commands::commands()
        .into_iter()
        .find(|c| c.keys.iter().any(|k| k == "Alt+V"))
        .unwrap();
    assert_eq!(toggle.id, "arrows.set:toggle");
    let crate::commands::Run::Dynamic(tool, input) = toggle.run else {
        panic!("Alt+V is not a tool call");
    };
    let e = call(tool, input(&s).unwrap(), &mut s);
    assert_eq!(e.result["arrows"]["enabled"], false);
    assert_eq!(s.mesh.as_ref().unwrap().surface.arrows, 0);
    let colour = json!({"item": "arrows", "color": "#ABCDEF"});
    assert!(call("display.set_color", colour, &mut s).ok());
    let e = call("arrows.clear", json!({}), &mut s);
    assert!(e.result["arrows"].is_null());
    assert!(s.display.colors.is_empty());
    // Without arrows, Alt + V adds them.
    let e = call(tool, input(&s).unwrap(), &mut s);
    assert_eq!(e.result["arrows"]["enabled"], true);
}

/// Invariant (session format 1.6): slices (with their series),
/// iso-surfaces (field, value, colour mode, own colour), the mesh's
/// look and the arrows (with their colour) come back from a session
/// file and draw the same surface; an iso-surface or arrows of a field
/// the result does not have (or arrows of a scalar) are skipped and
/// reported. Without them in the file a saved result view would come
/// back without its slices.
#[test]
fn extract_sessions_round_trip() {
    use murmel_engine::Item;
    use serde_json::Value;
    let dir = std::env::temp_dir().join(format!("murmel-extract-session-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("extracts.murmel");
    let path = root().join("test-fixtures/vtkhdf/channel_fields.vtkhdf");
    let mut s = session();
    assert!(call("mesh.open", json!({ "path": path }), &mut s).ok());
    let by = json!({"by": "field", "field": "velocity"});
    assert!(call("display.color_by", by, &mut s).ok());
    assert!(call("slice.set", json!({"axis": "x", "count": 3}), &mut s).ok());
    let iso = json!({"field": "speed", "value": 1.2});
    assert!(call("iso.set", iso, &mut s).ok());
    let iso = json!({"new": true, "field": "k", "value": 0.05, "color": "field"});
    assert!(call("iso.set", iso, &mut s).ok());
    let colour = json!({"item": "iso:1", "color": "#123456"});
    assert!(call("display.set_color", colour, &mut s).ok());
    assert!(call("display.mesh_look", json!({"look": "faces"}), &mut s).ok());
    let arrows =
        json!({"surface": true, "density": 30, "scale": 1.5, "length": "equal", "color": "field"});
    assert!(call("arrows.set", arrows, &mut s).ok());
    let colour = json!({"item": "arrows", "color": "#ABCDEF"});
    assert!(call("display.set_color", colour, &mut s).ok());
    let e = call("session.save", json!({"path": file}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    let text = std::fs::read_to_string(&file).unwrap();
    let version = murmel_engine::session_file::SESSION_VERSION;
    assert!(
        text.contains(&format!("\"format_version\": \"{version}\"")),
        "{text}"
    );

    let mut t = session();
    let e = call("session.load", json!({"path": file}), &mut t);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(t.display.slices, s.display.slices);
    assert_eq!(t.display.isos, s.display.isos);
    assert_eq!(t.display.mesh_look, s.display.mesh_look);
    assert_eq!(t.display.arrows, s.display.arrows);
    assert!(t.display.arrows.as_ref().is_some_and(|a| a.surface));
    assert_eq!(t.display.colors, s.display.colors);
    let (a, b) = (
        &s.mesh.as_ref().unwrap().surface,
        &t.mesh.as_ref().unwrap().surface,
    );
    assert_eq!(a.indices.len(), b.indices.len());
    assert_eq!(a.field_range, b.field_range);

    let text = text.replace("\"k\"", "\"tke\"");
    std::fs::write(&file, text).unwrap();
    let mut u = session();
    let e = call("session.load", json!({"path": file}), &mut u);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["skipped"], json!(["field:tke"]));
    assert_eq!(u.display.isos.len(), 1);
    // Arrows of a scalar field are left out, with their colour.
    let mut v: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    v["display"]["arrows"]["field"] = json!("pressure");
    std::fs::write(&file, v.to_string()).unwrap();
    let mut w = session();
    let e = call("session.load", json!({"path": file}), &mut w);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert!(
        e.result["skipped"]
            .as_array()
            .unwrap()
            .contains(&json!("field:pressure"))
    );
    assert!(w.display.arrows.is_none());
    assert!(!w.display.colors.contains_key(&Item::Arrows));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Invariant: export.movie writes the frames its motion makes (a part
/// turn, a clip sweep, a flight with holds) at the size asked, as PNG
/// frames or an animated GIF, counts them in the progress, takes a
/// Cancel, and leaves the camera and the clip planes as they were; the
/// fields of another motion, missing planes or views, and bad rates are
/// refused with their codes. Breaks when a motion makes the wrong number
/// of frames, the movie stands still, or the view is left moved; the
/// engine tests check the motions without rendering.
#[test]
fn export_movie_formats_and_motions() {
    use std::sync::Arc;

    use crate::movie::{Progress, with_progress};
    let mut s = session();
    let dir = scratch("movie");
    let e = call(
        "export.movie",
        json!({"path": dir.join("none.gif"), "motion": "orbit"}),
        &mut s,
    );
    assert_eq!(e.diagnostics[0].code, "VIEW001");
    let channel = root().join("test-fixtures/channel/foehncraft.vtu");
    assert!(call("mesh.open", json!({"path": channel}), &mut s).ok());
    s.viewport = [320.0, 200.0];
    let camera = s.camera.clone();
    let small = |mut v: serde_json::Value| {
        v["width"] = json!(64);
        v["height"] = json!(40);
        v["fps"] = json!(10);
        v
    };

    // A part turn as PNG frames, counted in the progress.
    let p = Arc::new(Progress::default());
    let e = with_progress(p.clone(), || {
        call(
            "export.movie",
            small(
                json!({"path": dir.join("orbit"), "motion": "orbit", "degrees": 90, "seconds": 0.3}),
            ),
            &mut s,
        )
    });
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["frames"], 3);
    assert_eq!(e.result["format"], "png");
    assert_eq!((p.done(), p.total()), (3, 3));
    let (w, h, first) = murmel_render::read_png(&dir.join("orbit/frame-00001.png")).unwrap();
    let (_, _, last) = murmel_render::read_png(&dir.join("orbit/frame-00003.png")).unwrap();
    assert_eq!((w, h), (64, 40));
    assert_ne!(first, last, "the camera did not turn");
    assert!(!dir.join("orbit/frame-00004.png").exists());
    assert_eq!(s.camera, camera, "the camera stays");

    // A clip sweep as a GIF that loops; the plane goes back.
    assert!(call("clip.set", json!({"axis": "x"}), &mut s).ok());
    let clips = s.display.clips.clone();
    let gif_path = dir.join("sweep.gif");
    let e = call(
        "export.movie",
        small(json!({"path": gif_path, "motion": "clip", "seconds": 0.4, "legend": false})),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(
        (e.result["frames"].clone(), e.result["fps"].clone()),
        (json!(4), json!(10.0))
    );
    let mut opts = gif::DecodeOptions::new();
    opts.set_color_output(gif::ColorOutput::RGBA);
    let mut dec = opts
        .read_info(std::fs::File::open(&gif_path).unwrap())
        .unwrap();
    assert_eq!((dec.width(), dec.height()), (64, 40));
    let mut frames = Vec::new();
    while let Some(f) = dec.read_next_frame().unwrap() {
        assert_eq!(f.delay, 10);
        frames.push(f.buffer.to_vec());
    }
    assert_eq!(frames.len(), 4);
    assert_ne!(frames[0], frames[3], "the plane did not move");
    assert_eq!(s.display.clips, clips, "the plane stays");

    // A flight through two saved views: two frames at each, two between.
    assert!(call("views.save", json!({"name": "a"}), &mut s).ok());
    assert!(call("view.standard", json!({"view": "top"}), &mut s).ok());
    assert!(call("views.save", json!({"name": "b"}), &mut s).ok());
    let e = call(
        "export.movie",
        small(json!({"path": dir.join("flight"), "motion": "views", "hold": 0.2, "travel": 0.3})),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["frames"], 2 * 2 + 2);
    assert_eq!(e.result["motion"]["views"], json!(["a", "b"]));

    // A cancelled GIF leaves no file behind.
    let p = Arc::new(Progress::default());
    p.cancel();
    let cancelled = dir.join("cancelled.gif");
    let e = with_progress(p, || {
        call(
            "export.movie",
            small(json!({"path": cancelled, "motion": "orbit"})),
            &mut s,
        )
    });
    assert_eq!(e.diagnostics[0].code, "EXPORT006");
    assert!(!cancelled.exists());

    let refused = |v: serde_json::Value, s: &mut Session| {
        let mut v = v;
        v["path"] = json!(dir.join("refused.gif"));
        call("export.movie", v, s).diagnostics[0].code
    };
    assert_eq!(
        refused(json!({"motion": "clip", "degrees": 90}), &mut s),
        "TOOL002"
    );
    assert_eq!(
        refused(json!({"motion": "views", "views": ["a", "nope"]}), &mut s),
        "EXPORT005"
    );
    assert_eq!(
        refused(json!({"motion": "views", "views": ["a"]}), &mut s),
        "EXPORT005"
    );
    assert_eq!(
        refused(json!({"motion": "orbit", "fps": 0}), &mut s),
        "EXPORT001"
    );
    assert_eq!(
        refused(
            json!({"motion": "orbit", "seconds": 1200, "fps": 60}),
            &mut s
        ),
        "EXPORT001"
    );
    assert_eq!(
        refused(
            json!({"motion": "orbit", "format": "mp4", "transparent": true}),
            &mut s
        ),
        "EXPORT001"
    );
    assert!(call("clip.clear", json!({}), &mut s).ok());
    assert_eq!(refused(json!({"motion": "clip"}), &mut s), "EXPORT005");
    assert!(!dir.join("refused.gif").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Invariant: with ffmpeg installed an MP4 is written (an ISO media file,
/// odd sides made even); without one the call fails with EXPORT002 and
/// writes nothing. Each machine runs the half its ffmpeg allows and
/// prints which; the fake ffmpeg test in `movie.rs` checks the pipe
/// everywhere.
#[test]
fn export_movie_mp4() {
    let mut s = session();
    let dir = scratch("movie-mp4");
    let channel = root().join("test-fixtures/channel/foehncraft.vtu");
    assert!(call("mesh.open", json!({"path": channel}), &mut s).ok());
    let out = dir.join("turn.mp4");
    let e = call(
        "export.movie",
        json!({"path": out, "motion": "orbit", "seconds": 0.3, "fps": 10, "width": 65, "height": 41}),
        &mut s,
    );
    match crate::movie::find_ffmpeg(std::env::var_os("MURMEL_FFMPEG"), std::env::var_os("PATH")) {
        Ok(ffmpeg) => {
            assert!(e.ok(), "{:?}", e.diagnostics);
            assert_eq!(
                (e.result["width"].clone(), e.result["height"].clone()),
                (json!(64), json!(40))
            );
            let bytes = std::fs::read(&out).unwrap();
            assert_eq!(&bytes[4..8], b"ftyp", "not an MP4");
            eprintln!(
                "MP4 made with {} ({})",
                ffmpeg.display(),
                e.result["encoder"]
            );
        }
        Err(_) => {
            assert_eq!(e.diagnostics[0].code, "EXPORT002");
            assert!(!out.exists());
            eprintln!("no ffmpeg here: checked EXPORT002 only");
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Invariant: field.catalogue lists every quantity with its inputs and
/// where the reference values start from; field.derive adds the field
/// (no journal step), takes reference values in part and says where
/// the rest came from, removes it again, and refuses what cannot be
/// derived with its code. Breaks when a tool reads the wrong input or
/// the reference values given are not the ones used.
#[test]
fn derived_field_tools() {
    let mut s = session();
    let path = root().join("test-fixtures/vtkhdf/channel_fields.vtkhdf");
    assert!(call("mesh.open", json!({ "path": path }), &mut s).ok());
    let e = call("field.catalogue", json!({}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    let qs = e.result["quantities"].as_array().unwrap();
    assert_eq!(qs.len(), murmel_engine::derive::Quantity::ALL.len());
    // The velocity and pressure ones can be made from the channel's
    // fields; the turbulence ones need k, ω or ε and ν_t.
    for q in qs {
        let group = q["group"].as_str().unwrap();
        if matches!(group, "vortices" | "pressure" | "turbomachinery") {
            assert_eq!(q["available"], true, "{q}");
        }
    }
    assert_eq!(qs[0]["inputs"][0]["field"], "velocity");
    assert_eq!(e.result["rotation"]["from"], "built_in");
    assert_eq!(
        e.result["rotation"]["zones"][0]["axis"],
        json!([0.0, 0.0, 1.0])
    );
    assert_eq!(e.result["reference"]["from"]["density"], "built_in");
    assert_eq!(e.result["reference"]["density"], 1.225);

    let before = s.journal.undo.len();
    let e = call("field.derive", json!({"quantity": "vorticity"}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(s.journal.undo.len(), before);
    assert_eq!(e.result["field"], "vorticity");
    assert_eq!(e.result["places"][0]["components"], 3);
    assert_eq!(e.result["places"][0]["unit"], "1/s");
    assert!(
        call(
            "display.color_by",
            json!({"by": "field", "field": "vorticity"}),
            &mut s
        )
        .ok()
    );

    let e = call(
        "field.derive",
        json!({"quantity": "pressure-coefficient", "reference": {"velocity": 2.0}}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["recipe"]["reference"]["velocity"], 2.0);
    assert_eq!(e.result["recipe"]["reference"]["density"], 1.225);
    assert_eq!(e.result["reference_from"]["velocity"], "given");
    assert_eq!(e.result["reference_from"]["density"], "built_in");
    // Made again: the values not given are its own.
    let e = call(
        "field.derive",
        json!({"quantity": "pressure-coefficient", "reference": {"density": 1.0}}),
        &mut s,
    );
    assert_eq!(e.result["recipe"]["reference"]["velocity"], 2.0);
    assert_eq!(e.result["reference_from"]["velocity"], "kept");
    let e = call("field.catalogue", json!({}), &mut s);
    let cp = e.result["quantities"]
        .as_array()
        .unwrap()
        .iter()
        .find(|q| q["quantity"] == "pressure-coefficient")
        .unwrap();
    assert_eq!(cp["derived"]["reference"]["density"], 1.0);

    for (input, code) in [
        (
            json!({"quantity": "lambda2", "velocity": "pressure"}),
            "FIELD006",
        ),
        (
            json!({"quantity": "lambda2", "velocity": "nothing"}),
            "FIELD005",
        ),
        (
            json!({"quantity": "total-pressure", "reference": {"density": -1.0}}),
            "FIELD007",
        ),
        (
            json!({"quantity": "vorticity", "reference": {"density": 1.0}}),
            "TOOL002",
        ),
        (json!({"quantity": "vortex-magic"}), "TOOL002"),
        (json!({"quantity": "helicity", "mean_k": "k"}), "TOOL002"),
        (
            json!({"quantity": "q-criterion", "remove": true}),
            "FIELD009",
        ),
    ] {
        let e = call("field.derive", input.clone(), &mut s);
        assert_eq!(e.diagnostics[0].code, code, "{input}");
    }
    let e = call(
        "field.derive",
        json!({"quantity": "vorticity", "remove": true}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert!(s.fields().unwrap().get("vorticity").is_none());
}

/// Invariant: beside FoehnCraft's case the turbomachinery quantities
/// take its turning zones and the wall distance its walls, the
/// catalogue says so, and values given win; the turbulence quantities
/// need their fields. Breaks when the case beside the result is not
/// read or a given rotation is replaced by the case's.
#[test]
fn derived_fields_from_the_case() {
    let dir = std::env::temp_dir().join(format!("murmel-derived-case-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("fields.vtkhdf");
    std::fs::copy(
        root().join("test-fixtures/vtkhdf/channel_fields.vtkhdf"),
        &path,
    )
    .unwrap();
    let mut s = session();
    assert!(call("mesh.open", json!({ "path": path }), &mut s).ok());
    let e = call("field.catalogue", json!({}), &mut s);
    let patches: Vec<String> = e.result["walls"]["mesh_patches"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p.as_str().unwrap().to_string())
        .collect();
    assert!(patches.len() >= 2, "{patches:?}");
    std::fs::write(
        dir.join("case.resolved.toml"),
        format!(
            "[[mrf]]\norigin = [0.0, 0.0, 0.0]\naxis = [1, 0, 0]\nrpm = 1200.0\n[boundary.{}]\ntype = \"wall\"\n[boundary.{}]\ntype = \"velocity-inlet\"\n",
            patches[0], patches[1]
        ),
    )
    .unwrap();
    let e = call("field.catalogue", json!({}), &mut s);
    assert_eq!(e.result["rotation"]["from"], "case");
    assert_eq!(e.result["rotation"]["zones"][0]["rpm"], 1200.0);
    assert_eq!(e.result["walls"]["patches"], json!([patches[0]]));

    let e = call("field.derive", json!({"quantity": "flow-angle"}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["rotation_from"], "case");
    assert_eq!(e.result["recipe"]["rotation"]["zones"][0]["rpm"], 1200.0);
    assert_eq!(e.result["places"][0]["unit"], "°");
    let mine = json!({"zones": [{"origin": [0, 0, 0], "axis": [0, 0, 1], "rpm": 10}]});
    let e = call(
        "field.derive",
        json!({"quantity": "relative-velocity", "rotation": mine}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["rotation_from"], "given");
    assert_eq!(e.result["recipe"]["rotation"]["zones"][0]["rpm"], 10.0);

    let e = call("field.derive", json!({"quantity": "wall-distance"}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["recipe"]["walls"], json!([patches[0]]));
    assert_eq!(e.result["places"][0]["unit"], "m");
    let r = e.result["places"][0]["range"].as_array().unwrap();
    assert!(r[0].as_f64().unwrap() > 0.0, "{r:?}");

    for (input, code) in [
        (
            json!({"quantity": "viscosity-ratio", "nu_t": "nothing"}),
            "FIELD005",
        ),
        (
            json!({"quantity": "flow-angle", "rotation": {"zones": [{"zone": "impeller", "origin": [0, 0, 0], "axis": [0, 0, 1], "rpm": 1}]}}),
            "FIELD016",
        ),
        (
            json!({"quantity": "wall-distance", "walls": ["nowhere"]}),
            "FIELD017",
        ),
        (
            json!({"quantity": "vorticity", "rotation": mine}),
            "TOOL002",
        ),
        (json!({"quantity": "flow-angle", "walls": []}), "TOOL002"),
    ] {
        let e = call("field.derive", input.clone(), &mut s);
        assert!(!e.ok(), "{input} was made: {}", e.result);
        assert_eq!(e.diagnostics[0].code, code, "{input}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Invariant: field.calculate adds a formula's field (no journal step),
/// says what it reads and where it has no value, computes your kept
/// formula by its name alone, makes the fields read from it again, and
/// refuses bad formulas with the codes of diag.codes; your formulas are
/// written to settings.toml and load back, and field.catalogue lists
/// them with the calculated fields and the functions. Breaks when a
/// kept formula is lost between settings and the session.
#[test]
fn calculator_tools() {
    let dir = std::env::temp_dir().join(format!("murmel-calc-{}", std::process::id()));
    let mut s = session();
    s.config_dir = Some(dir.clone());
    let path = root().join("test-fixtures/vtkhdf/channel_fields.vtkhdf");
    assert!(call("mesh.open", json!({ "path": path }), &mut s).ok());

    let before = s.journal.undo.len();
    let e = call(
        "field.calculate",
        json!({"name": "speed2", "formula": "mag(velocity) ^ 2", "unit": "m2/s2"}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(s.journal.undo.len(), before);
    assert_eq!(e.result["field"], "speed2");
    assert_eq!(e.result["reads"], json!(["velocity"]));
    assert_eq!(e.result["places"][0]["unit"], "m2/s2");
    assert_eq!(e.result["places"][0]["no_value"], 0);
    let e = call(
        "field.calculate",
        json!({"name": "root", "formula": "sqrt(pressure - 1e9)"}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert!(e.result["places"][0]["no_value"].as_u64().unwrap() > 0);

    // Kept, then computed by its name; settings.toml has it.
    let e = call(
        "settings.keep_formula",
        json!({"name": "half", "formula": "speed2 / 2"}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    let (st, _, problems) = murmel_engine::settings::load(&dir, false);
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(st.formulas.len(), 1);
    assert_eq!(st.formulas[0].formula, "speed2 / 2");
    let e = call("field.calculate", json!({"name": "half"}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["formula"]["formula"], "speed2 / 2");
    // speed2 made again makes half again.
    let e = call(
        "field.calculate",
        json!({"name": "speed2", "formula": "dot(velocity, velocity)"}),
        &mut s,
    );
    assert_eq!(e.result["made_again"], json!(["half"]));

    let e = call("field.catalogue", json!({}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["formulas"][0]["computed"], true);
    let calc = e.result["calculated"].as_array().unwrap();
    assert_eq!(calc.len(), 3);
    assert_eq!(calc[2]["kept"], true);
    assert!(
        e.result["functions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["name"] == "curl")
    );

    for (input, code) in [
        (json!({"name": "x1", "formula": "velocity +"}), "FIELD011"),
        (json!({"name": "x1", "formula": "nothing * 2"}), "FIELD012"),
        (
            json!({"name": "x1", "formula": "velocity * velocity"}),
            "FIELD013",
        ),
        (json!({"name": "vorticity", "formula": "1"}), "FIELD014"),
        (json!({"name": "speed2", "formula": "half"}), "FIELD015"),
        (json!({"name": "pressure", "formula": "1"}), "FIELD008"),
        (json!({"name": "nope"}), "TOOL002"),
        (json!({"name": "speed2", "remove": true}), "FIELD010"),
        (json!({"name": "velocity", "remove": true}), "FIELD009"),
        (
            json!({"name": "half", "formula": "1", "remove": true}),
            "TOOL002",
        ),
    ] {
        let e = call("field.calculate", input.clone(), &mut s);
        assert_eq!(e.diagnostics[0].code, code, "{input}: {:?}", e.diagnostics);
    }
    let e = call(
        "settings.keep_formula",
        json!({"name": "bad", "formula": "(1"}),
        &mut s,
    );
    assert_eq!(e.diagnostics[0].code, "FIELD011");
    for n in ["half", "speed2", "root"] {
        let e = call(
            "field.calculate",
            json!({"name": n, "remove": true}),
            &mut s,
        );
        assert!(e.ok(), "{n}: {:?}", e.diagnostics);
    }
    assert!(call("settings.forget_formula", json!({"name": "half"}), &mut s).ok());
    assert!(s.formulas.is_empty());
    let e = call("settings.forget_formula", json!({"name": "half"}), &mut s);
    assert_eq!(e.diagnostics[0].code, "TOOL002");
    let _ = std::fs::remove_dir_all(dir);
}

/// Parcels at the centre of the channel's box and spread through it, in
/// FoehnCraft's layout, written to a fresh file.
fn parcel_file(s: &Session, name: &str) -> PathBuf {
    use murmel_mesh::{Field, Location};
    let b = s.mesh.as_ref().unwrap().mesh.bounds();
    let at = |t: f64| [0, 1, 2].map(|k| b.min[k] + t * (b.max[k] - b.min[k]));
    let points: Vec<[f64; 3]> = (1..=9).map(|i| at(i as f64 / 10.0)).collect();
    let n = points.len();
    let scalar = |name: &str, values: Vec<f64>| Field {
        name: name.into(),
        unit: None,
        location: Location::Point,
        components: 1,
        values,
    };
    let fields = vec![
        Field {
            name: "velocity".into(),
            unit: None,
            location: Location::Point,
            components: 3,
            values: (0..3 * n).map(|i| (i % 3) as f64).collect(),
        },
        scalar("diameter", (1..=n).map(|i| i as f64 * 1e-5).collect()),
        scalar("parcel_id", (0..n).map(|i| i as f64).collect()),
    ];
    let dir = std::env::temp_dir().join(format!("murmel-parcel-tools-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    murmel_mesh::parcels::write_parcels(&path, &points, &fields, 0.5, 100, "channel").unwrap();
    path
}

/// Invariant: parcels.open needs no mesh, reads a parcel file
/// and draws every parcel coloured by diameter with a colour bar of its
/// own; parcels.set colours by a vector component, sizes by diameter,
/// filters by diameter (and refuses an injector filter on a file without
/// injectors, listing its fields: PARCEL002), refuses a scale out of
/// range (PARCEL003); a clip plane drops the parcels it cuts away; each
/// call is one undo step; a session file brings them back with their
/// settings; parcels.clear removes them with their colour. A front end
/// that called these with bad input would otherwise draw nothing and
/// report success.
#[test]
fn parcel_tools() {
    let mut s = session();
    let e = call("parcels.open", json!({"path": "nowhere.vtkhdf"}), &mut s);
    assert_ne!(e.diagnostics[0].code, "VIEW001");
    let mesh = root().join("test-fixtures/vtkhdf/channel_fields.vtkhdf");
    assert!(call("mesh.open", json!({ "path": mesh }), &mut s).ok());
    let e = call("parcels.set", json!({}), &mut s);
    assert_eq!(e.diagnostics[0].code, "PARCEL001");
    let path = parcel_file(&s, "parcels_000100.vtkhdf");
    let before = s.journal.undo.len();
    let e = call("parcels.open", json!({ "path": path }), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(s.journal.undo.len(), before + 1);
    let p = &e.result["parcels"];
    assert_eq!(p["parcels"], 9);
    assert_eq!(p["drawn"], 9);
    assert_eq!(p["time"], 0.5);
    assert_eq!(p["step"], 100);
    assert_eq!(p["color"]["name"], "diameter");
    assert_eq!(p["color_range"][0], 1e-5);
    assert!((p["color_range"][1].as_f64().unwrap() - 9e-5).abs() < 1e-18);
    assert!(s.display.see_through(), "the mesh is see-through");
    let bars = murmel_engine::Legend::own_bars(&s);
    assert!(
        bars.iter()
            .any(|(o, _)| *o == murmel_engine::legend::Owner::Parcels),
        "the parcels have a colour bar of their own"
    );
    // 20 triangles a parcel among the extras.
    let surface = &s.mesh.as_ref().unwrap().surface;
    assert_eq!(
        surface.tri_cell.len() - surface.extras_at.indices / 3,
        9 * 20
    );
    let e = call("parcels.set", json!({"enabled": false}), &mut s);
    assert_eq!(e.result["parcels"]["drawn"], 0);
    assert!(
        s.display.see_through(),
        "the geometry keeps the look it took once (card of 2026-12-01)"
    );
    let e = call(
        "parcels.set",
        json!({"enabled": true, "color": "velocity", "component": "y", "size": "diameter", "scale": 2.0}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    let p = &e.result["parcels"];
    assert_eq!(p["color"]["component"], "y");
    // Every y component is 1: the range widens about it.
    let r = [0, 1].map(|k| p["color_range"][k].as_f64().unwrap());
    assert!(
        (r[0] - 0.999).abs() < 1e-12 && (r[1] - 1.001).abs() < 1e-12,
        "{r:?}"
    );
    assert_eq!(p["size"], "diameter");
    let e = call("parcels.set", json!({"diameter": [2.5e-5, 6.5e-5]}), &mut s);
    assert_eq!(e.result["parcels"]["drawn"], 4);
    let e = call("parcels.set", json!({"diameter": null}), &mut s);
    assert_eq!(e.result["parcels"]["drawn"], 9);
    for (bad, code) in [
        (json!({"injector": 1}), "PARCEL002"),
        (json!({"color": "temperature"}), "PARCEL002"),
        (json!({"scale": 0.0}), "PARCEL003"),
        (json!({"scale": 101.0}), "PARCEL003"),
        (json!({"diameter": [2.0, 1.0]}), "PARCEL003"),
        (json!({"map": "plaid"}), "PARCEL003"),
        (json!({"size": "huge"}), "TOOL002"),
    ] {
        let e = call("parcels.set", bad.clone(), &mut s);
        assert_eq!(e.diagnostics[0].code, code, "{bad}");
    }
    let e = call("parcels.set", json!({"color": "temperature"}), &mut s);
    assert!(
        e.diagnostics[0]
            .message
            .contains("velocity, diameter, parcel_id"),
        "{}",
        e.diagnostics[0].message
    );
    // A clip plane through the middle leaves about half.
    assert!(call("clip.set", json!({"axis": "x"}), &mut s).ok());
    let drawn = s.mesh.as_ref().unwrap().surface.parcels;
    assert!((3..=6).contains(&drawn), "{drawn}");
    assert!(call("clip.clear", json!({}), &mut s).ok());
    // A session brings them back.
    let colour = json!({"item": "parcels", "color": "#ABCDEF"});
    assert!(call("display.set_color", colour, &mut s).ok());
    let file = path.with_extension("murmel");
    assert!(call("session.save", json!({ "path": file }), &mut s).ok());
    assert!(call("parcels.clear", json!({}), &mut s).ok());
    assert!(s.display.parcels.is_none() && s.display.colors.is_empty());
    assert_eq!(s.mesh.as_ref().unwrap().surface.parcels, 0);
    let e = call("session.load", json!({ "path": file }), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    let v = s.display.parcels.as_ref().unwrap();
    assert_eq!(v.scale, 2.0);
    assert_eq!(v.color.as_ref().unwrap().name, "velocity");
    assert_eq!(s.mesh.as_ref().unwrap().surface.parcels, 9);
    assert!(s.display.colors.contains_key(&murmel_engine::Item::Parcels));
    // The palette's toggle hides them.
    let toggle = crate::commands::commands()
        .into_iter()
        .find(|c| c.id == "parcels.set:toggle")
        .unwrap();
    let (tool, input) = toggle.input(&s).unwrap();
    let e = call(tool, input, &mut s);
    assert_eq!(e.result["parcels"]["enabled"], false);
}

/// A run of two time steps of the channel (the same mesh and fields) with
/// parcels: fields_000010/20.vtkhdf, spray/parcels_000010/20.vtkhdf and,
/// with `manifest`, a series.json giving times 0.1 and 0.2.
fn series_run(s: &mut Session, name: &str, manifest: bool) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("murmel-series-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("spray")).unwrap();
    let mesh = root().join("test-fixtures/vtkhdf/channel_fields.vtkhdf");
    assert!(call("mesh.open", json!({ "path": mesh }), s).ok());
    for step in [10u64, 20] {
        std::fs::copy(&mesh, dir.join(format!("fields_{step:06}.vtkhdf"))).unwrap();
        let p = parcel_file(s, &format!("parcels_{step:06}.vtkhdf"));
        std::fs::copy(&p, dir.join(format!("spray/parcels_{step:06}.vtkhdf"))).unwrap();
    }
    if manifest {
        let entry = |step: u64, t: f64| {
            json!({"step": step, "time": t, "extra": true, "files": {
                "fields": format!("fields_{step:06}.vtkhdf"),
                "parcels": format!("spray/parcels_{step:06}.vtkhdf")}})
        };
        let m = json!({"format": "foehncraft.series", "format_version": 1, "case": "channel",
            "entries": [entry(10, 0.1), entry(20, 0.2)]});
        std::fs::write(dir.join("series.json"), m.to_string()).unwrap();
    }
    call("mesh.close", json!({}), s);
    dir
}

/// Invariant: a run whose steps have only parcels plays without a mesh,
/// each step drawing its own parcels. Breaks if a series asked for a mesh
/// it does not read (VIEW001 before 2026-12-23).
#[test]
fn a_series_of_parcels_alone_needs_no_mesh() {
    let mut s = session();
    let dir = series_run(&mut s, "parcels-alone", false);
    for step in [10, 20] {
        std::fs::remove_file(dir.join(format!("fields_{step:06}.vtkhdf"))).unwrap();
    }
    let e = call("series.open", json!({ "path": dir }), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert!(s.mesh.is_none());
    assert_eq!(s.surface().unwrap().parcels, 9);
    let e = call("series.go", json!({"step": 20}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    let shown = &s.display.parcels.as_ref().unwrap().path;
    assert_eq!(shown, &dir.join("spray/parcels_000020.vtkhdf"));
    assert_eq!(s.surface().unwrap().parcels, 9);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Invariant: series.open reads FoehnCraft's manifest (or a folder) and
/// shows the first step with its parcels; series.go to another step of
/// the same mesh keeps the slice, the colouring, the parcel settings,
/// the camera and the journal and only changes the files; steps, times
/// and offsets out of the series are refused with what it has
/// (SERIES003); series.play keeps the rate and refuses one out of range;
/// a session file brings the series back at the step shown; export.movie
/// with motion series writes one frame set per step and shows the step
/// it started from again; opening another mesh ends the series. Breaks
/// if stepping through a run reset the view (the player would be
/// useless) or a movie left the session at its last step.
#[test]
fn series_tools() {
    let mut s = session();
    let e = call("series.go", json!({"by": 1}), &mut s);
    assert_eq!(e.diagnostics[0].code, "SERIES002");
    let dir = series_run(&mut s, "tools", true);
    let e = call("series.open", json!({"path": dir.join("nope")}), &mut s);
    assert_eq!(e.diagnostics[0].code, "SERIES001");
    let e = call("series.open", json!({ "path": dir }), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    let r = &e.result["series"];
    assert_eq!(
        (r["count"].clone(), r["step"].clone(), r["time"].clone()),
        (json!(2), json!(10), json!(0.1))
    );
    assert_eq!(r["source"], "manifest");
    assert_eq!(e.result["parcels"]["parcels"], 9);
    assert!(call("slice.set", json!({"axis": "z"}), &mut s).ok());
    assert!(
        call(
            "parcels.set",
            json!({"color": "velocity", "scale": 3.0}),
            &mut s
        )
        .ok()
    );
    assert!(call("view.orbit", json!({"yaw_deg": 20.0}), &mut s).ok());
    let camera = s.camera.clone();
    let steps = s.journal.undo.len();
    let e = call("series.go", json!({"step": 20}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["series"]["time"], 0.2);
    assert_eq!(
        s.mesh.as_ref().unwrap().path,
        dir.join("fields_000020.vtkhdf")
    );
    assert_eq!(s.display.slices.len(), 1, "the slice stays");
    let v = s.display.parcels.as_ref().unwrap();
    assert_eq!(
        (v.color.as_ref().unwrap().name.as_str(), v.scale),
        ("velocity", 3.0)
    );
    assert_eq!(v.path, dir.join("spray/parcels_000020.vtkhdf"));
    assert_eq!(s.camera, camera, "the camera stays");
    assert_eq!(
        s.journal.undo.len(),
        steps,
        "the journal stays, with no step"
    );
    // Undo keeps the step shown: the parcels stay those of step 20.
    assert!(call("journal.undo", json!({}), &mut s).ok());
    assert_eq!(
        s.display.parcels.as_ref().unwrap().path,
        dir.join("spray/parcels_000020.vtkhdf")
    );
    assert!(call("journal.redo", json!({}), &mut s).ok());
    let e = call("series.go", json!({"step": 15}), &mut s);
    assert_eq!(e.diagnostics[0].code, "SERIES003");
    assert!(
        e.diagnostics[0].message.contains("10, 20"),
        "{}",
        e.diagnostics[0].message
    );
    assert_eq!(
        call("series.go", json!({"index": 2}), &mut s).diagnostics[0].code,
        "SERIES003"
    );
    let e = call("series.go", json!({"by": 1, "step": 10}), &mut s);
    assert_eq!(e.diagnostics[0].code, "TOOL002");
    let e = call("series.go", json!({"by": 1}), &mut s);
    assert_eq!(
        e.result["series"]["step"], 10,
        "by wraps round while looping"
    );
    let e = call("series.go", json!({"time": 0.18}), &mut s);
    assert_eq!(e.result["series"]["step"], 20);
    let e = call("series.play", json!({"rate": 100.0}), &mut s);
    assert_eq!(e.diagnostics[0].code, "SERIES003");
    let e = call(
        "series.play",
        json!({"rate": 8.0, "loop": false, "playing": true}),
        &mut s,
    );
    assert_eq!(
        e.result["series"]["playback"],
        json!({"playing": true, "rate": 8.0, "loop": false})
    );
    assert_eq!(
        call("series.go", json!({"by": 1}), &mut s).result["series"]["step"],
        20,
        "held at the end"
    );
    // A movie of the steps: 2 steps of 3 frames, then step 20 again.
    let frames = dir.join("movie");
    let e = call(
        "export.movie",
        json!({"path": frames, "motion": "series", "hold": 0.25, "fps": 12, "width": 64, "height": 48}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["frames"], 6);
    assert_eq!(e.result["motion"]["steps"], 2);
    assert_eq!(e.result["time"], true, "series movies show the time");
    assert_eq!(s.series.as_ref().unwrap().entry().step, 20);
    let e = call(
        "export.movie",
        json!({"path": frames, "motion": "series", "to": 15}),
        &mut s,
    );
    assert_eq!(e.diagnostics[0].code, "SERIES003");
    // A session file keeps the series and the step.
    let file = dir.join("run.murmel");
    assert!(call("session.save", json!({ "path": file }), &mut s).ok());
    let mut t = session();
    let e = call("session.load", json!({ "path": file }), &mut t);
    assert!(e.ok(), "{:?}", e.diagnostics);
    let r = t.series.as_ref().unwrap();
    assert_eq!(
        (r.entry().step, r.playback.rate, r.playback.looping),
        (20, 8.0, false)
    );
    assert!(!r.playback.playing, "a loaded session does not play");
    // Another mesh ends the series.
    let mesh = root().join("test-fixtures/vtkhdf/channel_fields.vtkhdf");
    assert!(call("mesh.open", json!({ "path": mesh }), &mut s).ok());
    assert!(s.series.is_none());
    // A folder without a manifest: the numbered files, times from them.
    let dir2 = series_run(&mut s, "folder", false);
    let e = call("series.open", json!({"path": dir2, "step": 20}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["series"]["source"], "folder");
    assert_eq!(e.result["series"]["time"], 0.5, "the parcel file's time");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&dir2);
}

/// Invariant (the maintainer's cards of 2026-11-24): a probe shows the
/// value of the field colouring the mesh (`shown`), and probe.history
/// reads every probe over every step of the open series: the step shown
/// from memory and the others from their files, derived and calculated
/// fields made again of each step's values, a step without a fields
/// file noted; the history is kept, so probe.export after it reads no
/// file again, until the probes change; probes and fields narrow it,
/// and the CSV has a line per step. Breaks if a history read the wrong
/// file, dropped a made field, or re-read the run on every call.
#[test]
fn probe_history_tools() {
    let mut s = session();
    let dir = series_run(&mut s, "probe-history", false);
    // Step 30 has parcels only.
    let m = json!({"format": "foehncraft.series", "format_version": 1, "entries": [
        {"step": 10, "time": 0.1, "files": {"fields": "fields_000010.vtkhdf"}},
        {"step": 20, "time": 0.2, "files": {"fields": "fields_000020.vtkhdf"}},
        {"step": 30, "time": 0.3, "files": {"parcels": "spray/parcels_000020.vtkhdf"}},
    ]});
    std::fs::write(dir.join("series.json"), m.to_string()).unwrap();
    let e = call("probe.history", json!({}), &mut s);
    assert_eq!(e.diagnostics[0].code, "VIEW001");
    assert!(call("series.open", json!({ "path": dir }), &mut s).ok());
    let e = call("probe.history", json!({}), &mut s);
    assert_eq!(e.diagnostics[0].code, "PROBE001", "no probe yet");
    for cell in [3, 40] {
        assert!(call("probe.add", json!({"at": {"cell": cell}}), &mut s).ok());
    }
    assert!(
        call(
            "probe.add",
            json!({"at": {"point": [99.0, 0.0, 0.0]}}),
            &mut s
        )
        .ok()
    );
    // Shown: nothing while the mesh is solid, then the field's value.
    let e = call("measure.list", json!({}), &mut s);
    assert!(e.result["probes"][0]["shown"].is_null());
    assert!(
        call(
            "display.color_by",
            json!({"by": "field", "field": "velocity", "component": "x"}),
            &mut s
        )
        .ok()
    );
    let e = call("measure.list", json!({}), &mut s);
    let shown = &e.result["probes"][0]["shown"];
    assert_eq!(shown["title"], "velocity_x");
    assert_eq!(shown["unit"], "m/s");
    let vx = e.result["probes"][0]["fields"][0]["value"][0]
        .as_f64()
        .unwrap();
    assert!((shown["value"].as_f64().unwrap() - vx).abs() < 1e-12);
    assert!(e.result["probes"][2]["shown"].is_null(), "outside the mesh");

    assert!(
        call(
            "field.calculate",
            json!({"name": "speed2", "formula": "mag(velocity) ^ 2"}),
            &mut s
        )
        .ok()
    );
    let e = call("probe.history", json!({}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    let r = &e.result;
    assert_eq!(r["steps"], 3);
    assert_eq!(
        r["probes"],
        json!([{"id": "probe:1", "name": "Probe 1"}, {"id": "probe:2", "name": "Probe 2"}]),
        "the probe outside is left out"
    );
    let cols: Vec<&str> = r["columns"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["name"].as_str().unwrap())
        .collect();
    assert!(
        cols.contains(&"pressure") && cols.contains(&"speed2"),
        "{cols:?}"
    );
    assert!(!cols.contains(&"y_plus"), "boundary fields are left out");
    let k = cols.iter().position(|c| *c == "speed2").unwrap();
    // Steps 10 and 20 hold the same file: the same values, read from
    // memory and from the file; step 30 has none and a note.
    let rows = r["rows"].as_array().unwrap();
    assert_eq!(rows[0]["values"], rows[1]["values"]);
    assert_eq!(rows[0]["time"], 0.1);
    assert!(rows[1]["values"][1][k][0].as_f64().unwrap() > 0.0);
    assert!(rows[2]["values"][0][0].is_null());
    assert!(rows[2]["note"].as_str().unwrap().contains("no fields file"));

    // Kept: with the step 20 file gone, the export still has its values.
    std::fs::rename(dir.join("fields_000020.vtkhdf"), dir.join("gone.vtkhdf")).unwrap();
    let csv = dir.join("probes.csv");
    let e = call(
        "probe.export",
        json!({"path": csv, "probes": ["probe:2"], "fields": ["pressure", "velocity"]}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["steps"], 3);
    let text = std::fs::read_to_string(&csv).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 4);
    assert!(
        lines[0].starts_with("step,time,Probe 2: pressure"),
        "{}",
        lines[0]
    );
    assert!(
        lines[0].ends_with("Probe 2: velocity_z [m/s]"),
        "{}",
        lines[0]
    );
    assert_eq!(lines[2].split(',').count(), 6);
    assert!(
        !lines[2].split(',').nth(2).unwrap().is_empty(),
        "step 20 kept"
    );
    // A new probe reads the run again, and step 20's file is missing now.
    assert!(call("probe.add", json!({"at": {"cell": 5}}), &mut s).ok());
    let e = call("probe.history", json!({"fields": ["pressure"]}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert!(e.result["rows"][1]["note"].is_string());
    assert_eq!(e.result["columns"].as_array().unwrap().len(), 1);
    // Narrowing to what the history lacks is refused.
    let e = call("probe.history", json!({"fields": ["nope"]}), &mut s);
    assert_eq!(e.diagnostics[0].code, "FIELD001");
    let e = call("probe.history", json!({"probes": ["probe:3"]}), &mut s);
    assert_eq!(e.diagnostics[0].code, "PROBE001");
    let e = call(
        "probe.export",
        json!({"path": dir.join("no/such/dir.csv")}),
        &mut s,
    );
    assert_eq!(e.diagnostics[0].code, "PROBE003");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Invariant (charts, D268 second milestone): charts.open reads a
/// FoehnCraft run's tables, charts.show changes the panel's chart and
/// refuses what the run lacks (CHART003) without changing it, charts.data
/// and stats.at follow the series' step, charts.export writes a PNG of
/// the size asked and an SVG, and every chart tool without a run is
/// CHART002. Breaks when a tool stops reaching the engine, the step of
/// the player is not used or an export writes another size; the engine's
/// tests check the numbers.
#[test]
fn chart_tools() {
    let mut s = session();
    for (id, input) in [
        ("charts.show", json!({})),
        ("charts.data", json!({})),
        ("stats.at", json!({})),
    ] {
        let e = call(id, input, &mut s);
        assert_eq!(e.diagnostics[0].code, "CHART002", "{id}");
    }
    let e = call("charts.open", json!({"path": "/nonexistent/run"}), &mut s);
    assert_eq!(e.diagnostics[0].code, "CHART001");
    let run = root().join("test-fixtures/spray-run");
    let e = call("charts.open", json!({"path": run}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["charts"]["run"]["injectors"], json!(["nozzle"]));
    assert_eq!(e.result["charts"]["spec"]["chart"], "mass_flow");
    let e = call(
        "charts.show",
        json!({"chart": "histogram", "datums": ["nope"]}),
        &mut s,
    );
    assert_eq!(e.diagnostics[0].code, "CHART003");
    assert!(e.diagnostics[0].message.contains("outlet"));
    assert_eq!(s.charts.as_ref().unwrap().spec.chart.key(), "mass_flow");
    let e = call(
        "charts.show",
        json!({"chart": "histogram", "datums": ["outlet"], "weight": "droplets"}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["chart"]["bars"].as_array().unwrap().len(), 40);
    // The panel's chart is the default of charts.data; a step picks the
    // histogram's interval.
    let e = call(
        "charts.data",
        json!({"step": 100, "cumulative": false}),
        &mut s,
    );
    assert!(
        e.result["chart"]["title"]
            .as_str()
            .unwrap()
            .contains("step 100")
    );
    let e = call("stats.at", json!({"step": 100}), &mut s);
    assert_eq!(e.result["statistics"]["step"], 100);
    let dir = root().join("target/render-test");
    std::fs::create_dir_all(&dir).unwrap();
    let png = dir.join("chart.png");
    let e = call(
        "charts.export",
        json!({"path": png, "chart": "penetration", "width": 400, "height": 240, "scale": 1.5}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    let (w, h, _) = murmel_render::read_png(&png).unwrap();
    assert_eq!((w, h), (600, 360));
    let svg = dir.join("chart.svg");
    let e = call(
        "charts.export",
        json!({"path": svg, "theme": "light"}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert!(std::fs::read_to_string(&svg).unwrap().starts_with("<svg"));
    let e = call(
        "charts.export",
        json!({"path": dir.join("chart.jpg")}),
        &mut s,
    );
    assert_eq!(e.diagnostics[0].code, "CHART003");
    let e = call(
        "charts.export",
        json!({"path": png, "chart": "columns", "columns": ["spray:in_flow_kg", "spray:d32_m"]}),
        &mut s,
    );
    assert_eq!(e.diagnostics[0].code, "CHART003");
}

/// Invariant (the maintainer's card of 2026-11-24: a mesh opens whole up
/// to a memory budget, half the computer's memory unless set; a blocked
/// VTKHDF file that needs more opens as an overview): settings.set_memory
/// sets the budget, or gives it back to half the memory, saves it in
/// settings.toml and refuses budgets out of range or half given, leaving
/// the budget as it was; settings.get shows it; mesh.open opens a blocked
/// file beyond the budget as an overview (its cells and blocks in the
/// summary), whole with mode "whole", and refuses an overview of a file
/// without a block index; a file that is not blocked opens whole beyond
/// the budget with a warning (BLOCK007) naming its blocked copy, which
/// says when that copy is up to date (card 4); convert_large alone is
/// kept and saved. Breaks when the setting is not saved or loaded, a bad
/// budget is taken, the open ignores the mode, or the warning is missing
/// or comes with mode "whole"; the session tests open overviews but
/// never through the tool.
#[test]
fn the_memory_budget_decides_how_a_mesh_opens() {
    let dir = scratch("memory");
    let mut s = session();
    s.config_dir = Some(dir.clone());
    let e = call("settings.get", json!({}), &mut s);
    assert_eq!(e.result["memory"]["automatic"], true);
    assert!(e.result["memory"]["budget_gib"].as_f64().unwrap() > 0.0);

    let e = call("settings.set_memory", json!({"budget_gib": 2.0}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["memory"]["budget_gib"], 2.0);
    assert_eq!(s.memory_budget, Some(2.0));
    let (st, _, problems) = murmel_engine::settings::load(&dir, false);
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(st.memory.budget_gib, Some(2.0));
    for bad in [
        json!({"budget_gib": 0.1}),
        json!({"budget_gib": 5000.0}),
        json!({"budget_gib": 2.0, "automatic": true}),
        json!({"automatic": false}),
        json!({}),
        json!({"budget": 2.0}),
    ] {
        let e = call("settings.set_memory", bad.clone(), &mut s);
        assert_eq!(e.diagnostics[0].code, "TOOL002", "{bad}");
        assert_eq!(s.memory_budget, Some(2.0), "{bad}");
    }
    let e = call("settings.set_memory", json!({"automatic": true}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(s.memory_budget, None);
    let (st, _, _) = murmel_engine::settings::load(&dir, false);
    assert!(st.memory.is_default());
    // Converting without asking, alone: the budget stays.
    let e = call(
        "settings.set_memory",
        json!({"convert_large": true}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["memory"]["convert_large"], true);
    assert!(s.convert_large && s.memory_budget.is_none());
    let (st, _, _) = murmel_engine::settings::load(&dir, false);
    assert!(st.memory.convert_large && st.memory.budget_gib.is_none());
    let e = call(
        "settings.set_memory",
        json!({"convert_large": false}),
        &mut s,
    );
    assert!(e.ok() && !s.convert_large);

    let plain = root().join("test-fixtures/vtkhdf/channel_fields.vtkhdf");
    let (mesh, results) = murmel_mesh::read_results(&plain).unwrap();
    let blocked = dir.join("blocked.vtkhdf");
    murmel_mesh::blocks::write_blocked(&blocked, &mesh, &results, 100).unwrap();
    // A budget far below what the file needs (the tool takes 0.25 GiB
    // and up; the file needs a megabyte).
    s.memory_budget = Some(1e-6);
    let e = call("mesh.open", json!({"path": blocked}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    let o = &e.result["overview"];
    assert_eq!(o["cells"], mesh.cell_count());
    assert_eq!(o["blocks"], mesh.cell_count().div_ceil(100));
    assert!(!o["fields_on_boundary"].as_array().unwrap().is_empty());
    let e = call(
        "mesh.open",
        json!({"path": blocked, "mode": "whole"}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert!(e.result["overview"].is_null());
    assert_eq!(e.result["summary"]["cells"], mesh.cell_count());
    // Not blocked and beyond the budget: opened whole, and the warning
    // says how to open it as an overview.
    let plain_copy = dir.join("channel.vtkhdf");
    std::fs::copy(&plain, &plain_copy).unwrap();
    let e = call("mesh.open", json!({"path": plain_copy}), &mut s);
    assert!(e.result["overview"].is_null());
    let w = &e.result["warnings"][0];
    assert_eq!(w["code"], "BLOCK007", "{e:?}");
    let note = w["message"].as_str().unwrap();
    assert!(
        note.contains("channel.blocked.vtkhdf") && note.contains("blocks.make"),
        "{note}"
    );
    let e = call(
        "blocks.make",
        json!({"out": dir.join("channel.blocked.vtkhdf")}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    let e = call("mesh.open", json!({"path": plain_copy}), &mut s);
    let note = e.result["warnings"][0]["message"].as_str().unwrap();
    assert!(note.contains("up to date"), "{note}");
    let e = call(
        "mesh.open",
        json!({"path": plain_copy, "mode": "whole"}),
        &mut s,
    );
    assert_eq!(e.result["warnings"], json!([]), "asked whole: no warning");
    let e = call(
        "mesh.open",
        json!({"path": plain, "mode": "overview"}),
        &mut s,
    );
    assert_eq!(e.diagnostics[0].code, "BLOCK004");
    let e = call("mesh.open", json!({"path": plain, "mode": "half"}), &mut s);
    assert_eq!(e.diagnostics[0].code, "TOOL002");
    let _ = std::fs::remove_dir_all(dir);
}

/// Invariant (the maintainer's cards 7 and 8 of 2026-11-24: the overview
/// is the surface, the block ranges and a preview grid; stream slices and
/// iso-surfaces): through the tools, a slice and an iso-surface on a mesh
/// open as an overview draw, read before the tool returns: the preview
/// grid, and their exact faces cut through the blocks, which
/// inspect.item tells (`cut_blocks`); mesh.info's overview tells the grid
/// (`preview`). Breaks when the tool returns before the grid is read or
/// the faces are cut (nothing, or the grid's, drawn for a script or an
/// agent), or when the result does not tell it. The engine tests do not
/// go through the tools.
#[test]
fn slices_on_an_overview_draw_through_the_tools() {
    let dir = std::env::temp_dir().join(format!("murmel-preview-tool-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let plain = root().join("test-fixtures/vtkhdf/channel_fields.vtkhdf");
    let (mesh, results) = murmel_mesh::read_results(&plain).unwrap();
    let path = dir.join("blocked.vtkhdf");
    murmel_mesh::blocks::write_blocked(&path, &mesh, &results, 100).unwrap();
    let mut s = Session::new(Tokens::builtin().unwrap());
    s.config_dir = None;
    s.preview_cells = 16;
    let e = call(
        "mesh.open",
        json!({"path": path, "mode": "overview"}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    let preview = &e.result["overview"]["preview"];
    assert!(preview["grid"].is_null() && preview["reading"] == json!(false));

    let e = call("slice.set", json!({"axis": "x"}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    let sliced = s.mesh.as_ref().unwrap().surface.triangles();
    assert!(sliced > 0);
    let e = call("iso.set", json!({"field": "pressure"}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert!(s.mesh.as_ref().unwrap().surface.triangles() > sliced);
    let cuts = s
        .display
        .block_cuts
        .clone()
        .expect("cut through the blocks");
    assert_eq!(cuts.0.len(), 2);
    assert!(cuts.0.iter().all(|c| c.faces.is_some() && c.blocks > 0));
    for id in ["slice:1", "iso:1"] {
        let e = call("inspect.item", json!({"item": id}), &mut s);
        assert!(e.ok(), "{:?}", e.diagnostics);
        let keys: Vec<&str> = e.result["rows"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|r| r["key"].as_str())
            .collect();
        assert!(
            keys.contains(&"cut_blocks") && !keys.contains(&"cutting"),
            "{id}: {keys:?}"
        );
    }
    let e = call("mesh.info", json!({}), &mut s);
    let preview = &e.result["overview"]["preview"];
    assert_eq!(preview["grid"], json!([16, 8, 4]));
    assert_eq!(preview["cells"], json!(512));
    assert!(preview["not_read"].is_null());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Invariant: through the tools, the boxes of an overview's blocks show
/// and hide with display.visibility on `blocks`, take the colour set on
/// it, are told by mesh.info's overview (`block_boxes`), come back from
/// a session file, are kept as the view's default (`show_blocks`), and
/// the item is refused on a mesh read whole. Breaks when `blocks` is not
/// an item the tools take, when the session file or the view default
/// loses the setting, or when a mesh without blocks takes it. The engine
/// test draws them but never through the tools, the session file or the
/// defaults.
#[test]
fn block_boxes_through_the_tools() {
    let dir = std::env::temp_dir().join(format!("murmel-boxes-tool-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let plain = root().join("test-fixtures/vtkhdf/channel_fields.vtkhdf");
    let (mesh, results) = murmel_mesh::read_results(&plain).unwrap();
    let path = dir.join("blocked.vtkhdf");
    murmel_mesh::blocks::write_blocked(&path, &mesh, &results, 100).unwrap();
    let mut s = Session::new(Tokens::builtin().unwrap());
    s.config_dir = Some(dir.join("config"));
    let open = json!({"path": path, "mode": "overview"});
    let e = call("mesh.open", open.clone(), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    let boxes = &e.result["overview"]["block_boxes"];
    assert_eq!(boxes["shown"], json!(false));
    let n = boxes["boxes"].as_u64().unwrap();
    assert!(n > 2, "{boxes}");
    assert_eq!(boxes["drawn"], json!(0));

    let show = json!({"action": "show", "items": ["blocks"]});
    let e = call("display.visibility", show, &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    let e = call("mesh.info", json!({}), &mut s);
    let boxes = &e.result["overview"]["block_boxes"];
    assert_eq!(boxes["shown"], json!(true));
    assert_eq!(boxes["drawn"], json!(n));
    let color = json!({"item": "blocks", "color": "#7040C0"});
    let e = call("display.set_color", color, &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    let violet = murmel_engine::theme::Rgb([0x70, 0x40, 0xC0]).linear();
    let sf = &s.mesh.as_ref().unwrap().surface;
    assert!(!sf.stream_colors.is_empty() && sf.stream_colors.iter().all(|&c| c == violet));

    // a session file brings them back
    let file = dir.join("boxes.murmel");
    assert!(call("session.save", json!({"path": file}), &mut s).ok());
    let saved: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(saved["display"]["show_blocks"], json!(true));
    let mut t = Session::new(Tokens::builtin().unwrap());
    t.config_dir = None;
    let e = call("session.load", json!({"path": file}), &mut t);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert!(t.display.show_blocks);
    // (within the budget the session opens it whole: no blocks; as an
    // overview, they show at once)
    assert!(call("mesh.open", open, &mut t).ok());
    assert_eq!(t.mesh.as_ref().unwrap().surface.block_boxes as u64, n);

    // the view's default keeps them
    let e = call("settings.set_default", json!({"kind": "view"}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(
        e.result["saved"]["show_blocks"],
        json!(true),
        "{}",
        e.result
    );
    let hide = json!({"action": "hide", "items": ["blocks"]});
    assert!(call("display.visibility", hide, &mut s).ok());
    assert!(!s.display.show_blocks);
    murmel_engine::defaults::start_view(&mut s);
    assert!(s.display.show_blocks);

    // a mesh read whole has no blocks
    let whole = json!({"path": path, "mode": "whole"});
    assert!(call("mesh.open", whole, &mut s).ok());
    let show = json!({"action": "show", "items": ["blocks"]});
    let e = call("display.visibility", show, &mut s);
    assert!(!e.ok());
    let _ = std::fs::remove_dir_all(&dir);
}

/// The probe fields of a tool's result, by name, and whether two of them
/// agree up to rounding.
fn probe_fields_agree(a: &serde_json::Value, b: &serde_json::Value) -> bool {
    let list = |v: &serde_json::Value| -> Vec<(String, Vec<f64>)> {
        v.as_array()
            .map(|a| {
                a.iter()
                    .map(|f| {
                        let vals = f["value"]
                            .as_array()
                            .map(|x| x.iter().filter_map(serde_json::Value::as_f64).collect())
                            .unwrap_or_default();
                        (f["name"].as_str().unwrap_or_default().to_string(), vals)
                    })
                    .collect()
            })
            .unwrap_or_default()
    };
    let (a, b) = (list(a), list(b));
    !a.is_empty()
        && a.len() == b.len()
        && a.iter().zip(&b).all(|((n, x), (m, y))| {
            n == m
                && x.len() == y.len()
                && x.iter()
                    .zip(y)
                    .all(|(p, q)| (p - q).abs() <= 1e-9 * (1.0 + p.abs().max(q.abs())))
        })
}

/// Invariant: through the tools, streamlines on an overview (stream.set,
/// inspect.item) are traced through the blocks of the file before the
/// tool answers and give what the whole mesh gives: as many seeds and
/// lines, every end counted, none at a block not read. Breaks when
/// stream.set answers before the lines are traced, when the overview's
/// lines are traced on its cells (none: nothing traced), or when an
/// unread end is reported within the budget. The engine tests compare
/// the lines but never through the tools.
#[test]
fn streamlines_on_an_overview_through_the_tools() {
    let dir = std::env::temp_dir().join(format!("murmel-stream-tool-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let plain = root().join("test-fixtures/vtkhdf/channel_fields.vtkhdf");
    let (mesh, results) = murmel_mesh::read_results(&plain).unwrap();
    let path = dir.join("blocked.vtkhdf");
    murmel_mesh::blocks::write_blocked(&path, &mesh, &results, 100).unwrap();
    let mut s = Session::new(Tokens::builtin().unwrap());
    s.config_dir = None;
    let set = json!({"new": true, "field": "velocity", "seed": "line", "count": 10});
    assert!(call("mesh.open", json!({"path": path}), &mut s).ok());
    let whole = call("stream.set", set.clone(), &mut s);
    assert!(whole.ok(), "{:?}", whole.diagnostics);
    let open = json!({"path": path, "mode": "overview"});
    assert!(call("mesh.open", open, &mut s).ok());
    let e = call("stream.set", set, &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    let (t, w) = (
        &e.result["stream"]["traced"],
        &whole.result["stream"]["traced"],
    );
    assert!(e.result["stream"].get("tracing").is_none());
    assert_eq!(t["seeds"], w["seeds"], "{t} vs {w}");
    assert_eq!(t["lines"], w["lines"], "{t} vs {w}");
    assert!(t["lines"].as_u64().unwrap() > 0);
    assert!(t["ended"].get("unread").is_none(), "{t}");
    let sum = |t: &serde_json::Value| -> u64 {
        ["left", "slow", "length", "steps", "lost"]
            .iter()
            .map(|k| t["ended"][k].as_u64().unwrap())
            .sum()
    };
    assert_eq!(sum(t), sum(w));
    let inspect = call("inspect.item", json!({"item": "stream:1"}), &mut s);
    assert!(inspect.ok(), "{:?}", inspect.diagnostics);
    let keys: Vec<&str> = inspect.result["rows"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|r| r["key"].as_str())
        .collect();
    assert!(
        keys.contains(&"lines") && !keys.contains(&"tracing"),
        "{keys:?}"
    );
    s.close();
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Invariant: through the tools, a probe on an overview (probe.add,
/// probe.at, measure.list, inspect) gives the fields the whole mesh gives
/// at its point, says the cell's number in the file and its block, and
/// probe.at leaves the view as it was. Breaks when a tool reads the
/// overview's cells (none: no fields), when probe.add answers before the
/// block holding the probe is read, or when probe.at leaves a probe or a
/// finding behind. The engine test reads the values but never through
/// the tools.
#[test]
fn probes_on_an_overview_through_the_tools() {
    let dir = std::env::temp_dir().join(format!("murmel-probe-tool-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let plain = root().join("test-fixtures/vtkhdf/channel_fields.vtkhdf");
    let (mesh, results) = murmel_mesh::read_results(&plain).unwrap();
    let path = dir.join("blocked.vtkhdf");
    murmel_mesh::blocks::write_blocked(&path, &mesh, &results, 100).unwrap();
    let b = mesh.bounds();
    let point: Vec<f64> = (0..3)
        .map(|k| b.min[k] + [0.37, 0.41, 0.53][k] * (b.max[k] - b.min[k]))
        .collect();
    let mut s = Session::new(Tokens::builtin().unwrap());
    s.config_dir = None;
    assert!(call("mesh.open", json!({"path": path}), &mut s).ok());
    let whole = call("probe.at", json!({"at": {"point": point}}), &mut s);
    assert!(whole.ok(), "{:?}", whole.diagnostics);
    let cell = whole.result["at"]["cell"].as_u64().unwrap();

    let open = json!({"path": path, "mode": "overview"});
    assert!(call("mesh.open", open, &mut s).ok());
    let before = s.display.clone();
    let at = call("probe.at", json!({"at": {"point": point}}), &mut s);
    assert!(at.ok(), "{:?}", at.diagnostics);
    assert!(
        at.result["at"]["cell"].is_null(),
        "the overview has no cells"
    );
    assert!(
        probe_fields_agree(&at.result["fields"], &whole.result["fields"]),
        "{} vs {}",
        at.result["fields"],
        whole.result["fields"]
    );
    let row = |r: &serde_json::Value, key: &str| {
        r["rows"]
            .as_array()
            .and_then(|a| a.iter().find(|x| x["key"] == key))
            .map(|x| x["value"].clone())
    };
    assert_eq!(row(&at.result, "file_cell"), Some(json!(cell)));
    assert!(row(&at.result, "block").is_some());
    assert_eq!(row(&at.result, "inside"), Some(json!(true)));
    assert_eq!(s.display, before, "probe.at leaves the view as it was");

    let add = call("probe.add", json!({"at": {"point": point}}), &mut s);
    assert!(add.ok(), "{:?}", add.diagnostics);
    assert!(probe_fields_agree(
        &add.result["fields"],
        &whole.result["fields"]
    ));
    assert_eq!(row(&add.result, "file_cell"), Some(json!(cell)));
    let list = call("measure.list", json!({}), &mut s);
    let p = &list.result["probes"][0];
    assert!(probe_fields_agree(&p["fields"], &whole.result["fields"]));
    let inspect = call("inspect.item", json!({"item": "probe:1"}), &mut s);
    assert!(inspect.ok(), "{:?}", inspect.diagnostics);
    assert!(probe_fields_agree(
        &inspect.result["fields"],
        &whole.result["fields"]
    ));
    s.close();
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A run of three steps of the box (`test-fixtures/box`) as VTU files with
/// a cell field `temperature` of `factor × (k + 1)` on entry `k`: the
/// factors 1, 2 and −1 give the ranges 1 to 4, 2 to 8 and −4 to −1.
fn box_steps(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("murmel-steps-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let vtu = std::fs::read_to_string(root().join("test-fixtures/box/foehncraft.vtu")).unwrap();
    // 4 cells and 16 boundary polygons; the polygons get no value.
    let mut entries = Vec::new();
    for (step, factor) in [(10u64, 1.0f64), (20, 2.0), (30, -1.0)] {
        let values: Vec<String> = (0..20)
            .map(|k| {
                if k < 4 {
                    (factor * (k + 1) as f64).to_string()
                } else {
                    "nan".into()
                }
            })
            .collect();
        let array = format!(
            "        <DataArray type=\"Float64\" Name=\"temperature\" format=\"ascii\">\n{}\n        </DataArray>\n      </CellData>",
            values.join("\n")
        );
        let file = format!("step_{step}.vtu");
        std::fs::write(
            dir.join(&file),
            vtu.replacen("      </CellData>", &array, 1),
        )
        .unwrap();
        entries.push(json!({"step": step, "time": step as f64 / 100.0, "files": {"fields": file}}));
    }
    let m = json!({"format": "foehncraft.series", "format_version": 1, "entries": entries});
    std::fs::write(dir.join("series.json"), m.to_string()).unwrap();
    dir
}

/// Invariant: while a series is open, a field first shown is coloured
/// over every step (range steps, the maintainer's card of 2026-11-24):
/// until read, its range is the step's own; series.range reads every
/// step once and the range then spans them all, at every step, without
/// reading again; range field gives the step's own back; parcels refuse
/// range steps; a session file keeps it. Breaks if colours rescaled at
/// each step of a playing series, or a step outside the shown one was
/// missed.
#[test]
fn range_over_the_steps() {
    let mut s = session();
    let e = call("series.range", json!({}), &mut s);
    assert_eq!(e.diagnostics[0].code, "VIEW001");
    let dir = box_steps("range");
    let e = call(
        "series.open",
        json!({ "path": dir.join("series.json") }),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    let e = call("series.range", json!({}), &mut s);
    assert_eq!(e.diagnostics[0].code, "SERIES004", "no field shown yet");
    let e = call(
        "display.color_by",
        json!({"by": "field", "field": "temperature"}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(s.field_style().range, murmel_engine::RangeMode::Steps);
    let (lo, hi) = s.field_range().unwrap();
    assert!(
        (lo, hi) == (1.0, 4.0),
        "the step's own until read: {lo} {hi}"
    );
    let e = call("field.style", json!({}), &mut s);
    assert_eq!(e.result["steps_range"]["complete"], false);
    let e = call("series.range", json!({}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["range"], json!([-4.0, 8.0]));
    assert_eq!(
        (e.result["read"].clone(), e.result["total"].clone()),
        (json!(3), json!(3))
    );
    assert_eq!(s.field_range(), Some((-4.0, 8.0)));
    // Another step keeps the range; nothing is read again (the files
    // of the other steps are gone).
    assert!(call("series.go", json!({"step": 20}), &mut s).ok());
    let _ = std::fs::remove_file(dir.join("step_30.vtu"));
    assert_eq!(s.field_range(), Some((-4.0, 8.0)));
    let e = call("series.range", json!({}), &mut s);
    assert_eq!(
        e.result["range"],
        json!([-4.0, 8.0]),
        "kept, not read again"
    );
    // The step's own range again.
    assert!(call("field.style", json!({"range": "field"}), &mut s).ok());
    assert_eq!(s.field_range(), Some((2.0, 8.0)));
    assert!(call("field.style", json!({"range": "steps"}), &mut s).ok());
    assert_eq!(s.field_range(), Some((-4.0, 8.0)));
    // A session file keeps range steps.
    let file = dir.join("steps.murmel");
    assert!(call("session.save", json!({ "path": file }), &mut s).ok());
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains("\"steps\""), "{text}");
    assert!(call("field.style", json!({"range": "field"}), &mut s).ok());
    let e = call("session.load", json!({ "path": file }), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(s.field_style().range, murmel_engine::RangeMode::Steps);
    let _ = std::fs::remove_dir_all(dir);
}

/// Invariant: the player's speed and loop can be your defaults
/// (settings.set_default kind player, from the values or from the open
/// series): a series opened later starts with them, paused; a rate out
/// of 0.1 to 60 is refused. Breaks if series.open went back to 4 steps
/// a second and looping whatever was saved.
#[test]
fn player_defaults() {
    let mut s = session();
    let dir = box_steps("player-defaults");
    s.config_dir = Some(dir.join("config"));
    let e = call(
        "settings.set_default",
        json!({"kind": "player", "values": {"rate": 100.0}}),
        &mut s,
    );
    assert_eq!(e.diagnostics[0].code, "SET003");
    let e = call(
        "settings.set_default",
        json!({"kind": "player", "values": {"rate": 12.0, "loop": false}}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert!(
        call(
            "series.open",
            json!({ "path": dir.join("series.json") }),
            &mut s
        )
        .ok()
    );
    let p = s.series.as_ref().unwrap().playback;
    assert_eq!((p.rate, p.looping, p.playing), (12.0, false, false));
    // Kept from the open series: the rate now.
    assert!(call("series.play", json!({"rate": 2.5}), &mut s).ok());
    let e = call(
        "settings.set_default",
        json!({"kind": "player", "keys": ["rate"]}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(
        s.defaults
            .get(murmel_engine::defaults::Kind::Player, "rate"),
        Some(&json!(2.5))
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// Invariant (the maintainer's card of 2026-11-24, "Time label,
/// optional"): export.image with time draws "t = … s · step …" in a
/// panel at the bottom right while a series is open, and nothing else
/// changes; without a series time draws nothing. Times read short.
/// Breaks if the label went missing from exports, or covered the legend
/// or the triad.
#[test]
fn time_label_in_exports() {
    assert_eq!(crate::series::time_text(0.25), "0.25");
    assert_eq!(crate::series::time_text(2.0), "2");
    assert_eq!(crate::series::time_text(0.000125), "0.000125");
    assert_eq!(crate::series::time_text(2.5e-7), "2.5000e-7");
    assert_eq!(crate::series::time_text(0.0), "0");
    let mut s = session();
    let dir = box_steps("time-label");
    assert!(
        call(
            "series.open",
            json!({ "path": dir.join("series.json") }),
            &mut s
        )
        .ok()
    );
    let i18n = crate::export::i18n().unwrap();
    assert_eq!(
        crate::series::caption(&s, &i18n).as_deref(),
        Some("t = 0.1 s · step 10")
    );
    let shot = |s: &mut Session, time: bool, name: &str| {
        let path = dir.join(name);
        let e = call(
            "export.image",
            json!({"path": path, "width": 320, "height": 200, "scale": 1.0, "time": time, "legend": false, "axes": false}),
            s,
        );
        assert!(e.ok(), "{:?}", e.diagnostics);
        assert_eq!(e.result["time"], time);
        let (w, _, rgba) = murmel_render::read_png(&path).unwrap();
        (w, rgba)
    };
    let plain = shot(&mut s, false, "plain.png");
    let timed = shot(&mut s, true, "timed.png");
    let px = |(w, rgba): &(u32, Vec<u8>), x: u32, y: u32| {
        let k = 4 * (y * w + x) as usize;
        rgba[k..k + 4].to_vec()
    };
    let differs = |x0: u32, x1: u32, y0: u32, y1: u32| {
        (x0..x1).any(|x| (y0..y1).any(|y| px(&plain, x, y) != px(&timed, x, y)))
    };
    assert!(differs(200, 304, 150, 184), "the label, bottom right");
    assert!(!differs(0, 160, 0, 200), "the left half stays");
    assert!(!differs(0, 320, 0, 120), "the top stays");
    let _ = std::fs::remove_dir_all(dir);
}

/// Invariant: view.zoom_box zooms into the box at the depth of the mesh
/// inside it: in perspective the picked point stays under the box centre,
/// which becomes the screen centre, and the distance to it shrinks by the
/// box's share of the view. A box without area is refused (TOOL002), a box
/// over empty space zooms at the target's depth. Breaks if the tool stops
/// picking (the surface point would be null) or the corners are read in
/// one order only. No other test calls the tool.
#[test]
fn zoom_box_zooms_at_the_mesh() {
    let mut s = session();
    let path = root().join("test-fixtures/channel/foehncraft.vtu");
    assert!(call("mesh.open", json!({"path": path}), &mut s).ok());
    s.viewport = [800.0, 600.0];
    s.camera.projection = murmel_engine::Projection::Perspective;
    assert!(call("view.fit", json!({}), &mut s).ok());
    let e = call(
        "view.zoom_box",
        json!({"from_ndc": [0.2, 0.2], "to_ndc": [-0.2, -0.1]}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert!((e.result["factor"].as_f64().unwrap() - 0.2).abs() < 1e-12);
    let p: Vec<f64> = serde_json::from_value(e.result["surface_point"].clone()).unwrap();
    // The mesh point under the box centre is now at the screen centre.
    let at = s
        .camera
        .project([0.0; 3], 1.0, s.aspect(), [p[0], p[1], p[2]])
        .unwrap();
    assert!(at[0].abs() < 1e-6 && at[1].abs() < 1e-6, "{at:?}");

    let e = call(
        "view.zoom_box",
        json!({"from_ndc": [0.1, 0.2], "to_ndc": [0.1, 0.5]}),
        &mut s,
    );
    assert_eq!(e.diagnostics[0].code, "TOOL002");
    let d0 = s.camera.distance;
    let e = call(
        "view.zoom_box",
        json!({"from_ndc": [0.97, 0.97], "to_ndc": [0.99, 0.99]}),
        &mut s,
    );
    assert!(e.ok());
    assert!(e.result["surface_point"].is_null());
    assert!((s.camera.distance - 0.01 * d0).abs() < 1e-9 * d0);
}

/// Invariant (configurable shortcuts, the maintainer's cards of
/// 2026-11-25): settings.set_keys gives a command its keys in one form, a
/// key another command has is refused with SET004 naming it and changes
/// nothing, replace moves it (the other command loses it), Tab is
/// refused, only commands that differ from the built-in keys are written
/// to [keys] in settings.toml and load back, a reset puts the built-in
/// keys back except one another command holds, and reset alone clears
/// [keys] while the theme in the same file stays. Breaks if a clash slips
/// through, the file keeps unchanged commands (then new built-in keys of
/// later versions would not arrive), or a key save drops other settings.
/// No other test calls the tool.
#[test]
fn keys_are_configurable_and_saved() {
    use crate::commands::{clashes, key_problems, with_keys};
    let dir = std::env::temp_dir().join(format!("murmel-keys-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut s = session();
    s.config_dir = Some(dir.clone());
    assert!(call("settings.set_theme", json!({"theme": "light"}), &mut s).ok());
    let keys_of = |s: &Session, id: &str| {
        with_keys(&s.keys)
            .into_iter()
            .find(|c| c.id == id)
            .map(|c| c.keys)
            .unwrap()
    };
    // A free key, typed loosely.
    let e = call(
        "settings.set_keys",
        json!({"command": "view.fit", "keys": ["f", "shift+ctrl+f"]}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(keys_of(&s, "view.fit"), ["F", "Ctrl+Shift+F"]);
    // W is zoom to box: refused, nothing changes.
    let before = s.keys.clone();
    let e = call(
        "settings.set_keys",
        json!({"command": "view.fit", "keys": ["W"]}),
        &mut s,
    );
    assert_eq!(e.diagnostics[0].code, "SET004");
    assert!(
        e.diagnostics[0].message.contains("window.zoom_box"),
        "{}",
        e.diagnostics[0].message
    );
    assert_eq!(s.keys, before);
    // Replace moves it.
    let e = call(
        "settings.set_keys",
        json!({"command": "view.fit", "keys": ["W"], "replace": true}),
        &mut s,
    );
    assert!(e.ok());
    assert_eq!(e.result["moved_from"], json!(["window.zoom_box"]));
    assert_eq!(keys_of(&s, "view.fit"), ["W"]);
    assert!(keys_of(&s, "window.zoom_box").is_empty());
    assert!(clashes(&with_keys(&s.keys)).is_empty());
    // Tab is refused; a macOS key is allowed with a note.
    let e = call(
        "settings.set_keys",
        json!({"command": "view.fit", "keys": ["Shift+Tab"]}),
        &mut s,
    );
    assert_eq!(e.diagnostics[0].code, "SET004");
    let e = call(
        "settings.set_keys",
        json!({"command": "window.palette", "keys": ["Ctrl+K", "Ctrl+H"]}),
        &mut s,
    );
    assert!(e.ok());
    assert_eq!(e.result["notes"][0]["macos"], "hide");
    let e = call(
        "settings.set_keys",
        json!({"command": "view.spin", "keys": ["Q"]}),
        &mut s,
    );
    assert_eq!(e.diagnostics[0].code, "TOOL002");
    // The file holds the changed commands only, and loads back.
    let (st, _, problems) = murmel_engine::settings::load(&dir, false);
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(st.keys, s.keys);
    assert_eq!(st.theme, murmel_engine::Theme::Light);
    let ids: Vec<&String> = st.keys.keys().collect();
    assert_eq!(ids, ["view.fit", "window.palette", "window.zoom_box"]);
    assert!(key_problems(&st.keys).is_empty());
    // Zoom to box back: W stays with view.fit, so it comes back empty.
    let e = call(
        "settings.set_keys",
        json!({"command": "window.zoom_box", "reset": true}),
        &mut s,
    );
    assert!(e.ok());
    assert!(keys_of(&s, "window.zoom_box").is_empty());
    assert_eq!(e.result["notes"][0]["kept_by_others"], json!(["W"]));
    // Reset all: the built-in table, the theme stays.
    assert!(call("settings.set_keys", json!({"reset": true}), &mut s).ok());
    assert!(s.keys.is_empty());
    assert_eq!(keys_of(&s, "window.zoom_box"), ["W"]);
    let text = std::fs::read_to_string(dir.join("settings.toml")).unwrap();
    assert!(!text.contains("[keys]") && text.contains("light"), "{text}");
    // A hand-edited clash and a bad key are reported at start.
    let mut bad = murmel_engine::keys::KeyMap::new();
    bad.insert("view.fit".into(), vec!["W".into(), "shift+x".into()]);
    bad.insert("view.nope".into(), vec![]);
    let p = key_problems(&bad);
    assert_eq!(p.len(), 3, "{p:?}");
    let _ = std::fs::remove_dir_all(dir);
}

/// Invariant: with `remember_recent` (the window) a file opened goes first
/// in recent.list, which says whether it still exists, and recent.clear
/// empties it; without it (scripts, agents) opening leaves the list alone,
/// and without a config folder the list is empty. Breaks if a script's
/// opens flood File ▸ Open recent, a failed open is listed, or the agent
/// bridge (no config folder) could read the paths. The engine test
/// checks the order and the cap.
#[test]
fn recent_files_follow_the_window_only() {
    let dir = std::env::temp_dir().join(format!("murmel-recent-tools-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let channel = root().join("test-fixtures/channel/foehncraft.vtu");
    let mut s = session();
    s.config_dir = Some(dir.clone());
    assert!(call("mesh.open", json!({"path": channel}), &mut s).ok());
    let list = |s: &mut Session| call("recent.list", json!({}), s).result["files"].clone();
    assert_eq!(list(&mut s), json!([]), "a script's open is not listed");
    s.remember_recent = true;
    assert!(call("mesh.open", json!({"path": channel}), &mut s).ok());
    let missing = dir.join("gone.vtu");
    assert!(!call("mesh.open", json!({"path": missing}), &mut s).ok());
    let files = list(&mut s);
    assert_eq!(files.as_array().map(Vec::len), Some(1), "{files}");
    assert_eq!(files[0]["kind"], "mesh");
    assert_eq!(files[0]["exists"], true);
    assert_eq!(files[0]["origin"], "koflcraft", "the tag beside it");
    assert_eq!(files[0]["imported"], false);
    let case = root().join("test-fixtures/openfoam/channel_ascii");
    assert!(call("mesh.open", json!({"path": case}), &mut s).ok());
    let files = list(&mut s);
    assert_eq!(files[0]["origin"], "openfoam");
    assert_eq!(files[0]["imported"], true);
    let mut bridge = s.clone();
    bridge.config_dir = None;
    assert_eq!(list(&mut bridge), json!([]), "no config folder, no list");
    assert!(call("recent.clear", json!({}), &mut s).ok());
    assert_eq!(list(&mut s), json!([]));
    let _ = std::fs::remove_dir_all(dir);
}

/// Invariant: export.pdf writes one page of the size [page] asks for,
/// with the view filling it under the header, a call's values winning
/// over [page], and settings.set_page refusing values out of range and
/// keeping the rest. Breaks when the page ignores Page setup, or the
/// view is drawn at the window's size instead of the page's.
#[test]
fn pdf_page_and_page_setup() {
    let mut s = session();
    let dir = root().join("target/render-test");
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.join("tool-export-page.pdf");
    let config = dir.join("pdf-config");
    let _ = std::fs::remove_dir_all(&config);
    s.config_dir = Some(config.clone());
    let e = call("export.pdf", json!({"path": out}), &mut s);
    assert_eq!(e.diagnostics[0].code, "VIEW001");
    let channel = root().join("test-fixtures/channel/foehncraft.vtu");
    assert!(call("mesh.open", json!({"path": channel}), &mut s).ok());
    let e = call("export.pdf", json!({"path": out, "dpi": 100}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    let pdf = std::fs::read(&out).unwrap();
    assert!(pdf.starts_with(b"%PDF-1.4"));
    let text = String::from_utf8_lossy(&pdf);
    assert!(
        text.contains("/MediaBox [0 0 841.89 595.28]"),
        "A4 landscape"
    );
    let title = String::from_utf8(crate::pdf::text_string("foehncraft.vtu")).unwrap();
    assert!(text.contains(&title), "the title");
    let [w, h] = [&e.result["pixels"][0], &e.result["pixels"][1]];
    assert_eq!((w.as_u64().unwrap(), h.as_u64().unwrap()), (1075, 685));
    // [page] gives what a call leaves out; the call wins.
    let e = call(
        "settings.set_page",
        json!({"orientation": "portrait", "paper": "letter"}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    let e = call(
        "export.pdf",
        json!({"path": out, "dpi": 72, "header": false}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["page_points"], json!([612.0, 792.0]));
    let text = String::from_utf8_lossy(&std::fs::read(&out).unwrap()).into_owned();
    assert!(!text.contains(&title), "no header");
    for bad in [json!({"dpi": 20}), json!({"margin_mm": 60})] {
        let e = call("settings.set_page", bad, &mut s);
        assert_eq!(e.diagnostics[0].code, "EXPORT001");
    }
    assert_eq!(s.page.paper, murmel_engine::settings::Paper::Letter, "kept");
    let saved = std::fs::read_to_string(config.join("settings.toml")).unwrap();
    assert!(
        saved.contains("[page]") && saved.contains("paper = \"letter\""),
        "{saved}"
    );
    assert!(call("settings.set_page", json!({"reset": true}), &mut s).ok());
    assert!(s.page.is_default());
}

/// Invariant: the example script of docs/post-processing.md (section
/// "The same from a script") runs: every call but the picture succeeds
/// on the channel result, the Q iso-surface and the streamlines draw
/// something, and the picture is its last call. Breaks when a tool's
/// input changes and the guide still shows the old one; the guide is
/// prose that no other test reads. The picture needs a GPU, so its call
/// is checked by name only (export.image has render tests of its own).
#[test]
fn post_processing_guide_script_runs() {
    let doc = std::fs::read_to_string(root().join("docs/post-processing.md")).unwrap();
    let start = doc.find("```json\n").expect("the script block") + "```json\n".len();
    let end = start + doc[start..].find("```").unwrap();
    let calls: Vec<serde_json::Value> = serde_json::from_str(&doc[start..end]).unwrap();
    let (last, rest) = calls.split_last().unwrap();
    assert_eq!(last["tool"], "export.image", "the picture comes last");
    let mut s = session();
    for c in rest {
        let tool = c["tool"].as_str().unwrap();
        let mut input = c["input"].clone();
        if let Some(p) = input["path"].as_str() {
            input["path"] = json!(root().join(p));
        }
        let e = call(tool, input.clone(), &mut s);
        assert!(e.ok(), "{tool} {input}: {:?}", e.diagnostics);
        if tool == "stream.set" {
            let lines = e.result["stream"]["traced"]["lines"].as_u64();
            assert!(lines.unwrap_or(0) > 0, "streamlines traced: {}", e.result);
        }
    }
    let m = s.mesh.as_ref().unwrap();
    assert!(m.fields.get("q_criterion").is_some(), "Q derived");
    assert!(m.surface.arrows > 0, "arrows on the slice");
    assert_eq!(s.display.probes.len(), 1, "the probe");
}

/// The box (`test-fixtures/box`, 4 cells) with a cell field `BlockId` of
/// `0, 1, 2, 3` and a field `half` of `0.5` in every cell.
fn box_blocks() -> PathBuf {
    let dir = scratch("blocks");
    let vtu = std::fs::read_to_string(root().join("test-fixtures/box/foehncraft.vtu")).unwrap();
    let array = |name: &str, f: &dyn Fn(usize) -> String| {
        let values: Vec<String> = (0..20)
            .map(|k| if k < 4 { f(k) } else { "nan".into() })
            .collect();
        format!(
            "        <DataArray type=\"Float64\" Name=\"{name}\" format=\"ascii\">\n{}\n        </DataArray>\n",
            values.join("\n")
        )
    };
    let arrays = array("BlockId", &|k| k.to_string()) + &array("half", &|_| "0.5".into());
    std::fs::write(
        dir.join("blocks.vtu"),
        vtu.replacen("      </CellData>", &(arrays + "      </CellData>"), 1),
    )
    .unwrap();
    dir.join("blocks.vtu")
}

/// Invariant: colour mode category paints every cell by its whole-number
/// value of a cell field (BlockId found by itself), and display.explode
/// draws the parts apart, each closed by the faces between them, moved
/// out from the centre (the surface's bounds grow), and back in place at
/// factor 0; a field that is not whole numbers and a factor out of range
/// are refused; a session file keeps both. Breaks if the faces between
/// blocks stayed hidden (open pieces) or the shift were lost.
#[test]
fn category_colours_and_exploded_blocks() {
    let mut s = session();
    let e = call("display.explode", json!({"factor": 0.3}), &mut s);
    assert_eq!(e.diagnostics[0].code, "VIEW001");
    let path = box_blocks();
    assert!(call("mesh.open", json!({ "path": path }), &mut s).ok());
    let e = call("display.color_by", json!({"by": "category"}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["category"], "BlockId");
    let e = call(
        "display.color_by",
        json!({"by": "category", "field": "half"}),
        &mut s,
    );
    assert_eq!(e.diagnostics[0].code, "FIELD002");
    let surface = |s: &Session| s.mesh.as_ref().unwrap().surface.clone();
    let before = surface(&s);
    assert_eq!(before.open_faces, 0);
    let e = call("display.explode", json!({"factor": 0.5}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["explode"]["field"], "BlockId");
    let after = surface(&s);
    // Every face between two of the four blocks, drawn on both sides.
    assert!(after.open_faces > 0);
    let extent = |v: &murmel_engine::surface::Surface| {
        let (lo, hi) = v
            .positions
            .iter()
            .fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi), p| {
                (
                    [0, 1, 2].map(|k| lo[k].min(p[k])),
                    [0, 1, 2].map(|k| hi[k].max(p[k])),
                )
            });
        [0, 1, 2].map(|k| hi[k] - lo[k]).iter().sum::<f32>()
    };
    assert!(extent(&after) > extent(&before) * 1.05);
    let e = call("display.explode", json!({"factor": 9}), &mut s);
    assert_eq!(e.diagnostics[0].code, "TOOL002");
    let e = call(
        "display.explode",
        json!({"factor": 0.3, "field": "half"}),
        &mut s,
    );
    assert_eq!(e.diagnostics[0].code, "FIELD002");
    // A session file keeps the category and the explosion.
    let file = path.with_extension("murmel");
    assert!(call("session.save", json!({ "path": file }), &mut s).ok());
    let mut t = session();
    let e = call("session.load", json!({ "path": file }), &mut t);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(t.display.category.as_deref(), Some("BlockId"));
    assert_eq!(t.display.explode, s.display.explode);
    let e = call("display.explode", json!({"factor": 0}), &mut s);
    assert!(e.result["explode"].is_null());
    assert_eq!(surface(&s).open_faces, 0);
}

/// Invariant: a FoehnCraft statistics file (its RMS as `rms_velocity_x`
/// …, the covariances and `mean_k`) gives the statistics group through
/// `field.derive`, each input found by FoehnCraft's name, and the
/// catalogue lists those quantities as available; on the plain channel
/// they need the RMS. Breaks when an input is not found by its name or
/// a covariance lands in the wrong component.
#[test]
fn statistics_quantities_from_a_file() {
    let dir = std::env::temp_dir().join(format!("murmel-statistics-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let plain = root().join("test-fixtures/vtkhdf/channel_fields.vtkhdf");
    let (mesh, mut results) = murmel_mesh::read_results(&plain).unwrap();
    let n = mesh.cell_count();
    let scalar = |name: &str, unit: &str, v: f64| murmel_mesh::field::Field {
        name: name.into(),
        unit: Some(unit.into()),
        location: murmel_mesh::Location::Cell,
        components: 1,
        values: vec![v; n],
    };
    results.fields.extend([
        scalar("rms_velocity_x", "m/s", 0.3),
        scalar("rms_velocity_y", "m/s", 0.2),
        scalar("rms_velocity_z", "m/s", 0.1),
        scalar("covariance_velocity_xy", "m2/s2", -0.02),
        scalar("covariance_velocity_yz", "m2/s2", 0.0),
        scalar("covariance_velocity_xz", "m2/s2", 0.01),
        scalar("mean_k", "m2/s2", 0.05),
        scalar("covariance_velocity_x_temperature", "K m/s", 0.4),
        scalar("covariance_velocity_y_temperature", "K m/s", 0.5),
        scalar("covariance_velocity_z_temperature", "K m/s", 0.6),
    ]);
    let path = dir.join("statistics.vtkhdf");
    murmel_mesh::blocks::write_blocked(&path, &mesh, &results, n).unwrap();
    let mut s = Session::new(Tokens::builtin().unwrap());
    s.config_dir = None;
    let e = call("mesh.open", json!({"path": path}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    let e = call("field.catalogue", json!({}), &mut s);
    let stats: Vec<&serde_json::Value> = e.result["quantities"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|q| q["group"] == "statistics")
        .collect();
    assert_eq!(stats.len(), 11);
    assert!(stats.iter().all(|q| q["available"] == true), "{stats:?}");
    let range = |s: &Session, name: &str| {
        s.fields()
            .unwrap()
            .get(name)
            .unwrap()
            .range(murmel_mesh::Component::Magnitude)
            .unwrap()
    };
    for (q, field, want) in [
        ("resolved-kinetic-energy", "resolved_kinetic_energy", 0.07),
        ("total-kinetic-energy", "total_kinetic_energy", 0.12),
        (
            "resolved-reynolds-stress-yy",
            "resolved_reynolds_stress_yy",
            0.04,
        ),
        (
            "resolved-reynolds-stress-xy",
            "resolved_reynolds_stress_xy",
            -0.02,
        ),
        (
            "resolved-reynolds-stress-xz",
            "resolved_reynolds_stress_xz",
            0.01,
        ),
    ] {
        let e = call("field.derive", json!({"quantity": q}), &mut s);
        assert!(e.ok(), "{q}: {:?}", e.diagnostics);
        let (lo, hi) = range(&s, field);
        assert!(
            (lo - want).abs() < 1e-12 && (hi - want).abs() < 1e-12,
            "{q}: {lo} {hi}"
        );
    }
    let e = call(
        "field.derive",
        json!({"quantity": "turbulent-heat-flux"}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    let f = s.fields().unwrap().get("turbulent_heat_flux").unwrap();
    assert_eq!(f.components, 3);
    assert_eq!(f.value(0).unwrap(), &[0.4, 0.5, 0.6]);
    let e = call(
        "field.derive",
        json!({"quantity": "anisotropy-eta"}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    let (eta, _) = murmel_engine::derive::anisotropy([0.09, 0.04, 0.01, -0.02, 0.0, 0.01]);
    assert!((range(&s, "anisotropy_eta").0 - eta).abs() < 1e-12);
    // The mean flow: a statistics file with only the means starts the
    // vortex quantities on them.
    let mut means = results.clone();
    means
        .fields
        .retain(|f| !f.name.starts_with("velocity") && f.name != "pressure");
    for c in ["x", "y", "z"] {
        means
            .fields
            .push(scalar(&format!("mean_velocity_{c}"), "m/s", 1.0));
    }
    means.fields.push(scalar("mean_pressure", "Pa", 7.0));
    let path = dir.join("means.vtkhdf");
    murmel_mesh::blocks::write_blocked(&path, &mesh, &means, n).unwrap();
    let mut s = Session::new(Tokens::builtin().unwrap());
    s.config_dir = None;
    assert!(call("mesh.open", json!({"path": path}), &mut s).ok());
    let e = call("field.catalogue", json!({}), &mut s);
    let vort = e.result["quantities"]
        .as_array()
        .unwrap()
        .iter()
        .find(|q| q["quantity"] == "vorticity")
        .unwrap()
        .clone();
    assert_eq!(vort["mean"], true);
    assert_eq!(vort["field"], "mean_vorticity");
    assert_eq!(vort["available"], true);
    let e = call("field.derive", json!({"quantity": "vorticity"}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["field"], "mean_vorticity");
    assert_eq!(e.result["recipe"]["mean"], true);
    let e = call(
        "field.derive",
        json!({"quantity": "dissipation-rate", "mean": true}),
        &mut s,
    );
    assert_eq!(e.diagnostics[0].code, "FIELD021");
    let e = call(
        "field.derive",
        json!({"quantity": "vorticity", "mean": true, "remove": true}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert!(s.fields().unwrap().get("mean_vorticity").is_none());
    // The plain channel has no statistics.
    let mut s = Session::new(Tokens::builtin().unwrap());
    s.config_dir = None;
    assert!(call("mesh.open", json!({"path": plain}), &mut s).ok());
    let e = call("field.derive", json!({"quantity": "anisotropy-xi"}), &mut s);
    assert_eq!(e.diagnostics[0].code, "FIELD005");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Invariant: devices.open draws the devices with or without a mesh and
/// reads FoehnCraft's
/// spray/devices.vtu (the fixture: spray.place of the five-hole nozzle,
/// FoehnCraft 1957bdb): 5 hole axes and 5 cones, drawn as lines;
/// devices.set hides a part (fewer lines drawn) and refuses without
/// devices (DEVICE001); a series whose series.json lists static.devices
/// opens them and keeps them when it steps; a session file brings them
/// back with their parts; devices.clear removes them. Breaks if the
/// time player lost the injector between steps (ID2m) or a front end's
/// call drew nothing and reported success.
#[test]
fn device_tools() {
    let mut s = session();
    let fixture = root().join("test-fixtures/spray-device/devices.vtu");
    let e = call("devices.open", json!({ "path": fixture }), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(
        crate::device::devices_json(&s)["drawn"]["segments"],
        5 + 5 * 36,
        "drawn without a mesh"
    );
    let mesh = root().join("test-fixtures/vtkhdf/channel_fields.vtkhdf");
    assert!(call("mesh.open", json!({ "path": mesh }), &mut s).ok());
    assert!(s.display.devices.is_some(), "they stay beside the mesh");
    assert!(call("devices.clear", json!({}), &mut s).ok());
    let e = call("devices.set", json!({"cones": false}), &mut s);
    assert_eq!(e.diagnostics[0].code, "DEVICE001");
    let e = call("devices.open", json!({ "path": fixture }), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    let d = &e.result["devices"];
    assert_eq!(
        (d["devices"].clone(), d["holes"].clone(), d["cones"].clone()),
        (json!(1), json!(5), json!(5))
    );
    assert_eq!(d["triangles"], 0);
    // Each axis is one piece, each cone a closed ring of 36.
    assert_eq!(d["drawn"]["segments"], 5 + 5 * 36);
    assert!(s.display.see_through(), "the mesh shows see-through");
    let e = call("devices.set", json!({"cones": false}), &mut s);
    assert_eq!(e.result["devices"]["drawn"]["segments"], 5);
    let bad = root().join("test-fixtures/vtkhdf/channel_fields.vtkhdf");
    let e = call("devices.open", json!({ "path": bad }), &mut s);
    assert_eq!(e.diagnostics[0].code, "MESH020");
    // A session file keeps them with their parts.
    let file = std::env::temp_dir().join(format!("murmel-devices-{}.murmel", std::process::id()));
    assert!(call("session.save", json!({ "path": file }), &mut s).ok());
    assert!(call("devices.clear", json!({}), &mut s).ok());
    assert!(s.display.devices.is_none());
    let e = call("session.load", json!({ "path": file }), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(crate::device::devices_json(&s)["drawn"]["segments"], 5);
    assert!(s.display.devices.as_ref().is_some_and(|v| !v.cones));
    let _ = std::fs::remove_file(&file);
    call("devices.clear", json!({}), &mut s);
    // A series that lists them opens them and keeps them at every step.
    let dir = series_run(&mut s, "devices", true);
    std::fs::copy(&fixture, dir.join("spray/devices.vtu")).unwrap();
    let mut m: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(dir.join("series.json")).unwrap()).unwrap();
    m["static"] = json!({"devices": "spray/devices.vtu"});
    std::fs::write(dir.join("series.json"), m.to_string()).unwrap();
    let e = call("series.open", json!({ "path": dir }), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["devices"]["holes"], 5);
    assert_eq!(
        e.result["series"]["devices"],
        json!(dir.join("spray/devices.vtu"))
    );
    let e = call("series.go", json!({"step": 20}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["devices"]["holes"], 5, "the devices stay");
    let e = call("devices.clear", json!({}), &mut s);
    assert!(e.result["devices"].is_null());
    let _ = std::fs::remove_dir_all(&dir);
}

/// A duct of 2 x 0.5 x 0.5 along x as a surface model without cells,
/// each side cut into `n` x `n` squares of two triangles, written as a
/// `.vtu` of triangles (the STL reader gives the same model): one patch
/// `surface`. Sides in the order -x, +x, -y, +y, -z, +z.
#[allow(clippy::field_reassign_with_default)]
fn duct_surface(dir: &Path, n: u32) -> PathBuf {
    use murmel_mesh::{Mesh, NO_CELL, Patch, PatchRole, Polygons};
    let (lo, hi) = ([-1.0, 0.0, 0.0], [1.0, 0.5, 0.5]);
    let mut points: Vec<[f64; 3]> = Vec::new();
    let mut boundary = Polygons::new();
    // Each side: axis k fixed at lo or hi, the other two axes in a grid,
    // wound so the normal points out.
    for k in 0..3 {
        for high in [false, true] {
            let (a, b) = ((k + 1) % 3, (k + 2) % 3);
            let base = points.len() as u32;
            for i in 0..=n {
                for j in 0..=n {
                    let mut p = [0.0; 3];
                    p[k] = if high { hi[k] } else { lo[k] };
                    p[a] = lo[a] + (hi[a] - lo[a]) * i as f64 / n as f64;
                    p[b] = lo[b] + (hi[b] - lo[b]) * j as f64 / n as f64;
                    points.push(p);
                }
            }
            let id = |i: u32, j: u32| base + i * (n + 1) + j;
            for i in 0..n {
                for j in 0..n {
                    let q = [id(i, j), id(i + 1, j), id(i + 1, j + 1), id(i, j + 1)];
                    // (a, b, k) is right-handed: a x b = k, outward on the high side.
                    if high {
                        boundary.push([q[0], q[1], q[2]]);
                        boundary.push([q[0], q[2], q[3]]);
                    } else {
                        boundary.push([q[0], q[2], q[1]]);
                        boundary.push([q[0], q[3], q[2]]);
                    }
                }
            }
        }
    }
    let f = boundary.len();
    let mut m = Mesh::default();
    m.points = points;
    m.boundary = boundary;
    m.boundary_patch = vec![0; f];
    m.boundary_owner = vec![NO_CELL; f];
    m.cell_faces = vec![0];
    m.patches = vec![Patch::new("surface", PatchRole::Unspecified)];
    let path = dir.join("duct.vtu");
    murmel_mesh::synth::write_vtu(&m, &path, murmel_mesh::synth::Encoding::Ascii).unwrap();
    path
}

/// Invariant: the patch tools name a duct's openings from scripted plane
/// picks as the plan's T-junction script does (inlet, outlet, a
/// symmetry plane, all the rest walls), each pick takes exactly one
/// flat side, an edit's patch keeps its colour and visibility through a
/// rename, undo steps back each edit, and the export writes an STL whose
/// SHA-256 the patch map beside it names. Breaks if a tool stops sharing
/// the engine's editor with the display (the mesh would not show the
/// patches) or the map no longer belongs to the STL written.
#[test]
fn patch_tools_name_a_duct() {
    let dir = scratch("patch-duct");
    let n = 4;
    let side = (2 * n * n) as u64;
    let mut s = session();
    let path = duct_surface(&dir, n);
    assert!(call("mesh.open", json!({"path": path}), &mut s).ok());
    let run = |s: &mut Session, id: &str, input: serde_json::Value| {
        let e = call(id, input, s);
        assert!(e.ok(), "{id}: {:?}", e.diagnostics);
        e.result
    };
    let code = |s: &mut Session, id: &str, input: serde_json::Value| {
        let e = call(id, input, s);
        assert!(!e.ok(), "{id} should fail");
        e.diagnostics[0].code
    };
    let l = run(&mut s, "patch.list", json!({}));
    assert_eq!(l["editable"], true);
    assert_eq!(l["facets"], 6 * side);
    assert_eq!(l["patches"][0]["name"], "surface");
    // A preview changes nothing and takes the -x side.
    let p = run(
        &mut s,
        "patch.preview",
        json!({"seed": {"point": [-1.0, 0.2, 0.2]}}),
    );
    assert_eq!(p["count"], side);
    assert!((p["area"].as_f64().unwrap() - 0.25).abs() < 1e-12);
    assert_eq!(p["normal"], json!([-1.0, 0.0, 0.0]));
    // The facet under the hover: its corners and patch.
    let at = run(
        &mut s,
        "patch.at",
        json!({"seed": {"point": [-1.0, 0.2, 0.2]}}),
    );
    assert_eq!(at["patch"], "surface");
    assert_eq!(at["normal"], json!([-1.0, 0.0, 0.0]));
    assert_eq!(at["corners"].as_array().unwrap().len(), 3);
    assert!(
        at["corners"]
            .as_array()
            .unwrap()
            .iter()
            .all(|c| c[0] == -1.0)
    );
    assert_eq!(
        run(&mut s, "patch.list", json!({}))["patches"][0]["facets"],
        6 * side
    );
    // The plan's script.
    let picks = [
        ([-1.0, 0.2, 0.2], "inlet_main", None),
        ([1.0, 0.2, 0.2], "outlet", None),
        ([0.0, 0.0, 0.2], "symmetry", Some("symmetry")),
    ];
    for (point, name, role) in picks {
        let mut input = json!({"seed": {"point": point}, "name": name});
        if let Some(r) = role {
            input["role"] = json!(r);
        }
        let r = run(&mut s, "patch.select_plane", input);
        assert_eq!(r["change"]["facets_changed"], side, "{name}");
    }
    let r = run(&mut s, "patch.rest", json!({}));
    assert_eq!(r["change"]["facets_changed"], 3 * side);
    let l = run(&mut s, "patch.list", json!({}));
    let got: Vec<(String, String, u64, bool)> = l["patches"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            (
                p["name"].as_str().unwrap().to_string(),
                p["role"].as_str().unwrap().to_string(),
                p["facets"].as_u64().unwrap(),
                p["planar"].as_bool().unwrap(),
            )
        })
        .collect();
    let want = [
        ("inlet_main", "inlet", side, true),
        ("outlet", "outlet", side, true),
        ("symmetry", "symmetry", side, true),
        ("walls", "wall", 3 * side, false),
    ];
    assert_eq!(got.len(), 4);
    for (g, w) in got.iter().zip(want) {
        assert_eq!((g.0.as_str(), g.1.as_str(), g.2, g.3), w);
    }
    assert_eq!(l["without_role"], 0);
    // The open mesh shows the patches: the tree's items name them.
    let info = run(&mut s, "mesh.info", json!({}));
    let items: Vec<&str> = info["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|v| v.as_str())
        .collect();
    assert!(items.contains(&"patch:symmetry") && items.contains(&"patch:walls"));
    // A hidden patch stays hidden through a rename and an undo.
    run(
        &mut s,
        "display.visibility",
        json!({"items": ["patch:outlet"], "action": "hide"}),
    );
    run(
        &mut s,
        "patch.rename",
        json!({"from": "outlet", "to": "outlet_main"}),
    );
    let hidden = |s: &Session| {
        let m = s.mesh.as_ref().unwrap();
        s.display
            .hidden
            .iter()
            .map(|i| i.id(&m.mesh))
            .collect::<Vec<_>>()
    };
    assert_eq!(hidden(&s), ["patch:outlet_main"]);
    // Refusals change nothing.
    assert_eq!(
        code(
            &mut s,
            "patch.rename",
            json!({"from": "walls", "to": "inlet_main"})
        ),
        "PATCH003"
    );
    assert_eq!(
        code(&mut s, "patch.rename", json!({"from": "nope", "to": "x"})),
        "PATCH002"
    );
    assert_eq!(
        code(
            &mut s,
            "patch.set_role",
            json!({"name": "walls", "role": "door"})
        ),
        "TOOL002"
    );
    assert_eq!(
        code(
            &mut s,
            "patch.select_plane",
            json!({"seed": {"point": [-1.0, 0.2, 0.2]}, "name": "inlet_main"})
        ),
        "PATCH004"
    );
    assert_eq!(
        code(
            &mut s,
            "patch.select_plane",
            json!({"seed": {"facet": 99999}})
        ),
        "PATCH007"
    );
    assert_eq!(code(&mut s, "patch.select_plane", json!({})), "PATCH007");
    // Merge, clear, then undo both.
    run(
        &mut s,
        "patch.merge",
        json!({"patches": ["inlet_main", "outlet_main"], "name": "ports"}),
    );
    let r = run(&mut s, "patch.clear", json!({"name": "ports"}));
    assert_eq!(r["change"]["facets_changed"], 2 * side);
    assert_eq!(r["patches"][2]["name"], "unassigned");
    run(&mut s, "patch.undo", json!({}));
    let r = run(&mut s, "patch.undo", json!({}));
    assert_eq!(r["undone"], "patch.merge");
    assert_eq!(hidden(&s), ["patch:outlet_main"]);
    // The display's own undo leaves the patches alone.
    run(&mut s, "journal.undo", json!({}));
    assert!(hidden(&s).is_empty());
    assert_eq!(
        run(&mut s, "patch.list", json!({}))["patches"]
            .as_array()
            .unwrap()
            .len(),
        4
    );
    // A plane given takes every facet on it.
    let p = run(
        &mut s,
        "patch.preview",
        json!({"plane": {"point": [0.0, 0.0, 0.5], "normal": [0.0, 0.0, 3.0]}}),
    );
    assert_eq!(p["count"], side);
    // Export: an STL of named solids and the KoflCraft map of it.
    let stl = dir.join("duct_named.stl");
    let r = run(&mut s, "patch.export_stl", json!({"path": stl}));
    let text = std::fs::read_to_string(&stl).unwrap();
    let solids: Vec<&str> = text.lines().filter(|l| l.starts_with("solid ")).collect();
    assert_eq!(
        solids,
        [
            "solid inlet_main",
            "solid outlet_main",
            "solid symmetry",
            "solid walls"
        ]
    );
    let sha = murmel_mesh::FileHash::Sha256.of_bytes(text.as_bytes());
    assert_eq!(r["stl_sha256"], sha);
    let map: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(dir.join("duct_named.patches.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(map["format"], "koflcraft.patch-map");
    assert_eq!(map["source_sha256"], sha);
    assert_eq!(map["facet_count"], 6 * side);
    assert_eq!(
        map["patches"][2],
        json!({"name": "symmetry", "role": "symmetry"})
    );
    // Grouped by patch, so the facet indices rise.
    let fp: Vec<u64> = map["facet_patch"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_u64().unwrap())
        .collect();
    assert!(fp.windows(2).all(|w| w[0] <= w[1]));
    // This model names no STL, so that map cannot load onto it.
    assert_eq!(
        code(
            &mut s,
            "patch.load",
            json!({"path": dir.join("duct_named.patches.json")})
        ),
        "PATCH001"
    );
    // A volume mesh lists its patches but takes no edits.
    let channel = root().join("test-fixtures/channel/foehncraft.vtu");
    assert!(call("mesh.open", json!({"path": channel}), &mut s).ok());
    let l = run(&mut s, "patch.list", json!({}));
    assert_eq!(l["editable"], false);
    assert_eq!(code(&mut s, "patch.rest", json!({})), "PATCH005");
    assert_eq!(code(&mut s, "patch.undo", json!({})), "PATCH005");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Invariant: `mesh.open` takes an STL as an imported surface without
/// cells, its solids as `patch:` items, the checks as warnings with their
/// codes (warning severity in `diag.codes`), and the surface file written
/// from it back as MurmelCraft's own with the same patches. Breaks if
/// `.stl` stops reaching the STL reader, the checks get lost between the
/// reader and the tool, or a saved surface comes back tagged imported.
/// The murmel-mesh tests check the reader alone; this one the path
/// through the session.
#[test]
fn stl_opens_as_imported_surface() {
    let mut s = session();
    let path = root().join("test-fixtures/stl/box-named.stl");
    let e = call("mesh.open", json!({ "path": path }), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    let r = &e.result;
    assert_eq!(
        (r["format"].as_str(), r["origin"].as_str()),
        (Some("stl"), Some("stl"))
    );
    assert_eq!(r["imported"], true);
    assert_eq!(r["summary"]["cells"], 0);
    assert_eq!(r["summary"]["boundary_faces"], 12);
    assert_eq!(r["metadata"]["stl_format"], "ascii");
    assert!(
        r["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|i| i == "patch:inlet")
    );
    assert!(r["warnings"].as_array().unwrap().is_empty());
    assert_eq!(r["surface"]["triangles"], 12);

    let open = root().join("test-fixtures/stl/box-open.stl");
    let e = call("mesh.open", json!({ "path": open }), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["warnings"][0]["code"], "MESH022");
    let c = crate::diag::code("MESH022").unwrap();
    assert_eq!(c.severity, crate::diag::Severity::Warning);

    // the surface file of the open STL, as the patch editor saves it
    let m = s.mesh.as_ref().unwrap().mesh.clone();
    let out = std::env::temp_dir().join(format!(
        "murmel-tools-surface-{}.vtkhdf",
        std::process::id()
    ));
    murmel_mesh::surface_file::write(&out, &m, None).unwrap();
    let e = call("mesh.open", json!({ "path": out }), &mut s);
    std::fs::remove_file(&out).ok();
    assert!(e.ok(), "{:?}", e.diagnostics);
    let r = &e.result;
    assert_eq!(
        (r["format"].as_str(), r["origin"].as_str()),
        (Some("vtkhdf"), Some("murmelcraft"))
    );
    assert_eq!(r["imported"], false);
    assert_eq!(r["summary"]["patches"].as_array().unwrap().len(), 5);
    assert_eq!(r["warnings"][0]["code"], "MESH022");
}

/// Invariant: the patches named on an STL travel through both files
/// unchanged: the surface file `patch.save` writes opens with them and
/// loads onto the same STL (by its SHA-256), and the STL with named
/// solids `patch.export_stl` writes opens with one patch per solid whose
/// roles its KoflCraft map gives back. On the cylinder fixture a plane
/// pick from a cap takes the 64 facets of that cap and no side facet.
/// Breaks if a file drops a patch, a role or the facet order, or the
/// map no longer belongs to the STL written beside it.
#[test]
fn patches_round_trip_through_stl_and_surface_file() {
    let dir = scratch("patch-files");
    let stl_dir = root().join("test-fixtures/stl");
    let mut s = session();
    let run = |s: &mut Session, id: &str, input: serde_json::Value| {
        let e = call(id, input, s);
        assert!(e.ok(), "{id}: {:?}", e.diagnostics);
        e.result
    };
    let table = |s: &mut Session| {
        run(s, "patch.list", json!({}))["patches"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| (p["name"].clone(), p["role"].clone(), p["facets"].clone()))
            .collect::<Vec<_>>()
    };
    let binary = stl_dir.join("box-binary.stl");
    run(&mut s, "mesh.open", json!({"path": binary}));
    let picks = [
        ([-0.1, 0.5, 0.5], "inlet"),
        ([1.1, 0.5, 0.5], "outlet"),
        ([0.5, 0.5, -0.1], "symmetry"),
    ];
    for (point, name) in picks {
        let r = run(
            &mut s,
            "patch.select_plane",
            json!({"seed": {"point": point}, "name": name}),
        );
        assert_eq!(r["change"]["facets_changed"], 2, "{name}");
    }
    run(&mut s, "patch.rest", json!({}));
    let named = table(&mut s);
    assert_eq!(named.len(), 4);
    assert_eq!(named[2].1, "symmetry");
    // The surface file opens with the same patches...
    let surface = dir.join("box.vtkhdf");
    run(&mut s, "patch.save", json!({"path": surface}));
    run(&mut s, "mesh.open", json!({"path": surface}));
    assert_eq!(table(&mut s), named);
    // ...and loads onto the STL it was made from.
    run(&mut s, "mesh.open", json!({"path": binary}));
    run(&mut s, "patch.load", json!({"path": surface}));
    assert_eq!(table(&mut s), named);
    // The exported STL opens with a solid per patch, and its map gives
    // the roles back.
    let out = dir.join("box_named.stl");
    run(&mut s, "patch.export_stl", json!({"path": out}));
    run(&mut s, "mesh.open", json!({"path": out}));
    run(
        &mut s,
        "patch.load",
        json!({"path": dir.join("box_named.patches.json")}),
    );
    assert_eq!(table(&mut s), named);
    // The map of the exported STL is not the original STL's.
    run(&mut s, "mesh.open", json!({"path": binary}));
    let e = call(
        "patch.load",
        json!({"path": dir.join("box_named.patches.json")}),
        &mut s,
    );
    assert_eq!(e.diagnostics[0].code, "PATCH001");
    // A cap of the cylinder, not its side.
    run(
        &mut s,
        "mesh.open",
        json!({"path": stl_dir.join("cylinder.stl")}),
    );
    let p = run(
        &mut s,
        "patch.preview",
        json!({"seed": {"point": [0.0, 0.1, 0.1]}, "angle_deg": 30.0}),
    );
    assert_eq!(p["count"], 64);
    assert_eq!(p["from"], json!([{"name": "inlet", "facets": 64}]));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Invariant (the maintainer's cards of 2026-11-29, non-flat tools): on
/// the 64-segment cylinder, patch.grow from the wall takes the whole wall
/// and stops at the caps' rims; with a feature angle past 90 degrees it
/// crosses a rim but keeps out of a named patch unless keep_named is
/// false; patch.select_normal, patch.select_box (model box and screen
/// rectangle) and patch.brush take the outlet cap or part of it; preview
/// runs each by name without changing anything. Breaks if the grow
/// compares with the seed, takes named patches, a screen pick takes
/// facets turned away, or a preview edits the patches.
#[test]
fn non_flat_patch_tools_on_a_cylinder() {
    let stl = root().join("test-fixtures/stl/cylinder.stl");
    let mut s = session();
    let run = |s: &mut Session, id: &str, input: serde_json::Value| {
        let e = call(id, input, s);
        assert!(e.ok(), "{id}: {:?}", e.diagnostics);
        e.result
    };
    run(&mut s, "mesh.open", json!({"path": stl}));
    run(&mut s, "patch.clear", json!({"all": true}));
    let count = |s: &mut Session, input: serde_json::Value| {
        run(s, "patch.preview", input)["count"].as_u64().unwrap()
    };
    // The wall, from any point on it.
    let wall = json!({"tool": "grow", "seed": {"point": [1.0, 0.0, 0.6]}});
    assert_eq!(count(&mut s, wall), 128);
    let r = run(
        &mut s,
        "patch.select_plane",
        json!({"seed": {"point": [-0.1, 0.0, 0.0]}, "name": "inlet"}),
    );
    assert_eq!(r["change"]["facets_changed"], 64);
    // Past the rims, but not into the named inlet.
    let wide = json!({"seed": {"point": [1.0, 0.0, 0.6]}, "feature_angle_deg": 100.0});
    let mut p = wide.clone();
    p["tool"] = json!("grow");
    assert_eq!(count(&mut s, p.clone()), 192, "wall and outlet cap");
    p["keep_named"] = json!(false);
    assert_eq!(count(&mut s, p), 256, "everything");
    let mut g = wide;
    g["name"] = json!("walls");
    let r = run(&mut s, "patch.grow", g);
    assert_eq!(r["change"]["facets_changed"], 192);
    run(&mut s, "patch.undo", json!({}));
    // The outlet cap faces +x: by normal, in a box, on screen.
    let n = json!({"tool": "select_normal", "direction": [1.0, 0.0, 0.0], "connected": false});
    assert_eq!(count(&mut s, n), 64);
    let b = json!({"tool": "select_box", "min": [1.9, -1.0, -1.0], "max": [2.1, 1.0, 1.0], "all_corners": true});
    assert_eq!(count(&mut s, b), 64);
    run(&mut s, "view.standard", json!({"view": "right"}));
    let screen = json!({"tool": "select_box", "from_ndc": [-1.0, -1.0], "to_ndc": [1.0, 1.0]});
    let r = run(&mut s, "patch.preview", screen);
    assert_eq!(r["count"], 64, "only the cap facing the camera: {r}");
    // The cap's facet centroids lie on a ring about 0.3 of the half
    // width from the middle: a brush there takes a few of them.
    let brush = json!({"tool": "brush", "stroke": [[0.3, 0.0]], "radius_px": 60.0});
    let r = run(&mut s, "patch.preview", brush);
    let k = r["count"].as_u64().unwrap();
    assert!(k > 0 && k < 64, "{k}");
    assert_eq!(r["from"][0]["name"], "unassigned");
    let r = run(
        &mut s,
        "patch.brush",
        json!({"stroke": [[0.3, 0.0], [0.3, 0.05]], "radius_px": 60.0, "name": "outlet"}),
    );
    assert_eq!(r["name"], "outlet");
    // Bad inputs change nothing.
    for bad in [
        json!({"tool": "grow", "seed": {"facet": 0}, "feature_angle_deg": 200.0}),
        json!({"tool": "select_normal"}),
        json!({"tool": "select_box", "min": [0.0, 0.0, 0.0]}),
        json!({"tool": "brush", "stroke": [], "radius_px": 4.0}),
        json!({"tool": "lasso"}),
    ] {
        assert!(!call("patch.preview", bad.clone(), &mut s).ok(), "{bad}");
    }
}

/// Invariant: the SpaceMouse goes through tools: `view.move6` moves the
/// camera by the settings `settings.set_spacemouse` saved (object mode:
/// a slide right moves the target left; camera mode the other way), each
/// step is an undo step, a value out of range is refused without a change,
/// the settings load back from settings.toml, and `spacemouse.status`
/// lists the side buttons the command table binds (left Home, right Fit).
/// Breaks if the window's per-frame call and the tool part ways, or the
/// settings stop round-tripping; the engine tests check the motion alone.
#[test]
fn spacemouse_moves_through_tools_and_saves_its_settings() {
    let dir = std::env::temp_dir().join(format!("murmel-spacemouse-{}", std::process::id()));
    let mut s = session();
    s.config_dir = Some(dir.clone());
    let channel = root().join("test-fixtures/channel/foehncraft.vtu");
    assert!(call("mesh.open", json!({"path": channel}), &mut s).ok());
    let right = s.camera.basis().0.to_array();
    let t0 = s.camera.target;
    let along = |t: [f64; 3]| (0..3).map(|k| (t[k] - t0[k]) * right[k]).sum::<f64>();
    let e = call(
        "view.move6",
        json!({"axes": [1, 0, 0, 0, 0, 0], "dt_s": 0.05}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["moved"], true);
    assert!(along(s.camera.target) < 0.0, "the model went right");
    assert!(call("journal.undo", json!({}), &mut s).ok());
    assert_eq!(s.camera.target, t0);
    let e = call(
        "settings.set_spacemouse",
        json!({"mode": "camera", "pivot": "centre", "speed": 2.0, "axes": {"rz": {"invert": true, "speed": 0.5}}}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    call(
        "view.move6",
        json!({"axes": [1, 0, 0, 0, 0, 0], "dt_s": 0.05}),
        &mut s,
    );
    assert!(along(s.camera.target) > 0.0, "the eye went right");
    for bad in [
        json!({"speed": 50.0}),
        json!({"axes": {"ux": {"invert": true}}}),
        json!({"axes": {"rx": {"speed": 0.0}}}),
        json!({"mode": "fly"}),
        json!({"pivot": "eye"}),
    ] {
        let e = call("settings.set_spacemouse", bad.clone(), &mut s);
        assert!(!e.ok(), "{bad}");
    }
    assert!(!call("view.move6", json!({"axes": [2, 0, 0, 0, 0, 0]}), &mut s).ok());
    let off = json!({"axes": [0, 0, 1, 0, 0, 0], "cursor_ndc": [1.5, 0]});
    assert!(!call("view.move6", off, &mut s).ok());
    assert!(
        !call(
            "view.move6",
            json!({"axes": [0, 0, 0, 0, 0, 0], "dt_s": 1}),
            &mut s
        )
        .ok()
    );
    let (st, _, problems) = murmel_engine::settings::load(&dir, false);
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(st.spacemouse, s.spacemouse);
    assert_eq!(st.spacemouse.speed, 2.0);
    assert!(st.spacemouse.rz.invert);
    assert_eq!(st.spacemouse.rz.speed, 0.5);
    assert_eq!(
        st.spacemouse.pivot,
        murmel_engine::spacemouse::Pivot::Centre
    );
    let e = call("spacemouse.status", json!({}), &mut s);
    assert!(e.ok());
    assert!(e.result["device"].is_null());
    let b = &e.result["buttons"];
    assert_eq!(b[0]["button"], 1);
    assert_eq!(b[0]["commands"][0]["command"], "view.standard:home");
    assert_eq!(b[1]["commands"][0]["command"], "view.fit");
    assert!(call("settings.set_spacemouse", json!({"reset": true}), &mut s).ok());
    assert!(s.spacemouse.is_default());
    let _ = std::fs::remove_dir_all(dir);
}

/// Invariant: `spacemouse.reconnect` asks the window to connect again
/// (the session's request, taken on the window's next frame) while the
/// SpaceMouse is on, and refuses with a reason while it is off;
/// `spacemouse.status` reports the link. Breaks if the tool stops setting
/// the request (the shortcut would do nothing) or the status drops the
/// link the window fills in.
#[test]
fn spacemouse_reconnect_asks_the_window_and_status_shows_the_link() {
    let mut s = session();
    s.config_dir = None;
    s.spacemouse.enabled = true;
    let e = call("spacemouse.reconnect", json!({}), &mut s);
    assert!(e.ok());
    assert_eq!(e.result["requested"], true);
    assert!(s.spacemouse_reconnect);
    s.spacemouse_reconnect = false;
    s.spacemouse.enabled = false;
    let e = call("spacemouse.reconnect", json!({}), &mut s);
    assert_eq!(e.result["requested"], false);
    assert!(!s.spacemouse_reconnect);
    s.spacemouse_link.attempts = 2;
    let e = call("spacemouse.status", json!({}), &mut s);
    assert_eq!(e.result["link"]["attempts"], 2);
    assert_eq!(e.result["link"]["heard"], false);
}

/// Invariant (plan of 2026-12-01, cards 1 and 2): the case's geometry
/// has an eye and a look apart from the results. The first slice turns
/// it to the faint outline once, and clearing the slices leaves it so;
/// hidden (geometry.set, G, or the eye of `mesh`), it draws no lines,
/// its cells still give the slice, nothing goes into `hidden`, and undo
/// shows it again. geometry.list names it geometry:case; another id is
/// GEOM001. A session keeps the eye and look (1.22), and a 1.21 file's
/// hidden `mesh` hides the geometry only, so its slices still show.
#[test]
fn geometry_tools_hide_and_restyle_the_case() {
    use murmel_engine::MeshLook;
    use serde_json::Value;
    let mut s = session();
    let path = root().join("test-fixtures/vtkhdf/channel_fields.vtkhdf");
    assert!(call("mesh.open", json!({ "path": path }), &mut s).ok());
    let e = call("geometry.list", json!({}), &mut s);
    let g = &e.result["geometries"][0];
    assert_eq!(g["id"], "geometry:case");
    assert_eq!(
        (g["shown"].clone(), g["look"].clone()),
        (json!(true), json!("faces"))
    );
    // The first slice switches the look once.
    assert!(call("slice.set", json!({"axis": "x"}), &mut s).ok());
    assert_eq!(s.display.geometry.look, MeshLook::SeeThrough);
    assert!(s.display.geometry.switched);
    assert!(call("slice.clear", json!({"all": true}), &mut s).ok());
    assert!(
        s.display.see_through(),
        "the look stays after the results go"
    );
    assert!(call("geometry.set", json!({"look": "faces"}), &mut s).ok());
    assert!(call("slice.set", json!({"new": true, "axis": "x"}), &mut s).ok());
    assert!(s.display.mesh_faces(), "a look you set stays");
    // Hidden: no mesh lines or faces, the slice stays.
    let before = s.journal.undo.len();
    let e = call(
        "geometry.set",
        json!({"geometry": "case", "shown": false}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["geometries"][0]["shown"], false);
    assert_eq!(s.journal.undo.len(), before + 1);
    let surface = &s.mesh.as_ref().unwrap().surface;
    assert!(surface.tri_face.iter().all(|&f| f == murmel_mesh::NO_CELL));
    assert!(
        !surface.indices.is_empty(),
        "the slice went with the geometry"
    );
    assert!(s.display.hidden.is_empty());
    assert!(call("journal.undo", json!({}), &mut s).ok());
    assert!(s.display.geometry.shown);
    // G and the eye of `mesh` do the same.
    let g = crate::commands::commands()
        .into_iter()
        .find(|c| c.id == "geometry.set:toggle")
        .unwrap();
    assert_eq!(g.keys, ["G"]);
    let (tool, input) = g.input(&s).unwrap();
    assert!(call(tool, input, &mut s).ok());
    assert!(!s.display.geometry.shown);
    let show = json!({"action": "show", "items": ["mesh"]});
    assert!(call("display.visibility", show, &mut s).ok());
    assert!(s.display.geometry.shown);
    let hide = json!({"action": "hide", "items": ["geometry:case"]});
    assert!(call("display.visibility", hide, &mut s).ok());
    assert!(!s.display.geometry.shown && s.display.hidden.is_empty());
    assert!(!s.mesh.as_ref().unwrap().surface.indices.is_empty());
    let e = call(
        "geometry.set",
        json!({"geometry": "geometry:2", "shown": true}),
        &mut s,
    );
    assert_eq!(e.diagnostics[0].code, "GEOM001");
    // Sessions keep the eye and the look.
    let dir = scratch("geometry-session");
    let file = dir.join("geometry.murmel");
    assert!(call("session.save", json!({ "path": file }), &mut s).ok());
    let mut t = session();
    assert!(call("session.load", json!({ "path": file }), &mut t).ok());
    assert_eq!(t.display.geometry, s.display.geometry);
    // A 1.21 file: its hidden mesh hides the geometry, not the slices.
    let mut v: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    v["format_version"] = "1.21".into();
    v["display"].as_object_mut().unwrap().remove("geometry");
    v["display"]["hidden"] = json!(["mesh"]);
    std::fs::write(&file, serde_json::to_string(&v).unwrap()).unwrap();
    let mut u = session();
    let e = call("session.load", json!({ "path": file }), &mut u);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert!(!u.display.geometry.shown && u.display.hidden.is_empty());
    assert_eq!(u.display.slices.len(), 1);
    assert!(!u.mesh.as_ref().unwrap().surface.indices.is_empty());
}

/// Invariant (cards 2 and 4 of 2026-12-01): the geometry turns
/// see-through at 25 % with the first results; display.opacity sets a
/// result's opacity (and geometry:case the geometry's) without building
/// the surface again, the session keeps both, removing a slice moves the
/// opacities of those after it, and Alt+T switches see-through.
#[test]
fn opacity_tools_make_geometry_and_results_see_through() {
    use murmel_engine::{Item, MeshLook};
    let mut s = session();
    let path = root().join("test-fixtures/vtkhdf/channel_fields.vtkhdf");
    assert!(call("mesh.open", json!({ "path": path }), &mut s).ok());
    assert!(call("slice.set", json!({"axis": "x"}), &mut s).ok());
    assert!(call("slice.set", json!({"new": true, "axis": "y"}), &mut s).ok());
    assert_eq!(s.display.geometry_look(), MeshLook::SeeThrough);
    assert_eq!(s.display.geometry_alpha(), 0.25);
    let key = s.mesh.as_ref().unwrap().surface.key;
    let e = call(
        "display.opacity",
        json!({"item": "slice:2", "opacity": 0.4}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["opacity"]["slice:2"], json!(0.4f32));
    let m = s.mesh.as_ref().unwrap();
    assert_eq!(m.surface.key, key, "nothing built again");
    assert!(m.surface.alpha.contains(&0.4));
    assert!(m.surface.alpha.contains(&1.0));
    let e = call(
        "display.opacity",
        json!({"item": "geometry:case", "opacity": 0.01}),
        &mut s,
    );
    assert!(e.ok());
    assert_eq!(
        s.display.geometry.opacity, 0.05,
        "held at the least opacity"
    );
    assert!(call("geometry.set", json!({"opacity": 0.6}), &mut s).ok());
    assert_eq!(s.display.geometry_alpha(), 0.6);
    let e = call(
        "display.opacity",
        json!({"item": "clip:1", "opacity": 0.5}),
        &mut s,
    );
    assert!(!e.ok());
    // Saved and loaded.
    let dir = scratch("opacity-session");
    let file = dir.join("opacity.murmel");
    assert!(call("session.save", json!({ "path": file }), &mut s).ok());
    let mut t = session();
    assert!(call("session.load", json!({ "path": file }), &mut t).ok());
    assert_eq!(t.display.opacity, s.display.opacity);
    assert_eq!(t.display.geometry, s.display.geometry);
    // Removing slice 1 moves slice 2's opacity to slice 1.
    assert!(call("slice.clear", json!({"slice": 1}), &mut s).ok());
    assert_eq!(s.display.opacity_of(Item::Slice(0)), 0.4);
    assert!(!s.display.opacity.contains_key(&Item::Slice(1)));
    // Back to opaque forgets it.
    assert!(
        call(
            "display.opacity",
            json!({"item": "slice:1", "opacity": 1.0}),
            &mut s
        )
        .ok()
    );
    assert!(s.display.opacity.is_empty());
    assert!(s.mesh.as_ref().unwrap().surface.alpha.is_empty());
    // Alt+T: see-through off and on.
    let c = crate::commands::commands()
        .into_iter()
        .find(|c| c.id == "geometry.set:see-through")
        .unwrap();
    assert_eq!(c.keys, ["Alt+T"]);
    let (tool, input) = c.input(&s).unwrap();
    assert!(call(tool, input, &mut s).ok());
    assert_eq!(s.display.geometry_look(), MeshLook::Faces);
    let (tool, input) = c.input(&s).unwrap();
    assert!(call(tool, input, &mut s).ok());
    assert_eq!(s.display.geometry_look(), MeshLook::SeeThrough);
}

/// Invariant (stage 3 of the plan of 2026-12-01, card 8): surface.set
/// adds surface values of the field shown on every patch (switching the
/// colour mode to the field), names patches (PATCH002 for an unknown
/// one), stays while the geometry is hidden, takes an opacity, is kept by
/// session files (1.24) and goes with surface.clear; Alt+U adds one.
/// Breaks if the tools lose a patch list, a number (SURF001) or the
/// session's surface values; the engine test checks the drawing.
#[test]
fn surface_values_tools() {
    use murmel_engine::{ColorBy, Item};
    let mut s = session();
    let path = root().join("test-fixtures/vtkhdf/channel_fields.vtkhdf");
    assert!(call("mesh.open", json!({ "path": path }), &mut s).ok());
    let c = crate::commands::commands()
        .into_iter()
        .find(|c| c.id == "surface.set:new")
        .unwrap();
    assert_eq!(c.keys, ["Alt+U"]);
    let (tool, input) = c.input(&s).unwrap();
    let e = call(tool, input, &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(s.display.color_by, ColorBy::Field);
    assert_eq!(e.result["surface"]["id"], "surface:1");
    assert_eq!(e.result["surface"]["patches"], "all");
    let all = e.result["surface"]["faces"].as_u64().unwrap();
    assert!(all > 0);
    let wall = s.mesh.as_ref().unwrap().mesh.patches[0].name.clone();
    let e = call("surface.set", json!({"patches": [wall]}), &mut s);
    assert!(e.ok());
    assert!(e.result["surface"]["faces"].as_u64().unwrap() < all);
    let e = call("surface.set", json!({"patches": ["nowhere"]}), &mut s);
    assert_eq!(e.diagnostics[0].code, "PATCH002");
    let e = call("surface.set", json!({"surface": 3}), &mut s);
    assert_eq!(e.diagnostics[0].code, "SURF001");
    // Drawn while the geometry is hidden, see-through or not.
    assert!(call("geometry.set", json!({"shown": false}), &mut s).ok());
    let surface = &s.mesh.as_ref().unwrap().surface;
    assert!(
        surface
            .item_faces
            .iter()
            .any(|(i, r)| *i == Item::Surface(0) && !r.is_empty())
    );
    assert!(
        call(
            "display.opacity",
            json!({"item": "surface:1", "opacity": 0.5}),
            &mut s
        )
        .ok()
    );
    assert_eq!(s.display.opacity_of(Item::Surface(0)), 0.5);
    // Sessions keep them.
    let dir = scratch("surface-values-session");
    let file = dir.join("surface.murmel");
    assert!(call("session.save", json!({ "path": file }), &mut s).ok());
    let mut t = session();
    assert!(call("session.load", json!({ "path": file }), &mut t).ok());
    assert_eq!(t.display.surfaces, s.display.surfaces);
    assert_eq!(t.display.opacity_of(Item::Surface(0)), 0.5);
    // Removed.
    assert!(call("surface.set", json!({"new": true}), &mut s).ok());
    assert_eq!(s.display.surfaces.len(), 2);
    assert!(call("surface.clear", json!({"surface": 1}), &mut s).ok());
    assert_eq!(s.display.surfaces.len(), 1);
    assert!(s.display.surfaces[0].patches.is_empty());
    assert!(!s.display.opacity.contains_key(&Item::Surface(0)));
    assert!(call("surface.clear", json!({"all": true}), &mut s).ok());
    assert!(s.display.surfaces.is_empty());
}

/// Invariant (the maintainer's report of 2026-12-26, "the data are still
/// displayed even when the surface cut is deleted"): surface values that
/// switched the field on give the colour mode back when they go, so
/// neither the field nor its colour bar stays on the geometry; a slice
/// left keeps the field until it goes too, undo and a session file bring
/// the same, and a colour mode the user chose is never changed. Breaks if
/// surface.clear only drops the list; no other test looks at the colours
/// after a removal.
#[test]
fn removed_surface_values_leave_no_field_on_the_geometry() {
    use murmel_engine::{ColorBy, Legend};
    let path = root().join("test-fixtures/vtkhdf/channel_fields.vtkhdf");
    let open = || {
        let mut s = session();
        assert!(call("mesh.open", json!({ "path": path }), &mut s).ok());
        s
    };
    let run = |s: &mut murmel_engine::Session, tool: &str, input: serde_json::Value| {
        let e = call(tool, input, s);
        assert!(e.ok(), "{tool}: {:?}", e.diagnostics);
    };
    let mut s = open();
    let (mode, bar) = (s.display.color_by, Legend::of(&s));
    let colors = s.mesh.as_ref().unwrap().surface.colors.clone();
    assert_ne!(mode, ColorBy::Field);
    run(&mut s, "surface.set", json!({"new": true}));
    assert_eq!(s.display.color_by, ColorBy::Field);
    run(&mut s, "surface.clear", json!({}));
    assert_eq!(s.display.color_by, mode);
    assert_eq!(Legend::of(&s), bar);
    assert_eq!(s.mesh.as_ref().unwrap().surface.colors, colors);
    // Undo brings both back, and redo takes both away.
    run(&mut s, "journal.undo", json!({}));
    assert_eq!(s.display.surfaces.len(), 1);
    assert_eq!(s.display.color_by, ColorBy::Field);
    run(&mut s, "journal.redo", json!({}));
    assert_eq!(s.display.color_by, mode);

    // Another field chosen for them goes too; a slice keeps it while it
    // is there, also through a session file.
    run(&mut s, "surface.set", json!({"new": true}));
    run(
        &mut s,
        "display.color_by",
        json!({"by": "field", "field": "pressure"}),
    );
    run(&mut s, "slice.set", json!({"new": true, "axis": "x"}));
    run(&mut s, "surface.clear", json!({"all": true}));
    assert_eq!(s.display.color_by, ColorBy::Field);
    let file = scratch("surface-values-colours").join("s.murmel");
    run(&mut s, "session.save", json!({ "path": file }));
    let mut t = session();
    run(&mut t, "session.load", json!({ "path": file }));
    for s in [&mut s, &mut t] {
        assert_eq!(s.display.color_by, ColorBy::Field);
        run(s, "slice.clear", json!({}));
        assert_eq!(s.display.color_by, mode);
    }

    // The field the user chose stays: before them, or after another mode.
    let mut s = open();
    run(&mut s, "display.color_by", json!({"by": "field"}));
    run(&mut s, "surface.set", json!({"new": true}));
    run(&mut s, "surface.clear", json!({}));
    assert_eq!(s.display.color_by, ColorBy::Field);
    let mut s = open();
    run(&mut s, "surface.set", json!({"new": true}));
    run(&mut s, "display.color_by", json!({"by": "patch"}));
    run(&mut s, "surface.clear", json!({}));
    assert_eq!(s.display.color_by, ColorBy::Patch);
}

/// Invariant: whatever removes a result (one by one or all at once) takes
/// its opacity and material with it, so the next one added starts afresh.
/// Breaks if a clear tool empties its list and leaves the settings kept
/// by item id, as slice.clear all did until 2026-12-26; the tests of the
/// clear tools look at the lists only.
#[test]
fn a_removed_result_leaves_no_opacity_or_material() {
    let mut s = session();
    let run = |s: &mut murmel_engine::Session, tool: &str, input: serde_json::Value| {
        let e = call(tool, input.clone(), s);
        assert!(e.ok(), "{tool} {input}: {:?}", e.diagnostics);
    };
    let path = root().join("test-fixtures/vtkhdf/channel_fields.vtkhdf");
    run(&mut s, "mesh.open", json!({ "path": path }));
    let all = json!({"all": true});
    for (add, input, item, clear, how) in [
        (
            "slice.set",
            json!({"new": true}),
            "slice:1",
            "slice.clear",
            &all,
        ),
        ("iso.set", json!({"new": true}), "iso:1", "iso.clear", &all),
        (
            "surface.set",
            json!({"new": true}),
            "surface:1",
            "surface.clear",
            &all,
        ),
        (
            "datum.set",
            json!({"new": true}),
            "datum:1",
            "datum.clear",
            &all,
        ),
        (
            "stream.set",
            json!({"new": true}),
            "stream:1",
            "stream.clear",
            &all,
        ),
        (
            "arrows.set",
            json!({"surface": true}),
            "arrows",
            "arrows.clear",
            &json!({}),
        ),
    ] {
        run(&mut s, add, input);
        run(
            &mut s,
            "display.opacity",
            json!({"item": item, "opacity": 0.3}),
        );
        run(
            &mut s,
            "render.material",
            json!({"item": item, "preset": "chrome"}),
        );
        run(&mut s, clear, how.clone());
        assert!(
            s.display.opacity.is_empty(),
            "{clear}: {:?}",
            s.display.opacity
        );
        assert!(
            s.display.materials.is_empty(),
            "{clear}: {:?}",
            s.display.materials
        );
    }
}

/// Invariant (plan stage 4): geometry.add draws another mesh beside the
/// case as geometry:1, listed by geometry.list after the case's; its
/// eye, look and opacity are its own (geometry.set, display.opacity); a
/// click on it selects it; a session keeps it by its file (1.25, read
/// again on loading, the path relative to the session); geometry.remove
/// takes it away, the case's cannot go (GEOM004), an unknown id is
/// GEOM001 and a missing file the reader's error. Breaks if added
/// geometries stop drawing, picking or saving.
#[test]
fn geometry_add_draws_picks_saves_and_removes() {
    use murmel_engine::{Item, MeshLook};
    let dir = scratch("geometry-add");
    let mesh = channel_case(&dir);
    let stl = dir.join("cylinder.stl");
    std::fs::copy(root().join("test-fixtures/stl/cylinder.stl"), &stl).unwrap();
    let mut s = session();
    assert!(call("mesh.open", json!({ "path": mesh }), &mut s).ok());
    let e = call("geometry.add", json!({ "path": stl }), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["added"]["id"], "geometry:1");
    assert_eq!(e.result["added"]["name"], "cylinder.stl");
    assert!(e.result["added"]["triangles"].as_u64().unwrap() > 0);
    let e = call("geometry.list", json!({}), &mut s);
    assert_eq!(e.result["geometries"][1]["id"], "geometry:1");
    let faces = |s: &murmel_engine::Session| {
        s.mesh
            .as_ref()
            .unwrap()
            .surface
            .item_faces
            .iter()
            .any(|(i, r)| *i == Item::Geometry(0) && !r.is_empty())
    };
    assert!(faces(&s));
    // Its own look and opacity; the case's stay.
    let e = call(
        "geometry.set",
        json!({"geometry": "geometry:1", "look": "see_through"}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert!(
        call(
            "display.opacity",
            json!({"item": "geometry:1", "opacity": 0.5}),
            &mut s
        )
        .ok()
    );
    assert_eq!(s.display.added[0].look, MeshLook::SeeThrough);
    assert_eq!(s.display.opacity_of(Item::Geometry(0)), 0.5);
    assert_eq!(s.display.geometry.look, MeshLook::Faces);
    // A click on it, with the case hidden, selects it.
    assert!(call("geometry.set", json!({"shown": false}), &mut s).ok());
    assert!(call("view.fit", json!({"item": "geometry:1"}), &mut s).ok());
    let e = call("select.pick", json!({"ndc": [0.0, 0.0]}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["picked"], "geometry:1");
    assert_eq!(e.result["hit"]["geometry"], "geometry:1");
    // Saved and read again.
    let file = dir.join("with-geometry.murmel");
    assert!(call("session.save", json!({"path": file}), &mut s).ok());
    let saved: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(saved["display"]["added"][0]["path"], "cylinder.stl");
    let mut t = session();
    let e = call("session.load", json!({"path": file}), &mut t);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["warnings"], json!([]));
    assert_eq!(t.display.added.len(), 1);
    assert!(t.display.added[0].shape.is_some());
    assert_eq!(t.display.opacity_of(Item::Geometry(0)), 0.5);
    assert!(faces(&t));
    // Errors, then removal.
    let e = call("geometry.set", json!({"geometry": "geometry:2"}), &mut s);
    assert_eq!(e.diagnostics[0].code, "GEOM001");
    let e = call("geometry.remove", json!({"geometry": "case"}), &mut s);
    assert_eq!(e.diagnostics[0].code, "GEOM004");
    let e = call(
        "geometry.add",
        json!({"path": dir.join("nowhere.stl")}),
        &mut s,
    );
    assert!(!e.ok());
    assert!(call("geometry.remove", json!({}), &mut s).ok());
    assert!(s.display.added.is_empty());
    assert!(!faces(&s));
    let e = call("geometry.remove", json!({}), &mut s);
    assert_eq!(e.diagnostics[0].code, "GEOM001");
}

/// Invariant (card of 2026-12-30): sixteen geometries can be added, each
/// a target of its own for a clip plane and kept by a session; the one
/// after is GEOM002; fit frames all of them. Breaks if the last ones
/// share a bit with the slices or are dropped on loading.
#[test]
fn sixteen_geometries_are_added_and_kept() {
    let dir = scratch("sixteen-geometries");
    let stl = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-fixtures/stl/box-binary.stl");
    let mut s = session();
    for k in 0..16 {
        let input = json!({"path": stl, "scale": k + 1, "fit": k == 15});
        assert!(call("geometry.add", input, &mut s).ok(), "{k}");
    }
    let e = call("geometry.add", json!({ "path": stl }), &mut s);
    assert_eq!(e.diagnostics[0].code, "GEOM002");
    let framed = s.camera.clone();
    assert!(call("view.fit", json!({}), &mut s).ok());
    assert_eq!(s.camera, framed, "fit had framed them all");
    let clip = json!({"normal": [0, 0, 1], "targets": ["geometry:9", "geometry:16"]});
    assert!(call("clip.set", clip, &mut s).ok());
    let file = dir.join("sixteen.murmel");
    assert!(call("session.save", json!({ "path": file }), &mut s).ok());
    let mut t = session();
    let e = call("session.load", json!({ "path": file }), &mut t);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(t.display.added.len(), 16);
    assert_eq!(t.display.clips[0].targets, s.display.clips[0].targets);
    assert!(
        t.display.clips[0]
            .targets
            .cuts(murmel_engine::Item::Geometry(15))
    );
}

/// Invariant (plan of 2026-12-01, stage 5, cards 5 and 6): cutout.set
/// adds a box about the mesh's middle that cuts the geometries, lists it
/// as cutout:1 and moves it without building the surface again; a click
/// passes through what it took away and lands again once it is inverted;
/// clip.set takes targets (a word or a list of ids) and both read them
/// back; a session keeps the cutouts and the targets (1.26); bad input
/// is CUT001 to CUT004; cutout.clear takes them away. Breaks if cutouts
/// stop cutting picks, rebuild on every move, or lose their state.
#[test]
fn cutout_set_cuts_picks_saves_and_clears() {
    use murmel_engine::Item;
    use murmel_engine::targets::Targets;
    let dir = scratch("cutouts");
    let mesh = channel_case(&dir);
    let mut s = session();
    assert!(call("mesh.open", json!({ "path": mesh }), &mut s).ok());
    let e = call("cutout.set", json!({"new": true}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["cutout"]["id"], "cutout:1");
    assert_eq!(e.result["cutout"]["shape"], "box");
    assert_eq!(e.result["cutout"]["targets"], "geometry");
    // Moving it builds nothing again.
    let rev = s.surface_revision;
    let e = call(
        "cutout.set",
        json!({"size": 1e3, "centre": s.mesh.as_ref().unwrap().mesh.bounds().center()}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(s.surface_revision, rev, "a cutout moved without a rebuild");
    assert_eq!(s.mesh.as_ref().unwrap().surface.cutouts.len(), 1);
    // The whole mesh is inside: a click finds nothing, until inverted.
    assert!(call("view.fit", json!({}), &mut s).ok());
    let e = call("select.pick", json!({"ndc": [0.0, 0.0]}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert!(e.result["picked"].is_null(), "{}", e.result);
    assert!(call("cutout.set", json!({"invert": true}), &mut s).ok());
    let e = call("select.pick", json!({"ndc": [0.0, 0.0]}), &mut s);
    assert!(!e.result["picked"].is_null(), "{}", e.result);
    // Clip targets: a word and a list.
    let e = call(
        "clip.set",
        json!({"axis": "x", "targets": "results"}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(s.display.clips[0].targets, Targets::Results);
    let e = call(
        "clip.set",
        json!({"targets": ["geometry:case", "slice:2"]}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert!(s.display.clips[0].targets.cuts(Item::Mesh));
    assert!(s.display.clips[0].targets.cuts(Item::Slice(1)));
    assert!(!s.display.clips[0].targets.cuts(Item::Slice(0)));
    let e = call("cutout.list", json!({}), &mut s);
    assert_eq!(e.result["cutouts"][0]["invert"], true);
    // Saved and read again.
    let file = dir.join("cutouts.murmel");
    assert!(call("session.save", json!({"path": file}), &mut s).ok());
    let mut t = session();
    let e = call("session.load", json!({"path": file}), &mut t);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(t.display.cutouts, s.display.cutouts);
    assert_eq!(t.display.clips[0].targets, s.display.clips[0].targets);
    // Errors.
    let code = |e: &crate::Envelope| e.diagnostics[0].code;
    assert_eq!(
        code(&call("cutout.set", json!({"cutout": 5}), &mut s)),
        "CUT001"
    );
    assert_eq!(
        code(&call("cutout.set", json!({"targets": "bogus"}), &mut s)),
        "CUT003"
    );
    assert_eq!(
        code(&call("clip.set", json!({"targets": ["cutout:1"]}), &mut s)),
        "CUT003"
    );
    assert_eq!(
        code(&call("cutout.set", json!({"size": 0.0}), &mut s)),
        "CUT004"
    );
    for _ in 1..murmel_engine::cutout::MAX_CUTOUTS {
        assert!(
            call(
                "cutout.set",
                json!({"new": true, "shape": "sphere"}),
                &mut s
            )
            .ok()
        );
    }
    assert_eq!(
        code(&call("cutout.set", json!({"new": true}), &mut s)),
        "CUT002"
    );
    // Removed.
    assert!(call("cutout.clear", json!({"cutout": 1}), &mut s).ok());
    assert_eq!(
        s.display.cutouts.len(),
        murmel_engine::cutout::MAX_CUTOUTS - 1
    );
    assert!(call("cutout.clear", json!({"all": true}), &mut s).ok());
    assert!(s.display.cutouts.is_empty());
    assert_eq!(code(&call("cutout.clear", json!({}), &mut s)), "CUT001");
}

/// Invariant (plan of 2026-12-01, stage 6, card 7): datum.set adds a
/// sphere about the mesh's middle that draws the field shown, lists it
/// as datum:1 with its triangles; it moves onto an added geometry and
/// back to a shape; a session keeps it (1.27); bad input is DATUM001 to
/// DATUM004; removing its geometry removes it; datum.clear takes them
/// away. Breaks if datum surfaces stop drawing, saving or following
/// their geometry.
#[test]
fn datum_set_draws_moves_saves_and_clears() {
    let dir = scratch("datums");
    let mesh = channel_case(&dir);
    let stl = dir.join("cylinder.stl");
    std::fs::copy(root().join("test-fixtures/stl/cylinder.stl"), &stl).unwrap();
    let mut s = session();
    assert!(call("mesh.open", json!({ "path": mesh }), &mut s).ok());
    let e = call("datum.set", json!({"new": true}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["datum"]["id"], "datum:1");
    assert_eq!(e.result["datum"]["shape"], "sphere");
    assert!(
        e.result["datum"]["triangles"].as_u64().unwrap() > 0,
        "{}",
        e.result
    );
    // Onto an added geometry, then back to a box.
    assert!(call("geometry.add", json!({ "path": stl }), &mut s).ok());
    let e = call("datum.set", json!({"geometry": "geometry:1"}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["datum"]["geometry"], "geometry:1");
    assert!(e.result["datum"]["triangles"].as_u64().unwrap() > 0);
    let e = call("datum.set", json!({"shape": "box"}), &mut s);
    assert!(e.result["datum"]["geometry"].is_null(), "{}", e.result);
    assert!(call("datum.set", json!({"geometry": "geometry:1"}), &mut s).ok());
    assert!(
        call(
            "datum.set",
            json!({"new": true, "shape": "cylinder"}),
            &mut s
        )
        .ok()
    );
    let e = call("datum.list", json!({}), &mut s);
    assert_eq!(e.result["datums"].as_array().unwrap().len(), 2);
    // Saved and read again.
    let file = dir.join("datums.murmel");
    assert!(call("session.save", json!({"path": file}), &mut s).ok());
    let mut t = session();
    let e = call("session.load", json!({"path": file}), &mut t);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(t.display.datums, s.display.datums);
    // Errors.
    let code = |e: &crate::Envelope| e.diagnostics[0].code;
    assert_eq!(
        code(&call("datum.set", json!({"datum": 9}), &mut s)),
        "DATUM001"
    );
    assert_eq!(
        code(&call(
            "datum.set",
            json!({"geometry": "geometry:4"}),
            &mut s
        )),
        "DATUM003"
    );
    assert_eq!(
        code(&call("datum.set", json!({"size": 0.0}), &mut s)),
        "DATUM004"
    );
    for _ in 2..murmel_engine::datum::MAX_DATUMS {
        assert!(call("datum.set", json!({"new": true}), &mut s).ok());
    }
    assert_eq!(
        code(&call("datum.set", json!({"new": true}), &mut s)),
        "DATUM002"
    );
    // Its geometry gone, the first goes too.
    assert!(call("geometry.remove", json!({"geometry": "geometry:1"}), &mut s).ok());
    assert_eq!(s.display.datums.len(), murmel_engine::datum::MAX_DATUMS - 1);
    assert!(call("datum.clear", json!({"datum": 1}), &mut s).ok());
    assert!(call("datum.clear", json!({"all": true}), &mut s).ok());
    assert!(s.display.datums.is_empty());
    assert_eq!(code(&call("datum.clear", json!({}), &mut s)), "DATUM001");
}

/// Invariant: `mesh.open` imports a Fluent `.msh` (the file FoehnCraft
/// reads with `mesh.format = "fluent_msh"`) with format and origin
/// `fluent`, tagged imported, its face zones as `patch:` items and its
/// cell zones as `zone:` items; a Gmsh `.msh` is refused with MESH029, an
/// error in `diag.codes`. Breaks if `.msh` stops reaching the reader or
/// the origin falls through to VTK. The murmel-mesh tests check the
/// reader alone; this one the path through the session.
#[test]
fn fluent_msh_opens_imported() {
    let mut s = session();
    let path = root().join("test-fixtures/fluent/channel_hex_binary.msh");
    let e = call("mesh.open", json!({ "path": path }), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    let r = &e.result;
    assert_eq!(
        (r["format"].as_str(), r["origin"].as_str()),
        (Some("fluent"), Some("fluent"))
    );
    assert_eq!(r["imported"], true);
    assert_eq!(r["summary"]["cells"], 16);
    let items = r["items"].as_array().unwrap();
    for id in ["patch:walls", "patch:inlet", "zone:left", "zone:right"] {
        assert!(items.iter().any(|i| i == id), "{id}");
    }
    assert!(r["warnings"].as_array().unwrap().is_empty());

    let gmsh = std::env::temp_dir().join(format!("murmel-gmsh-{}.msh", std::process::id()));
    std::fs::write(&gmsh, "$MeshFormat\n4.1 0 8\n$EndMeshFormat\n").unwrap();
    let e = call("mesh.open", json!({ "path": gmsh }), &mut s);
    assert!(!e.ok());
    assert_eq!(e.diagnostics[0].code, "MESH029");
    let c = crate::diag::code("MESH029").unwrap();
    assert_eq!(c.severity, crate::diag::Severity::Error);
    assert_eq!(
        crate::diag::code("MESH030").unwrap().severity,
        crate::diag::Severity::Warning
    );
    let _ = std::fs::remove_file(&gmsh);
}

/// Invariant: the Run monitor's tools open FoehnCraft runs (tables and
/// log), compare them in one trace, put a trace on the right axis, label,
/// hide and style a run, refuse what cannot be drawn, follow appended
/// rows and write PNG-free exports (SVG and CSV). Breaks when a tool stops
/// checking its input or the default plots lose the residuals; the
/// engine's tests see the model, not the tools' inputs.
#[test]
fn run_monitor_tools() {
    let mut s = session();
    let runs = root().join("test-fixtures/runs");
    let e = call("runs.open", json!({"path": runs.join("cavity-32")}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["opened"], "r1");
    // The first run's residuals start on a log axis.
    assert_eq!(e.result["runs"]["spec"]["plots"][0]["left"]["log"], true);
    // Opening the same folder again adds nothing.
    let e = call("runs.open", json!({"path": runs.join("cavity-32")}), &mut s);
    assert_eq!(e.result["new"], false);
    let e = call("runs.open", json!({"path": runs.join("cavity-48")}), &mut s);
    assert_eq!(e.result["opened"], "r2");
    // Two runs with the same case: label the second one.
    assert!(call("runs.set", json!({"run": "r2", "label": "48 x 48"}), &mut s).ok());
    let e = call("runs.set", json!({"run": "r1", "label": "48 x 48"}), &mut s);
    assert_eq!(e.diagnostics[0].code, "RUNS003");
    // One trace for both runs, continuity on the right.
    let e = call(
        "runs.plot",
        json!({"plots": [{"traces": [
            {"column": "momentum_x"},
            {"column": "continuity", "side": "right"}],
            "left": {"log": true}, "right": {"log": true}}]}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    let d = call("runs.data", json!({}), &mut s).result;
    let lines = d["plots"][0]["lines"].as_array().unwrap();
    assert_eq!(lines.len(), 4);
    assert_eq!(lines[2]["name"], "48 x 48 · momentum_x");
    assert_eq!(lines[2]["dash"], "dash");
    assert!(d["plots"][0]["right"]["log"].as_bool().unwrap());
    // A column no run has, a seventh trace, a bad hue are refused.
    let e = call(
        "runs.plot",
        json!({"plots": [{"traces": [{"column": "nope"}]}]}),
        &mut s,
    );
    assert_eq!(e.diagnostics[0].code, "RUNS003");
    let seven: Vec<serde_json::Value> = (0..7).map(|_| json!({"column": "cg"})).collect();
    let e = call("runs.plot", json!({"plots": [{"traces": seven}]}), &mut s);
    assert_eq!(e.diagnostics[0].code, "RUNS003");
    let e = call(
        "runs.set",
        json!({"run": "r1", "style": {"hue": 9}}),
        &mut s,
    );
    assert_eq!(e.diagnostics[0].code, "RUNS003");
    // A log alone, and a run over time.
    let e = call("runs.open", json!({"path": runs.join("log-only")}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["runs"]["runs"][2]["from_log"], true);
    assert!(call("runs.close", json!({}), &mut s).ok());
    let e = call("runs.open", json!({"path": runs.join("monitors")}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    // No residuals: the monitors are the first plot.
    let tr = &e.result["runs"]["spec"]["plots"][0]["traces"];
    assert_eq!(tr[0]["column"], "shaft_torque");
    assert!(call("runs.plot", json!({"x": "time"}), &mut s).ok());
    let d = call("runs.data", json!({}), &mut s).result;
    assert_eq!(d["x"]["unit"], "s");
    // Follow: appended rows are read.
    let dir = std::env::temp_dir().join(format!("murmel-runs-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::copy(
        runs.join("cavity-transient/history.csv"),
        dir.join("history.csv"),
    )
    .unwrap();
    assert!(call("runs.open", json!({"path": dir}), &mut s).ok());
    use std::io::Write as _;
    let mut f = std::fs::OpenOptions::new()
        .append(true)
        .open(dir.join("history.csv"))
        .unwrap();
    f.write_all(b"41,4.1e0,1e-1,1,1e-6,1e-6,0,1e-6,1,3\n")
        .unwrap();
    let e = call("runs.refresh", json!({}), &mut s);
    assert_eq!(e.result["new_rows"], 1);
    // Exports.
    for ext in ["svg", "csv"] {
        let p = dir.join(format!("plots.{ext}"));
        let e = call("runs.export", json!({"path": p}), &mut s);
        assert!(e.ok(), "{ext}: {:?}", e.diagnostics);
        let text = std::fs::read_to_string(&p).unwrap();
        assert!(text.contains("shaft_torque"), "{ext}");
    }
    let e = call(
        "runs.export",
        json!({"path": dir.join("plots.txt")}),
        &mut s,
    );
    assert_eq!(e.diagnostics[0].code, "RUNS003");
    // The plots can be your default for the next first run.
    s.config_dir = Some(dir.join("config"));
    let e = call("settings.set_default", json!({"kind": "monitor"}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert!(call("runs.close", json!({}), &mut s).ok());
    let e = call("runs.open", json!({"path": runs.join("monitors")}), &mut s);
    assert_eq!(e.result["runs"]["spec"]["x"], "time");
}

/// Invariant (the maintainer's card 7 of 2027-01-01): gas.set finds the
/// fields of fire and smoke by their names, keeps the numbers given and
/// makes the others from the field's range; a part without a field of its
/// name is refused until one is named, nonsense is refused and changes
/// nothing; a session file brings all of it back, a saved default is
/// where the next part starts, and clearing one part keeps the others.
/// Breaks when the parts share a number, a refusal leaves half a change,
/// or the session drops one. The engine's tests do not go through the
/// tools.
#[test]
fn gas_shows_changes_and_comes_back() {
    let mut s = session();
    let dir = std::env::temp_dir().join(format!("murmel-gas-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let ok = |tool: &str, input: serde_json::Value, s: &mut Session| {
        let e = call(tool, input.clone(), s);
        assert!(e.ok(), "{tool} {input}: {:?}", e.diagnostics);
        e.result
    };
    let code = |input: serde_json::Value, s: &mut Session| {
        call("gas.set", input, s).diagnostics[0].code.to_string()
    };
    let path = root().join("test-fixtures/two-phase/jet.vtu");
    ok("mesh.open", json!({ "path": path }), &mut s);
    assert_eq!(code(json!({"part": "fire"}), &mut s), "GAS001");
    assert_eq!(code(json!({}), &mut s), "TOOL002");
    assert!(s.display.gas.is_none(), "a refusal shows nothing");
    for (name, formula) in [
        ("temperature", "300 + 70000 * x"),
        ("soot", "1e-3 * z / 0.012"),
    ] {
        ok(
            "field.calculate",
            json!({"name": name, "formula": formula}),
            &mut s,
        );
    }

    let g = ok("gas.set", json!({"part": "fire"}), &mut s)["gas"].clone();
    assert_eq!(g["fire"]["field"], "temperature");
    assert_eq!(g["fire"]["from"], 1300.0);
    let to = g["fire"]["to"].as_f64().unwrap();
    assert!((1900.0..2000.0).contains(&to), "{to}");
    assert!(g["smoke"].is_null());
    let g = ok(
        "gas.set",
        json!({"part": "smoke", "density": 5, "color": "#102030"}),
        &mut s,
    );
    assert_eq!(g["gas"]["smoke"]["field"], "soot");
    // 5: a fiftieth of the longest side lets 37 % through.
    let depth = g["gas"]["smoke"]["depth"].as_f64().unwrap();
    assert!((depth - 0.024 / 50.0).abs() < 1e-6, "{depth}");
    assert_eq!(g["gas"]["fire"]["to"], to, "the fire stays");
    let g = ok(
        "gas.set",
        json!({"part": "glow", "field": "speed", "from": 7, "to": 6}),
        &mut s,
    );
    assert_eq!(
        (&g["gas"]["glow"]["from"], &g["gas"]["glow"]["to"]),
        (&json!(7.0), &json!(6.0))
    );

    let before = s.display.gas.clone();
    for (bad, want) in [
        (json!({"part": "glow", "from": 2, "to": 2}), "GAS002"),
        (json!({"part": "glow", "field": "nothing"}), "FIELD002"),
        (json!({"part": "smoke", "density": -1}), "GAS002"),
        (json!({"part": "smoke", "brightness": 1}), "TOOL002"),
        (json!({"part": "fire", "color": "#ffffff"}), "TOOL002"),
        (json!({"part": "fire", "temperature": "nothing"}), "GAS002"),
        (json!({"density": 2}), "TOOL002"),
    ] {
        assert_eq!(code(bad.clone(), &mut s), want, "{bad}");
        assert_eq!(s.display.gas, before, "{bad}");
    }
    assert!(s.gas_drawn().is_some());

    // The session brings it back; hidden it stays hidden.
    ok(
        "gas.set",
        json!({"enabled": false, "detail": "fine"}),
        &mut s,
    );
    assert!(s.gas_drawn().is_none());
    let file = dir.join("s.murmel");
    ok("session.save", json!({ "path": file }), &mut s);
    let kept = s.display.gas.clone();
    let mut again = session();
    ok("session.load", json!({ "path": file }), &mut again);
    assert_eq!(again.display.gas, kept);

    // A saved default is where a new part starts.
    ok("gas.clear", json!({"part": "glow"}), &mut s);
    assert!(s.display.gas.as_ref().unwrap().smoke.is_some());
    assert_eq!(
        call("gas.clear", json!({"part": "glow"}), &mut s).diagnostics[0].code,
        "GAS003"
    );
    // (kept for this session alone: the test has no settings folder)
    let keep = json!({"item": "gas", "keys": ["smoke_density"]});
    let e = call("settings.set_default", keep, &mut s);
    assert_eq!(e.diagnostics[0].code, "SET001");
    ok("gas.clear", json!({}), &mut s);
    let g = ok("gas.set", json!({"part": "smoke"}), &mut s);
    assert_eq!(g["gas"]["smoke"]["density"], 5.0);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Invariant: liquid.set finds the liquid's field by its name and shows a
/// surface that keeps the cells' volume, in the four pieces there are (a
/// jet, two drops, a pool); its eye, colouring, thin colour, opacity and own colour change it, a session file brings it back
/// as it was, clearing forgets all of it, a field that is no share is
/// refused, and the saved view default opens the next result with it.
/// Breaks when the surface is not drawn from the liquid's body, the thin
/// liquid keeps the other's colour, or the session drops a setting.
#[test]
fn liquid_shows_changes_and_comes_back() {
    let mut s = session();
    let dir = std::env::temp_dir().join(format!("murmel-liquid-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = root().join("test-fixtures/vtkhdf/channel_fields.vtkhdf");
    assert!(call("mesh.open", json!({ "path": path }), &mut s).ok());
    let e = call("liquid.set", json!({}), &mut s);
    assert_eq!(e.diagnostics[0].code, "LIQUID001");

    let path = root().join("test-fixtures/two-phase/jet.vtu");
    assert!(call("mesh.open", json!({ "path": path }), &mut s).ok());
    for f in ["speed", "nothing"] {
        let e = call("liquid.set", json!({ "field": f }), &mut s);
        assert_eq!(e.diagnostics[0].code, "LIQUID002", "{f}");
    }
    let drawn = |s: &Session| {
        let u = &s.mesh.as_ref().unwrap().surface;
        u.item_faces
            .iter()
            .filter(|(i, _)| *i == murmel_engine::Item::Liquid)
            .map(|(_, r)| r.len() / 3)
            .sum::<usize>()
    };
    let e = call("liquid.set", json!({}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    let l = &e.result["liquid"];
    assert_eq!(l["field"], "volume_fraction");
    let num = |k: &str| l[k].as_f64().unwrap();
    assert!(
        (num("volume_drawn") / num("volume") - 1.0).abs() < 0.02,
        "{l}"
    );
    assert_eq!((&l["pieces"], &l["bubbles"]), (&json!(4), &json!(0)), "{l}");
    assert!(num("thin_share") > 0.01 && num("thin_share") < 0.2, "{l}");
    assert!(drawn(&s) > 500);

    // Thin liquid in its own colour, the rest as it was.
    let colours = |s: &Session| {
        let u = &s.mesh.as_ref().unwrap().surface;
        let r = &u
            .item_faces
            .iter()
            .find(|(i, _)| *i == murmel_engine::Item::Liquid)
            .unwrap()
            .1;
        let of = |i: u32| u.colors[u.indices[i as usize] as usize].map(f32::to_bits);
        r.clone()
            .map(of)
            .collect::<std::collections::BTreeSet<_>>()
            .len()
    };
    assert_eq!(colours(&s), 1);
    assert!(call("liquid.set", json!({"thin": true}), &mut s).ok());
    assert_eq!(colours(&s), 2);

    for (tool, input) in [
        (
            "display.set_color",
            json!({"item": "liquid", "color": "#102030"}),
        ),
        ("display.opacity", json!({"item": "liquid", "opacity": 0.5})),
    ] {
        let e = call(tool, input, &mut s);
        assert!(e.ok(), "{tool}: {:?}", e.diagnostics);
    }
    let n = drawn(&s);
    let file = dir.join("jet.murmel");
    let e = call("session.save", json!({ "path": file }), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    let was = call("liquid.set", json!({}), &mut s).result["liquid"].clone();

    assert!(call("liquid.set", json!({"enabled": false}), &mut s).ok());
    assert_eq!(drawn(&s), 0);
    assert!(call("liquid.clear", json!({}), &mut s).ok());
    assert!(s.display.liquid.is_none() && s.display.colors.is_empty());
    let e = call("liquid.clear", json!({}), &mut s);
    assert_eq!(e.diagnostics[0].code, "LIQUID003");

    let mut t = session();
    let e = call("session.load", json!({ "path": file }), &mut t);
    assert!(e.ok(), "{:?}", e.diagnostics);
    let e = call("liquid.set", json!({}), &mut t);
    assert_eq!(e.result["liquid"], was);
    assert_eq!(drawn(&t), n);

    // A flat clip plane cuts it; coloured by the field shown it takes the
    // colour bar.
    let e = call("liquid.set", json!({"color": "field"}), &mut t);
    assert!(e.ok(), "{:?}", e.diagnostics);
    let by = json!({"by": "field", "field": "speed"});
    assert!(call("display.color_by", by, &mut t).ok());
    let cut = json!({"axis": "x", "offset": 0.0, "mode": "flat"});
    assert!(call("clip.set", cut, &mut t).ok());
    assert!(drawn(&t) < n);

    // The view default opens the next two-phase result with it, in the
    // look saved.
    use murmel_engine::defaults::Kind;
    s.defaults.set(Kind::View, "liquid", json!(true)).unwrap();
    s.defaults.set(Kind::Liquid, "thin", json!(true)).unwrap();
    assert!(call("mesh.open", json!({ "path": path }), &mut s).ok());
    let l = s.display.liquid.clone().unwrap();
    assert!(l.enabled && l.thin && l.field == "volume_fraction");
    assert!(drawn(&s) > 500);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Invariant: each step of a series draws its own liquid, with the look
/// kept, and the step before shows its own again. Breaks when the surface
/// is kept with the display instead of with the step's values.
#[test]
fn the_liquid_follows_a_series() {
    let mut s = session();
    let dir = std::env::temp_dir().join(format!("murmel-liquid-series-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let text = std::fs::read_to_string(root().join("test-fixtures/two-phase/jet.vtu")).unwrap();
    // The second step without the two drops: cells ahead of the jet and
    // above the pool emptied.
    let (head, rest) = text
        .split_once("Name=\"volume_fraction\" format=\"ascii\">\n")
        .unwrap();
    let (values, tail) = rest.split_once("\n</DataArray>").unwrap();
    let later: Vec<&str> = values
        .lines()
        .enumerate()
        .map(|(c, v)| if c % 24 >= 14 && c / 240 >= 3 { "0" } else { v })
        .collect();
    let later = format!(
        "{head}Name=\"volume_fraction\" format=\"ascii\">\n{}\n</DataArray>{tail}",
        later.join("\n")
    );
    for (step, text) in [(1, &text), (2, &later)] {
        let vtu = dir.join("step.vtu");
        std::fs::write(&vtu, text).unwrap();
        assert!(call("mesh.open", json!({ "path": vtu }), &mut s).ok());
        let out = dir.join(format!("fields_{step:06}.vtkhdf"));
        let e = call("blocks.make", json!({ "out": out }), &mut s);
        assert!(e.ok(), "{:?}", e.diagnostics);
    }
    std::fs::remove_file(dir.join("step.vtu")).unwrap();
    let e = call("series.open", json!({ "path": dir }), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    let e = call("liquid.set", json!({"thin": true}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["liquid"]["pieces"], 4);
    for (step, pieces) in [(2, 2), (1, 4)] {
        let e = call("series.go", json!({ "step": step }), &mut s);
        assert!(e.ok(), "{:?}", e.diagnostics);
        let e = call("liquid.set", json!({}), &mut s);
        assert_eq!(e.result["liquid"]["pieces"], pieces, "step {step}");
        assert_eq!(e.result["liquid"]["thin"], true);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Invariant (the maintainer's cards of 2026-12-09, stage 1):
/// schlieren.set makes the image from the density, across the plane of a
/// 2-D result, and shows it; it changes its look, light and source, hides
/// it with `enabled` false (the colouring before comes back); bad input is
/// SCHL001 (nothing to make it from) or SCHL002; schlieren.clear takes it
/// away and is SCHL003 with none; the density quantities derive. Breaks if
/// the tools stop reaching the engine's image or a refusal changes the
/// display.
#[test]
fn schlieren_set_changes_hides_and_clears() {
    let mut s = session();
    let e = call("schlieren.set", json!({}), &mut s);
    assert!(!e.ok(), "no mesh");
    let path = root().join("test-fixtures/vtkhdf/shock_fields.vtkhdf");
    assert!(call("mesh.open", json!({ "path": path }), &mut s).ok());
    assert!(
        call(
            "display.color_by",
            json!({"by": "field", "field": "pressure"}),
            &mut s
        )
        .ok()
    );
    let e = call("schlieren.set", json!({}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    let x = &e.result["schlieren"];
    assert_eq!(x["look"], "exponential");
    assert_eq!(x["sensitivity"], 3.0);
    assert_eq!(x["made_from"]["kind"], "density");
    assert_eq!(x["shown"], true);
    assert_eq!(x["light"][2].as_f64().map(f64::abs), Some(1.0), "{x}");
    assert_eq!(s.display.field.as_ref().unwrap().name, "schlieren");

    let e = call(
        "schlieren.set",
        json!({"look": "knife_edge", "angle": 90, "light": "-z", "source": "temperature"}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    let x = &e.result["schlieren"];
    assert_eq!(
        (&x["look"], &x["angle"]),
        (&json!("knife_edge"), &json!(90.0))
    );
    assert_eq!(x["light"], json!([0.0, 0.0, -1.0]));
    assert_eq!(x["made_from"]["kind"], "temperature");
    let e = call(
        "schlieren.set",
        json!({"source": null, "light": [0, 0, 2]}),
        &mut s,
    );
    assert_eq!(e.result["schlieren"]["made_from"]["kind"], "density");

    // Hidden: the pressure again; still there.
    let e = call("schlieren.set", json!({"enabled": false}), &mut s);
    assert_eq!(e.result["schlieren"]["shown"], false);
    assert_eq!(s.display.field.as_ref().unwrap().name, "pressure");
    let e = call("schlieren.set", json!({"look": "colour"}), &mut s);
    assert_eq!(
        e.result["schlieren"]["shown"], false,
        "a change keeps it hidden"
    );

    let code = |e: &crate::Envelope| e.diagnostics[0].code;
    let before = s.display.schlieren.clone();
    for (input, want) in [
        (json!({"source": "velocity"}), "SCHL001"),
        (json!({"source": "nothing"}), "SCHL001"),
        (json!({"look": "rainbow"}), "SCHL002"),
        (json!({"sensitivity": 0.0}), "SCHL002"),
        (json!({"light": "sideways"}), "SCHL002"),
        (json!({"light": [0, 0, 0]}), "SCHL002"),
    ] {
        assert_eq!(
            code(&call("schlieren.set", input.clone(), &mut s)),
            want,
            "{input}"
        );
        assert_eq!(s.display.schlieren, before, "{input} changed nothing");
    }
    assert_eq!(s.display.field.as_ref().unwrap().name, "pressure");

    // The density quantities of the Derived fields window.
    let e = call(
        "field.derive",
        json!({"quantity": "density-laplacian"}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert!(s.fields().unwrap().get("density_laplacian").is_some());

    assert!(call("schlieren.clear", json!({}), &mut s).ok());
    assert!(s.display.schlieren.is_none());
    assert!(s.fields().unwrap().get("schlieren").is_none());
    assert_eq!(code(&call("schlieren.clear", json!({}), &mut s)), "SCHL003");
    // Alt + K makes it again.
    let k = crate::commands::commands()
        .into_iter()
        .find(|c| c.id == "schlieren.set:toggle")
        .unwrap();
    assert_eq!(k.keys, ["Alt+K"]);
    let (tool, input) = k.input(&s).unwrap();
    assert!(call(tool, input, &mut s).ok());
    assert!(s.display.schlieren_shown());
}

/// Invariant (the maintainer's cards 6 and 7 of 2026-12-09, stage 2): on
/// a 3-D result schlieren.set starts along the line of sight and the
/// view turns orthographic; a perspective view is refused while it shows
/// (SCHL004) and the projection before comes back when it is turned off
/// (Alt + Shift + K), hidden, or another mesh is opened; a 2-D result
/// starts on its plane. Breaks if the tools stop reaching the engine's
/// line of sight, or the view's projection is lost on the way.
#[test]
fn schlieren_line_of_sight_keeps_the_view_orthographic() {
    use murmel_engine::camera::Projection;
    let mut s = session();
    let blast = root().join("test-fixtures/vtkhdf/blast_fields.vtkhdf");
    assert!(call("mesh.open", json!({ "path": blast }), &mut s).ok());
    let persp = json!({"projection": "perspective"});
    assert!(call("view.set_camera", persp.clone(), &mut s).ok());
    let e = call("schlieren.set", json!({}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["schlieren"]["line_of_sight"], true);
    assert!(e.result["schlieren"].get("line_of_sight_problem").is_none());
    assert!(s.sight_shown());
    assert_eq!(s.camera.projection, Projection::Orthographic);
    let e = call("view.set_camera", persp.clone(), &mut s);
    assert_eq!(e.diagnostics[0].code, "SCHL004");
    assert_eq!(s.camera.projection, Projection::Orthographic);
    let ortho = json!({"projection": "orthographic"});
    assert!(call("view.set_camera", ortho, &mut s).ok());
    // The exact image of this view, made here as exports make it.
    let d = s.sight_exact([64, 48]).unwrap();
    let raw = d.image.unwrap();
    assert!(raw.texels.iter().any(|t| t[3] < -0.5), "the cube's shadow");
    assert!(raw.texels.iter().any(|t| t[3] > 0.5), "the flow");

    // Alt + Shift + K: on the planes, and the perspective view is back.
    let k = crate::commands::commands()
        .into_iter()
        .find(|c| c.id == "schlieren.set:line-of-sight")
        .unwrap();
    assert_eq!(k.keys, ["Alt+Shift+K"]);
    let (tool, input) = k.input(&s).unwrap();
    assert!(call(tool, input, &mut s).ok());
    assert!(!s.sight_shown() && s.display.schlieren_shown());
    assert_eq!(s.camera.projection, Projection::Perspective);
    let (tool, input) = k.input(&s).unwrap();
    assert!(call(tool, input, &mut s).ok());
    assert!(s.sight_shown());
    assert_eq!(s.camera.projection, Projection::Orthographic);
    // Hidden: perspective again; shown: orthographic.
    assert!(call("schlieren.set", json!({"enabled": false}), &mut s).ok());
    assert_eq!(s.camera.projection, Projection::Perspective);
    assert!(call("schlieren.set", json!({"enabled": true}), &mut s).ok());
    assert_eq!(s.camera.projection, Projection::Orthographic);

    // Another mesh: the projection before; a 2-D result on its plane.
    let shock = root().join("test-fixtures/vtkhdf/shock_fields.vtkhdf");
    assert!(call("mesh.open", json!({ "path": shock }), &mut s).ok());
    assert_eq!(s.camera.projection, Projection::Perspective);
    let e = call("schlieren.set", json!({}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["schlieren"]["line_of_sight"], false);
    assert_eq!(s.camera.projection, Projection::Perspective);
}

/// Invariant: Prepare for meshing walks its steps on a surface model:
/// the Patches step needs a look until every facet has a role, its Auto
/// puts the rest into walls, one history undoes and redoes that, Edges
/// and Small features are open and their Auto needs a cell size first
/// (PREP001), Save needs a path the first time (PREP002) and then writes
/// the same file again, and the status follows the unsaved changes.
/// Breaks if Auto proposes without the engineer's cell size, if redo
/// stops bringing an undone edit back, or if the status misses an edit
/// after a save. The patch tool test covers the picks, the edge tool
/// test the lines; this covers the panel.
#[test]
fn prepare_steps_on_a_surface() {
    let dir = scratch("prepare-steps");
    let mut s = session();
    let path = duct_surface(&dir, 2);
    assert!(call("mesh.open", json!({"path": path}), &mut s).ok());
    let run = |s: &mut Session, id: &str, input: serde_json::Value| {
        let e = call(id, input, s);
        assert!(e.ok(), "{id}: {:?}", e.diagnostics);
        e.result
    };
    let code = |s: &mut Session, id: &str, input: serde_json::Value| {
        let e = call(id, input, s);
        assert!(!e.ok(), "{id} should fail");
        e.diagnostics[0].code
    };
    let state = |st: &serde_json::Value, i: usize| st["steps"][i]["state"].clone();
    let st = run(&mut s, "prepare.status", json!({}));
    assert_eq!(st["surface"], true);
    assert_eq!(state(&st, 1), "look", "one patch without a role");
    assert_eq!(state(&st, 2), "open");
    assert_eq!(state(&st, 3), "open");
    assert_eq!(st["file"]["path"], serde_json::Value::Null);
    assert_eq!(
        code(&mut s, "prepare.auto", json!({"step": "edges"})),
        "PREP001"
    );
    assert_eq!(
        code(&mut s, "prepare.auto", json!({"step": "small_features"})),
        "PREP001"
    );
    assert_eq!(code(&mut s, "prepare.redo", json!({})), "PATCH009");
    let r = run(&mut s, "prepare.auto", json!({"step": "patches"}));
    assert_eq!(r["auto"]["ran"][0]["changed"], true);
    assert_eq!(state(&r["status"], 1), "done");
    assert_eq!(r["status"]["file"]["unsaved_changes"], true);
    assert_eq!(
        run(&mut s, "patch.list", json!({}))["patches"][0]["name"],
        "walls"
    );
    // Nothing left: Auto again changes nothing and is no error.
    let r = run(&mut s, "prepare.auto", json!({"step": "all"}));
    assert_eq!(r["auto"]["ran"][0]["changed"], false);
    assert_eq!(
        r["auto"]["waiting"],
        json!([{"step": "edges", "needs": "cell_size"}])
    );
    // One history: undo, then redo brings the walls back.
    let r = run(&mut s, "prepare.undo", json!({}));
    assert_eq!(r["undone"], "patch.rest");
    assert_eq!(state(&r["status"], 1), "look");
    assert_eq!(r["status"]["redo"], 1);
    let r = run(&mut s, "prepare.redo", json!({}));
    assert_eq!(r["redone"], "patch.rest");
    assert_eq!(state(&r["status"], 1), "done");
    assert_eq!(r["status"]["redo"], 0);
    // Save: a path the first time, then the same file.
    assert_eq!(code(&mut s, "prepare.save", json!({})), "PREP002");
    let file = dir.join("duct-prepared.vtkhdf");
    let r = run(&mut s, "prepare.save", json!({"path": file}));
    assert_eq!(r["format"], "1.0");
    assert_eq!(r["status"]["file"]["unsaved_changes"], false);
    // Check still needs a look: no feature lines yet
    assert_eq!(state(&r["status"], 4), "look");
    assert!(file.is_file());
    run(&mut s, "prepare.undo", json!({}));
    let st = run(&mut s, "prepare.status", json!({}));
    assert_eq!(st["file"]["unsaved_changes"], true);
    assert_eq!(state(&st, 4), "look");
    let r = run(&mut s, "prepare.save", json!({}));
    assert_eq!(r["files"][0], json!(file));
    // The surface file opens with its file known and nothing unsaved.
    let mut t = session();
    assert!(call("mesh.open", json!({"path": file}), &mut t).ok());
    let st = run(&mut t, "prepare.status", json!({}));
    assert_eq!(st["file"]["path"], json!(file));
    assert_eq!(st["file"]["unsaved_changes"], false);
}

/// The T-junction surface fixtures: MurmelCraft's file of the public
/// T-junction, and KoflCraft's proposal and hand-marked file of it.
fn tjunction(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-fixtures/surface")
        .join(name)
}

/// The feature lines a surface file holds, read as MurmelCraft reads it.
fn stored_lines(path: &Path) -> murmel_mesh::surface_file::FeatureLines {
    let (m, _) = murmel_mesh::read_results(path).unwrap();
    m.features.expect("feature lines")
}

/// Invariant (the contract with KoflCraft, its docs/feature-lines.md):
/// MurmelCraft opens the surface files 1.1 KoflCraft wrote
/// (`edge.propose` with cell size 0.12, then `edge.set` relaxing line 1
/// by hand, KoflCraft commit fba99b1), and the same steps in MurmelCraft
/// give exactly the same arrays: lines, classes, origins, reasons, the
/// settings JSON and the small features JSON, also after prepare.save
/// writes and reads them back. Breaks if MurmelCraft's file layer or its
/// steps around the shared crate drift from KoflCraft's (patch ids not
/// passed to the detection, another default min size, the proposal not
/// run again after a mark, hand actions lost, a line array or string
/// written differently). The round-trip test in murmel-mesh checks the
/// layout alone; only this test compares with KoflCraft's own output.
#[test]
fn koflcraft_contract_on_the_tjunction() {
    let dir = scratch("kc-contract");
    let proposed = stored_lines(&tjunction("tjunction-proposed.vtkhdf"));
    let prepared = stored_lines(&tjunction("tjunction-prepared.vtkhdf"));
    // what KoflCraft wrote, as MurmelCraft reads it
    assert_eq!(proposed.lines.len(), 12);
    assert_eq!(prepared.class.iter().filter(|&&c| c == 2).count(), 1);
    assert_eq!(prepared.origin[1], 1);
    assert_eq!(prepared.reason[1], 20);
    assert!(prepared.settings.contains("\"cell_size\":0.12"));
    // the same steps here
    let mut s = session();
    let src = tjunction("tjunction.vtkhdf");
    assert!(call("mesh.open", json!({"path": src}), &mut s).ok());
    let e = call("edge.propose", json!({"cell_size": 0.12}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    let ours = s.patches.as_ref().unwrap().features().unwrap().clone();
    assert_eq!(ours, proposed, "edge.propose differs from KoflCraft's");
    let e = call("edge.set", json!({"class": "relax", "lines": [1]}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    let ours = s.patches.as_ref().unwrap().features().unwrap().clone();
    assert_eq!(ours, prepared, "edge.set differs from KoflCraft's");
    // written and read back: the same arrays
    let file = dir.join("tjunction-mc.vtkhdf");
    let e = call("prepare.save", json!({"path": file}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["format"], "1.1");
    assert_eq!(stored_lines(&file), prepared);
}

/// Invariant (the contract with KoflCraft for its FE-06, card "Cap the
/// dead-end gaps" of 2026-12-11): on the made-up slotted, chamfered box,
/// MurmelCraft's edge.propose with cell size 2 and min size 0.1 gives
/// exactly the arrays KoflCraft wrote at commit 5cce829 (lines, classes,
/// origins, reasons, the settings and the small features JSON), among
/// them the blind slot as a thin gap with action cap and the chamfer as
/// a narrow face resolved at its width; feature.small lists both so, and
/// the file prepare.save writes reads back the same. Breaks if
/// MurmelCraft stops asking the crate to resolve rings (the chamfer
/// would be relaxed), loses the cap action, or writes it differently;
/// the T-junction contract has neither a cap nor a ring.
#[test]
fn koflcraft_contract_on_a_cap_and_a_ring() {
    let dir = scratch("kc-contract-cap");
    let theirs = stored_lines(&tjunction("slotted-chamfered-box-proposed.vtkhdf"));
    assert!(theirs.small_features.contains("\"cap\""));
    let mut s = session();
    let src = tjunction("slotted-chamfered-box.stl");
    let e = call("mesh.open", json!({"path": src}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    let e = call(
        "edge.propose",
        json!({"cell_size": 2.0, "min_size": 0.1}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["summary"]["capped"], 1);
    assert_eq!(e.result["summary"]["resolved"], 1);
    let ours = s.patches.as_ref().unwrap().features().unwrap().clone();
    assert_eq!(ours, theirs, "edge.propose differs from KoflCraft's");
    let list = call("feature.small", json!({}), &mut s);
    assert!(list.ok(), "{:?}", list.diagnostics);
    let small = list.result["small_features"].as_array().unwrap();
    let gap = small.iter().find(|f| f["kind_key"] == "thin_gap").unwrap();
    assert_eq!(gap["action"], "cap");
    assert!((gap["size"].as_f64().unwrap() - 0.6).abs() < 1e-9);
    let ring = small
        .iter()
        .find(|f| f["action"]["resolve"].is_number())
        .unwrap();
    assert_eq!(ring["kind_key"], "narrow_face");
    // the chamfer is 0.4 * sqrt(2) = 0.566 wide; the crate measures its
    // triangles' width
    let width = ring["action"]["resolve"].as_f64().unwrap();
    assert!((0.5..0.6).contains(&width), "{width}");
    let file = dir.join("slotted-mc.vtkhdf");
    let e = call("prepare.save", json!({"path": file}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(stored_lines(&file), theirs);
}

/// Invariant (PM-14 to PM-16): on the made-up slotted, chamfered box the
/// problem zones are the crate's small features sorted into levels: the
/// blind slot is a decided zone with the crate's cap preview (a cap of
/// the slot's mouth, 0.6 x 6, and the facets it replaces hidden while the
/// zones show, the cap's triangles drawn in their place), the chamfer a
/// yellow zone; relax and auto walk a zone and back as undo steps;
/// resolve and cad are refused (PREP009), a wrong number too (PREP010).
/// With cells of 0.5 and a min size of 0.25 the slot is no dead end
/// narrower than a cell, so it stops the mesh (red), and smaller_cells
/// lowers the min size until it is resolved. Breaks when the zones drift
/// from the stored actions, the preview is not the crate's cap, or the
/// options act on the wrong feature; the contract test checks only the
/// stored arrays.
#[test]
fn zones_show_caps_rings_and_stops_on_the_slotted_box() {
    let mut s = session();
    let src = tjunction("slotted-chamfered-box.stl");
    assert!(call("mesh.open", json!({"path": src}), &mut s).ok());
    let run = |s: &mut Session, id: &str, input: serde_json::Value| {
        let e = call(id, input, s);
        assert!(e.ok(), "{id}: {:?}", e.diagnostics);
        e.result
    };
    let code = |s: &mut Session, id: &str, input: serde_json::Value| {
        let e = call(id, input, s);
        assert!(!e.ok(), "{id} should fail");
        e.diagnostics[0].code
    };
    run(
        &mut s,
        "edge.propose",
        json!({"cell_size": 2.0, "min_size": 0.1}),
    );
    let l = run(&mut s, "zone.list", json!({}));
    assert_eq!(l["summary"]["stop"], 0);
    assert_eq!(l["summary"]["poor"], 1);
    assert_eq!(l["summary"]["decided"], 1);
    let zones = l["zones"].as_array().unwrap();
    let cap = zones.iter().find(|z| z["action"] == "cap").unwrap();
    assert_eq!(cap["level"], "decided");
    assert!(
        (cap["cap"]["cap_area"].as_f64().unwrap() - 3.6).abs() < 1e-6,
        "{cap}"
    );
    assert!(cap["cap"]["triangles"].as_u64().unwrap() > 0);
    assert_eq!(cap["options"]["cap"]["available"], true);
    let ring = zones.iter().find(|z| z["level"] == "poor").unwrap();
    assert_eq!(ring["kind_key"], "narrow_face");
    // the view: the facets the cap replaces are hidden, the preview drawn
    s.redraw();
    let paint = s.display.zones.paint.clone().expect("zone paint");
    assert!(!paint.preview.replaced.is_empty());
    let f = paint.preview.replaced[0] as usize;
    let m = s.mesh.as_ref().unwrap();
    assert!(!s.display.face_visible(&m.mesh, f));
    assert!(paint.facet.contains(&2), "the ring is painted");
    run(&mut s, "zone.show", json!({"on": false}));
    let m = s.mesh.as_ref().unwrap();
    assert!(s.display.face_visible(&m.mesh, f));
    run(&mut s, "zone.show", json!({"on": true}));
    // options
    let n = cap["number"].clone();
    assert_eq!(
        code(
            &mut s,
            "zone.set",
            json!({"number": n, "option": "resolve"})
        ),
        "PREP009"
    );
    assert_eq!(
        code(&mut s, "zone.set", json!({"number": n, "option": "cad"})),
        "PREP009"
    );
    assert_eq!(
        code(&mut s, "zone.set", json!({"number": 99, "option": "relax"})),
        "PREP010"
    );
    assert_eq!(
        code(
            &mut s,
            "zone.set",
            json!({"number": n, "option": "smaller_cells"})
        ),
        "PREP009"
    );
    let r = run(&mut s, "zone.set", json!({"number": n, "option": "relax"}));
    let z = r["zones"].as_array().unwrap();
    assert!(
        z.iter()
            .any(|z| z["action"] == "relax" && z["set"] == "by hand")
    );
    let r = run(&mut s, "zone.set", json!({"number": n, "option": "cap"}));
    assert!(
        r["zones"]
            .as_array()
            .unwrap()
            .iter()
            .any(|z| z["action"] == "cap")
    );
    // undo walks back the cap, then the relax
    assert_eq!(
        run(&mut s, "prepare.undo", json!({}))["step"],
        "small_features"
    );
    assert_eq!(
        run(&mut s, "prepare.undo", json!({}))["step"],
        "small_features"
    );
    let l = run(&mut s, "zone.list", json!({}));
    assert!(
        l["zones"]
            .as_array()
            .unwrap()
            .iter()
            .any(|z| z["action"] == "cap" && z["set"] == "automatic")
    );
    // smaller cells: the slot stops the mesh at cells of 0.5, min 0.25
    run(
        &mut s,
        "edge.propose",
        json!({"cell_size": 0.5, "min_size": 0.25}),
    );
    let l = run(&mut s, "zone.list", json!({}));
    let stop = l["zones"]
        .as_array()
        .unwrap()
        .iter()
        .find(|z| z["level"] == "stop")
        .unwrap_or_else(|| panic!("{l}"))
        .clone();
    assert_eq!(stop["kind_key"], "thin_gap");
    assert_eq!(stop["options"]["smaller_cells"]["available"], true);
    // close it in the CAD: the stop stays, Save lists it beside the file
    assert_eq!(stop["options"]["cad"]["available"], true);
    let r = run(
        &mut s,
        "zone.set",
        json!({"number": stop["number"], "option": "cad"}),
    );
    let marked = r["zones"]
        .as_array()
        .unwrap()
        .iter()
        .find(|z| z["fix_in_cad"] == true)
        .unwrap()
        .clone();
    assert_eq!(marked["level"], "stop");
    let dir = scratch("zones-cad");
    let file = dir.join("slotted.vtkhdf");
    let r = run(&mut s, "prepare.save", json!({"path": file}));
    let todo = dir.join("slotted.cad-todo.toml");
    assert_eq!(r["files"][1], json!(todo));
    let t: toml::Value = toml::from_str(&std::fs::read_to_string(&todo).unwrap()).unwrap();
    assert_eq!(t["places"].as_integer(), Some(1));
    assert_eq!(t["place"][0]["kind"].as_str(), Some("thin gap"));
    assert_eq!(t["place"][0]["now"].as_str(), Some("stops the mesh"));
    // the mark survives the file and goes with auto; Save then removes
    // the list
    assert!(stored_lines(&file).small_features.contains("fix_in_cad"));
    run(
        &mut s,
        "zone.set",
        json!({"number": stop["number"], "option": "auto"}),
    );
    run(&mut s, "prepare.save", json!({}));
    assert!(!todo.exists());
    let r = run(
        &mut s,
        "zone.set",
        json!({"number": stop["number"], "option": "smaller_cells"}),
    );
    let min = r["done"]["min_size"].as_f64().unwrap();
    assert!((min - 0.999 * 0.2).abs() < 1e-9, "{min}");
    assert_eq!(r["summary"]["stop"], 0);
}

/// Invariant: the edge tools walk the Edges and Small features steps on
/// a surface: edge.detect stores unmarked lines (Edges needs a look),
/// edge.propose with a cell size proposes (Edges done, Small features
/// done or stop), a border cannot be relaxed (PREP006), edge.set by the
/// selection marks by hand and prepare.undo takes it back as an Edges
/// step, feature.small lets the mesh go over a feature and auto hands it
/// back, edge.preview, edge.show, edge.hover and feature.go work, and
/// the file saved is 1.1 and opens with its lines. Breaks if an edit of
/// the lines leaves the panel's one history, or the status misses the
/// lines. The contract test checks the arrays against KoflCraft's.
#[test]
fn edge_tools_prepare_the_tjunction() {
    let dir = scratch("edge-tools");
    let mut s = session();
    assert!(
        call(
            "mesh.open",
            json!({"path": tjunction("tjunction.vtkhdf")}),
            &mut s
        )
        .ok()
    );
    let run = |s: &mut Session, id: &str, input: serde_json::Value| {
        let e = call(id, input, s);
        assert!(e.ok(), "{id}: {:?}", e.diagnostics);
        e.result
    };
    let code = |s: &mut Session, id: &str, input: serde_json::Value| {
        let e = call(id, input, s);
        assert!(!e.ok(), "{id} should fail");
        e.diagnostics[0].code
    };
    let state = |st: &serde_json::Value, i: usize| st["steps"][i]["state"].clone();
    assert_eq!(
        code(&mut s, "edge.set", json!({"class": "keep", "lines": [0]})),
        "PREP003"
    );
    assert_eq!(
        code(&mut s, "feature.small", json!({"relax": [0]})),
        "PREP007"
    );
    let r = run(&mut s, "edge.detect", json!({}));
    assert_eq!(r["summary"]["lines"], 12);
    assert_eq!(r["summary"]["unmarked"]["lines"], 12);
    assert_eq!(state(&r["status"], 2), "look");
    assert_eq!(r["status"]["file"]["format"], "1.1");
    // the slider's preview draws without storing
    let r = run(&mut s, "edge.preview", json!({"strong_deg": 80}));
    assert!(r["preview_lines"].as_u64().unwrap() > 0);
    assert!(s.display.edge_lines.preview.is_some());
    run(&mut s, "edge.preview", json!({"clear": true}));
    assert!(s.display.edge_lines.preview.is_none());
    assert_eq!(code(&mut s, "edge.propose", json!({})), "PREP005");
    let r = run(&mut s, "edge.propose", json!({"cell_size": 0.12}));
    assert_eq!(r["summary"]["keep"]["lines"], 12);
    assert_eq!(state(&r["status"], 2), "done");
    assert_eq!(state(&r["status"], 3), "done");
    assert_eq!(r["status"]["small"]["features"], 1);
    let list = run(&mut s, "edge.list", json!({}));
    let lines = list["lines"].as_array().unwrap();
    let border = lines.iter().find(|l| l["reason_code"] == 2).unwrap()["line"].clone();
    let sharp = lines.iter().find(|l| l["reason_code"] == 3).unwrap()["line"].clone();
    assert_eq!(
        code(
            &mut s,
            "edge.set",
            json!({"class": "relax", "lines": [border]})
        ),
        "PREP006"
    );
    // select, then relax the selection (the window's R)
    let r = run(&mut s, "edge.select", json!({"lines": [sharp]}));
    assert_eq!(r["selected"], json!([sharp]));
    assert!(r["length"].as_f64().unwrap() > 0.0);
    let r = run(
        &mut s,
        "edge.set",
        json!({"class": "relax", "selected": true}),
    );
    assert_eq!(r["summary"]["relax"]["lines"], 1);
    assert_eq!(r["summary"]["set_by_hand"], 1);
    assert!(s.display.edge_lines.selected.is_empty());
    let r = run(&mut s, "edge.list", json!({"class": "relax"}));
    assert_eq!(r["lines"][0]["set"], "by hand");
    assert_eq!(r["lines"][0]["reason"], "relaxed by hand");
    // one history: undo takes the mark back as an Edges step
    let r = run(&mut s, "prepare.undo", json!({}));
    assert_eq!(r["undone"], "edge.set");
    assert_eq!(r["step"], "edges");
    assert_eq!(r["status"]["edges"]["relax"], 0);
    let r = run(&mut s, "prepare.redo", json!({}));
    assert_eq!(r["status"]["edges"]["relax"], 1);
    // small features: let the mesh go over, then back to automatic
    let r = run(&mut s, "feature.small", json!({}));
    assert_eq!(r["small_features"][0]["kind"], "thin gap");
    let r = run(&mut s, "feature.small", json!({"relax": [0]}));
    assert_eq!(r["small_features"][0]["action"], "relax");
    assert_eq!(r["small_features"][0]["set"], "by hand");
    let r = run(&mut s, "feature.small", json!({"auto": [0]}));
    assert_eq!(r["small_features"][0]["set"], "automatic");
    assert!(r["small_features"][0]["action"]["resolve"].is_number());
    // a stop names the cell size that would resolve it
    let r = run(&mut s, "edge.propose", json!({"min_size": 0.1}));
    assert_eq!(r["summary"]["stop_the_mesh"], 1);
    assert_eq!(state(&r["status"], 3), "stop");
    assert_eq!(state(&r["status"], 4), "stop");
    let small = run(&mut s, "feature.small", json!({}));
    let f = &small["small_features"][0];
    let want = f["size"].as_f64().unwrap() / 3.0;
    assert!((f["resolve_cell_size"].as_f64().unwrap() - want).abs() < 1e-12);
    let r = run(&mut s, "feature.go", json!({"number": 0}));
    assert_eq!(r["feature"]["number"], 0);
    // the eyes
    let r = run(&mut s, "edge.show", json!({"class": "keep", "on": false}));
    assert_eq!(r["shown"]["keep"], false);
    run(&mut s, "edge.show", json!({"class": "keep", "on": true}));
    // hover over empty space outlines nothing
    let r = run(
        &mut s,
        "edge.hover",
        json!({"ndc": [0.99, 0.99], "tolerance": 0.0}),
    );
    assert_eq!(r["line"], serde_json::Value::Null);
    // saved as 1.1 and opened again with its lines
    let file = dir.join("tjunction-prepared.vtkhdf");
    let r = run(&mut s, "prepare.save", json!({"path": file}));
    assert_eq!(r["format"], "1.1");
    let mut t = session();
    assert!(call("mesh.open", json!({"path": file}), &mut t).ok());
    let st = run(&mut t, "prepare.status", json!({}));
    assert_eq!(st["edges"]["lines"], 12);
    assert_eq!(st["edges"]["by_hand"], 1);
    assert_eq!(st["file"]["unsaved_changes"], false);
    let r = run(&mut t, "edge.list", json!({}));
    assert_eq!(r["summary"]["stop_the_mesh"], 1);
}

/// Invariant: kept feature lines are drawn thick and every other line
/// thin (card 3 of 2026-12-10): after a proposal on the box every line
/// is a kept line in the keep colour among the thick lines; relaxed by
/// hand, line 0 leaves them for the thin (dashed) lines. Breaks if the
/// keep lines lose their own width or relaxed lines are drawn thick.
#[test]
fn kept_lines_draw_thick() {
    let mut s = session();
    let stl = root().join("test-fixtures/stl/box-binary.stl");
    assert!(call("mesh.open", json!({"path": stl}), &mut s).ok());
    let e = call("edge.propose", json!({"cell_size": 0.1}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    let keep = s.tokens.mesh.field.edge_keep.linear();
    let sf = &s.mesh.as_ref().unwrap().surface;
    let thick = sf.thick_positions.len();
    assert!(thick > 0, "kept lines draw thick");
    assert_eq!(thick, sf.thick_colors.len());
    assert!(sf.thick_colors.iter().all(|&c| c == keep));
    let thin = sf.stream_positions.len();
    let e = call("edge.set", json!({"class": "relax", "lines": [0]}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    let sf = &s.mesh.as_ref().unwrap().surface;
    assert!(
        sf.thick_positions.len() < thick,
        "a relaxed line is not thick"
    );
    assert!(sf.stream_positions.len() > thin, "it draws thin, dashed");
}

/// Invariant: a surface file with feature lines shows them as it opens,
/// before any edit: kept lines thick, the relaxed one thin. Breaks if
/// the lines only appear once the patch editor starts.
#[test]
fn opened_lines_draw_at_once() {
    let mut s = session();
    let f = root().join("test-fixtures/surface/tjunction-prepared.vtkhdf");
    assert!(call("mesh.open", json!({"path": f}), &mut s).ok());
    assert!(s.patches.is_none(), "no edit yet");
    let n = s.display.edge_lines.lines.as_ref().map(|f| f.lines.len());
    assert_eq!(n, Some(12));
    let sf = &s.mesh.as_ref().unwrap().surface;
    assert!(!sf.thick_positions.is_empty(), "the kept lines");
    assert!(!sf.stream_positions.is_empty(), "the relaxed line");
}

/// Invariant (the maintainer's cards of 2026-12-13): display.handles is
/// one switch for the dashed outline and the drag handles of every plane:
/// it names the plane that carries them (the clip plane or slice
/// selected last, else the slice added last); `plane` moves them to that
/// plane by selecting it, and is refused for an item that is no plane or
/// with show false (TOOL002); the switch is one undo step, a session
/// file keeps it (1.30) and the view's default keeps it. Breaks if the
/// Shift + H key or the tree's handle icon stop hiding the handles, the
/// icon moves them to the wrong plane, or a reload brings them back; the
/// window tests only look at the window's side.
#[test]
fn plane_handles_hide_show_and_move() {
    let dir = scratch("handles");
    let mesh = channel_case(&dir.join("case"));
    let mut s = session();
    s.config_dir = Some(dir.join("config"));
    assert!(call("mesh.open", json!({"path": mesh}), &mut s).ok());
    assert!(call("clip.set", json!({"axis": "x"}), &mut s).ok());
    assert!(call("slice.set", json!({"axis": "z"}), &mut s).ok());
    // the slice added last carries them
    let e = call("display.handles", json!({"show": false}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["shown"], json!(false));
    assert_eq!(e.result["plane"], json!("slice:1"));
    assert!(s.display.hide_handles);
    let e = call("journal.undo", json!({}), &mut s);
    assert_eq!(e.result["undone"], "display.handles");
    assert!(!s.display.hide_handles);

    // moved to the clip plane: it is selected, and they show
    assert!(call("display.handles", json!({"show": false}), &mut s).ok());
    let e = call(
        "display.handles",
        json!({"show": true, "plane": "clip:1"}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["shown"], json!(true));
    assert_eq!(e.result["plane"], json!("clip:1"));
    assert_eq!(s.display.selection, vec![murmel_engine::Item::Clip(0)]);

    for bad in [
        json!({"show": true, "plane": "mesh"}),
        json!({"show": false, "plane": "slice:1"}),
    ] {
        let e = call("display.handles", bad.clone(), &mut s);
        assert_eq!(e.diagnostics[0].code, "TOOL002", "{bad}");
    }
    let e = call(
        "display.handles",
        json!({"show": true, "plane": "slice:9"}),
        &mut s,
    );
    assert_eq!(e.diagnostics[0].code, "VIEW002");

    // a session file keeps them hidden
    assert!(call("display.handles", json!({"show": false}), &mut s).ok());
    let file = dir.join("case/handles.murmel");
    assert!(call("session.save", json!({"path": file}), &mut s).ok());
    let saved: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(saved["display"]["hide_handles"], json!(true));
    let mut t = session();
    let e = call("session.load", json!({"path": file}), &mut t);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert!(t.display.hide_handles);

    // and the view's default
    let e = call("settings.set_default", json!({"kind": "view"}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(
        e.result["saved"]["hide_handles"],
        json!(true),
        "{}",
        e.result
    );
    assert!(call("display.handles", json!({"show": true}), &mut s).ok());
    murmel_engine::defaults::start_view(&mut s);
    assert!(s.display.hide_handles);
}

/// Invariant (the slice menu, the maintainer's card of 2026-12-13): the
/// calls the menu of a slice makes do what it says. Duplicate adds a
/// slice on the same plane with the same series; "Show only this slice"
/// (display.visibility isolate) switches the other results off and
/// keeps the geometry; the offset and the normal fields move and turn
/// the slice. Breaks if isolating a result only shows it again (as
/// before) or a duplicate lands elsewhere; the window test only clicks.
#[test]
fn slice_menu_duplicate_isolate_and_numbers() {
    let mut s = session();
    let mesh = root().join("test-fixtures/channel/foehncraft.vtu");
    assert!(call("mesh.open", json!({"path": mesh}), &mut s).ok());
    assert!(call("slice.set", json!({"axis": "x", "count": 3}), &mut s).ok());
    assert!(call("slice.set", json!({"new": true, "axis": "z"}), &mut s).ok());
    let first = s.display.slices[0];
    let dup = json!({
        "new": true, "normal": first.normal, "origin": first.origin,
        "count": first.count, "spacing": first.spacing,
    });
    let e = call("slice.set", dup, &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    let copy = s.display.slices[2];
    assert_eq!(
        (copy.normal, copy.origin, copy.count, copy.spacing),
        (first.normal, first.origin, first.count, first.spacing)
    );

    let e = call(
        "display.visibility",
        json!({"action": "isolate", "items": ["slice:2"]}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    let on: Vec<bool> = s.display.slices.iter().map(|x| x.enabled).collect();
    assert_eq!(on, [false, true, false]);
    assert!(s.display.geometry.shown, "the geometry stays");

    let b = s.mesh.as_ref().unwrap().mesh.bounds();
    let e = call("slice.set", json!({"slice": 2, "offset": 0.0}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert!(s.display.slices[1].plane().offset(&b).0.abs() < 1e-9);
    let e = call(
        "slice.set",
        json!({"slice": 2, "normal": [1.0, 0.0, 1.0]}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    let n = s.display.slices[1].normal;
    assert!((n[0] - n[2]).abs() < 1e-12 && (n[0] - 0.5f64.sqrt()).abs() < 1e-12);
}

/// Invariant (the slice menu's results, the maintainer's card of
/// 2026-12-13): slice.set arrows false keeps the vector arrows off that
/// slice only, and arrows true with no arrows shown adds them (a mesh
/// without vectors refuses before anything changes); a session keeps
/// the switch (1.30); stream.set seeds a plane on the slice; slice.export
/// writes a line per cell section with its centroid on the plane, an
/// area, and the cell fields' columns (vectors as _x, _y, _z); an
/// unknown field is FIELD002, an unwritable path SLICE004. Breaks if the
/// arrows ignore the switch, the table's points leave the plane, or the
/// columns lose a component; no other test reads these.
#[test]
fn slice_arrows_streams_and_csv() {
    let dir = scratch("slice-csv");
    let mut s = session();
    let path = root().join("test-fixtures/vtkhdf/channel_fields.vtkhdf");
    assert!(call("mesh.open", json!({ "path": path }), &mut s).ok());
    assert!(call("slice.set", json!({"axis": "x"}), &mut s).ok());
    assert!(call("slice.set", json!({"new": true, "axis": "z"}), &mut s).ok());
    let e = call("slice.set", json!({"slice": 1, "arrows": true}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert!(s.display.arrows_shown(), "arrows added");
    let both = s.mesh.as_ref().unwrap().surface.arrow_faces.len();
    assert!(both > 0);
    let e = call("slice.set", json!({"slice": 2, "arrows": false}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert!(s.display.slices[1].no_arrows && !s.display.slices[0].no_arrows);
    let one = s.mesh.as_ref().unwrap().surface.arrow_faces.len();
    assert!(one > 0 && one < both, "{one} of {both}");

    let file = dir.join("arrows.murmel");
    assert!(call("session.save", json!({"path": file}), &mut s).ok());
    let mut t = session();
    assert!(call("session.load", json!({"path": file}), &mut t).ok());
    assert!(t.display.slices[1].no_arrows);

    let c = s.display.slices[0];
    let seed = json!({"new": true, "seed": "plane", "origin": c.origin, "normal": c.normal});
    let e = call("stream.set", seed, &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(s.display.streams.len(), 1);

    let csv = dir.join("slice.csv");
    let e = call("slice.export", json!({"slice": 1, "path": csv}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    let text = std::fs::read_to_string(&csv).unwrap();
    let mut lines = text.lines();
    let head: Vec<&str> = lines.next().unwrap().split(',').collect();
    assert_eq!(&head[..6], ["plane", "cell", "x", "y", "z", "area"]);
    assert!(head.iter().any(|h| h.starts_with("velocity_z")), "{head:?}");
    let rows: Vec<Vec<f64>> = lines
        .map(|l| l.split(',').map(|v| v.parse().unwrap()).collect())
        .collect();
    assert_eq!(rows.len() as u64, e.result["rows"].as_u64().unwrap());
    assert!(!rows.is_empty());
    let plane = c.plane();
    for r in &rows {
        assert_eq!(r.len(), head.len());
        assert!(plane.distance([r[2], r[3], r[4]]).abs() < 1e-9, "{r:?}");
        assert!(r[5] > 0.0);
    }

    let e = call(
        "slice.export",
        json!({"slice": 1, "path": csv, "fields": ["nope"]}),
        &mut s,
    );
    assert_eq!(e.diagnostics[0].code, "FIELD002");
    let e = call(
        "slice.export",
        json!({"slice": 1, "path": dir.join("no/such/dir/x.csv")}),
        &mut s,
    );
    assert_eq!(e.diagnostics[0].code, "SLICE004");

    // a mesh without vectors refuses arrows and changes nothing
    let mut u = session();
    let mesh = root().join("test-fixtures/channel/foehncraft.vtu");
    assert!(call("mesh.open", json!({"path": mesh}), &mut u).ok());
    assert!(call("slice.set", json!({"axis": "x", "arrows": false}), &mut u).ok());
    let e = call("slice.set", json!({"slice": 1, "arrows": true}), &mut u);
    assert!(!e.ok());
    assert!(u.display.slices[0].no_arrows, "unchanged");
}

/// Invariant (export.image texts and anchors; the maintainer's cards of
/// 2026-12-13, "Title + text with fields", "Export time, formats" and
/// "Anchors, legend turn, size"): a text of your own lands in the quarter
/// its anchor names and nowhere else, a larger overlay_scale draws it
/// larger, a timestamp adds ink, and a custom timestamp pattern jiff
/// cannot write says EXPORT001 before anything renders. Breaks if the
/// tool dropped `texts`, ignored an anchor or overlay_scale, or wrote a
/// picture with a broken pattern; the render test checks the layout's
/// pixels, picture_text's own tests the placeholders.
#[test]
fn export_texts_land_at_their_anchor() {
    let dir = std::env::temp_dir().join(format!("murmel-export-texts-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut s = session();
    let channel = root().join("test-fixtures/channel/foehncraft.vtu");
    assert!(call("mesh.open", json!({"path": channel}), &mut s).ok());
    s.viewport = [320.0, 200.0];
    // Ink: pixels darker than the mesh's shading can be, in a quarter
    // of the picture (0 top left, 1 top right, 2 bottom left, 3 bottom
    // right), on a white background with the mesh hidden.
    let e = call(
        "display.visibility",
        json!({"action": "hide", "items": ["mesh"]}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    let mut ink = |name: &str, extra: serde_json::Value| {
        let path = dir.join(format!("{name}.png"));
        let mut v = json!({"legend": false, "axes": false, "background": "solid", "path": path});
        for (k, x) in extra.as_object().unwrap() {
            v[k.as_str()] = x.clone();
        }
        let e = call("export.image", v, &mut s);
        assert!(e.ok(), "{:?}", e.diagnostics);
        let (w, h, img) = murmel_render::read_png(&path).unwrap();
        let mut q = [0usize; 4];
        for y in 0..h {
            for x in 0..w {
                let i = 4 * (y * w + x) as usize;
                if img[i] < 128 {
                    q[(x >= w / 2) as usize + 2 * (y >= h / 2) as usize] += 1;
                }
            }
        }
        q
    };
    let text = |at: &str| json!({"texts": [{"text": "Re 167 {file}", "at": at, "color": "#000000", "panel": false}]});
    let br = ink("br", text("bottom_right"));
    assert!(br[3] > 50 && br[0] + br[1] + br[2] == 0, "{br:?}");
    let tl = ink("tl", text("top_left"));
    assert!(tl[0] > 50 && tl[1] + tl[2] + tl[3] == 0, "{tl:?}");
    // The same text: the same ink, give or take antialiasing at another
    // subpixel position.
    assert!(tl[0].abs_diff(br[3]) * 10 < br[3], "{tl:?} {br:?}");
    let mut big = text("top_left");
    big["overlay_scale"] = json!(2);
    let b = ink("big", big);
    assert!(
        b.iter().sum::<usize>() > 3 * tl[0] && b[2] + b[3] == 0,
        "{b:?} vs {tl:?}"
    );
    let none = ink("none", json!({}));
    assert_eq!(none, [0, 0, 0, 0]);
    let stamped = ink("stamp", json!({"timestamp": true, "theme": "light"}));
    assert!(stamped[3] > 50, "{stamped:?}");

    let e = call(
        "export.image",
        json!({"timestamp": true, "timestamp_format": "custom", "timestamp_pattern": "%Y-%", "path": dir.join("bad.png")}),
        &mut s,
    );
    assert_eq!(e.diagnostics[0].code, "EXPORT001");
    assert!(!dir.join("bad.png").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Invariant (logo and watermark; the maintainer's cards of 2026-12-13,
/// "PNG and SVG" and "Corner, diagonal choice"): an SVG logo is drawn
/// at its anchor at logo_size percent of the picture's width, a PNG logo
/// too; the logo as the watermark leaves its own corner empty; a
/// diagonal text watermark reaches all four quarters, a corner one only
/// its own; a missing logo file says EXPORT010. Breaks if the tool lost
/// a value on the way to the overlay or read the logo at the wrong
/// size; the render test checks the drawing of ready pictures.
#[test]
fn export_logo_and_watermark() {
    let dir = std::env::temp_dir().join(format!("murmel-export-logo-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut s = session();
    let channel = root().join("test-fixtures/channel/foehncraft.vtu");
    assert!(call("mesh.open", json!({"path": channel}), &mut s).ok());
    s.viewport = [400.0, 200.0];
    let e = call(
        "display.visibility",
        json!({"action": "hide", "items": ["mesh"]}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    let svg = dir.join("logo.svg");
    std::fs::write(
        &svg,
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="5"><rect width="10" height="5" fill="#E6007E"/></svg>"##,
    )
    .unwrap();
    let png = dir.join("logo.png");
    murmel_render::write_png(&png, 4, 2, &[0u8, 0, 255, 255].repeat(8)).unwrap();
    // White background, no legend or triad: anything not white is ours.
    let mut shot = |name: &str, extra: serde_json::Value| {
        let path = dir.join(format!("{name}.png"));
        let mut v = json!({"legend": false, "axes": false, "background": "solid", "path": path});
        for (k, x) in extra.as_object().unwrap() {
            v[k.as_str()] = x.clone();
        }
        let e = call("export.image", v, &mut s);
        assert!(e.ok(), "{name}: {:?}", e.diagnostics);
        let (w, _, img) = murmel_render::read_png(&path).unwrap();
        move |x: u32, y: u32| {
            let i = 4 * (y * w + x) as usize;
            [img[i], img[i + 1], img[i + 2]]
        }
    };
    // 10 % of 400 px: 40 x 20 px, 16 px in from the top right corner.
    let px = shot("svg", json!({"logo": svg, "logo_size": 10}));
    assert_eq!(px(400 - 16 - 20, 16 + 10), [0xE6, 0x00, 0x7E]);
    assert_eq!(px(400 - 16 - 41, 16 + 10), [255, 255, 255], "40 px wide");
    assert_eq!(px(400 - 16 - 20, 16 + 21), [255, 255, 255], "20 px high");
    let px = shot(
        "png",
        json!({"logo": png, "logo_size": 10, "logo_at": "bottom_left"}),
    );
    assert_eq!(px(16 + 20, 200 - 16 - 10), [0, 0, 255]);
    let px = shot(
        "mark-logo",
        json!({"logo": svg, "watermark_logo": true, "watermark_mode": "corner", "watermark_at": "bottom_right", "watermark_opacity": 1.0}),
    );
    assert_eq!(
        px(400 - 16 - 20, 16 + 2),
        [255, 255, 255],
        "no logo at its own corner"
    );
    assert_eq!(px(400 - 16 - 20, 200 - 16 - 2), [0xE6, 0x00, 0x7E]);

    let quarters = |name: &str, extra: serde_json::Value, s: &mut Session| {
        let path = dir.join(format!("{name}.png"));
        let mut v = json!({"legend": false, "axes": false, "background": "solid", "theme": "light", "path": path});
        for (k, x) in extra.as_object().unwrap() {
            v[k.as_str()] = x.clone();
        }
        assert!(call("export.image", v, s).ok());
        let (w, h, img) = murmel_render::read_png(&path).unwrap();
        let mut q = [0usize; 4];
        for y in 0..h {
            for x in 0..w {
                let i = 4 * (y * w + x) as usize;
                if img[i] < 250 {
                    q[(x >= w / 2) as usize + 2 * (y >= h / 2) as usize] += 1;
                }
            }
        }
        q
    };
    let d = quarters(
        "diag",
        json!({"watermark": "DRAFT", "watermark_opacity": 0.5}),
        &mut s,
    );
    assert!(d.iter().all(|&n| n > 100), "{d:?}");
    let c = quarters(
        "corner",
        json!({"watermark": "DRAFT", "watermark_mode": "corner", "watermark_at": "top_left", "watermark_size": 24}),
        &mut s,
    );
    assert!(c[0] > 50 && c[1] + c[2] + c[3] == 0, "{c:?}");

    let e = call(
        "export.image",
        json!({"logo": dir.join("missing.svg"), "path": dir.join("x.png")}),
        &mut s,
    );
    assert_eq!(e.diagnostics[0].code, "EXPORT010");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Invariant (big, sharp and print pictures; the maintainer's cards of
/// 2026-12-13, "Tiles up to 32768 px", "1x, 2x, 3x choice" and "Print
/// size plus presets"): a picture past one render (9000 px wide) is
/// written whole from tiles; a picture made in small tiles and bands is
/// the picture made in one piece; supersampling keeps the size and
/// smooths edges (more in-between pixels); a print size sets the pixels
/// at its dpi (A5 at 50 dpi) and stores the dpi; a movie's frames past
/// one render are refused. Breaks if tiles framed their own view, a band
/// lost its overlays, or print sizes ignored the dpi; the render test
/// checks tiles drawn by hand.
#[test]
fn export_big_sharp_and_print() {
    let dir = std::env::temp_dir().join(format!("murmel-export-big-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut s = session();
    let channel = root().join("test-fixtures/channel/foehncraft.vtu");
    assert!(call("mesh.open", json!({"path": channel}), &mut s).ok());
    s.viewport = [300.0, 200.0];
    let e = call(
        "export.image",
        json!({"width": 9000, "height": 120, "legend": false, "path": dir.join("wide.png")}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["tiles"], 2);
    let (w, h, _) = murmel_render::read_png(&dir.join("wide.png")).unwrap();
    assert_eq!((w, h), (9000, 120));

    // The same picture whole and in 7 x 3 tiles of at most 64 x 80.
    let look = |extra: serde_json::Value, s: &Session| {
        let mut v = json!({"title": "Tiles {file}", "timestamp": false, "watermark": "DRAFT"});
        for (k, x) in extra.as_object().unwrap() {
            v[k.as_str()] = x.clone();
        }
        let x = murmel_engine::export_look::layered(&[v.as_object().unwrap()]).unwrap();
        crate::export::Look::of(&x, s).unwrap()
    };
    let i18n = crate::export::i18n().unwrap();
    let l = look(json!({}), &s);
    let one = dir.join("one.png");
    let parts = dir.join("parts.png");
    let made = crate::picture_file::write_in(&s, &l, &i18n, &one, 8192, 8192).unwrap();
    assert_eq!(made.tiles, 1);
    let made = crate::picture_file::write_in(&s, &l, &i18n, &parts, 64, 80).unwrap();
    assert_eq!(made.tiles, 5 * 3);
    let (_, _, a) = murmel_render::read_png(&one).unwrap();
    let (_, _, b) = murmel_render::read_png(&parts).unwrap();
    assert!(murmel_render::diff_share(&a, &b, 24) < 0.001);

    // With a clear body each tile is drawn with a margin round it, so
    // what its light is bent to is there: the same picture, give or take
    // light bent farther than the margin.
    let (glass, glass_parts) = (dir.join("glass.png"), dir.join("glass-parts.png"));
    let (look_before, item) = (s.look, murmel_engine::Item::Mesh);
    s.look.environment = murmel_engine::look::Environment::Studio;
    s.look.material = murmel_engine::look::Preset::Glass.material();
    assert!(s.clear_bodies() && !s.display.materials.contains_key(&item));
    crate::picture_file::write_in(&s, &l, &i18n, &glass, 8192, 8192).unwrap();
    crate::picture_file::write_in(&s, &l, &i18n, &glass_parts, 150, 100).unwrap();
    let (_, _, a) = murmel_render::read_png(&glass).unwrap();
    let (_, _, b) = murmel_render::read_png(&glass_parts).unwrap();
    let share = murmel_render::diff_share(&a, &b, 24);
    assert!(share < 0.02, "{:.2} % differ", 100.0 * share);
    s.look = look_before;

    // Supersampled: the same size, more in-between shades on edges.
    let shades = |path: &Path| {
        let (_, _, img) = murmel_render::read_png(path).unwrap();
        let mut seen = std::collections::BTreeSet::new();
        for p in img.as_chunks::<4>().0 {
            seen.insert([p[0], p[1], p[2]]);
        }
        seen.len()
    };
    let l3 = look(json!({"supersample": 3}), &s);
    let sharp = dir.join("sharp.png");
    crate::picture_file::write(&s, &l3, &i18n, &sharp).unwrap();
    let (w, h, _) = murmel_render::read_png(&sharp).unwrap();
    assert_eq!((w, h), (300, 200));
    assert!(
        shades(&sharp) > shades(&one),
        "{} vs {}",
        shades(&sharp),
        shades(&one)
    );

    let e = call(
        "export.image",
        json!({"paper": "a5", "dpi": 50, "path": dir.join("a5.png")}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(
        (e.result["width"].as_u64(), e.result["height"].as_u64()),
        (Some(291), Some(413))
    );
    let bytes = std::fs::read(dir.join("a5.png")).unwrap();
    let phys = bytes.windows(4).position(|w| w == b"pHYs").unwrap();
    let ppm = u32::from_be_bytes(bytes[phys + 4..phys + 8].try_into().unwrap());
    assert_eq!(ppm, (50.0f64 / 0.0254).round() as u32);

    let e = call(
        "export.movie",
        json!({"motion": "orbit", "width": 4000, "height": 100, "supersample": 3, "seconds": 0.1, "fps": 10, "format": "png", "path": dir.join("frames")}),
        &mut s,
    );
    assert_eq!(e.diagnostics[0].code, "EXPORT001");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Invariant (ray-traced pictures, LQ-08): export.image with ray_traced
/// writes the picture and says so, with its rays and no supersampling;
/// stopped, it says EXPORT006 and leaves the file of that name from
/// before as it was and nothing beside it; a default of ray_traced keeps
/// previews live. Breaks when Stop is not carried to the tracer, when the
/// picture is written over the old one from the start, or when the
/// export window waits for a traced thumbnail. The render tests draw
/// without files.
#[test]
fn a_ray_traced_picture_is_written_whole_or_not_at_all() {
    use crate::movie::{Progress, with_progress};
    use std::sync::Arc;
    let dir = std::env::temp_dir().join(format!("murmel-traced-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut s = Session::new(Tokens::builtin().unwrap());
    assert!(
        call(
            "mesh.open",
            json!({"path": root().join("test-fixtures/box/foehncraft.vtu")}),
            &mut s
        )
        .ok()
    );
    let path = dir.join("box.png");
    let input = |rays: u32| {
        json!({"path": path, "width": 90, "height": 60, "legend": false, "axes": false,
               "supersample": 3, "ray_traced": true, "rays": rays})
    };
    let p = Arc::new(Progress::default());
    let e = with_progress(p.clone(), || call("export.image", input(4), &mut s));
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["ray_traced"], true);
    assert_eq!(e.result["rays"], 4);
    assert_eq!(e.result["supersample"], 1);
    assert_eq!((p.done(), p.total()), (1000, 1000));
    let before = std::fs::read(&path).unwrap();

    let p = Arc::new(Progress::default());
    p.cancel();
    let e = with_progress(p, || call("export.image", input(8), &mut s));
    assert_eq!(e.diagnostics[0].code, "EXPORT006");
    assert_eq!(std::fs::read(&path).unwrap(), before, "the old picture");
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "only it");
    let e = call("export.image", input(5000), &mut s);
    assert_eq!(e.diagnostics[0].code, "EXPORT001");

    let kind = murmel_engine::defaults::Kind::Export;
    s.defaults.set(kind, "ray_traced", json!(true)).unwrap();
    s.defaults.set(kind, "rays", json!(4096)).unwrap();
    let e = call("export.preview", json!({"max_side": 64}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Invariant (ray-traced movies, LQ-10): a ray-traced movie stopped on
/// the way keeps its frames and no movie file (an older one of that name
/// stays), and says so; the same call goes on where it stopped and ends
/// with the whole movie and no frames beside it; any change of the
/// picture starts from the first frame. Breaks when frames of another
/// movie are taken over, when a half-written frame counts as done, or
/// when Stop waits for the end of a frame. The live movie's test keeps no
/// frames.
#[test]
fn a_stopped_ray_traced_movie_goes_on_where_it_stopped() {
    use crate::movie::{Progress, with_progress};
    use std::sync::Arc;
    let dir = std::env::temp_dir().join(format!("murmel-traced-movie-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut s = Session::new(Tokens::builtin().unwrap());
    let mesh = root().join("test-fixtures/box/foehncraft.vtu");
    assert!(call("mesh.open", json!({"path": mesh}), &mut s).ok());
    let path = dir.join("turn.gif");
    let kept = dir.join("turn.gif.frames");
    std::fs::write(&path, "an older movie").unwrap();
    let input = |rays: u32| {
        json!({"motion": "orbit", "path": path, "width": 60, "height": 40, "seconds": 0.5,
               "fps": 10, "legend": false, "axes": false, "ray_traced": true, "rays": rays})
    };
    let run = |rays: u32, stop_after: usize, s: &mut Session| {
        let p = Arc::new(Progress::default());
        let (watched, over) = (
            p.clone(),
            Arc::new(std::sync::atomic::AtomicBool::new(false)),
        );
        let done = over.clone();
        let stopper = std::thread::spawn(move || {
            while !done.load(std::sync::atomic::Ordering::Relaxed) {
                if watched.done() >= stop_after {
                    watched.cancel();
                }
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
        });
        let e = with_progress(p, || call("export.movie", input(rays), s));
        over.store(true, std::sync::atomic::Ordering::Relaxed);
        stopper.join().unwrap();
        e
    };
    let pictures = || {
        let names = std::fs::read_dir(&kept).unwrap();
        names
            .filter(|f| f.as_ref().unwrap().path().extension() == Some("png".as_ref()))
            .count()
    };
    let e = run(64, 2, &mut s);
    assert_eq!(e.diagnostics[0].code, "EXPORT006");
    assert!(
        e.diagnostics[0].message.contains("go on"),
        "{:?}",
        e.diagnostics
    );
    let there = pictures();
    assert!((2..5).contains(&there), "{there} frames");
    assert_eq!(std::fs::read(&path).unwrap(), b"an older movie");

    // Another look: nothing is taken over.
    let e = run(65, 1, &mut s);
    assert_eq!(e.diagnostics[0].code, "EXPORT006");
    let there = pictures();
    assert!((1..5).contains(&there), "{there} frames");

    let e = run(65, usize::MAX, &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["kept"], there);
    assert_eq!(e.result["frames"], 5);
    assert_eq!(e.result["ray_traced"], true);
    assert!(!kept.exists(), "the frames go with the movie done");
    let mut options = gif::DecodeOptions::new();
    options.set_color_output(gif::ColorOutput::RGBA);
    let mut d = options
        .read_info(std::fs::File::open(&path).unwrap())
        .unwrap();
    let mut n = 0;
    while d.read_next_frame().unwrap().is_some() {
        n += 1;
    }
    assert_eq!(n, 5);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Invariant (file types and the recipe; the maintainer's cards of
/// 2026-12-13, "PNG, JPEG, TIFF, WebP" and "Recipe + restore view"):
/// the extension picks the type and each file holds the same picture
/// (TIFF and WebP exactly, JPEG within its loss); a path without a
/// picture extension gets `format`'s added; a transparent JPEG and a JPEG
/// past 16383 px are refused before anything is drawn; every type keeps
/// the recipe with the look and the camera and no folder of the logo;
/// export.restore_view brings the camera back from each and says
/// EXPORT011 for a picture without a recipe. Breaks if a writer swapped
/// channels, dropped alpha of a transparent TIFF, lost the recipe or
/// kept a path; the unit test checks only the carriers.
#[test]
fn export_formats_and_recipe() {
    let dir = std::env::temp_dir().join(format!("murmel-export-formats-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let logo = dir.join("brand").join("logo.svg");
    std::fs::create_dir_all(logo.parent().unwrap()).unwrap();
    std::fs::write(
        &logo,
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect width="10" height="10" fill="#0a0"/></svg>"##,
    )
    .unwrap();
    let mut s = session();
    let channel = root().join("test-fixtures/channel/foehncraft.vtu");
    assert!(call("mesh.open", json!({"path": channel}), &mut s).ok());
    s.viewport = [160.0, 100.0];
    let set = json!({"yaw_deg": 33.0, "pitch_deg": 21.0, "roll_deg": 4.0, "distance": 7.5});
    assert!(call("view.set_camera", set, &mut s).ok());
    let base = json!({"scale": 1, "title": "Ä {file}", "logo": logo, "timestamp": false});
    let export = |name: &str, extra: serde_json::Value, s: &mut Session| {
        let mut v = base.clone();
        for (k, x) in extra.as_object().unwrap() {
            v[k.as_str()] = x.clone();
        }
        v["path"] = json!(dir.join(name));
        call("export.image", v, s)
    };
    let e = export("a.png", json!({}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["format"], "png");
    let (w, h, png) = murmel_render::read_png(&dir.join("a.png")).unwrap();
    assert_eq!((w, h), (160, 100));

    let e = export("a.webp", json!({}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    let webp = image_webp_rgba(&dir.join("a.webp"));
    same_pixels(&webp, &png, "a.webp");

    let e = export("a.tif", json!({}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    let (tw, th, tif) = tiff_rgba(&dir.join("a.tif"));
    assert_eq!((tw, th), (160, 100));
    // An opaque TIFF is RGB: the few pixels the overlays leave at alpha
    // 254 in the PNG read back as 255.
    let opaque: Vec<u8> = png
        .chunks(4)
        .flat_map(|p| [p[0], p[1], p[2], 255])
        .collect();
    same_pixels(&tif, &opaque, "a.tif");

    let e = export(
        "clear",
        json!({"background": "transparent", "format": "tiff", "dpi": 300}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["files"][0], json!(dir.join("clear.tif")));
    let clear_png = export("clear.png", json!({"background": "transparent"}), &mut s);
    assert!(clear_png.ok());
    let (_, _, want) = murmel_render::read_png(&dir.join("clear.png")).unwrap();
    let (_, _, got) = tiff_rgba(&dir.join("clear.tif"));
    same_pixels(&got, &want, "clear.tif");
    assert!(got.chunks(4).any(|p| p[3] == 0));

    let e = export("a.JPG", json!({"jpeg_quality": 95}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    let jpg = image::load_from_memory(&std::fs::read(dir.join("a.JPG")).unwrap())
        .unwrap()
        .to_rgb8();
    assert_eq!(jpg.dimensions(), (160, 100));
    let mean: f64 = jpg
        .as_raw()
        .iter()
        .zip(png.chunks(4).flat_map(|p| [p[0], p[1], p[2]]))
        .map(|(a, b)| (*a as f64 - b as f64).abs())
        .sum::<f64>()
        / jpg.as_raw().len() as f64;
    assert!(mean < 4.0, "mean error {mean}");
    let low = export("low.jpg", json!({"jpeg_quality": 5}), &mut s);
    assert!(low.ok());
    assert!(
        std::fs::metadata(dir.join("low.jpg")).unwrap().len()
            < std::fs::metadata(dir.join("a.JPG")).unwrap().len()
    );

    for (name, extra) in [
        ("t.jpg", json!({"background": "transparent"})),
        ("big.jpg", json!({"width": 16384, "height": 16})),
        ("big.webp", json!({"width": 16, "height": 16384})),
    ] {
        let e = export(name, extra, &mut s);
        assert_eq!(e.diagnostics[0].code, "EXPORT001", "{name}");
        assert!(!dir.join(name).exists(), "{name}");
    }
    // Another extension is kept and the type's added.
    let e = export("a.v2", json!({"format": "webp"}), &mut s);
    assert_eq!(e.result["files"][0], json!(dir.join("a.v2.webp")));

    // Every type keeps the recipe; the logo by its file name only.
    let shown = s.camera.clone();
    for name in ["a.png", "a.webp", "a.tif", "clear.tif", "a.JPG"] {
        let r = crate::picture_file::read_recipe(&dir.join(name)).unwrap();
        assert_eq!(r["camera"]["yaw_deg"], 33.0, "{name}");
        assert_eq!(r["look"]["title"], "Ä {file}", "{name}");
        assert_eq!(r["look"]["logo"], "logo.svg", "{name}");
        assert_eq!(r["mesh"], "foehncraft.vtu", "{name}");
        let text = r.to_string();
        assert!(!text.contains("brand"), "{name}: {text}");
        assert!(!text.contains(&*dir.to_string_lossy()), "{name}");
        assert!(
            call(
                "view.set_camera",
                json!({"yaw_deg": 0.0, "roll_deg": 0.0, "distance": 2.0}),
                &mut s
            )
            .ok()
        );
        let e = call(
            "export.restore_view",
            json!({"path": dir.join(name)}),
            &mut s,
        );
        assert!(e.ok(), "{name}: {:?}", e.diagnostics);
        assert_eq!(s.camera, shown, "{name}");
        assert_eq!(e.result["logo"], "logo.svg");
        assert_eq!(e.result["same_mesh"], true);
        assert!(e.result["look"].get("logo").is_none());
        assert_eq!(e.result["look"]["title"], "Ä {file}");
    }
    let e = export("plain.png", json!({"recipe": false}), &mut s);
    assert!(e.ok());
    let e = call(
        "export.restore_view",
        json!({"path": dir.join("plain.png")}),
        &mut s,
    );
    assert_eq!(e.diagnostics[0].code, "EXPORT011");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Assert two pictures are the same, naming the first pixel that is not
/// (tests; the whole pictures would flood the output).
fn same_pixels(a: &[u8], b: &[u8], what: &str) {
    assert_eq!(a.len(), b.len(), "{what}: sizes");
    if let Some(i) = a.iter().zip(b).position(|(x, y)| x != y) {
        let p = i / 4 * 4;
        let n = a.iter().zip(b).filter(|(x, y)| x != y).count();
        panic!(
            "{what}: {n} bytes differ, first at pixel {}: {:?} != {:?}",
            i / 4,
            &a[p..p + 4],
            &b[p..p + 4]
        );
    }
}

/// The pixels of a WebP (tests).
fn image_webp_rgba(path: &Path) -> Vec<u8> {
    let f = std::io::BufReader::new(std::fs::File::open(path).unwrap());
    let mut d = image_webp::WebPDecoder::new(f).unwrap();
    let mut buf = vec![0; d.output_buffer_size().unwrap()];
    d.read_image(&mut buf).unwrap();
    if d.has_alpha() {
        buf
    } else {
        buf.chunks(3)
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect()
    }
}

/// The size and RGBA pixels of a TIFF (tests).
fn tiff_rgba(path: &Path) -> (u32, u32, Vec<u8>) {
    let f = std::io::BufReader::new(std::fs::File::open(path).unwrap());
    let mut d = tiff::decoder::Decoder::new(f).unwrap();
    let (w, h) = d.dimensions().unwrap();
    let alpha = matches!(d.colortype().unwrap(), tiff::ColorType::RGBA(8));
    let tiff::decoder::DecodingResult::U8(px) = d.read_image().unwrap() else {
        panic!("not 8 bits");
    };
    let px = if alpha {
        px
    } else {
        px.chunks(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect()
    };
    (w, h, px)
}

/// Invariant (preview and copy, the maintainer's cards of 2026-12-13,
/// "Frame guide + thumbnail" and "Both commands"): export.preview gives a
/// picture of the look at most max_side a side with the aspect and the
/// full size of the export, as a PNG that decodes; the same look at full
/// size (the clipboard's copy) is the exported picture pixel for pixel;
/// the theme of the look does not stay. Breaks if the preview framed
/// another view or size than the export, or the copy drew another look;
/// the window test only shows the thumbnail.
#[test]
fn export_preview_and_full_copy() {
    let dir = std::env::temp_dir().join(format!("murmel-export-preview-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut s = session();
    let channel = root().join("test-fixtures/channel/foehncraft.vtu");
    assert!(call("mesh.open", json!({"path": channel}), &mut s).ok());
    s.viewport = [300.0, 200.0];
    let theme = s.theme;
    let look = json!({"scale": 2, "title": "Preview", "background": "solid", "theme": "light"});
    let mut v = look.clone();
    v["max_side"] = json!(100);
    let e = call("export.preview", v, &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(
        (e.result["width"].clone(), e.result["height"].clone()),
        (json!(100), json!(67))
    );
    assert_eq!(e.result["picture"], json!({"width": 600, "height": 400}));
    use base64::Engine;
    let png = base64::engine::general_purpose::STANDARD
        .decode(e.result["png_base64"].as_str().unwrap())
        .unwrap();
    let thumb = dir.join("thumb.png");
    std::fs::write(&thumb, png).unwrap();
    assert_eq!(murmel_render::read_png(&thumb).unwrap().0, 100);
    assert_eq!(s.theme, theme);
    let mut v = look.clone();
    v["max_side"] = json!(8);
    assert_eq!(
        call("export.preview", v, &mut s).diagnostics[0].code,
        "EXPORT001"
    );

    let (x, _) = crate::export::look_of_input(look.clone(), &s).unwrap();
    let full = crate::export::picture_of(&x, &mut s, murmel_render::MAX_SIDE).unwrap();
    assert_eq!((full.width, full.height), (600, 400));
    let mut v = look.clone();
    v["path"] = json!(dir.join("full.png"));
    v["timestamp"] = json!(false);
    assert!(call("export.image", v, &mut s).ok());
    let (_, _, want) = murmel_render::read_png(&dir.join("full.png")).unwrap();
    same_pixels(&full.rgba, &want, "copy");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Invariant: the porous tools work without a mesh and in order: a new
/// structure shows and frames the view; a change the file's check
/// refuses fails with PORO001 and changes nothing; save writes a file
/// porous.open reads back as the same structure; the exact surface
/// writes an STL, opens it as the mesh (no mesh was open) and hides the
/// preview; close ends it, after which a change says PORO002. A tool
/// that skipped KoflCraft's check, or a save that lost a field, fails
/// here; the engine's tests do not go through the registry, the file or
/// mesh.open.
#[test]
fn porous_tools_go_from_new_to_exact_surface() {
    let dir = std::env::temp_dir().join(format!("murmel-porous-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut s = session();
    let e = call("porous.status", json!({}), &mut s);
    assert_eq!(e.result["porous"]["open"], false);
    let e = call("porous.new", json!({"family": "tpms"}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["porous"]["generator"]["type"], "gyroid");
    assert_eq!(
        e.result["porous"]["bounds"]["max"],
        json!([10.0, 10.0, 10.0])
    );
    let e = call("porous.set", json!({"wall": 4.0}), &mut s);
    assert_eq!(e.diagnostics[0].code, "PORO001");
    assert!(e.diagnostics[0].message.contains("wall"));
    let e = call(
        "porous.set",
        json!({"type": "schwarz_d", "form": "network", "level": 0.3, "cells": [1, 1, 1]}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["porous"]["changed"], true);
    let file = dir.join("lattice.toml");
    let e = call("porous.save", json!({"path": file}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    let saved = s.porous.as_ref().unwrap().structure.clone();
    let e = call("porous.open", json!({"path": file}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(s.porous.as_ref().unwrap().structure, saved);
    s.porous.as_mut().unwrap().cells = [1, 1, 1];
    let stl = dir.join("lattice.stl");
    let e = call(
        "porous.surface",
        json!({"path": stl, "resolution": 12}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["shown_by"], "mesh.open");
    assert_eq!(e.result["report"]["closed"], true);
    assert!(s.mesh.is_some());
    assert_eq!(e.result["porous"]["shown"], false);
    let e = call("porous.close", json!({}), &mut s);
    assert!(e.ok());
    let e = call("porous.set", json!({"shown": true}), &mut s);
    assert_eq!(e.diagnostics[0].code, "PORO002");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Invariant: porous.grade reaches the file and back: what is given
/// replaces, null takes away, what is left out stays; porous.status says
/// what came of it with places, and which names a formula may use; a wall
/// that fills its cell is a problem it names, not a refusal; a name
/// nobody has is refused; the saved file is version 1.2 and opens as the
/// same structure; the exact surface has the graded walls in it. The
/// engine's tests call no tool, so a field the tool drops or a schema
/// that refuses what the panel sends shows only here.
#[test]
fn a_grading_goes_through_the_tools_and_the_file() {
    let dir = std::env::temp_dir().join(format!("murmel-graded-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut s = session();
    let ok = |tool: &str, input: serde_json::Value, s: &mut Session| {
        let e = call(tool, input, s);
        assert!(e.ok(), "{tool}: {:?}", e.diagnostics);
        e.result
    };
    let e = call("porous.grade", json!({}), &mut s);
    assert_eq!(e.diagnostics[0].code, "PORO002");
    ok("porous.new", json!({"family": "tpms"}), &mut s);
    let r = ok(
        "porous.grade",
        json!({
            "thickness": {"z": {"kind": "smooth", "over": [0, 10], "from": 1, "to": 1.6}},
            "datums": [{"name": "Spot 1", "point": [5, 5, 0]}],
        }),
        &mut s,
    );
    let p = &r["porous"];
    assert_eq!(p["grade"]["thickness"]["z"]["to"], 1.6);
    let names = p["names"].as_array().unwrap();
    assert!(names.contains(&json!("d_spot_1")), "{names:?}");
    assert_eq!(p["extent"]["z"], json!([0.0, 10.0]));
    assert!(p["graded"]["thickness"]["max"]["value"].as_f64().unwrap() > 0.6);
    assert_eq!(p["graded"]["problems"], json!([]));

    // Another quantity leaves the walls; its formula reads the datum.
    let r = ok(
        "porous.grade",
        json!({"cell": {"x": {"kind": "table", "points": [[0, 1], [10, 0.7]]}}}),
        &mut s,
    );
    assert_eq!(r["porous"]["grade"]["thickness"]["z"]["to"], 1.6);
    let small = r["porous"]["graded"]["cell_x"]["min"]["value"].as_f64();
    assert!(small.is_some_and(|v| (3.4..3.8).contains(&v)), "{small:?}");
    let e = call(
        "porous.grade",
        json!({"thickness": {"formula": "1 + d_spot"}}),
        &mut s,
    );
    assert_eq!(e.diagnostics[0].code, "PORO001");
    assert!(e.diagnostics[0].message.contains("d_spot"));
    let r = ok(
        "porous.grade",
        json!({"thickness": {"formula": "1 + 9 * exp(-d_spot_1)"}}),
        &mut s,
    );
    let problems = r["porous"]["graded"]["problems"].as_array().unwrap();
    assert!(!problems.is_empty(), "a wall of ten times its size");
    ok(
        "porous.grade",
        json!({"thickness": {"formula": "1 + 0.5 * exp(-d_spot_1)"}}),
        &mut s,
    );

    let file = dir.join("graded.toml");
    ok("porous.save", json!({"path": file}), &mut s);
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains("format_version = \"1.2\""), "{text}");
    let saved = s.porous.as_ref().unwrap().structure.clone();
    ok("porous.open", json!({"path": file}), &mut s);
    assert_eq!(s.porous.as_ref().unwrap().structure, saved);
    let r = ok(
        "porous.surface",
        json!({"path": dir.join("graded.stl"), "resolution": 12}),
        &mut s,
    );
    assert_eq!(r["report"]["closed"], true, "{}", r["report"]);

    let r = ok(
        "porous.grade",
        json!({"thickness": null, "cell": null, "datums": []}),
        &mut s,
    );
    assert_eq!(r["porous"]["grade"], serde_json::Value::Null);
    assert_eq!(r["porous"]["graded"], serde_json::Value::Null);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Invariant: a structure goes into the housing open in the view and
/// out again. Its two openings are the ports, the housing turns
/// see-through, and its surface is hidden while the solid, which has it
/// in it, is drawn; a port that feeds one passage gets a seal; the saved
/// file names the housing from its own folder, so it opens again there;
/// a file whose housing is gone still opens and says what is missing;
/// the exact solid is closed, in one piece and joins the ports. Before,
/// the housing was drawn twice, a structure saved elsewhere lost its
/// housing, and nothing in the engine's tests goes through files and the
/// other tools.
#[test]
fn a_structure_goes_into_the_open_housing_and_out() {
    use serde_json::Value as V;
    let dir = std::env::temp_dir().join(format!("murmel-housed-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("cases")).unwrap();
    let can = dir.join("can.stl");
    std::fs::copy(root().join("test-fixtures/porous/can.stl"), &can).unwrap();
    let mut s = session();
    let ok = |tool: &str, input: V, s: &mut Session| {
        let e = call(tool, input, s);
        assert!(e.ok(), "{tool}: {:?}", e.diagnostics);
        e.result
    };
    ok("porous.new", json!({"family": "tpms"}), &mut s);
    let e = call("porous.house", json!({}), &mut s);
    assert_eq!(e.diagnostics[0].code, "PORO005");
    let e = call("porous.set", json!({"join": {"fillet": 0.2}}), &mut s);
    assert_eq!(e.diagnostics[0].code, "PORO001");
    ok("mesh.open", json!({"path": can}), &mut s);
    ok("porous.set", json!({"cell": 8.0, "wall": 1.0}), &mut s);
    let r = ok("porous.house", json!({}), &mut s);
    let h = &r["porous"]["housing"];
    assert_eq!(h["kind"], "solid");
    assert_eq!(h["problem"], V::Null);
    assert_eq!(h["port"][0]["name"], "inlet");
    assert_eq!(h["port"][1]["name"], "outlet");
    assert_eq!(
        s.display.geometry.look,
        murmel_engine::extract::MeshLook::SeeThrough
    );
    // The usual join follows the wall, one set by hand stays.
    let join = r["porous"]["join"].clone();
    let r = ok("porous.set", json!({"wall": 0.8}), &mut s);
    assert_ne!(r["porous"]["join"], join);
    ok("porous.set", json!({"join": {"fillet": 0.33}}), &mut s);
    let r = ok("porous.set", json!({"wall": 1.0}), &mut s);
    assert_eq!(r["porous"]["join"]["fillet"], 0.33);
    ok("porous.set", json!({"show": "solid"}), &mut s);
    assert!(!s.display.geometry.shown);
    let r = ok(
        "porous.set",
        json!({"show": "structure", "port": {"name": "inlet", "passage": "a", "clear": 3.0}}),
        &mut s,
    );
    assert!(s.display.geometry.shown);
    assert_eq!(r["porous"]["housing"]["port"][0]["seal"], 2.0);
    let file = dir.join("cases/housed.toml");
    ok("porous.save", json!({"path": file}), &mut s);
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains("file = \"../can.stl\""), "{text}");
    let r = ok("porous.open", json!({"path": file}), &mut s);
    assert_eq!(r["porous"]["housing"]["problem"], V::Null);
    assert!(s.porous.as_ref().unwrap().housing.is_some());
    ok(
        "porous.set",
        json!({"port": {"name": "inlet", "passage": "both"}}),
        &mut s,
    );
    let stl = dir.join("solid.stl");
    let r = ok(
        "porous.surface",
        json!({"path": stl, "resolution": 20}),
        &mut s,
    );
    assert_eq!(r["shown_by"], "geometry.add");
    let report = &r["report"];
    assert_eq!(report["closed"], true, "{report}");
    assert_eq!(report["solid_parts"], 1, "{report}");
    let joins_both = |p: &V| p["ports"].as_array().is_some_and(|p| p.len() == 2);
    let passages = report["fluid"].as_array().unwrap();
    assert!(passages.iter().any(joins_both), "{report}");
    let r = ok("porous.unhouse", json!({}), &mut s);
    assert_eq!(r["porous"]["housing"], V::Null);
    assert_eq!(r["porous"]["join"], V::Null);
    // Without its housing's file the plain cells show, and why.
    std::fs::remove_file(&can).unwrap();
    let r = ok("porous.open", json!({"path": file}), &mut s);
    let problem = r["porous"]["housing"]["problem"].as_str().unwrap();
    assert!(problem.contains("can.stl"), "{problem}");
    assert_eq!(r["porous"]["bounds"]["max"][0], 16.0);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Invariant: the render settings go through their tools as the panel
/// sends them: render.set changes the light and refuses an unknown
/// environment or an exposure out of range (LOOK001) without changing
/// anything; render.material sets every surface's material from a
/// preset, an item's own material on top, and a reset puts the item
/// back on the global one; a 16th item material is refused (LOOK002);
/// both are undo steps; and a saved session brings the look and the
/// item materials back. A tool that skipped its check, an undo that
/// lost the look, or a session file that dropped it fails here.
#[test]
fn render_settings_set_undo_and_come_back_from_a_session() {
    use murmel_engine::display::Item;
    use murmel_engine::look::{Environment, Preset};
    let dir = std::env::temp_dir().join(format!("murmel-look-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut s = session();
    let path = root().join("test-fixtures/vtkhdf/channel_fields.vtkhdf");
    assert!(call("mesh.open", json!({ "path": path }), &mut s).ok());
    let e = call("render.status", json!({}), &mut s);
    assert_eq!(e.result["environment"], "head_light");
    assert_eq!(e.result["physical"], false);

    let e = call(
        "render.set",
        json!({"environment": "studio", "exposure": 0.5}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(s.look.environment, Environment::Studio);
    assert_eq!(e.result["physical"], true);
    for bad in [json!({"environment": "moon"}), json!({"exposure": 9.0})] {
        let e = call("render.set", bad, &mut s);
        assert_eq!(e.diagnostics[0].code, "LOOK001");
    }
    assert_eq!(s.look.exposure, 0.5, "a refused change changes nothing");

    let e = call("render.material", json!({"preset": "chrome"}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["material"]["preset"], "chrome");
    assert!(call("slice.set", json!({"axis": "z"}), &mut s).ok());
    let e = call(
        "render.material",
        json!({"item": "slice:1", "preset": "gold", "roughness": 0.4}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["items"]["slice:1"]["roughness"], json!(0.4f32));
    assert_eq!(
        e.result["items"]["slice:1"]["preset"],
        serde_json::Value::Null
    );
    let e = call(
        "render.material",
        json!({"item": "slice:1", "color": "#zz0000"}),
        &mut s,
    );
    assert_eq!(e.diagnostics[0].code, "LOOK001");

    // Undo takes back the item's material, then the global one.
    assert!(call("journal.undo", json!({}), &mut s).ok());
    assert!(!s.display.materials.contains_key(&Item::Slice(0)));
    let e = call(
        "render.material",
        json!({"item": "slice:1", "preset": "copper"}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);

    let file = dir.join("look.murmel");
    assert!(call("session.save", json!({"path": file}), &mut s).ok());
    let mut t = session();
    let e = call("session.load", json!({"path": file}), &mut t);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(t.look, s.look, "the look comes back");
    assert_eq!(t.display.materials, s.display.materials);
    assert_eq!(
        t.display.materials[&Item::Slice(0)].preset(),
        Some(Preset::Copper)
    );

    let e = call(
        "render.material",
        json!({"item": "slice:1", "reset": true}),
        &mut s,
    );
    assert!(e.ok());
    assert!(s.display.materials.is_empty());
    for g in 0..15 {
        s.display
            .materials
            .insert(Item::Geometry(100 + g), s.look.material);
    }
    let e = call(
        "render.material",
        json!({"item": "slice:1", "preset": "steel"}),
        &mut s,
    );
    assert_eq!(e.diagnostics[0].code, "LOOK002");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Invariant: render.set switches smooth shading and sets the angle
/// from which an edge stays sharp, refuses an angle past 180 degrees
/// (LOOK001) without changing anything, and undo and a session file
/// keep both. A field the tool or the session format drops fails here;
/// the render test sets the look directly.
#[test]
fn render_set_switches_smooth_shading() {
    let dir = std::env::temp_dir().join(format!("murmel-smooth-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut s = session();
    assert!(s.look.smooth, "on unless switched off");
    let e = call(
        "render.set",
        json!({"smooth": false, "crease_deg": 45.0}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["smooth"], false);
    assert_eq!(e.result["crease_deg"], json!(45.0));
    let e = call("render.set", json!({"crease_deg": 200.0}), &mut s);
    assert_eq!(e.diagnostics[0].code, "LOOK001");
    assert_eq!(s.look.crease_deg, 45.0, "a refused change changes nothing");
    let file = dir.join("smooth.murmel");
    assert!(call("session.save", json!({"path": file}), &mut s).ok());
    let mut t = session();
    assert!(call("session.load", json!({"path": file}), &mut t).ok());
    assert_eq!(t.look, s.look);
    assert!(call("journal.undo", json!({}), &mut s).ok());
    assert!(s.look.smooth, "undo takes it back");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Invariant: render.set shows the floor, moves it and sets the up
/// direction, render.material gives the floor its own material, a
/// wrong direction is refused (LOOK001) without changing anything, and
/// undo and a session file keep it all. A field the tools or the
/// session format drop fails here; the render test sets the look
/// directly.
#[test]
fn render_set_shows_the_floor() {
    use murmel_engine::look::{Preset, UpAxis};
    let dir = std::env::temp_dir().join(format!("murmel-floor-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut s = session();
    assert!(!s.look.floor.shown, "off unless switched on");
    let e = call(
        "render.set",
        json!({"floor": true, "floor_height": -2.5, "up": "-y"}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["floor"]["shown"], true);
    assert_eq!(e.result["floor"]["height"], json!(-2.5));
    assert_eq!(e.result["up"], "-y");
    let e = call("render.set", json!({"up": "north", "floor": false}), &mut s);
    assert_eq!(e.diagnostics[0].code, "LOOK001");
    assert!(s.look.floor.shown, "a refused change changes nothing");
    let e = call(
        "render.material",
        json!({"item": "floor", "preset": "steel"}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["floor"]["material"]["preset"], "steel");
    assert_eq!(e.result["material"]["preset"], "matte");
    let file = dir.join("floor.murmel");
    assert!(call("session.save", json!({"path": file}), &mut s).ok());
    let mut t = session();
    assert!(call("session.load", json!({"path": file}), &mut t).ok());
    assert_eq!(t.look, s.look);
    assert_eq!(t.look.up, UpAxis::MinusY);
    assert!(call("journal.undo", json!({}), &mut s).ok());
    assert_ne!(
        s.look.floor.material.preset(),
        Some(Preset::Steel),
        "undo takes it back"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// Invariant: render.set moves the sun and turns the shadows, the
/// ground and the occlusion as the panel sends them, refuses an
/// elevation or occlusion out of range (LOOK001) without changing
/// anything, render.status reports them, undo takes them back and a
/// session file keeps them. A field the tool drops, or a
/// session that loses the shadows, fails here; the render tests set
/// the look directly.
#[test]
fn render_set_moves_the_sun_and_its_shadows() {
    let dir = std::env::temp_dir().join(format!("murmel-sun-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut s = session();
    let e = call(
        "render.set",
        json!({"environment": "outdoor", "azimuth": 120.0, "elevation": 60.0, "ground": false, "occlusion": 0.25}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["shadows"]["azimuth"], json!(120.0));
    assert_eq!(e.result["shadows"]["ground"], false);
    for bad in [json!({"elevation": 2.0}), json!({"occlusion": 1.5})] {
        let e = call("render.set", bad, &mut s);
        assert_eq!(e.diagnostics[0].code, "LOOK001");
    }
    assert_eq!(s.look.shadows.elevation, 60.0);
    assert!(call("render.set", json!({"sun": false}), &mut s).ok());
    assert!(!s.look.shadows.sun);
    assert!(call("journal.undo", json!({}), &mut s).ok());
    assert!(s.look.shadows.sun, "undo brings the sun's shadows back");
    let file = dir.join("sun.murmel");
    assert!(call("session.save", json!({"path": file}), &mut s).ok());
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains("\"1.60\""), "the session format of today");
    let mut t = session();
    assert!(call("session.load", json!({"path": file}), &mut t).ok());
    assert_eq!(t.look.shadows, s.look.shadows);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Invariant (scenery, the maintainer's card of 2026-12-22): a geometry
/// added as scenery is drawn and saved, but a click goes through it, a
/// clip plane does not cut it and Fit leaves it out; geometry.set makes
/// it a geometry again; the case's geometry cannot become scenery
/// (GEOM004). Breaks if picking or the clip planes take scenery for a
/// geometry, or the session loses the flag; the test of added geometries
/// has no scenery.
#[test]
fn geometry_scenery_is_drawn_but_not_picked_or_cut() {
    use murmel_engine::Item;
    let dir = scratch("geometry-scenery");
    let mesh = channel_case(&dir);
    let stl = dir.join("cylinder.stl");
    std::fs::copy(root().join("test-fixtures/stl/cylinder.stl"), &stl).unwrap();
    let mut s = session();
    assert!(call("mesh.open", json!({ "path": mesh }), &mut s).ok());
    let e = call(
        "geometry.add",
        json!({"path": stl, "scenery": true}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["added"]["scenery"], true);
    let drawn = |s: &murmel_engine::Session| -> u32 {
        let surface = &s.mesh.as_ref().unwrap().surface;
        surface
            .item_faces
            .iter()
            .filter(|(i, _)| *i == Item::Geometry(0))
            .map(|(_, r)| r.end - r.start)
            .sum()
    };
    let whole = drawn(&s);
    assert!(whole > 0);
    // Fit of everything does not look at it.
    assert!(call("view.fit", json!({}), &mut s).ok());
    let fitted = s.camera.distance;
    assert!(call("geometry.remove", json!({"geometry": "geometry:1"}), &mut s).ok());
    assert!(call("view.fit", json!({}), &mut s).ok());
    assert_eq!(s.camera.distance, fitted);
    let e = call(
        "geometry.add",
        json!({"path": stl, "scenery": true}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    // A click goes through it.
    assert!(call("geometry.set", json!({"shown": false}), &mut s).ok());
    assert!(call("view.fit", json!({"item": "geometry:1"}), &mut s).ok());
    let e = call("select.pick", json!({"ndc": [0.0, 0.0]}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_ne!(e.result["picked"], "geometry:1");
    // A clip plane leaves it whole.
    assert!(call("clip.set", json!({"new": true, "axis": "y"}), &mut s).ok());
    assert_eq!(drawn(&s), whole);
    // Saved and read again.
    let file = dir.join("with-scenery.murmel");
    assert!(call("session.save", json!({"path": file}), &mut s).ok());
    let mut t = session();
    let e = call("session.load", json!({"path": file}), &mut t);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert!(t.display.added[0].scenery);
    // A geometry again: cut and clicked.
    let e = call(
        "geometry.set",
        json!({"geometry": "geometry:1", "scenery": false}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert!(drawn(&s) < whole);
    assert!(call("clip.clear", json!({}), &mut s).ok());
    let e = call("select.pick", json!({"ndc": [0.0, 0.0]}), &mut s);
    assert_eq!(e.result["picked"], "geometry:1");
    let e = call(
        "geometry.set",
        json!({"geometry": "case", "scenery": true}),
        &mut s,
    );
    assert_eq!(e.diagnostics[0].code, "GEOM004");
}

/// Invariant (STEP geometry and scenery, the maintainer's cards of
/// 2026-12-22): geometry.add reads a STEP file, its factor is set, saved
/// and loaded; a broken STEP file is GEOM005 and a factor of zero GEOM007
/// with nothing changed. Breaks if the STEP path, the codes or the
/// session's scale is lost; the engine test calls no tool.
#[test]
fn geometry_add_reads_step_and_keeps_its_scale() {
    let dir = scratch("geometry-step");
    let mesh = channel_case(&dir);
    let step = dir.join("elbow.step");
    std::fs::copy(root().join("test-fixtures/step/elbow.step"), &step).unwrap();
    let broken = dir.join("broken.step");
    std::fs::write(&broken, "ISO-10303-21;\nnot a model\n").unwrap();
    let mut s = session();
    assert!(call("mesh.open", json!({ "path": mesh }), &mut s).ok());
    let e = call("geometry.add", json!({ "path": broken }), &mut s);
    assert_eq!(e.diagnostics[0].code, "GEOM005");
    let e = call("geometry.add", json!({"path": step, "scale": 0.0}), &mut s);
    assert_eq!(e.diagnostics[0].code, "GEOM007");
    assert!(s.display.added.is_empty());
    let e = call(
        "geometry.add",
        json!({"path": step, "scenery": true, "scale": 1000.0}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["warnings"], json!([]));
    assert_eq!(e.result["added"]["scale"], 1000.0);
    let width = |s: &murmel_engine::Session| {
        let b = s.display.added[0].shape.as_ref().unwrap().0.bounds;
        b.max[0] - b.min[0]
    };
    let millimetres = width(&s);
    let file = dir.join("with-step.murmel");
    assert!(call("session.save", json!({"path": file}), &mut s).ok());
    let mut t = session();
    let e = call("session.load", json!({"path": file}), &mut t);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(t.display.added[0].scale, 1000.0);
    assert!((width(&t) - millimetres).abs() < 1e-9 * millimetres);
    let e = call(
        "geometry.set",
        json!({"geometry": "geometry:1", "scale": 1.0}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert!((width(&s) * 1000.0 - millimetres).abs() < 1e-9 * millimetres);
}

/// Invariant: SPH particles need no mesh. particles.open shows them
/// coloured by speed and frames them; particles.set filters, slices and
/// colours them, one undo step each, and refuses what the file or the
/// ranges do not allow without a change; a session file brings them back
/// without a mesh; particles.clear removes them. Breaks if a tool of the
/// particles asked for a mesh or if a refused input left half its change.
#[test]
fn particle_tools_need_no_mesh() {
    let dir = std::env::temp_dir().join(format!("murmel-sph-tools-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    crate::bench::make_particles(2000, 1, &dir).unwrap();
    let path = dir.join("sph/particles_000000.vtkhdf");
    let mut s = session();
    let e = call("particles.set", json!({"scale": 2.0}), &mut s);
    assert_eq!(e.diagnostics[0].code, "SPH001");
    let before = s.camera.clone();
    let e = call("particles.open", json!({ "path": path }), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    let p = &e.result["particles"];
    assert_eq!(p["color"]["name"], "velocity");
    let (count, fluid) = (p["count"].as_u64(), p["drawn"].as_u64());
    assert!(fluid < count, "the walls are hidden at first");
    assert_ne!(s.camera, before, "framed");
    let steps = s.journal.undo.len();
    let e = call("particles.set", json!({"show": "all"}), &mut s);
    assert_eq!(e.result["particles"]["drawn"].as_u64(), count);
    let e = call("particles.set", json!({"slab": {"axis": "y"}}), &mut s);
    assert!(e.result["particles"]["drawn"].as_u64() < fluid);
    assert_eq!(s.journal.undo.len(), steps + 2);
    let view = s.particles.as_ref().unwrap().view().clone();
    for bad in [
        json!({"color": "nope", "scale": 2.0}),
        json!({"scale": 0.0}),
        json!({"slab": {"thickness": -1.0}}),
        json!({"slab": {"normal": [0.0, 0.0, 0.0]}}),
        json!({"map": "nope", "show": "wall"}),
        json!({"min": 3.0, "max": 1.0}),
    ] {
        let e = call("particles.set", bad.clone(), &mut s);
        assert!(!e.ok(), "{bad}");
        assert_eq!(*s.particles.as_ref().unwrap().view(), view, "{bad}");
    }
    assert!(call("journal.undo", json!({}), &mut s).ok());
    assert!(s.particles.as_ref().unwrap().view().slab.is_none());
    assert!(call("journal.redo", json!({}), &mut s).ok());
    assert_eq!(*s.particles.as_ref().unwrap().view(), view);
    let bars = murmel_engine::Legend::own_bars(&s);
    assert_eq!(bars.len(), 1, "a colour bar without a mesh");
    let file = dir.join("splash.murmel");
    assert!(call("session.save", json!({ "path": file }), &mut s).ok());
    assert!(call("particles.clear", json!({}), &mut s).ok());
    assert!(s.particles.is_none());
    let e = call("session.load", json!({ "path": file }), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    let back = s.particles.as_ref().unwrap().view();
    assert_eq!((back.slab, back.show), (view.slab, view.show));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Invariant: a series of an SPH run (particles and no mesh) opens,
/// steps with the settings and the camera kept, and becomes a movie; in
/// the series of a coupled run a step without particles draws none and
/// the next one with them has the settings again. Breaks if a step asked
/// for a mesh, reset the look, or left the last step's particles
/// standing.
#[test]
fn particle_series_and_movie() {
    let dir = std::env::temp_dir().join(format!("murmel-sph-series-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    crate::bench::make_particles(1000, 3, &dir).unwrap();
    let mut s = session();
    let e = call("series.open", json!({ "path": dir }), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert!(s.mesh.is_none());
    let set = json!({"color": "pressure", "scale": 1.5});
    assert!(call("particles.set", set, &mut s).ok());
    let camera = s.camera.clone();
    let e = call("series.go", json!({"step": 40}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    let p = s.particles.as_ref().unwrap();
    assert_eq!((p.file.step, p.view().scale), (Some(40), 1.5));
    assert_eq!(p.view().color.as_ref().unwrap().name, "pressure");
    assert_eq!(s.camera, camera);
    let e = call(
        "export.movie",
        json!({"path": dir.join("movie"), "motion": "series", "hold": 0.25, "fps": 12, "width": 64, "height": 48}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["frames"], 9);
    // A coupled run: the mesh at both steps, particles at the second.
    let mesh = root().join("test-fixtures/vtkhdf/channel_fields.vtkhdf");
    for step in [0, 20] {
        std::fs::copy(&mesh, dir.join(format!("fields_{step:06}.vtkhdf"))).unwrap();
    }
    let m = json!({"format": "foehncraft.series", "format_version": 1, "entries": [
        {"step": 0, "time": 0.0, "files": {"fields": "fields_000000.vtkhdf"}},
        {"step": 20, "time": 0.02, "files": {"fields": "fields_000020.vtkhdf",
            "particles": "sph/particles_000020.vtkhdf"}}]});
    std::fs::write(dir.join("series.json"), m.to_string()).unwrap();
    let mut s = session();
    let e = call("series.open", json!({"path": dir, "step": 20}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    let set = json!({"color": "pressure", "scale": 1.5});
    assert!(call("particles.set", set, &mut s).ok());
    assert!(call("series.go", json!({"step": 0}), &mut s).ok());
    assert_eq!(s.particles.as_ref().unwrap().drawn_count(), 0);
    // A filter changed meanwhile does not bring the old step's back.
    assert!(call("particles.set", json!({"show": "all"}), &mut s).ok());
    assert_eq!(s.particles.as_ref().unwrap().drawn_count(), 0);
    assert!(call("series.go", json!({"step": 20}), &mut s).ok());
    let p = s.particles.as_ref().unwrap();
    assert!(p.drawn_count() > 0);
    assert_eq!(p.view().scale, 1.5);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Invariant (the maintainer's card of 2026-12-22): a built-in key added
/// after shortcuts were saved joins the saved list, unless another
/// command has it; a built-in key you took away stays away. The first
/// file is the shape of the maintainer's own, saved before R zoomed home
/// (no `[keys_defaults]`), where R never arrived. Breaks if a saved list
/// hides a new key again, or a removed key comes back at the next start.
#[test]
fn new_built_in_keys_join_saved_shortcuts() {
    use crate::commands::{adopt_new_keys, with_keys};
    let dir = scratch("new-default-keys");
    std::fs::write(
        dir.join("settings.toml"),
        "format = \"murmelcraft-settings\"\n[keys]\n\
         \"view.fit\" = [\"F\", \"SpaceMouse1\"]\n\
         \"view.standard:home\" = [\"Home\", \"SpaceMouse2\"]\n",
    )
    .unwrap();
    let load = |dir: &std::path::Path| {
        let (mut st, _, problems) = murmel_engine::settings::load(dir, false);
        assert!(problems.is_empty(), "{problems:?}");
        adopt_new_keys(&mut st.keys, &st.keys_defaults);
        st.keys
    };
    let keys_of = |map: &murmel_engine::keys::KeyMap, id: &str| {
        with_keys(map)
            .into_iter()
            .find(|c| c.id == id)
            .map(|c| c.keys)
            .unwrap()
    };
    let keys = load(&dir);
    assert_eq!(
        keys_of(&keys, "view.standard:home"),
        ["Home", "SpaceMouse2", "R"]
    );
    // SpaceMouse1 was moved to Fit on purpose: it stays there.
    assert_eq!(keys_of(&keys, "view.fit"), ["F", "SpaceMouse1"]);
    // Take R away again in the window: it stays away.
    let mut s = session();
    s.config_dir = Some(dir.clone());
    s.keys = keys;
    let e = call(
        "settings.set_keys",
        json!({"command": "view.standard:home", "keys": ["Home"]}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(keys_of(&load(&dir), "view.standard:home"), ["Home"]);
    // A key another command has is left with it.
    let mut taken: murmel_engine::keys::KeyMap = Default::default();
    taken.insert("view.standard:home".into(), vec!["Home".into()]);
    taken.insert("view.fit".into(), vec!["R".into()]);
    adopt_new_keys(&mut taken, &Default::default());
    assert_eq!(keys_of(&taken, "view.standard:home"), ["Home"]);
}

/// Invariant: the fluid shows as the liquid's surface with its volume,
/// the walls stay spheres; a section takes the side the view looks from
/// away unless told, keeps its place when only the cut changes, and has a
/// colour bar; both survive undo and a session file; a two-dimensional
/// run is refused (SPH004) and changes nothing. Breaks if a setting is
/// not passed on or a refused one stays; the engine's and the mesh
/// crate's tests call no tool.
#[test]
fn particle_surface_and_section() {
    let dir = std::env::temp_dir().join(format!("murmel-sph-surface-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    crate::bench::make_particles(4000, 1, &dir).unwrap();
    let path = dir.join("sph/particles_000000.vtkhdf");
    let mut s = session();
    assert!(call("particles.open", json!({ "path": path }), &mut s).ok());
    let fluid = s.particles.as_ref().unwrap().drawn_count();
    let e = call(
        "particles.set",
        json!({"form": "surface", "show": "all"}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    let p = &e.result["particles"];
    let walls = p["count"].as_u64().unwrap() - fluid as u64;
    assert_eq!(p["drawn"].as_u64(), Some(walls), "the walls stay spheres");
    let want = fluid as f64 * p["spacing"].as_f64().unwrap().powi(3);
    let volume = p["liquid"]["volume"].as_f64().unwrap();
    assert!((volume / want - 1.0).abs() < 1e-3, "{volume} of {want}");
    let drawn = p["liquid"]["volume_drawn"].as_f64().unwrap();
    assert!((drawn / want - 1.0).abs() < 0.02, "{drawn} of {want}");
    assert!(p["liquid"]["pieces"].as_u64().unwrap() >= 1);
    let e = call("particles.set", json!({"thin": true}), &mut s);
    assert_eq!(e.result["particles"]["thin"], true);
    // The liquid in a material of its own: a clear one, its own values
    // over the preset's, one undo step each, kept in the session below.
    let material = |v: serde_json::Value, s: &mut Session| {
        let e = call("render.material", v, s);
        assert!(e.ok(), "{:?}", e.diagnostics);
        e.result["items"]["particles"].clone()
    };
    let oil = json!({"item": "particles", "preset": "oil"});
    assert!((material(oil, &mut s)["refraction"].as_f64().unwrap() - 1.47).abs() < 1e-6);
    let own = json!({"item": "particles", "refraction": 1.4, "tint_depth": 0.02});
    assert!((material(own, &mut s)["tint_depth"].as_f64().unwrap() - 0.02).abs() < 1e-6);
    let bad = json!({"item": "particles", "refraction": 0.5});
    assert!(!call("render.material", bad, &mut s).ok());
    assert!(call("journal.undo", json!({}), &mut s).ok());
    let made = |s: &Session| s.particles.as_ref().unwrap().view().material;
    let oil = murmel_engine::look::Preset::Oil.material();
    assert_eq!(made(&s), Some(oil), "undone to the preset");
    assert!(!s.clear_bodies(), "the head light bends nothing");
    let e = call("particles.set", json!({"fluid": 0}), &mut s);
    assert_eq!(e.diagnostics[0].code, "SPH002", "the file has one fluid");
    s.camera.set_standard(murmel_engine::StandardView::ISO);
    let e = call("particles.set", json!({"section": {"axis": "y"}}), &mut s);
    let section = e.result["particles"]["section"].clone();
    let eye = s.camera.eye();
    let front = if eye[1] > s.camera.target[1] {
        "above"
    } else {
        "below"
    };
    assert_eq!(section["cut"], front);
    let e = call("particles.set", json!({"section": {"cut": "none"}}), &mut s);
    assert_eq!(e.result["particles"]["section"]["at"], section["at"]);
    let hide = json!({"show": "fluid", "form": "spheres", "detail": 1});
    assert!(call("particles.set", hide, &mut s).ok());
    assert!(call("journal.undo", json!({}), &mut s).ok());
    let view = s.particles.as_ref().unwrap().view().clone();
    assert_eq!((view.form.key(), view.detail), ("surface", 2));
    assert_eq!(murmel_engine::Legend::own_bars(&s).len(), 1);
    let file = dir.join("splash.murmel");
    assert!(call("session.save", json!({ "path": file }), &mut s).ok());
    assert!(call("particles.clear", json!({}), &mut s).ok());
    assert!(call("session.load", json!({ "path": file }), &mut s).ok());
    let back = s.particles.as_ref().unwrap();
    assert_eq!(
        (back.view().section, back.view().form, back.view().thin),
        (view.section, view.form, true)
    );
    assert!(back.liquid().is_some());
    assert_eq!(back.view().material, Some(oil));
    for bad in [
        json!({"detail": 3}),
        json!({"section": {"normal": [0, 0, 0]}}),
    ] {
        assert_eq!(
            call("particles.set", bad, &mut s).diagnostics[0].code,
            "SPH003"
        );
    }
    // Two dimensions: one layer of particles.
    let mut flat = murmel_mesh::particles::splash(4000, 0.0);
    for p in &mut flat.points {
        p[1] = 0.0;
    }
    let path = dir.join("flat.vtkhdf");
    murmel_mesh::particles::write_particles(&path, &flat).unwrap();
    let mut s = session();
    assert!(call("particles.open", json!({ "path": path }), &mut s).ok());
    let before = s.particles.as_ref().unwrap().view().clone();
    let e = call("particles.set", json!({"form": "surface"}), &mut s);
    assert_eq!(e.diagnostics[0].code, "SPH004");
    assert_eq!(*s.particles.as_ref().unwrap().view(), before);
    // The surface as your default: a run opens with it, a flat one still
    // opens, as spheres.
    let mut s = session();
    s.config_dir = Some(dir.clone());
    let given = json!({"kind": "particles", "values": {"form": "surface", "detail": 1}});
    assert!(call("settings.set_default", given, &mut s).ok());
    for (file, form) in [
        ("sph/particles_000000.vtkhdf", "surface"),
        ("flat.vtkhdf", "spheres"),
    ] {
        let e = call("particles.open", json!({ "path": dir.join(file) }), &mut s);
        assert!(e.ok(), "{:?}", e.diagnostics);
        let p = &e.result["particles"];
        assert_eq!((&p["form"], &p["detail"]), (&json!(form), &json!(1)));
        assert!(call("particles.clear", json!({}), &mut s).ok());
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Invariant: with no mesh open an added geometry stands alone. It is
/// drawn, framed and picked; a clip plane and a cutout are placed in its
/// box (not in a unit box at the origin) and cut it, and the plane keeps
/// its range as it cuts; a session file brings the geometry, both cuts
/// and the saved view back; the geometry stays beside the first mesh
/// that opens, and Close empties the window. Breaks when a tool asks for
/// a mesh again (the Mac test of 2026-12-23) or places a cut by the
/// mesh's box, which is empty here. The tests of geometry.add,
/// clip.set and cutout.set all open a mesh first.
#[test]
fn a_geometry_stands_without_a_mesh() {
    let dir = std::env::temp_dir().join(format!("murmel-no-mesh-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut s = session();
    let stl = root().join("test-fixtures/stl/box-named.stl");
    let e = call("geometry.add", json!({ "path": stl }), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    let b = s.scene_bounds();
    let (c, side) = (b.center(), b.max[0] - b.min[0]);
    assert!(side > 0.0);
    let whole = s.surface().unwrap().triangles();
    assert!(whole > 0);
    // framed by itself, and under the pointer in the middle
    assert!((0..3).all(|k| (s.camera.target[k] - c[k]).abs() < 1e-9 * side.max(1.0)));
    let e = call("select.pick", json!({"ndc": [0.0, 0.0]}), &mut s);
    assert_eq!(e.result["picked"], "geometry:1", "{e:?}");

    let e = call(
        "clip.set",
        json!({"normal": [1.0, 0.0, 0.0], "mode": "flat"}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["clip"]["origin"], json!(c));
    let range = e.result["clip"]["range"].clone();
    assert!((range[1].as_f64().unwrap() - 0.5 * side).abs() < 1e-9 * side);
    let e = call("clip.set", json!({"offset": -0.25 * side}), &mut s);
    assert_eq!(
        e.result["clip"]["range"], range,
        "the plane keeps its range"
    );
    let right = s
        .surface()
        .unwrap()
        .positions
        .iter()
        .map(|p| f64::from(p[0]))
        .fold(f64::NEG_INFINITY, f64::max);
    assert!(
        (right - (c[0] - 0.25 * side)).abs() < 1e-5 * side,
        "{right}"
    );

    let e = call("cutout.set", json!({"new": true}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["cutout"]["centre"], json!(c));
    assert!(call("views.save", json!({"name": "Mine"}), &mut s).ok());

    let file = dir.join("alone.murmel");
    assert!(call("session.save", json!({ "path": file }), &mut s).ok());
    let mut t = session();
    let e = call("session.load", json!({ "path": file }), &mut t);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["warnings"], json!([]));
    assert_eq!(t.display.clips, s.display.clips);
    assert_eq!(t.display.cutouts, s.display.cutouts);
    assert_eq!(t.display.views, s.display.views);
    assert_eq!(
        t.surface().unwrap().triangles(),
        s.surface().unwrap().triangles()
    );

    let mesh = root().join("test-fixtures/channel/foehncraft.vtu");
    assert!(call("mesh.open", json!({ "path": mesh }), &mut s).ok());
    assert_eq!(s.display.added.len(), 1, "it stays beside the first mesh");
    assert!(call("mesh.close", json!({}), &mut s).ok());
    assert!(!s.has_scene() && s.surface().is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Invariant (FS-04 to FS-07): a STEP file opens as the model to work on:
/// `mesh.open` cuts it at the resolution given and says what it holds,
/// Prepare for meshing starts with its flow space step, KoflCraft's patch
/// map of the file loads and `patch.save` writes the same map back,
/// `step.set_resolution` keeps the patches as one undo step, a session
/// brings the file back at its resolution, and the resolution is a
/// default. Breaks when a tool forgets the resolution: a map or a session
/// then names the triangles of another one.
#[test]
fn a_step_file_is_the_model_to_work_on() {
    let dir = scratch("step-model");
    let elbow = root().join("test-fixtures/step/elbow.step");
    let map = root().join("test-fixtures/step/elbow-coarse.patches.json");
    let run = |s: &mut Session, id: &str, input: serde_json::Value| {
        let e = call(id, input, s);
        assert!(e.ok(), "{id}: {:?}", e.diagnostics);
        e.result
    };
    let mut s = session();
    s.config_dir = Some(dir.clone());
    let r = run(
        &mut s,
        "mesh.open",
        json!({"path": elbow, "resolution": "coarse"}),
    );
    assert_eq!(
        (&r["format"], &r["origin"], &r["imported"]),
        (&json!("step"), &json!("step"), &json!(true))
    );
    assert_eq!(r["step"]["words"], "coarse");
    assert_eq!(r["step"]["faces"], 5);
    assert_eq!(r["warnings"], json!([]));
    let triangles = r["step"]["triangles"].clone();

    let st = run(&mut s, "prepare.status", json!({}));
    assert_eq!(st["steps"].as_array().unwrap().len(), 6);
    assert_eq!(
        st["steps"][0],
        json!({"step": "flow_space", "state": "done"})
    );

    run(&mut s, "patch.load", json!({"path": map}));
    let ours = dir.join("ours.json");
    let r = run(&mut s, "patch.save", json!({"path": ours}));
    assert_eq!(r["format"], "koflcraft.patch-map 1.2");
    let parsed = |p: &Path| -> serde_json::Value {
        serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
    };
    let (ours, theirs) = (parsed(&ours), parsed(&map));
    for key in ["source_sha256", "facet_count", "facet_patch", "resolution"] {
        assert_eq!(ours[key], theirs[key], "{key}");
    }

    let own = json!({"preset": "normal", "angle_deg": 6.0});
    let r = run(&mut s, "step.set_resolution", own.clone());
    assert_eq!(r["change"]["triangles_before"], triangles);
    assert_eq!(r["step"]["words"], "normal with angle 6 deg");
    let e = call("patch.load", json!({"path": map}), &mut s);
    assert_eq!(e.diagnostics[0].code, "PATCH001", "a map of another cut");
    let names = |s: &mut Session| {
        let r = run(s, "patch.list", json!({}));
        let names = r["patches"].as_array().unwrap().iter();
        names.map(|p| p["name"].clone()).collect::<Vec<_>>()
    };
    let three = ["opening_1", "opening_2", "walls"];
    assert_eq!(names(&mut s), three);
    let r = run(&mut s, "prepare.undo", json!({}));
    assert_eq!(
        (&r["undone"], &r["step"]),
        (&json!("step.set_resolution"), &json!("flow_space"))
    );
    assert_eq!(r["status"]["step_file"]["triangles"], triangles);
    run(&mut s, "prepare.redo", json!({}));

    // the surface file carries where it came from
    let surface = dir.join("elbow.vtkhdf");
    run(&mut s, "prepare.save", json!({"path": surface}));
    let mut t = session();
    let r = run(&mut t, "mesh.open", json!({"path": surface}));
    assert_eq!(r["step"], json!(null), "triangles only: no CAD faces");
    assert_eq!(r["metadata"]["step_name"], "elbow.step");
    assert_eq!(
        (&r["format"], &r["origin"]),
        (&json!("vtkhdf"), &json!("murmelcraft"))
    );
    assert_eq!(names(&mut t), three);

    // a session brings the file back at its resolution
    let file = dir.join("elbow.murmel");
    run(&mut s, "session.save", json!({"path": file}));
    assert_eq!(parsed(&file)["mesh"]["resolution"], own);
    let mut t = session();
    run(&mut t, "session.load", json!({"path": file}));
    let r = run(&mut t, "step.status", json!({}));
    assert_eq!(r["step"]["words"], "normal with angle 6 deg");

    // the resolution as your default, without the lengths of one model
    let keep = json!({"kind": "step", "keys": ["preset", "angle_deg"]});
    run(&mut s, "settings.set_default", keep);
    let r = run(&mut s, "mesh.open", json!({"path": elbow}));
    assert_eq!(r["step"]["resolution"], own);
    let e = call(
        "settings.set_default",
        json!({"kind": "step", "values": {"chord": 0.001}}),
        &mut s,
    );
    assert_eq!(e.diagnostics[0].code, "SET003");

    // refused: a value out of range, and a surface without CAD faces
    let e = call("step.set_resolution", json!({"angle_deg": 40}), &mut s);
    assert_eq!(e.diagnostics[0].code, "MESH034");
    let stl = root().join("test-fixtures/stl/box-named.stl");
    let r = run(&mut s, "mesh.open", json!({"path": stl}));
    assert_eq!(r["step"], json!(null));
    let e = call("step.set_resolution", json!({"preset": "fine"}), &mut s);
    assert_eq!(e.diagnostics[0].code, "MESH034");
    let st = run(&mut s, "prepare.status", json!({}));
    assert_eq!(st["steps"].as_array().unwrap().len(), 5);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Invariant (PM-17, PM-18): the Heal commands of the palette repair an
/// open box as the panel does: safe leaves the hole for a person and is no
/// error, all closes it as an opening, Auto of the whole panel names what is
/// left to choose, prepare.undo brings the hole back at the Heal step, and
/// the healed box cannot write a patch map of its STL. Inputs that name
/// nothing or two things are refused, and so are the triangles of a STEP
/// file. Breaks if a command sends another input than the tool takes, if
/// Auto fills a hole by itself, or if a patch map numbers triangles the STL
/// does not have.
#[test]
fn heal_tools_repair_an_open_box() {
    let mut s = session();
    let stl = root().join("test-fixtures/stl/box-open.stl");
    assert!(call("mesh.open", json!({"path": stl}), &mut s).ok());
    let press = |id: &str, s: &mut Session| {
        let c = crate::commands::commands()
            .into_iter()
            .find(|c| c.id == id)
            .unwrap();
        let (tool, input) = c.input(s).unwrap();
        let e = call(tool, input, s);
        assert!(e.ok(), "{id}: {:?}", e.diagnostics);
        e.result
    };
    let r = press("heal.repair:safe", &mut s);
    assert_eq!(r["healed"]["changed"], false);
    assert_eq!(
        (&r["state"], &r["items"][0]["code"]),
        (&json!("stop"), &json!("HEAL07"))
    );
    let r = call("prepare.auto", json!({"step": "all"}), &mut s).result;
    assert_eq!(r["auto"]["waiting"][0]["step"], "heal", "{r}");
    let r = press("heal.repair:all", &mut s);
    assert_eq!(r["healed"]["openings"], json!(["opening"]));
    assert_eq!((&r["state"], &r["items"]), (&json!("done"), &json!([])));
    let map = scratch("heal-map").join("box.json");
    let e = call("patch.save", json!({"path": map}), &mut s);
    assert_eq!(e.diagnostics[0].code, "PATCH001");
    let r = call("prepare.undo", json!({}), &mut s).result;
    assert_eq!(
        (&r["undone"], &r["step"]),
        (&json!("heal.repair"), &json!("heal"))
    );
    assert_eq!(
        call("heal.go", json!({"number": 1}), &mut s).result["item"]["number"],
        1
    );
    for (input, code) in [
        (json!({}), "TOOL002"),
        (json!({"repairs": "some"}), "TOOL002"),
        (json!({"repairs": "safe", "items": [1]}), "TOOL002"),
        (
            json!({"items": [1], "repair": {"repair": "glue"}}),
            "TOOL002",
        ),
        (json!({"items": [7]}), "PREP011"),
    ] {
        let e = call("heal.repair", input.clone(), &mut s);
        assert_eq!(e.diagnostics[0].code, code, "{input}");
    }
    let step = root().join("test-fixtures/step/elbow.step");
    assert!(call("mesh.open", json!({"path": step}), &mut s).ok());
    let r = call("heal.check", json!({}), &mut s).result;
    assert_eq!(
        (&r["state"], &r["heal"]["repairable"]),
        (&json!("done"), &json!(false))
    );
    let e = call("heal.repair", json!({"repairs": "all"}), &mut s);
    assert_eq!(e.diagnostics[0].code, "PREP011");
}

/// Invariant (PM-22): the commands of the slice through a surface show
/// what the solver takes as solid, on the open box with the mouth of the
/// hole doubtful and after its repair without a doubt; what is left out of
/// `solid.set` stays as it is, a coordinate goes back to the middle with
/// another axis, and `solid.clear` takes the slice away once. A volume mesh
/// and a word that is no axis are refused. Breaks if the slice does not
/// follow a repair, or a left-out value falls back to the first one.
#[test]
fn solid_tools_follow_a_repair() {
    let mut s = session();
    let stl = root().join("test-fixtures/stl/box-open.stl");
    assert!(call("mesh.open", json!({"path": stl}), &mut s).ok());
    let command = |id: &str, s: &Session| {
        (crate::commands::commands().into_iter())
            .find(|c| c.id == id)
            .unwrap()
            .input(s)
    };
    assert!(command("solid.clear", &s).is_none(), "nothing to clear");
    let (tool, input) = command("solid.set:inside", &s).unwrap();
    assert!(call(tool, input, &mut s).ok());
    let r = call("solid.set", json!({"axis": "y", "at": 0.25}), &mut s).result;
    assert_eq!(
        (&r["axis"], &r["at"], &r["show"]),
        (&json!("y"), &json!(0.25), &json!("inside"))
    );
    assert!(r["doubtful"].as_f64().unwrap() > 0.05, "{r}");
    let (tool, input) = command("solid.set:distance", &s).unwrap();
    let r = call(tool, input, &mut s).result;
    assert_eq!(
        (&r["axis"], &r["at"], &r["show"]),
        (&json!("y"), &json!(0.25), &json!("distance"))
    );
    assert!(
        call("heal.repair", json!({"repairs": "all"}), &mut s).ok(),
        "the hole closes"
    );
    let r = call("solid.set", json!({}), &mut s).result;
    assert_eq!(r["doubtful"], 0.0, "{r}");
    // The unit box: solid all over its section, the deepest place in the
    // middle of it, 0.25 from the side at y = 0.
    assert!(
        (r["solid_area"].as_f64().unwrap() - 1.0).abs() < 1e-4,
        "{r}"
    );
    assert!((r["deepest"].as_f64().unwrap() - 0.25).abs() < 1e-3, "{r}");
    let r = call("solid.set", json!({"axis": "x"}), &mut s).result;
    assert_eq!(r["at"], 0.5);
    let e = call("solid.set", json!({"axis": "w"}), &mut s);
    assert_eq!(e.diagnostics[0].code, "TOOL002");
    for cleared in [true, false] {
        let r = call("solid.clear", json!({}), &mut s).result;
        assert_eq!(r["cleared"], cleared);
    }
    let channel = root().join("test-fixtures/channel/foehncraft.vtu");
    assert!(call("mesh.open", json!({"path": channel}), &mut s).ok());
    assert!(command("solid.set:inside", &s).is_none());
    assert_eq!(
        call("solid.set", json!({}), &mut s).diagnostics[0].code,
        "PATCH005"
    );
}

/// The result of `tool`, which has to work.
fn done(s: &mut Session, tool: &str, input: serde_json::Value) -> serde_json::Value {
    let e = call(tool, input, s);
    assert!(e.ok(), "{tool}: {:?}", e.diagnostics);
    e.result
}

/// Invariant (PM-23): the numbers of an opened STL are millimetres until
/// `prepare.set_unit` says another unit. The coordinates never change; the
/// lengths, areas and measurements are named in the unit, the surface file
/// and a saved session keep it, a new blocking on the STL says it, and an
/// exported STL is in millimetres again. A STEP file is in metres, refuses
/// another unit and is exported a thousand times larger. Breaks if a length
/// is shown in the wrong unit, or a program behind gets a part of the
/// wrong size.
#[test]
fn an_stl_is_in_millimetres_until_you_say_otherwise() {
    use murmel_engine::Item;
    let dir = std::env::temp_dir().join(format!("murmel-unit-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let stl = dir.join("box.stl");
    std::fs::copy(root().join("test-fixtures/stl/box-open.stl"), &stl).unwrap();
    let mut s = session();
    let r = done(&mut s, "mesh.open", json!({"path": stl}));
    assert_eq!(r["unit"], "mm");
    let bounds = s.mesh.as_ref().unwrap().mesh.bounds();
    let units = |s: &Session, item| -> Vec<String> {
        let m = s.mesh.as_ref().unwrap();
        (murmel_engine::inspect::rows(m, &s.display, item).iter())
            .filter_map(|r| r.unit.as_ref().map(|u| u.to_string()))
            .collect()
    };
    assert_eq!(units(&s, Item::Mesh), ["mm"], "the size");
    assert!(units(&s, Item::Patch(0)).contains(&"mm²".to_string()));

    let blocks = dir.join("blocks.json");
    done(&mut s, "block.new", json!({"path": blocks}));
    let text = std::fs::read_to_string(&blocks).unwrap();
    let file: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(
        (&file["units"], &file["format_version"]),
        (&json!("mm"), &json!("1.4"))
    );

    let r = done(&mut s, "prepare.set_unit", json!({"unit": "in"}));
    let wide = bounds.max[0] - bounds.min[0];
    assert_eq!(r["changed"], true);
    assert!((r["size"][0].as_f64().unwrap() - 0.0254 * wide).abs() < 1e-12);
    assert_eq!(s.mesh.as_ref().unwrap().mesh.bounds(), bounds);
    assert_eq!(units(&s, Item::Mesh), ["in"]);
    assert!(units(&s, Item::Patch(0)).contains(&"in²".to_string()));
    assert_eq!(s.blocking.as_ref().unwrap().unit().name(), "in");
    assert!(s.patch_editor().unwrap().unsaved());
    let again = done(&mut s, "prepare.set_unit", json!({"unit": "in"}));
    assert_eq!(again["changed"], false);

    // the files behind it
    let surface = dir.join("box.vtkhdf");
    assert_eq!(
        done(&mut s, "prepare.save", json!({"path": surface}))["unit"],
        "in"
    );
    assert!(!s.patch_editor().unwrap().unsaved());
    let kept = dir.join("box.murmel");
    done(&mut s, "session.save", json!({"path": kept}));
    let out = dir.join("export.stl");
    let r = done(&mut s, "patch.export_stl", json!({"path": out}));
    assert_eq!(r["unit"], "mm");
    let mut t = session();
    done(&mut t, "mesh.open", json!({"path": out}));
    let b = t.mesh.as_ref().unwrap().mesh.bounds();
    assert!((b.max[0] - b.min[0] - 25.4 * wide).abs() < 1e-9 * wide);
    assert_eq!(
        done(&mut t, "mesh.open", json!({"path": surface}))["unit"],
        "in"
    );
    done(&mut t, "session.load", json!({"path": kept}));
    assert_eq!(t.unit().name(), "in");

    // a STEP file is in metres
    let step = root().join("test-fixtures/step/elbow.step");
    assert_eq!(
        done(&mut t, "mesh.open", json!({"path": step}))["unit"],
        "m"
    );
    let e = call("prepare.set_unit", json!({"unit": "mm"}), &mut t);
    assert_eq!(e.diagnostics[0].code, "PREP013");
    let r = done(&mut t, "patch.export_stl", json!({"path": out}));
    assert!((r["scaled"].as_f64().unwrap() - 1000.0).abs() < 1e-9);
    std::fs::remove_dir_all(&dir).ok();
}

/// Invariant (PM-23): a geometry added beside a model comes in at its
/// size: an STL beside a mesh in metres is scaled by 0.001, a STEP file
/// beside an STL by 1000, and one that has the size of the model already
/// keeps its numbers (the STL a mesh was made of when meshes had the
/// numbers of their STL). A factor given wins. Breaks if an STL lies a
/// thousand times too large around the model, or an old mesh loses the
/// STL beside it.
#[test]
fn an_added_geometry_comes_in_at_its_size() {
    let dir = std::env::temp_dir().join(format!("murmel-added-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut s = session();
    let mesh = root().join("test-fixtures/channel/foehncraft.vtu");
    done(&mut s, "mesh.open", json!({"path": mesh}));
    let b = s.mesh.as_ref().unwrap().mesh.bounds();
    let long = (0..3).map(|k| b.max[k] - b.min[k]).fold(0.0, f64::max);
    let write = |name: &str, size: f64| {
        let path = dir.join(name);
        let p = |v: [f64; 3]| format!("vertex {} {} {}\n", size * v[0], size * v[1], size * v[2]);
        let (a, b, c) = ([0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
        let text = format!(
            "solid t\nfacet normal 0 0 1\nouter loop\n{}{}{}endloop\nendfacet\nendsolid t\n",
            p(a),
            p(b),
            p(c)
        );
        std::fs::write(&path, text).unwrap();
        path
    };
    let scale = |r: serde_json::Value| r["added"]["scale"].as_f64().unwrap();
    let mm = write("mm.stl", 1000.0 * long);
    let same = write("same.stl", long);
    assert_eq!(
        scale(done(&mut s, "geometry.add", json!({"path": mm}))),
        0.001
    );
    assert_eq!(
        scale(done(&mut s, "geometry.add", json!({"path": same}))),
        1.0
    );
    let r = done(&mut s, "geometry.add", json!({"path": same, "scale": 0.5}));
    assert_eq!(scale(r), 0.5);
    let step = root().join("test-fixtures/step/elbow.step");
    done(&mut s, "mesh.open", json!({"path": mm}));
    let r = done(&mut s, "geometry.add", json!({"path": step}));
    assert_eq!(scale(r), 1000.0);
    std::fs::remove_dir_all(&dir).ok();
}

/// Invariant (the maintainer's cards of 2026-12-30): display.sides
/// switches the inside colour for all and for the volume mesh, gives one
/// item its own (null takes it back) and swaps its sides; it is one undo
/// step, a session file keeps it (1.47) and both switches are view
/// defaults; an item without an inside is VIEW002, a colour without an
/// item TOOL002. An STL opened as the model shows one at once and starts
/// in the geometries' grey, a volume mesh in the mesh colour. The engine
/// and render tests set the display directly.
#[test]
fn sides_switch_colour_swap_and_are_kept() {
    let dir = scratch("sides");
    let mesh = channel_case(&dir);
    let stl = dir.join("cylinder.stl");
    std::fs::copy(root().join("test-fixtures/stl/cylinder.stl"), &stl).unwrap();
    let mut s = session();
    assert!(call("mesh.open", json!({ "path": mesh }), &mut s).ok());
    assert!(call("geometry.add", json!({ "path": stl }), &mut s).ok());
    let e = call("display.sides", json!({}), &mut s);
    assert_eq!(e.result["on"], json!(true));
    assert_eq!(e.result["mesh_two_sided"], json!(false));
    assert_eq!(e.result["geometries_two_sided"], json!(["geometry:1"]));
    assert_eq!(e.result["outside"], "#B9BDC3");
    assert_eq!(e.result["inside"], "#C65B4C");
    let set = json!({"volume": true, "item": "patch:outlet", "inside": "#112233", "swap": true});
    let e = call("display.sides", set, &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["mesh_two_sided"], json!(true));
    let own = json!({"inside": "#112233", "swapped": true});
    assert_eq!(e.result["items"], json!({ "patch:outlet": own }));
    assert!(!s.mesh.as_ref().unwrap().surface.inside.is_empty());
    let e = call("journal.undo", json!({}), &mut s);
    assert_eq!(e.result["undone"], "display.sides");
    assert_eq!(s.display.sides, Default::default());
    assert!(call("journal.redo", json!({}), &mut s).ok());
    let kept = s.display.sides.clone();

    let file = dir.join("sides.murmel");
    assert!(call("session.save", json!({ "path": file }), &mut s).ok());
    let mut t = session();
    let e = call("session.load", json!({ "path": file }), &mut t);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(t.display.sides, kept);

    let back = json!({"item": "patch:outlet", "inside": null});
    let e = call("display.sides", back, &mut s);
    let own = json!({"inside": "#C65B4C", "swapped": true});
    assert_eq!(e.result["items"], json!({ "patch:outlet": own }));
    for (bad, code) in [
        (json!({"item": "zone:fluid", "swap": true}), "VIEW002"),
        (json!({"item": "patch:nowhere", "swap": true}), "VIEW002"),
        (json!({"inside": "#112233"}), "TOOL002"),
        (json!({"swap": true}), "TOOL002"),
    ] {
        let e = call("display.sides", bad.clone(), &mut s);
        assert_eq!(e.diagnostics[0].code, code, "{bad}");
    }
    s.config_dir = Some(dir.join("config"));
    let v = json!({"kind": "view", "keys": ["two_sided_mesh"]});
    let e = call("settings.set_default", v, &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(
        e.result["saved"]["two_sided_mesh"],
        json!(true),
        "{}",
        e.result
    );

    // a surface model of one part (the parts of one with several keep
    // the colours that tell them apart)
    let stl = root().join("test-fixtures/stl/box-binary.stl");
    let mut s = session();
    s.display.color_by = murmel_engine::ColorBy::Patch;
    assert!(call("mesh.open", json!({ "path": stl }), &mut s).ok());
    let m = s.mesh.as_ref().unwrap();
    assert!(
        m.surface
            .inside
            .iter()
            .all(|i| *i == [0xC6, 0x5B, 0x4C, 255])
    );
    let grey = murmel_engine::Rgb([0xB9, 0xBD, 0xC3]).linear();
    assert!(m.surface.colors.iter().all(|c| *c == grey), "by patch");
    s.display.color_by = murmel_engine::ColorBy::Solid;
    s.redraw();
    let m = s.mesh.as_ref().unwrap();
    assert!(m.surface.colors.iter().all(|c| *c == grey), "solid");
}

/// Invariant (the maintainer's cards of 2026-12-30): geometry.surface
/// shows the surface of a volume mesh in the mesh's place and the mesh
/// brings itself back; the geometry commands (G, see-through) act on
/// whichever of the two stands for the case, and G brings the hidden one
/// back; colour, inside, opacity and material go by geometry:surface; it
/// is an undo step, a session file keeps it (1.48), a view default opens
/// meshes as their surface, but an STL as itself (GEOM008 when asked).
/// The engine and render tests set the display directly.
#[test]
fn the_mesh_surface_stands_for_the_mesh() {
    let dir = scratch("mesh-surface");
    let mesh = channel_case(&dir);
    let mut s = session();
    assert!(call("mesh.open", json!({ "path": mesh }), &mut s).ok());
    let faces = s.mesh.as_ref().unwrap().surface.faces;
    let run = |id: &str, s: &mut Session| {
        let all = crate::commands::commands();
        let c = all.iter().find(|c| c.id == id).unwrap();
        let (tool, input) = c.input(s).unwrap();
        let e = call(tool, input, s);
        assert!(e.ok(), "{id}: {:?}", e.diagnostics);
        e
    };
    let shows = |s: &Session| (s.display.geometry.shown, s.display.mesh_surface_on());
    let e = run("geometry.surface:toggle", &mut s);
    assert_eq!(shows(&s), (false, true));
    let list = e.result["geometries"].as_array().unwrap().clone();
    assert_eq!(list[0]["shown"], json!(false));
    assert_eq!(list[1]["id"], "geometry:surface");
    assert_eq!(list[1]["faces"], json!(faces));
    assert_eq!(list[1]["outside"], "#B9BDC3");
    run("geometry.set:toggle", &mut s);
    assert_eq!(shows(&s), (false, false));
    run("geometry.set:toggle", &mut s);
    assert_eq!(shows(&s), (false, true), "G brings the surface back");
    run("geometry.set:see-through", &mut s);
    assert!(s.display.see_through() && s.display.geometry.look == murmel_engine::MeshLook::Faces);
    let id = "geometry:surface";
    for (tool, input) in [
        ("geometry.set", json!({"geometry": id, "look": "faces"})),
        ("display.opacity", json!({"item": id, "opacity": 0.5})),
        ("display.set_color", json!({"item": id, "color": "#102030"})),
        ("display.sides", json!({"item": id, "inside": "#405060"})),
        ("render.material", json!({"item": id, "preset": "chrome"})),
        ("select.item", json!({ "item": id })),
        (
            "geometry.surface",
            json!({"lines": "features", "outer_only": true}),
        ),
    ] {
        let e = call(tool, input, &mut s);
        assert!(e.ok(), "{tool}: {:?}", e.diagnostics);
    }
    assert_eq!(s.material_slots().mesh, 1);
    let kept = s.display.mesh_surface;
    assert_eq!(kept.opacity, 0.5);
    assert!(call("journal.undo", json!({}), &mut s).ok());
    assert!(!s.display.mesh_surface.outer_only);
    assert!(call("journal.redo", json!({}), &mut s).ok());
    let file = dir.join("surface.murmel");
    assert!(call("session.save", json!({ "path": file }), &mut s).ok());
    let mut t = session();
    let e = call("session.load", json!({ "path": file }), &mut t);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!((t.display.mesh_surface, shows(&t)), (kept, (false, true)));
    assert_eq!(t.display.sides, s.display.sides);
    assert_eq!(t.display.colors, s.display.colors);
    let e = call(
        "geometry.set",
        json!({"geometry": id, "scale": 2.0}),
        &mut s,
    );
    assert_eq!(e.diagnostics[0].code, "GEOM004");
    run("geometry.surface:toggle", &mut s);
    assert_eq!(shows(&s), (true, false));

    // The default: a mesh opens as its surface, an STL as itself.
    run("geometry.surface:toggle", &mut s);
    s.config_dir = Some(dir.join("config"));
    let v = json!({"kind": "view", "keys": ["mesh_surface"]});
    let e = call("settings.set_default", v, &mut s);
    assert_eq!(e.result["saved"]["mesh_surface"], json!(true));
    let mut t = session();
    t.defaults = s.defaults.clone();
    murmel_engine::defaults::start_view(&mut t);
    assert!(call("mesh.open", json!({ "path": mesh }), &mut t).ok());
    assert_eq!(shows(&t), (false, true));
    let stl = root().join("test-fixtures/stl/cylinder.stl");
    assert!(call("mesh.open", json!({ "path": stl }), &mut t).ok());
    assert_eq!(shows(&t), (true, false));
    let e = call("geometry.surface", json!({"shown": true}), &mut t);
    assert_eq!(e.diagnostics[0].code, "GEOM008");
    assert!(call("mesh.open", json!({ "path": mesh }), &mut t).ok());
    assert_eq!(shows(&t), (false, true), "and the next mesh again");
    std::fs::remove_dir_all(&dir).ok();
}

fn shock(s: &mut Session) -> f64 {
    let path = root().join("test-fixtures/vtkhdf/shock_fields.vtkhdf");
    let e = call("mesh.open", json!({ "path": path }), s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    let by = json!({"by": "field", "field": "temperature"});
    let e = call("display.color_by", by, s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["field"]["unit"], "K", "results stay in SI");
    e.result["field"]["range"][0].as_f64().unwrap()
}

/// The colour bar's lowest value and its unit.
fn bar(s: &Session) -> (f64, String) {
    match murmel_engine::Legend::of(s).unwrap().body {
        murmel_engine::legend::Body::Ramp(r) => (r.lo, r.unit.unwrap_or_default()),
        other => panic!("{other:?}"),
    }
}

/// Invariant (the maintainer's ask of 2027-01-01): a temperature in
/// kelvin shows in °C on the colour bar unless told otherwise, while tool
/// results keep the file's unit; display.set_unit changes the bar, by
/// quantity or by field, is undone like other display changes, comes
/// back with the session, and refuses a unit of another quantity.
/// Breaks when a bar prints file values, a result is converted, or the
/// unit is not in the snapshot; the engine tests check the sums only.
#[test]
fn temperatures_show_in_celsius_and_switch() {
    let mut s = session();
    let lo = shock(&mut s);
    let near = |a: (f64, String), v: f64, u: &str| {
        assert!((a.0 - v).abs() < 1e-6 && a.1 == u, "{a:?} is not {v} {u}");
    };
    near(bar(&s), lo - 273.15, "°C");
    let e = call(
        "display.set_unit",
        json!({"field": "temperature", "unit": "°F"}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    near(bar(&s), (lo - 273.15) * 1.8 + 32.0, "°F");
    assert!(call("journal.undo", json!({}), &mut s).ok());
    near(bar(&s), lo - 273.15, "°C");
    let kelvin = json!({"quantity": "temperature", "unit": "K"});
    assert!(call("display.set_unit", kelvin, &mut s).ok());
    near(bar(&s), lo, "K");
    for bad in [
        json!({"quantity": "temperature", "unit": "bar"}),
        json!({"quantity": "warmth", "unit": "K"}),
        json!({"unit": "K"}),
    ] {
        let e = call("display.set_unit", bad.clone(), &mut s);
        assert_eq!(e.diagnostics[0].code, "TOOL002", "{bad}");
    }
    near(bar(&s), lo, "K");

    let dir = std::env::temp_dir().join(format!("murmel-units-s-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("a.murmel");
    assert!(call("session.save", json!({"path": file}), &mut s).ok());
    let mut t = session();
    let e = call("session.load", json!({"path": file}), &mut t);
    assert!(e.ok(), "{:?}", e.diagnostics);
    near(bar(&t), lo, "K");
    std::fs::remove_dir_all(&dir).ok();
}

/// Invariant: settings.set_units is your default in settings.toml: it
/// shows at once (over a unit chosen before), comes back at the next
/// start beside the other settings, and null or reset gives the built-in
/// unit again. Breaks when [units] is not saved with the rest or a unit
/// chosen for now hides the new default.
#[test]
fn default_units_are_saved() {
    let dir = std::env::temp_dir().join(format!("murmel-units-d-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut s = session();
    s.config_dir = Some(dir.clone());
    shock(&mut s);
    assert!(call("settings.set_theme", json!({"theme": "light"}), &mut s).ok());
    let kelvin = json!({"quantity": "temperature", "unit": "K"});
    assert!(call("display.set_unit", kelvin, &mut s).ok());
    let units = json!({"units": {"temperature": "°F", "pressure": "bar"}});
    let e = call("settings.set_units", units, &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(bar(&s).1, "°F");

    let (st, _, problems) = murmel_engine::settings::load(&dir, false);
    assert!(problems.is_empty(), "{problems:?}");
    let mut t = session();
    assert!(crate::units::apply_settings(&mut t, st).is_empty());
    assert_eq!(t.units.defaults, s.units.defaults);
    assert_eq!(t.theme, murmel_engine::Theme::Light);

    let e = call("settings.set_units", json!({"reset": true}), &mut s);
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(bar(&s).1, "°C");
    let (st, _, _) = murmel_engine::settings::load(&dir, false);
    assert!(st.units.is_empty());
    std::fs::remove_dir_all(&dir).ok();
}

/// Invariant (the maintainer's card of 2027-01-01): settings of another
/// version are asked about once. Keeping them keeps every value and
/// writes this version; starting fresh writes the built-in ones; either
/// way a copy of the old file stays beside them. A new computer is not
/// asked. Breaks when the version is not written, when an answer loses
/// the old file, or when a settings tool used before the answer marks
/// the file as this version's.
#[test]
fn settings_of_another_version_are_kept_or_replaced() {
    use murmel_engine::settings::{VERSION, load};
    let base = std::env::temp_dir().join(format!("murmel-carry-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let start = |dir: &Path| {
        let mut s = session();
        s.config_dir = Some(dir.to_path_buf());
        let (st, _, problems) = load(dir, false);
        assert!(problems.is_empty(), "{problems:?}");
        crate::units::apply_settings(&mut s, st);
        s
    };
    let new = base.join("new");
    std::fs::create_dir_all(&new).unwrap();
    assert!(!crate::units::settings_of_another(&start(&new)));

    for (reuse, version) in [(true, Some("1.0.0")), (false, None)] {
        let dir = base.join(format!("{reuse}"));
        std::fs::create_dir_all(&dir).unwrap();
        let line = version.map_or(String::new(), |v| format!("version = \"{v}\"\n"));
        let old = format!(
            "format = \"murmelcraft.settings\"\n{line}theme = \"light\"\n\n[units]\npressure = \"bar\"\n"
        );
        std::fs::write(dir.join("settings.toml"), &old).unwrap();
        let mut s = start(&dir);
        assert!(crate::units::settings_of_another(&s));
        // A settings tool before the answer does not answer it.
        assert!(call("settings.set_agents", json!({"enabled": false}), &mut s).ok());
        let mut s = start(&dir);
        assert!(crate::units::settings_of_another(&s), "still asked");
        let before = std::fs::read_to_string(dir.join("settings.toml")).unwrap();

        let e = call("settings.carry_over", json!({ "reuse": reuse }), &mut s);
        assert!(e.ok(), "{:?}", e.diagnostics);
        let name = format!("settings-{}.toml", version.unwrap_or("earlier"));
        let kept = std::fs::read_to_string(dir.join(name)).unwrap();
        assert_eq!(kept, before, "the old file stays");
        let (st, _, _) = load(&dir, false);
        assert_eq!(st.version.as_deref(), Some(VERSION));
        assert_eq!(st.theme == murmel_engine::Theme::Light, reuse);
        assert_eq!(st.units.len(), usize::from(reuse));
        assert!(!crate::units::settings_of_another(&start(&dir)), "once");
    }
    std::fs::remove_dir_all(&base).ok();
}

/// Invariant: a sky of your own opens through render.set, lights the
/// model and stays with it; asked for without a file, or with one that
/// is no panorama, it is refused (LOOK001, SKY001) and nothing changes;
/// undo, a session file and the defaults bring it back, and a session
/// whose sky is gone opens under the built-in one and says so. Breaks
/// when the file's path is not kept with the light it gives.
#[test]
fn a_sky_of_your_own_opens_and_comes_back() {
    use murmel_engine::look::Environment;
    let dir = std::env::temp_dir().join(format!("murmel-own-sky-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut s = Session::new(Tokens::builtin().unwrap());
    let e = call("render.set", json!({"environment": "sky"}), &mut s);
    assert_eq!(e.diagnostics[0].code, "LOOK001");
    let wrong = dir.join("wrong.hdr");
    std::fs::write(&wrong, "not a picture").unwrap();
    let e = call("render.set", json!({ "sky": wrong }), &mut s);
    assert_eq!(e.diagnostics[0].code, "SKY001");
    assert_eq!(s.look, murmel_engine::look::Look::default());
    let path = dir.join("own.hdr");
    murmel_engine::sky::write(&path, [32, 16], &[[3.0, 4.0, 5.0]; 512]).unwrap();
    let e = call(
        "render.set",
        json!({"sky": path, "sky_behind": true}),
        &mut s,
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    assert_eq!(e.result["environment"], json!("sky"));
    assert_eq!(e.result["follow_view"], json!(false));
    assert_eq!(e.result["sky"]["width"], json!(32));
    assert_eq!(e.result["sky"]["sun"], json!(false));
    let file = dir.join("own.murmel");
    assert!(call("session.save", json!({ "path": file }), &mut s).ok());
    assert!(call("journal.undo", json!({}), &mut s).ok());
    assert!(s.sky.is_none());
    assert_eq!(s.look.environment, Environment::HeadLight);
    assert!(call("session.load", json!({ "path": file }), &mut s).ok());
    assert_eq!(s.look.environment, Environment::Sky);
    assert!(s.look.sky_behind);
    assert_eq!(s.sky.as_ref().map(|k| k.size), Some([32, 16]));
    let view = murmel_engine::defaults::View::of(&s);
    let mut fresh = Session::new(Tokens::builtin().unwrap());
    view.clone().put(&mut fresh);
    assert_eq!(fresh.look.environment, Environment::Sky);
    std::fs::remove_file(&path).unwrap();
    let mut fresh = Session::new(Tokens::builtin().unwrap());
    view.put(&mut fresh);
    assert_eq!(fresh.look.environment, Environment::Outdoor);
    let mut later = Session::new(Tokens::builtin().unwrap());
    let e = call("session.load", json!({ "path": file }), &mut later);
    assert!(e.ok());
    assert!(
        format!("{:?}", e.diagnostics).contains("sky:") || e.result.to_string().contains("sky:")
    );
    assert_eq!(later.look.environment, Environment::Outdoor);
    let _ = std::fs::remove_dir_all(&dir);
}
