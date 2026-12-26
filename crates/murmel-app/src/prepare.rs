//! The Prepare for meshing panel (the maintainer's cards of 2026-12-10,
//! `docs/prepare-for-meshing.md`): right of the viewport, a step bar
//! (Flow space for a STEP file, `crate::flow_space_step`; Heal, Patches, Edges, Small features, Check; any step opens with a click,
//! Next goes on), the step's own controls with its Auto, and a foot row
//! with Undo, Redo, Save and Next. The Patches step is the patch editor
//! (`crate::patching`); Edges and Small features are the feature lines
//! of the crate shared with KoflCraft (`crate::lines_step`). Every
//! button calls a `prepare.*`, `patch.*`, `edge.*` or `feature.*` tool.

use egui::{Align2, Color32, FontId, Rect, RichText, Role, Sense, Stroke, Ui, WidgetInfo, vec2};
use murmel_engine::prepare::{self, State, Status, Step};
use murmel_mesh::units::Units;
use serde_json::json;

use crate::app::MurmelApp;
use crate::style::color;

/// The status as the panel read it, and for which model state.
pub type StatusCache = (
    (u64, u64, bool, Option<std::path::PathBuf>, bool, u64),
    Status,
);

/// The height of the foot row.
const FOOT: f32 = 40.0;

impl MurmelApp {
    /// Shift + B: open the panel, or close it. On the Patches step it
    /// starts the pick mode first (as Shift + B did before the panel had
    /// steps, and the panel opens by itself on an STL), so a second press
    /// closes the panel. On a volume mesh it says why nothing opens.
    pub(crate) fn toggle_prepare(&mut self) {
        if !self.patch_surface() {
            self.notice = Some(self.i18n.tr("menu-needs-surface"));
            self.notice_since = None;
            return;
        }
        let picking = self.patching.is_some();
        if self.show_prepare && (self.prepare_step != Step::Patches || picking) {
            self.show_prepare = false;
            self.patching = None;
            self.stop_flow_pick();
            return;
        }
        self.open_prepare(self.prepare_step);
        if self.prepare_step == Step::Patches && !picking {
            self.toggle_patching();
        }
    }

    /// Open the panel at `step`. The pick mode belongs to the Patches
    /// step, so another step stops it.
    pub(crate) fn open_prepare(&mut self, step: Step) {
        // Only a STEP file has a flow space step.
        let step = match step {
            Step::FlowSpace if self.session.step_model().is_none() => step.next(),
            s => s,
        };
        self.show_prepare = true;
        self.prepare_step = step;
        if step != Step::Patches {
            self.patching = None;
            self.patch_drag = None;
        }
        if step != Step::FlowSpace {
            self.stop_flow_pick();
        }
    }

    /// Save (the foot row, Ctrl + S while the panel is open): the surface
    /// file written last or opened, else a file dialog.
    pub(crate) fn prepare_save(&mut self) {
        if !self.patch_surface() {
            return;
        }
        let st = self.prepare_status();
        if st.flow.is_some_and(|f| !f.openings.is_empty()) {
            self.flow_save();
            return;
        }
        if st.file.path.is_none() {
            self.patch_save_dialog();
            return;
        }
        if let Some(r) = self.call_now("prepare.save", json!({})) {
            let name = r["files"][0]
                .as_str()
                .and_then(|p| std::path::Path::new(p).file_name())
                .map(|f| f.to_string_lossy().into_owned())
                .unwrap_or_default();
            self.notice = Some(self.i18n.tr_args("prepare-saved", &[("name", name.into())]));
            self.notice_since = None;
        }
    }

    /// The panel's status, read again when the model or its patches
    /// changed (building it without an editor finds every facet's
    /// geometry, too much for each frame).
    pub(crate) fn prepare_status(&mut self) -> Status {
        let e = self.session.patches.as_ref();
        let key = (
            self.session.surface_revision,
            e.map_or(0, |e| e.state()),
            e.is_some_and(|e| e.unsaved()),
            e.and_then(|e| e.saved_to.clone())
                .or_else(|| self.session.mesh.as_ref().map(|m| m.path.clone())),
            self.session.flow_measured(),
            self.session.heal_count(),
        );
        if let Some((k, st)) = &self.prepare_cache
            && *k == key
        {
            return st.clone();
        }
        let st = prepare::status(&self.session);
        // the status may have checked the surface just now
        let key = (key.0, key.1, key.2, key.3, key.4, self.session.heal_count());
        self.prepare_cache = Some((key, st.clone()));
        st
    }

    /// The panel: title, step bar, the step, the foot row.
    pub(crate) fn prepare_panel(&mut self, ui: &mut Ui) {
        let p = self.palette(ui.ctx()).clone();
        let secondary = color(p.text_secondary);
        let st = self.prepare_status();
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(self.i18n.tr("prepare-title").to_uppercase())
                    .small()
                    .color(secondary),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let b = ui.small_button(self.i18n.tr("patch-panel-close"));
                if self.tip(b, "window.prepare").clicked() {
                    self.show_prepare = false;
                    self.patching = None;
                    self.stop_flow_pick();
                }
            });
        });
        self.step_bar(ui, &st);
        ui.separator();
        if !st.surface {
            ui.label(
                RichText::new(self.i18n.tr("prepare-no-surface"))
                    .small()
                    .color(secondary),
            );
            return;
        }
        self.unit_row(ui);
        let body = (ui.available_height() - FOOT).max(120.0);
        let width = ui.available_width();
        ui.allocate_ui(vec2(width, body), |ui| {
            ui.set_min_height(body);
            self.step_head(ui, &st);
            match self.prepare_step {
                // its openings can be more than the panel is high
                Step::FlowSpace => {
                    egui::ScrollArea::vertical()
                        .id_salt("flow-space-step")
                        .auto_shrink(false)
                        .show(ui, |ui| self.flow_space_step(ui, &st));
                }
                Step::Heal => {
                    egui::ScrollArea::vertical()
                        .id_salt("heal-step")
                        .auto_shrink(false)
                        .show(ui, |ui| self.heal_step(ui, &st));
                }
                Step::Patches => {
                    ui.label(
                        RichText::new(self.i18n.tr("prepare-patches-lead"))
                            .small()
                            .color(secondary),
                    );
                    self.patch_panel(ui);
                }
                Step::Edges => self.edges_step(ui, &st),
                Step::SmallFeatures => self.small_step(ui, &st),
                Step::Check => self.check_step(ui, &st),
            }
        });
        ui.separator();
        self.prepare_foot(ui, &st);
    }

    /// The unit of the model's numbers and how large the model is: an STL
    /// says no unit, so it is chosen here. A STEP file is in metres.
    fn unit_row(&mut self, ui: &mut Ui) {
        let secondary = color(self.palette(ui.ctx()).text_secondary);
        let Some(m) = &self.session.mesh else {
            return;
        };
        let (unit, b) = (m.unit(), m.mesh.bounds());
        let fixed = m.mesh.metadata.contains_key("step_sha256");
        let size = [0, 1, 2].map(|k| crate::heal_step::short(b.max[k] - b.min[k]));
        let name = |s: &Self, u: Units| s.i18n.tr(&format!("unit-{}", u.name()));
        ui.horizontal(|ui| {
            let label = self.i18n.tr("prepare-unit");
            ui.label(RichText::new(&label).small().color(secondary));
            if fixed {
                ui.label(RichText::new(name(self, unit)).small().color(secondary));
            } else {
                let mut choice = unit;
                let r = egui::ComboBox::from_id_salt("model-unit")
                    .selected_text(name(self, unit))
                    .show_ui(ui, |ui| {
                        for u in Units::ALL {
                            ui.selectable_value(&mut choice, u, name(self, u));
                        }
                    });
                let r = self.tip_as(r.response, "prepare.set_unit", Some(label.clone()), None);
                r.widget_info(|| WidgetInfo::labeled(Role::ComboBox, true, label.clone()));
                if choice != unit {
                    self.call("prepare.set_unit", json!({ "unit": choice }));
                }
            }
            let text = format!("{} × {} × {} {}", size[0], size[1], size[2], unit.name());
            ui.label(RichText::new(text).small().color(secondary));
        });
    }

    /// The model's steps side by side (six for a STEP file, else five), each with its state: a number (not
    /// done), a tick (done), ! (needs a look), ✕ (stops the mesh); with
    /// no surface model every step is dimmed.
    fn step_bar(&mut self, ui: &mut Ui, st: &Status) {
        let p = self.palette(ui.ctx()).clone();
        let gap = 2.0;
        let steps: Vec<Step> = if st.steps.is_empty() {
            Step::ALL[1..].to_vec()
        } else {
            st.steps.iter().map(|s| s.step).collect()
        };
        let count = steps.len();
        let n = count as f32;
        let w = ((ui.available_width() - (n - 1.0) * gap) / n).max(36.0);
        // the largest letters in which every word fits its step
        let words: Vec<String> = steps
            .iter()
            .map(|s| self.i18n.tr(&format!("prepare-step-{}", s.key())))
            .flat_map(|l| l.split_whitespace().map(str::to_string).collect::<Vec<_>>())
            .collect();
        let fits = |size: f32| {
            words.iter().all(|w2| {
                let font = FontId::proportional(size);
                let g = ui
                    .painter()
                    .layout_no_wrap(w2.clone(), font, Color32::WHITE);
                g.size().x <= w - 2.0
            })
        };
        let font = [11.5, 11.0, 10.5, 10.0]
            .into_iter()
            .find(|&s| fits(s))
            .unwrap_or(9.5);
        let mut chosen = None;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (i, step) in steps.into_iter().enumerate() {
                let state = st.state(step);
                let on = self.prepare_step == step;
                let (rect, resp) = ui.allocate_exact_size(vec2(w, 54.0), Sense::click());
                let label = self.i18n.tr(&format!("prepare-step-{}", step.key()));
                let said = self.i18n.tr(&format!("prepare-state-{}", state_key(state)));
                let name = self.i18n.tr_args(
                    "prepare-step-name",
                    &[
                        ("n", (i + 1).to_string().into()),
                        ("count", count.to_string().into()),
                        ("step", label.clone().into()),
                        ("state", said.into()),
                    ],
                );
                resp.widget_info(|| WidgetInfo::selected(Role::Tab, true, on, name.clone()));
                let resp = self.tip_as(resp, "window.prepare", Some(label.clone()), None);
                if resp.clicked() {
                    chosen = Some(step);
                }
                let painter = ui.painter_at(rect);
                if on || resp.hovered() {
                    painter.rect_filled(rect, 6.0, color(p.bg_raised));
                }
                if on {
                    painter.line_segment(
                        [
                            rect.left_bottom() + vec2(4.0, -1.0),
                            rect.right_bottom() + vec2(-4.0, -1.0),
                        ],
                        Stroke::new(2.0, color(p.accent)),
                    );
                }
                let dim = state == State::None;
                let text = if dim {
                    color(p.text_secondary).gamma_multiply(0.7)
                } else if on {
                    color(p.text_primary)
                } else {
                    color(p.text_secondary)
                };
                let c = rect.center_top() + vec2(0.0, 12.0);
                mark(&painter, c, i + 1, state, &p, text);
                let galley = painter.layout(label, FontId::proportional(font), text, w - 1.0);
                let at = egui::pos2(rect.center().x - galley.size().x / 2.0, rect.top() + 24.0);
                painter.galley(at, galley, text);
            }
        });
        if let Some(s) = chosen {
            self.open_prepare(s);
        }
    }

    /// The step's title and its Auto. Auto of Edges and Small features
    /// proposes for the cell size typed in the Edges step (or the one
    /// stored); without one it says so.
    fn step_head(&mut self, ui: &mut Ui, st: &Status) {
        let p = self.palette(ui.ctx()).clone();
        let step = self.prepare_step;
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(self.i18n.tr(&format!("prepare-step-{}", step.key())))
                    .size(14.0)
                    .color(color(p.text_primary)),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let label = self.i18n.tr("prepare-auto");
                let typed = self
                    .lines
                    .cell
                    .trim()
                    .parse::<f64>()
                    .ok()
                    .filter(|c| *c > 0.0);
                let stored = st.edges.as_ref().and_then(|e| e.cell_size);
                let lines_step = matches!(step, Step::Edges | Step::SmallFeatures);
                // the likely openings are those of one solid part (FS-09)
                let flow = step == Step::FlowSpace;
                let solid = st.flow.as_ref().is_some_and(|f| !f.parts.is_empty());
                // Heal's Auto: the safe repairs, while there are some
                let heal = st.heal.as_ref();
                let safe = heal.is_some_and(|h| h.repairable && (h.safe > 0 || !h.checked));
                let ready = st.surface
                    && (step != Step::Heal || safe)
                    && (!lines_step || typed.or(stored).is_some())
                    && (!flow || solid);
                let b = ui.add_enabled(
                    ready,
                    egui::Button::new(RichText::new(&label).color(color(p.bg_app)))
                        .fill(color(p.accent)),
                );
                let line = if step == Step::Heal {
                    Some(self.i18n.tr(match heal {
                        Some(h) if !h.repairable => "heal-step-file",
                        _ if safe => "heal-auto-tip",
                        _ => "heal-auto-nothing",
                    }))
                } else if flow {
                    Some(self.i18n.tr(if solid {
                        "flow-auto-tip"
                    } else {
                        "flow-no-solid"
                    }))
                } else {
                    (lines_step && !ready && st.surface)
                        .then(|| self.i18n.tr("prepare-edges-cell-needed"))
                };
                let b = self.tip_as(b, "prepare.auto", Some(label), line);
                if b.clicked() {
                    if step == Step::Heal {
                        self.call("heal.repair", json!({"repairs": "safe"}));
                    } else if flow {
                        self.flow_auto();
                    } else if lines_step && typed.is_some() {
                        let min = self
                            .lines
                            .min
                            .trim()
                            .parse::<f64>()
                            .ok()
                            .filter(|c| *c > 0.0);
                        self.edges_auto(typed, min);
                    } else {
                        let key = match step {
                            Step::Check => "all",
                            s => s.key(),
                        };
                        self.call("prepare.auto", json!({ "step": key }));
                    }
                }
            });
        });
        ui.add_space(4.0);
    }

    /// The Check step: one row per step and one for the file.
    fn check_step(&mut self, ui: &mut Ui, st: &Status) {
        let p = self.palette(ui.ctx()).clone();
        ui.label(
            RichText::new(self.i18n.tr("prepare-check-lead"))
                .small()
                .color(color(p.text_secondary)),
        );
        ui.add_space(4.0);
        let patches = st.patches.as_ref();
        let patch_line = match patches {
            Some(x) if x.without_role > 0 => self.i18n.tr_args(
                "prepare-check-patches-look",
                &[("without", crate::i18n::count(x.without_role).into())],
            ),
            Some(x) => self.i18n.tr_args(
                "prepare-check-patches-done",
                &[("patches", crate::i18n::count(x.patches).into())],
            ),
            None => String::new(),
        };
        let file_name = st
            .file
            .path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|f| f.to_string_lossy().into_owned());
        let (file_state, file_line) = match (&file_name, st.file.unsaved_changes) {
            (_, true) => (State::Look, self.i18n.tr("prepare-check-file-unsaved")),
            (Some(n), false) => (
                State::Done,
                self.i18n
                    .tr_args("prepare-check-file-saved", &[("name", n.clone().into())]),
            ),
            (None, false) => (State::Look, self.i18n.tr("prepare-check-file-none")),
        };
        let [edges, small] = self.check_rows(st);
        let heal_line = match &st.heal {
            Some(h) if h.refused => self.i18n.tr("heal-check-row-refused"),
            Some(h) if !h.checked => self.i18n.tr("heal-check-row-open"),
            Some(h) if h.items > 0 => self.i18n.tr_args(
                "heal-check-row-look",
                &[("n", crate::i18n::count(h.items).into())],
            ),
            _ => self.i18n.tr("heal-check-row-done"),
        };
        let rows = [
            (
                st.state(Step::Heal),
                self.i18n.tr("prepare-step-heal"),
                heal_line,
            ),
            (
                st.state(Step::Patches),
                self.i18n.tr("prepare-step-patches"),
                patch_line,
            ),
            edges,
            small,
            (file_state, self.i18n.tr("prepare-check-file"), file_line),
        ];
        let first = (self.flow_space_row(st).into_iter()).chain(self.flow_check_row(st));
        for (state, head, line) in first.chain(rows) {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                ui.painter()
                    .circle_filled(r.center(), 5.5, state_color(state, &p));
                ui.vertical(|ui| {
                    ui.label(RichText::new(&head).color(color(p.text_primary)));
                    ui.label(RichText::new(&line).small().color(color(p.text_secondary)));
                });
            });
            ui.add_space(2.0);
        }
        ui.add_space(6.0);
        let label = self.i18n.tr("cmd-prepare-save");
        let b = ui.button(&label);
        if self.tip(b, "window.prepare_save").clicked() {
            self.prepare_save();
        }
        self.zones_section(ui);
    }

    /// Undo, Redo, Save (with a dot for unsaved changes) and Next.
    fn prepare_foot(&mut self, ui: &mut Ui, st: &Status) {
        let p = self.palette(ui.ctx()).clone();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (id, label, enabled) in [
                ("prepare.undo", "prepare-undo", st.undo > 0),
                ("prepare.redo", "prepare-redo", st.redo > 0),
            ] {
                let text = self.i18n.tr(label);
                let b = ui.add_enabled(enabled, egui::Button::new(&text));
                if self.tip(b, id).clicked()
                    && let Some(c) = self.commands.iter().find(|c| c.id == id).cloned()
                {
                    let ctx = ui.ctx().clone();
                    self.run_command(&ctx, &c);
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let next = self.prepare_step.next();
                let text = self.i18n.tr("prepare-next");
                let b = ui.add_enabled(self.prepare_step != Step::Check, egui::Button::new(&text));
                if self.tip(b, "window.prepare").clicked() {
                    self.open_prepare(next);
                }
                let unsaved = st.file.unsaved_changes;
                let text = self.i18n.tr("prepare-save");
                let name = if unsaved {
                    self.i18n.tr("prepare-save-unsaved")
                } else {
                    text.clone()
                };
                let pad = if unsaved { "   " } else { "" };
                let b = ui.add_enabled(st.surface, egui::Button::new(format!("{pad}{text}")));
                b.widget_info(|| WidgetInfo::labeled(Role::Button, st.surface, name.clone()));
                if unsaved {
                    let r: Rect = b.rect;
                    ui.painter().circle_filled(
                        egui::pos2(r.left() + 10.0, r.center().y),
                        3.5,
                        color(p.status_warn),
                    );
                }
                if self.tip(b, "window.prepare_save").clicked() {
                    self.prepare_save();
                }
            });
        });
    }
}

fn state_key(s: State) -> &'static str {
    match s {
        State::Done => "done",
        State::Look => "look",
        State::Stop => "stop",
        State::Open => "open",
        State::None => "none",
    }
}

/// The colour of a state's dot (for the other steps' files).
pub(crate) fn step_state_color(s: State, p: &murmel_engine::theme::Palette) -> Color32 {
    state_color(s, p)
}

fn state_color(s: State, p: &murmel_engine::theme::Palette) -> Color32 {
    match s {
        State::Done => color(p.status_ok),
        State::Look => color(p.status_warn),
        State::Stop => color(p.status_error),
        State::Open | State::None => color(p.line),
    }
}

/// The mark of a step in the bar: a filled circle with a tick, ! or ✕
/// drawn as lines (no icon glyph in a name), or a ring with the step's
/// number.
fn mark(
    painter: &egui::Painter,
    c: egui::Pos2,
    n: usize,
    state: State,
    p: &murmel_engine::theme::Palette,
    text: Color32,
) {
    let r = 8.0;
    let ink = color(p.bg_app);
    match state {
        State::Done => {
            painter.circle_filled(c, r, color(p.status_ok));
            painter.line(
                vec![
                    c + vec2(-3.5, 0.0),
                    c + vec2(-1.0, 2.5),
                    c + vec2(3.5, -2.5),
                ],
                Stroke::new(1.6, ink),
            );
        }
        State::Look => {
            painter.circle_filled(c, r, color(p.status_warn));
            painter.line_segment(
                [c + vec2(0.0, -4.0), c + vec2(0.0, 1.0)],
                Stroke::new(1.8, ink),
            );
            painter.circle_filled(c + vec2(0.0, 3.6), 1.1, ink);
        }
        State::Stop => {
            painter.circle_filled(c, r, color(p.status_error));
            let s = Stroke::new(1.6, ink);
            painter.line_segment([c + vec2(-3.0, -3.0), c + vec2(3.0, 3.0)], s);
            painter.line_segment([c + vec2(-3.0, 3.0), c + vec2(3.0, -3.0)], s);
        }
        State::Open | State::None => {
            painter.circle_stroke(c, r, Stroke::new(1.0, text));
            painter.text(
                c,
                Align2::CENTER_CENTER,
                n.to_string(),
                FontId::proportional(10.5),
                text,
            );
        }
    }
}
