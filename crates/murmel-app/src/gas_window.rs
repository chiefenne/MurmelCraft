//! The window of flames, smoke and fog (`window.gas`; the maintainer's
//! card 7 of 2027-01-01): which parts show, the field each is made from,
//! and how strong it is. Every change calls `gas.set`, `gas.clear` or
//! `settings.set_default`.

use egui::{Color32, RichText, Role, Ui, WidgetInfo};
use murmel_engine::Item;
use murmel_engine::gas::{self, Detail, Gas, Kind, Part};
use murmel_engine::theme::Rgb;
use serde_json::{Value, json};

use crate::app::MurmelApp;
use crate::panels::number;
use crate::porous_panel::slider;
use crate::style::{color, icon};
use crate::tree_ui::{self, Look};

/// The state of the window.
#[derive(Clone, Debug, Default)]
pub(crate) struct GasWindow {
    pub open: bool,
    /// Why the last change was refused.
    pub error: Option<String>,
}

type Calls = Vec<(&'static str, Value)>;

impl MurmelApp {
    pub(crate) fn gas_window(&mut self, ctx: &egui::Context) {
        if !self.gas.open {
            return;
        }
        let p = self.palette(ctx).clone();
        let secondary = color(p.text_secondary);
        let mut open = true;
        let mut calls = Calls::new();
        egui::Window::new(self.i18n.tr("gas-title"))
            .id(egui::Id::unique("gas"))
            .open(&mut open)
            .collapsible(true)
            .resizable(false)
            .default_width(380.0)
            // (beside the model tree, whose row it belongs to)
            .default_pos(self.viewport_rect.min + egui::vec2(16.0, 16.0))
            .show(ctx, |ui| {
                ui.label(
                    RichText::new(self.i18n.tr("gas-note"))
                        .small()
                        .color(secondary),
                );
                if self.session.fields().is_none_or(|f| f.is_empty()) {
                    ui.label(self.i18n.tr("derived-no-fields"));
                    return;
                }
                let shown = self.session.display.gas.as_ref();
                for k in Kind::ALL {
                    ui.separator();
                    self.gas_part_rows(ui, k, shown, secondary, &mut calls);
                }
                ui.separator();
                let Some(g) = shown else {
                    return;
                };
                ui.horizontal(|ui| {
                    ui.label(self.i18n.tr("default-gas-detail"));
                    for d in Detail::ALL {
                        let text = self.i18n.tr(&format!("gas-detail-{}", d.key()));
                        if ui.radio(g.detail == d, text).clicked() && g.detail != d {
                            calls.push(("gas.set", json!({ "detail": d })));
                        }
                    }
                });
                ui.horizontal(|ui| {
                    if let Some(a) = self.default_entries(ui, Item::Gas, &[]) {
                        calls.push(a);
                    }
                    if ui.button(self.i18n.tr("tree-gas-remove")).clicked() {
                        calls.push(("gas.clear", json!({})));
                    }
                });
                if let Some(e) = &self.gas.error {
                    ui.label(RichText::new(e).small().color(color(p.status_error)));
                }
            });
        self.gas.open = open;
        for (tool, input) in calls {
            let e = self.call_envelope(tool, input);
            self.gas.error = e
                .diagnostics
                .first()
                .filter(|_| !e.ok())
                .map(|d| d.message.clone());
        }
    }

    /// Part `k`: its box, and while it shows, its field and numbers.
    fn gas_part_rows(
        &self,
        ui: &mut Ui,
        k: Kind,
        shown: Option<&Gas>,
        secondary: Color32,
        calls: &mut Calls,
    ) {
        let name = self.i18n.tr(&format!("gas-{}", k.key()));
        let part = shown.and_then(|g| g.part(k));
        let mut on = part.is_some_and(|p| p.enabled) && shown.is_some_and(|g| g.enabled);
        let turn = match part {
            // (all of it may be hidden: a part turned on shows it)
            Some(_) => Some(json!({"part": k, "enabled": !on})),
            None => murmel_tools::commands::gas_part(&self.session, k),
        };
        let r = ui
            .add_enabled(turn.is_some(), egui::Checkbox::new(&mut on, name.as_str()))
            .on_hover_text(self.i18n.tr(&format!("gas-{}-tip", k.key())));
        if r.clicked()
            && let Some(t) = turn
        {
            calls.push(("gas.set", t));
        }
        let Some(part) = part.filter(|_| on) else {
            return;
        };
        ui.push_id(k.key(), |ui| {
            ui.indent(k.key(), |ui| {
                self.gas_numbers(ui, k, &name, part, secondary, calls);
            });
        });
    }

    fn gas_numbers(
        &self,
        ui: &mut Ui,
        k: Kind,
        name: &str,
        part: &Part,
        secondary: Color32,
        calls: &mut Calls,
    ) {
        let (Some(set), Some(m)) = (self.session.fields(), &self.session.mesh) else {
            return;
        };
        let mut push = |mut v: Value| {
            v["part"] = json!(k);
            calls.push(("gas.set", v));
        };
        // Each control says which part it is of: "Fire: From".
        let of = |key: &str| format!("{name}: {}", self.i18n.tr(key));
        ui.horizontal(|ui| {
            ui.label(self.i18n.tr("gas-field"));
            crate::field::pick(ui, "gas-field", &of("gas-field"), &part.field.name, |ui| {
                for n in set
                    .names()
                    .into_iter()
                    .filter(|n| gas::usable(set, n, false))
                {
                    if ui.selectable_label(part.field.name == n, n).clicked() {
                        push(json!({ "field": n }));
                        ui.close();
                    }
                }
            });
            ui.add_space(8.0);
            if k == Kind::Fire {
                ui.label(self.i18n.tr("gas-temperature"));
                let itself = self.i18n.tr("gas-temperature-itself");
                let now = part.temperature.as_deref().unwrap_or(&itself);
                crate::field::pick(ui, "gas-temperature", &of("gas-temperature"), now, |ui| {
                    let none = part.temperature.is_none();
                    if ui.selectable_label(none, &itself).clicked() {
                        push(json!({"temperature": ""}));
                        ui.close();
                    }
                    for n in set
                        .names()
                        .into_iter()
                        .filter(|n| gas::usable(set, n, true))
                    {
                        let on = part.temperature.as_deref() == Some(n);
                        if ui.selectable_label(on, n).clicked() {
                            push(json!({ "temperature": n }));
                            ui.close();
                        }
                    }
                });
            } else {
                ui.label(self.i18n.tr("gas-color"));
                let mut rgb = part.color.0;
                let r = egui::color_picker::color_edit_button_srgb(ui, &mut rgb);
                let named = of("gas-color");
                r.widget_info(|| WidgetInfo::labeled(Role::ColorWell, true, named.clone()));
                if r.changed() {
                    push(json!({ "color": Rgb(rgb).hex() }));
                }
            }
        });
        let values = set.range_of(&m.mesh, &part.field);
        ui.horizontal(|ui| {
            let (lo, hi) = values.unwrap_or((part.from, part.to));
            let speed = ((hi - lo) / 300.0).max(1e-9);
            for (key, now) in [("from", part.from), ("to", part.to)] {
                let l = ui.label(self.i18n.tr(&format!("gas-{key}")));
                let mut x = now;
                let r = ui
                    .add(egui::DragValue::new(&mut x).speed(speed).max_decimals(6))
                    .labelled_by(l.id);
                if r.changed() {
                    push(json!({ key: x }));
                }
            }
            if let Some((lo, hi)) = values {
                ui.label(
                    RichText::new(self.i18n.tr_args(
                        "gas-values",
                        &[("from", number(lo).into()), ("to", number(hi).into())],
                    ))
                    .small()
                    .color(secondary),
                );
            }
        });
        let amount = if k.shines() { "brightness" } else { "density" };
        let mut x = part.amount;
        if slider(
            ui,
            self.i18n.tr(&format!("gas-{amount}")),
            &mut x,
            0.01..=100.0,
            true,
        ) {
            push(json!({ amount: x }));
        }
        let mut x = part.power;
        if slider(ui, self.i18n.tr("gas-power"), &mut x, gas::POWERS, true) {
            push(json!({ "power": x }));
        }
    }

    /// The row of the gas in the model tree: the eye, the label (a click
    /// selects it, a double-click fits it), and a context menu with its
    /// parts, its window, saving defaults and removing it.
    pub(crate) fn gas_row(
        &self,
        ui: &mut Ui,
        look: &Look,
        p: &murmel_engine::theme::Palette,
    ) -> Option<(&'static str, Value)> {
        let d = &self.session.display;
        let g = d.gas.as_ref()?;
        let item = Item::Gas;
        let id = item.id(self.session.mesh_or_empty());
        let label = self.i18n.tr("tree-gas");
        let mut action = None;
        tree_ui::row_with(ui, look, |ui, sel| {
            if self.eye(ui, g.enabled, &label, p).clicked() {
                action = Some(("gas.set", json!({"enabled": !g.enabled})));
            }
            tree_ui::glyph(ui, look, Some(icon::FLAME));
            let selected = d.is_selected(item);
            *sel = selected;
            let text = if g.enabled {
                RichText::new(&label)
            } else {
                RichText::new(&label).color(color(p.text_secondary))
            };
            let r = tree_ui::name(ui, text);
            r.widget_info(|| WidgetInfo::selected(Role::Button, true, selected, label.clone()));
            let r = r.on_hover_text(self.i18n.tr("tree-gas-tip"));
            if r.clicked() {
                action = Some(("select.item", json!({ "item": id })));
            }
            if r.double_clicked() {
                action = Some(("view.fit", json!({ "item": id })));
            }
            r.context_menu(|ui| {
                for k in Kind::ALL {
                    let mut on = g.part(k).is_some_and(|x| x.enabled);
                    let text = self.i18n.tr(&format!("gas-{}", k.key()));
                    if ui.checkbox(&mut on, text).clicked()
                        && let Some(v) = murmel_tools::commands::gas_part(&self.session, k)
                    {
                        action = Some(("gas.set", v));
                        ui.close();
                    }
                }
                ui.separator();
                if ui.button(self.i18n.tr("tree-gas-edit")).clicked() {
                    action = Some(("window.gas", json!({})));
                    ui.close();
                }
                ui.separator();
                if let Some(a) = self.default_entries(ui, item, &[]) {
                    action = Some(a);
                }
                if ui.button(self.i18n.tr("tree-gas-remove")).clicked() {
                    action = Some(("gas.clear", json!({})));
                    ui.close();
                }
            });
        });
        action
    }
}
