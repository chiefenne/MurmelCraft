//! The Blocking panel, stage M1 "See" of the Blocking editor (the
//! maintainer's go of 2026-12-14; plan doc, tab "Final design"): right
//! of the viewport while a block topology of KoflCraft's block mesher is
//! open. It names the file, sets what a click picks, shows the
//! selection, lists the live check (it warns, it never takes a step
//! back), sets the look of the depth cues, lists the blocks, and has
//! Save and Close in its foot row. Every control calls a `block.*`
//! tool; a right-click on a look value keeps it as your default (kind
//! `blocking`). Stage M2 "Corners" adds the tool strip (Select, Corners,
//! Move), the list of corners with typed coordinates (BE-10), a typed
//! new corner, and Undo and Redo in the foot row. Stage M3 "Build" adds
//! Section, Extrude and Split to the strip, the ring of the next block
//! with its Clear, the cells of a new block, and for the selection the
//! cells along an edge's chain, a split there and the removal of blocks.
//!
//! The rock view (card 14, BE-58): when the pointer has rested on the
//! viewport for 2.5 s the drawn view turns a few degrees left and right
//! about its target, so the depth of the edges shows; any input stops
//! it. The camera itself does not move: picking and the saved view stay
//! as they were.

use egui::{RichText, Role, Ui, WidgetInfo};
use murmel_engine::Camera;
use murmel_engine::blocking::{Filter, Hidden, Pick, Tool};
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
        if !self.session.has_blocking() {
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
            .or_else(|| self.session.flat.as_ref().map(|f| f.path.as_path()))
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
        if let Some(r) = self.call_now("block.save", json!({})) {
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
            "block.open" | "block.new" => {
                self.show_blocking = true;
                self.show_prepare = false;
                self.patching = None;
                self.measuring = None;
            }
            "block.close" => self.show_blocking = false,
            // 2D blocks have no part of another mesh in their flat view
            "mesh.open" if self.session.flat.is_some() => self.show_blocking = false,
            "session.load" => self.show_blocking = self.session.has_blocking(),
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
        if self.session.flat.is_some() {
            self.flat_panel(ui);
            return;
        }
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
                    self.blocking_tools(ui, &mut calls);
                    self.blocking_pick_row(ui, &mut calls);
                    self.blocking_selection(ui, &mut calls);
                    self.blocking_check(ui);
                    self.blocking_look(ui, &mut calls);
                    self.blocking_blocks(ui, &mut calls);
                    self.blocking_corners(ui, &mut calls);
                });
        });
        ui.separator();
        let mut save = false;
        ui.horizontal(|ui| {
            let (undo, redo) = self.session.blocking.as_ref().map_or((0, 0), |b| {
                (b.history.undo_steps().len(), b.history.redo_steps().len())
            });
            for (tool, key, n) in [
                ("block.undo", "blocking-undo", undo),
                ("block.redo", "blocking-redo", redo),
            ] {
                let label = self.i18n.tr(key);
                let b = ui.add_enabled(n > 0, egui::Button::new(&label));
                if self.tip_as(b, tool, Some(label), None).clicked() {
                    calls.push((tool, json!({})));
                }
            }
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

    pub(crate) fn section(&self, ui: &mut Ui, key: &str) {
        let p = self.palette(ui.ctx()).clone();
        ui.add_space(6.0);
        ui.label(
            RichText::new(self.i18n.tr(key).to_uppercase())
                .small()
                .color(color(p.text_secondary)),
        );
    }

    /// The tool strip (Select, Corners, Move, Section, Extrude, Connect,
    /// Split) with what the tool does and where a click lands now.
    fn blocking_tools(&self, ui: &mut Ui, calls: &mut Vec<(&'static str, Value)>) {
        let p = self.palette(ui.ctx()).clone();
        self.section(ui, "blocking-tools");
        let Some(now) = self.session.blocking.as_ref().map(|b| b.tool) else {
            return;
        };
        ui.horizontal_wrapped(|ui| {
            for t in Tool::ALL {
                let id = format!("block.tool:{}", t.key());
                let key = self.key_of(&id);
                let mut label = self.i18n.tr(&format!("blocking-tool-{}", t.key()));
                if !key.is_empty() {
                    label = format!("{label} ({key})");
                }
                let r = ui.selectable_label(now == t, &label);
                r.widget_info(|| WidgetInfo::selected(Role::Button, true, now == t, label.clone()));
                let r = self.tip_as(r, "block.tool", Some(label.clone()), None);
                if r.clicked() && now != t {
                    calls.push(("block.tool", json!({"tool": t.key()})));
                }
            }
        });
        ui.label(
            RichText::new(self.i18n.tr(&format!("blocking-tool-{}-hint", now.key())))
                .small()
                .color(color(p.text_secondary)),
        );
        // The ring of the next block (the Corners tool): how many of the
        // eight are picked, and Clear (Esc).
        let ring = self.session.blocking.as_ref().map_or(0, |b| b.ring.len());
        if now == Tool::Corners || ring > 0 {
            ui.horizontal(|ui| {
                let line = self
                    .i18n
                    .tr_args("blocking-ring", &[("count", ring.into())]);
                let l = ui.label(RichText::new(line).small());
                self.tip(l, "block.ring");
                if ring > 0 {
                    let r = ui.small_button(self.i18n.tr("blocking-ring-clear"));
                    if self.tip(r, "block.ring").clicked() {
                        calls.push(("block.ring", json!({"corners": []})));
                    }
                }
            });
            ui.label(
                RichText::new(self.i18n.tr("blocking-ring-hint"))
                    .small()
                    .color(color(p.text_secondary)),
            );
        }
        // The Connect tool's first face (stage M4): which face, whether a
        // closed gap lies behind it (a second click on it fills the gap),
        // and Clear (Esc).
        if now == Tool::Connect {
            let first = self
                .session
                .blocking
                .as_ref()
                .and_then(|b| b.first_face().map(|f| (f, b.gap_behind(f).is_some())));
            match first {
                Some((f, gap)) => {
                    ui.horizontal(|ui| {
                        let face = format!("{}-{}-{}-{}", f[0], f[1], f[2], f[3]);
                        let line = self
                            .i18n
                            .tr_args("blocking-connect-first", &[("face", face.into())]);
                        let l = ui.label(RichText::new(line).small());
                        self.tip(l, "block.connect");
                        let r = ui.small_button(self.i18n.tr("blocking-ring-clear"));
                        if self.tip(r, "block.select").clicked() {
                            calls.push(("block.select", json!({"clear": true})));
                        }
                    });
                    if gap {
                        ui.label(
                            RichText::new(self.i18n.tr("blocking-connect-gap"))
                                .small()
                                .color(color(p.text_secondary)),
                        );
                    }
                }
                None => {
                    ui.label(
                        RichText::new(self.i18n.tr("blocking-connect-none"))
                            .small()
                            .color(color(p.text_secondary)),
                    );
                }
            }
        }
        // The cells of a new block's edges that no neighbour counts,
        // while a tool builds; right-click keeps them as your default.
        let builds = matches!(
            now,
            Tool::Corners | Tool::Section | Tool::Extrude | Tool::Connect
        );
        if let Some(cells) = self
            .session
            .blocking
            .as_ref()
            .filter(|_| builds)
            .map(|b| b.look.cells)
        {
            ui.horizontal(|ui| {
                let l = ui.label(self.i18n.tr("blocking-cells"));
                let mut v = cells;
                let r = ui
                    .add(egui::DragValue::new(&mut v).range(1..=murmel_engine::blocking::MAX_CELLS))
                    .labelled_by(l.id);
                let r = self.tip(r, "block.look");
                if r.changed() {
                    calls.push(("block.look", json!({ "cells": v })));
                }
                for r in [&r, &l] {
                    r.context_menu(|ui| {
                        if let Some(c) = self.kind_default_entries(
                            ui,
                            Kind::Blocking,
                            "cells",
                            json!({"kind": Kind::Blocking.key(), "keys": ["cells"]}),
                        ) {
                            calls.push(c);
                        }
                    });
                }
            });
        }
        if now != Tool::Select {
            let plane = match self.session.display.active_clip() {
                Some(_) => self.i18n.tr("blocking-work-plane-on"),
                None => self.i18n.tr("blocking-work-plane-off"),
            };
            ui.label(RichText::new(plane).small().color(color(p.text_secondary)));
            ui.label(
                RichText::new(self.i18n.tr("blocking-snap-keys"))
                    .small()
                    .color(color(p.text_secondary)),
            );
        }
        // The inset for new wall corners (BE-38); right-click keeps it as
        // your default.
        let Some((inset, size)) = self
            .session
            .blocking
            .as_ref()
            .map(|b| (b.look.inset, b.size()))
        else {
            return;
        };
        ui.horizontal(|ui| {
            let l = ui.label(self.i18n.tr("blocking-inset"));
            let mut v = inset;
            let size = size.max(1e-9);
            let r = ui
                .add(
                    egui::DragValue::new(&mut v)
                        .speed(1e-3 * size)
                        .range(0.0..=0.5 * size)
                        .max_decimals(4),
                )
                .labelled_by(l.id);
            let r = self.tip(r, "block.look");
            if r.changed() {
                calls.push(("block.look", json!({ "inset": v })));
            }
            for r in [&r, &l] {
                r.context_menu(|ui| {
                    if let Some(c) = self.kind_default_entries(
                        ui,
                        Kind::Blocking,
                        "inset",
                        json!({"kind": Kind::Blocking.key(), "keys": ["inset"]}),
                    ) {
                        calls.push(c);
                    }
                });
            }
        });
    }

    /// The corners (BE-10: every corner by keyboard too): the selected
    /// one with its coordinates to type and its tie, a new corner at
    /// typed coordinates, and the list of all; a click in the list
    /// selects.
    fn blocking_corners(&mut self, ui: &mut Ui, calls: &mut Vec<(&'static str, Value)>) {
        let p = self.palette(ui.ctx()).clone();
        let secondary = color(p.text_secondary);
        self.section(ui, "blocking-corners");
        let Some(b) = self.session.blocking.as_ref() else {
            return;
        };
        let corners: Vec<usize> = b
            .selection
            .iter()
            .filter_map(|p| match p {
                Pick::Corner(v) => Some(*v),
                _ => None,
            })
            .collect();
        // The selected corner's coordinates, typed or dragged: one step
        // per gesture (the drag of a value is one).
        if let [v] = corners[..]
            && let Some(at) = b.file.vertices.get(v).copied()
        {
            let head = self.i18n.tr_args("blocking-corner-at", &[("n", v.into())]);
            ui.label(RichText::new(head).small());
            let mut to = at;
            let mut changed = false;
            ui.horizontal(|ui| {
                for (k, axis) in ["x", "y", "z"].iter().enumerate() {
                    let l = ui.label(*axis);
                    let r = ui
                        .add(
                            egui::DragValue::new(&mut to[k])
                                .speed(1e-3 * b.size().max(1e-3))
                                .max_decimals(6),
                        )
                        .labelled_by(l.id);
                    let r = self.tip_as(
                        r,
                        "block.move_vertex",
                        Some(self.i18n.tr_args(
                            "blocking-corner-axis",
                            &[("n", v.into()), ("axis", (*axis).into())],
                        )),
                        None,
                    );
                    changed |= r.changed();
                }
            });
            if changed && to.iter().all(|x| x.is_finite()) {
                calls.push(("block.move_vertex", json!({"vertex": v, "to": to})));
            }
            let tie = match b.file.ties.get(&v) {
                None => self.i18n.tr("blocking-tie-free"),
                Some(t) => tie_text(&serde_json::to_value(t).unwrap_or_default(), &self.i18n),
            };
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(self.i18n.tr_args("blocking-tie", &[("tie", tie.into())]))
                        .small()
                        .color(secondary),
                );
                if b.file.ties.contains_key(&v) {
                    let r = ui.small_button(self.i18n.tr("blocking-untie"));
                    if self.tip(r, "block.set_tie").clicked() {
                        calls.push(("block.set_tie", json!({"vertex": v})));
                    }
                }
            });
        }
        if !corners.is_empty() {
            ui.horizontal_wrapped(|ui| {
                let r = ui.small_button(self.i18n.tr("blocking-corner-remove"));
                if self.tip(r, "block.remove_vertex").clicked() {
                    calls.push(("block.remove_vertex", json!({"vertices": corners})));
                }
                if let [a, c] = corners[..] {
                    let r = ui.small_button(
                        self.i18n
                            .tr_args("blocking-corner-weld", &[("a", a.into()), ("b", c.into())]),
                    );
                    if self.tip(r, "block.weld_vertices").clicked() {
                        calls.push(("block.weld_vertices", json!({"pairs": [[a, c]]})));
                    }
                }
            });
        }
        // A new corner at typed coordinates.
        let mut typed = self.block_typed;
        ui.horizontal(|ui| {
            for (k, axis) in ["x", "y", "z"].iter().enumerate() {
                let l = ui.label(*axis);
                let r = ui
                    .add(
                        egui::DragValue::new(&mut typed[k])
                            .speed(0.01)
                            .max_decimals(6),
                    )
                    .labelled_by(l.id);
                self.tip_as(
                    r,
                    "block.add_vertex",
                    Some(
                        self.i18n
                            .tr_args("blocking-new-axis", &[("axis", (*axis).into())]),
                    ),
                    None,
                );
            }
            let r = ui.small_button(self.i18n.tr("blocking-corner-add"));
            if self.tip(r, "block.add_vertex").clicked() {
                calls.push(("block.add_vertex", json!({"point": typed})));
            }
        });
        self.block_typed = typed;
        let Some(b) = self.session.blocking.as_ref() else {
            return;
        };
        let list = b.corner_list();
        const SHOWN: usize = 400;
        for c in list.iter().take(SHOWN) {
            let Some(v) = c["corner"].as_u64().map(|v| v as usize) else {
                continue;
            };
            let on = corners.contains(&v);
            let line = corner_line(c, &self.i18n);
            let r = ui.selectable_label(on, RichText::new(line.clone()).small());
            r.widget_info(|| WidgetInfo::selected(Role::Button, true, on, line.clone()));
            let r = self.tip(r, "block.select");
            if r.clicked() {
                let add = ui.input(|i| i.modifiers.shift);
                calls.push((
                    "block.select",
                    json!({"items": [format!("corner:{v}")], "add": add}),
                ));
            }
        }
        if list.len() > SHOWN {
            ui.label(
                RichText::new(format!("… {}", list.len() - SHOWN))
                    .small()
                    .color(secondary),
            );
        }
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
        // Stage M3: the cells along a selected edge's chain, a split of
        // it in the middle, and the selected blocks removed.
        let edge = b.selection.iter().find_map(|p| match p {
            Pick::Edge(e) => Some(*e),
            _ => None,
        });
        if let Some(e) = edge
            && let Some(n) = b.chain_cells(e)
        {
            ui.horizontal(|ui| {
                let l = ui.label(RichText::new(self.i18n.tr("blocking-chain-cells")).small());
                let mut v = n;
                let r = ui
                    .add(egui::DragValue::new(&mut v).range(1..=murmel_engine::blocking::MAX_CELLS))
                    .labelled_by(l.id);
                if self.tip(r, "block.set_count").changed() && v != n {
                    calls.push(("block.set_count", json!({"edge": e, "cells": v})));
                }
                for (key, by) in [("blocking-fewer", -1), ("blocking-more", 1)] {
                    let label = self.i18n.tr(key);
                    let glyph = if by < 0 { "−" } else { "+" };
                    let r = ui.add_enabled(by > 0 || n > 1, egui::Button::new(glyph).small());
                    r.widget_info(|| WidgetInfo::labeled(Role::Button, true, label.clone()));
                    if self
                        .tip_as(r, "block.set_count", Some(label), None)
                        .clicked()
                    {
                        calls.push(("block.set_count", json!({"edge": e, "by": by})));
                    }
                }
            });
            let r = ui.small_button(self.i18n.tr("blocking-split"));
            if self.tip(r, "block.split_block").clicked() {
                calls.push(("block.split_block", json!({"edge": e, "at": 0.5})));
            }
        }
        let blocks: Vec<usize> = b
            .selection
            .iter()
            .filter_map(|p| match p {
                Pick::Block(k) => Some(*k),
                _ => None,
            })
            .collect();
        if !blocks.is_empty() {
            let label = self
                .i18n
                .tr_args("blocking-remove-blocks", &[("count", blocks.len().into())]);
            let r = ui.small_button(label);
            if self.tip(r, "block.remove_block").clicked() {
                calls.push(("block.remove_block", json!({ "blocks": blocks })));
            }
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
        } else {
            let head = self
                .i18n
                .tr_args("blocking-check-issues", &[("count", c.issues.len().into())]);
            let r = ui.label(RichText::new(head).small().color(color(p.status_warn)));
            self.tip(r, "block.check");
            for i in &c.issues {
                ui.label(RichText::new(format!("• {}", i.message)).small());
            }
        }
        // The tie check: warnings and hints, never a failure.
        let off = c.ties.iter().filter(|i| i.kind == "tie").count();
        if off > 0 {
            let head = self
                .i18n
                .tr_args("blocking-check-ties", &[("count", off.into())]);
            let r = ui.label(RichText::new(head).small().color(color(p.status_warn)));
            self.tip(r, "block.check");
        }
        for i in &c.ties {
            let text = RichText::new(format!("• {}", i.message)).small();
            ui.label(if i.kind == "tie" {
                text
            } else {
                text.color(color(p.text_secondary))
            });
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

/// A tie as the panel names it: what it is on, and of which surface.
fn tie_text(t: &Value, i18n: &crate::i18n::I18n) -> String {
    let surface = t["surface"].as_str().unwrap_or("").to_string();
    match t["on"].as_str().unwrap_or("") {
        "line" => i18n.tr_args(
            "blocking-tie-line",
            &[
                ("line", t["line"].as_u64().unwrap_or(0).into()),
                ("surface", surface.into()),
            ],
        ),
        "fixed" if t["at"] == "triangle_corner" => i18n.tr_args(
            "blocking-tie-triangle-corner",
            &[("surface", surface.into())],
        ),
        "fixed" => i18n.tr_args("blocking-tie-line-corner", &[("surface", surface.into())]),
        _ => i18n.tr_args("blocking-tie-wall", &[("surface", surface.into())]),
    }
}

/// One corner of the list: its number, coordinates, tie, and whether a
/// block uses it.
fn corner_line(c: &Value, i18n: &crate::i18n::I18n) -> String {
    let at: Vec<String> = c["at"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_f64())
                .map(|x| format!("{x:.4}"))
                .collect()
        })
        .unwrap_or_default();
    let mut parts = vec![format!("{} ({})", c["corner"], at.join(", "))];
    if !c["tie"].is_null() {
        parts.push(tie_text(&c["tie"], i18n));
    }
    if c["blocks"].as_array().is_some_and(|b| b.is_empty()) {
        parts.push(i18n.tr("blocking-corner-loose"));
    }
    parts.join(" · ")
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
