//! The window's part of the inside colour ([`murmel_engine::sides`], the
//! maintainer's cards of 2026-12-30): the entries of the model tree's
//! context menus, the two-coloured swatch of a geometry and the switches
//! in Settings. Everything calls `display.sides` or
//! `settings.set_colors`.

use egui::{Rect, Role, Ui, WidgetInfo};
use murmel_engine::{Item, Rgb};
use serde_json::{Value, json};

use crate::app::MurmelApp;
use crate::style::color;

type Action = Option<(&'static str, Value)>;

impl MurmelApp {
    /// "Inside colour…" and "Swap inside and outside" for `item` (its id
    /// and name in the tree).
    pub(crate) fn sides_entries(&self, ui: &mut Ui, item: Item, id: &str, label: &str) -> Action {
        let mut action = None;
        if ui.button(self.i18n.tr("tree-inside-edit")).clicked() {
            let v = json!({"item": id, "label": label, "inside": true});
            action = Some(("window.color", v));
            ui.close();
        }
        let mut swap = self.session.display.sides.swapped.contains(&item);
        let text = self.i18n.tr("tree-sides-swap");
        if ui.checkbox(&mut swap, text).changed() {
            action = Some(("display.sides", json!({"item": id, "swap": swap})));
            ui.close();
        }
        action
    }

    /// The inside colour in the context menu of the open mesh: its
    /// switches, each savable as the one the window starts with, and the
    /// mesh's own colour and swap while it shows one.
    pub(crate) fn mesh_sides_entries(&self, ui: &mut Ui, label: &str) -> Action {
        let d = &self.session.display;
        let mut action = None;
        ui.menu_button(self.i18n.tr("menu-sides"), |ui| {
            if let Some(a) = self.sides_switches(ui, "tree-sides", "tree-sides-mesh") {
                action = Some(a);
                ui.close();
            }
            if d.mesh_two_sided() {
                ui.separator();
                if let Some(a) = self.sides_entries(ui, Item::Mesh, "mesh", label) {
                    action = Some(a);
                }
            }
        });
        action
    }

    /// The two switches of `display.sides`; right-click one to keep its
    /// state as your default.
    fn sides_switches(&self, ui: &mut Ui, all: &str, mesh: &str) -> Action {
        let s = &self.session.display.sides;
        let mut action = None;
        for (key, name, value, default) in [
            ("on", all, s.on, "two_sided"),
            ("volume", mesh, s.mesh, "two_sided_mesh"),
        ] {
            let mut on = value;
            let r = ui.add_enabled(
                key == "on" || s.on,
                egui::Checkbox::new(&mut on, self.i18n.tr(name)),
            );
            if r.changed() {
                action = Some(("display.sides", json!({ key: on })));
            }
            r.context_menu(|ui| {
                if let Some(a) = self.view_default_entries(ui, default) {
                    action = Some(a);
                }
            });
        }
        action
    }

    /// The colours of geometries and the switches in Settings.
    pub(crate) fn sides_settings(&mut self, ui: &mut Ui) {
        let f = &self.session.tokens.mesh.field;
        for (key, name, current) in [
            ("geometry", "settings-geometry-color", f.geometry),
            (
                "geometry_inside",
                "settings-geometry-inside-color",
                f.geometry_inside,
            ),
        ] {
            ui.horizontal(|ui| {
                let mut rgb = current.0;
                let name = self.i18n.tr(name);
                let r = egui::color_picker::color_edit_button_srgb(ui, &mut rgb);
                r.widget_info(|| WidgetInfo::labeled(Role::ColorWell, true, name.clone()));
                ui.label(&name);
                if rgb != current.0 {
                    let hex = Rgb(rgb).hex();
                    self.call("settings.set_colors", json!({ "field": { key: hex } }));
                }
            });
        }
        if let Some((tool, input)) =
            self.sides_switches(ui, "settings-sides", "settings-sides-mesh")
        {
            self.call(tool, input);
        }
    }

    /// The colour swatch of added geometry `k` in `rect`: outside on the
    /// left, inside on the right when it shows one.
    pub(crate) fn geometry_swatch(&self, ui: &Ui, rect: Rect, k: usize, outside: Rgb) {
        let two = self.session.display.geometry_two_sided(k);
        self.two_sided_swatch(ui, rect, Item::Geometry(k as u32), outside, two);
    }

    /// The swatch of `item` in `rect`: `outside`, and beside it its
    /// inside while it is `two`-sided.
    pub(crate) fn two_sided_swatch(
        &self,
        ui: &Ui,
        rect: Rect,
        item: Item,
        outside: Rgb,
        two: bool,
    ) {
        let d = &self.session.display;
        let painter = ui.painter();
        painter.rect_filled(rect, 2.0, color(outside));
        if two {
            let inside = d.inside_color(&self.session.tokens, item);
            let half = if d.is_swapped(item) {
                Rect::from_min_max(rect.min, rect.center_bottom())
            } else {
                Rect::from_min_max(rect.center_top(), rect.max)
            };
            painter.rect_filled(half, 0.0, color(inside));
        }
    }
}
