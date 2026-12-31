//! Pictures of the ride along a streamline in the window (not checks).
//! `MURMEL_RIDE_FILE` names a result with a velocity, `MURMEL_RIDE_OUT`
//! the folder.

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;

use crate::app::MurmelApp;

#[test]
#[ignore = "pictures: needs MURMEL_RIDE_FILE, MURMEL_RIDE_OUT and a GPU or lavapipe"]
fn ride_pictures() {
    let file = std::path::PathBuf::from(std::env::var("MURMEL_RIDE_FILE").unwrap());
    let out = std::path::PathBuf::from(std::env::var("MURMEL_RIDE_OUT").unwrap());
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
    let call = |h: &mut Harness<'static, MurmelApp>, id: &str, input: serde_json::Value| {
        let r = h.state_mut().call_envelope(id, input.clone());
        assert!(r.ok(), "{id} {input}: {:?}", r.diagnostics);
        h.run_steps(3);
    };
    let shot = |h: &mut Harness<'static, MurmelApp>, name: &str| {
        h.run_steps(4);
        let path = out.join(format!("{name}.png"));
        h.render().unwrap().save(&path).unwrap();
        eprintln!("wrote {}", path.display());
    };
    call(&mut h, "mesh.open", json!({ "path": file }));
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
