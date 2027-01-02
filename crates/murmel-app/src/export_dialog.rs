//! The export window (File, "Export image…", Ctrl + Shift + E): the size
//! (the viewport at 1x, 2x or 4x, Full HD, 4K or custom pixels), the colour
//! legend and the axis triad (each optional), a transparent background and
//! the resolution stored for print. "Export…" asks for the file and calls
//! `export.image`, so the CLI and agents get the same picture.

use std::path::PathBuf;
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use egui::{Key, Modifiers, RichText};
use serde_json::{Map, Value, json};

use crate::app::MurmelApp;
use crate::export_look_ui::{LookEdit, PresetAction, size_of};
use crate::style::color;
use murmel_engine::defaults::Kind;
use murmel_tools::movie::Progress;
use murmel_tools::{Diagnostic, Envelope};

/// The picture's size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SizeChoice {
    /// The viewport times this scale.
    Scale(u8),
    FullHd,
    Uhd,
    Custom,
}

impl SizeChoice {
    /// Put the size into the input of `export.image` or `export.movie`:
    /// a scale for the viewport sizes, pixels for the others.
    pub fn put(self, v: &mut Value, custom: [u32; 2]) {
        match self {
            SizeChoice::Scale(k) => v["scale"] = json!(k),
            SizeChoice::FullHd => {
                v["width"] = json!(1920);
                v["height"] = json!(1080);
            }
            SizeChoice::Uhd => {
                v["width"] = json!(3840);
                v["height"] = json!(2160);
            }
            SizeChoice::Custom => {
                v["width"] = json!(custom[0]);
                v["height"] = json!(custom[1]);
            }
        }
    }

    /// The pixels and scale `export.image` makes of `v` (the input this
    /// size was put into) on `viewport`.
    pub fn pixels(
        v: &Value,
        viewport: [f64; 2],
    ) -> Result<(u32, u32, f64), murmel_tools::Diagnostic> {
        // Only the look's values: a movie's input holds its motion too.
        let m: serde_json::Map<String, Value> = v
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(k, _)| murmel_engine::export_look::KEYS.contains(&k.as_str()))
            .map(|(k, x)| (k.clone(), x.clone()))
            .collect();
        let look = murmel_engine::export_look::layered(&[&m])
            .map_err(|e| murmel_tools::Diagnostic::new("EXPORT001", e))?;
        murmel_tools::export::look_size(&look, viewport).map(|(w, h, s, _)| (w, h, s))
    }

    pub const ALL: [SizeChoice; 6] = [
        SizeChoice::Scale(1),
        SizeChoice::Scale(2),
        SizeChoice::Scale(4),
        SizeChoice::FullHd,
        SizeChoice::Uhd,
        SizeChoice::Custom,
    ];
}

/// The export window's settings, kept while the window is closed.
#[derive(Clone)]
pub struct ExportDialog {
    pub open: bool,
    pub size: SizeChoice,
    pub custom: [u32; 2],
    pub legend: bool,
    pub axes: bool,
    /// The time and step of the open series, bottom right.
    pub time: bool,
    /// The background and theme.
    pub look: LookEdit,
    /// Resolution stored in the PNG; `None` stores none (screen).
    pub dpi: Option<u32>,
    /// The preset last picked or saved, and the name typed for a new one.
    pub preset: Option<String>,
    pub preset_name: String,
    /// Whether the window has taken your defaults (once, when it first
    /// opens).
    pub started: bool,
    /// What the last export did, shown in the window.
    pub last: Option<String>,
    /// Write here instead of asking with the file dialog (window tests).
    pub path: Option<PathBuf>,
    /// Restore the view from this picture instead of asking (window
    /// tests).
    pub restore_from: Option<PathBuf>,
    /// The last picture exported from the window (its input with the
    /// file written), for Export again.
    pub again: Option<Value>,
    /// The thumbnail, what it was drawn for and when.
    pub preview: Option<egui::TextureHandle>,
    pub preview_for: Option<Value>,
    pub preview_at: f64,
}

impl Default for ExportDialog {
    fn default() -> Self {
        Self {
            open: false,
            size: SizeChoice::Scale(2),
            custom: [1920, 1080],
            legend: true,
            axes: true,
            time: true,
            look: LookEdit::default(),
            dpi: None,
            preset: None,
            preset_name: String::new(),
            started: false,
            last: None,
            path: None,
            restore_from: None,
            again: None,
            preview: None,
            preview_for: None,
            preview_at: f64::NEG_INFINITY,
        }
    }
}

impl ExportDialog {
    /// The input of `export.image`, without the path.
    pub fn input(&self) -> Value {
        let mut v = json!({
            "legend": self.legend,
            "axes": self.axes,
            "time": self.time,
        });
        self.look.put(&mut v, true);
        self.size.put(&mut v, self.custom);
        if let Some(d) = self.dpi {
            v["dpi"] = json!(d);
        }
        v
    }

    /// Take the values `m` sets (a preset or your defaults); values it
    /// leaves out stay as they are.
    pub fn apply(&mut self, m: &Map<String, Value>) {
        if let Some(c) = size_of(m) {
            self.size = c;
            if c == SizeChoice::Custom
                && let (Some(w), Some(h)) = (
                    m.get("width").and_then(Value::as_u64),
                    m.get("height").and_then(Value::as_u64),
                )
            {
                self.custom = [w as u32, h as u32];
            }
        }
        if let Some(d) = m.get("dpi").and_then(Value::as_f64) {
            self.dpi = Some(d.round() as u32);
        }
        for (key, flag) in [
            ("legend", &mut self.legend),
            ("axes", &mut self.axes),
            ("time", &mut self.time),
        ] {
            if let Some(b) = m.get(key).and_then(Value::as_bool) {
                *flag = b;
            }
        }
        self.look.apply(m);
    }
}

impl MurmelApp {
    pub(crate) fn size_name(&self, c: SizeChoice) -> String {
        match c {
            SizeChoice::Scale(k) => self
                .i18n
                .tr_args("export-size-scale", &[("n", (k as i64).into())]),
            SizeChoice::FullHd => self.i18n.tr("export-size-full-hd"),
            SizeChoice::Uhd => self.i18n.tr("export-size-uhd"),
            SizeChoice::Custom => self.i18n.tr("export-size-custom"),
        }
    }

    fn dpi_name(&self, d: Option<u32>) -> String {
        match d {
            None => self.i18n.tr("export-dpi-screen"),
            Some(n) => self
                .i18n
                .tr_args("export-dpi-n", &[("n", (n as i64).into())]),
        }
    }

    pub(crate) fn export_window(&mut self, ctx: &egui::Context) {
        if !self.export.open {
            return;
        }
        let p = self.palette(ctx).clone();
        let dark = self.dark(ctx);
        if !self.export.started {
            self.export.started = true;
            if let Some(d) = self.session.defaults.of(Kind::Export) {
                let d = d.clone();
                self.export.apply(&d);
            }
        }
        let mut ed = self.export.clone();
        let mut open = true;
        let mut go = false;
        let mut stopped = false;
        let mut action = None;
        let mut calls: Vec<(&'static str, Value)> = Vec::new();
        let pixels =
            SizeChoice::pixels(&ed.input(), self.session.viewport).and_then(|(w, h, k)| {
                murmel_tools::picture_file::check(
                    ed.look.words.format,
                    w,
                    h,
                    ed.look.background == murmel_engine::export_look::Background::Transparent,
                )
                .map(|_| (w, h, k))
            });
        egui::Window::new(self.i18n.tr("export-title"))
            .id(egui::Id::unique("export-image"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(320.0)
            .show(ctx, |ui| {
                let mut responses = Vec::new();
                egui::Grid::new("export-grid")
                    .num_columns(2)
                    .spacing([10.0, 8.0])
                    .show(ui, |ui| {
                        action = self.preset_rows(ui, &mut ed.preset, &mut ed.preset_name);
                        let name = self.i18n.tr("export-size");
                        let label = ui.label(&name);
                        let r = egui::ComboBox::from_id_salt("export-size")
                            .selected_text(self.size_name(ed.size))
                            .width(190.0)
                            .show_ui(ui, |ui| {
                                for c in SizeChoice::ALL {
                                    ui.selectable_value(&mut ed.size, c, self.size_name(c));
                                }
                            })
                            .response
                            .labelled_by(label.id);
                        responses.push(r);
                        ui.end_row();
                        if ed.size == SizeChoice::Custom {
                            for (k, key) in [(0, "export-width"), (1, "export-height")] {
                                let name = self.i18n.tr(key);
                                let label = ui.label(&name);
                                let r = ui
                                    .add(
                                        egui::DragValue::new(&mut ed.custom[k])
                                            .range(
                                                16..=murmel_engine::export_look::MAX_PICTURE_SIDE,
                                            )
                                            .suffix(" px"),
                                    )
                                    .labelled_by(label.id);
                                responses.push(r);
                                ui.end_row();
                            }
                        }
                        ui.label("");
                        let note = match &pixels {
                            Ok((w, h, _)) => self.i18n.tr_args(
                                "export-pixels",
                                &[("w", (*w as i64).into()), ("h", (*h as i64).into())],
                            ),
                            Err(d) => d.message.clone(),
                        };
                        ui.label(RichText::new(note).small().color(color(p.text_secondary)));
                        ui.end_row();
                        let name = self.i18n.tr("export-dpi");
                        let label = ui.label(&name);
                        let r = egui::ComboBox::from_id_salt("export-dpi")
                            .selected_text(self.dpi_name(ed.dpi))
                            .width(190.0)
                            .show_ui(ui, |ui| {
                                for d in [None, Some(150), Some(300)] {
                                    ui.selectable_value(&mut ed.dpi, d, self.dpi_name(d));
                                }
                            })
                            .response
                            .labelled_by(label.id);
                        responses.push(r);
                        ui.end_row();
                        responses.extend(self.file_rows(ui, &mut ed.look));
                        responses.extend(self.print_rows(ui, &mut ed.look, true));
                        responses.extend(self.look_rows(ui, &mut ed.look, true, dark));
                    });
                ui.add_space(4.0);
                responses.extend(self.words_rows(ui, &mut ed.look, dark));
                responses.extend(self.mark_rows(ui, &mut ed.look, dark));
                responses.push(ui.checkbox(&mut ed.legend, self.i18n.tr("export-legend")));
                responses.push(ui.checkbox(&mut ed.axes, self.i18n.tr("export-axes")));
                if self.session.series.is_some() {
                    responses.push(ui.checkbox(&mut ed.time, self.i18n.tr("export-time")));
                }
                if let Some(t) = &ed.preview {
                    ui.add_space(4.0);
                    ui.label(RichText::new(self.i18n.tr("export-preview")).small());
                    let size = t.size_vec2();
                    let k = (PREVIEW_SHOWN / size.x.max(size.y)).min(1.0);
                    ui.add(
                        egui::Image::new(t)
                            .fit_to_exact_size(size * k)
                            .alt_text(self.i18n.tr("export-preview")),
                    );
                }
                // Right-click any value: keep the window's look as your
                // default (the card of 2026-12-13).
                let values = ed.input();
                for r in &responses {
                    if let Some(c) = self.export_default_menu(r, &values) {
                        calls.push(c);
                    }
                }
                ui.add_space(8.0);
                if let Some(j) = &self.picture_job {
                    let (done, total) = (j.progress.done(), j.progress.total().max(1));
                    ui.add(
                        egui::ProgressBar::new(done as f32 / total as f32)
                            .text(self.traced_so_far(j)),
                    );
                    if ui.button(self.i18n.tr("export-stop")).clicked() {
                        j.progress.cancel();
                        stopped = true;
                    }
                    return;
                }
                ui.horizontal(|ui| {
                    let ok = pixels.is_ok() && self.session.has_scene();
                    if ui
                        .add_enabled(ok, egui::Button::new(self.i18n.tr("export-save")))
                        .clicked()
                    {
                        go = true;
                    }
                });
                if let Some(last) = &ed.last {
                    ui.label(RichText::new(last).small().color(color(p.text_secondary)));
                }
            });
        let esc = !ctx.text_edit_focused()
            && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        ed.open = open && !esc;
        match action {
            Some(PresetAction::Apply(n)) => {
                if let Some(m) = self.session.export_presets.get(&n).cloned() {
                    ed.apply(&m);
                }
            }
            Some(PresetAction::Save(n)) => {
                let values = ed.input();
                calls.push(("export.preset_save", json!({"name": n, "values": values})));
            }
            Some(PresetAction::Delete(n)) => {
                calls.push(("export.preset_delete", json!({"name": n})));
            }
            None => {}
        }
        self.export = ed;
        self.refresh_preview(ctx);
        for (tool, input) in calls {
            self.call(tool, input);
        }
        if stopped {
            self.work_failed(crate::busy::work::PICTURE);
        }
        if go {
            self.export_image();
        }
    }

    /// Ask for the file (unless the window test set one) and export.
    fn export_image(&mut self) {
        let format = self.export.look.words.format;
        let path = match self.export.path.clone() {
            Some(p) => Some(p),
            None => rfd::FileDialog::new()
                .set_title(self.i18n.tr("export-file-title"))
                .add_filter(format.name(), format.exts())
                .set_file_name(format!("murmelcraft.{}", format.ext()))
                .save_file(),
        };
        let Some(path) = path else { return };
        let mut input = self.export.input();
        input["path"] = json!(path);
        if self.is_traced(&input) {
            self.start_picture(input, None);
            return;
        }
        let r = self.call_now("export.image", input.clone());
        self.export.last = r.map(|r| self.picture_saved(input, &r));
    }

    /// What the window says of the picture `r` (the answer to `input`),
    /// kept for Export again.
    fn picture_saved(&mut self, input: Value, r: &Value) -> String {
        // The file written: an extension may have been added.
        let mut again = input;
        again["path"] = r["files"][0].clone();
        self.export.again = Some(again);
        let file = r["files"][0]
            .as_str()
            .and_then(|p| std::path::Path::new(p).file_name())
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        self.i18n.tr_args(
            "export-done",
            &[
                ("file", file.into()),
                ("w", r["width"].as_i64().unwrap_or(0).into()),
                ("h", r["height"].as_i64().unwrap_or(0).into()),
            ],
        )
    }

    /// Whether `input` of `export.image` makes a ray-traced picture, with
    /// your defaults and presets.
    pub(crate) fn is_traced(&self, input: &Value) -> bool {
        murmel_tools::export::look_of_input(input.clone(), &self.session)
            .is_ok_and(|(look, _)| look.ray_traced)
    }

    /// Make the ray-traced picture `input` asks for on a copy of the
    /// session, on a thread of its own; `reply` is the agent's call
    /// waiting for it.
    pub(crate) fn start_picture(&mut self, input: Value, reply: Option<murmel_tools::live::Job>) {
        self.export.open = true;
        if self.picture_job.is_some() {
            let d = Diagnostic::new(
                "EXPORT007",
                "a ray-traced picture is being made; wait for it or stop it",
            );
            self.export.last = Some(d.message.clone());
            if let Some(r) = reply {
                r.answer(Envelope::failed("export.image", 1, d).to_json());
            }
            return;
        }
        let mut session = self.session.clone();
        let progress = Arc::new(Progress::default());
        let (p, call) = (progress.clone(), input.clone());
        let handle = std::thread::spawn(move || {
            murmel_tools::movie::with_progress(p, || {
                murmel_tools::call("export.image", call, &mut session)
            })
        });
        self.export.last = None;
        self.picture_job = Some(PictureJob {
            progress,
            started: Instant::now(),
            handle,
            reply,
            input,
        });
    }

    /// Take the result of a finished ray-traced picture; keep the window
    /// drawing while one is made.
    pub(crate) fn poll_picture(&mut self, ctx: &egui::Context) {
        let Some(job) = &self.picture_job else { return };
        if !job.handle.is_finished() {
            ctx.request_repaint_after(Duration::from_millis(200));
            return;
        }
        let Some(job) = self.picture_job.take() else {
            return;
        };
        let e = job.handle.join().unwrap_or_else(|_| {
            let d = Diagnostic::new("EXPORT004", "the picture stopped unexpectedly");
            Envelope::failed("export.image", 1, d)
        });
        self.export.last = if e.ok() {
            Some(self.picture_saved(job.input, &e.result))
        } else {
            self.work_failed(crate::busy::work::PICTURE);
            e.diagnostics.first().map(|d| d.message.clone())
        };
        if let Some(r) = job.reply {
            r.answer(e.to_json());
        }
    }

    /// How far a ray-traced picture is, and about how long it still
    /// takes once that can be told.
    pub(crate) fn traced_so_far(&self, j: &PictureJob) -> String {
        let (done, total) = (j.progress.done(), j.progress.total().max(1));
        let part = done as f64 / total as f64;
        let percent = ("p", ((100.0 * part) as i64).into());
        let gone = j.started.elapsed().as_secs_f64();
        match time_left(gone, part) {
            Some(left) => self
                .i18n
                .tr_args("export-traced-left", &[percent, ("left", left.into())]),
            None => self.i18n.tr_args("export-traced", &[percent]),
        }
    }
}

/// About how long a work still takes of which `part` took `gone` seconds,
/// once that can be told: minutes and seconds, or hours and minutes.
pub(crate) fn time_left(gone: f64, part: f64) -> Option<String> {
    if part < 0.003 || gone < 3.0 {
        return None;
    }
    let left = (gone * (1.0 - part).max(0.0) / part).ceil() as u64;
    Some(if left < 3600 {
        format!("{}:{:02} min", left / 60, left % 60)
    } else {
        format!("{}:{:02} h", left / 3600, left % 3600 / 60)
    })
}

/// A ray-traced picture being made on its own thread.
pub struct PictureJob {
    pub progress: Arc<Progress>,
    started: Instant,
    handle: JoinHandle<Envelope>,
    /// The agent's call waiting for the picture, when an agent asked.
    reply: Option<murmel_tools::live::Job>,
    input: Value,
}

/// The thumbnail's longest side in the window, points.
const PREVIEW_SHOWN: f32 = 240.0;

/// `path` if no file is there, else the first of name-2.ext, name-3.ext,
/// … that is free (Export again never writes over a picture).
pub fn free_path(path: &std::path::Path) -> PathBuf {
    if !path.exists() {
        return path.to_path_buf();
    }
    let stem = path
        .file_stem()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
    // name-3 goes on as name-4, not name-3-2.
    let (base, from) = match stem.rsplit_once('-') {
        Some((b, n)) if !b.is_empty() && n.parse::<u32>().is_ok_and(|n| n >= 2) => {
            (b.to_string(), n.parse::<u32>().unwrap_or(2) + 1)
        }
        _ => (stem, 2),
    };
    let ext = path
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    (from..)
        .map(|n| path.with_file_name(format!("{base}-{n}{ext}")))
        .find(|p| !p.exists())
        .unwrap_or_else(|| path.to_path_buf())
}

impl MurmelApp {
    /// Draw the thumbnail again when the look, the view or the size of
    /// the viewport changed (at most five times a second), and every two
    /// seconds for what else may change what is shown.
    fn refresh_preview(&mut self, ctx: &egui::Context) {
        if !self.export.open || !self.session.has_scene() {
            return;
        }
        let input = self.export.input();
        let key = json!([
            input,
            self.session.camera,
            self.session.viewport,
            self.session.theme
        ]);
        let now = ctx.input(|i| i.time);
        let changed = self.export.preview_for.as_ref() != Some(&key);
        let age = now - self.export.preview_at;
        if !(changed && age >= 0.2 || age >= 2.0) {
            if changed {
                ctx.request_repaint_after(std::time::Duration::from_millis(200));
            }
            return;
        }
        self.export.preview_for = Some(key);
        self.export.preview_at = now;
        let side = (PREVIEW_SHOWN * ctx.pixels_per_point()).round() as u32;
        let picture = murmel_tools::export::look_of_input(input, &self.session)
            .and_then(|(look, _)| murmel_tools::export::picture_of(&look, &mut self.session, side));
        self.export.preview = picture.ok().map(|p| {
            ctx.load_texture(
                "export-preview",
                egui::ColorImage::from_rgba_unmultiplied(
                    [p.width as usize, p.height as usize],
                    &p.rgba,
                ),
                egui::TextureOptions::LINEAR,
            )
        });
        ctx.request_repaint_after(std::time::Duration::from_secs(2));
    }

    /// The frame guide while the Export image window is open (the
    /// maintainer's card of 2026-12-13, "Frame guide + thumbnail"): the
    /// part of the view the picture shows, outlined, the rest dimmed. A
    /// picture frames the view by its height, as the viewport does, so a
    /// narrower picture shows a middle strip; a wider one shows more at
    /// the sides than the viewport, said in a note.
    pub(crate) fn frame_guide(&self, ui: &egui::Ui, rect: egui::Rect) {
        let Ok((w, h, _)) = SizeChoice::pixels(&self.export.input(), self.session.viewport) else {
            return;
        };
        let p = self.palette(ui.ctx());
        let painter = ui.painter_at(rect);
        let accent = color(p.accent);
        let aspect = w as f32 / h.max(1) as f32;
        let width = rect.height() * aspect;
        let stroke = egui::Stroke::new(1.5, accent);
        if width <= rect.width() {
            let frame =
                egui::Rect::from_center_size(rect.center(), egui::vec2(width, rect.height()));
            let dim = color(p.bg_panel).gamma_multiply(0.55);
            painter.rect_filled(
                egui::Rect::from_min_max(rect.min, egui::pos2(frame.left(), rect.bottom())),
                0.0,
                dim,
            );
            painter.rect_filled(
                egui::Rect::from_min_max(egui::pos2(frame.right(), rect.top()), rect.max),
                0.0,
                dim,
            );
            painter.rect_stroke(frame.shrink(1.0), 0.0, stroke, egui::StrokeKind::Middle);
        } else {
            painter.rect_stroke(rect.shrink(1.0), 0.0, stroke, egui::StrokeKind::Middle);
            let note = self.i18n.tr("export-guide-wider");
            let at = egui::pos2(rect.center().x, rect.top() + 10.0);
            let galley = painter.layout_no_wrap(
                note,
                egui::FontId::proportional(12.0),
                color(p.text_primary),
            );
            let bg = egui::Rect::from_center_size(
                at + egui::vec2(0.0, galley.size().y / 2.0 + 4.0),
                galley.size() + egui::vec2(16.0, 8.0),
            );
            painter.rect_filled(bg, 6.0, color(p.bg_panel).gamma_multiply(0.92));
            painter.galley(bg.min + egui::vec2(8.0, 4.0), galley, color(p.text_primary));
        }
    }

    /// The export window's look, your defaults taken first if the window
    /// has not opened yet.
    fn export_look_now(&mut self) -> Value {
        if !self.export.started {
            self.export.started = true;
            if let Some(d) = self.session.defaults.of(Kind::Export) {
                let d = d.clone();
                self.export.apply(&d);
            }
        }
        self.export.input()
    }

    /// Edit, "Copy the view with the export look" (Ctrl + Alt + C): the
    /// picture of the export window's look on the clipboard, at its size
    /// up to one render (the maintainer's card of 2026-12-13, "Both
    /// commands").
    pub(crate) fn copy_export_look(&mut self, ctx: &egui::Context) {
        let input = self.export_look_now();
        let picture =
            murmel_tools::export::look_of_input(input, &self.session).and_then(|(look, _)| {
                murmel_tools::export::picture_of(&look, &mut self.session, murmel_render::MAX_SIDE)
            });
        match picture {
            Ok(p) => {
                ctx.copy_image(egui::ColorImage::from_rgba_unmultiplied(
                    [p.width as usize, p.height as usize],
                    &p.rgba,
                ));
                self.export.last = Some(self.i18n.tr_args(
                    "export-copied",
                    &[
                        ("w", (p.width as i64).into()),
                        ("h", (p.height as i64).into()),
                    ],
                ));
            }
            Err(d) => self.set_error(Some(d)),
        }
    }

    /// File ▸ Export, "Export again" (Ctrl + Alt + E): the last picture
    /// exported from the window once more, with the window's look as it
    /// is now, beside the last file (name-2.png, …; never over it). Opens
    /// the window when nothing was exported yet.
    pub(crate) fn export_again(&mut self) {
        let Some(last) = self.export.again.clone() else {
            self.export.open = true;
            return;
        };
        let Some(path) = last["path"].as_str().map(PathBuf::from) else {
            self.export.open = true;
            return;
        };
        let mut input = self.export_look_now();
        input["path"] = json!(free_path(&path));
        if self.is_traced(&input) {
            self.start_picture(input, None);
            return;
        }
        if let Some(r) = self.call_now("export.image", input.clone()) {
            self.export.last = Some(self.picture_saved(input, &r));
        }
    }

    /// File, "Restore view from picture…": pick a picture exported with
    /// its recipe, bring its view back and open the Export image window
    /// with its look (`export.restore_view`).
    pub(crate) fn restore_view_dialog(&mut self) {
        let exts: Vec<&str> = murmel_tools::picture_file::Format::ALL
            .iter()
            .flat_map(|f| f.exts().iter().copied())
            .collect();
        let path = match self.export.restore_from.take() {
            Some(p) => Some(p),
            None => rfd::FileDialog::new()
                .set_title(self.i18n.tr("restore-view-title"))
                .add_filter(self.i18n.tr("restore-view-filter"), &exts)
                .pick_file(),
        };
        let Some(path) = path else { return };
        let Some(r) = self.call_now("export.restore_view", json!({"path": path})) else {
            return;
        };
        if !self.export.started {
            self.export.started = true;
            if let Some(d) = self.session.defaults.of(Kind::Export) {
                let d = d.clone();
                self.export.apply(&d);
            }
        }
        if let Some(m) = r["look"].as_object() {
            self.export.apply(m);
        }
        let file = path
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let mut note = self
            .i18n
            .tr_args("export-restored", &[("file", file.into())]);
        if let Some(logo) = r["logo"].as_str() {
            note.push(' ');
            note.push_str(
                &self
                    .i18n
                    .tr_args("export-restored-logo", &[("logo", logo.to_string().into())]),
            );
        }
        self.export.last = Some(note);
        self.export.open = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: the window's choices map to the tool's input: a scale
    /// for the viewport sizes, pixels for HD, 4K and custom, the dpi only
    /// when one is chosen. Breaks when a choice sends the wrong field; the
    /// window test exports one choice only.
    #[test]
    fn choices_to_input() {
        let mut d = ExportDialog::default();
        assert_eq!(d.input()["scale"], 2);
        assert!(d.input().get("dpi").is_none());
        d.size = SizeChoice::Uhd;
        d.dpi = Some(300);
        d.look.background = murmel_engine::export_look::Background::Transparent;
        let v = d.input();
        assert_eq!(
            (v["width"].clone(), v["height"].clone()),
            (json!(3840), json!(2160))
        );
        assert_eq!(v["dpi"], 300);
        assert_eq!(v["background"], "transparent");
        assert!(v.get("scale").is_none());
        d.size = SizeChoice::Custom;
        d.custom = [800, 600];
        assert_eq!(d.input()["width"], 800);
    }
}
