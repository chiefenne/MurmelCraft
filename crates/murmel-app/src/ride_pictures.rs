//! Pictures of the ride along a streamline in the window (not checks).
//! `MURMEL_RIDE_FILE` names a result with a velocity, `MURMEL_RIDE_OUT`
//! the folder.

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;

use crate::app::MurmelApp;

type Window = Harness<'static, MurmelApp>;

/// The window with the result open.
fn window() -> Window {
    let file = std::path::PathBuf::from(std::env::var("MURMEL_RIDE_FILE").unwrap());
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .with_pixels_per_point(1.5)
        .with_render_cursor(false)
        .wgpu()
        .build_eframe(|cc| {
            let mut app = MurmelApp::new(cc, None).unwrap();
            app.session.config_dir = None;
            app.bridge_path = None;
            app.session.spacemouse = Default::default();
            app
        });
    h.run_steps(3);
    call(&mut h, "mesh.open", json!({ "path": file }));
    h
}

fn call(h: &mut Window, id: &str, input: serde_json::Value) {
    let r = h.state_mut().call_envelope(id, input.clone());
    assert!(r.ok(), "{id} {input}: {:?}", r.diagnostics);
    h.run_steps(3);
}

fn shot(h: &mut Window, name: &str) {
    let out = std::path::PathBuf::from(std::env::var("MURMEL_RIDE_OUT").unwrap());
    h.run_steps(4);
    let path = out.join(format!("{name}.png"));
    h.render().unwrap().save(&path).unwrap();
    eprintln!("wrote {}", path.display());
}

/// The Flight path window: points clicked on a slice behind the
/// see-through wall, then one outside, and the flight along them.
#[test]
#[ignore = "pictures: needs MURMEL_RIDE_FILE, MURMEL_RIDE_OUT and a GPU or lavapipe"]
fn route_pictures() {
    let mut h = window();
    call(&mut h, "stream.set", json!({"seed": "plane", "count": 40}));
    h.state_mut().open_route();
    let points: Vec<[f64; 3]> = {
        let t = h.state().session.display.stream_traces.clone().unwrap();
        let lines = &t.0[0].as_ref().unwrap().lines;
        let l = &lines[murmel_engine::ride::longest(lines).unwrap()].points;
        (0..7).map(|i| l[i * (l.len() - 1) / 6]).collect()
    };
    call(&mut h, "route.set", json!({ "points": points }));
    shot(&mut h, "path-window");
    call(&mut h, "stream.clear", json!({"all": true}));
    let b = h.state().session.scene_bounds();
    let mut far = points[3];
    far[1] = b.max[1] + 0.15 * (b.max[1] - b.min[1]);
    call(&mut h, "route.point", json!({"point": 4, "at": far}));
    shot(&mut h, "path-through-a-wall");
    call(&mut h, "journal.undo", json!({}));
    call(&mut h, "geometry.set", json!({"look": "faces"}));
    call(&mut h, "ride.set", json!({"route": 1}));
    call(&mut h, "ride.go", json!({"share": 0.2}));
    shot(&mut h, "path-flown");
}

/// The ready-made shapes: a circle round the model with its values, the
/// flight round it, and a line from the inlet to the outlet.
#[test]
#[ignore = "pictures: needs MURMEL_RIDE_FILE, MURMEL_RIDE_OUT and a GPU or lavapipe"]
fn route_shape_pictures() {
    let mut h = window();
    call(&mut h, "geometry.set", json!({"look": "faces"}));
    h.state_mut().open_route();
    for shape in ["line", "spiral", "circle"] {
        call(&mut h, "route.shape", json!({ "shape": shape }));
        h.state_mut().route.step_back = true;
        shot(&mut h, &format!("shape-{shape}"));
    }
    h.get_by_label("Shape").click();
    shot(&mut h, "shape-menu");
    h.key_press(egui::Key::Escape);
    call(&mut h, "ride.set", json!({"route": 1, "view": "nose"}));
    call(&mut h, "ride.go", json!({"share": 0.15}));
    shot(&mut h, "shape-flown");
}

/// A wire drawn in CAD beside its part, and a file with two curves.
#[test]
#[ignore = "pictures: needs MURMEL_RIDE_FILE, MURMEL_RIDE_OUT and a GPU or lavapipe"]
fn route_file_pictures() {
    let mut h = window();
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-fixtures/step");
    let part = dir.join("path_and_box.step");
    call(&mut h, "mesh.open", json!({ "path": part }));
    call(&mut h, "geometry.set", json!({"look": "see_through"}));
    h.state_mut().load_route(&part);
    shot(&mut h, "file-cad-wire");
    h.state_mut().load_route(&dir.join("path_rings_inch.step"));
    shot(&mut h, "file-two-curves");
    // The window's, after the menu bar's.
    if let Some(b) = h.get_all_by_label("File").last() {
        b.click();
    }
    shot(&mut h, "file-menu");
}

/// A flight recorded round the model by an unsteady hand: while it is
/// recorded, the path it leaves, and the ride along it.
#[test]
#[ignore = "pictures: needs MURMEL_RIDE_FILE, MURMEL_RIDE_OUT and a GPU or lavapipe"]
fn route_record_pictures() {
    let mut h = window();
    h.key_press_modifiers(egui::Modifiers::ALT, egui::Key::F);
    h.run_steps(3);
    h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::R);
    let far = h.state().session.camera.distance;
    for i in 0..90 {
        let shake = (f64::from(i) * 2.3).sin();
        let c = &mut h.state_mut().session.camera;
        c.yaw_deg += 1.6 + 0.6 * shake;
        c.pitch_deg += 0.25 * (f64::from(i) / 9.0).cos();
        c.distance = far * (1.0 - 0.004 * f64::from(i) + 0.004 * shake);
        h.run_steps(1);
    }
    shot(&mut h, "record-going");
    h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::R);
    h.run_steps(3);
    h.state_mut().session.camera.distance = 2.2 * far;
    shot(&mut h, "record-path");
    call(&mut h, "ride.set", json!({"route": 1, "seconds": 20}));
    call(&mut h, "ride.go", json!({"share": 0.5}));
    shot(&mut h, "record-ride");
}

#[test]
#[ignore = "pictures: needs MURMEL_RIDE_FILE, MURMEL_RIDE_OUT and a GPU or lavapipe"]
fn ride_pictures() {
    let mut h = window();
    call(
        &mut h,
        "stream.set",
        json!({"seed": "line", "count": 60, "look": "tubes"}),
    );
    call(&mut h, "geometry.set", json!({"look": "faces"}));
    call(&mut h, "display.render_mode", json!({"mode": "shaded"}));
    call(&mut h, "display.color_by", json!({"by": "solid"}));
    call(&mut h, "ride.set", json!({"seconds": 20}));
    call(&mut h, "ride.stop", json!({"at": 0.35}));
    call(&mut h, "ride.stop", json!({"at": 0.6, "circle": true}));
    call(
        &mut h,
        "ride.keep",
        json!({"stop": 1, "yaw_deg": 60, "pitch_deg": -10}),
    );
    call(&mut h, "ride.keep", json!({"stop": 1, "turn": true}));
    call(&mut h, "ride.go", json!({"share": 0.25}));
    shot(&mut h, "ride-on-the-way");
    call(&mut h, "ride.go", json!({"stop": 1}));
    h.get_by_label("Stop 1").click();
    shot(&mut h, "ride-stop-menu");
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    call(&mut h, "ride.go", json!({"share": 0.7}));
    h.get_by_label("Ride settings").click();
    shot(&mut h, "ride-settings");
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    // The object in front: its menu, and each of the five.
    for (share, shape) in [
        (0.25, "jet"),
        (0.4, "propeller_plane"),
        (0.55, "paper_plane"),
        (0.7, "dart"),
        (0.85, "submarine"),
    ] {
        call(&mut h, "ride.object", json!({ "shape": shape }));
        call(&mut h, "ride.go", json!({ "share": share }));
        shot(&mut h, &format!("ride-object-{shape}"));
    }
    h.get_by_label("Object").click();
    shot(&mut h, "ride-object-menu");
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    call(&mut h, "ride.go", json!({"share": 0.25}));
    h.state_mut().open_movie();
    shot(&mut h, "ride-movie");
}
