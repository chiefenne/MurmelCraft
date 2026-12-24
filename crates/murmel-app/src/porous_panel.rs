//! The Porous structure window (plan "Porous structures in a housing",
//! stage 2, PS-38): the structure shown (a TPMS lattice or a honeycomb of
//! KoflCraft's `koflcraft.porous` file), its family, type or shape, form,
//! sizes, walls and the cells shown, each change drawn on the next frame
//! by the GPU preview; how walls and cells change across the part
//! (`porous_grading_panel.rs`); New, Open, Save as, Exact surface and Close. Every
//! change calls a tool (`porous.*`); a change KoflCraft's check refuses
//! leaves the structure as it was and its message shows here.

use egui::{RichText, Ui};
use murmel_engine::porous::Porous;
use murmel_engine::porous::mesh_porous::file::{
    FormName, GeneratorSpec, HoneycombSpec, Size2, Size3, TpmsSpec,
};
use murmel_engine::porous::mesh_porous::{CellShape, TpmsType};
use serde_json::{Value, json};

use crate::app::MurmelApp;
use crate::style::color;

/// The window's state.
#[derive(Clone, Debug, Default)]
pub struct PorousWindow {
    pub open: bool,
    /// The panel is in a window of its own (detached), not docked at
    /// the right edge (the maintainer's Mac test of 2026-12-21: docked
    /// like the Blocking panel, but detachable).
    pub own: bool,
    /// The formula being typed, and the structure's code it was taken
    /// from (taken again when another type or file comes).
    pub formula: String,
    pub formula_of: u64,
    /// The grading's rows.
    pub grading: crate::porous_grading_panel::GradingRows,
    /// Why the last change was refused (the tool's message), and whether
    /// that was the grading.
    pub error: Option<String>,
    pub error_in_grading: bool,
    /// What the last exact surface measured, as a line.
    pub report: Option<String>,
}

pub(crate) const TYPES: [&str; 10] = [
    "gyroid",
    "schwarz_p",
    "schwarz_d",
    "iwp",
    "neovius",
    "fischer_koch_s",
    "frd",
    "lidinoid",
    "split_p",
    "formula",
];

const SHAPES: [&str; 4] = ["square", "rectangle", "hexagon", "triangle"];

pub(crate) fn type_name(t: TpmsType) -> &'static str {
    match t {
        TpmsType::Gyroid => "gyroid",
        TpmsType::SchwarzP => "schwarz_p",
        TpmsType::SchwarzD => "schwarz_d",
        TpmsType::Iwp => "iwp",
        TpmsType::Neovius => "neovius",
        TpmsType::FischerKochS => "fischer_koch_s",
        TpmsType::Frd => "frd",
        TpmsType::Lidinoid => "lidinoid",
        TpmsType::SplitP => "split_p",
        TpmsType::Formula => "formula",
    }
}

fn shape_name(s: CellShape) -> &'static str {
    match s {
        CellShape::Square => "square",
        CellShape::Rectangle => "rectangle",
        CellShape::Hexagon => "hexagon",
        CellShape::Triangle => "triangle",
    }
}

fn form_name(f: FormName) -> &'static str {
    match f {
        FormName::Sheet => "sheet",
        FormName::Network => "network",
        FormName::Surface => "surface",
    }
}

/// A labelled slider with its number box beside it, both named by the
/// label; whether the value changed. A value outside the range, from a
/// file, stays until the person changes it.
pub(crate) fn slider(
    ui: &mut Ui,
    label: String,
    x: &mut f64,
    range: std::ops::RangeInclusive<f64>,
    log: bool,
) -> bool {
    ui.horizontal(|ui| {
        let l = ui.label(label);
        let a = ui
            .add(
                egui::Slider::new(x, range.clone())
                    .logarithmic(log)
                    .clamping(egui::SliderClamping::Edits)
                    .show_value(false),
            )
            .labelled_by(l.id);
        let speed = (range.end() - range.start()) / 400.0;
        let b = ui
            .add(
                egui::DragValue::new(x)
                    .range(range)
                    .clamp_existing_to_range(false)
                    .speed(speed),
            )
            .labelled_by(l.id);
        a.changed() || b.changed()
    })
    .inner
}

/// Number boxes for each axis named, each named by the label and its
/// axis; whether one changed.
fn per_axis<const N: usize>(
    ui: &mut Ui,
    label: &str,
    values: &mut [f64; N],
    range: std::ops::RangeInclusive<f64>,
    speed: f64,
) -> bool {
    let mut changed = false;
    for (k, axis) in ["x", "y", "z"].into_iter().take(N).enumerate() {
        let name = format!("{label} {axis}");
        let r = ui.add(
            egui::DragValue::new(&mut values[k])
                .range(range.clone())
                .clamp_existing_to_range(false)
                .speed(speed)
                .prefix(format!("{axis} ")),
        );
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, name.clone()));
        changed |= r.changed();
    }
    changed
}

impl MurmelApp {
    pub(crate) fn open_porous(&mut self) {
        self.porous.open = true;
    }

    /// Ask for a structure file and show it.
    pub(crate) fn porous_open_dialog(&mut self) {
        let picked = rfd::FileDialog::new()
            .set_title(self.i18n.tr("cmd-porous-open"))
            .add_filter(self.i18n.tr("open-filter-porous"), &["toml"])
            .pick_file();
        if let Some(p) = picked {
            self.call("porous.open", json!({ "path": p }));
        }
    }

    /// Ask where to save the structure shown.
    pub(crate) fn porous_save_dialog(&mut self) {
        let Some(p) = &self.session.porous else {
            return;
        };
        let name = p
            .path
            .as_ref()
            .and_then(|x| x.file_name())
            .map_or("porous.toml".to_string(), |n| {
                n.to_string_lossy().into_owned()
            });
        let picked = rfd::FileDialog::new()
            .set_title(self.i18n.tr("cmd-porous-save"))
            .add_filter(self.i18n.tr("open-filter-porous"), &["toml"])
            .set_file_name(name)
            .save_file();
        if let Some(path) = picked {
            self.call("porous.save", json!({ "path": path }));
        }
    }

    /// Ask where to write the exact surface, make it and show it.
    pub(crate) fn porous_surface_dialog(&mut self) {
        if self.session.porous.is_none() {
            return;
        }
        let picked = rfd::FileDialog::new()
            .set_title(self.i18n.tr("cmd-porous-surface"))
            .add_filter("STL", &["stl"])
            .set_file_name("porous.stl")
            .save_file();
        if let Some(path) = picked {
            let e = self.call_envelope("porous.surface", json!({ "path": path }));
            self.porous.report = e.ok().then(|| {
                let r = &e.result["report"];
                let num = |k: &str| r[k].as_f64().unwrap_or(0.0);
                self.i18n.tr_args(
                    "porous-report",
                    &[
                        ("triangles", (num("triangles") as i64).into()),
                        ("porosity", format!("{:.3}", num("porosity")).into()),
                        ("area", format!("{:.4}", num("area_density")).into()),
                        ("dh", format!("{:.4}", num("hydraulic_diameter")).into()),
                    ],
                )
            });
        }
    }

    /// Dock the panel again, or move it into a window of its own.
    pub(crate) fn porous_own_window(&mut self, own: bool) {
        self.porous.own = own;
        self.porous.open = true;
    }

    /// The panel in a window of its own: a native window where the
    /// platform has several, else egui's window inside the main one.
    pub(crate) fn porous_window(&mut self, ctx: &egui::Context) {
        if !(self.porous.open && self.porous.own) {
            return;
        }
        let p = self.palette(ctx).clone();
        let builder = egui::ViewportBuilder::default()
            .with_title(self.i18n.tr("porous-title"))
            .with_inner_size([400.0, 640.0])
            .with_min_inner_size([320.0, 320.0]);
        let id = egui::ViewportId::from_hash_of("murmel-porous-window");
        ctx.show_viewport_immediate(id, builder, |ui, class| {
            let ctx = ui.ctx().clone();
            if class == egui::ViewportClass::EmbeddedWindow {
                ui.set_min_width(360.0);
                self.porous_panel(ui);
            } else {
                egui::CentralPanel::default()
                    .frame(
                        egui::Frame::NONE
                            .fill(color(p.bg_panel))
                            .inner_margin(egui::Margin::symmetric(12, 6)),
                    )
                    .show(ui, |ui| self.porous_panel(ui));
            }
            if ctx.input(|i| i.viewport().close_requested()) {
                // closing the own window docks the panel again
                self.porous.own = false;
            }
        });
    }

    /// The Porous structure panel: docked at the right edge or in its
    /// own window, the same rows in both.
    pub(crate) fn porous_panel(&mut self, ui: &mut Ui) {
        let p = self.palette(ui.ctx()).clone();
        let secondary = color(p.text_secondary);
        let error = color(p.status_error);
        let mut w = self.porous.clone();
        if let Some(s) = &self.session.porous
            && w.formula_of != s.code_id
        {
            w.formula_of = s.code_id;
            w.formula = match s.file.zones.get(s.zone).map(|z| &z.generator) {
                Some(GeneratorSpec::Tpms(TpmsSpec {
                    formula: Some(f), ..
                })) => f.clone(),
                _ => "sin(X)*cos(Y) + sin(Y)*cos(Z) + sin(Z)*cos(X)".to_string(),
            };
        }
        let mut open = true;
        let mut own = w.own;
        let mut calls: Vec<(&'static str, Value)> = Vec::new();
        let mut dialogs: Vec<&'static str> = Vec::new();
        ui.horizontal(|ui| {
            ui.label(RichText::new(self.i18n.tr("porous-title")).strong());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .small_button(self.i18n.tr("porous-hide"))
                    .on_hover_text(self.i18n.tr("porous-hide-tip"))
                    .clicked()
                {
                    open = false;
                }
                let (key, tip) = if own {
                    ("porous-dock", "porous-dock-tip")
                } else {
                    ("porous-detach", "porous-detach-tip")
                };
                if ui
                    .small_button(self.i18n.tr(key))
                    .on_hover_text(self.i18n.tr(tip))
                    .clicked()
                {
                    own = !own;
                }
            });
        });
        ui.separator();
        egui::ScrollArea::vertical()
            .id_salt("porous-rows")
            .auto_shrink([false, true])
            .show(ui, |ui| {
                let Some(s) = &self.session.porous else {
                    ui.label(self.i18n.tr("porous-none"));
                    ui.horizontal(|ui| {
                        if ui.button(self.i18n.tr("cmd-porous-new-tpms")).clicked() {
                            calls.push(("porous.new", json!({"family": "tpms"})));
                        }
                        if ui
                            .button(self.i18n.tr("cmd-porous-new-honeycomb"))
                            .clicked()
                        {
                            calls.push(("porous.new", json!({"family": "honeycomb"})));
                        }
                        if ui.button(self.i18n.tr("porous-open")).clicked() {
                            dialogs.push("open");
                        }
                    });
                    return;
                };
                let file = s
                    .path
                    .as_ref()
                    .and_then(|x| x.file_name())
                    .map_or(self.i18n.tr("porous-new-file"), |n| {
                        n.to_string_lossy().into_owned()
                    });
                let mut head = file;
                if s.changed {
                    head = format!("{head} · {}", self.i18n.tr("porous-changed"));
                }
                ui.label(RichText::new(head).strong());
                ui.label(
                    RichText::new(self.i18n.tr_args(
                        "porous-units",
                        &[("units", s.structure.units.name().into())],
                    ))
                    .small()
                    .color(secondary),
                );
                ui.separator();
                let family = s.family();
                ui.horizontal(|ui| {
                    ui.label(self.i18n.tr("porous-family"));
                    for f in ["tpms", "honeycomb"] {
                        if ui
                            .selectable_label(
                                family == f,
                                self.i18n.tr(&format!("porous-family-{f}")),
                            )
                            .clicked()
                            && family != f
                        {
                            calls.push(("porous.set", json!({"family": f})));
                        }
                    }
                });
                match s.file.zones.get(s.zone).map(|z| &z.generator) {
                    Some(GeneratorSpec::Tpms(t)) => {
                        self.porous_tpms_rows(ui, t, &mut w, &mut calls);
                    }
                    Some(GeneratorSpec::Honeycomb(h)) => {
                        self.porous_honeycomb_rows(ui, h, &mut calls);
                    }
                    None => {}
                }
                ui.separator();
                self.porous_grading_rows(ui, s, &mut w.grading, &w.formula, &mut calls);
                if let Some(e) = w.error.as_ref().filter(|_| w.error_in_grading) {
                    ui.label(RichText::new(e).small().color(error));
                }
                ui.separator();
                self.porous_housing_rows(ui, s, &mut calls, &mut dialogs);
                ui.separator();
                // In a housing the structure fills it.
                let housed = s.housing.as_ref().is_some_and(|h| h.shell.is_some());
                if !housed {
                    self.porous_cells_row(ui, s, &mut calls);
                }
                let mut shown = s.shown;
                if ui
                    .checkbox(&mut shown, self.i18n.tr("porous-shown"))
                    .changed()
                {
                    calls.push(("porous.set", json!({"shown": shown})));
                }
                if let Some(e) = w.error.as_ref().filter(|_| !w.error_in_grading) {
                    ui.label(RichText::new(e).small().color(error));
                }
                if let Some(r) = &w.report {
                    ui.label(RichText::new(r).small().color(secondary));
                }
                ui.label(
                    RichText::new(self.i18n.tr("porous-note"))
                        .small()
                        .color(secondary),
                );
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    if ui.button(self.i18n.tr("porous-open")).clicked() {
                        dialogs.push("open");
                    }
                    if ui.button(self.i18n.tr("porous-save")).clicked() {
                        dialogs.push("save");
                    }
                    if ui.button(self.i18n.tr("porous-surface")).clicked() {
                        dialogs.push("surface");
                    }
                    if ui.button(self.i18n.tr("porous-close")).clicked() {
                        calls.push(("porous.close", json!({})));
                    }
                });
            });
        w.open = open;
        w.own = own;
        self.porous = w;
        for (tool, input) in calls {
            self.porous_call(tool, input);
            if tool == "porous.close" {
                self.porous.report = None;
            }
        }
        for d in dialogs {
            match d {
                "open" => self.porous_open_dialog(),
                "save" => self.porous_save_dialog(),
                "house" => self.porous_house_dialog(),
                _ => self.porous_surface_dialog(),
            }
        }
    }

    /// Call a tool for the panel, keeping why it was refused.
    pub(crate) fn porous_call(&mut self, tool: &str, input: Value) {
        let e = self.call_envelope(tool, input);
        self.porous.error_in_grading = tool == "porous.grade";
        self.porous.error = e
            .diagnostics
            .first()
            .filter(|_| !e.ok())
            .map(|d| d.message.clone());
    }

    /// How many unit cells show without a housing.
    fn porous_cells_row(&self, ui: &mut Ui, s: &Porous, calls: &mut Vec<(&'static str, Value)>) {
        ui.horizontal(|ui| {
            let label = self.i18n.tr("porous-cells");
            ui.label(&label);
            let mut c = s.cells.map(f64::from);
            let most = f64::from(murmel_engine::porous::MAX_CELLS);
            if per_axis(ui, &label, &mut c, 1.0..=most, 0.05) {
                let c = c.map(|v| v.round() as u32);
                calls.push(("porous.set", json!({"cells": c})));
            }
        });
    }

    fn porous_tpms_rows(
        &self,
        ui: &mut Ui,
        t: &TpmsSpec,
        w: &mut PorousWindow,
        calls: &mut Vec<(&'static str, Value)>,
    ) {
        let now = type_name(t.kind);
        ui.horizontal(|ui| {
            let label = self.i18n.tr("porous-type");
            ui.label(&label);
            let shown = self.i18n.tr(&format!("porous-type-{now}"));
            let name = format!("{label}: {shown}");
            egui::ComboBox::from_id_salt("porous-type")
                .selected_text(shown)
                .show_ui(ui, |ui| {
                    for k in TYPES {
                        if ui
                            .selectable_label(now == k, self.i18n.tr(&format!("porous-type-{k}")))
                            .clicked()
                            && now != k
                        {
                            if k == "formula" {
                                calls.push(("porous.set", json!({"formula": w.formula})));
                            } else {
                                calls.push(("porous.set", json!({"type": k})));
                            }
                        }
                    }
                })
                .response
                .widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::ComboBox, true, name.clone())
                });
        });
        if t.kind == TpmsType::Formula {
            ui.horizontal(|ui| {
                let l = ui.label(self.i18n.tr("porous-formula"));
                let r = ui
                    .add(
                        egui::TextEdit::singleline(&mut w.formula)
                            .font(egui::TextStyle::Monospace)
                            .desired_width(220.0),
                    )
                    .labelled_by(l.id);
                let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if ui.button(self.i18n.tr("porous-formula-apply")).clicked() || enter {
                    calls.push(("porous.set", json!({"formula": w.formula})));
                }
            });
        }
        let form = form_name(t.form);
        ui.horizontal(|ui| {
            ui.label(self.i18n.tr("porous-form"));
            for f in ["sheet", "network", "surface"] {
                if ui
                    .selectable_label(form == f, self.i18n.tr(&format!("porous-form-{f}")))
                    .clicked()
                    && form != f
                {
                    calls.push(("porous.set", json!({"form": f})));
                }
            }
        });
        let mut each = matches!(t.cell, Size3::Three(_));
        let cell = t.cell.get();
        let label = self.i18n.tr("porous-cell");
        if each {
            let mut c = cell;
            let changed = ui
                .horizontal(|ui| {
                    ui.label(&label);
                    per_axis(ui, &label, &mut c, 0.05..=1000.0, 0.05)
                })
                .inner;
            if changed {
                calls.push(("porous.set", json!({"cell": c})));
            }
        } else {
            let mut c = cell[0];
            if slider(ui, label, &mut c, 0.5..=50.0, true) {
                calls.push(("porous.set", json!({"cell": c})));
            }
        }
        ui.horizontal(|ui| {
            if ui
                .checkbox(&mut each, self.i18n.tr("porous-cell-each"))
                .changed()
            {
                let c = if each { json!(cell) } else { json!(cell[0]) };
                calls.push(("porous.set", json!({ "cell": c })));
            }
        });
        let smallest = cell.iter().copied().fold(f64::INFINITY, f64::min);
        if let (FormName::Sheet, Some(wall)) = (t.form, t.wall) {
            let mut x = wall;
            let range = 0.01 * smallest..=0.45 * smallest;
            if slider(ui, self.i18n.tr("porous-wall"), &mut x, range, false) {
                calls.push(("porous.set", json!({"wall": x})));
            }
        }
        if t.form == FormName::Network {
            let mut x = t.level.unwrap_or(0.0);
            if slider(ui, self.i18n.tr("porous-level"), &mut x, -1.2..=1.2, false) {
                calls.push(("porous.set", json!({"level": x})));
            }
        }
    }

    fn porous_honeycomb_rows(
        &self,
        ui: &mut Ui,
        h: &HoneycombSpec,
        calls: &mut Vec<(&'static str, Value)>,
    ) {
        let now = shape_name(h.shape);
        ui.horizontal(|ui| {
            let label = self.i18n.tr("porous-shape");
            ui.label(&label);
            let shown = self.i18n.tr(&format!("porous-shape-{now}"));
            let name = format!("{label}: {shown}");
            egui::ComboBox::from_id_salt("porous-shape")
                .selected_text(shown)
                .show_ui(ui, |ui| {
                    for k in SHAPES {
                        if ui
                            .selectable_label(now == k, self.i18n.tr(&format!("porous-shape-{k}")))
                            .clicked()
                            && now != k
                        {
                            calls.push(("porous.set", json!({"shape": k})));
                        }
                    }
                })
                .response
                .widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::ComboBox, true, name.clone())
                });
        });
        // The cell's size: cells per square inch or the pitch, as the
        // file gives it.
        match (h.cpsi, h.pitch) {
            (Some(c), _) => {
                let mut x = c;
                if slider(ui, self.i18n.tr("porous-cpsi"), &mut x, 25.0..=1200.0, true) {
                    calls.push(("porous.set", json!({"cpsi": x})));
                }
            }
            (None, Some(Size2::One(p))) => {
                let mut x = p;
                if slider(ui, self.i18n.tr("porous-pitch"), &mut x, 0.1..=20.0, true) {
                    calls.push(("porous.set", json!({"pitch": x})));
                }
            }
            (None, Some(Size2::Two(p))) => {
                let mut x = p;
                let label = self.i18n.tr("porous-pitch");
                let changed = ui
                    .horizontal(|ui| {
                        ui.label(&label);
                        per_axis(ui, &label, &mut x, 0.05..=100.0, 0.02)
                    })
                    .inner;
                if changed {
                    calls.push(("porous.set", json!({"pitch": x})));
                }
            }
            (None, None) => {}
        }
        match (h.wall, h.wall_mil) {
            (_, Some(m)) => {
                let mut x = m;
                if slider(
                    ui,
                    self.i18n.tr("porous-wall-mil"),
                    &mut x,
                    1.0..=30.0,
                    false,
                ) {
                    calls.push(("porous.set", json!({"wall_mil": x})));
                }
            }
            (Some(wall), None) => {
                let mut x = wall;
                if slider(ui, self.i18n.tr("porous-wall"), &mut x, 0.005..=2.0, true) {
                    calls.push(("porous.set", json!({"wall": x})));
                }
            }
            (None, None) => {}
        }
        let mut f = h.fillet.unwrap_or(0.0);
        if slider(ui, self.i18n.tr("porous-fillet"), &mut f, 0.0..=1.0, false) {
            calls.push(("porous.set", json!({"fillet": f})));
        }
    }
}
