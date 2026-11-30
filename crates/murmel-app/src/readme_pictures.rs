//! The README pictures of patch picking and the SpaceMouse (not checks):
//! the whole window drawn with wgpu (lavapipe on Linux), as
//! `readme_chart_panel`. `MURMEL_README_STL` names the STL (KoflCraft's
//! Manifold, `test-fixtures/manifold/manifold.stl` of KoflCraft) and
//! `MURMEL_README_OUT` the folder the PNGs go to. The recipe is in
//! tools/readme-patches/README.md.

use egui_kittest::Harness;
use murmel_input::{Event, Source};
use serde_json::json;

use crate::app::MurmelApp;

/// Logical size of the window, drawn at twice the pixels so the text
/// stays sharp on a Retina screen.
const SIZE: [f32; 2] = [1440.0, 900.0];

/// A number list from the environment, else the default.
fn env_numbers(key: &str, default: &[f32]) -> Vec<f32> {
    std::env::var(key).map_or_else(
        |_| default.to_vec(),
        |s| s.split(',').map(|x| x.trim().parse().unwrap()).collect(),
    )
}

fn env_path(key: &str) -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::var(key).unwrap_or_else(|_| panic!("{key} is not set")))
}

fn window(spacemouse: bool, height: f32) -> Harness<'static, MurmelApp> {
    let stl = env_path("MURMEL_README_STL");
    let mut h = Harness::builder()
        .with_size(egui::vec2(SIZE[0], height))
        .with_pixels_per_point(2.0)
        .with_render_cursor(false)
        .wgpu()
        .build_eframe(move |cc| {
            let mut app = MurmelApp::new(cc, None).unwrap();
            app.session.config_dir = None;
            app.bridge_path = None;
            // No device threads: the SpaceMouse's events are sent by hand.
            app.session.spacemouse = Default::default();
            app.session.spacemouse.enabled = spacemouse;
            app.open_path(stl.clone());
            app
        });
    h.run_steps(3);
    assert!(h.state().session.mesh.is_some(), "the STL opened");
    h
}

fn call(h: &mut Harness<'static, MurmelApp>, id: &str, input: serde_json::Value) {
    let r = h.state_mut().call_envelope(id, input.clone());
    assert!(r.ok(), "{id} {input}: {:?}", r.diagnostics);
}

/// The two ports of the Manifold (KoflCraft's fixture README: the inlet
/// cap at y = 0, the outlet cap at x = -120), named with the Flat tool.
fn name_ports(h: &mut Harness<'static, MurmelApp>) {
    call(
        h,
        "patch.select_plane",
        json!({"seed": {"point": [0.0, -1.0, 0.0]}, "name": "inlet", "role": "inlet"}),
    );
    call(
        h,
        "patch.select_plane",
        json!({"seed": {"point": [-121.0, 360.0, 40.0]}, "name": "outlet", "role": "outlet"}),
    );
}

fn save(h: &mut Harness<'static, MurmelApp>, name: &str) {
    let out = env_path("MURMEL_README_OUT").join(name);
    h.run_steps(4);
    let img = h.render().unwrap();
    img.save(&out).unwrap();
    eprintln!("wrote {}", out.display());
}

/// Patch picking: the pick mode on the Manifold STL with the patch
/// panel, inlet and outlet named, and a Smooth click on the inlet pipe
/// that took its wall up to the rims, its name popup open.
#[test]
#[ignore = "README picture: needs MURMEL_README_STL and MURMEL_README_OUT and a GPU or lavapipe"]
fn readme_patch_picking() {
    let mut h = window(false, SIZE[1]);
    h.state_mut().toggle_patching();
    h.run_steps(2);
    name_ports(&mut h);
    let view = std::env::var("MURMEL_README_VIEW").unwrap_or_else(|_| "front_right_top".into());
    call(&mut h, "view.standard", json!({"view": view}));
    call(&mut h, "view.fit", json!({}));
    let zoom = env_numbers("MURMEL_README_ZOOM", &[0.7])[0];
    call(&mut h, "view.zoom", json!({"factor": zoom}));
    h.state_mut().show_props = false;
    h.state_mut()
        .set_patch_tool(crate::patching::PatchTool::Smooth);
    h.run_steps(2);
    // Click where MURMEL_README_AT says (fractions of the viewport).
    let f = env_numbers("MURMEL_README_AT", &[0.37, 0.51]);
    let r = h.state().viewport_rect;
    let p = r.left_top() + egui::vec2(r.width() * f[0], r.height() * f[1]);
    h.input_mut().events.push(egui::Event::PointerMoved(p));
    h.run_steps(4);
    let hover = h
        .state()
        .patching
        .as_ref()
        .and_then(|p| p.hover.as_ref().map(|v| (v.facet, v.patch.clone())));
    eprintln!("hover at {p:?} in {r:?}: {hover:?}");
    let button = |pressed| egui::Event::PointerButton {
        pos: p,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    h.input_mut().events.push(button(true));
    h.run();
    h.input_mut().events.push(button(false));
    h.run_steps(4);
    // The name field holds the next free name, selected: typing replaces
    // it, and a name holding a role sets that role.
    let name = std::env::var("MURMEL_README_NAME").unwrap_or_else(|_| "pipe_wall".into());
    h.input_mut().events.push(egui::Event::Text(name));
    h.run_steps(2);
    let n = h
        .state()
        .patching
        .as_ref()
        .and_then(|p| p.preview.as_ref().map(|v| v.count));
    eprintln!("smooth pick: {n:?} facets");
    save(&mut h, "patch-picking.png");
}

/// The SpaceMouse: the Manifold with its patches, turned by a twist of
/// the cap (the device's events sent by hand), the SpaceMouse window
/// with the live axes, and the badge in the status bar.
#[test]
#[ignore = "README picture: needs MURMEL_README_STL and MURMEL_README_OUT and a GPU or lavapipe"]
fn readme_spacemouse() {
    let mut h = window(true, 960.0);
    name_ports(&mut h);
    call(&mut h, "patch.rest", json!({}));
    call(&mut h, "display.color_by", json!({"by": "patch"}));
    call(&mut h, "view.standard", json!({"view": "front_right_top"}));
    call(&mut h, "view.fit", json!({}));
    h.state_mut().show_props = false;
    h.state_mut().spacemouse_open = true;
    let ctx = h.ctx.clone();
    h.state_mut().puck_event(
        &ctx,
        Event::Connected {
            source: Source::Driver,
            name: String::new(),
        },
        true,
    );
    // A twist with a little tilt, held over a few frames.
    let v = env_numbers("MURMEL_README_RAW", &[0.0, 0.0, 0.0, 60.0, 0.0, 180.0]);
    let raw: [i16; 6] = std::array::from_fn(|k| v[k] as i16);
    // The window's title bar moved down off the menu bar.
    h.run_steps(2);
    let from = egui::pos2(270.0, 32.0);
    let to = from + egui::vec2(0.0, env_numbers("MURMEL_README_DROP", &[62.0])[0]);
    for (p, pressed) in [(from, true), (to, true), (to, false)] {
        h.input_mut().events.push(egui::Event::PointerMoved(p));
        h.input_mut().events.push(egui::Event::PointerButton {
            pos: p,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        h.run();
    }
    // The pointer rests over the model, where the turn goes about.
    let r = h.state().viewport_rect;
    let at = env_numbers("MURMEL_README_AT", &[0.62, 0.55]);
    let p = r.left_top() + egui::vec2(r.width() * at[0], r.height() * at[1]);
    h.input_mut().events.push(egui::Event::PointerMoved(p));
    h.run_steps(2);
    let steps = env_numbers("MURMEL_README_STEPS", &[4.0])[0] as usize;
    for _ in 0..steps {
        h.state_mut().puck_event(
            &ctx,
            Event::State {
                source: Source::Driver,
                raw,
                buttons: 0,
            },
            true,
        );
        h.run_steps(1);
    }
    save(&mut h, "spacemouse.png");
}
