//! The README pictures of patch picking and the SpaceMouse (not checks):
//! the whole window drawn with wgpu (lavapipe on Linux), as
//! `readme_chart_panel`. `MURMEL_README_STL` names the STL (KoflCraft's
//! Manifold, `test-fixtures/manifold/manifold.stl` of KoflCraft) and
//! `MURMEL_README_OUT` the folder the PNGs go to. The recipe is in
//! tools/readme-patches/README.md.

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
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
            app.show_props = true;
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

/// The Flow space step of Prepare for meshing on a part drawn as metal:
/// `flow-openings.png` with the openings Auto proposed, `flow-space.png`
/// with the space the fluid fills as the model. `MURMEL_README_STEP` is
/// the STEP file (the heat exchanger `test-fixtures/step/SHELL_TUBE_HX.step`),
/// the optional `MURMEL_README_PART` the part of a file with several, and
/// `MURMEL_README_SPACES` the names its spaces get (`water,air`): then
/// there is a picture of each alone, `flow-space-water.png`.
#[test]
#[ignore = "picture: needs MURMEL_README_STEP and MURMEL_README_OUT and a GPU or lavapipe"]
fn flow_space_pictures() {
    let step = env_path("MURMEL_README_STEP");
    let size = env_numbers("MURMEL_README_SIZE", &SIZE);
    let mut h = Harness::builder()
        .with_size(egui::vec2(size[0], size[1]))
        .with_pixels_per_point(2.0)
        .with_render_cursor(false)
        .wgpu()
        .build_eframe(move |cc| {
            let mut app = MurmelApp::new(cc, None).unwrap();
            app.session.config_dir = None;
            app.bridge_path = None;
            app.background_bytes = u64::MAX;
            app.open_path(step.clone());
            app
        });
    h.run_steps(3);
    assert!(h.state().session.mesh.is_some(), "the STEP file opened");
    h.state_mut().show_props = false;
    h.state_mut()
        .open_prepare(murmel_engine::prepare::Step::FlowSpace);
    let mut input = json!({});
    if let Ok(part) = std::env::var("MURMEL_README_PART") {
        input["parts"] = json!([part]);
    }
    call(&mut h, "flow.propose", input);
    let spaces = std::env::var("MURMEL_README_SPACES").unwrap_or_default();
    let spaces: Vec<&str> = spaces.split(',').filter(|s| !s.is_empty()).collect();
    for (k, name) in spaces.iter().enumerate() {
        let now = h.state().session.flow_facts_whole().unwrap().spaces[k]
            .name
            .clone();
        call(&mut h, "flow.space", json!({"space": now, "name": name}));
    }
    h.run_steps(3);
    let view = std::env::var("MURMEL_README_VIEW").unwrap_or_else(|_| "front_right_top".into());
    call(&mut h, "view.standard", json!({"view": view}));
    call(&mut h, "view.fit", json!({}));
    save(&mut h, "flow-openings.png");
    call(&mut h, "flow.use", json!({"on": true}));
    h.run_steps(3);
    save(&mut h, "flow-space.png");
    for name in &spaces {
        for other in &spaces {
            let input = json!({"space": other, "take": true});
            call(&mut h, "flow.space", input);
        }
        for other in spaces.iter().filter(|o| *o != name) {
            let input = json!({"space": other, "take": false});
            call(&mut h, "flow.space", input);
        }
        h.run_steps(3);
        save(&mut h, &format!("flow-space-{name}.png"));
    }
}

/// The Heal step on a broken STL with the slice of what the solver takes
/// as solid, then the same plane after *Repair all as proposed*.
#[test]
#[ignore = "picture: needs MURMEL_README_STL and MURMEL_README_OUT and a GPU or lavapipe"]
fn solid_slice_pictures() {
    let mut h = window(false, SIZE[1]);
    h.state_mut().show_props = false;
    call(&mut h, "solid.set", json!({"axis": "y", "show": "inside"}));
    call(&mut h, "view.standard", json!({"view": "front"}));
    call(&mut h, "view.fit", json!({}));
    save(&mut h, "solid_broken.png");
    call(&mut h, "heal.repair", json!({"repairs": "all"}));
    save(&mut h, "solid_healed.png");
    call(&mut h, "solid.set", json!({"show": "distance"}));
    save(&mut h, "solid_distance.png");
}

/// Drag with the primary button from `from` to `to` (a window's title bar
/// or its resize corner).
fn drag(h: &mut Harness<'static, MurmelApp>, from: egui::Pos2, to: egui::Pos2) {
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    // Hover first: a window's resize edge answers only once hovered.
    h.input_mut().events.push(egui::Event::PointerMoved(from));
    h.run_steps(2);
    h.input_mut().events.push(button(from, true));
    h.run();
    for k in 1..=8 {
        let p = from + (to - from) * (k as f32 / 8.0);
        h.input_mut().events.push(egui::Event::PointerMoved(p));
        h.run();
    }
    h.input_mut().events.push(button(to, false));
    h.run_steps(2);
}

/// The Run monitor (Shift+L) comparing FoehnCraft runs: no mesh needed.
/// `MURMEL_README_RUNS` lists `folder=label` pairs separated by `;`,
/// `MURMEL_README_PLOT` the `runs.plot` input (JSON), the optional
/// `MURMEL_README_MESH` a field file drawn behind the window and
/// `MURMEL_README_RECT` the window's left, top, right and bottom in points
/// (the run monitor's own recipe is in tools/readme-runs/README.md).
#[test]
#[ignore = "README picture: needs MURMEL_README_RUNS, MURMEL_README_OUT and a GPU or lavapipe"]
fn readme_run_monitor() {
    let size = env_numbers("MURMEL_README_SIZE", &[1440.0, 900.0]);
    let mesh = std::env::var("MURMEL_README_MESH").ok();
    let light = std::env::var("MURMEL_README_THEME").is_ok_and(|t| t == "light");
    let mut h = Harness::builder()
        .with_size(egui::vec2(size[0], size[1]))
        .with_pixels_per_point(2.0)
        .with_render_cursor(false)
        .wgpu()
        .build_eframe(move |cc| {
            let mut app = MurmelApp::new(cc, None).unwrap();
            app.show_props = true;
            app.session.config_dir = None;
            app.bridge_path = None;
            app
        });
    h.run_steps(2);
    if light {
        // Applied for this session; it is not saved without a config folder.
        h.state_mut()
            .call("settings.set_theme", json!({"theme": "light"}));
    }
    if let Some(m) = mesh {
        call(&mut h, "mesh.open", json!({"path": m}));
        if let Ok(f) = std::env::var("MURMEL_README_FIELD") {
            call(
                &mut h,
                "display.color_by",
                json!({"by": "field", "field": f}),
            );
        }
        let view = std::env::var("MURMEL_README_VIEW").unwrap_or_else(|_| "top".into());
        call(&mut h, "view.standard", json!({"view": view}));
        call(&mut h, "view.fit", json!({}));
        if let Ok(m) = std::env::var("MURMEL_README_MODE") {
            call(&mut h, "display.render_mode", json!({"mode": m}));
        }
        let zoom = env_numbers("MURMEL_README_ZOOM", &[1.0])[0];
        if zoom != 1.0 {
            call(&mut h, "view.zoom", json!({"factor": zoom}));
        }
        let pan = env_numbers("MURMEL_README_PAN", &[0.0, 0.0]);
        if pan != [0.0, 0.0] {
            call(
                &mut h,
                "view.pan",
                json!({"dx_px": pan[0], "dy_px": pan[1]}),
            );
        }
        call(&mut h, "select.clear", json!({}));
    }
    let runs = std::env::var("MURMEL_README_RUNS").expect("MURMEL_README_RUNS is not set");
    for (k, pair) in runs.split(';').filter(|p| !p.is_empty()).enumerate() {
        let (path, label) = pair.split_once('=').unwrap_or((pair, ""));
        call(&mut h, "runs.open", json!({"path": path}));
        if !label.is_empty() {
            call(
                &mut h,
                "runs.set",
                json!({"run": format!("r{}", k + 1), "label": label}),
            );
        }
    }
    if let Ok(plot) = std::env::var("MURMEL_README_PLOT") {
        let input: serde_json::Value = serde_json::from_str(&plot).unwrap();
        call(&mut h, "runs.plot", input);
    }
    h.state_mut().show_tree = false;
    h.state_mut().show_props = false;
    h.state_mut().toggle_run_monitor();
    h.run_steps(3);
    // Move and size the window: its title bar to the top left wanted,
    // then its bottom-right corner to the bottom right.
    let id = egui::Id::unique("run-monitor");
    let r0 = h
        .ctx
        .memory(|m| m.area_rect(id))
        .expect("the window is shown");
    let want = env_numbers("MURMEL_README_RECT", &[60.0, 70.0, 1380.0, 860.0]);
    let grip = r0.left_top() + egui::vec2(120.0, 12.0);
    drag(
        &mut h,
        grip,
        egui::pos2(want[0], want[1]) + (grip - r0.left_top()),
    );
    h.run_steps(2);
    let r1 = h.ctx.memory(|m| m.area_rect(id)).unwrap();
    drag(
        &mut h,
        r1.right_bottom() - egui::vec2(3.0, 3.0),
        egui::pos2(want[2], want[3]) - egui::vec2(3.0, 3.0),
    );
    h.run_steps(2);
    // The pointer over the plots: the crosshair and the values under it.
    if std::env::var("MURMEL_README_AT").is_ok() {
        let at = env_numbers("MURMEL_README_AT", &[0.0, 0.0]);
        let p = egui::pos2(at[0], at[1]);
        h.input_mut().events.push(egui::Event::PointerMoved(p));
        h.run_steps(2);
    }
    let name = std::env::var("MURMEL_README_NAME").unwrap_or_else(|_| "run-monitor.png".into());
    save(&mut h, &name);
}

/// The README picture of the chat in the window (not a check): the
/// offline *Typed commands* assistant runs each line of
/// `MURMEL_README_CHAT` (one message per line, `;` between commands in
/// a message) as real tool calls on the open window, with the chat
/// docked and the Properties panel hidden, after `MURMEL_README_MESH`
/// opened as with File ▸ Open. `MURMEL_README_OUT` is the
/// folder of `chat.png`; `MURMEL_README_THEME=light` draws it light.
#[test]
#[ignore = "README picture: needs MURMEL_README_CHAT, MURMEL_README_OUT and a GPU or lavapipe"]
fn readme_chat() {
    let out = env_path("MURMEL_README_OUT");
    let lines = std::env::var("MURMEL_README_CHAT").expect("MURMEL_README_CHAT is not set");
    let size = env_numbers("MURMEL_README_SIZE", &SIZE);
    let light = std::env::var("MURMEL_README_THEME").is_ok_and(|t| t == "light");
    let mut h = Harness::builder()
        .with_size(egui::vec2(size[0], size[1]))
        .with_pixels_per_point(2.0)
        .with_render_cursor(false)
        .wgpu()
        .build_eframe(move |cc| {
            let mut app = MurmelApp::new(cc, None).unwrap();
            app.show_props = true;
            app.session.config_dir = None;
            app.bridge_path = None;
            app
        });
    h.run_steps(2);
    if light {
        h.state_mut()
            .call("settings.set_theme", json!({"theme": "light"}));
    }
    if let Ok(m) = std::env::var("MURMEL_README_MESH") {
        // Opened as with File ▸ Open: the chat's project is its folder.
        h.state_mut().open_path(std::path::PathBuf::from(m));
        for _ in 0..12_000 {
            h.run_steps(1);
            if h.state().session.mesh.is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(h.state().session.mesh.is_some(), "the result opened");
        h.run_steps(3);
    }
    h.state_mut().show_props = false;
    h.state_mut().show_tree = std::env::var("MURMEL_README_TREE").map_or(true, |t| t != "off");
    h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::S);
    h.run_steps(3);
    for line in lines.lines().filter(|l| !l.trim().is_empty()) {
        h.get_by_label("Message").type_text(line.trim());
        h.run_steps(1);
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Enter);
        for _ in 0..2000 {
            h.run_steps(1);
            if !h.state().session.chat.busy() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        h.run_steps(3);
    }
    call(&mut h, "select.clear", json!({}));
    // The last answer's steps, opened as with a click.
    if let Some(n) = h.query_all_by_label_contains(" steps").last() {
        n.click();
    }
    h.run_steps(6);
    std::fs::create_dir_all(&out).unwrap();
    h.render().unwrap().save(out.join("chat.png")).unwrap();
}
