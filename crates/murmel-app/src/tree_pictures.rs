//! Pictures of the model tree as it is (not checks): a case with every
//! kind of row, in both themes. `MURMEL_TREE_OUT` names the folder.

use egui_kittest::Harness;
use serde_json::json;

use crate::app::MurmelApp;

fn fixture(rel: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-fixtures")
        .join(rel)
}

fn call(h: &mut Harness<'static, MurmelApp>, id: &str, input: serde_json::Value) {
    let r = h.state_mut().call_envelope(id, input.clone());
    if !r.ok() {
        eprintln!("{id} {input}: {:?}", r.diagnostics);
    }
}

fn shot(theme: &str, height: f32) {
    let out = std::path::PathBuf::from(std::env::var("MURMEL_TREE_OUT").unwrap());
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440.0, height))
        .with_pixels_per_point(2.0)
        .with_render_cursor(false)
        .wgpu()
        .build_eframe(move |cc| {
            let mut app = MurmelApp::new(cc, None).unwrap();
            app.show_props = true;
            app.session.config_dir = None;
            app.bridge_path = None;
            app.session.spacemouse = Default::default();
            app.open_path(fixture("vtkhdf/channel_fields.vtkhdf"));
            app
        });
    h.run_steps(3);
    call(&mut h, "settings.set_theme", json!({"theme": theme}));
    call(
        &mut h,
        "display.color_by",
        json!({"by": "field", "field": "pressure"}),
    );
    call(
        &mut h,
        "geometry.add",
        json!({"path": fixture("stl/cylinder.stl")}),
    );
    call(&mut h, "slice.set", json!({"axis": "x"}));
    call(&mut h, "slice.set", json!({"axis": "z", "new": true}));
    call(&mut h, "iso.set", json!({"new": true}));
    call(&mut h, "stream.set", json!({}));
    call(&mut h, "clip.set", json!({"new": true, "axis": "y"}));
    call(&mut h, "clip.set", json!({"new": true, "axis": "x"}));
    call(&mut h, "probe.add", json!({"at": {"cell": 3}}));
    call(&mut h, "probe.add", json!({"at": {"cell": 40}}));
    call(&mut h, "views.save", json!({"name": "Inlet close-up"}));
    call(&mut h, "views.save", json!({"name": "Top"}));
    call(&mut h, "select.item", json!({"item": "patch:inlet"}));
    call(&mut h, "view.fit", json!({}));
    h.run_steps(6);
    let img = h.render().unwrap();
    let path = out.join(format!("tree-now-{theme}.png"));
    img.save(&path).unwrap();
    eprintln!("wrote {}", path.display());
}

#[test]
#[ignore = "tree picture: needs MURMEL_TREE_OUT and a GPU or lavapipe"]
fn tree_now_dark() {
    shot("dark", 1700.0);
}

#[test]
#[ignore = "tree picture: needs MURMEL_TREE_OUT and a GPU or lavapipe"]
fn tree_now_light() {
    shot("light", 1700.0);
}
