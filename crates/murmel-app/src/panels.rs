//! The side panels (UI spec, "Model tree, properties panel and status
//! bar"): the model tree on the left with counts, colour swatches and eye
//! toggles, and the read-only properties of the selection on the right.
//! Both call tools for every change and read the session to draw.

use egui::{Align, Color32, Layout, RichText, Role, Sense, Ui, WidgetInfo};
use murmel_engine::display::all_items;
use murmel_engine::{Item, Validity};
use serde_json::{Value, json};

use crate::app::MurmelApp;
use crate::i18n::count;
use crate::style::{color, icon};
use crate::tree_ui::{self, Group, Look, Plus, row_height};

/// The property rows of one item, as `inspect.item` returned them, kept
/// until the surface or the selection changes.
pub struct PropsCache {
    /// The surface revision, the item shown and, for a measurement or a
    /// probe, its state (they change without a new surface).
    pub key: (u64, Option<Item>, String),
    pub item: String,
    pub rows: Vec<Value>,
    /// The field values of the item (a cell, a face, a probe).
    pub fields: Vec<Value>,
}

/// A tree row: what it names, its label, count and swatch.
pub(crate) struct Row {
    pub(crate) item: Item,
    pub(crate) label: String,
    count: usize,
    swatch: Option<murmel_engine::Rgb>,
    tip: Option<String>,
}

impl MurmelApp {
    pub(crate) fn rows(&self) -> Vec<(&'static str, Vec<Row>)> {
        let Some(m) = &self.session.mesh else {
            return Vec::new();
        };
        let mesh = &m.mesh;
        let summary = mesh.summary();
        let t = &self.session.tokens;
        let d = &self.session.display;
        let mut zones = Vec::new();
        let mut kinds = Vec::new();
        let mut patches = Vec::new();
        for item in all_items(mesh) {
            match item {
                // An overview has no cells to show by zone.
                Item::Zone(_) if m.overview.is_some() => {}
                Item::Zone(z) => zones.push(Row {
                    item,
                    label: mesh.zones[z as usize].clone(),
                    count: summary.zones.get(z as usize).map_or(0, |n| n.cells),
                    swatch: d.item_color(mesh, t, item),
                    tip: None,
                }),
                Item::Kind(k) => kinds.push(Row {
                    item,
                    label: self.i18n.tr(&format!("kind-{}", k.name())),
                    count: summary.cell_kinds.get(k.name()).copied().unwrap_or(0),
                    swatch: d.item_color(mesh, t, item),
                    tip: None,
                }),
                Item::Patch(p) => {
                    let patch = &mesh.patches[p as usize];
                    patches.push(Row {
                        item,
                        label: patch.name.clone(),
                        count: summary.patches.get(p as usize).map_or(0, |n| n.faces),
                        swatch: d.item_color(mesh, t, item),
                        tip: Some(self.i18n.tr_args(
                            "tree-patch-tip",
                            &[(
                                "role",
                                self.i18n.tr(&format!("role-{}", patch.role.name())).into(),
                            )],
                        )),
                    })
                }
                Item::Mesh
                | Item::Cell(_)
                | Item::Face(_)
                | Item::Clip(_)
                | Item::Measure(_)
                | Item::Probe(_)
                | Item::Slice(_)
                | Item::Iso(_)
                | Item::Arrows
                | Item::Parcels
                | Item::Devices
                | Item::Blocks
                | Item::Stream(_)
                | Item::Surface(_)
                | Item::Geometry(_)
                | Item::MeshSurface
                | Item::Cutout(_)
                | Item::Datum(_)
                | Item::Schlieren
                | Item::Liquid
                | Item::Gas
                | Item::Region(_) => {}
            }
        }
        patches.sort_by(|a, b| a.label.cmp(&b.label));
        vec![
            ("tree-zones", zones),
            ("tree-cell-types", kinds),
            ("tree-patches", patches),
        ]
    }

    pub(crate) fn model_tree(&mut self, ui: &mut Ui) {
        let p = self.palette(ui.ctx()).clone();
        let secondary = color(p.text_secondary);
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            // The search glyph is painted, not a label: it would be read
            // as a private-use character.
            let (g, _) = ui.allocate_exact_size(egui::vec2(14.0, 20.0), Sense::hover());
            ui.painter().text(
                g.center(),
                egui::Align2::CENTER_CENTER,
                icon::SEARCH,
                egui::FontId::proportional(13.0),
                secondary,
            );
            let hint = self.i18n.tr("tree-filter");
            let r = ui.add(
                egui::TextEdit::singleline(&mut self.tree_filter)
                    .hint_text(hint)
                    .desired_width(f32::INFINITY),
            );
            crate::focus::set_name(ui, r.id, &self.i18n.tr("cmd-filter"));
            self.focus.offer(crate::focus::Region::Tree, &r);
            if std::mem::take(&mut self.focus_filter) {
                r.request_focus();
            }
        });
        ui.add_space(4.0);
        let Some(m) = &self.session.mesh else {
            self.scene_tree(ui, &p);
            return;
        };
        let file = m
            .path
            .file_name()
            .map_or(String::new(), |f| f.to_string_lossy().into_owned());
        let (badge, badge_key) = match &m.validity {
            Validity::Valid => (p.status_ok, "validity-tip-valid"),
            Validity::NoEvidence => (p.status_warn, "validity-tip-no_evidence"),
            Validity::Failed(_) => (p.status_error, "validity-tip-failed"),
            Validity::Checking => (p.text_secondary, "validity-tip-checking"),
        };
        let mut badge_tip = self.i18n.tr(badge_key);
        if let Validity::Failed(why) = &m.validity {
            badge_tip = format!("{badge_tip}\n{}", why.join("\n"));
        }
        // a mesh beyond the memory budget, open as an overview
        let overview = m.overview.as_deref().map(|o| {
            use murmel_engine::memory::gib;
            let note = self.i18n.tr_args(
                "overview-note",
                &[
                    ("cells", (o.cells as f64).into()),
                    ("blocks", (o.blocks.len() as f64).into()),
                    ("needs", gib(o.size.open_bytes()).into()),
                    ("budget", gib(self.session.budget_bytes()).into()),
                ],
            );
            // what the regions read of it
            let regions = match &m.blocks {
                Some(b) => {
                    let halo = b.halo_cells();
                    self.i18n.tr_args(
                        "overview-blocks-note",
                        &[
                            ("read", (b.subset.blocks.len() as f64).into()),
                            ("blocks", (o.blocks.len() as f64).into()),
                            ("cells", ((m.mesh.cell_count() - halo) as f64).into()),
                            ("halo", (halo as f64).into()),
                        ],
                    )
                }
                None => self.i18n.tr("overview-regions-tip"),
            };
            // what slices and iso-surfaces draw on meanwhile
            let preview = match (&m.blocks, m.fields.preview()) {
                (None, Some(p)) => {
                    let [nx, ny, nz] = p.grid.shape.map(|n| (n as f64).into());
                    format!(
                        "\n{}",
                        self.i18n.tr_args(
                            "overview-preview-note",
                            &[("nx", nx), ("ny", ny), ("nz", nz)],
                        )
                    )
                }
                _ => String::new(),
            };
            format!("{note}\n{regions}{preview}")
        });
        let mut action: Option<(&'static str, Value)> = None;
        let look = Look::new(&p, row_height(self.session.tree.rows));
        let filter = self.tree_filter.to_lowercase();
        let model_adds = self.model_adds();
        let model_name = self.i18n.tr(Group::Model.key());
        let add_name = self
            .i18n
            .tr_args("tree-add-to", &[("section", model_name.clone().into())]);
        egui::ScrollArea::vertical()
            .auto_shrink([false; 2])
            .show(ui, |ui| {
                tree_ui::spacing(ui, look.row);
                // Three groups (the maintainer's card of 2026-12-08): the
                // model you look at, the results drawn from the case's
                // fields, and what you inspect them with.
                let mut added = None;
                let mut add = |ui: &mut Ui| {
                    for (label, tip, call) in &model_adds {
                        if ui.button(label).on_hover_text(tip).clicked() {
                            added = Some(call.clone());
                            ui.close();
                        }
                    }
                };
                let plus = (!model_adds.is_empty()).then(|| Plus::Menu {
                    name: add_name.clone(),
                    add: &mut add,
                });
                tree_ui::group(ui, &look, &p, Group::Model, &model_name, plus, |ui| {
                    if let Some(a) = self.case_row(ui, &look, &p, &file, badge, &badge_tip) {
                        action = Some(a);
                    }
                    if let Some(a) = self.mesh_surface_row(ui, &look, &p) {
                        action = Some(a);
                    }
                    if let Some(a) = self.added_rows(ui, &look, &p) {
                        action = Some(a);
                    }
                    if let Some(a) = self.cutout_rows(ui, &look, &p) {
                        action = Some(a);
                    }
                    if let Some(note) = &overview {
                        ui.add_space(4.0);
                        ui.label(RichText::new(note).small().color(color(p.status_warn)));
                        let r = ui
                            .small_button(self.i18n.tr("overview-open-whole"))
                            .on_hover_text(self.i18n.tr("overview-open-whole-tip"));
                        if r.clicked() {
                            action = Some(("window.open_whole", json!({})));
                        }
                        ui.add_space(4.0);
                    }
                    if let Some(a) = self.mesh_sections(ui, &look, &p, &filter) {
                        action = Some(a);
                    }
                    if let Some(a) = self.clip_row(ui, &look, &p) {
                        action = Some(a);
                    }
                });
                if let Some(a) = added {
                    action = Some(a);
                }
                let results = self.i18n.tr(Group::Results.key());
                tree_ui::group(ui, &look, &p, Group::Results, &results, None, |ui| {
                    if let Some(a) = self.extract_section(ui, &look, &p) {
                        action = Some(a);
                    }
                    if let Some(a) = self.region_section(ui, &look, &p) {
                        action = Some(a);
                    }
                });
                let inspect = self.i18n.tr(Group::Inspect.key());
                tree_ui::group(ui, &look, &p, Group::Inspect, &inspect, None, |ui| {
                    if let Some(a) = self.measure_section(ui, &look, &p, &filter) {
                        action = Some(a);
                    }
                    if let Some(a) = self.views_section(ui, &look, &p, &filter) {
                        action = Some(a);
                    }
                });
                ui.add_space(8.0);
            });
        self.tree_action(action);
    }

    /// What the Model band's + adds: another geometry, scenery, a cutout.
    fn model_adds(&self) -> Vec<(String, String, (&'static str, Value))> {
        let d = &self.session.display;
        let mut model_adds: Vec<(String, String, (&'static str, Value))> = Vec::new();
        if d.added.len() < murmel_engine::geometry::MAX_ADDED {
            model_adds.push((
                self.i18n.tr("tree-added-new"),
                self.i18n.tr("tree-added-new-tip"),
                ("window.geometry_add", json!({})),
            ));
            model_adds.push((
                self.i18n.tr("tree-scenery-new"),
                self.i18n.tr("tree-scenery-new-tip"),
                ("window.scenery_add", json!({})),
            ));
        }
        if d.cutouts.len() < murmel_engine::cutout::MAX_CUTOUTS {
            model_adds.push((
                self.i18n.tr("tree-cutout-new"),
                self.i18n.tr("cmd-cutout-new"),
                ("cutout.set", json!({ "new": true })),
            ));
        }
        model_adds
    }

    /// The tree without a mesh: what stands alone (added geometries,
    /// cutouts, clip planes, the spray's files, saved views), with the
    /// same rows as beside a case; a hint while there is none.
    fn scene_tree(&mut self, ui: &mut Ui, p: &murmel_engine::theme::Palette) {
        let d = &self.session.display;
        if !self.session.has_scene()
            && d.clips.is_empty()
            && d.cutouts.is_empty()
            && d.views.is_empty()
        {
            ui.label(
                RichText::new(self.i18n.tr("tree-empty"))
                    .small()
                    .color(color(p.text_secondary)),
            );
            return;
        }
        let spray = d.parcels.is_some() || d.devices.is_some();
        let look = Look::new(p, row_height(self.session.tree.rows));
        let filter = self.tree_filter.to_lowercase();
        let model_adds = self.model_adds();
        let model = self.i18n.tr(Group::Model.key());
        let add_name = self
            .i18n
            .tr_args("tree-add-to", &[("section", model.clone().into())]);
        let mut action: Option<(&'static str, Value)> = None;
        egui::ScrollArea::vertical()
            .auto_shrink([false; 2])
            .show(ui, |ui| {
                tree_ui::spacing(ui, look.row);
                let mut added = None;
                let mut add = |ui: &mut Ui| {
                    for (label, tip, call) in &model_adds {
                        if ui.button(label).on_hover_text(tip).clicked() {
                            added = Some(call.clone());
                            ui.close();
                        }
                    }
                };
                let plus = (!model_adds.is_empty()).then(|| Plus::Menu {
                    name: add_name.clone(),
                    add: &mut add,
                });
                tree_ui::group(ui, &look, p, Group::Model, &model, plus, |ui| {
                    for a in [
                        self.added_rows(ui, &look, p),
                        self.cutout_rows(ui, &look, p),
                        self.clip_row(ui, &look, p),
                    ]
                    .into_iter()
                    .flatten()
                    {
                        action = Some(a);
                    }
                });
                if let Some(a) = added {
                    action = Some(a);
                }
                if spray {
                    let results = self.i18n.tr(Group::Results.key());
                    tree_ui::group(ui, &look, p, Group::Results, &results, None, |ui| {
                        for a in [
                            self.parcel_rows(ui, &look, p),
                            self.device_rows(ui, &look, p),
                        ]
                        .into_iter()
                        .flatten()
                        {
                            action = Some(a);
                        }
                    });
                }
                let inspect = self.i18n.tr(Group::Inspect.key());
                tree_ui::group(ui, &look, p, Group::Inspect, &inspect, None, |ui| {
                    if let Some(a) = self.views_section(ui, &look, p, &filter) {
                        action = Some(a);
                    }
                });
                ui.add_space(8.0);
            });
        self.tree_action(action);
    }

    /// Do what a click in the tree asks for.
    fn tree_action(&mut self, action: Option<(&'static str, Value)>) {
        match action {
            Some(("window.color", input)) => {
                self.swatch_click = None;
                let field = |k: &str| input[k].as_str().unwrap_or_default().to_string();
                let inside = input["inside"] == json!(true);
                self.open_color_edit(&field("item"), &field("label"), inside);
            }
            Some(("window.swatch_click", input)) => {
                self.swatch_clicked(input["item"].as_str().unwrap_or_default());
            }
            Some(("window.slice_export", input)) => {
                self.slice_export_dialog(input["slice"].as_u64())
            }
            Some(("window.parcels_open", _)) => self.parcels_open_dialog(),
            Some(("window.devices_open", _)) => self.devices_open_dialog(),
            Some(("window.gas", _)) => self.gas.open = true,
            Some(("window.geometry_add", _)) => self.geometry_add_dialog(false),
            Some(("window.scenery_add", _)) => self.geometry_add_dialog(true),
            Some(("window.open_whole", _)) => {
                if let Some(path) = self.session.mesh.as_ref().map(|m| m.path.clone()) {
                    self.open_path_as(path, murmel_engine::OpenMode::Whole);
                }
            }
            Some((id, input)) => {
                self.call(id, input);
            }
            None => {}
        }
    }

    /// The case's row: its eye, the check of the file (a dot), its name
    /// (a click clears the selection, a double-click fits) and its look.
    fn case_row(
        &self,
        ui: &mut Ui,
        look: &Look,
        p: &murmel_engine::theme::Palette,
        file: &str,
        badge: murmel_engine::Rgb,
        badge_tip: &str,
    ) -> Option<(&'static str, Value)> {
        let selection = &self.session.display.selection;
        let selected = selection.is_empty() || selection.as_slice() == [Item::Mesh];
        let mut action = None;
        tree_ui::row(ui, look, selected, |ui| {
            if let Some(a) = self.geometry_eye(ui, file, p) {
                action = Some(a);
            }
            tree_ui::glyph(ui, look, Some(icon::FILE_BOX));
            let (r, resp) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), Sense::hover());
            ui.painter().circle_filled(r.center(), 4.5, color(badge));
            let tip = badge_tip.to_string();
            resp.widget_info(|| WidgetInfo::labeled(Role::Image, true, tip.clone()));
            resp.on_hover_text(badge_tip);
            let root = tree_ui::name(
                ui,
                RichText::new(file).family(egui::FontFamily::Name(crate::style::SEMIBOLD.into())),
            );
            let name = file.to_string();
            root.widget_info(|| WidgetInfo::selected(Role::Button, true, selected, name.clone()));
            if root.clicked() {
                action = Some(("select.clear", json!({})));
            }
            if root.double_clicked() {
                action = Some(("view.fit", json!({})));
            }
            root.context_menu(|ui| {
                self.material_entry(ui, Item::Mesh);
                if let Some(a) = self.mesh_sides_entries(ui, file) {
                    action = Some(a);
                }
                if ui.button(self.i18n.tr("tree-fit")).clicked() {
                    action = Some(("view.fit", json!({})));
                    ui.close();
                }
            });
            if let Some(a) = self.geometry_look(ui, p) {
                action = Some(a);
            }
        });
        action
    }

    /// Cell zones, cell types and patches: a section each, with the rows
    /// the filter keeps.
    fn mesh_sections(
        &self,
        ui: &mut Ui,
        look: &Look,
        p: &murmel_engine::theme::Palette,
        filter: &str,
    ) -> Option<(&'static str, Value)> {
        let (mark, _) = Group::Model.colours(p);
        let mut action = None;
        for (section, rows) in self.rows() {
            let rows: Vec<&Row> = rows
                .iter()
                .filter(|r| filter.is_empty() || r.label.to_lowercase().contains(filter))
                .collect();
            if rows.is_empty() {
                continue;
            }
            let glyph = match section {
                "tree-zones" => icon::BOXES,
                "tree-cell-types" => icon::HEXAGON,
                _ => icon::SQUARE_DASHED,
            };
            let title = self.i18n.tr(section);
            let (header, _) = tree_ui::section(
                ui,
                look,
                section,
                &title,
                glyph,
                mark,
                rows.len(),
                None,
                |ui| {
                    for r in &rows {
                        if let Some(a) = self.tree_row(ui, look, r, p) {
                            action = Some(a);
                        }
                    }
                },
            );
            // The patches node: the colours of all walls off, all colours
            // on; on a surface model also every patch back to the
            // unassigned rest.
            if section == "tree-patches" {
                header.context_menu(|ui| {
                    for (key, cmd) in [
                        ("cmd-color-off-walls", "display.color_switch:walls_off"),
                        ("cmd-color-on-all", "display.color_switch:all_on"),
                    ] {
                        let input = self
                            .commands
                            .iter()
                            .find(|c| c.id == cmd)
                            .and_then(|c| c.input(&self.session));
                        let b = ui.add_enabled(
                            input.is_some(),
                            egui::Button::new(self.i18n.tr(key)).shortcut_text(self.key_of(cmd)),
                        );
                        if b.clicked() {
                            action = input;
                            ui.close();
                        }
                    }
                    if self.patch_surface() {
                        ui.separator();
                        if ui.button(self.i18n.tr("tree-patches-clear-all")).clicked() {
                            action = Some(("patch.clear", json!({"all": true})));
                            ui.close();
                        }
                    }
                });
            }
        }
        action
    }

    /// The eye of the case's geometry: hidden, it draws no faces and no
    /// edges, but the results stay (`geometry.set`).
    fn geometry_eye(
        &self,
        ui: &mut Ui,
        file: &str,
        p: &murmel_engine::theme::Palette,
    ) -> Option<(&'static str, Value)> {
        let shown = self.session.display.geometry.shown;
        let name = self.i18n.tr_args(
            if shown {
                "tree-geometry-hide"
            } else {
                "tree-geometry-show"
            },
            &[("item", file.to_string().into())],
        );
        let b = ui
            .add(
                egui::Button::new(
                    RichText::new(if shown { icon::EYE } else { icon::EYE_OFF })
                        .size(14.0)
                        .color(color(if shown {
                            p.text_primary
                        } else {
                            p.text_secondary
                        })),
                )
                .frame(false)
                .min_size(egui::vec2(20.0, 20.0)),
            )
            .on_hover_text(match self.key_of("geometry.set:toggle") {
                k if k.is_empty() => name.clone(),
                k => format!("{name} ({k})"),
            });
        b.widget_info(|| WidgetInfo::labeled(Role::Button, true, name.clone()));
        b.clicked()
            .then(|| ("geometry.set", json!({ "shown": !shown })))
    }

    /// The rows of the geometries added beside the case's (plan stage
    /// 4): eye, name, look; right-click for the looks, the opacity, the
    /// colour, fit and remove; and the button that adds one.
    fn added_rows(
        &self,
        ui: &mut Ui,
        look: &Look,
        p: &murmel_engine::theme::Palette,
    ) -> Option<(&'static str, Value)> {
        use murmel_engine::MeshLook;
        let mesh = self.session.mesh_or_empty();
        let d = &self.session.display;
        let secondary = color(p.text_secondary);
        let mut action = None;
        // the geometries first, then the scenery under its own heading
        let mut order: Vec<usize> = (0..d.added.len()).collect();
        order.sort_by_key(|&k| d.added[k].scenery);
        let first_scenery = order.iter().copied().find(|&k| d.added[k].scenery);
        for (k, g) in order.iter().map(|&k| (k, &d.added[k])) {
            if first_scenery == Some(k) {
                ui.label(RichText::new(self.i18n.tr("tree-scenery")).small());
            }
            let item = Item::Geometry(k as u32);
            let id = item.id(mesh);
            let label = g.name();
            let selected = d.is_selected(item);
            tree_ui::row(ui, look, selected, |ui| {
                if self.eye(ui, g.shown, &label, p).clicked() {
                    action = Some(("geometry.set", json!({"geometry": id, "shown": !g.shown})));
                }
                tree_ui::glyph(ui, look, Some(icon::CYLINDER));
                let rgb = d.colors.get(&item).copied().unwrap_or(if g.scenery {
                    self.session.tokens.mesh.floor
                } else {
                    self.session.tokens.mesh.field.geometry
                });
                let (r, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), Sense::hover());
                self.geometry_swatch(ui, r, k, rgb);
                let text = if g.shown && g.shape.is_some() {
                    RichText::new(&label)
                } else {
                    RichText::new(&label).color(secondary)
                };
                let r = tree_ui::name(ui, text);
                r.widget_info(|| WidgetInfo::selected(Role::Button, true, selected, label.clone()));
                let r = r.on_hover_text(self.i18n.tr_args(
                    "tree-added-tip",
                    &[("file", g.path.display().to_string().into())],
                ));
                if r.clicked() {
                    action = Some(("select.item", json!({ "item": id })));
                }
                if r.double_clicked() {
                    action = Some(("view.fit", json!({ "item": id })));
                }
                let look_menu = |ui: &mut Ui, action: &mut Option<(&'static str, Value)>| {
                    for l in MeshLook::ALL {
                        let text = self.i18n.tr(&format!("cmd-geometry-look-{}", l.key()));
                        if ui.radio(g.look == l, text).clicked() {
                            *action = Some(("geometry.set", json!({"geometry": id, "look": l})));
                            ui.close();
                        }
                    }
                    // the see-through opacity row ends in Material…
                    if g.look == MeshLook::SeeThrough {
                        if let Some(a) = self.opacity_row(ui, item) {
                            *action = Some(a);
                        }
                    } else {
                        self.material_entry(ui, item);
                    }
                    ui.separator();
                    let mut scenery = g.scenery;
                    if ui
                        .checkbox(&mut scenery, self.i18n.tr("tree-scenery"))
                        .changed()
                    {
                        let v = json!({"geometry": id, "scenery": scenery});
                        *action = Some(("geometry.set", v));
                        ui.close();
                    }
                    // STL files carry no unit; STEP is read in metres
                    ui.menu_button(self.i18n.tr("tree-scale"), |ui| {
                        for (scale, key) in [
                            (0.001, "tree-scale-thousandth"),
                            (1.0, "tree-scale-one"),
                            (1000.0, "tree-scale-thousand"),
                        ] {
                            if ui.radio(g.scale == scale, self.i18n.tr(key)).clicked() {
                                let v = json!({"geometry": id, "scale": scale});
                                *action = Some(("geometry.set", v));
                                ui.close();
                            }
                        }
                    });
                    if ui.button(self.i18n.tr("tree-color-edit")).clicked() {
                        *action = Some(("window.color", json!({"item": id, "label": label})));
                        ui.close();
                    }
                    if d.sides.on
                        && let Some(a) = self.sides_entries(ui, item, &id, &label)
                    {
                        *action = Some(a);
                    }
                    if ui.button(self.i18n.tr("tree-fit")).clicked() {
                        *action = Some(("view.fit", json!({ "item": id })));
                        ui.close();
                    }
                    if ui.button(self.i18n.tr("tree-added-remove")).clicked() {
                        *action = Some(("geometry.remove", json!({ "geometry": id })));
                        ui.close();
                    }
                };
                r.context_menu(|ui| look_menu(ui, &mut action));
                if g.shown {
                    let text = self
                        .i18n
                        .tr(&format!("tree-geometry-look-{}", g.look.key()));
                    let r = ui
                        .add(
                            egui::Button::new(RichText::new(&text).small().color(secondary))
                                .frame(false),
                        )
                        .on_hover_text(self.i18n.tr("tree-added-look-tip"));
                    let name = format!("{}: {text}", self.i18n.tr("tree-geometry-look"));
                    r.widget_info(|| WidgetInfo::labeled(Role::Button, true, name.clone()));
                    if r.clicked() {
                        let other = match g.look {
                            MeshLook::SeeThrough => MeshLook::Faces,
                            MeshLook::Faces => MeshLook::Outline,
                            MeshLook::Outline => MeshLook::SeeThrough,
                        };
                        action = Some(("geometry.set", json!({"geometry": id, "look": other})));
                    }
                    r.context_menu(|ui| look_menu(ui, &mut action));
                }
            });
        }
        action
    }

    /// The rows of the cutouts (plan stage 5): eye, shape and what it
    /// cuts; right-click for the shape, invert, the targets, fit and
    /// remove; and the button that adds one.
    fn cutout_rows(
        &self,
        ui: &mut Ui,
        look: &Look,
        p: &murmel_engine::theme::Palette,
    ) -> Option<(&'static str, Value)> {
        use murmel_engine::cutout::Shape;
        let mesh = self.session.mesh_or_empty();
        let d = &self.session.display;
        let secondary = color(p.text_secondary);
        let mut action = None;
        for (k, c) in d.cutouts.iter().enumerate() {
            let item = Item::Cutout(k as u32);
            let id = item.id(mesh);
            let n = k + 1;
            let label = self.i18n.tr_args(
                "tree-cutout-label",
                &[
                    ("n", n.into()),
                    (
                        "shape",
                        self.i18n
                            .tr(&format!("cutout-shape-{}", c.shape.key()))
                            .into(),
                    ),
                ],
            );
            let label = if c.invert {
                format!("{label} · {}", self.i18n.tr("tree-cutout-inverted"))
            } else {
                label
            };
            let selected = d.is_selected(item);
            tree_ui::row(ui, look, selected, |ui| {
                if self.eye(ui, c.enabled, &label, p).clicked() {
                    action = Some(("cutout.set", json!({"cutout": n, "enabled": !c.enabled})));
                }
                tree_ui::glyph(ui, look, Some(icon::SCISSORS_DASHED));
                let text = if c.enabled {
                    RichText::new(&label)
                } else {
                    RichText::new(&label).color(secondary)
                };
                let r = tree_ui::name(ui, text);
                r.widget_info(|| WidgetInfo::selected(Role::Button, true, selected, label.clone()));
                let r = r.on_hover_text(self.i18n.tr("tree-cutout-tip"));
                if r.clicked() {
                    action = Some(("select.item", json!({ "item": id })));
                }
                if r.double_clicked() {
                    action = Some(("view.fit", json!({ "item": id })));
                }
                r.context_menu(|ui| {
                    for sh in Shape::ALL {
                        let text = self.i18n.tr(&format!("cutout-shape-{}", sh.key()));
                        if ui.radio(c.shape == sh, text).clicked() {
                            action = Some(("cutout.set", json!({"cutout": n, "shape": sh})));
                            ui.close();
                        }
                    }
                    ui.separator();
                    let mut inv = c.invert;
                    if ui
                        .checkbox(&mut inv, self.i18n.tr("cmd-cutout-invert"))
                        .clicked()
                    {
                        action = Some(("cutout.set", json!({"cutout": n, "invert": inv})));
                        ui.close();
                    }
                    ui.separator();
                    if let Some(t) = self.targets_menu(ui, &c.targets) {
                        action = Some(("cutout.set", json!({"cutout": n, "targets": t})));
                    }
                    ui.separator();
                    if ui.button(self.i18n.tr("tree-fit")).clicked() {
                        action = Some(("view.fit", json!({ "item": id })));
                        ui.close();
                    }
                    if ui.button(self.i18n.tr("tree-cutout-remove")).clicked() {
                        action = Some(("cutout.clear", json!({ "cutout": n })));
                        ui.close();
                    }
                });
                if let Some(t) = self.targets_tag(ui, &c.targets, p) {
                    action = Some(("cutout.set", json!({"cutout": n, "targets": t})));
                }
            });
        }
        action
    }

    /// The right-click menu of clip plane `k` (its row in the tree, or
    /// inside its dashed outline in the viewport): its handles, flip,
    /// cut mode, normal, fit and removal, what it cuts and keeping its
    /// values as defaults.
    pub(crate) fn clip_menu(&self, ui: &mut Ui, k: usize) -> Option<(&'static str, Value)> {
        let mesh = self.session.mesh_or_empty();
        let c = self.session.display.clips.get(k)?;
        let item = Item::Clip(k as u32);
        let id = item.id(mesh);
        let plane = k + 1;
        let mut picked = None;
        if let Some(a) = self.handles_entries(ui, item, c.enabled) {
            picked = Some(a);
        }
        ui.separator();
        for (key, call) in [
            (
                "cmd-clip-flip",
                ("clip.set", json!({"plane": plane, "flip": true})),
            ),
            (
                "cmd-clip-crinkle",
                ("clip.set", json!({"plane": plane, "mode": "crinkle"})),
            ),
            (
                "cmd-clip-flat",
                ("clip.set", json!({"plane": plane, "mode": "flat"})),
            ),
            (
                "cmd-clip-view",
                ("clip.set", json!({"plane": plane, "axis": "view"})),
            ),
            ("tree-fit", ("view.fit", json!({ "item": id }))),
            (
                "tree-clip-remove",
                ("clip.clear", json!({ "plane": plane })),
            ),
        ] {
            if ui.button(self.i18n.tr(key)).clicked() {
                picked = Some(call);
                ui.close();
            }
        }
        ui.separator();
        if let Some(t) = self.targets_menu(ui, &c.targets) {
            picked = Some(("clip.set", json!({"plane": plane, "targets": t})));
        }
        ui.separator();
        if let Some(a) = self.default_entries(ui, item, &[]) {
            picked = Some(a);
        }
        picked
    }

    /// What a clip plane or a cutout cuts, as menu entries: all, the
    /// geometries, the results, or the items ticked one by one. Returns
    /// the targets picked, as `clip.set` and `cutout.set` take them.
    fn targets_menu(&self, ui: &mut Ui, t: &murmel_engine::targets::Targets) -> Option<Value> {
        use murmel_engine::targets::{ItemSet, Targets, id};
        let mut picked = None;
        ui.label(RichText::new(self.i18n.tr("tree-targets")).small());
        for (key, whole) in [
            ("all", Targets::All),
            ("geometry", Targets::Geometry),
            ("results", Targets::Results),
        ] {
            let text = self.i18n.tr(&format!("targets-{key}"));
            if ui.radio(*t == whole, text).clicked() {
                picked = Some(json!(key));
                ui.close();
            }
        }
        let d = &self.session.display;
        let mut items = vec![Item::Mesh];
        items.extend((0..d.added.len() as u32).map(Item::Geometry));
        items.extend(d.results_drawn());
        ui.menu_button(self.i18n.tr("targets-items"), |ui| {
            for item in items.iter().copied() {
                let mut on = t.cuts(item);
                if ui.checkbox(&mut on, id(item)).clicked() {
                    let mut set = match t {
                        Targets::Items(set) => *set,
                        _ => ItemSet::default(),
                    };
                    // A whole kind ticked off starts the list from what it cut.
                    if !matches!(t, Targets::Items(_)) {
                        for &i in &items {
                            if t.cuts(i) {
                                set.insert(i);
                            }
                        }
                    }
                    if on {
                        set.insert(item);
                    } else {
                        set.remove(item);
                    }
                    picked = Some(if set.is_empty() {
                        json!("all")
                    } else {
                        json!(set.items().into_iter().map(id).collect::<Vec<_>>())
                    });
                }
            }
        });
        picked
    }

    /// A small tag naming what a plane or a cutout cuts; a click goes on
    /// to the next of all, geometries and results.
    fn targets_tag(
        &self,
        ui: &mut Ui,
        t: &murmel_engine::targets::Targets,
        p: &murmel_engine::theme::Palette,
    ) -> Option<Value> {
        use murmel_engine::targets::Targets;
        let text = self.i18n.tr(&format!("targets-{}", t.key()));
        let r = ui
            .add(
                egui::Button::new(RichText::new(&text).small().color(color(p.text_secondary)))
                    .frame(false),
            )
            .on_hover_text(match t {
                Targets::Items(_) => murmel_engine::targets::text(t),
                _ => self.i18n.tr("tree-targets-tip"),
            });
        let name = format!("{}: {text}", self.i18n.tr("tree-targets"));
        r.widget_info(|| WidgetInfo::labeled(Role::Button, true, name.clone()));
        r.clicked().then(|| {
            json!(match t {
                Targets::All => "geometry",
                Targets::Geometry => "results",
                Targets::Results | Targets::Items(_) => "all",
            })
        })
    }

    /// Ask for a geometry to add beside the case's, or for scenery
    /// round it.
    pub(crate) fn geometry_add_dialog(&mut self, scenery: bool) {
        let title = if scenery {
            "cmd-scenery-add"
        } else {
            "cmd-geometry-add"
        };
        let picked = self
            .file_dialog(self.i18n.tr(title))
            .add_filter(
                self.i18n.tr("open-filter-geometry"),
                &[
                    "stl", "STL", "step", "STEP", "stp", "STP", "vtu", "vtkhdf", "hdf", "h5",
                ],
            )
            .pick_files();
        self.add_geometries(&picked.unwrap_or_default(), scenery);
    }

    /// Add the files picked, one step each, in their order. In an empty
    /// view the last one frames them all. With more files than there is
    /// room for, one call too many says so.
    pub(crate) fn add_geometries(&mut self, files: &[std::path::PathBuf], scenery: bool) {
        let room = murmel_engine::geometry::MAX_ADDED - self.session.display.added.len();
        let empty = !self.session.has_scene();
        let last = files.len().min(room).saturating_sub(1);
        for (k, p) in files.iter().take(room + 1).enumerate() {
            let mut input = json!({ "path": p, "scenery": scenery });
            if empty && k > 0 && k == last {
                input["fit"] = json!(true);
            }
            self.call("geometry.add", input);
        }
    }

    /// The look of the case's geometry beside its name: faces or its
    /// faint outline; right-click keeps the look results switch it to as
    /// the default.
    fn geometry_look(
        &self,
        ui: &mut Ui,
        p: &murmel_engine::theme::Palette,
    ) -> Option<(&'static str, Value)> {
        use murmel_engine::MeshLook;
        let d = &self.session.display;
        if !d.geometry.shown {
            return None;
        }
        let look = d.geometry_look();
        // A click goes through the looks: see-through, faces, outline.
        let other = match look {
            MeshLook::SeeThrough => MeshLook::Faces,
            MeshLook::Faces => MeshLook::Outline,
            MeshLook::Outline => MeshLook::SeeThrough,
        };
        let mut action = None;
        let text = self.i18n.tr(&format!("tree-geometry-look-{}", look.key()));
        let tip = self.i18n.tr("tree-geometry-look-tip");
        let r = ui
            .add(
                egui::Button::new(RichText::new(&text).small().color(color(p.text_secondary)))
                    .frame(false),
            )
            .on_hover_text(&tip);
        let name = format!("{}: {text}", self.i18n.tr("tree-geometry-look"));
        r.widget_info(|| WidgetInfo::labeled(Role::Button, true, name.clone()));
        if r.clicked() {
            action = Some(("geometry.set", json!({ "look": other })));
        }
        r.context_menu(|ui| {
            for l in MeshLook::ALL {
                let text = self.i18n.tr(&format!("cmd-geometry-look-{}", l.key()));
                if ui.radio(look == l, text).clicked() {
                    action = Some(("geometry.set", json!({ "look": l })));
                    ui.close();
                }
            }
            if look == MeshLook::SeeThrough {
                ui.separator();
                if let Some(a) = self.opacity_row(ui, Item::Mesh) {
                    action = Some(a);
                }
                if let Some(a) = self.view_default_entries(ui, "geometry_opacity") {
                    action = Some(a);
                }
            } else {
                ui.separator();
                self.material_entry(ui, Item::Mesh);
            }
            ui.separator();
            if let Some(a) = self.view_default_entries(ui, "mesh_look") {
                action = Some(a);
            }
        });
        action
    }

    /// A patch's colour swatch (the tree and the patch panel). In colour
    /// modes patch and solid a click switches the patch's colour off
    /// (a hollow swatch: the patch is drawn in the plain mesh colour) and
    /// on again, a double-click opens the colour picker (the maintainer's
    /// ask of 2026-11-30); in the other modes it only shows the colour.
    pub(crate) fn patch_swatch(
        &self,
        ui: &mut Ui,
        item: Item,
        label: &str,
        c: murmel_engine::Rgb,
        size: f32,
        p: &murmel_engine::theme::Palette,
    ) -> Option<(&'static str, Value)> {
        let m = self.session.mesh.as_ref()?;
        let d = &self.session.display;
        let switchable = matches!(
            d.color_by,
            murmel_engine::ColorBy::Patch | murmel_engine::ColorBy::Solid
        );
        let off = switchable && d.is_color_off(item);
        let sense = if switchable {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(size, size), sense);
        let painter = ui.painter();
        if off {
            let stroke = egui::Stroke::new(1.5, color(c));
            painter.rect_stroke(rect.shrink(0.75), 2.0, stroke, egui::StrokeKind::Inside);
            painter.line_segment(
                [rect.left_bottom(), rect.right_top()],
                egui::Stroke::new(1.0, color(p.text_secondary)),
            );
        } else {
            painter.rect_filled(rect, 2.0, color(c));
        }
        if resp.hovered() && switchable {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let name = self.i18n.tr_args(
            if off {
                "tree-swatch-off"
            } else {
                "tree-swatch-on"
            },
            &[("item", label.to_string().into())],
        );
        let switchable_name = name.clone();
        resp.widget_info(|| {
            WidgetInfo::labeled(
                if switchable {
                    Role::Button
                } else {
                    Role::Image
                },
                true,
                switchable_name.clone(),
            )
        });
        if !switchable {
            resp.on_hover_text(name);
            return None;
        }
        let tip = format!("{name}\n{}", self.i18n.tr("tree-swatch-tip"));
        let resp = resp.on_hover_text(tip);
        let id = item.id(&m.mesh);
        if resp.double_clicked() {
            return Some(("window.color", json!({"item": id, "label": label})));
        }
        if resp.clicked() {
            return Some(("window.swatch_click", json!({"item": id})));
        }
        None
    }

    /// Remember a click on a patch's swatch; it switches the colour once
    /// the double-click time has passed (a double-click cancels it).
    pub(crate) fn swatch_clicked(&mut self, id: &str) {
        self.swatch_click = Some((id.to_string(), self.now));
    }

    /// Switch the colour of the patch whose swatch was clicked once the
    /// double-click time has passed with no second click.
    pub(crate) fn settle_swatch_click(&mut self, ctx: &egui::Context) {
        let Some((id, at)) = self.swatch_click.clone() else {
            return;
        };
        let wait = ctx.options(|o| o.input_options.max_double_click_delay);
        let left = at + wait - self.now;
        if left > 0.0 {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(left));
            return;
        }
        self.swatch_click = None;
        self.call("display.color_switch", json!({"items": [id]}));
    }

    fn tree_row(
        &self,
        ui: &mut Ui,
        look: &Look,
        r: &Row,
        p: &murmel_engine::theme::Palette,
    ) -> Option<(&'static str, Value)> {
        let mesh = &self.session.mesh.as_ref()?.mesh;
        let id = r.item.id(mesh);
        let hidden = self.session.display.is_hidden(r.item);
        let selected = self.session.display.is_selected(r.item);
        let mut action = None;
        tree_ui::row(ui, look, selected, |ui| {
            let eye = if hidden { icon::EYE_OFF } else { icon::EYE };
            let name = self.i18n.tr_args(
                if hidden { "tree-show" } else { "tree-hide" },
                &[("item", r.label.clone().into())],
            );
            let b = ui
                .add(
                    egui::Button::new(RichText::new(eye).size(14.0).color(if hidden {
                        color(p.text_secondary)
                    } else {
                        color(p.text_primary)
                    }))
                    .frame(false)
                    .min_size(egui::vec2(20.0, 20.0)),
                )
                .on_hover_text(&name);
            b.widget_info(|| WidgetInfo::labeled(Role::Button, true, name.clone()));
            if b.clicked() {
                let verb = if hidden { "show" } else { "hide" };
                action = Some(("display.visibility", json!({"action": verb, "items": [id]})));
            }
            // The type icon; a patch's swatch is its icon.
            let glyph = match r.item {
                Item::Zone(_) => Some(icon::BOX),
                Item::Kind(k) => Some(match k {
                    murmel_mesh::CellKind::Polyhedron => icon::HEXAGON,
                    murmel_mesh::CellKind::Prism => icon::TRIANGLE,
                    murmel_mesh::CellKind::Hexahedron => icon::BOX,
                    murmel_mesh::CellKind::Tetrahedron | murmel_mesh::CellKind::Pyramid => {
                        icon::PYRAMID
                    }
                }),
                _ => None,
            };
            if glyph.is_some() {
                tree_ui::glyph(ui, look, glyph);
            }
            if let Some(c) = r.swatch {
                if let Item::Patch(_) = r.item {
                    if let Some(a) = self.patch_swatch(ui, r.item, &r.label, c, 10.0, p) {
                        action = Some(a);
                    }
                } else {
                    let (rect, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), Sense::hover());
                    ui.painter().rect_filled(rect, 2.0, color(c));
                }
            }
            let text = if hidden {
                RichText::new(&r.label).color(color(p.text_secondary))
            } else {
                RichText::new(&r.label)
            };
            let label = tree_ui::name(ui, text);
            let row = self.i18n.tr_args(
                if matches!(r.item, Item::Patch(_)) {
                    "tree-row-faces"
                } else {
                    "tree-row-cells"
                },
                &[
                    ("item", r.label.clone().into()),
                    ("count", count(r.count).into()),
                ],
            );
            let row = if hidden {
                self.i18n.tr_args("tree-row-hidden", &[("row", row.into())])
            } else {
                row
            };
            label.widget_info(|| WidgetInfo::selected(Role::Button, true, selected, row.clone()));
            let label = match &r.tip {
                Some(t) => label.on_hover_text(t),
                None => label,
            };
            if label.clicked() {
                action = Some(("select.item", json!({"item": id})));
            }
            if label.double_clicked() {
                action = Some(("view.fit", json!({"item": id})));
            }
            label.context_menu(|ui| {
                for (key, call) in [
                    (
                        "tree-isolate",
                        (
                            "display.visibility",
                            json!({"action": "isolate", "items": [id]}),
                        ),
                    ),
                    (
                        "tree-show-all",
                        ("display.visibility", json!({"action": "show_all"})),
                    ),
                    ("tree-fit", ("view.fit", json!({"item": id}))),
                ]
                .into_iter()
                .chain(matches!(r.item, Item::Zone(_)).then(|| {
                    (
                        "tree-color-by-zone",
                        ("display.color_by", json!({"by": "zone"})),
                    )
                })) {
                    let keys = if key == "tree-isolate" {
                        self.key_of("display.visibility:isolate")
                    } else {
                        String::new()
                    };
                    if ui
                        .add(egui::Button::new(self.i18n.tr(key)).shortcut_text(keys))
                        .clicked()
                    {
                        action = Some(call);
                        ui.close();
                    }
                }
                if ui.button(self.i18n.tr("tree-copy-name")).clicked() {
                    ui.ctx().copy_text(r.label.clone());
                    ui.close();
                }
                // A patch of a surface model goes back to the unassigned
                // rest (patch.clear, an undo step of the patch editor).
                if matches!(r.item, Item::Patch(_))
                    && self.patch_surface()
                    && ui.button(self.i18n.tr("tree-patch-clear")).clicked()
                {
                    action = Some(("patch.clear", json!({ "name": r.label })));
                    ui.close();
                }
                ui.separator();
                // The colour opens a window of its own: a picker inside
                // the menu closed with it (docs/pitfalls.md).
                if ui.button(self.i18n.tr("tree-color-edit")).clicked() {
                    action = Some(("window.color", json!({"item": id, "label": r.label})));
                    ui.close();
                }
                let own = self.session.mesh.as_ref().is_some_and(|m| {
                    Item::parse(&id, &m.mesh)
                        .is_some_and(|i| self.session.display.colors.contains_key(&i))
                });
                if own && ui.button(self.i18n.tr("tree-reset-color")).clicked() {
                    action = Some(("display.set_color", json!({"item": id, "color": null})));
                    ui.close();
                }
                if matches!(r.item, Item::Patch(_))
                    && self.session.display.mesh_two_sided()
                    && let Some(a) = self.sides_entries(ui, r.item, &id, &r.label)
                {
                    action = Some(a);
                }
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(count(r.count))
                        .monospace()
                        .color(color(p.text_secondary)),
                );
            });
        });
        action
    }

    /// Save the camera as a new view, named "View N" in the person's
    /// language (Ctrl + B, the tree's button).
    pub(crate) fn save_view(&mut self) {
        let name = self
            .session
            .display
            .next_view_name(&self.i18n.tr("view-name-base"));
        self.call("views.save", json!({ "name": name }));
    }

    /// "Saved views": a row per named camera (click goes there,
    /// double-click renames, the context menu updates, renames and
    /// deletes) and a button that saves the current one.
    fn views_section(
        &mut self,
        ui: &mut Ui,
        look: &Look,
        p: &murmel_engine::theme::Palette,
        filter: &str,
    ) -> Option<(&'static str, Value)> {
        let mut action = None;
        let views: Vec<(String, bool)> = self
            .session
            .display
            .views
            .iter()
            .filter(|v| filter.is_empty() || v.name.to_lowercase().contains(filter))
            .map(|v| (v.name.clone(), v.camera == self.session.camera))
            .collect();
        if views.is_empty() && !filter.is_empty() {
            return None;
        }
        let (mark, _) = Group::Inspect.colours(p);
        let title = self.i18n.tr("tree-saved-views");
        let plus = Plus::Act {
            name: self.i18n.tr("tree-view-new"),
            tip: self.i18n.tr("tree-view-new-tip"),
        };
        let look = *look;
        let (_, save) = tree_ui::section(
            ui,
            &look,
            "tree-saved-views",
            &title,
            icon::CAMERA,
            mark,
            views.len(),
            Some(plus),
            |ui| {
                for (name, here) in &views {
                    let editing = self.view_edit.as_ref().is_some_and(|(n, _)| n == name);
                    if editing {
                        if let Some(a) = self.view_name_edit(ui) {
                            action = Some(a);
                        }
                        continue;
                    }
                    tree_ui::row(ui, &look, *here, |ui| {
                        // no eye: a view shows nothing
                        ui.add_space(20.0);
                        tree_ui::glyph(ui, &look, Some(icon::CAMERA));
                        let r = tree_ui::name(ui, name);
                        let row = self
                            .i18n
                            .tr_args("tree-view-row", &[("item", name.clone().into())]);
                        r.widget_info(|| {
                            WidgetInfo::selected(Role::Button, true, *here, row.clone())
                        });
                        let r = r.on_hover_text(self.i18n.tr("tree-view-tip"));
                        if r.clicked() {
                            action = Some(("views.go", json!({ "name": name })));
                        }
                        if r.double_clicked() {
                            self.view_edit = Some((name.clone(), name.clone()));
                        }
                        r.context_menu(|ui| {
                            for (key, call) in [
                                ("tree-view-go", ("views.go", json!({ "name": name }))),
                                ("tree-view-update", ("views.save", json!({ "name": name }))),
                                (
                                    "tree-view-delete",
                                    ("views.delete", json!({ "name": name })),
                                ),
                            ] {
                                if ui.button(self.i18n.tr(key)).clicked() {
                                    action = Some(call);
                                    ui.close();
                                }
                            }
                            if ui.button(self.i18n.tr("tree-view-rename")).clicked() {
                                self.view_edit = Some((name.clone(), name.clone()));
                                ui.close();
                            }
                        });
                    });
                }
            },
        );
        if save {
            self.save_view();
        }
        action
    }

    /// The text field of a saved view being renamed: Enter or leaving it
    /// renames, Escape keeps the old name.
    fn view_name_edit(&mut self, ui: &mut Ui) -> Option<(&'static str, Value)> {
        let (old, mut text) = self.view_edit.clone()?;
        let mut action = None;
        ui.horizontal(|ui| {
            ui.add_space(24.0);
            let r = ui.add(
                egui::TextEdit::singleline(&mut text)
                    .desired_width(f32::INFINITY)
                    .char_limit(murmel_engine::display::VIEW_NAME_MAX),
            );
            let name = self
                .i18n
                .tr_args("tree-view-rename-field", &[("item", old.clone().into())]);
            crate::focus::set_name(ui, r.id, &name);
            if !r.has_focus() && !r.lost_focus() {
                r.request_focus();
            }
            let escape = ui.input(|i| i.key_pressed(egui::Key::Escape));
            if escape {
                self.view_edit = None;
            } else if r.lost_focus() {
                self.view_edit = None;
                if text.trim() != old {
                    action = Some(("views.rename", json!({ "name": old, "to": text })));
                }
            } else {
                self.view_edit = Some((old.clone(), text.clone()));
            }
        });
        action
    }

    /// "Clip planes": a row per plane (the eye turns it on and off, a
    /// click selects it, so the toolbar and the handle act on it; the
    /// context menu flips it, changes the cut, fits it or removes it) and
    /// a button that adds one.
    fn clip_row(
        &self,
        ui: &mut Ui,
        look: &Look,
        p: &murmel_engine::theme::Palette,
    ) -> Option<(&'static str, Value)> {
        let mesh = self.session.mesh_or_empty();
        let d = &self.session.display;
        let secondary = color(p.text_secondary);
        let current = d.current_clip();
        let mut action = None;
        let (mark, _) = Group::Model.colours(p);
        let title = self.i18n.tr("tree-clip-planes");
        let room = d.clips.len() < murmel_tools::MAX_CLIPS;
        let plus = room.then(|| Plus::Act {
            name: self.i18n.tr("tree-clip-new"),
            tip: self.i18n.tr("cmd-clip-new"),
        });
        let (_, add) = tree_ui::section(
            ui,
            look,
            "tree-clip-planes",
            &title,
            icon::SCISSORS,
            mark,
            d.clips.len(),
            plus,
            |ui| {
                for (k, c) in d.clips.iter().enumerate() {
                    let item = Item::Clip(k as u32);
                    let id = item.id(mesh);
                    let plane = k + 1;
                    let selected = d.is_selected(item);
                    let (_, picked) = tree_ui::menu_row(
                        ui,
                        look,
                        ("clip", k),
                        |ui, sel| {
                            *sel = selected;
                            let axis = ["x", "y", "z"]
                                .into_iter()
                                .zip(c.normal)
                                .find(|(_, n)| n.abs() > 0.999)
                                .map(|(a, n)| {
                                    format!(
                                        "{}{}",
                                        if n < 0.0 { "−" } else { "" },
                                        a.to_uppercase()
                                    )
                                });
                            let label = self.i18n.tr_args(
                                "tree-clip-label",
                                &[
                                    ("n", plane.into()),
                                    (
                                        "normal",
                                        axis.unwrap_or_else(|| self.i18n.tr("tree-clip-oblique"))
                                            .into(),
                                    ),
                                    (
                                        "mode",
                                        self.i18n.tr(&format!("clip-mode-{}", c.mode.key())).into(),
                                    ),
                                ],
                            );
                            let eye = if c.enabled { icon::EYE } else { icon::EYE_OFF };
                            let name = self.i18n.tr_args(
                                if c.enabled { "tree-hide" } else { "tree-show" },
                                &[("item", label.clone().into())],
                            );
                            let b = ui
                                .add(
                                    egui::Button::new(RichText::new(eye).size(14.0).color(
                                        if c.enabled {
                                            color(p.text_primary)
                                        } else {
                                            secondary
                                        },
                                    ))
                                    .frame(false)
                                    .min_size(egui::vec2(20.0, 20.0)),
                                )
                                .on_hover_text(&name);
                            b.widget_info(|| WidgetInfo::labeled(Role::Button, true, name.clone()));
                            if b.clicked() {
                                action = Some((
                                    "clip.set",
                                    json!({"plane": plane, "enabled": !c.enabled}),
                                ));
                            }
                            tree_ui::glyph(ui, look, Some(icon::SCISSORS));
                            let text = if c.enabled {
                                RichText::new(&label)
                            } else {
                                RichText::new(&label).color(secondary)
                            };
                            let r = tree_ui::name(ui, text);
                            let row = if current == Some(k) {
                                self.i18n
                                    .tr_args("tree-clip-current", &[("row", label.clone().into())])
                            } else {
                                label.clone()
                            };
                            r.widget_info(|| {
                                WidgetInfo::selected(Role::Button, true, selected, row.clone())
                            });
                            let r = r.on_hover_text(self.i18n.tr("tree-clip-tip"));
                            if r.clicked() {
                                action = Some(("select.item", json!({ "item": id })));
                            }
                            if r.double_clicked() {
                                action = Some(("view.fit", json!({ "item": id })));
                            }
                            if !c.targets.is_all()
                                && let Some(t) = self.targets_tag(ui, &c.targets, p)
                            {
                                action = Some(("clip.set", json!({"plane": plane, "targets": t})));
                            }
                            let icon = ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let icon = self.handle_icon(ui, item, c.enabled, &label, p);
                                if current == Some(k) && d.clips.len() > 1 {
                                    ui.label(
                                        RichText::new(self.i18n.tr("tree-clip-current-mark"))
                                            .small()
                                            .color(secondary),
                                    );
                                }
                                icon
                            });
                            if let Some(a) = icon.inner {
                                action = Some(a);
                            }
                        },
                        |ui| self.clip_menu(ui, k),
                    );
                    if let Some(a) = picked {
                        action = Some(a);
                    }
                }
            },
        );
        if add {
            action = Some(("clip.set", json!({"new": true, "axis": "x"})));
        }
        action
    }

    /// Fetch the rows of the selection through `inspect.item` when the
    /// surface or the selection changed.
    fn refresh_props(&mut self) {
        let d = &self.session.display;
        let current = d.current();
        let state = match current {
            Some(Item::Measure(n)) => format!("{:?}", d.measurement(n)),
            Some(Item::Probe(n)) => format!("{:?}", d.probe(n)),
            _ => String::new(),
        };
        // Values show in your units: another unit, other rows.
        let units = self.session.units.clone();
        let state = format!("{state}{:?}{:?}", units.now, units.defaults);
        let key = (self.session.surface_revision, current, state);
        if self.session.mesh.is_none() {
            self.props = None;
            return;
        }
        if self.props.as_ref().is_some_and(|c| c.key == key) {
            return;
        }
        let e = murmel_tools::call("inspect.item", json!({}), &mut self.session);
        let list = |k: &str| e.result[k].as_array().cloned().unwrap_or_default();
        let (mut rows, mut fields) = (list("rows"), list("fields"));
        // A value of a field: an iso-surface's, the longest arrow's.
        let field = rows
            .iter()
            .find(|r| r["key"] == "field")
            .and_then(|r| r["value"].as_str().map(String::from));
        if let Some(name) = field {
            for r in &mut rows {
                if matches!(r["key"].as_str(), Some("value" | "longest"))
                    && let Some(v) = r["value"].as_f64()
                {
                    let shown = units.show(&name, r["unit"].as_str());
                    r["value"] = json!(shown.to(v));
                    r["unit"] = json!(shown.unit);
                }
            }
        }
        for f in &mut fields {
            let shown = units.show(f["name"].as_str().unwrap_or(""), f["unit"].as_str());
            for v in f["value"].as_array_mut().into_iter().flatten() {
                if let Some(x) = v.as_f64() {
                    *v = json!(shown.to(x));
                }
            }
            f["unit"] = json!(shown.unit);
        }
        self.props = e.ok().then(|| PropsCache {
            key,
            item: e.result["item"].as_str().unwrap_or("mesh").to_string(),
            rows,
            fields,
        });
    }

    pub(crate) fn properties(&mut self, ui: &mut Ui) {
        self.refresh_props();
        let p = self.palette(ui.ctx()).clone();
        let secondary = color(p.text_secondary);
        ui.add_space(8.0);
        let Some(c) = &self.props else {
            ui.heading(self.i18n.tr("props-title"));
            ui.label(
                RichText::new(self.i18n.tr("props-empty"))
                    .small()
                    .color(secondary),
            );
            return;
        };
        let heading = match c.item.split_once(':') {
            Some((area, name)) => {
                let name = if area == "kind" {
                    self.i18n.tr(&format!("kind-{name}"))
                } else if c.item == "geometry:surface" {
                    self.i18n.tr("tree-mesh-surface")
                } else if matches!(area, "clip" | "slice" | "iso" | "region" | "stream") {
                    self.i18n
                        .tr_args("props-clip-name", &[("n", name.to_string().into())])
                } else if area == "measure" || area == "probe" {
                    self.session
                        .mesh
                        .as_ref()
                        .and_then(|m| Item::parse(&c.item, &m.mesh))
                        .map_or_else(|| name.to_string(), |i| self.measure_name(i))
                } else {
                    name.to_string()
                };
                format!("{} · {name}", self.i18n.tr(&format!("props-area-{area}")))
            }
            None if c.item == "arrows" => self.i18n.tr("props-area-arrows"),
            None if c.item == "blocks" => self.i18n.tr("props-area-blocks"),
            None if c.item == "liquid" => self.i18n.tr("props-area-liquid"),
            None if c.item == "gas" => self.i18n.tr("props-area-gas"),
            None if c.item == "schlieren" => self.i18n.tr("props-area-schlieren"),
            None => self.i18n.tr("props-area-mesh"),
        };
        ui.heading(heading);
        let n = self.session.display.selection.len();
        if n > 1 {
            ui.label(
                RichText::new(
                    self.i18n
                        .tr_args("props-more-selected", &[("count", (n - 1).into())]),
                )
                .small()
                .color(secondary),
            );
        }
        ui.add_space(4.0);
        // The rows whose value can be a default of new items of the
        // item's kind, with the item's own name of it.
        let shown = self
            .session
            .mesh
            .as_ref()
            .and_then(|m| Item::parse(&c.item, &m.mesh));
        let defaultable = |key: &str| {
            let item = shown?;
            let kind = murmel_engine::defaults::Kind::of_item(item)?;
            Some((item, crate::defaults::item_key(kind, key)?))
        };
        let mut default_call: Option<(&'static str, Value)> = None;
        let out =
            egui::ScrollArea::vertical()
                .auto_shrink([false; 2])
                .show(ui, |ui| {
                    // Label and value columns of fixed shares of the panel,
                    // both cut with an ellipsis (full text on hover), so long
                    // values never widen the panel.
                    let width = ui.available_width();
                    let label_w = (width * 0.48).round();
                    let mut first: Option<egui::Response> = None;
                    for r in &c.rows {
                        let key = r["key"].as_str().unwrap_or("");
                        let mut label = self.i18n.tr(&format!("prop-{key}"));
                        if let Some(u) = r["unit"].as_str() {
                            label = format!("{label} ({u})");
                        }
                        let value = self.format_value(key, &r["value"]);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 12.0;
                            ui.allocate_ui_with_layout(
                                egui::vec2(label_w - 12.0, 20.0),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    ui.set_width(label_w - 12.0);
                                    ui.add(
                                        egui::Label::new(RichText::new(&label).color(secondary))
                                            .truncate(),
                                    )
                                    .on_hover_text(&label);
                                },
                            );
                            let resp = ui
                                .add(
                                    egui::Label::new(RichText::new(&value).monospace())
                                        .truncate()
                                        .sense(Sense::click()),
                                )
                                .on_hover_text(
                                    self.i18n
                                        .tr_args("props-copy", &[("value", value.clone().into())]),
                                );
                            // Read as "Cells: 776", and the first row is where
                            // F6 lands.
                            let name = self.i18n.tr_args(
                                "prop-row-name",
                                &[
                                    ("label", label.clone().into()),
                                    ("value", value.clone().into()),
                                ],
                            );
                            crate::focus::set_name(ui, resp.id, &name);
                            first.get_or_insert(resp.clone());
                            if resp.clicked() {
                                ui.ctx().copy_text(value.clone());
                            }
                            // Right-click: keep it as the default of new
                            // items of its kind.
                            if let Some((item, k)) = defaultable(key) {
                                resp.context_menu(|ui| {
                                    if let Some(a) = self.default_entries(ui, item, &[k]) {
                                        default_call = Some(a);
                                    }
                                });
                            }
                        });
                        ui.add_space(2.0);
                    }
                    // The field values: a scalar's value, a vector's
                    // components and its length.
                    if !c.fields.is_empty() {
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(self.i18n.tr("props-fields"))
                                .small()
                                .strong()
                                .color(secondary),
                        );
                        for f in &c.fields {
                            let name = f["name"].as_str().unwrap_or("");
                            let unit = f["unit"].as_str();
                            let vals: Vec<f64> = f["value"]
                                .as_array()
                                .map(|a| a.iter().filter_map(Value::as_f64).collect())
                                .unwrap_or_default();
                            let mut lines = Vec::new();
                            let with_unit = |l: String| match unit {
                                Some(u) => format!("{l} ({u})"),
                                None => l,
                            };
                            if vals.len() == 1 {
                                lines.push((with_unit(name.to_string()), number(vals[0])));
                            } else {
                                let parts: Vec<String> = vals.iter().map(|&x| number(x)).collect();
                                lines.push((with_unit(name.to_string()), parts.join(", ")));
                                let mag = vals.iter().map(|x| x * x).sum::<f64>().sqrt();
                                lines.push((with_unit(format!("|{name}|")), number(mag)));
                            }
                            for (label, value) in lines {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 12.0;
                                    ui.allocate_ui_with_layout(
                                        egui::vec2(label_w - 12.0, 20.0),
                                        egui::Layout::left_to_right(egui::Align::Center),
                                        |ui| {
                                            ui.set_width(label_w - 12.0);
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(&label).color(secondary),
                                                )
                                                .truncate(),
                                            )
                                            .on_hover_text(&label);
                                        },
                                    );
                                    let resp = ui
                                        .add(
                                            egui::Label::new(RichText::new(&value).monospace())
                                                .truncate()
                                                .sense(Sense::click()),
                                        )
                                        .on_hover_text(self.i18n.tr_args(
                                            "props-copy",
                                            &[("value", value.clone().into())],
                                        ));
                                    let name = self.i18n.tr_args(
                                        "prop-row-name",
                                        &[
                                            ("label", label.clone().into()),
                                            ("value", value.clone().into()),
                                        ],
                                    );
                                    crate::focus::set_name(ui, resp.id, &name);
                                    if resp.clicked() {
                                        ui.ctx().copy_text(value.clone());
                                    }
                                });
                                ui.add_space(2.0);
                            }
                        }
                    }
                    first
                });
        if let Some(r) = out.inner {
            self.focus.offer(crate::focus::Region::Properties, &r);
        }
        if let Some((tool, input)) = default_call {
            self.call(tool, input);
        }
    }

    fn format_value(&self, key: &str, v: &Value) -> String {
        match v {
            Value::String(s) => match key {
                "validity" => self.i18n.tr(&format!("validity-{s}")),
                "role" => self.i18n.tr(&format!("role-{s}")),
                "mode" | "shown_as" => self.i18n.tr(&format!("clip-mode-{s}")),
                "shape" => self.i18n.tr(&format!("region-shape-{s}")),
                "type" => self.i18n.tr(&format!("kind-{s}")),
                "kind" => self.i18n.tr(&format!("measure-kind-{s}")),
                "color" => self.i18n.tr(&format!("iso-color-{s}")),
                "seed" => self.i18n.tr(&format!("stream-seed-kind-{s}")),
                "direction" => self.i18n.tr(&format!("stream-direction-{s}")),
                "look" => self.i18n.tr(&format!("stream-look-{s}")),
                "length" => self.i18n.tr(&format!("arrow-length-{s}")),
                "snap" | "snap_a" | "snap_b" | "snap_vertex" => self.i18n.tr(&format!("snap-{s}")),
                "name"
                    if self
                        .props
                        .as_ref()
                        .is_some_and(|c| c.item.starts_with("kind:")) =>
                {
                    self.i18n.tr(&format!("kind-{s}"))
                }
                _ => s.clone(),
            },
            Value::Bool(b) => self.i18n.tr(if *b { "value-yes" } else { "value-no" }),
            Value::Number(n) => match n.as_u64() {
                Some(u) => count(u as usize),
                None => n.as_f64().map_or(n.to_string(), number),
            },
            Value::Array(a) => {
                let parts: Vec<String> = a
                    .iter()
                    .map(|x| x.as_f64().map_or(x.to_string(), number))
                    .collect();
                format!("({})", parts.join(", "))
            }
            Value::Null => "–".into(),
            Value::Object(_) => v.to_string(),
        }
    }

    /// Legend of the colouring, top left under the view note: the swatches
    /// of `murmel_engine::Legend` (exported pictures draw the same model).
    pub(crate) fn legend(&self, ui: &Ui, rect: egui::Rect, dark: bool) {
        let Some(legend) = murmel_engine::Legend::of(&self.session) else {
            return;
        };
        // A ramp (quality) has its own legend with the histogram
        // (quality.rs).
        let murmel_engine::legend::Body::Categories(swatches) = &legend.body else {
            return;
        };
        let p = self.session.tokens.palette(dark);
        let entries: Vec<(murmel_engine::Rgb, String)> = swatches
            .iter()
            .map(|e| (e.color, e.label.text(&self.i18n)))
            .collect();
        if entries.is_empty() {
            return;
        }
        let painter = ui.painter_at(rect);
        let font = egui::FontId::proportional(12.0);
        let title = legend.title.text(&self.i18n);
        let mut galleys =
            vec![painter.layout_no_wrap(title, font.clone(), color(p.text_secondary))];
        for (_, name) in &entries {
            galleys.push(painter.layout_no_wrap(name.clone(), font.clone(), color(p.text_primary)));
        }
        let w = galleys.iter().map(|g| g.size().x).fold(0.0, f32::max) + 18.0;
        let line = 18.0;
        let at = rect.min + egui::vec2(16.0, 52.0 + self.cube_room().0);
        let bg =
            egui::Rect::from_min_size(at, egui::vec2(w + 20.0, line * galleys.len() as f32 + 10.0));
        painter.rect_filled(bg, 6.0, color(p.bg_panel).gamma_multiply(0.92));
        let mut y = at.y + 5.0;
        for (i, g) in galleys.into_iter().enumerate() {
            let x = at.x + 10.0;
            if i == 0 {
                painter.galley(egui::pos2(x, y), g, Color32::WHITE);
            } else {
                let sw = egui::Rect::from_min_size(egui::pos2(x, y + 3.0), egui::vec2(10.0, 10.0));
                painter.rect_filled(sw, 2.0, color(entries[i - 1].0));
                painter.galley(egui::pos2(x + 18.0, y), g, Color32::WHITE);
            }
            y += line;
        }
    }
}

/// A number with up to six significant digits, without trailing zeros.
pub(crate) fn number(x: f64) -> String {
    if x == 0.0 || !x.is_finite() {
        return format!("{x}");
    }
    let a = x.abs();
    if !(1e-4..1e7).contains(&a) {
        return format!("{x:.4e}");
    }
    let digits = (5 - a.log10().floor() as i32).clamp(0, 9) as usize;
    let s = format!("{x:.digits$}");
    let s = if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        s
    };
    s.replace('-', "\u{2212}")
}

#[cfg(test)]
mod tests {
    #[test]
    fn numbers_are_short() {
        assert_eq!(super::number(8.000000000000023), "8");
        assert_eq!(super::number(1.23456789), "1.23457");
        assert_eq!(super::number(-1.0), "\u{2212}1");
        assert_eq!(super::number(0.000012), "1.2000e-5");
    }
}
