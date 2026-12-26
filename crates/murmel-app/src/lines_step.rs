//! The Edges and Small features steps of Prepare for meshing
//! (`docs/prepare-for-meshing.md` sections 2 to 6, the maintainer's
//! cards of 2026-12-10): the detection slider (live lines while it
//! moves, stored and proposed again when it is let go), the cell size
//! the proposal is made for, the line classes with their counts and
//! eyes, the selection with Keep (K), Relax (Shift + K) and Automatic (U), a
//! click, Shift or Ctrl click and a drag box to select lines in the
//! view, the tip of the line under the pointer, the rings at loose
//! ends; and the list of small features, those that stop the mesh
//! first, each with a jump to it (J, Shift + J), "let the mesh go over
//! it" and "back to automatic". Every control calls an `edge.*`,
//! `feature.*` or `prepare.*` tool.

use egui::{Pos2, Rect, RichText, Stroke, Ui, vec2};
use murmel_engine::Camera;
use murmel_engine::defaults::Kind;
use murmel_engine::features::{self, MAX_DETECT_DEG, MIN_DETECT_DEG};
use murmel_engine::prepare::{State, Status, Step};
use serde_json::{Value, json};

use crate::app::MurmelApp;
use crate::style::color;
use crate::viewport::ndc;

/// How near (screen pixels) a line must be to the pointer to be picked.
const PICK_PX: f64 = 7.0;

/// What the two steps keep between frames.
#[derive(Default)]
pub(crate) struct LinesUi {
    /// The slider's angle (from your defaults, then the lines found).
    pub angle: Option<f64>,
    /// The slider is being dragged: the preview shows.
    pub sliding: bool,
    /// The cell size and min size boxes as typed.
    pub cell: String,
    pub min: String,
    /// For which lines `cell` and `min` were filled in.
    pub filled_for: Option<u64>,
    /// `edge.list` as last read, and for which editor state.
    pub listing: Option<(u64, Value)>,
    /// The line under the pointer, as `edge.hover` gave it, and where.
    pub tip: Option<(Pos2, Value)>,
    /// Where the pointer was when the line under it was last asked for.
    pub asked_at: Option<(Pos2, String)>,
    /// The drag box of a line selection: start, end, and how it changes
    /// the selection.
    pub band: Option<(Pos2, Pos2, &'static str)>,
    /// The small feature J went to last (its place in the list shown).
    pub cursor: Option<usize>,
    /// Show only the small features that stop the mesh.
    pub stops_only: bool,
}

impl MurmelApp {
    /// Whether the Edges step is open on a surface model: clicks and
    /// drags in the view pick lines.
    pub(crate) fn edges_active(&self) -> bool {
        self.show_prepare && self.prepare_step == Step::Edges && self.patch_surface()
    }

    pub(crate) fn editor_state(&self) -> u64 {
        self.session.patches.as_ref().map_or(0, |e| e.state())
    }

    /// `edge.list` of the open model, read again after every edit.
    pub(crate) fn lines_listing(&mut self) -> Option<Value> {
        let state = self.editor_state() ^ (self.session.surface_revision << 20);
        if let Some((k, v)) = &self.lines.listing
            && *k == state
        {
            return Some(v.clone());
        }
        let v = self.session.edge_listing().ok()?;
        self.lines.listing = Some((state, v.clone()));
        Some(v)
    }

    /// The Edges step's controls.
    pub(crate) fn edges_step(&mut self, ui: &mut Ui, st: &Status) {
        let p = self.palette(ui.ctx()).clone();
        let secondary = color(p.text_secondary);
        ui.label(
            RichText::new(self.i18n.tr("prepare-edges-lead"))
                .small()
                .color(secondary),
        );
        ui.add_space(6.0);
        let edges = st.edges.as_ref();
        // the boxes start from what the lines were proposed with
        let state = self.editor_state();
        if self.lines.filled_for != Some(state) {
            self.lines.filled_for = Some(state);
            if let Some(c) = edges.and_then(|e| e.cell_size) {
                self.lines.cell = format_size(c);
            }
            if let (Some(m), Some(c)) = (
                edges.and_then(|e| e.min_size),
                edges.and_then(|e| e.cell_size),
            ) {
                // a min size of a sixth is the default: the box stays empty
                self.lines.min = if (m - c / 6.0).abs() <= 1e-12 * c {
                    String::new()
                } else {
                    format_size(m)
                };
            }
            if !self.lines.sliding {
                self.lines.angle = edges.map(|e| e.strong_deg);
            }
        }
        // the angle slider
        let mut angle = self.lines.angle.unwrap_or_else(|| {
            features::PrepareSettings::from_defaults(&self.session.defaults).detect_angle_deg
        });
        let label = self.i18n.tr("prepare-edges-angle");
        let mut save = None;
        let mut slider_done = false;
        ui.label(RichText::new(&label).small());
        let r = ui.add(
            egui::Slider::new(&mut angle, MIN_DETECT_DEG..=MAX_DETECT_DEG)
                .suffix("°")
                .max_decimals(0),
        );
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, &label));
        let r = self.tip(r, "edge.preview");
        if r.changed() {
            self.lines.angle = Some(angle);
            if r.dragged() {
                self.lines.sliding = true;
                self.call("edge.preview", json!({ "strong_deg": angle }));
            } else {
                slider_done = true;
            }
        }
        if r.drag_stopped() {
            slider_done = true;
        }
        let v = angle;
        r.context_menu(|ui| {
            save = self.kind_default_entries(
                ui,
                Kind::Prepare,
                "detect_angle_deg",
                json!({"kind": Kind::Prepare.key(), "values": {"detect_angle_deg": v}}),
            );
        });
        if slider_done {
            self.lines.sliding = false;
            let proposed = edges.is_some_and(|e| e.cell_size.is_some());
            let id = if proposed {
                "edge.propose"
            } else {
                "edge.detect"
            };
            self.call(id, json!({ "strong_deg": angle }));
            self.call("edge.preview", json!({"clear": true}));
        }
        if let Some((tool, input)) = save {
            self.call(tool, input);
        }
        ui.add_space(6.0);
        // the cell size of the mesh and the smallest cell in gaps
        ui.horizontal(|ui| {
            let l = self.i18n.tr("prepare-edges-cell");
            ui.label(RichText::new(&l).small());
            let r = ui.add(egui::TextEdit::singleline(&mut self.lines.cell).desired_width(70.0));
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, &l));
            let l = self.i18n.tr("prepare-edges-min");
            ui.label(RichText::new(&l).small());
            let hint = self
                .lines
                .cell
                .trim()
                .parse::<f64>()
                .ok()
                .map(|c| format_size(c / 6.0))
                .unwrap_or_default();
            let r = ui.add(
                egui::TextEdit::singleline(&mut self.lines.min)
                    .desired_width(60.0)
                    .hint_text(hint),
            );
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, &l));
        });
        let cell = self
            .lines
            .cell
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|c| *c > 0.0);
        let min = self
            .lines
            .min
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|c| *c > 0.0);
        ui.horizontal(|ui| {
            let text = self.i18n.tr("prepare-edges-propose");
            let b = ui.add_enabled(cell.is_some(), egui::Button::new(&text));
            if self.tip(b, "edge.propose").clicked() {
                self.edges_auto(cell, min);
            }
            let text = self.i18n.tr("prepare-edges-detect");
            let b = ui.button(&text);
            if self.tip(b, "edge.detect").clicked() {
                self.call("edge.detect", json!({ "strong_deg": angle }));
            }
        });
        if cell.is_none() {
            ui.label(
                RichText::new(self.i18n.tr("prepare-edges-cell-needed"))
                    .small()
                    .color(color(p.status_warn)),
            );
        }
        ui.add_space(6.0);
        let Some(e) = edges else {
            ui.label(
                RichText::new(self.i18n.tr("prepare-edges-none"))
                    .small()
                    .color(secondary),
            );
            return;
        };
        // the classes with their counts and eyes
        let t = &self.session.tokens.mesh.field;
        let rows = [
            ("keep", e.keep, color(t.edge_keep)),
            ("relax", e.relax, color(t.edge_relax)),
            ("unmarked", e.unmarked, color(t.edge_unmarked)),
            ("loose_ends", e.loose_ends, color(t.edge_loose)),
        ];
        let draw = self.session.display.edge_lines.clone();
        for (class, n, c) in rows {
            let mut on = match class {
                "keep" => draw.shown[1],
                "relax" => draw.shown[2],
                "unmarked" => draw.shown[0],
                _ => draw.loose_shown,
            };
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(22.0, 14.0), egui::Sense::hover());
                let y = r.center().y;
                if class == "loose_ends" {
                    ui.painter()
                        .circle_stroke(r.center(), 4.5, Stroke::new(1.6, c));
                } else if class == "relax" {
                    for k in 0..3 {
                        let x = r.left() + 2.0 + 7.0 * k as f32;
                        ui.painter().line_segment(
                            [Pos2::new(x, y), Pos2::new(x + 4.0, y)],
                            Stroke::new(1.4, c),
                        );
                    }
                } else {
                    let w = if class == "keep" { 3.0 } else { 1.6 };
                    ui.painter().line_segment(
                        [Pos2::new(r.left() + 2.0, y), Pos2::new(r.right() - 2.0, y)],
                        Stroke::new(w, c),
                    );
                }
                let name = self.i18n.tr_args(
                    &format!("prepare-edges-class-{class}"),
                    &[("n", crate::i18n::count(n).into())],
                );
                let r = ui.checkbox(&mut on, name);
                if self.tip(r.clone(), "edge.show").changed() {
                    self.call("edge.show", json!({"class": class, "on": on}));
                }
            });
        }
        if e.by_hand > 0 {
            ui.label(
                RichText::new(self.i18n.tr_args(
                    "prepare-edges-by-hand",
                    &[("n", crate::i18n::count(e.by_hand).into())],
                ))
                .small()
                .color(secondary),
            );
        }
        ui.add_space(6.0);
        self.selection_box(ui, &p);
    }

    /// Auto of the Edges step: the proposal for the cell size typed (and
    /// the min size, when typed), else for the one stored.
    pub(crate) fn edges_auto(&mut self, cell: Option<f64>, min: Option<f64>) {
        let mut input = json!({});
        if let Some(c) = cell {
            input["cell_size"] = json!(c);
        }
        if let Some(m) = min {
            input["min_size"] = json!(m);
        }
        if let Some(a) = self.lines.angle {
            input["strong_deg"] = json!(a);
        }
        self.call("edge.propose", input);
    }

    /// The lines selected: count, length, reason, and Keep, Relax,
    /// Automatic.
    fn selection_box(&mut self, ui: &mut Ui, p: &murmel_engine::theme::Palette) {
        let sel = self.session.display.edge_lines.selected.clone();
        let secondary = color(p.text_secondary);
        egui::Frame::NONE
            .stroke(Stroke::new(1.0, color(p.line)))
            .corner_radius(6.0)
            .inner_margin(egui::Margin::same(8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                if sel.is_empty() {
                    ui.label(
                        RichText::new(self.i18n.tr("prepare-edges-select-hint"))
                            .small()
                            .color(secondary),
                    );
                    return;
                }
                let list = self.lines_listing().unwrap_or(Value::Null);
                let length: f64 = sel
                    .iter()
                    .filter_map(|&n| list["lines"][n]["length"].as_f64())
                    .sum();
                let mut reasons: Vec<i64> = sel
                    .iter()
                    .filter_map(|&n| list["lines"][n]["reason_code"].as_i64())
                    .collect();
                reasons.sort_unstable();
                reasons.dedup();
                ui.label(self.i18n.tr_args(
                    "prepare-edges-selected",
                    &[
                        ("n", crate::i18n::count(sel.len()).into()),
                        ("length", format_size(length).into()),
                    ],
                ));
                let why = match reasons.as_slice() {
                    [one] => self.reason_words(*one),
                    _ => self.i18n.tr("prepare-edges-reasons-mixed"),
                };
                ui.label(RichText::new(why).small().color(secondary));
                ui.horizontal(|ui| {
                    for (id, key) in [
                        ("edge.set:keep", "prepare-edges-keep"),
                        ("edge.set:relax", "prepare-edges-relax"),
                        ("edge.set:auto", "prepare-edges-auto"),
                    ] {
                        let text = format!("{} ({})", self.i18n.tr(key), self.key_of(id));
                        let b = ui.button(text);
                        if self.tip(b, "edge.set").clicked()
                            && let Some(c) = self.commands.iter().find(|c| c.id == id).cloned()
                        {
                            let ctx = ui.ctx().clone();
                            self.run_command(&ctx, &c);
                        }
                    }
                });
            });
    }

    /// A reason code in words (translated).
    pub(crate) fn reason_words(&self, code: i64) -> String {
        self.i18n.tr(&format!("prepare-reason-{code}"))
    }

    /// The Small features step's controls.
    pub(crate) fn small_step(&mut self, ui: &mut Ui, st: &Status) {
        let p = self.palette(ui.ctx()).clone();
        let secondary = color(p.text_secondary);
        ui.label(
            RichText::new(self.i18n.tr("prepare-small-lead"))
                .small()
                .color(secondary),
        );
        ui.add_space(4.0);
        let Some(small) = &st.small else {
            ui.label(
                RichText::new(self.i18n.tr("prepare-small-none"))
                    .small()
                    .color(secondary),
            );
            return;
        };
        if small.stops > 0 {
            ui.label(
                RichText::new(self.i18n.tr_args(
                    "prepare-small-stops",
                    &[("n", crate::i18n::count(small.stops).into())],
                ))
                .color(color(p.status_error)),
            );
        }
        let label = self.i18n.tr_args(
            "prepare-small-stops-only",
            &[("n", crate::i18n::count(small.stops).into())],
        );
        ui.checkbox(&mut self.lines.stops_only, label);
        let rows = self.small_rows();
        if rows.is_empty() {
            ui.label(
                RichText::new(self.i18n.tr("prepare-small-empty"))
                    .small()
                    .color(secondary),
            );
            return;
        }
        egui::ScrollArea::vertical()
            .id_salt("small-features")
            .auto_shrink([false, true])
            .show(ui, |ui| {
                for (place, f) in rows.iter().enumerate() {
                    self.small_row(ui, &p, place, f);
                    ui.add_space(2.0);
                }
            });
    }

    /// The small features as the list shows them: those that stop the
    /// mesh first, then by size against the cell, smallest first.
    pub(crate) fn small_rows(&mut self) -> Vec<Value> {
        let Some(list) = self.lines_listing() else {
            return Vec::new();
        };
        let mut rows: Vec<Value> = list["small_features"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .filter(|f| !self.lines.stops_only || f["action"] == "stop")
            .collect();
        let ratio = |f: &Value| {
            f["size"].as_f64().unwrap_or(0.0) / f["cell"].as_f64().unwrap_or(1.0).max(1e-300)
        };
        rows.sort_by(|a, b| {
            let (sa, sb) = (a["action"] == "stop", b["action"] == "stop");
            sb.cmp(&sa).then(ratio(a).total_cmp(&ratio(b)))
        });
        rows
    }

    fn small_row(
        &mut self,
        ui: &mut Ui,
        p: &murmel_engine::theme::Palette,
        place: usize,
        f: &Value,
    ) {
        let number = f["number"].as_u64().unwrap_or(0) as usize;
        let stop = f["action"] == "stop";
        let by_hand = f["set"] == "by hand";
        let on = self.lines.cursor == Some(place);
        let frame = egui::Frame::NONE
            .stroke(Stroke::new(
                if on { 1.5 } else { 1.0 },
                if stop {
                    color(p.status_error)
                } else if on {
                    color(p.accent)
                } else {
                    color(p.line)
                },
            ))
            .corner_radius(6.0)
            .inner_margin(egui::Margin::same(6));
        frame.show(ui, |ui| {
            ui.set_width(ui.available_width());
            let kind = f["kind_key"].as_str().unwrap_or("");
            let size = f["size"].as_f64().unwrap_or(0.0);
            let cell = f["cell"].as_f64().unwrap_or(0.0);
            ui.label(self.i18n.tr_args(
                "prepare-small-row",
                &[
                    ("number", number.to_string().into()),
                    ("kind", self.i18n.tr(&format!("prepare-kind-{kind}")).into()),
                    ("size", format_size(size).into()),
                    ("cell", format_size(cell).into()),
                ],
            ));
            let what = if stop {
                self.i18n.tr_args(
                    "prepare-small-stop-line",
                    &[(
                        "cell",
                        format_size(f["resolve_cell_size"].as_f64().unwrap_or(size / 3.0)).into(),
                    )],
                )
            } else if f["action"] == "cap" {
                self.i18n.tr("prepare-small-cap")
            } else if let Some(c) = f["action"]["resolve"].as_f64() {
                self.i18n
                    .tr_args("prepare-small-resolve", &[("cell", format_size(c).into())])
            } else {
                self.i18n.tr("prepare-small-relax")
            };
            let ink = if stop {
                color(p.status_error)
            } else {
                color(p.text_secondary)
            };
            let what = if by_hand {
                format!("{what} {}", self.i18n.tr("prepare-small-by-hand"))
            } else {
                what
            };
            ui.label(RichText::new(what).small().color(ink));
            ui.horizontal(|ui| {
                let b = ui.small_button(self.i18n.tr("prepare-small-go"));
                if self.tip(b, "feature.go").clicked() {
                    self.lines.cursor = Some(place);
                    self.call("feature.go", json!({ "number": number }));
                }
                let relaxed = f["action"] == "relax";
                let b = ui.add_enabled(
                    !(relaxed && by_hand),
                    egui::Button::new(self.i18n.tr("prepare-small-let-go")).small(),
                );
                if self.tip(b, "feature.small").clicked() {
                    self.call("feature.small", json!({ "relax": [number] }));
                }
                let b = ui.add_enabled(
                    by_hand,
                    egui::Button::new(self.i18n.tr("prepare-small-automatic")).small(),
                );
                if self.tip(b, "feature.small").clicked() {
                    self.call("feature.small", json!({ "auto": [number] }));
                }
            });
        });
    }

    /// J and Shift + J: the next or the previous small feature of the
    /// list, framed.
    pub(crate) fn feature_step(&mut self, forward: bool) {
        // in the Heal step they walk its items
        if self.show_prepare && self.prepare_step == Step::Heal {
            self.heal_item_step(forward);
            return;
        }
        let rows = self.small_rows();
        if rows.is_empty() {
            return;
        }
        let n = rows.len();
        let place = match (self.lines.cursor, forward) {
            (None, true) => 0,
            (None, false) => n - 1,
            (Some(k), true) => (k + 1) % n,
            (Some(k), false) => (k + n - 1) % n,
        };
        self.lines.cursor = Some(place);
        if !self.show_prepare || self.prepare_step != Step::SmallFeatures {
            self.open_prepare(Step::SmallFeatures);
        }
        if let Some(number) = rows[place]["number"].as_u64() {
            self.call("feature.go", json!({ "number": number }));
        }
    }

    /// The Check step's rows of the lines and the small features.
    pub(crate) fn check_rows(&self, st: &Status) -> [(State, String, String); 2] {
        let edges = match &st.edges {
            None => self.i18n.tr("prepare-check-edges-none"),
            Some(e) if e.cell_size.is_none() => self.i18n.tr_args(
                "prepare-check-edges-detected",
                &[("n", crate::i18n::count(e.lines).into())],
            ),
            Some(e) => self.i18n.tr_args(
                "prepare-check-edges-done",
                &[
                    ("keep", crate::i18n::count(e.keep).into()),
                    ("relax", crate::i18n::count(e.relax).into()),
                ],
            ),
        };
        let small = match &st.small {
            None => self.i18n.tr("prepare-check-small-none"),
            Some(x) if x.stops > 0 => self.i18n.tr_args(
                "prepare-check-small-stop",
                &[("n", crate::i18n::count(x.stops).into())],
            ),
            Some(x) => self.i18n.tr_args(
                "prepare-check-small-done",
                &[("n", crate::i18n::count(x.features).into())],
            ),
        };
        [
            (
                st.state(Step::Edges),
                self.i18n.tr("prepare-step-edges"),
                edges,
            ),
            (
                st.state(Step::SmallFeatures),
                self.i18n.tr("prepare-step-small_features"),
                small,
            ),
        ]
    }

    // ---- the view -----------------------------------------------------------

    /// The tolerance of a line pick in units of the view's height.
    fn pick_tolerance(rect: Rect) -> f64 {
        2.0 * PICK_PX / (rect.height() as f64).max(1.0)
    }

    /// A click in the view while the Edges step is open: the line under
    /// it becomes the selection, joins it (Shift) or leaves it (Ctrl,
    /// Cmd); a click on nothing clears the selection.
    pub(crate) fn edge_click(&mut self, at: Pos2, rect: Rect, add: bool, remove: bool) {
        let mode = if add {
            "add"
        } else if remove {
            "remove"
        } else {
            "set"
        };
        self.call(
            "edge.select",
            json!({"ndc": ndc(at, rect), "tolerance": Self::pick_tolerance(rect), "mode": mode}),
        );
    }

    /// The end of a drag box in the Edges step: every line with a point
    /// seen inside it.
    pub(crate) fn edge_band_end(&mut self, rect: Rect, slop: f64) {
        let Some((a, b, mode)) = self.lines.band.take() else {
            return;
        };
        let r = Rect::from_two_pos(a, b);
        if (r.width() as f64) < slop && (r.height() as f64) < slop {
            return;
        }
        self.call(
            "edge.select",
            json!({"box": [ndc(a, rect), ndc(b, rect)], "mode": mode}),
        );
    }

    /// The line under the pointer: outlined, with its tip. Asked again
    /// only when the pointer or the view moved.
    pub(crate) fn edge_hover_at(&mut self, rect: Rect, pointer: Option<Pos2>) {
        let has_lines = self.session.display.edge_lines.lines.is_some();
        let Some(p) = pointer.filter(|_| has_lines && self.lines.band.is_none()) else {
            if self.session.display.edge_lines.hover.is_some() {
                self.call("edge.hover", json!({}));
            }
            self.lines.tip = None;
            self.lines.asked_at = None;
            return;
        };
        let key = format!("{:?}|{}", self.session.camera, self.editor_state());
        let fresh = match &self.lines.asked_at {
            Some((q, k)) => (*q - p).length() > 1.0 || *k != key,
            None => true,
        };
        if !fresh {
            return;
        }
        self.lines.asked_at = Some((p, key));
        let r = self.call(
            "edge.hover",
            json!({"ndc": ndc(p, rect), "tolerance": Self::pick_tolerance(rect)}),
        );
        self.lines.tip = r
            .map(|r| r["line"].clone())
            .filter(|l| !l.is_null())
            .map(|l| (p, l));
    }

    /// The rings at loose ends, the drag box and the tip of the line
    /// under the pointer.
    pub(crate) fn lines_overlay(&mut self, ui: &Ui, rect: Rect, cam: &Camera, dark: bool) {
        let painter = ui.painter_at(rect);
        let palette = self.session.tokens.palette(dark).clone();
        let draw = &self.session.display.edge_lines;
        if draw.loose_shown
            && draw.preview.is_none()
            && let (Some(f), Some(m)) = (&draw.lines, &self.session.mesh)
        {
            let (origin, radius) = (m.surface.origin, m.surface.radius);
            let aspect = (rect.width() / rect.height().max(1.0)) as f64;
            let project = cam.projector(origin, radius, aspect);
            let ring = Stroke::new(1.8, color(self.session.tokens.mesh.field.edge_loose));
            for (line, ends) in f.lines.iter().zip(features::loose_ends(f)) {
                for (k, &loose) in ends.iter().enumerate() {
                    if !loose {
                        continue;
                    }
                    let point = if k == 0 {
                        line[0]
                    } else {
                        line[line.len() - 1]
                    };
                    let Some(q) = m.mesh.points.get(point as usize) else {
                        continue;
                    };
                    if let Some([x, y]) = project(*q) {
                        let at = Pos2::new(
                            rect.left() + ((x + 1.0) * 0.5) as f32 * rect.width(),
                            rect.top() + ((1.0 - y) * 0.5) as f32 * rect.height(),
                        );
                        painter.circle_stroke(at, 5.0, ring);
                    }
                }
            }
        }
        if let Some((a, b, _)) = self.lines.band {
            let accent = color(palette.accent);
            let r = Rect::from_two_pos(a, b);
            painter.rect_filled(r, 0.0, accent.gamma_multiply(0.12));
            painter.rect_stroke(r, 0.0, Stroke::new(1.5, accent), egui::StrokeKind::Middle);
        }
        if let Some((at, line)) = &self.lines.tip {
            let class = line["class"].as_str().unwrap_or("unmarked");
            let set = if line["set"] == "by hand" {
                self.i18n.tr("prepare-tip-by-hand")
            } else {
                self.i18n.tr("prepare-tip-automatic")
            };
            let text = self.i18n.tr_args(
                "prepare-tip",
                &[
                    (
                        "number",
                        line["line"].as_u64().unwrap_or(0).to_string().into(),
                    ),
                    (
                        "class",
                        self.i18n.tr(&format!("prepare-class-{class}")).into(),
                    ),
                    ("set", set.into()),
                    (
                        "length",
                        format_size(line["length"].as_f64().unwrap_or(0.0)).into(),
                    ),
                    (
                        "turn",
                        format!("{:.0}", line["mean_turn_deg"].as_f64().unwrap_or(0.0)).into(),
                    ),
                    (
                        "reason",
                        self.reason_words(line["reason_code"].as_i64().unwrap_or(0))
                            .into(),
                    ),
                ],
            );
            let galley = painter.layout(
                text,
                egui::FontId::proportional(12.0),
                color(palette.text_primary),
                280.0,
            );
            let pos = *at + vec2(14.0, 14.0);
            let bg = Rect::from_min_size(pos, galley.size()).expand(5.0);
            painter.rect_filled(bg, 4.0, color(palette.bg_panel).gamma_multiply(0.95));
            painter.rect_stroke(
                bg,
                4.0,
                Stroke::new(1.0, color(palette.line)),
                egui::StrokeKind::Middle,
            );
            painter.galley(pos, galley, color(palette.text_primary));
        }
    }
}

/// A size as the panel shows it: four significant digits.
pub(crate) fn format_size(x: f64) -> String {
    if x == 0.0 || !x.is_finite() {
        return "0".into();
    }
    let digits = (3 - x.abs().log10().floor() as i32).max(0) as usize;
    let s = format!("{x:.digits$}");
    if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        s
    }
}
