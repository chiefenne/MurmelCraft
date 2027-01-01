//! Pictures of the busy indicator as it is (not checks): the glass and
//! the ring at both sizes over their levels, and the empty view while a
//! mesh opens, in both themes. `MURMEL_BUSY_OUT` names the folder.

use egui::{Pos2, pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use murmel_busy::Shown;
use murmel_engine::settings::Indicator;

use crate::app::MurmelApp;

fn out(file: &str) -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::var("MURMEL_BUSY_OUT").unwrap()).join(file)
}

fn window(theme: &str) -> Harness<'static, MurmelApp> {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1200.0, 700.0))
        .with_pixels_per_point(2.0)
        .with_render_cursor(false)
        .wgpu()
        .build_eframe(|cc| {
            let mut app = MurmelApp::new(cc, None).unwrap();
            app.session.config_dir = None;
            app.bridge_path = None;
            app.background_bytes = 0;
            app
        });
    h.run_steps(2);
    let input = serde_json::json!({ "theme": theme });
    h.state_mut().call_envelope("settings.set_theme", input);
    h.run_steps(2);
    h
}

/// Every state in a row: filling, done, emptying.
fn states() -> Vec<Shown> {
    let fill = [0.0, 0.25, 0.5, 0.8].map(|l| Shown::inline(Some(l), 0.0, true));
    let done = Shown {
        level: 1.0,
        foam: 1.0,
        red: 0.0,
        alpha: 1.0,
        known: true,
    };
    let empty = [(1.0, 0.0), (0.5, 0.0), (0.25, 0.5), (0.08, 1.0)].map(|(level, red)| Shown {
        level,
        foam: 0.2 + 0.6 * level,
        red,
        ..done
    });
    fill.into_iter().chain([done]).chain(empty).collect()
}

#[test]
#[ignore = "pictures: needs MURMEL_BUSY_OUT and a GPU or lavapipe"]
fn busy_pictures() {
    for theme in ["dark", "light"] {
        let mut h = window(theme);
        h.state_mut().busy_sheet = Some(states());
        h.run_steps(2);
        let file = out(&format!("states-{theme}.png"));
        h.render().unwrap().save(file).unwrap();
        h.state_mut().busy_sheet = None;
        h.state_mut().open_tricks();
        h.run_steps(3);
        let file = out(&format!("tricks-{theme}.png"));
        h.render().unwrap().save(file).unwrap();
        h.get_by_label("Try it").click();
        h.run_steps(3);
        let file = out(&format!("tricks-tried-{theme}.png"));
        h.render().unwrap().save(file).unwrap();
        h.state_mut().tricks = Default::default();

        let (_go, rx) = std::sync::mpsc::channel();
        h.state_mut().opening_gate = Some(rx);
        let mesh = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-fixtures/channel/foehncraft.vtu");
        h.state_mut().open_path(mesh);
        h.run_steps(10);
        let file = out(&format!("opening-{theme}.png"));
        h.render().unwrap().save(file).unwrap();
    }
}

impl MurmelApp {
    /// The states of [`states`], the glass above the ring, large and
    /// small, over the whole window.
    pub(crate) fn paint_busy_sheet(&mut self, ctx: &egui::Context) {
        let Some(all) = self.busy_sheet.take() else {
            return;
        };
        let layer = egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("busy-sheet"));
        let painter = ctx.layer_painter(layer);
        let dark = self.dark(ctx);
        let fill = crate::style::color(self.session.tokens.palette(dark).bg_panel);
        painter.rect_filled(ctx.content_rect(), 0.0, fill);
        let was = self.session.busy.indicator;
        for (row, i) in Indicator::ALL.into_iter().enumerate() {
            self.session.busy.indicator = i;
            for (k, s) in all.iter().enumerate() {
                let at: Pos2 = pos2(75.0 + 130.0 * k as f32, 120.0 + 330.0 * row as f32);
                self.paint_busy(&painter, at, 150.0, s, dark);
                self.paint_busy(&painter, at + egui::vec2(0.0, 130.0), 34.0, s, dark);
            }
        }
        self.session.busy.indicator = was;
        self.busy_sheet = Some(all);
    }
}
