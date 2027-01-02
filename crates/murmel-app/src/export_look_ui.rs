//! The rows the Export image and Export movie windows share for the look
//! of a picture (the maintainer's cards of 2026-12-13): the background
//! (the theme's gradient, transparent, a solid colour or your own
//! gradient with its angle), the picture's theme, the presets
//! (`export.preset_save`, `export.preset_delete`) and "Save as default"
//! on a right-click (`settings.set_default`, kind `export`).

use egui::{Response, Role, Ui, WidgetInfo};
use murmel_engine::defaults::Kind;
use murmel_engine::export_look::{
    self, Anchor, Background, ExportLook, FileFormat, JPEG_QUALITY, Orientation, Paper,
    StampFormat, TextItem, WORD_KEYS, WatermarkMode,
};
use murmel_engine::{Rgb, Theme};
use serde_json::{Map, Value, json};

use crate::app::MurmelApp;

/// The background and theme of a picture as the window edits them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LookEdit {
    pub background: Background,
    /// The solid colour; `None`: the built-in one (white).
    pub color: Option<[u8; 3]>,
    /// The gradient's colours; `None`: the theme's viewport gradient.
    pub top: Option<[u8; 3]>,
    pub bottom: Option<[u8; 3]>,
    /// Degrees, clockwise from top to bottom.
    pub angle: f64,
    /// The picture's theme; `None`: the window's.
    pub theme: Option<Theme>,
    /// Values of a preset or default the window has no control for
    /// (the line width), sent on as they are.
    pub other: Map<String, Value>,
    /// The title, your texts, the timestamp and where the overlays sit
    /// (the `WORD_KEYS` of this look; the rest is not read).
    pub words: ExportLook,
}

/// What the preset row asks for.
#[derive(Clone, Debug, PartialEq)]
pub enum PresetAction {
    Apply(String),
    Save(String),
    Delete(String),
}

impl LookEdit {
    /// Put the look into a tool's input; `transparent_ok` is false for an
    /// MP4, which has none (the theme's gradient instead).
    pub fn put(&self, v: &mut Value, transparent_ok: bool) {
        let bg = match self.background {
            Background::Transparent if !transparent_ok => Background::Theme,
            b => b,
        };
        v["background"] = json!(bg.key());
        let hex = |c: [u8; 3]| json!(Rgb(c).hex());
        match bg {
            Background::Solid => {
                if let Some(c) = self.color {
                    v["color"] = hex(c);
                }
            }
            Background::Gradient => {
                if let Some(c) = self.top {
                    v["top"] = hex(c);
                }
                if let Some(c) = self.bottom {
                    v["bottom"] = hex(c);
                }
                if self.angle != 0.0 {
                    v["angle"] = json!(self.angle);
                }
            }
            Background::Theme | Background::Transparent => {}
        }
        if let Some(t) = self.theme {
            v["theme"] = json!(t);
        }
        for (k, x) in &self.other {
            v[k.as_str()] = x.clone();
        }
        if let Ok(Value::Object(all)) = serde_json::to_value(&self.words) {
            for k in WORD_KEYS {
                if let Some(x) = all.get(k) {
                    v[k] = x.clone();
                }
            }
        }
    }

    /// Take the values `m` sets (a preset or your defaults); values it
    /// leaves out stay.
    pub fn apply(&mut self, m: &Map<String, Value>) {
        let rgb = |v: &Value| v.as_str().and_then(Rgb::parse).map(|c| c.0);
        if let Some(b) = m
            .get("background")
            .and_then(|v| serde_json::from_value(v.clone()).ok())
        {
            self.background = b;
        }
        if let Some(c) = m.get("color").and_then(rgb) {
            self.color = Some(c);
        }
        if let Some(c) = m.get("top").and_then(rgb) {
            self.top = Some(c);
        }
        if let Some(c) = m.get("bottom").and_then(rgb) {
            self.bottom = Some(c);
        }
        if let Some(a) = m.get("angle").and_then(Value::as_f64) {
            self.angle = a;
        }
        if let Some(t) = m
            .get("theme")
            .and_then(|v| serde_json::from_value(v.clone()).ok())
        {
            self.theme = Some(t);
        }
        if let Some(w) = m.get("line_width") {
            self.other.insert("line_width".into(), w.clone());
        }
        let words: Map<String, Value> = m
            .iter()
            .filter(|(k, _)| WORD_KEYS.contains(&k.as_str()))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        if !words.is_empty()
            && let Ok(w) = export_look::layered(&[&export_look::values(&self.words), &words])
        {
            self.words = w;
        }
    }
}

/// The size choice and the other values a preset sets for the window's
/// size, dpi and overlays: `(scale, width, height)` as the size, then
/// the rest is read by each window.
pub fn size_of(m: &Map<String, Value>) -> Option<crate::export_dialog::SizeChoice> {
    use crate::export_dialog::SizeChoice;
    let w = m.get("width").and_then(Value::as_u64);
    let h = m.get("height").and_then(Value::as_u64);
    let sc = m.get("scale").and_then(Value::as_f64);
    match (w, h, sc) {
        (Some(1920), Some(1080), _) => Some(SizeChoice::FullHd),
        (Some(3840), Some(2160), _) => Some(SizeChoice::Uhd),
        (Some(_), Some(_), _) => Some(SizeChoice::Custom),
        (None, None, Some(k)) if (1.0..=8.0).contains(&k) && k.fract() == 0.0 => {
            Some(SizeChoice::Scale(k as u8))
        }
        _ => None,
    }
}

impl MurmelApp {
    fn bg_name(&self, b: Background) -> String {
        self.i18n.tr(&format!("export-bg-{}", b.key()))
    }

    fn theme_name(&self, t: Option<Theme>) -> String {
        match t {
            None => self.i18n.tr("export-theme-window"),
            Some(Theme::Dark) => self.i18n.tr("export-theme-dark"),
            Some(Theme::Light) => self.i18n.tr("export-theme-light"),
            Some(Theme::System) => self.i18n.tr("export-theme-system"),
        }
    }

    /// A colour well named `key`, showing `value` or `fallback`.
    fn color_row(&self, ui: &mut Ui, key: &str, value: &mut Option<[u8; 3]>, fallback: Rgb) {
        let name = self.i18n.tr(key);
        ui.label(&name);
        let mut rgb = value.unwrap_or(fallback.0);
        let r = egui::color_picker::color_edit_button_srgb(ui, &mut rgb);
        r.widget_info(|| WidgetInfo::labeled(Role::ColorWell, true, name.clone()));
        if rgb != value.unwrap_or(fallback.0) {
            *value = Some(rgb);
        }
        ui.end_row();
    }

    /// The background and theme rows, inside the window's grid; the
    /// responses for the right-click "Save as default".
    pub(crate) fn look_rows(
        &self,
        ui: &mut Ui,
        e: &mut LookEdit,
        transparent_ok: bool,
        dark: bool,
    ) -> Vec<Response> {
        let mut out = Vec::new();
        let name = self.i18n.tr("export-background");
        let label = ui.label(&name);
        let r = egui::ComboBox::from_id_salt("export-background")
            .selected_text(self.bg_name(e.background))
            .width(190.0)
            .show_ui(ui, |ui| {
                for b in Background::ALL {
                    if b == Background::Transparent && !transparent_ok {
                        continue;
                    }
                    ui.selectable_value(&mut e.background, b, self.bg_name(b));
                }
            })
            .response
            .labelled_by(label.id);
        out.push(r);
        ui.end_row();
        let t = &self.session.tokens;
        let p = t.palette(e.theme.map_or(dark, |th| th.is_dark(Some(dark))));
        match e.background {
            Background::Solid => {
                self.color_row(ui, "export-bg-color", &mut e.color, t.export.solid);
            }
            Background::Gradient => {
                self.color_row(ui, "export-bg-top", &mut e.top, p.viewport_top);
                self.color_row(ui, "export-bg-bottom", &mut e.bottom, p.viewport_bottom);
                let name = self.i18n.tr("export-bg-angle");
                let label = ui.label(&name);
                let r = ui
                    .add(
                        egui::DragValue::new(&mut e.angle)
                            .range(-360.0..=360.0)
                            .speed(1.0)
                            .suffix("°"),
                    )
                    .labelled_by(label.id);
                out.push(r);
                ui.end_row();
            }
            Background::Theme | Background::Transparent => {}
        }
        let name = self.i18n.tr("export-theme");
        let label = ui.label(&name);
        let r = egui::ComboBox::from_id_salt("export-theme")
            .selected_text(self.theme_name(e.theme))
            .width(190.0)
            .show_ui(ui, |ui| {
                for th in [None, Some(Theme::Dark), Some(Theme::Light)] {
                    ui.selectable_value(&mut e.theme, th, self.theme_name(th));
                }
            })
            .response
            .labelled_by(label.id);
        out.push(r);
        ui.end_row();
        out
    }

    fn anchor_name(&self, a: Anchor) -> String {
        self.i18n
            .tr(&format!("export-at-{}", a.key().replace('_', "-")))
    }

    /// A pulldown of the eight places, labelled by `label`.
    fn anchor_box(&self, ui: &mut Ui, salt: &str, a: &mut Anchor, label: egui::Id) -> Response {
        egui::ComboBox::from_id_salt(salt)
            .selected_text(self.anchor_name(*a))
            .width(120.0)
            .show_ui(ui, |ui| {
                for x in Anchor::ALL {
                    ui.selectable_value(a, x, self.anchor_name(x));
                }
            })
            .response
            .labelled_by(label)
    }

    /// A row: a label named `key` and the place pulldown.
    fn anchor_row(&self, ui: &mut Ui, key: &str, a: &mut Anchor) -> Response {
        let label = ui.label(self.i18n.tr(key));
        let r = self.anchor_box(ui, key, a, label.id);
        ui.end_row();
        r
    }

    /// The section "Texts and layout": the title, your texts with their
    /// fields, the timestamp, where the legend, triad and time sit, the
    /// legend's direction and the overlays' size (the maintainer's cards
    /// of 2026-12-13); the responses for "Save as default".
    pub(crate) fn words_rows(&self, ui: &mut Ui, e: &mut LookEdit, dark: bool) -> Vec<Response> {
        let mut out = Vec::new();
        let w = &mut e.words;
        let secondary = crate::style::color(self.session.tokens.palette(dark).text_secondary);
        egui::CollapsingHeader::new(self.i18n.tr("export-words"))
            .id_salt("export-words")
            .show(ui, |ui| {
                egui::Grid::new("export-words-grid")
                    .num_columns(2)
                    .spacing([10.0, 6.0])
                    .show(ui, |ui| {
                        let label = ui.label(self.i18n.tr("export-title-text"));
                        out.push(
                            ui.add(egui::TextEdit::singleline(&mut w.title).desired_width(190.0))
                                .labelled_by(label.id),
                        );
                        ui.end_row();
                        let label = ui.label(self.i18n.tr("export-title-at"));
                        ui.horizontal(|ui| {
                            out.push(self.anchor_box(
                                ui,
                                "export-title-at",
                                &mut w.title_at,
                                label.id,
                            ));
                            out.push(
                                ui.add(
                                    egui::DragValue::new(&mut w.title_size)
                                        .range(
                                            export_look::TEXT_SIZES.0..=export_look::TEXT_SIZES.1,
                                        )
                                        .suffix(" pt"),
                                )
                                .labelled_by(label.id),
                            );
                        });
                        ui.end_row();
                        let mut remove = None;
                        for (k, t) in w.texts.iter_mut().enumerate() {
                            let name = self
                                .i18n
                                .tr_args("export-text-n", &[("n", (k as i64 + 1).into())]);
                            let label = ui.label(&name);
                            out.push(
                                ui.add(
                                    egui::TextEdit::multiline(&mut t.text)
                                        .desired_rows(2)
                                        .desired_width(190.0),
                                )
                                .labelled_by(label.id),
                            );
                            ui.end_row();
                            ui.label("");
                            ui.horizontal(|ui| {
                                out.push(self.anchor_box(
                                    ui,
                                    &format!("export-text-at-{k}"),
                                    &mut t.at,
                                    label.id,
                                ));
                                out.push(
                                    ui.add(
                                        egui::DragValue::new(&mut t.size)
                                            .range(
                                                export_look::TEXT_SIZES.0
                                                    ..=export_look::TEXT_SIZES.1,
                                            )
                                            .suffix(" pt"),
                                    )
                                    .labelled_by(label.id),
                                );
                            });
                            ui.end_row();
                            ui.label("");
                            ui.horizontal(|ui| {
                                let fallback = self.session.tokens.palette(dark).text_primary;
                                let mut rgb = t.color.unwrap_or(fallback).0;
                                let cname = self.i18n.tr("export-text-color");
                                let r = egui::color_picker::color_edit_button_srgb(ui, &mut rgb);
                                r.widget_info(|| {
                                    WidgetInfo::labeled(Role::ColorWell, true, cname.clone())
                                });
                                if rgb != t.color.unwrap_or(fallback).0 {
                                    t.color = Some(Rgb(rgb));
                                }
                                let oname = self.i18n.tr("export-text-opacity");
                                let mut pct = (t.opacity * 100.0).round();
                                let r = ui.add(
                                    egui::DragValue::new(&mut pct)
                                        .range(0.0..=100.0)
                                        .suffix(" %"),
                                );
                                r.widget_info(|| {
                                    WidgetInfo::labeled(Role::SpinButton, true, oname.clone())
                                });
                                t.opacity = pct / 100.0;
                                out.push(r);
                                out.push(
                                    ui.checkbox(&mut t.panel, self.i18n.tr("export-text-panel")),
                                );
                                if ui.button(self.i18n.tr("export-text-remove")).clicked() {
                                    remove = Some(k);
                                }
                            });
                            ui.end_row();
                        }
                        if let Some(k) = remove {
                            w.texts.remove(k);
                        }
                        ui.label("");
                        if ui
                            .add_enabled(
                                w.texts.len() < export_look::MAX_TEXTS,
                                egui::Button::new(self.i18n.tr("export-text-add")),
                            )
                            .clicked()
                        {
                            w.texts.push(TextItem {
                                text: String::new(),
                                at: Anchor::TopLeft,
                                size: export_look::TEXT_PT,
                                color: None,
                                opacity: 1.0,
                                panel: true,
                            });
                        }
                        ui.end_row();
                        ui.label("");
                        ui.label(
                            egui::RichText::new(self.i18n.tr_args(
                                "export-fields",
                                &[(
                                    "fields",
                                    murmel_tools::picture_text::PLACEHOLDERS.join(" ").into(),
                                )],
                            ))
                            .small()
                            .color(secondary),
                        );
                        ui.end_row();

                        ui.label("");
                        out.push(ui.checkbox(&mut w.timestamp, self.i18n.tr("export-timestamp")));
                        ui.end_row();
                        if w.timestamp {
                            let label = ui.label(self.i18n.tr("export-timestamp-format"));
                            let fname =
                                |f: StampFormat| self.i18n.tr(&format!("export-stamp-{}", f.key()));
                            out.push(
                                egui::ComboBox::from_id_salt("export-timestamp-format")
                                    .selected_text(fname(w.timestamp_format))
                                    .width(190.0)
                                    .show_ui(ui, |ui| {
                                        for f in StampFormat::ALL {
                                            ui.selectable_value(
                                                &mut w.timestamp_format,
                                                f,
                                                fname(f),
                                            );
                                        }
                                    })
                                    .response
                                    .labelled_by(label.id),
                            );
                            ui.end_row();
                            if w.timestamp_format == StampFormat::Custom {
                                let label = ui.label(self.i18n.tr("export-timestamp-pattern"));
                                out.push(
                                    ui.add(
                                        egui::TextEdit::singleline(&mut w.timestamp_pattern)
                                            .desired_width(190.0),
                                    )
                                    .labelled_by(label.id),
                                );
                                ui.end_row();
                            }
                            ui.label("");
                            let pattern = w.timestamp_format.pattern(&w.timestamp_pattern);
                            let preview = match murmel_tools::picture_text::stamp_now(&pattern) {
                                Ok(t) => t,
                                Err(d) => d.message,
                            };
                            ui.label(egui::RichText::new(preview).small().color(secondary));
                            ui.end_row();
                            out.push(self.anchor_row(
                                ui,
                                "export-timestamp-at",
                                &mut w.timestamp_at,
                            ));
                        }

                        out.push(self.anchor_row(ui, "export-legend-at", &mut w.legend_at));
                        let label = ui.label(self.i18n.tr("export-legend-orientation"));
                        let oname = |o: Orientation| {
                            self.i18n.tr(match o {
                                Orientation::Vertical => "export-legend-vertical",
                                Orientation::Horizontal => "export-legend-horizontal",
                            })
                        };
                        out.push(
                            egui::ComboBox::from_id_salt("export-legend-orientation")
                                .selected_text(oname(w.legend_orientation))
                                .width(120.0)
                                .show_ui(ui, |ui| {
                                    for o in [Orientation::Vertical, Orientation::Horizontal] {
                                        ui.selectable_value(&mut w.legend_orientation, o, oname(o));
                                    }
                                })
                                .response
                                .labelled_by(label.id),
                        );
                        ui.end_row();
                        out.push(self.anchor_row(ui, "export-axes-at", &mut w.axes_at));
                        if self.session.series.is_some() {
                            out.push(self.anchor_row(ui, "export-time-at", &mut w.time_at));
                        }
                        let label = ui.label(self.i18n.tr("export-overlay-scale"));
                        let mut pct = (w.overlay_scale * 100.0).round();
                        out.push(
                            ui.add(
                                egui::Slider::new(
                                    &mut pct,
                                    export_look::OVERLAY_SCALE.0 * 100.0
                                        ..=export_look::OVERLAY_SCALE.1 * 100.0,
                                )
                                .suffix(" %"),
                            )
                            .labelled_by(label.id),
                        );
                        w.overlay_scale = pct / 100.0;
                        ui.end_row();
                    });
            });
        out
    }

    /// The section "Logo and watermark": a PNG or SVG logo with its
    /// place, width and opacity; a watermark of text or the logo,
    /// diagonal or in a corner (the maintainer's cards of 2026-12-13);
    /// the responses for "Save as default".
    pub(crate) fn mark_rows(&self, ui: &mut Ui, e: &mut LookEdit, dark: bool) -> Vec<Response> {
        let mut out = Vec::new();
        let w = &mut e.words;
        let pct = |ui: &mut Ui, v: &mut f64, label: egui::Id| {
            let mut p = (*v * 100.0).round();
            let r = ui
                .add(egui::DragValue::new(&mut p).range(0.0..=100.0).suffix(" %"))
                .labelled_by(label);
            *v = p / 100.0;
            r
        };
        egui::CollapsingHeader::new(self.i18n.tr("export-marks"))
            .id_salt("export-marks")
            .show(ui, |ui| {
                egui::Grid::new("export-marks-grid")
                    .num_columns(2)
                    .spacing([10.0, 6.0])
                    .show(ui, |ui| {
                        let label = ui.label(self.i18n.tr("export-logo"));
                        ui.horizontal(|ui| {
                            out.push(
                                ui.add(
                                    egui::TextEdit::singleline(&mut w.logo).desired_width(140.0),
                                )
                                .labelled_by(label.id),
                            );
                            if ui.button(self.i18n.tr("export-logo-choose")).clicked()
                                && let Some(p) = rfd::FileDialog::new()
                                    .add_filter("PNG, SVG", &["png", "svg"])
                                    .pick_file()
                            {
                                w.logo = p.display().to_string();
                            }
                        });
                        ui.end_row();
                        let has_logo = !w.logo.trim().is_empty();
                        if has_logo && !w.watermark_logo {
                            out.push(self.anchor_row(ui, "export-logo-at", &mut w.logo_at));
                            let label = ui.label(self.i18n.tr("export-logo-size"));
                            out.push(
                                ui.add(
                                    egui::Slider::new(
                                        &mut w.logo_size,
                                        export_look::LOGO_SIZE.0..=export_look::LOGO_SIZE.1,
                                    )
                                    .suffix(" %"),
                                )
                                .labelled_by(label.id),
                            );
                            ui.end_row();
                            let label = ui.label(self.i18n.tr("export-logo-opacity"));
                            out.push(pct(ui, &mut w.logo_opacity, label.id));
                            ui.end_row();
                        }
                        let label = ui.label(self.i18n.tr("export-watermark"));
                        out.push(
                            ui.add_enabled(
                                !w.watermark_logo,
                                egui::TextEdit::singleline(&mut w.watermark).desired_width(190.0),
                            )
                            .labelled_by(label.id),
                        );
                        ui.end_row();
                        ui.label("");
                        out.push(ui.add_enabled(
                            has_logo || w.watermark_logo,
                            egui::Checkbox::new(
                                &mut w.watermark_logo,
                                self.i18n.tr("export-watermark-logo"),
                            ),
                        ));
                        ui.end_row();
                        if !w.watermark.trim().is_empty() || w.watermark_logo {
                            let label = ui.label(self.i18n.tr("export-watermark-mode"));
                            let mname = |m: WatermarkMode| {
                                self.i18n.tr(&format!("export-watermark-{}", m.key()))
                            };
                            out.push(
                                egui::ComboBox::from_id_salt("export-watermark-mode")
                                    .selected_text(mname(w.watermark_mode))
                                    .width(120.0)
                                    .show_ui(ui, |ui| {
                                        for m in [WatermarkMode::Diagonal, WatermarkMode::Corner] {
                                            ui.selectable_value(&mut w.watermark_mode, m, mname(m));
                                        }
                                    })
                                    .response
                                    .labelled_by(label.id),
                            );
                            ui.end_row();
                            if w.watermark_mode == WatermarkMode::Corner {
                                out.push(self.anchor_row(
                                    ui,
                                    "export-watermark-at",
                                    &mut w.watermark_at,
                                ));
                            }
                            if w.watermark_logo {
                                let label = ui.label(self.i18n.tr("export-logo-size"));
                                out.push(
                                    ui.add(
                                        egui::Slider::new(
                                            &mut w.logo_size,
                                            export_look::LOGO_SIZE.0..=export_look::LOGO_SIZE.1,
                                        )
                                        .suffix(" %"),
                                    )
                                    .labelled_by(label.id),
                                );
                                ui.end_row();
                            } else {
                                let label = ui.label(self.i18n.tr("export-watermark-size"));
                                out.push(
                                    ui.add(
                                        egui::DragValue::new(&mut w.watermark_size)
                                            .range(
                                                export_look::WATERMARK_SIZES.0
                                                    ..=export_look::WATERMARK_SIZES.1,
                                            )
                                            .suffix(" pt"),
                                    )
                                    .labelled_by(label.id),
                                );
                                ui.end_row();
                                let fallback = self.session.tokens.palette(dark).text_primary;
                                let mut c = w.watermark_color.map(|c| c.0);
                                self.color_row(ui, "export-watermark-color", &mut c, fallback);
                                w.watermark_color = c.map(Rgb);
                            }
                            let label = ui.label(self.i18n.tr("export-watermark-opacity"));
                            out.push(pct(ui, &mut w.watermark_opacity, label.id));
                            ui.end_row();
                        }
                    });
            });
        out
    }

    /// The print size and supersampling rows inside the window's grid
    /// (the maintainer's cards of 2026-12-13, "Print size plus presets"
    /// and "1x, 2x, 3x choice"); `print` false leaves the paper out (a
    /// movie's window). The responses for "Save as default".
    pub(crate) fn print_rows(&self, ui: &mut Ui, e: &mut LookEdit, print: bool) -> Vec<Response> {
        let mut out = Vec::new();
        let w = &mut e.words;
        if print {
            let label = ui.label(self.i18n.tr("export-paper"));
            let pname = |p: Option<Paper>| match p {
                None => self.i18n.tr("export-paper-none"),
                Some(p) => self
                    .i18n
                    .tr(&format!("export-paper-{}", p.key().replace('_', "-"))),
            };
            ui.horizontal(|ui| {
                out.push(
                    egui::ComboBox::from_id_salt("export-paper")
                        .selected_text(pname(w.paper))
                        .width(150.0)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut w.paper, None, pname(None));
                            for p in Paper::ALL {
                                ui.selectable_value(&mut w.paper, Some(p), pname(Some(p)));
                            }
                        })
                        .response
                        .labelled_by(label.id),
                );
                if w.paper.is_some_and(|p| p.mm().1.is_some()) {
                    out.push(ui.checkbox(&mut w.landscape, self.i18n.tr("export-landscape")));
                }
            });
            ui.end_row();
        }
        ui.label("");
        let r = ui.checkbox(&mut w.ray_traced, self.i18n.tr("export-ray-traced"));
        out.push(r.on_hover_text(self.i18n.tr(if print {
            "export-ray-traced-tip"
        } else {
            "movie-ray-traced-tip"
        })));
        ui.end_row();
        if w.ray_traced {
            // Every ray takes its own place in the pixel: nothing to
            // sample more finely.
            let label = ui.label(self.i18n.tr("export-rays"));
            let (least, most) = export_look::RAYS;
            out.push(
                ui.add(
                    egui::DragValue::new(&mut w.rays)
                        .range(least..=most)
                        .speed(2.0),
                )
                .labelled_by(label.id)
                .on_hover_text(self.i18n.tr("export-rays-tip")),
            );
            ui.end_row();
            return out;
        }
        let label = ui.label(self.i18n.tr("export-supersample"));
        let sname = |k: u8| {
            self.i18n
                .tr_args("export-supersample-n", &[("n", (k as i64).into())])
        };
        out.push(
            egui::ComboBox::from_id_salt("export-supersample")
                .selected_text(sname(w.supersample))
                .width(150.0)
                .show_ui(ui, |ui| {
                    for k in 1..=3u8 {
                        ui.selectable_value(&mut w.supersample, k, sname(k));
                    }
                })
                .response
                .labelled_by(label.id),
        );
        ui.end_row();
        out
    }

    /// The file type, JPEG quality and recipe rows inside the image
    /// window's grid (the maintainer's cards of 2026-12-13, "PNG, JPEG,
    /// TIFF, WebP" and "Recipe + restore view"). The responses for "Save
    /// as default".
    pub(crate) fn file_rows(&self, ui: &mut Ui, e: &mut LookEdit) -> Vec<Response> {
        let mut out = Vec::new();
        let w = &mut e.words;
        let label = ui.label(self.i18n.tr("export-format"));
        out.push(
            egui::ComboBox::from_id_salt("export-format")
                .selected_text(w.format.name())
                .width(150.0)
                .show_ui(ui, |ui| {
                    for f in FileFormat::ALL {
                        ui.selectable_value(&mut w.format, f, f.name());
                    }
                })
                .response
                .labelled_by(label.id),
        );
        ui.end_row();
        if w.format == FileFormat::Jpeg {
            let label = ui.label(self.i18n.tr("export-jpeg-quality"));
            out.push(
                ui.add(egui::Slider::new(
                    &mut w.jpeg_quality,
                    JPEG_QUALITY.0..=JPEG_QUALITY.1,
                ))
                .labelled_by(label.id),
            );
            ui.end_row();
        }
        ui.label("");
        out.push(ui.checkbox(&mut w.recipe, self.i18n.tr("export-recipe")));
        ui.end_row();
        out
    }

    /// The preset row inside the window's grid: pick a preset to take its
    /// values, keep the window's look under a name, delete the one picked.
    pub(crate) fn preset_rows(
        &self,
        ui: &mut Ui,
        picked: &mut Option<String>,
        new_name: &mut String,
    ) -> Option<PresetAction> {
        let mut act = None;
        let name = self.i18n.tr("export-preset");
        let label = ui.label(&name);
        ui.horizontal(|ui| {
            let none = self.i18n.tr("export-preset-none");
            egui::ComboBox::from_id_salt("export-preset")
                .selected_text(picked.clone().unwrap_or(none))
                .width(150.0)
                .show_ui(ui, |ui| {
                    for n in self.session.export_presets.keys() {
                        if ui
                            .selectable_label(picked.as_deref() == Some(n), n)
                            .clicked()
                        {
                            *picked = Some(n.clone());
                            act = Some(PresetAction::Apply(n.clone()));
                        }
                    }
                })
                .response
                .labelled_by(label.id);
            if let Some(n) = picked.clone()
                && ui
                    .add_enabled(
                        self.session.export_presets.contains_key(&n),
                        egui::Button::new(self.i18n.tr("export-preset-delete")),
                    )
                    .clicked()
            {
                act = Some(PresetAction::Delete(n));
                *picked = None;
            }
        });
        ui.end_row();
        let name = self.i18n.tr("export-preset-name");
        let label = ui.label(&name);
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(new_name).desired_width(150.0))
                .labelled_by(label.id);
            let ok = murmel_engine::export_look::check_preset_name(new_name).is_ok();
            if ui
                .add_enabled(ok, egui::Button::new(self.i18n.tr("export-preset-save")))
                .clicked()
            {
                act = Some(PresetAction::Save(new_name.trim().to_string()));
                *picked = Some(new_name.trim().to_string());
                new_name.clear();
            }
        });
        ui.end_row();
        act
    }

    /// The right-click entries that keep `values` (the window's look) as
    /// the look new exports start from.
    pub(crate) fn export_default_menu(
        &self,
        r: &Response,
        values: &Value,
    ) -> Option<(&'static str, Value)> {
        let mut call = None;
        r.context_menu(|ui| {
            call = self.kind_all_default_entries(
                ui,
                Kind::Export,
                json!({"kind": Kind::Export.key(), "values": values}),
            );
        });
        call
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: the window's background goes into the tool's input as
    /// the card has it (the solid colour only for solid, the gradient's
    /// colours and angle only for gradient, no transparent MP4), and a
    /// preset's values come back into the window. Breaks if a picked
    /// colour were lost on the way to export.image or a preset applied
    /// only half; the window test exports one background.
    #[test]
    fn look_to_input_and_back() {
        let mut e = LookEdit {
            background: Background::Gradient,
            top: Some([255, 0, 0]),
            angle: 90.0,
            color: Some([1, 2, 3]),
            ..LookEdit::default()
        };
        let mut v = json!({});
        e.put(&mut v, true);
        assert_eq!(v["background"], "gradient");
        assert_eq!(v["top"], "#FF0000");
        assert_eq!(v["angle"], 90.0);
        assert!(v.get("color").is_none() && v.get("bottom").is_none());
        e.background = Background::Transparent;
        let mut v = json!({});
        e.put(&mut v, false);
        assert_eq!(v["background"], "theme");
        let preset =
            json!({"background": "solid", "color": "#00FF00", "theme": "light", "line_width": 3});
        let mut f = LookEdit::default();
        f.apply(preset.as_object().unwrap_or(&Map::new()));
        assert_eq!(f.background, Background::Solid);
        assert_eq!(f.color, Some([0, 255, 0]));
        assert_eq!(f.theme, Some(Theme::Light));
        let mut v = json!({});
        f.put(&mut v, true);
        assert_eq!(v["line_width"], 3);
        assert_eq!(v["color"], "#00FF00");
    }
}
