//! The Render settings panel (the maintainer's cards of 2026-12-21):
//! the light (head light, studio, soft box, outdoor), its exposure and
//! whether it follows the view, and the material of every surface or of
//! one item: a preset, its own colour, metal, roughness, clear coat and
//! opacity. Docked at the right edge like the Porous structure panel,
//! detachable into a window of its own. Every change calls a tool
//! (`render.set`, `render.material`); the panel reads the session.

use std::cell::RefCell;

use egui::{RichText, Ui};
use murmel_engine::display::Item;
use murmel_engine::look::{Environment, Material, Preset, UpAxis};
use serde_json::{Value, json};

use crate::app::MurmelApp;
use crate::porous_panel::slider;
use crate::style::color;

/// The index of refraction a material starts to bend light with.
const WATER: f64 = 1.333;

/// The panel's state.
#[derive(Debug, Default)]
pub struct RenderPanel {
    pub open: bool,
    /// In a window of its own, not docked.
    pub own: bool,
    /// Whose material the panel changes: `all`, `porous`, `particles` or
    /// an item id.
    pub target: String,
    /// Why the last change was refused (the tool's message).
    pub error: Option<String>,
    /// An item's menu asked for its material (set while the menu draws
    /// on `&self`; the next frame opens the panel on it).
    pub asked: RefCell<Option<String>>,
}

impl MurmelApp {
    pub(crate) fn open_render(&mut self) {
        self.render.open = true;
    }

    /// Dock the panel again, or move it into a window of its own.
    pub(crate) fn render_own_window(&mut self, own: bool) {
        self.render.own = own;
        self.render.open = true;
    }

    /// A "Material…" button for an item's menu: opens the panel on its
    /// material.
    pub(crate) fn material_entry(&self, ui: &mut Ui, item: Item) {
        self.material_entry_of(ui, item.id(self.session.mesh_or_empty()));
    }

    /// [`Self::material_entry`] for a target of the panel that is no
    /// item (`particles`).
    pub(crate) fn material_entry_of(&self, ui: &mut Ui, target: String) {
        if ui.button(self.i18n.tr("render-material-of-item")).clicked() {
            *self.render.asked.borrow_mut() = Some(target);
            ui.close();
        }
    }

    /// Open the panel on what an item's menu asked for.
    pub(crate) fn take_render_ask(&mut self) {
        if let Some(id) = self.render.asked.borrow_mut().take() {
            self.render.target = id;
            self.render.open = true;
        }
    }

    /// The panel in a window of its own.
    pub(crate) fn render_window(&mut self, ctx: &egui::Context) {
        if !(self.render.open && self.render.own) {
            return;
        }
        let p = self.palette(ctx).clone();
        let builder = egui::ViewportBuilder::default()
            .with_title(self.i18n.tr("render-title"))
            .with_inner_size([380.0, 640.0])
            .with_min_inner_size([320.0, 320.0]);
        let id = egui::ViewportId::from_hash_of("murmel-render-window");
        ctx.show_viewport_immediate(id, builder, |ui, class| {
            let ctx = ui.ctx().clone();
            if class == egui::ViewportClass::EmbeddedWindow {
                ui.set_min_width(340.0);
                self.render_panel(ui);
            } else {
                egui::CentralPanel::default()
                    .frame(
                        egui::Frame::NONE
                            .fill(color(p.bg_panel))
                            .inner_margin(egui::Margin::symmetric(12, 6)),
                    )
                    .show(ui, |ui| self.render_panel(ui));
            }
            if ctx.input(|i| i.viewport().close_requested()) {
                self.render.own = false;
            }
        });
    }

    /// The items whose material the panel can change, with their names:
    /// every surface, the porous structure, the mesh, the added
    /// geometries and the results with faces.
    fn render_targets(&self) -> Vec<(String, String)> {
        let tr = |k: &str| self.i18n.tr(k);
        let mut out = vec![("all".to_string(), tr("render-target-all"))];
        if self.session.porous.is_some() {
            out.push(("porous".into(), tr("render-target-porous")));
        }
        if self.session.particles.is_some() {
            out.push(("particles".into(), tr("render-target-particles")));
        }
        if self.session.look.floor.shown {
            out.push(("floor".into(), tr("render-target-floor")));
        }
        let mesh = self.session.mesh_or_empty();
        let d = &self.session.display;
        let named = |item: Item, key: &str, n: usize| {
            (
                item.id(mesh),
                self.i18n.tr_args(key, &[("n", (n as i64).into())]),
            )
        };
        if self.session.mesh.is_some() {
            out.push((Item::Mesh.id(mesh), tr("render-target-mesh")));
            if !d.surface_model {
                out.push((Item::MeshSurface.id(mesh), tr("tree-mesh-surface")));
            }
        }
        for (k, g) in d.added.iter().enumerate() {
            let item = Item::Geometry(k as u32);
            let name = g
                .path
                .file_name()
                .map_or_else(|| item.id(mesh), |f| f.to_string_lossy().into_owned());
            out.push((item.id(mesh), name));
        }
        for k in 0..d.slices.len() {
            out.push(named(Item::Slice(k as u32), "render-target-slice", k + 1));
        }
        for k in 0..d.isos.len() {
            out.push(named(Item::Iso(k as u32), "render-target-iso", k + 1));
        }
        for k in 0..d.streams.len() {
            out.push(named(Item::Stream(k as u32), "render-target-stream", k + 1));
        }
        for k in 0..d.surfaces.len() {
            out.push(named(
                Item::Surface(k as u32),
                "render-target-surface",
                k + 1,
            ));
        }
        for k in 0..d.datums.len() {
            out.push(named(Item::Datum(k as u32), "render-target-datum", k + 1));
        }
        if d.liquid.is_some() {
            out.push((Item::Liquid.id(mesh), tr("tree-liquid")));
        }
        if d.arrows.is_some() {
            out.push((Item::Arrows.id(mesh), tr("render-target-arrows")));
        }
        out
    }

    /// The material of `target` now, and whether it is its own.
    fn render_material_of(&self, target: &str) -> (Material, bool) {
        let s = &self.session;
        match target {
            "all" => (s.look.material, true),
            "floor" => (s.look.floor.material, true),
            "porous" => match s.porous_material {
                Some(m) => (m, true),
                None => (s.look.material, false),
            },
            "particles" => {
                let own = s.particles.as_ref().and_then(|p| p.view().material);
                (own.unwrap_or(s.look.material), own.is_some())
            }
            id => {
                let own = Item::parse(id, s.mesh_or_empty())
                    .and_then(|i| s.display.materials.get(&i).copied());
                match own {
                    Some(m) => (m, true),
                    None => (s.look.material, false),
                }
            }
        }
    }

    /// The Render settings panel: docked or in its own window.
    pub(crate) fn render_panel(&mut self, ui: &mut Ui) {
        let p = self.palette(ui.ctx()).clone();
        let secondary = color(p.text_secondary);
        let error = color(p.status_error);
        let mut calls: Vec<(&'static str, Value)> = Vec::new();
        let (mut open, mut own) = (true, self.render.own);
        ui.horizontal(|ui| {
            ui.label(RichText::new(self.i18n.tr("render-title")).strong());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .small_button(self.i18n.tr("render-hide"))
                    .on_hover_text(self.i18n.tr("render-hide-tip"))
                    .clicked()
                {
                    open = false;
                }
                let (key, tip) = if own {
                    ("render-dock", "render-dock-tip")
                } else {
                    ("render-detach", "render-detach-tip")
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
        let targets = self.render_targets();
        if !targets.iter().any(|(id, _)| *id == self.render.target) {
            self.render.target = "all".into();
        }
        let mut target = self.render.target.clone();
        let mut open_sky = false;
        egui::ScrollArea::vertical()
            .id_salt("render-rows")
            .auto_shrink([false, true])
            .show(ui, |ui| {
                let look = self.session.look;
                let has_sky = self.session.sky.is_some();
                ui.label(RichText::new(self.i18n.tr("render-light")).strong());
                ui.horizontal_wrapped(|ui| {
                    for e in Environment::ALL {
                        let r = ui.selectable_label(
                            look.environment == e,
                            self.i18n.tr(&format!("render-env-{}", e.key())),
                        );
                        if r.clicked() && e == Environment::Sky && !has_sky {
                            open_sky = true;
                        } else if r.clicked() && look.environment != e {
                            calls.push(("render.set", json!({"environment": e.key()})));
                        }
                    }
                });
                let sky = self
                    .session
                    .sky
                    .as_ref()
                    .filter(|_| look.environment == Environment::Sky)
                    .cloned();
                if let Some(k) = &sky {
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .button(self.i18n.tr("render-sky-open"))
                            .on_hover_text(self.i18n.tr("render-sky-open-tip"))
                            .clicked()
                        {
                            open_sky = true;
                        }
                        let name = k.path.file_name().unwrap_or_default().to_string_lossy();
                        ui.label(RichText::new(name).color(secondary))
                            .on_hover_text(k.path.display().to_string());
                    });
                    let mut behind = look.sky_behind;
                    if ui
                        .checkbox(&mut behind, self.i18n.tr("render-sky-behind"))
                        .changed()
                    {
                        calls.push(("render.set", json!({"sky_behind": behind})));
                    }
                }
                if !look.physical() {
                    ui.label(
                        RichText::new(self.i18n.tr("render-head-light-note"))
                            .small()
                            .color(secondary),
                    );
                }
                let mut ev = f64::from(look.exposure);
                let (lo, hi) = (
                    f64::from(murmel_engine::look::MIN_EXPOSURE),
                    f64::from(murmel_engine::look::MAX_EXPOSURE),
                );
                if slider(ui, self.i18n.tr("render-exposure"), &mut ev, lo..=hi, false) {
                    calls.push(("render.set", json!({"exposure": ev})));
                }
                let mut follow = look.follow_view;
                if ui
                    .checkbox(&mut follow, self.i18n.tr("render-follow-view"))
                    .changed()
                {
                    calls.push(("render.set", json!({"follow_view": follow})));
                }
                // the model's up direction, for the sun, the ground and
                // the floor
                ui.horizontal_wrapped(|ui| {
                    ui.label(self.i18n.tr("render-up"));
                    for u in UpAxis::ALL {
                        let name = u.key().to_uppercase();
                        let r = ui.selectable_label(look.up == u, &name);
                        let full = format!("{} {name}", self.i18n.tr("render-up"));
                        r.widget_info(|| {
                            egui::WidgetInfo::selected(
                                egui::Role::Button,
                                true,
                                look.up == u,
                                full.clone(),
                            )
                        });
                        if r.clicked() && look.up != u {
                            calls.push(("render.set", json!({"up": u.key()})));
                        }
                    }
                });
                if look.physical() {
                    // the sun and what it and the surround darken
                    // (murmel_engine::look::Shadows, card 4)
                    let sh = look.shadows;
                    ui.label(RichText::new(self.i18n.tr("render-sun")).strong());
                    let mut az = f64::from(sh.azimuth);
                    if slider(
                        ui,
                        self.i18n.tr("render-azimuth"),
                        &mut az,
                        -180.0..=180.0,
                        false,
                    ) {
                        calls.push(("render.set", json!({"azimuth": az})));
                    }
                    // (a sky's sun keeps the height it has in the file)
                    let mut el = f64::from(sh.elevation);
                    let low = f64::from(murmel_engine::look::MIN_ELEVATION);
                    if sky.is_none()
                        && slider(
                            ui,
                            self.i18n.tr("render-elevation"),
                            &mut el,
                            low..=90.0,
                            false,
                        )
                    {
                        calls.push(("render.set", json!({"elevation": el})));
                    }
                    let mut sun = sh.sun;
                    if ui
                        .checkbox(&mut sun, self.i18n.tr("render-shadows"))
                        .changed()
                    {
                        calls.push(("render.set", json!({"sun": sun})));
                    }
                    let mut ground = sh.ground;
                    if ui
                        .checkbox(&mut ground, self.i18n.tr("render-ground"))
                        .changed()
                    {
                        calls.push(("render.set", json!({"ground": ground})));
                    }
                    let mut occ = f64::from(sh.occlusion);
                    if slider(
                        ui,
                        self.i18n.tr("render-occlusion"),
                        &mut occ,
                        0.0..=1.0,
                        false,
                    ) {
                        calls.push(("render.set", json!({"occlusion": occ})));
                    }
                }
                // the visible floor, under every light
                let mut floor = look.floor.shown;
                if ui
                    .checkbox(&mut floor, self.i18n.tr("render-floor"))
                    .changed()
                {
                    calls.push(("render.set", json!({"floor": floor})));
                }
                if look.floor.shown {
                    let reach = self
                        .session
                        .surface()
                        .and_then(|s| s.bounds)
                        .map_or(1.0, |b| 2.0 * b.radius());
                    let mut h = f64::from(look.floor.height);
                    if slider(
                        ui,
                        self.i18n.tr("render-floor-height"),
                        &mut h,
                        -reach..=reach,
                        false,
                    ) {
                        calls.push(("render.set", json!({"floor_height": h})));
                    }
                }
                // smooth shading, with every light (murmel_engine::look)
                let mut smooth = look.smooth;
                if ui
                    .checkbox(&mut smooth, self.i18n.tr("render-smooth"))
                    .changed()
                {
                    calls.push(("render.set", json!({"smooth": smooth})));
                }
                if look.smooth {
                    let mut crease = f64::from(look.crease_deg);
                    if slider(
                        ui,
                        self.i18n.tr("render-crease"),
                        &mut crease,
                        0.0..=90.0,
                        false,
                    ) {
                        calls.push(("render.set", json!({"crease_deg": crease})));
                    }
                }
                ui.separator();
                ui.label(RichText::new(self.i18n.tr("render-material")).strong());
                ui.horizontal(|ui| {
                    let label = self.i18n.tr("render-material-of");
                    ui.label(&label);
                    let shown = targets
                        .iter()
                        .find(|(id, _)| *id == target)
                        .map_or_else(String::new, |(_, n)| n.clone());
                    let name = format!("{label}: {shown}");
                    egui::ComboBox::from_id_salt("render-target")
                        .selected_text(shown)
                        .show_ui(ui, |ui| {
                            for (id, n) in &targets {
                                if ui.selectable_label(*id == target, n).clicked() {
                                    target.clone_from(id);
                                }
                            }
                        })
                        .response
                        .widget_info(|| {
                            egui::WidgetInfo::labeled(egui::Role::ComboBox, true, name.clone())
                        });
                });
                let (m, own_material) = self.render_material_of(&target);
                let item = |v: Value| {
                    let mut v = v;
                    v["item"] = json!(target);
                    v
                };
                if !own_material {
                    ui.label(
                        RichText::new(self.i18n.tr("render-takes-all"))
                            .small()
                            .color(secondary),
                    );
                }
                let now = m.preset();
                ui.horizontal_wrapped(|ui| {
                    for pr in Preset::ALL {
                        let r = ui.selectable_label(
                            own_material && now == Some(pr),
                            self.i18n.tr(&format!("render-preset-{}", pr.key())),
                        );
                        if r.clicked() {
                            calls.push(("render.material", item(json!({"preset": pr.key()}))));
                        }
                    }
                });
                ui.horizontal(|ui| {
                    let mut has = m.color.is_some();
                    if ui
                        .checkbox(&mut has, self.i18n.tr("render-own-color"))
                        .changed()
                    {
                        let c = if has {
                            "#B4B4B4".to_string()
                        } else {
                            "item".into()
                        };
                        calls.push(("render.material", item(json!({"color": c}))));
                    }
                    if let Some(c) = m.color {
                        let mut rgb = c.0;
                        let name = self.i18n.tr("render-color");
                        let r = egui::color_picker::color_edit_button_srgb(ui, &mut rgb);
                        r.widget_info(|| {
                            egui::WidgetInfo::labeled(egui::Role::Button, true, name.clone())
                        });
                        if r.changed() {
                            let hex = murmel_engine::theme::Rgb(rgb).hex();
                            calls.push(("render.material", item(json!({"color": hex}))));
                        }
                    }
                });
                for (key, field, value, lo) in [
                    ("render-metallic", "metallic", m.metallic, 0.0),
                    ("render-roughness", "roughness", m.roughness, 0.0),
                    ("render-clearcoat", "clearcoat", m.clearcoat, 0.0),
                    (
                        "render-clearcoat-roughness",
                        "clearcoat_roughness",
                        m.clearcoat_roughness,
                        0.0,
                    ),
                    (
                        "render-opacity",
                        "opacity",
                        m.opacity,
                        murmel_engine::look::MIN_OPACITY,
                    ),
                ] {
                    let mut x = f64::from(value);
                    if slider(ui, self.i18n.tr(key), &mut x, f64::from(lo)..=1.0, false) {
                        let mut v = json!({});
                        v[field] = json!(x);
                        calls.push(("render.material", item(v)));
                    }
                }
                // A clear body: how much it bends the light, and how deep
                // its colour goes.
                let mut clear = m.refraction.is_some();
                if ui
                    .checkbox(&mut clear, self.i18n.tr("render-clear"))
                    .on_hover_text(self.i18n.tr("render-clear-tip"))
                    .changed()
                {
                    let n = if clear { WATER } else { 0.0 };
                    calls.push(("render.material", item(json!({"refraction": n}))));
                }
                if let Some(n) = m.refraction {
                    let mut n = f64::from(n);
                    let (lo, hi) = (
                        f64::from(murmel_engine::look::MIN_REFRACTION),
                        f64::from(murmel_engine::look::MAX_REFRACTION),
                    );
                    if slider(
                        ui,
                        self.i18n.tr("render-refraction"),
                        &mut n,
                        lo..=hi,
                        false,
                    ) {
                        calls.push(("render.material", item(json!({"refraction": n}))));
                    }
                    let size = self
                        .session
                        .scene_bounds()
                        .radius()
                        .max(f64::from(f32::MIN_POSITIVE));
                    let mut auto = m.tint_depth.is_none();
                    if ui
                        .checkbox(&mut auto, self.i18n.tr("render-tint-auto"))
                        .changed()
                    {
                        let d = if auto { 0.0 } else { 0.2 * size };
                        calls.push(("render.material", item(json!({"tint_depth": d}))));
                    }
                    if let Some(d) = m.tint_depth {
                        let mut d = f64::from(d);
                        if slider(
                            ui,
                            self.i18n.tr("render-tint-depth"),
                            &mut d,
                            1e-3 * size..=10.0 * size,
                            true,
                        ) {
                            calls.push(("render.material", item(json!({"tint_depth": d}))));
                        }
                    }
                }
                ui.horizontal_wrapped(|ui| {
                    let reset = if target == "all" || target == "floor" {
                        "render-reset-all"
                    } else {
                        "render-reset-item"
                    };
                    if ui.button(self.i18n.tr(reset)).clicked() {
                        calls.push(("render.material", item(json!({"reset": true}))));
                    }
                    if ui.button(self.i18n.tr("render-save-default")).clicked() {
                        let l = &self.session.look;
                        let mut values = json!({
                            "environment": l.environment.key(),
                            "exposure": l.exposure,
                            "follow_view": l.follow_view,
                            "material": l.material,
                            "shadows": l.shadows,
                            "smooth": l.smooth,
                            "crease_deg": l.crease_deg,
                            "sky_behind": l.sky_behind,
                        });
                        if let Some(k) = &self.session.sky {
                            values["sky"] = json!(k.path);
                        }
                        calls.push((
                            "settings.set_default",
                            json!({"kind": "view", "values": values}),
                        ));
                    }
                });
                if let Some(e) = &self.render.error {
                    ui.label(RichText::new(e).small().color(error));
                }
                ui.label(
                    RichText::new(self.i18n.tr("render-note"))
                        .small()
                        .color(secondary),
                );
            });
        if open_sky {
            self.sky_open_dialog();
        }
        self.render.target = target;
        self.render.open = open;
        self.render.own = own;
        for (tool, input) in calls {
            let e = self.call_envelope(tool, input);
            self.render.error = e
                .diagnostics
                .first()
                .filter(|_| !e.ok())
                .map(|d| d.message.clone());
        }
    }

    /// Ask for the file of a sky of your own and light the model with it.
    pub(crate) fn sky_open_dialog(&mut self) {
        let mut d = self
            .file_dialog(self.i18n.tr("cmd-sky-open"))
            .add_filter(self.i18n.tr("open-filter-hdr"), &["hdr", "pic"]);
        let last = self.session.sky.as_ref().and_then(|k| k.path.parent());
        if let Some(dir) = last {
            d = d.set_directory(dir);
        }
        if let Some(p) = d.pick_file() {
            let e = self.call_envelope("render.set", json!({ "sky": p }));
            self.render.open = true;
            self.render.error = e
                .diagnostics
                .first()
                .filter(|_| !e.ok())
                .map(|d| d.message.clone());
        }
    }
}
