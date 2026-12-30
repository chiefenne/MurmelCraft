//! The row of the volume mesh's surface in the model tree
//! ([`murmel_engine::mesh_surface`], the maintainer's cards of
//! 2026-12-30): its eye, which shows it in the mesh's place, its colours
//! and look, and a menu with all it can do. Everything calls
//! `geometry.surface` or the tools every geometry has.

use egui::{Role, Sense, Ui, WidgetInfo};
use murmel_engine::mesh_surface::{SurfaceLines, SurfacePaint};
use murmel_engine::{Item, MeshLook};
use serde_json::{Value, json};

use crate::app::MurmelApp;

use crate::style::{color, icon};
use crate::tree_ui::{self, Look};

type Action = Option<(&'static str, Value)>;

impl MurmelApp {
    /// The surface's row, for an open volume mesh.
    pub(crate) fn mesh_surface_row(
        &self,
        ui: &mut Ui,
        look: &Look,
        p: &murmel_engine::theme::Palette,
    ) -> Action {
        let d = &self.session.display;
        let mesh = &self.session.mesh.as_ref()?.mesh;
        if d.surface_model {
            return None;
        }
        let item = Item::MeshSurface;
        let id = item.id(mesh);
        let label = self.i18n.tr("tree-mesh-surface");
        let shown = d.mesh_surface_on();
        let selected = d.is_selected(item);
        let secondary = color(p.text_secondary);
        let mut action = None;
        tree_ui::row(ui, look, selected, |ui| {
            if self.eye(ui, shown, &label, p).clicked() {
                action = Some(("geometry.surface", json!({"shown": !shown})));
            }
            tree_ui::glyph(ui, look, Some(icon::BOX));
            let (r, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), Sense::hover());
            let outside = d.mesh_surface_color(&self.session.tokens);
            self.two_sided_swatch(ui, r, item, outside, d.sides.on);
            let text = egui::RichText::new(&label);
            let r = tree_ui::name(ui, if shown { text } else { text.color(secondary) });
            r.widget_info(|| WidgetInfo::selected(Role::Button, true, selected, label.clone()));
            let tip = match self.key_of("geometry.surface:toggle") {
                k if k.is_empty() => self.i18n.tr("tree-mesh-surface-tip"),
                k => format!("{} ({k})", self.i18n.tr("tree-mesh-surface-tip")),
            };
            let r = r.on_hover_text(tip);
            if r.clicked() {
                action = Some(("select.item", json!({ "item": id })));
            }
            if r.double_clicked() {
                action = Some(("view.fit", json!({})));
            }
            r.context_menu(|ui| {
                if let Some(a) = self.mesh_surface_menu(ui, &id, &label) {
                    action = Some(a);
                }
            });
            if shown {
                let now = d.geometry_look();
                let text = self.i18n.tr(&format!("tree-geometry-look-{}", now.key()));
                let r = ui
                    .add(
                        egui::Button::new(egui::RichText::new(&text).small().color(secondary))
                            .frame(false),
                    )
                    .on_hover_text(self.i18n.tr("tree-added-look-tip"));
                let name = format!("{}: {text}", self.i18n.tr("tree-geometry-look"));
                r.widget_info(|| WidgetInfo::labeled(Role::Button, true, name.clone()));
                if r.clicked() {
                    let other = match now {
                        MeshLook::SeeThrough => MeshLook::Faces,
                        MeshLook::Faces => MeshLook::Outline,
                        MeshLook::Outline => MeshLook::SeeThrough,
                    };
                    action = Some(("geometry.surface", json!({ "look": other })));
                }
                r.context_menu(|ui| {
                    if let Some(a) = self.mesh_surface_menu(ui, &id, &label) {
                        action = Some(a);
                    }
                });
            }
        });
        action
    }

    /// The surface's menu; what it sets while the surface is hidden shows
    /// once it does.
    fn mesh_surface_menu(&self, ui: &mut Ui, id: &str, label: &str) -> Action {
        let d = &self.session.display;
        let g = &d.mesh_surface;
        let mut action = None;
        let now = d.geometry_look();
        for l in MeshLook::ALL {
            let text = self.i18n.tr(&format!("cmd-geometry-look-{}", l.key()));
            if ui.radio(d.mesh_surface_on() && now == l, text).clicked() {
                action = Some(("geometry.surface", json!({"look": l, "shown": true})));
                ui.close();
            }
        }
        if d.mesh_surface_on() && now == MeshLook::SeeThrough {
            if let Some(a) = self.opacity_row(ui, Item::MeshSurface) {
                action = Some(a);
            }
        } else {
            self.material_entry(ui, Item::MeshSurface);
        }
        ui.separator();
        let mut outer = g.outer_only;
        let r = ui.checkbox(&mut outer, self.i18n.tr("tree-surface-outer"));
        if r.on_hover_text(self.i18n.tr("tree-surface-outer-tip"))
            .changed()
        {
            action = Some(("geometry.surface", json!({ "outer_only": outer })));
            ui.close();
        }
        ui.menu_button(self.i18n.tr("tree-surface-lines"), |ui| {
            for l in SurfaceLines::ALL {
                let text = self.i18n.tr(&format!("surface-lines-{}", l.key()));
                if ui.radio(g.lines == l, text).clicked() {
                    action = Some(("geometry.surface", json!({ "lines": l })));
                    ui.close();
                }
            }
            ui.separator();
            if let Some(a) = self.view_default_entries(ui, "mesh_surface_lines") {
                action = Some(a);
            }
        });
        ui.menu_button(self.i18n.tr("tree-surface-color"), |ui| {
            for c in SurfacePaint::ALL {
                let text = self.i18n.tr(&format!("surface-color-{}", c.key()));
                if ui.radio(g.color == c, text).clicked() {
                    action = Some(("geometry.surface", json!({ "color": c })));
                    ui.close();
                }
            }
            ui.separator();
            if let Some(a) = self.view_default_entries(ui, "mesh_surface_color") {
                action = Some(a);
            }
        });
        if ui.button(self.i18n.tr("tree-color-edit")).clicked() {
            action = Some(("window.color", json!({"item": id, "label": label})));
            ui.close();
        }
        if d.sides.on
            && let Some(a) = self.sides_entries(ui, Item::MeshSurface, id, label)
        {
            action = Some(a);
        }
        ui.separator();
        for key in ["mesh_surface", "mesh_surface_outer_only"] {
            if let Some(a) = self.view_default_entries(ui, key) {
                action = Some(a);
            }
        }
        if ui.button(self.i18n.tr("tree-fit")).clicked() {
            action = Some(("view.fit", json!({})));
            ui.close();
        }
        action
    }
}
