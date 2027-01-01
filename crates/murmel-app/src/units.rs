//! The units of the values shown (the maintainer's ask of 2027-01-01): the
//! unit row of a colour bar's menu, *Units* in Settings, and the question
//! at the first start of another MurmelCraft version whether its settings
//! are kept (the maintainer's card of the same day).

use egui::{RichText, Role, Ui, WidgetInfo};
use murmel_engine::shown_units::{Quantity, Shown};
use serde_json::{Value, json};

use crate::app::MurmelApp;

impl MurmelApp {
    /// How values of field `name` of the open result are shown.
    pub(crate) fn shown(&self, name: &str) -> Shown {
        let unit = self
            .session
            .fields()
            .and_then(|f| f.get(name))
            .and_then(|f| f.unit.as_deref());
        self.session.units.show(name, unit)
    }

    /// The units of the quantity `shown` is of, the one shown marked, and
    /// the button that keeps it as your default. Nothing for a quantity
    /// without other units.
    pub(crate) fn unit_rows(
        &self,
        ui: &mut Ui,
        shown: &Shown,
        calls: &mut Vec<(&'static str, Value)>,
    ) {
        let (Some(q), Some(now)) = (shown.quantity, shown.now()) else {
            return;
        };
        let label = self.i18n.tr("unit");
        ui.label(RichText::new(&label).small());
        ui.horizontal_wrapped(|ui| {
            for u in q.units() {
                let on = u == now;
                let r = ui.selectable_label(on, u.symbol);
                let name = format!("{label}: {}", u.symbol);
                r.widget_info(|| WidgetInfo::selected(Role::Button, true, on, name.clone()));
                if r.clicked() && !on {
                    calls.push(("display.set_unit", json!({"quantity": q, "unit": u.symbol})));
                }
            }
        });
        let units = &self.session.units;
        // Without a default the file's unit is it, until another is chosen.
        let default = match units.default_of(q) {
            Some(d) => d == now,
            None => !units.now.contains_key(&q),
        };
        if !default {
            let text = self
                .i18n
                .tr_args("unit-keep", &[("unit", now.symbol.into())]);
            if ui
                .button(text)
                .on_hover_text(self.i18n.tr("unit-keep-tip"))
                .clicked()
            {
                calls.push((
                    "settings.set_units",
                    json!({"units": {q.key(): now.symbol}}),
                ));
            }
        }
        ui.separator();
    }

    /// Settings ▸ Units: your default unit of each quantity.
    pub(crate) fn units_settings(&mut self, ui: &mut Ui) {
        self.settings_heading(ui, "settings-units");
        ui.label(RichText::new(self.i18n.tr("settings-units-note")).small());
        let mut call = None;
        // The usual ones in sight, so the settings below stay near.
        let (usual, others): (Vec<_>, Vec<_>) = Quantity::ALL.into_iter().partition(|q| {
            matches!(
                q,
                Quantity::Temperature | Quantity::Pressure | Quantity::Velocity
            )
        });
        self.unit_grid(ui, "settings-units", &usual, &mut call);
        egui::CollapsingHeader::new(self.i18n.tr("settings-units-more"))
            .id_salt("settings-units-more")
            .show(ui, |ui| {
                self.unit_grid(ui, "settings-units-others", &others, &mut call);
            });
        if !self.session.units.defaults.is_empty()
            && ui.button(self.i18n.tr("settings-units-reset")).clicked()
        {
            call = Some(json!({"reset": true}));
        }
        if let Some(input) = call {
            self.call("settings.set_units", input);
        }
    }

    /// A row for each quantity: its name and its default unit.
    fn unit_grid(&self, ui: &mut Ui, id: &str, quantities: &[Quantity], call: &mut Option<Value>) {
        egui::Grid::new(id)
            .num_columns(2)
            .spacing([12.0, 4.0])
            .show(ui, |ui| {
                for &q in quantities {
                    let name = self.i18n.tr(&format!("quantity-{}", q.key()));
                    let now = self.session.units.default_of(q);
                    let as_it_is = self.i18n.tr("settings-units-file");
                    let current = now.map_or(as_it_is.as_str(), |u| u.symbol).to_string();
                    ui.label(&name);
                    egui::ComboBox::from_id_salt(("settings-unit", q.key()))
                        .selected_text(&current)
                        .show_ui(ui, |ui| {
                            // With a built-in unit, that one is "none chosen".
                            if q.built_in().is_none()
                                && ui.selectable_label(now.is_none(), &as_it_is).clicked()
                                && now.is_some()
                            {
                                *call = Some(json!({"units": {q.key(): null}}));
                            }
                            for u in q.units() {
                                let on = now == Some(u);
                                if ui.selectable_label(on, u.symbol).clicked() && !on {
                                    *call = Some(json!({"units": {q.key(): u.symbol}}));
                                }
                            }
                        })
                        .response
                        .widget_info(|| {
                            WidgetInfo::labeled(Role::ComboBox, true, format!("{name}: {current}"))
                        });
                    ui.end_row();
                }
            });
    }

    /// Whether the window still waits for what becomes of the settings of
    /// another version; nothing is written to them before.
    pub(crate) fn asks_settings(&self) -> bool {
        murmel_tools::units::settings_of_another(&self.session)
    }

    /// The question at the first start of another version: keep its
    /// settings, or start from the built-in ones.
    pub(crate) fn carry_over_window(&mut self, ctx: &egui::Context) {
        if !self.asks_settings() {
            return;
        }
        let new = murmel_engine::settings::VERSION;
        let text = match &self.session.settings_version {
            Some(v) => self.i18n.tr_args(
                "carry-over-text",
                &[("old", v.clone().into()), ("new", new.into())],
            ),
            None => self
                .i18n
                .tr_args("carry-over-text-earlier", &[("new", new.into())]),
        };
        let mut reuse = None;
        egui::Modal::new(egui::Id::unique("carry-over")).show(ctx, |ui| {
            ui.set_width(380.0);
            ui.heading(self.i18n.tr("carry-over-title"));
            ui.add_space(6.0);
            ui.label(text);
            ui.add_space(6.0);
            ui.label(RichText::new(self.i18n.tr("carry-over-note")).small());
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let keep = ui.button(RichText::new(self.i18n.tr("carry-over-reuse")).strong());
                // Enter keeps them: the answer that loses nothing.
                if ui.memory(|m| m.focused().is_none()) {
                    keep.request_focus();
                }
                if keep.clicked() {
                    reuse = Some(true);
                }
                if ui.button(self.i18n.tr("carry-over-fresh")).clicked() {
                    reuse = Some(false);
                }
            });
        });
        let Some(reuse) = reuse else { return };
        self.call("settings.carry_over", json!({ "reuse": reuse }));
        // Not saved (said in the status bar): asked again at the next
        // start, not at every frame of this one.
        self.session.settings_version = Some(new.into());
        if !reuse && !self.session.has_scene() {
            // The start view of the old settings goes too.
            murmel_engine::defaults::View {
                color_by: murmel_engine::ColorBy::Patch,
                ..Default::default()
            }
            .put(&mut self.session);
            self.session.display.start_color = Some(self.session.display.color_by);
        }
    }
}
