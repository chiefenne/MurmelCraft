//! Pictures of graded porous structures in the window (not checks): the
//! whole window drawn with wgpu (lavapipe on Linux), as
//! `readme_pictures`. `MURMEL_POROUS_OUT` names the folder the PNGs go
//! to; the guide's picture is one of them.

use egui_kittest::Harness;
use serde_json::{Value, json};

use crate::app::MurmelApp;
use crate::porous_grading_panel::Part;

fn window() -> Harness<'static, MurmelApp> {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .with_pixels_per_point(2.0)
        .with_render_cursor(false)
        .wgpu()
        .build_eframe(|cc| {
            let mut app = MurmelApp::new(cc, None).unwrap();
            app.show_props = false;
            app.show_tree = false;
            app.session.config_dir = None;
            app.bridge_path = None;
            app
        });
    h.run_steps(3);
    h
}

fn call(h: &mut Harness<'static, MurmelApp>, id: &str, input: Value) {
    let r = h.state_mut().call_envelope(id, input.clone());
    assert!(r.ok(), "{id} {input}: {:?}", r.diagnostics);
}

/// Graded structures, each with the part of the panel that made it.
#[test]
#[ignore = "pictures: needs MURMEL_POROUS_OUT and a GPU or lavapipe"]
fn graded_structures() {
    let out = std::path::PathBuf::from(std::env::var("MURMEL_POROUS_OUT").unwrap());
    let only = std::env::var("MURMEL_POROUS_ONLY").ok();
    let can =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-fixtures/porous/can.stl");
    let line = |over: [f64; 2], from: f64, to: f64| json!({"kind": "linear", "over": over, "from": from, "to": to});
    type Scene = (&'static str, Part, Vec<(&'static str, Value)>);
    let scenes: Vec<Scene> = vec![
        (
            "walls",
            Part::Walls,
            vec![
                (
                    "porous.set",
                    json!({"cell": 5.0, "wall": 0.5, "cells": [8, 3, 4]}),
                ),
                (
                    "porous.grade",
                    json!({"thickness": {"x": line([0.0, 40.0], 0.6, 3.0)}}),
                ),
            ],
        ),
        (
            "cells",
            Part::Cells,
            vec![
                (
                    "porous.set",
                    json!({"cell": 6.0, "wall": 0.5, "cells": [7, 3, 4]}),
                ),
                (
                    "porous.grade",
                    json!({"cell": {"x": {"kind": "table",
                    "points": [[0.0, 1.0], [16.0, 0.45], [28.0, 0.45], [42.0, 1.2]]}}}),
                ),
            ],
        ),
        (
            "blend",
            Part::Blend,
            vec![
                (
                    "porous.set",
                    json!({"cell": 5.0, "wall": 0.6, "cells": [8, 3, 4]}),
                ),
                (
                    "porous.grade",
                    json!({"blend": {"type": "schwarz_p",
                    "weight": {"x": {"kind": "smooth", "over": [10.0, 30.0], "from": 0.0, "to": 1.0}}}}),
                ),
            ],
        ),
        (
            "round",
            Part::Cells,
            vec![
                (
                    "porous.set",
                    json!({"cell": 5.0, "wall": 0.5, "cells": [4, 4, 3]}),
                ),
                (
                    "porous.grade",
                    json!({"around": 16, "thickness": {"r": line([5.0, 20.0], 0.7, 1.8)}}),
                ),
            ],
        ),
        (
            "field",
            Part::Cells,
            vec![
                (
                    "porous.set",
                    json!({"cell": 6.0, "wall": 0.5, "cells": [6, 6, 3]}),
                ),
                (
                    "porous.grade",
                    json!({
                    "datums": [{"name": "spot", "point": [18.0, 18.0, 18.0]}],
                    "cell": {"formula": "0.5 + 0.7 * smoothstep(0, 24, d_spot)"}}),
                ),
            ],
        ),
        (
            "housing",
            Part::Walls,
            vec![
                ("porous.house", json!({"path": can})),
                (
                    "porous.grade",
                    json!({"thickness": {"formula": "1 + 2 * exp(-d_housing / 3)"}}),
                ),
                ("porous.set", json!({"show": "solid"})),
                ("clip.set", json!({"axis": "y"})),
            ],
        ),
    ];
    for (name, part, calls) in scenes {
        if only.as_deref().is_some_and(|o| o != name) {
            continue;
        }
        let mut h = window();
        call(&mut h, "porous.new", json!({"family": "tpms"}));
        for (tool, input) in calls {
            call(&mut h, tool, input);
        }
        call(&mut h, "view.standard", json!({"view": "front_right_top"}));
        call(&mut h, "view.fit", json!({}));
        h.state_mut().porous.grading.part = part;
        h.state_mut().open_porous_grading();
        h.run_steps(8);
        assert_eq!(h.state().porous.error, None);
        let file = out.join(format!("{name}.png"));
        h.render().unwrap().save(&file).unwrap();
        eprintln!("wrote {}", file.display());
    }
}
