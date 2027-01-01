//! The Run monitor window (the maintainer's cards of 2026-12-07): a
//! window of its own that needs no mesh, with the runs opened (label,
//! shown, own colour and dash), the stacked plots and their lines (column,
//! left or right axis, log axes), the plots drawn from the same layout as
//! `runs.export`, a drag that zooms the x range, a double-click that shows
//! it all, the values under the pointer, and the runs followed once a
//! second while follow is on. Every control calls a `runs.*` tool, so
//! agents and scripts see and do the same.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use egui::{FontId, RichText, Role, Sense, Stroke, Ui, WidgetInfo, pos2};
use murmel_engine::chart::{ChartColorsResolved, Ink};
use murmel_engine::monitor::{
    Dash, LineStyle, MAX_HUES, MAX_PLOTS, MonitorSpec, PlotSpec, Side, Trace, XKind,
};
use serde_json::{Value, json};

use crate::app::MurmelApp;
use crate::style::color;

/// How often a followed run is read.
const FOLLOW: Duration = Duration::from_secs(1);

/// The window's own state; what it shows is the session's (`runs`).
#[derive(Default)]
pub(crate) struct RunMonitorWindow {
    pub open: bool,
    last_read: Option<Instant>,
    /// Where an x drag started (points in the window).
    drag_from: Option<f32>,
    /// A run being renamed: its id and the text typed.
    renaming: Option<(String, String)>,
    /// The last file written.
    pub exported: Option<String>,
}

/// Whether a dropped file or folder is a FoehnCraft run rather than a
/// mesh: run.jsonl, a log, a CSV table, or a folder holding run.jsonl or
/// flow.log that is no OpenFOAM case.
pub(crate) fn is_run_path(p: &std::path::Path) -> bool {
    use murmel_engine::{runjsonl::RUN_JSONL, runlog::FLOW_LOG};
    if p.is_dir() {
        return (p.join(RUN_JSONL).is_file() || p.join(FLOW_LOG).is_file())
            && !p.join("constant").is_dir();
    }
    p.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "jsonl" | "log" | "csv"))
}

impl MurmelApp {
    pub(crate) fn toggle_run_monitor(&mut self) {
        self.runs_ui.open = !self.runs_ui.open;
    }

    /// Ask for any file of a run (run.jsonl, flow.log, a CSV table) and
    /// open the whole run in the monitor (the card of 2026-12-08).
    pub(crate) fn runs_open_dialog(&mut self) {
        let d = rfd::FileDialog::new()
            .set_title(self.i18n.tr("cmd-runs-open"))
            .add_filter(self.i18n.tr("runs-filter-run"), &["jsonl", "log", "csv"])
            .add_filter(self.i18n.tr("runs-filter-all"), &["*"]);
        let d = match self.runs_start_dir() {
            Some(dir) => d.set_directory(dir),
            None => d,
        };
        if let Some(p) = d.pick_file() {
            self.open_run(p);
        }
    }

    /// Open the run a file or folder belongs to and show the monitor.
    pub(crate) fn open_run(&mut self, path: PathBuf) {
        self.runs_ui.open = true;
        self.call("runs.open", json!({ "path": path }));
    }

    fn runs_start_dir(&self) -> Option<PathBuf> {
        self.session
            .runs
            .runs
            .last()
            .and_then(|r| r.run.folder.parent().map(PathBuf::from))
            .or_else(|| {
                self.session
                    .mesh
                    .as_ref()
                    .and_then(|m| m.path.parent().map(PathBuf::from))
            })
    }

    /// Ask for a .png, .svg or .csv file and write the plots.
    pub(crate) fn runs_export_dialog(&mut self) {
        if self.session.runs.runs.is_empty() {
            return;
        }
        let d = rfd::FileDialog::new()
            .set_title(self.i18n.tr("cmd-runs-export"))
            .add_filter("PNG", &["png"])
            .add_filter("SVG", &["svg"])
            .add_filter("CSV", &["csv"])
            .set_file_name("runs.png");
        if let Some(p) = d.save_file()
            && self.call_now("runs.export", json!({ "path": p })).is_some()
        {
            self.runs_ui.exported = Some(p.display().to_string());
        }
    }

    /// Read what the runs appended once a second while following.
    pub(crate) fn follow_runs(&mut self, ctx: &egui::Context) {
        if !self.runs_ui.open || !self.session.runs.spec.follow || self.session.runs.runs.is_empty()
        {
            return;
        }
        let due = self.runs_ui.last_read.is_none_or(|t| t.elapsed() >= FOLLOW);
        if due {
            self.runs_ui.last_read = Some(Instant::now());
            self.call("runs.refresh", json!({}));
        }
        ctx.request_repaint_after(FOLLOW);
    }

    pub(crate) fn run_monitor_window(&mut self, ctx: &egui::Context) {
        if !self.runs_ui.open {
            return;
        }
        let mut open = true;
        let mut calls: Vec<(&'static str, Value)> = Vec::new();
        let mut dialog: Option<&'static str> = None;
        egui::Window::new(self.i18n.tr("runs-title"))
            .id(egui::Id::unique("run-monitor"))
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_size([920.0, 640.0])
            .show(ctx, |ui| {
                self.runs_toolbar(ui, &mut calls, &mut dialog);
                if self.session.runs.runs.is_empty() {
                    ui.add_space(12.0);
                    ui.label(self.i18n.tr("runs-empty"));
                    return;
                }
                ui.separator();
                egui::CollapsingHeader::new(self.i18n.tr("runs-runs"))
                    .id_salt("runs-runs")
                    .default_open(true)
                    .show(ui, |ui| self.runs_list(ui, &mut calls));
                egui::CollapsingHeader::new(self.i18n.tr("runs-plots"))
                    .id_salt("runs-plots")
                    .default_open(false)
                    .show(ui, |ui| self.runs_plots_editor(ui, &mut calls));
                ui.separator();
                self.runs_plot_area(ui, &mut calls);
            });
        if !open {
            self.runs_ui.open = false;
        }
        match dialog {
            Some("open") => self.runs_open_dialog(),
            Some("export") => self.runs_export_dialog(),
            _ => {}
        }
        for (id, input) in calls {
            self.call(id, input);
        }
    }

    fn runs_toolbar(
        &mut self,
        ui: &mut Ui,
        calls: &mut Vec<(&'static str, Value)>,
        dialog: &mut Option<&'static str>,
    ) {
        let spec = self.session.runs.spec.clone();
        let any = !self.session.runs.runs.is_empty();
        ui.horizontal_wrapped(|ui| {
            let b = ui.button(self.i18n.tr("runs-open"));
            if self.tip(b, "window.runs_open").clicked() {
                *dialog = Some("open");
            }
            ui.add_enabled_ui(any, |ui| {
                let b = ui.button(self.i18n.tr("runs-save"));
                if self.tip(b, "window.runs_export").clicked() {
                    *dialog = Some("export");
                }
                ui.separator();
                ui.label(self.i18n.tr("runs-x"));
                for (kind, key) in [(XKind::Index, "runs-x-index"), (XKind::Time, "runs-x-time")] {
                    let r = ui.selectable_label(spec.x == kind, self.i18n.tr(key));
                    let id = if kind == XKind::Index {
                        "runs.plot:x_index"
                    } else {
                        "runs.plot:x_time"
                    };
                    if self.tip(r, id).clicked() && spec.x != kind {
                        calls.push(("runs.plot", json!({"x": kind})));
                    }
                }
                let mut xl = spec.x_log;
                let r = ui.checkbox(&mut xl, self.i18n.tr("runs-x-log"));
                if self.tip(r, "runs.plot").changed() {
                    calls.push(("runs.plot", json!({"x_log": xl})));
                }
                let r = ui.button(self.i18n.tr("runs-x-all"));
                if self.tip(r, "runs.plot:x_all").clicked() {
                    calls.push(("runs.plot", json!({"x_min": null, "x_max": null})));
                }
                ui.separator();
                let mut follow = spec.follow;
                let r = ui.checkbox(&mut follow, self.i18n.tr("runs-follow"));
                if self.tip(r, "runs.plot:follow").changed() {
                    calls.push(("runs.plot", json!({"follow": follow})));
                }
                let r = ui.button(self.i18n.tr("runs-read-now"));
                if self.tip(r, "runs.refresh").clicked() {
                    calls.push(("runs.refresh", json!({})));
                }
            });
        });
    }

    /// A combo box of the six hues and Auto; `None` is Auto.
    fn hue_pick(
        &self,
        ui: &mut Ui,
        salt: &str,
        hue: Option<usize>,
        out: &mut Option<Option<usize>>,
    ) {
        let colors = ChartColorsResolved::new(&self.session.tokens, self.dark(ui.ctx()));
        let name = self.i18n.tr("runs-colour");
        let shown = hue.map_or_else(
            || self.i18n.tr("runs-auto"),
            |h| self.i18n.tr_args("runs-hue", &[("n", (h + 1).into())]),
        );
        let r = egui::ComboBox::from_id_salt(salt)
            .width(78.0)
            .selected_text(shown.clone())
            .show_ui(ui, |ui| {
                if ui
                    .selectable_label(hue.is_none(), self.i18n.tr("runs-auto"))
                    .clicked()
                {
                    *out = Some(None);
                }
                for k in 0..MAX_HUES {
                    ui.horizontal(|ui| {
                        let (rect, _) =
                            ui.allocate_exact_size(egui::vec2(14.0, 10.0), Sense::hover());
                        ui.painter()
                            .rect_filled(rect, 2.0, color(colors.of(Ink::Series(k))));
                        let t = self.i18n.tr_args("runs-hue", &[("n", (k + 1).into())]);
                        if ui.selectable_label(hue == Some(k), t).clicked() {
                            *out = Some(Some(k));
                        }
                    });
                }
            });
        r.response
            .widget_info(|| WidgetInfo::labeled(Role::ComboBox, true, format!("{name}: {shown}")));
    }

    /// A combo box of the dashes and Auto.
    fn dash_pick(
        &self,
        ui: &mut Ui,
        salt: &str,
        dash: Option<Dash>,
        out: &mut Option<Option<Dash>>,
    ) {
        let name = self.i18n.tr("runs-dash");
        let text = |d: Option<Dash>| match d {
            None => self.i18n.tr("runs-auto"),
            Some(d) => self
                .i18n
                .tr(&format!("runs-dash-{}", d.key().replace('_', "-"))),
        };
        let shown = text(dash);
        let r = egui::ComboBox::from_id_salt(salt)
            .width(88.0)
            .selected_text(shown.clone())
            .show_ui(ui, |ui| {
                if ui.selectable_label(dash.is_none(), text(None)).clicked() {
                    *out = Some(None);
                }
                for d in Dash::ALL {
                    if ui
                        .selectable_label(dash == Some(d), text(Some(d)))
                        .clicked()
                    {
                        *out = Some(Some(d));
                    }
                }
            });
        r.response
            .widget_info(|| WidgetInfo::labeled(Role::ComboBox, true, format!("{name}: {shown}")));
    }

    fn runs_list(&mut self, ui: &mut Ui, calls: &mut Vec<(&'static str, Value)>) {
        let runs = self.session.runs.runs.clone();
        let secondary = color(self.palette(ui.ctx()).text_secondary);
        egui::Grid::new("runs-list")
            .num_columns(6)
            .spacing([10.0, 4.0])
            .show(ui, |ui| {
                for r in &runs {
                    let id = r.run.id.clone();
                    let mut shown = !r.hidden;
                    let name = self
                        .i18n
                        .tr_args("runs-show-run", &[("run", r.run.label.clone().into())]);
                    let resp = ui.checkbox(&mut shown, "");
                    resp.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, shown, &name));
                    if self.tip(resp, "runs.set").changed() {
                        calls.push(("runs.set", json!({"run": id, "hidden": !shown})));
                    }
                    match self.runs_ui.renaming.as_mut() {
                        Some((rid, text)) if *rid == id => {
                            let label = self.i18n.tr("runs-label");
                            let e = ui.add(egui::TextEdit::singleline(text).desired_width(180.0));
                            e.widget_info(|| WidgetInfo::labeled(Role::TextInput, true, &label));
                            e.request_focus();
                            if e.lost_focus() {
                                let t = text.trim().to_string();
                                if !t.is_empty() && t != r.run.label {
                                    calls.push(("runs.set", json!({"run": id, "label": t})));
                                }
                                self.runs_ui.renaming = None;
                            }
                        }
                        _ => {
                            let l = ui.add(
                                egui::Label::new(RichText::new(&r.run.label).strong())
                                    .sense(Sense::click()),
                            );
                            if self.tip(l, "runs.set").double_clicked() {
                                self.runs_ui.renaming = Some((id.clone(), r.run.label.clone()));
                            }
                        }
                    }
                    let mut hue = None;
                    self.hue_pick(ui, &format!("run-hue-{id}"), r.style.hue, &mut hue);
                    let mut dash = None;
                    self.dash_pick(ui, &format!("run-dash-{id}"), r.style.dash, &mut dash);
                    if hue.is_some() || dash.is_some() {
                        let st = LineStyle {
                            hue: hue.unwrap_or(r.style.hue),
                            dash: dash.unwrap_or(r.style.dash),
                            width: r.style.width,
                        };
                        calls.push(("runs.set", json!({"run": id, "style": st})));
                    }
                    let source = if r.run.from_log {
                        self.i18n.tr("runs-from-log")
                    } else {
                        let rows: usize = r.run.tables.iter().map(|t| t.rows.len()).sum();
                        self.i18n.tr_args(
                            "runs-tables",
                            &[("tables", r.run.tables.len().into()), ("rows", rows.into())],
                        )
                    };
                    ui.label(RichText::new(source).small().color(secondary))
                        .on_hover_text(r.run.folder.display().to_string());
                    let close = self
                        .i18n
                        .tr_args("runs-close-run", &[("run", r.run.label.clone().into())]);
                    let b = ui.small_button(self.i18n.tr("runs-close"));
                    b.widget_info(|| WidgetInfo::labeled(Role::Button, true, &close));
                    if self.tip(b, "runs.close").clicked() {
                        calls.push(("runs.close", json!({"run": id})));
                    }
                    ui.end_row();
                }
            });
    }

    /// The columns of the open runs, by table, for the Add line menu.
    fn runs_columns(&self) -> Vec<(String, Vec<String>)> {
        let mut out: Vec<(String, Vec<String>)> = Vec::new();
        for r in &self.session.runs.runs {
            for t in &r.run.tables {
                let cols: Vec<String> = t
                    .columns
                    .iter()
                    .filter(|c| c.role == murmel_engine::runlog::Role::Value)
                    .map(|c| c.name.clone())
                    .collect();
                match out.iter_mut().find(|(n, _)| *n == t.name) {
                    Some((_, have)) => {
                        for c in cols {
                            if !have.contains(&c) {
                                have.push(c);
                            }
                        }
                    }
                    None => out.push((t.name.clone(), cols)),
                }
            }
        }
        out
    }

    fn runs_plots_editor(&mut self, ui: &mut Ui, calls: &mut Vec<(&'static str, Value)>) {
        let spec = self.session.runs.spec.clone();
        let columns = self.runs_columns();
        let mut next: Option<MonitorSpec> = None;
        let set = |next: &mut Option<MonitorSpec>, f: &dyn Fn(&mut MonitorSpec)| {
            let mut s = next.take().unwrap_or_else(|| spec.clone());
            f(&mut s);
            *next = Some(s);
        };
        for (k, p) in spec.plots.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(self.i18n.tr_args("runs-plot-n", &[("n", (k + 1).into())]))
                        .strong(),
                );
                for (side, key) in [
                    (Side::Left, "runs-left-log"),
                    (Side::Right, "runs-right-log"),
                ] {
                    let mut log = if side == Side::Left {
                        p.left.log
                    } else {
                        p.right.log
                    };
                    let r = ui.checkbox(&mut log, self.i18n.tr(key));
                    if self.tip(r, "runs.plot").changed() {
                        set(&mut next, &|s| {
                            let a = if side == Side::Left {
                                &mut s.plots[k].left
                            } else {
                                &mut s.plots[k].right
                            };
                            a.log = log;
                            a.min = None;
                            a.max = None;
                        });
                    }
                }
                ui.add_enabled_ui(p.traces.len() < MAX_HUES, |ui| {
                    let label = self.i18n.tr("runs-add-line");
                    ui.menu_button(&label, |ui| {
                        for (table, cols) in &columns {
                            ui.menu_button(table, |ui| {
                                egui::ScrollArea::vertical()
                                    .max_height(320.0)
                                    .show(ui, |ui| {
                                        for c in cols {
                                            if ui.button(c).clicked() {
                                                let t = Trace {
                                                    column: c.clone(),
                                                    table: Some(table.clone()),
                                                    side: Side::Left,
                                                    style: LineStyle::default(),
                                                };
                                                set(&mut next, &|s| {
                                                    s.plots[k].traces.push(t.clone())
                                                });
                                                ui.close();
                                            }
                                        }
                                    });
                            });
                        }
                    });
                });
                let rm = self
                    .i18n
                    .tr_args("runs-remove-plot", &[("n", (k + 1).into())]);
                let b = ui.small_button(self.i18n.tr("runs-remove"));
                b.widget_info(|| WidgetInfo::labeled(Role::Button, true, &rm));
                if self.tip(b, "runs.plot").clicked() {
                    set(&mut next, &|s| {
                        s.plots.remove(k);
                    });
                }
            });
            egui::Grid::new(format!("runs-traces-{k}"))
                .num_columns(5)
                .spacing([10.0, 3.0])
                .show(ui, |ui| {
                    for (j, t) in p.traces.iter().enumerate() {
                        ui.label(&t.column)
                            .on_hover_text(t.table.clone().unwrap_or_default());
                        let side_name = self.i18n.tr("runs-side");
                        let shown = self.i18n.tr(if t.side == Side::Left {
                            "runs-side-left"
                        } else {
                            "runs-side-right"
                        });
                        let mut side = t.side;
                        egui::ComboBox::from_id_salt(format!("trace-side-{k}-{j}"))
                            .width(64.0)
                            .selected_text(shown.clone())
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut side,
                                    Side::Left,
                                    self.i18n.tr("runs-side-left"),
                                );
                                ui.selectable_value(
                                    &mut side,
                                    Side::Right,
                                    self.i18n.tr("runs-side-right"),
                                );
                            })
                            .response
                            .widget_info(|| {
                                WidgetInfo::labeled(
                                    Role::ComboBox,
                                    true,
                                    format!("{side_name}: {shown}"),
                                )
                            });
                        if side != t.side {
                            set(&mut next, &|s| s.plots[k].traces[j].side = side);
                        }
                        let mut hue = None;
                        self.hue_pick(ui, &format!("trace-hue-{k}-{j}"), t.style.hue, &mut hue);
                        if let Some(h) = hue {
                            set(&mut next, &|s| s.plots[k].traces[j].style.hue = h);
                        }
                        let mut dash = None;
                        self.dash_pick(ui, &format!("trace-dash-{k}-{j}"), t.style.dash, &mut dash);
                        if let Some(d) = dash {
                            set(&mut next, &|s| s.plots[k].traces[j].style.dash = d);
                        }
                        let rm = self
                            .i18n
                            .tr_args("runs-remove-line", &[("line", t.column.clone().into())]);
                        let b = ui.small_button(self.i18n.tr("runs-remove"));
                        b.widget_info(|| WidgetInfo::labeled(Role::Button, true, &rm));
                        if b.clicked() {
                            set(&mut next, &|s| {
                                s.plots[k].traces.remove(j);
                            });
                        }
                        ui.end_row();
                    }
                });
            ui.add_space(4.0);
        }
        ui.add_enabled_ui(spec.plots.len() < MAX_PLOTS, |ui| {
            let b = ui.button(self.i18n.tr("runs-add-plot"));
            if self.tip(b, "runs.plot").clicked() {
                set(&mut next, &|s| s.plots.push(PlotSpec::default()));
            }
        });
        if let Some(s) = next {
            // Plots left without a line are dropped by the tool's check
            // only when they name a column; empty ones stay to be filled.
            calls.push(("runs.plot", json!({"plots": s.plots})));
        }
    }

    fn runs_plot_area(&mut self, ui: &mut Ui, calls: &mut Vec<(&'static str, Value)>) {
        let view = self
            .session
            .runs
            .view(&self.i18n, Some(&self.session.units));
        let dark = self.dark(ui.ctx());
        let colors = ChartColorsResolved::new(&self.session.tokens, dark);
        let p = self.palette(ui.ctx()).clone();
        let secondary = color(p.text_secondary);
        let notes_h = if view.notes.is_empty() { 0.0 } else { 18.0 };
        let size = egui::vec2(
            ui.available_width().max(320.0),
            (ui.available_height() - 40.0 - notes_h).max(220.0),
        );
        let (rect, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
        let title = self.i18n.tr("runs-plots-image");
        resp.widget_info(|| WidgetInfo::labeled(Role::Image, true, &title));
        let painter = ui.painter_at(rect);
        let measure = |t: &str, pt: f64| {
            painter
                .layout_no_wrap(t.to_string(), FontId::proportional(pt as f32), secondary)
                .size()
                .x as f64
        };
        let laid = view.layout(rect.width() as f64, rect.height() as f64, false, &measure);
        let frames = laid.frames.clone();
        crate::charts::paint_prims(&painter, rect, laid.prims, &colors);
        // The frame under the pointer, in the plots' points.
        let local = |p: egui::Pos2| ((p.x - rect.min.x) as f64, (p.y - rect.min.y) as f64);
        let in_frame = |p: egui::Pos2| {
            let (x, y) = local(p);
            frames
                .iter()
                .copied()
                .find(|f| x >= f[0] && x <= f[2] && y >= f[1] && y <= f[3])
        };
        // Drag across a plot zooms the x range; a double-click shows all.
        if resp.drag_started()
            && let Some(at) = resp.interact_pointer_pos()
            && in_frame(at).is_some()
        {
            self.runs_ui.drag_from = Some(at.x);
        }
        if let (Some(x0), Some(f)) = (self.runs_ui.drag_from, frames.first()) {
            if let Some(at) = resp.interact_pointer_pos() {
                let (a, b) = (x0.min(at.x), x0.max(at.x));
                let band = egui::Rect::from_min_max(
                    pos2(a, rect.min.y + f[1] as f32),
                    pos2(b, rect.min.y + frames.last().map_or(f[3], |l| l[3]) as f32),
                );
                painter.rect_filled(band, 0.0, color(p.accent).gamma_multiply(0.15));
            }
            if resp.drag_stopped() {
                if let Some(at) = resp.interact_pointer_pos()
                    && (at.x - x0).abs() > 6.0
                {
                    let (a, b) = (x0.min(at.x), x0.max(at.x));
                    let xa = view.x_at(*f, (a - rect.min.x) as f64);
                    let xb = view.x_at(*f, (b - rect.min.x) as f64);
                    calls.push(("runs.plot", json!({"x_min": xa, "x_max": xb})));
                }
                self.runs_ui.drag_from = None;
            }
        }
        if resp.double_clicked() {
            calls.push(("runs.plot", json!({"x_min": null, "x_max": null})));
        }
        // The values under the pointer.
        let mut readout = String::new();
        if let Some(h) = resp.hover_pos()
            && let Some(f) = in_frame(h)
        {
            let x = view.x_at(f, (h.x - rect.min.x) as f64);
            for fr in &frames {
                painter.line_segment(
                    [
                        pos2(h.x, rect.min.y + fr[1] as f32),
                        pos2(h.x, rect.min.y + fr[3] as f32),
                    ],
                    Stroke::new(1.0, color(p.accent)),
                );
            }
            let vals = view.values_at(x);
            readout = vals
                .iter()
                .take(12)
                .map(|(_, name, _, v)| format!("{name} {}", crate::panels::number(*v)))
                .collect::<Vec<_>>()
                .join("   ");
            if let Some((_, _, xv, _)) = vals.first() {
                readout = format!(
                    "{} {}   {readout}",
                    view.x.title,
                    crate::panels::number(*xv)
                );
            }
        }
        // Right-click: keep these plots as your default.
        resp.context_menu(|ui| {
            if let Some(c) = self.kind_all_default_entries(
                ui,
                murmel_engine::defaults::Kind::Monitor,
                json!({"kind": "monitor"}),
            ) {
                calls.push(c);
            }
        });
        ui.label(
            RichText::new(if readout.is_empty() {
                self.i18n.tr("runs-hint")
            } else {
                readout
            })
            .small()
            .color(secondary),
        );
        if let Some(n) = view.notes.first() {
            ui.label(RichText::new(n).small().color(secondary));
        }
        if let Some(f) = &self.runs_ui.exported {
            ui.label(RichText::new(f).small().color(secondary));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::is_run_path;
    use std::path::Path;

    /// Invariant: a dropped run file or run folder opens in the Run
    /// monitor, a mesh or an OpenFOAM case does not (the card of
    /// 2026-12-08: dropping works like Open run…). Broken if a drop of
    /// run.jsonl went to mesh.open, which refuses it; no other test drops.
    #[test]
    fn dropped_runs_are_told_from_meshes() {
        let runs = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-fixtures/runs");
        for p in [
            "couette-levels",
            "couette-levels/run.jsonl",
            "log-only",
            "log-only/flow.log",
            "cavity-32/residuals.csv",
        ] {
            assert!(is_run_path(&runs.join(p)), "{p}");
        }
        assert!(!is_run_path(&runs));
        assert!(!is_run_path(Path::new("mesh.vtu")));
        assert!(!is_run_path(Path::new("fields.vtkhdf")));
    }
}
