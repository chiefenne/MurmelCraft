//! The Blocking panel, stage M1 "See" of the Blocking editor (the
//! maintainer's go of 2026-12-14; plan doc, tab "Final design"): right
//! of the viewport while a block topology of KoflCraft's block mesher is
//! open. It names the file, sets what a click picks, shows the
//! selection, lists the live check (it warns, it never takes a step
//! back), sets the look of the depth cues, lists the blocks, and has
//! Save and Close in its foot row. Every control calls a `block.*`
//! tool; a right-click on a look value keeps it as your default (kind
//! `blocking`). The editing tools (Corners, Section, Extrude, ...)
//! arrive with the later stages, and with them Undo and Redo.
//!
//! The rock view (card 14, BE-58): when the pointer has rested on the
//! viewport for 2.5 s the drawn view turns a few degrees left and right
//! about its target, so the depth of the edges shows; any input stops
//! it. The camera itself does not move: picking and the saved view stay
//! as they were.

use egui::{RichText, Role, Ui, WidgetInfo};
use murmel_engine::Camera;
use murmel_engine::blocking::{Filter, Hidden};
use murmel_engine::defaults::Kind;
use serde_json::{Value, json};

use crate::app::MurmelApp;
use crate::style::color;

/// Seconds the pointer rests before the view rocks (BE-58).
pub(crate) const ROCK_AFTER: f64 = 2.5;
/// How far the rock view turns each way, in degrees.
const ROCK_DEG: f64 = 5.0;
/// One swing left, right and back, in seconds.
const ROCK_PERIOD: f64 = 4.0;
/// The height of the foot row.
const FOOT: f32 = 40.0;

/// The rocked copy of `cam` at `t` seconds of rest past [`ROCK_AFTER`]:
/// a turn about the target that starts and ends at zero.
pub(crate) fn rocked(cam: &Camera, t: f64) -> Camera {
    let mut c = cam.clone();
    // eased in over the first second, so the start does not jump
    let ease = (t / 1.0).clamp(0.0, 1.0);
    let ease = ease * ease * (3.0 - 2.0 * ease);
    let yaw = ROCK_DEG * ease * (std::f64::consts::TAU * t / ROCK_PERIOD).sin();
    c.orbit(yaw, 0.0);
    c
}

impl MurmelApp {
    /// The panel shows (Prepare ▸ Blocking panel): open it, or close it;
    /// with no blocking open it asks for one.
    pub(crate) fn toggle_blocking(&mut self) {
        if self.session.blocking.is_none() {
            self.block_open_dialog();
            return;
        }
        self.show_blocking = !self.show_blocking;
        if self.show_blocking {
            self.show_prepare = false;
            self.patching = None;
        }
    }

    /// Prepare ▸ Open blocking…: a file dialog for a topo.json.
    pub(crate) fn block_open_dialog(&mut self) {
        let mut d = rfd::FileDialog::new()
            .set_title(self.i18n.tr("cmd-block-open"))
            .add_filter(self.i18n.tr("blocking-file-kind"), &["json"]);
        if let Some(dir) = self
            .session
            .blocking
            .as_ref()
            .map(|b| b.path.as_path())
            .or_else(|| self.session.mesh.as_ref().map(|m| m.path.as_path()))
            .and_then(|p| p.parent())
        {
            d = d.set_directory(dir);
        }
        if let Some(path) = d.pick_file() {
            self.call("block.open", json!({"path": path}));
        }
    }

    /// Save (the foot row, Prepare ▸ Save blocking): the file it was
    /// opened from.
    pub(crate) fn block_save(&mut self) {
        if self.session.blocking.is_none() {
            return;
        }
        if let Some(r) = self.call("block.save", json!({})) {
            let name = r["files"][0]
                .as_str()
                .and_then(|p| std::path::Path::new(p).file_name())
                .map(|f| f.to_string_lossy().into_owned())
                .unwrap_or_default();
            self.notice = Some(
                self.i18n
                    .tr_args("blocking-saved", &[("name", name.into())]),
            );
            self.notice_since = None;
        }
    }

    /// What the window does after a `block.*` call or one that changes
    /// the model: the panel opens with a blocking and closes without.
    pub(crate) fn after_block_call(&mut self, id: &str) {
        match id {
            "block.open" => {
                self.show_blocking = true;
                self.show_prepare = false;
                self.patching = None;
                self.measuring = None;
            }
            "block.close" => self.show_blocking = false,
            "session.load" => self.show_blocking = self.session.blocking.is_some(),
            _ => {}
        }
    }

    /// The camera the viewport draws: the rocked one while the view
    /// rests and the look asks for it.
    pub(crate) fn rock_camera(
        &mut self,
        ctx: &egui::Context,
        cam: Camera,
        hovered: bool,
    ) -> Camera {
        let rock =
            self.show_blocking && self.session.blocking.as_ref().is_some_and(|b| b.look.rock);
        let input = ctx.input(|i| {
            i.pointer.delta() != egui::Vec2::ZERO
                || i.pointer.any_down()
                || !i.events.is_empty()
                || i.smooth_scroll_delta != egui::Vec2::ZERO
        });
        if !rock || !hovered || input || self.drag.is_some() || self.flight.is_some() {
            self.rest_since = None;
            return cam;
        }
        let since = *self.rest_since.get_or_insert(self.now);
        let t = self.now - since - ROCK_AFTER;
        if t < 0.0 {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(-t));
            return cam;
        }
        ctx.request_repaint();
        rocked(&cam, t)
    }

    /// The panel: title, file, pick filter, selection, check, look,
    /// blocks, foot row.
    pub(crate) fn blocking_panel(&mut self, ui: &mut Ui) {
        let p = self.palette(ui.ctx()).clone();
        let secondary = color(p.text_secondary);
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(self.i18n.tr("blocking-title").to_uppercase())
                    .small()
                    .color(secondary),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let b = ui.small_button(self.i18n.tr("patch-panel-close"));
                if self.tip(b, "window.blocking").clicked() {
                    self.show_blocking = false;
                }
            });
        });
        ui.separator();
        let Some(b) = self.session.blocking.as_ref() else {
            ui.label(
                RichText::new(self.i18n.tr("blocking-none"))
                    .small()
                    .color(secondary),
            );
            return;
        };
        let name = b
            .path
            .file_name()
            .map(|f| f.to_string_lossy().into_owned())
            .unwrap_or_default();
        let line = self.i18n.tr_args(
            "blocking-file",
            &[
                ("name", name.into()),
                ("blocks", b.file.blocks.len().into()),
                ("corners", b.file.vertices.len().into()),
            ],
        );
        ui.label(RichText::new(line).color(color(p.text_primary)));
        for n in &b.notes {
            ui.label(
                RichText::new(format!("{}: {n}", self.i18n.tr("blocking-notes")))
                    .small()
                    .color(color(p.status_warn)),
            );
        }
        let body = (ui.available_height() - FOOT).max(120.0);
        let width = ui.available_width();
        let mut calls: Vec<(&'static str, Value)> = Vec::new();
        ui.allocate_ui(egui::vec2(width, body), |ui| {
            ui.set_min_height(body);
            egui::ScrollArea::vertical()
                .id_salt("blocking-body")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    self.blocking_pick_row(ui, &mut calls);
                    self.blocking_selection(ui, &mut calls);
                    self.blocking_check(ui);
                    self.blocking_look(ui, &mut calls);
                    self.blocking_blocks(ui, &mut calls);
                });
        });
        ui.separator();
        let mut save = false;
        ui.horizontal(|ui| {
            let unsaved = self.session.blocking.as_ref().is_some_and(|b| b.unsaved);
            let label = self.i18n.tr("blocking-save");
            let b = ui.button(&label);
            let line = unsaved.then(|| self.i18n.tr("blocking-unsaved"));
            if self.tip_as(b, "block.save", Some(label), line).clicked() {
                save = true;
            }
            let b = ui.button(self.i18n.tr("blocking-close"));
            if self.tip(b, "block.close").clicked() {
                calls.push(("block.close", json!({})));
            }
        });
        if save {
            self.block_save();
        }
        for (tool, input) in calls {
            self.call(tool, input);
        }
    }

    fn section(&self, ui: &mut Ui, key: &str) {
        let p = self.palette(ui.ctx()).clone();
        ui.add_space(6.0);
        ui.label(
            RichText::new(self.i18n.tr(key).to_uppercase())
                .small()
                .color(color(p.text_secondary)),
        );
    }

    /// What a click picks: anything (the front item wins, BE-61) or one
    /// kind.
    fn blocking_pick_row(&self, ui: &mut Ui, calls: &mut Vec<(&'static str, Value)>) {
        self.section(ui, "blocking-pick");
        let now = self
            .session
            .blocking
            .as_ref()
            .map_or(Filter::Any, |b| b.filter);
        ui.horizontal_wrapped(|ui| {
            for f in Filter::ALL {
                let label = self.i18n.tr(&format!("blocking-filter-{}", f.key()));
                let r = ui.selectable_label(now == f, &label);
                let r = self.tip_as(r, "block.filter", Some(label), None);
                if r.clicked() && now != f {
                    calls.push(("block.filter", json!({"filter": f.key()})));
                }
            }
        });
    }

    /// The selected items with what each is, and Clear.
    fn blocking_selection(&self, ui: &mut Ui, calls: &mut Vec<(&'static str, Value)>) {
        let p = self.palette(ui.ctx()).clone();
        self.section(ui, "blocking-selection");
        let Some(b) = self.session.blocking.as_ref() else {
            return;
        };
        if b.selection.is_empty() {
            ui.label(
                RichText::new(self.i18n.tr("blocking-selection-none"))
                    .small()
                    .color(color(p.text_secondary)),
            );
            return;
        }
        for item in b.selection.iter().take(12) {
            ui.label(RichText::new(selection_line(&b.item_json(*item))).small());
        }
        if b.selection.len() > 12 {
            ui.label(RichText::new(format!("… {}", b.selection.len() - 12)).small());
        }
        let r = ui.small_button(self.i18n.tr("blocking-selection-clear"));
        if self.tip(r, "block.select").clicked() {
            calls.push(("block.select", json!({"clear": true})));
        }
    }

    /// The live check: passed with its counts, or each issue with the
    /// blocks it names (a warning: nothing is taken back, BE-40).
    fn blocking_check(&self, ui: &mut Ui) {
        let p = self.palette(ui.ctx()).clone();
        self.section(ui, "blocking-check");
        let Some(b) = self.session.blocking.as_ref() else {
            return;
        };
        let c = &b.check;
        if c.passed {
            let line = self.i18n.tr_args(
                "blocking-check-passed",
                &[("cells", c.cells.into()), ("chains", c.chains.into())],
            );
            let r = ui.label(RichText::new(line).small().color(color(p.status_ok)));
            self.tip(r, "block.check");
            return;
        }
        let head = self
            .i18n
            .tr_args("blocking-check-issues", &[("count", c.issues.len().into())]);
        let r = ui.label(RichText::new(head).small().color(color(p.status_warn)));
        self.tip(r, "block.check");
        for i in &c.issues {
            ui.label(RichText::new(format!("• {}", i.message)).small());
        }
    }

    /// The look of the depth cues (cards 13 and 14); right-click keeps a
    /// value as your default.
    fn blocking_look(&self, ui: &mut Ui, calls: &mut Vec<(&'static str, Value)>) {
        self.section(ui, "blocking-look");
        let Some(look) = self.session.blocking.as_ref().map(|b| b.look) else {
            return;
        };
        let keep = |r: &egui::Response, key: &'static str, calls: &mut Vec<_>| {
            r.context_menu(|ui| {
                if let Some(c) = self.kind_default_entries(
                    ui,
                    Kind::Blocking,
                    key,
                    json!({"kind": Kind::Blocking.key(), "keys": [key]}),
                ) {
                    calls.push(c);
                }
            });
        };
        // the edges behind the wall: three buttons, no pulldown
        let l = ui.label(self.i18n.tr("blocking-hidden"));
        ui.horizontal_wrapped(|ui| {
            for h in Hidden::ALL {
                let label = self.i18n.tr(&format!("blocking-hidden-{}", h.key()));
                let r = ui.selectable_label(look.hidden == h, &label);
                let r = self.tip_as(r, "block.look", Some(label), None);
                if r.clicked() && look.hidden != h {
                    calls.push(("block.look", json!({"hidden": h.key()})));
                }
                keep(&r, "hidden", calls);
            }
        });
        keep(&l, "hidden", calls);
        let slider = |ui: &mut Ui,
                      calls: &mut Vec<(&'static str, Value)>,
                      label: &str,
                      key: &'static str,
                      value: f32,
                      range: std::ops::RangeInclusive<f32>,
                      step: f64| {
            ui.horizontal(|ui| {
                let l = ui.label(self.i18n.tr(label));
                let mut v = value;
                let r = ui
                    .add(egui::Slider::new(&mut v, range).step_by(step))
                    .labelled_by(l.id);
                let r = self.tip(r, "block.look");
                if r.changed() {
                    calls.push(("block.look", json!({ key: v })));
                }
                keep(&r, key, calls);
                keep(&l, key, calls);
            });
        };
        slider(ui, calls, "blocking-dim", "dim", look.dim, 0.0..=1.0, 0.05);
        slider(
            ui,
            calls,
            "blocking-fade",
            "fade",
            look.fade,
            0.0..=1.0,
            0.05,
        );
        slider(
            ui,
            calls,
            "blocking-wall",
            "wall_opacity",
            look.wall_opacity,
            0.0..=1.0,
            0.05,
        );
        slider(
            ui,
            calls,
            "blocking-line",
            "line_px",
            look.line_px,
            1.0..=6.0,
            0.5,
        );
        slider(
            ui,
            calls,
            "blocking-corner",
            "corner_px",
            look.corner_px,
            3.0..=16.0,
            1.0,
        );
        for (label, key, on) in [
            ("blocking-halos", "halos", look.halos),
            ("blocking-rock", "rock", look.rock),
        ] {
            let mut v = on;
            let r = ui.checkbox(&mut v, self.i18n.tr(label));
            let r = self.tip(r, "block.look");
            if r.changed() {
                calls.push(("block.look", json!({ key: v })));
            }
            keep(&r, key, calls);
        }
    }

    /// Each block with its cells; a click selects it.
    fn blocking_blocks(&self, ui: &mut Ui, calls: &mut Vec<(&'static str, Value)>) {
        self.section(ui, "blocking-blocks");
        let Some(b) = self.session.blocking.as_ref() else {
            return;
        };
        for (n, blk) in b.file.blocks.iter().enumerate() {
            let on = b.has(murmel_engine::blocking::Pick::Block(n));
            let line = self.i18n.tr_args(
                "blocking-block-row",
                &[
                    ("n", n.into()),
                    ("i", blk.cells[0].into()),
                    ("j", blk.cells[1].into()),
                    ("k", blk.cells[2].into()),
                ],
            );
            let r = ui.selectable_label(on, line.clone());
            r.widget_info(|| WidgetInfo::selected(Role::Button, true, on, line.clone()));
            let r = self.tip(r, "block.select");
            if r.clicked() {
                let add = ui.input(|i| i.modifiers.shift);
                calls.push((
                    "block.select",
                    json!({"items": [format!("block:{n}")], "add": add}),
                ));
            }
        }
    }
}

/// One selected item as the panel lists it: its id and what it is.
fn selection_line(v: &Value) -> String {
    let id = v["id"].as_str().unwrap_or("");
    let mut parts = vec![id.to_string()];
    if let Some(at) = v["at"].as_array() {
        let xyz: Vec<String> = at
            .iter()
            .filter_map(|c| c.as_f64())
            .map(|c| format!("{c:.4}"))
            .collect();
        parts.push(format!("({})", xyz.join(", ")));
    }
    if let Some(c) = v["curve"].as_object()
        && let Some(k) = c
            .get("kind")
            .and_then(|k| k.as_str())
            .or_else(|| c.keys().next().map(|k| k.as_str()))
    {
        parts.push(k.to_string());
    }
    if let Some(n) = v["cells"].as_u64() {
        parts.push(format!("{n} cells"));
    }
    if let Some(c) = v["cells"].as_array() {
        let c: Vec<String> = c.iter().map(|x| x.to_string()).collect();
        parts.push(format!("{} cells", c.join(" × ")));
    }
    if let Some(p) = v["patch"].as_str() {
        parts.push(p.to_string());
    }
    parts.join(" · ")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: the rock view starts at the camera as it stands and
    /// turns at most ROCK_DEG either way about the same target. Breaks if
    /// the rock jumps at its start or moves the target (the click would
    /// then pick beside the pointer).
    #[test]
    fn the_rock_turns_a_little_about_the_target() {
        let cam = Camera::default();
        let start = rocked(&cam, 0.0);
        assert!((start.yaw_deg - cam.yaw_deg).abs() < 1e-9);
        for k in 0..40 {
            let c = rocked(&cam, k as f64 * 0.1);
            assert_eq!(c.target, cam.target);
            assert!((c.yaw_deg - cam.yaw_deg).abs() <= ROCK_DEG + 1e-9);
        }
        let quarter = rocked(&cam, 1.0 + ROCK_PERIOD / 4.0 - 1.0);
        assert!((quarter.yaw_deg - cam.yaw_deg).abs() > 1.0);
    }
}
