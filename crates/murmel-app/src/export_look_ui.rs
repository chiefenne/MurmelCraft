//! The rows the Export image and Export movie windows share for the look
//! of a picture (the maintainer's cards of 2026-12-13): the background
//! (the theme's gradient, transparent, a solid colour or your own
//! gradient with its angle), the picture's theme, the presets
//! (`export.preset_save`, `export.preset_delete`) and "Save as default"
//! on a right-click (`settings.set_default`, kind `export`).

use egui::{Response, Role, Ui, WidgetInfo};
use murmel_engine::defaults::Kind;
use murmel_engine::export_look::Background;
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
