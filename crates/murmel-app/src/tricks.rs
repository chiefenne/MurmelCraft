//! Tips and tricks: a small window with one trick at a time (the
//! maintainer's wish of 2026-12-25). A new one shows when the window
//! starts empty, until switched off (`settings.set_help`), and leaves by
//! itself when something is opened; Help ▸ Tips and tricks brings it
//! back. The first one says that the beer glass exists, which is not the
//! default.

use egui::{Align2, Layout, RichText, Sense, Stroke, Ui, vec2};
use murmel_busy::{Shown, Size};
use murmel_engine::settings::Indicator;
use serde_json::json;

use crate::app::MurmelApp;
use crate::style::{SEMIBOLD, color};

/// A trick: its texts are `trick-<key>-title` and `trick-<key>-text`.
/// *Try it* runs the command, and `trick-<key>-done` says what it did.
struct Trick {
    key: &'static str,
    command: Option<&'static str>,
}

const fn trick(key: &'static str, command: Option<&'static str>) -> Trick {
    Trick { key, command }
}

const TRICKS: &[Trick] = &[
    trick(BEER, Some("settings.busy:beer")),
    trick("search", Some("window.palette")),
    trick("chat", Some("window.chat")),
    trick("help", Some("window.manual")),
    trick("cube", None),
    trick("zoom", Some("window.zoom_box")),
    trick("handles", None),
    trick("measure", Some("window.measure_distance")),
    trick("defaults", None),
    trick("keys", Some("window.edit_shortcuts")),
];

/// The trick that shows the glass itself.
const BEER: &str = "beer";
/// The glass's height in it, and the window's width, points.
const GLASS: f32 = 72.0;
const WIDTH: f32 = 340.0;
/// The room for the words of a trick, points.
const TEXT: f32 = 112.0;
/// The room for the line that says what *Try it* did, points.
const DONE: f32 = 24.0;
/// How long that line stands before the next trick comes, seconds.
const DONE_SECONDS: f64 = 2.0;
/// How far the window stands from the corner of the view, points.
const MARGIN: f32 = 16.0;

/// The window's state.
#[derive(Default)]
pub(crate) struct Tricks {
    /// The trick shown.
    pub shown: Option<usize>,
    /// Whether the start had its look.
    asked: bool,
    /// Whether it came by itself, and so leaves by itself.
    by_itself: bool,
    /// When *Try it* ran the command of the trick shown.
    tried: Option<f64>,
}

impl MurmelApp {
    /// Help ▸ Tips and tricks: the trick whose turn it is.
    pub(crate) fn open_tricks(&mut self) {
        self.tricks.by_itself = false;
        self.show_trick(self.session.help.next_trick as usize);
    }

    /// Show the trick `k` and leave the one after it to the next start.
    fn show_trick(&mut self, k: usize) {
        let k = k % TRICKS.len();
        self.tricks.shown = Some(k);
        self.tricks.tried = None;
        // Without a settings folder there is nothing to remember it in.
        if self.session.config_dir.is_some() {
            let next = (k + 1) % TRICKS.len();
            self.call("settings.set_help", json!({ "next_trick": next }));
        }
    }

    /// The window, and the look at the start whether it is wanted.
    pub(crate) fn tricks_window(&mut self, ctx: &egui::Context) {
        // The question about old settings comes first.
        if self.asks_settings() {
            return;
        }
        let empty = self.opening.is_none() && !self.session.has_scene();
        if !std::mem::replace(&mut self.tricks.asked, true)
            && self.session.help.tricks
            && self.session.config_dir.is_some()
            && empty
        {
            self.show_trick(self.session.help.next_trick as usize);
            self.tricks.by_itself = true;
        }
        if self.tricks.by_itself && !empty {
            self.tricks.shown = None;
        }
        let Some(mut k) = self.tricks.shown else {
            return;
        };
        if let Some(t) = self.tricks.tried {
            let left = t + DONE_SECONDS - self.now;
            if left <= 0.0 {
                self.show_trick(k + 1);
                k = (k + 1) % TRICKS.len();
            } else {
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(left));
            }
        }
        let mut open = true;
        let corner = self.viewport_rect.right_bottom() - vec2(MARGIN, MARGIN);
        egui::Window::new(self.i18n.tr("tricks-title"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .pivot(Align2::RIGHT_BOTTOM)
            .default_pos(corner)
            // A guess lower than the window really is: with a higher one
            // the first frame pushes it over the status bar.
            .default_height(TEXT)
            .show(ctx, |ui| {
                ui.set_width(WIDTH);
                self.trick(ui, k);
            });
        if !open {
            self.tricks.shown = None;
        }
    }

    fn trick(&mut self, ui: &mut Ui, k: usize) {
        let t = &TRICKS[k];
        let p = self.palette(ui.ctx());
        let secondary = color(p.text_secondary);
        let (ok, accent, ink) = (color(p.status_ok), color(p.accent), color(p.bg_app));
        let tried = self.tricks.tried.is_some();
        ui.horizontal_top(|ui| {
            if t.key == BEER {
                self.trick_glass(ui);
            }
            ui.vertical(|ui| {
                // As high as the longest, so the buttons stay in place.
                ui.set_min_height(TEXT);
                ui.label(
                    RichText::new(self.i18n.tr(&format!("trick-{}-title", t.key)))
                        .family(egui::FontFamily::Name(SEMIBOLD.into())),
                );
                ui.label(self.i18n.tr(&format!("trick-{}-text", t.key)));
            });
        });
        // The room is there before the click too, so nothing jumps.
        ui.horizontal(|ui| {
            ui.set_min_height(DONE);
            if tried {
                let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                let c = r.center();
                ui.painter().circle_filled(c, 7.5, ok);
                let tick = [vec2(-3.5, 0.0), vec2(-1.0, 2.5), vec2(3.5, -2.5)];
                ui.painter()
                    .line(tick.map(|v| c + v).to_vec(), Stroke::new(1.6, ink));
                let said = self.i18n.tr(&format!("trick-{}-done", t.key));
                ui.label(RichText::new(said).color(ok));
            }
        });
        ui.add_space(8.0);
        let mut go = None;
        ui.horizontal(|ui| {
            if ui.button(self.i18n.tr("tricks-back")).clicked() {
                go = Some(k + TRICKS.len() - 1);
            }
            if ui.button(self.i18n.tr("tricks-next")).clicked() {
                go = Some(k + 1);
            }
            let count = self.i18n.tr_args(
                "tricks-count",
                &[("n", (k + 1).into()), ("all", TRICKS.len().into())],
            );
            ui.label(RichText::new(count).small().color(secondary));
            // Only what works now: some need a mesh to look at.
            let command = t
                .command
                .and_then(|id| self.commands.iter().find(|c| c.id == id))
                .filter(|c| self.applies(c).is_ok())
                .cloned();
            if let Some(c) = command {
                ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                    let label = RichText::new(self.i18n.tr("tricks-try")).color(ink);
                    // Off until the next trick is there: a double click
                    // must not try that one too.
                    let b = ui.add_enabled(!tried, egui::Button::new(label).fill(accent));
                    if b.clicked() {
                        self.try_trick(ui.ctx(), &c);
                    }
                });
            }
        });
        self.tricks_switch(ui);
        if let Some(k) = go {
            self.show_trick(k);
        }
    }

    /// *Try it*: run the command and say so; the next trick follows. A
    /// command that failed has its message in the status bar, and the
    /// trick stays.
    fn try_trick(&mut self, ctx: &egui::Context, c: &murmel_tools::commands::Command) {
        // These commands close again what is open already.
        let open = match c.id.as_str() {
            "window.chat" => self.show_chat,
            "window.manual" => self.help_view.is_some(),
            "window.zoom_box" => self.zoom_armed,
            "window.measure_distance" => self
                .measuring
                .as_ref()
                .is_some_and(|m| m.mode == crate::measure::Mode::Distance),
            _ => false,
        };
        if !open {
            self.run_command(ctx, c);
        }
        // The glass that could not be turned on. One that holds for this
        // session only (no settings folder) is on.
        if c.id == "settings.busy:beer" && self.session.busy.indicator != Indicator::Beer {
            return;
        }
        self.tricks.tried = Some(self.now);
        ctx.request_repaint();
    }

    /// The glass of the first trick, filling as it does while work goes
    /// on, and full once it was tried; the text beside it says what it is.
    fn trick_glass(&self, ui: &mut Ui) {
        let (rect, _) = ui.allocate_exact_size(Size::of_height(GLASS), Sense::hover());
        let motion = self.session.busy.motion;
        let full = self.tricks.tried.map(|_| 1.0);
        let s = Shown::inline(full, self.now, motion);
        let dark = self.dark(ui.ctx());
        self.paint_indicator(
            Indicator::Beer,
            ui.painter(),
            rect.center(),
            GLASS,
            &s,
            dark,
        );
        if motion {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs_f64(
                    murmel_busy::FRAME_SECONDS,
                ));
        }
    }

    /// Whether a trick shows at the start, in the window and in Settings.
    pub(crate) fn tricks_switch(&mut self, ui: &mut Ui) {
        let mut on = self.session.help.tricks;
        if ui.checkbox(&mut on, self.i18n.tr("tricks-start")).changed() {
            self.call("settings.set_help", json!({ "tricks": on }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    fn window(dir: &std::path::Path) -> Harness<'static, MurmelApp> {
        let dir = dir.to_path_buf();
        let mut h = Harness::builder()
            .with_size(egui::vec2(1200.0, 800.0))
            .build_eframe(move |cc| {
                let mut app = MurmelApp::new(cc, None).unwrap();
                app.bridge_path = None;
                app.session.spacemouse.enabled = false;
                app.session.help = Default::default();
                app.session.busy = Default::default();
                app.session.config_dir = Some(dir);
                app
            });
        h.run_steps(3);
        h
    }

    /// Invariant (the maintainer's wish of 2026-12-25): the plain ring is
    /// the default, and the first start offers the beer glass, which
    /// *Try it* turns on; the next start would show the next trick; the
    /// box ends it; opening something takes the window away. Breaks when
    /// the glass becomes the default again, when the trick loses its
    /// command, or when the window stays in front of a mesh.
    #[test]
    fn the_first_trick_offers_the_beer_glass() {
        let dir = std::env::temp_dir().join(format!("murmel-tricks-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut h = window(&dir);
        assert_eq!(h.state().session.busy.indicator, Indicator::Ring);
        h.get_by_label("A beer while you wait?");
        assert_eq!(h.state().session.help.next_trick, 1);
        h.get_by_label("Try it").click();
        h.run_steps(2);
        assert_eq!(h.state().session.busy.indicator, Indicator::Beer);
        h.get_by_label("Next").click();
        h.run_steps(2);
        h.get_by_label("One field for everything");
        h.get_by_label("Show a trick when MurmelCraft starts")
            .click();
        h.run_steps(2);
        let kept = std::fs::read_to_string(dir.join("settings.toml")).unwrap();
        assert!(kept.contains("tricks = false"), "{kept}");
        assert!(kept.contains("indicator = \"beer\""), "{kept}");
        h.state_mut().call("porous.new", json!({"family": "tpms"}));
        h.run_steps(2);
        assert_eq!(h.state().tricks.shown, None, "gone once something shows");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Invariant (the maintainer's wish of 2027-01-01): *Try it* says at
    /// once what it did, cannot be clicked twice, and the next trick
    /// follows by itself; what was open already stays open. Breaks when a
    /// click on *Try it* leaves the window as it was, or when it toggles
    /// the chat shut.
    #[test]
    fn try_it_says_so_and_goes_on() {
        let dir = std::env::temp_dir().join(format!("murmel-tricks-try-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut h = window(&dir);
        let chat = TRICKS.iter().position(|t| t.key == "chat").unwrap();
        for open in [false, true] {
            h.state_mut().show_chat = open;
            h.state_mut().show_trick(chat);
            h.run_steps(2);
            let done = h.state().i18n.tr("trick-chat-done");
            assert!(h.query_by_label(&done).is_none());
            h.get_by_label("Try it").click();
            h.run_steps(2);
            assert!(h.state().show_chat, "was open: {open}");
            h.get_by_label(&done);
            h.get_by_label("Try it").click();
            h.run_steps(2);
            assert!(h.state().show_chat, "a second click does nothing");
            assert_eq!(h.state().tricks.shown, Some(chat));
            let end = h.state().now + DONE_SECONDS + 0.5;
            while h.state().now < end {
                h.run_steps(1);
            }
            assert_eq!(h.state().tricks.shown, Some(chat + 1));
            assert!(h.query_by_label(&done).is_none());
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Invariant: every trick has its texts, names a command that exists
    /// and shows every key it speaks of. Breaks when a command or a text
    /// is renamed; the text checks elsewhere see only whole keys written
    /// in the code.
    #[test]
    fn every_trick_is_whole() {
        let dir = std::env::temp_dir().join(format!("murmel-tricks-all-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut h = window(&dir);
        for t in TRICKS {
            let said = |h: &Harness<'_, MurmelApp>, part: &str| {
                let key = format!("trick-{}-{part}", t.key);
                let said = h.state().i18n.tr(&key);
                assert!(said != key && !said.contains('$'), "{key}: {said}");
                said
            };
            for part in ["title", "text"] {
                h.get_by_label(&said(&h, part));
            }
            if let Some(id) = t.command {
                assert!(h.state().commands.iter().any(|c| c.id == id), "{id}");
                said(&h, "done");
            }
            h.get_by_label("Next").click();
            h.run_steps(2);
        }
        assert_eq!(h.state().tricks.shown, Some(0), "round again");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
