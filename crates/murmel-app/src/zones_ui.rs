//! The problem zones in the Prepare for meshing panel (PM-14 to PM-16,
//! `docs/heal-and-problem-zones.md` section 4): the switch and the list
//! of zones in the Check step, red first, each with a line of why and
//! its options. Every button calls a tool (`zone.show`, `zone.go`,
//! `zone.set`).

use egui::{RichText, Sense, Stroke, Ui, vec2};
use serde_json::{Value, json};

use crate::app::MurmelApp;
use crate::style::color;

/// The options a zone row offers, in order, with their label keys.
const OPTIONS: [(&str, &str); 6] = [
    ("cap", "zone-option-cap"),
    ("relax", "zone-option-relax"),
    ("smaller_cells", "zone-option-smaller-cells"),
    ("resolve", "zone-option-resolve"),
    ("cad", "zone-option-cad"),
    ("auto", "zone-option-auto"),
];

impl MurmelApp {
    /// `zone.list` as last read, read again when the lines or the
    /// surface changed.
    fn zone_listing(&mut self) -> Option<Value> {
        let state = self.editor_state() ^ (self.session.surface_revision << 20);
        if let Some((k, v)) = &self.zone_list
            && *k == state
        {
            return Some(v.clone());
        }
        let v = self.session.zone_listing().ok()?;
        self.zone_list = Some((state, v.clone()));
        Some(v)
    }

    /// The Check step's part on the problem zones.
    pub(crate) fn zones_section(&mut self, ui: &mut Ui) {
        let p = self.palette(ui.ctx()).clone();
        let secondary = color(p.text_secondary);
        ui.add_space(6.0);
        ui.separator();
        let shown = self.session.display.zones.shown;
        let mut on = shown;
        let label = self.i18n.tr("zone-switch");
        let r = ui.checkbox(&mut on, &label);
        if self.tip(r, "zone.show").changed() {
            self.call("zone.show", json!({ "on": on }));
        }
        let Some(list) = self.zone_listing() else {
            ui.label(
                RichText::new(self.i18n.tr("zone-none-yet"))
                    .small()
                    .color(secondary),
            );
            return;
        };
        let zones = list["zones"].as_array().cloned().unwrap_or_default();
        let sum = &list["summary"];
        ui.label(
            RichText::new(self.i18n.tr_args(
                "zone-summary",
                &[
                    ("stop", sum["stop"].as_u64().unwrap_or(0).to_string().into()),
                    ("poor", sum["poor"].as_u64().unwrap_or(0).to_string().into()),
                    (
                        "decided",
                        sum["decided"].as_u64().unwrap_or(0).to_string().into(),
                    ),
                ],
            ))
            .small()
            .color(secondary),
        );
        if zones.is_empty() {
            ui.label(
                RichText::new(self.i18n.tr("zone-empty"))
                    .small()
                    .color(secondary),
            );
            return;
        }
        for z in &zones {
            self.zone_row(ui, &p, z);
            ui.add_space(3.0);
        }
    }

    fn zone_row(&mut self, ui: &mut Ui, p: &murmel_engine::theme::Palette, z: &Value) {
        let field = &self.session.tokens.mesh.field;
        let level = z["level"].as_str().unwrap_or("");
        let ink = match level {
            "stop" => color(field.zone_stop),
            "poor" => color(field.zone_poor),
            _ => color(field.zone_cap),
        };
        let number = z["number"].as_u64().unwrap_or(0);
        egui::Frame::NONE
            .stroke(Stroke::new(1.0, ink))
            .corner_radius(6.0)
            .inner_margin(egui::Margin::same(6))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
                    ui.painter().circle_filled(r.center(), 4.5, ink);
                    let kind = z["kind_key"].as_str().unwrap_or("");
                    ui.label(
                        RichText::new(self.i18n.tr_args(
                            "zone-row",
                            &[
                                ("number", number.to_string().into()),
                                ("kind", self.i18n.tr(&format!("prepare-kind-{kind}")).into()),
                                ("level", self.i18n.tr(&format!("zone-level-{level}")).into()),
                            ],
                        ))
                        .color(color(p.text_primary)),
                    );
                });
                // the crate's words: why, and for a cap what it did
                let mut why = z["why"].as_str().unwrap_or("").to_string();
                if let Some(w) = z["cap_refused"].as_str() {
                    why = format!(
                        "{why} {}",
                        self.i18n
                            .tr_args("zone-cap-refused", &[("why", w.to_string().into())])
                    );
                }
                ui.label(RichText::new(why).small().color(color(p.text_secondary)));
                ui.horizontal_wrapped(|ui| {
                    let b = ui.small_button(self.i18n.tr("prepare-small-go"));
                    if self.tip(b, "zone.go").clicked() {
                        self.call("zone.go", json!({ "number": number }));
                    }
                    for (key, label) in OPTIONS {
                        let o = &z["options"][key];
                        let ok = o["available"].as_bool().unwrap_or(false);
                        // an option done already is not offered again
                        let here = match key {
                            "cap" => z["action"] == "cap",
                            "relax" => z["action"] == "relax",
                            _ => false,
                        };
                        let text = self.i18n.tr(label);
                        let b = ui.add_enabled(ok && !here, egui::Button::new(&text).small());
                        let note = o["note"].as_str().map(str::to_string);
                        let b = self.tip_as(b, "zone.set", Some(text), note);
                        if b.clicked() {
                            self.call("zone.set", json!({ "number": number, "option": key }));
                        }
                    }
                });
            });
    }
}
