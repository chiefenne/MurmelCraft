//! The model tree's "Slices and iso-surfaces" (field results, stage 2):
//! a row per slice and per iso-surface, like the clip planes' rows (the
//! eye turns one on and off, a click selects it, so the handles and the
//! tools act on it, a double-click fits it, the context menu changes or
//! removes it), the buttons that add them, and while they show, whether
//! the mesh draws as its faint outline or with its faces (decided
//! 2026-11-24). The colour bar's part (a click places an iso-surface,
//! marks at their values) is here too. The vector arrows (stage 3) have a
//! row of their own, with their density and length below it; the
//! streamlines (stage 4) a row per set (`streams.rs`). Every change calls
//! a tool.

use egui::{Align, Layout, Pos2, Rect, RichText, Role, Sense, Stroke, Ui, WidgetInfo};
use murmel_engine::extract::{IsoColor, MAX_ISOS, MAX_SLICES};
use murmel_engine::glyph::{ArrowColor, Length, MAX_DENSITY, MAX_SCALE, MIN_DENSITY};
use murmel_engine::legend::{Body, Legend, Owner, Ramp};
use murmel_engine::{Item, Rgb};
use serde_json::{Value, json};

use crate::app::MurmelApp;
use crate::panels::number;
use crate::style::{color, icon};
use crate::tree_ui::{self, Look, Plus};

/// The planes of a series that the tree's "Series" makes.
const SERIES: u32 = 5;

impl MurmelApp {
    /// A slider of how opaque `item` is drawn, in per cent (a result's
    /// opacity, or the see-through geometry's for `Item::Mesh`), for a
    /// context menu: each change calls display.opacity.
    pub(crate) fn opacity_row(&self, ui: &mut Ui, item: Item) -> Option<(&'static str, Value)> {
        let mesh = self.session.mesh_or_empty();
        let d = &self.session.display;
        let now = if item == Item::Mesh {
            d.geometry.opacity
        } else {
            d.opacity_of(item)
        };
        let mut v = f64::from((now * 100.0).round());
        let geometry = matches!(item, Item::Mesh | Item::MeshSurface);
        let name = self.i18n.tr(if geometry {
            "tree-geometry-opacity"
        } else {
            "tree-opacity"
        });
        let tip = self.i18n.tr(if geometry {
            "tree-geometry-opacity-tip"
        } else {
            "tree-opacity-tip"
        });
        let lo = f64::from(murmel_engine::geometry::MIN_OPACITY * 100.0);
        let mut out = None;
        ui.horizontal(|ui| {
            ui.label(self.i18n.tr("tree-opacity"));
            let r = ui
                .add(egui::Slider::new(&mut v, lo..=100.0).integer().suffix(" %"))
                .on_hover_text(&tip);
            r.widget_info(|| WidgetInfo::slider(true, v, name.clone()));
            if r.changed() {
                out = Some((
                    "display.opacity",
                    json!({"item": item.id(mesh), "opacity": v / 100.0}),
                ));
            }
        });
        // its material in the Render settings panel
        self.material_entry(ui, item);
        out
    }

    /// "X", "−Y", or "oblique": the axis a plane's normal lies along.
    fn normal_name(&self, n: [f64; 3]) -> String {
        ["x", "y", "z"]
            .into_iter()
            .zip(n)
            .find(|(_, v)| v.abs() > 0.999)
            .map(|(a, v)| format!("{}{}", if v < 0.0 { "−" } else { "" }, a.to_uppercase()))
            .unwrap_or_else(|| self.i18n.tr("tree-clip-oblique"))
    }

    /// The right-click menu of slice `k` (its row in the tree, or inside
    /// its dashed outline in the viewport): its handles, series, normal,
    /// fit and removal, its opacity and keeping its values as defaults.
    pub(crate) fn slice_menu(&self, ui: &mut Ui, k: usize) -> Option<(&'static str, Value)> {
        let m = self.session.mesh.as_ref()?;
        let c = self.session.display.slices.get(k)?;
        let item = Item::Slice(k as u32);
        let id = item.id(&m.mesh);
        let n = k + 1;
        let mut picked = None;
        if let Some(a) = self.handles_entries(ui, item, c.enabled) {
            picked = Some(a);
        }
        ui.separator();
        if let Some(a) = self.slice_numbers(ui, k) {
            picked = Some(a);
        }
        ui.separator();
        for (key, call) in [
            (
                "slice-menu-duplicate",
                (
                    "slice.set",
                    json!({
                        "new": true,
                        "normal": c.normal,
                        "origin": c.origin,
                        "count": c.count,
                        "spacing": if c.count > 1 { Some(c.spacing) } else { None },
                    }),
                ),
            ),
            (
                "slice-menu-isolate",
                (
                    "display.visibility",
                    json!({"action": "isolate", "items": [id]}),
                ),
            ),
        ] {
            let room = key != "slice-menu-duplicate"
                || self.session.display.slices.len() < murmel_engine::extract::MAX_SLICES;
            if ui
                .add_enabled(room, egui::Button::new(self.i18n.tr(key)))
                .clicked()
            {
                picked = Some(call);
                ui.close();
            }
        }
        ui.separator();
        if let Some(a) = self.slice_results(ui, k) {
            picked = Some(a);
        }
        ui.separator();
        let count = if c.count > 1 {
            (
                "cmd-slice-single",
                ("slice.set", json!({"slice": n, "count": 1})),
            )
        } else {
            (
                "cmd-slice-series",
                ("slice.set", json!({"slice": n, "count": SERIES})),
            )
        };
        for (key, call) in [
            count,
            (
                "cmd-clip-flip",
                ("slice.set", json!({"slice": n, "flip": true})),
            ),
            (
                "cmd-slice-x",
                ("slice.set", json!({"slice": n, "axis": "x"})),
            ),
            (
                "cmd-slice-y",
                ("slice.set", json!({"slice": n, "axis": "y"})),
            ),
            (
                "cmd-slice-z",
                ("slice.set", json!({"slice": n, "axis": "z"})),
            ),
            (
                "cmd-slice-view",
                ("slice.set", json!({"slice": n, "axis": "view"})),
            ),
            ("tree-fit", ("view.fit", json!({ "item": id }))),
            ("tree-slice-remove", ("slice.clear", json!({ "slice": n }))),
        ] {
            if ui.button(self.i18n.tr(key)).clicked() {
                picked = Some(call);
                ui.close();
            }
        }
        ui.separator();
        if let Some(a) = self.opacity_row(ui, item) {
            picked = Some(a);
        }
        ui.separator();
        if let Some(a) = self.default_entries(ui, item, &[]) {
            picked = Some(a);
        }
        picked
    }

    /// What slice `k`'s menu does with results (the maintainer's card of
    /// 2026-12-13): the vector arrows on it or not, streamlines seeded
    /// across it, and its values written to a CSV file.
    fn slice_results(&self, ui: &mut Ui, k: usize) -> Option<(&'static str, Value)> {
        let m = self.session.mesh.as_ref()?;
        let d = &self.session.display;
        let c = d.slices.get(k)?;
        let n = k + 1;
        let vector = m
            .fields
            .names()
            .iter()
            .any(|f| m.fields.get(f).is_some_and(|f| f.is_vector()));
        let mut picked = None;
        let lit = d.arrows_shown() && !c.no_arrows;
        let mut on = lit;
        if ui
            .add_enabled(
                vector,
                egui::Checkbox::new(&mut on, self.i18n.tr("slice-menu-arrows")),
            )
            .clicked()
        {
            picked = Some(("slice.set", json!({"slice": n, "arrows": !lit})));
            ui.close();
        }
        let room = d.streams.len() < murmel_engine::stream::MAX_STREAMS;
        if ui
            .add_enabled(
                vector && room,
                egui::Button::new(self.i18n.tr("slice-menu-streams")),
            )
            .clicked()
        {
            let seed = json!({
                "new": true, "seed": "plane", "origin": c.origin, "normal": c.normal,
            });
            picked = Some(("stream.set", seed));
            ui.close();
        }
        if ui.button(self.i18n.tr("slice-menu-export")).clicked() {
            picked = Some(("window.slice_export", json!({ "slice": n })));
            ui.close();
        }
        picked
    }

    /// Slice `k`'s numbers in its menu (the maintainer's card of
    /// 2026-12-13): its offset from the mesh's centre along its normal,
    /// its normal, and for a series the count and spacing of its planes.
    /// Each edit is a `slice.set`; a drag holds one undo group.
    fn slice_numbers(&self, ui: &mut Ui, k: usize) -> Option<(&'static str, Value)> {
        let m = self.session.mesh.as_ref()?;
        let c = self.session.display.slices.get(k)?;
        let n = k + 1;
        let b = m.mesh.bounds();
        let (off, [lo, hi]) = c.plane().offset(&b);
        let size = (hi - lo).abs().max(f64::MIN_POSITIVE);
        let mut picked = None;
        egui::Grid::new(("slice-numbers", k))
            .num_columns(2)
            .show(ui, |ui| {
                let name = self.i18n.tr("slice-menu-offset");
                ui.label(&name);
                if let Some(v) = spin(ui, off, name, |d| {
                    d.range(lo..=hi).speed(size / 400.0).max_decimals(5)
                }) {
                    picked = Some(("slice.set", json!({"slice": n, "offset": v})));
                }
                ui.end_row();
                ui.label(self.i18n.tr("slice-menu-normal"));
                ui.horizontal(|ui| {
                    for (j, axis) in ["x", "y", "z"].into_iter().enumerate() {
                        let name = self
                            .i18n
                            .tr_args("slice-menu-normal-part", &[("axis", axis.into())]);
                        if let Some(v) = spin(ui, c.normal[j], name, |d| {
                            d.range(-1.0..=1.0)
                                .speed(0.005)
                                .max_decimals(4)
                                .prefix(format!("{axis} "))
                        }) {
                            let mut normal = c.normal;
                            normal[j] = v;
                            if normal.iter().any(|x| x.abs() > 1e-9) {
                                picked = Some(("slice.set", json!({"slice": n, "normal": normal})));
                            }
                        }
                    }
                });
                ui.end_row();
                let name = self.i18n.tr("slice-menu-count");
                ui.label(&name);
                let most = murmel_engine::extract::MAX_SERIES as f64;
                if let Some(v) = spin(ui, f64::from(c.count), name, |d| {
                    d.range(1.0..=most).speed(0.1).max_decimals(0)
                }) {
                    picked = Some(("slice.set", json!({"slice": n, "count": v.round() as u32})));
                }
                ui.end_row();
                if c.count > 1 {
                    let name = self.i18n.tr("slice-menu-spacing");
                    ui.label(&name);
                    if let Some(v) = spin(ui, c.spacing, name, |d| {
                        d.range(size / 1000.0..=size)
                            .speed(size / 1000.0)
                            .max_decimals(5)
                    }) {
                        picked = Some(("slice.set", json!({"slice": n, "spacing": v})));
                    }
                    ui.end_row();
                }
            });
        picked
    }

    /// The label of slice `k` in the tree and the Properties heading.
    pub(crate) fn slice_label(&self, k: usize) -> String {
        let Some(c) = self.session.display.slices.get(k) else {
            return String::new();
        };
        let normal = self.normal_name(c.normal);
        if c.count > 1 {
            self.i18n.tr_args(
                "tree-slice-series",
                &[
                    ("n", (k + 1).into()),
                    ("normal", normal.into()),
                    ("count", c.count.into()),
                ],
            )
        } else {
            self.i18n.tr_args(
                "tree-slice-label",
                &[("n", (k + 1).into()), ("normal", normal.into())],
            )
        }
    }

    /// The label of surface values `k`: its patches.
    pub(crate) fn surface_label(&self, k: usize) -> String {
        let Some(sv) = self.session.display.surfaces.get(k) else {
            return String::new();
        };
        let patches = if sv.patches.is_empty() {
            self.i18n.tr("tree-surface-all")
        } else {
            sv.patches.join(", ")
        };
        self.i18n.tr_args(
            "tree-surface-label",
            &[("n", (k + 1).into()), ("patches", patches.into())],
        )
    }

    /// A row per surface values: the eye, the label (a click selects,
    /// a double-click fits), and a context menu with the patches to
    /// paint, the opacity, saving defaults and removing it.
    fn surface_rows(
        &self,
        ui: &mut Ui,
        look: &Look,
        p: &murmel_engine::theme::Palette,
    ) -> Option<(&'static str, Value)> {
        let m = self.session.mesh.as_ref()?;
        let d = &self.session.display;
        let secondary = color(p.text_secondary);
        let mut action = None;
        for (k, sv) in d.surfaces.iter().enumerate() {
            let item = Item::Surface(k as u32);
            let id = item.id(&m.mesh);
            let n = k + 1;
            let label = self.surface_label(k);
            tree_ui::row_with(ui, look, |ui, sel| {
                if self.eye(ui, sv.enabled, &label, p).clicked() {
                    action = Some(("surface.set", json!({"surface": n, "enabled": !sv.enabled})));
                }
                tree_ui::glyph(ui, look, Some(icon::PAINTBRUSH));
                let selected = d.is_selected(item);
                let text = if sv.enabled {
                    RichText::new(&label)
                } else {
                    RichText::new(&label).color(secondary)
                };
                let r = {
                    *sel = selected;
                    tree_ui::name(ui, text)
                };
                r.widget_info(|| WidgetInfo::selected(Role::Button, true, selected, label.clone()));
                let r = r.on_hover_text(self.i18n.tr("tree-surface-tip"));
                if r.clicked() {
                    action = Some(("select.item", json!({ "item": id })));
                }
                if r.double_clicked() {
                    action = Some(("view.fit", json!({ "item": id })));
                }
                r.context_menu(|ui| {
                    ui.label(RichText::new(self.i18n.tr("tree-surface-patches")).small());
                    let all = sv.patches.is_empty();
                    if ui.radio(all, self.i18n.tr("tree-surface-all")).clicked() && !all {
                        action = Some(("surface.set", json!({"surface": n, "patches": []})));
                    }
                    for patch in &m.mesh.patches {
                        let mut on = all || sv.patches.contains(&patch.name);
                        if ui.checkbox(&mut on, &patch.name).changed() {
                            let names: Vec<String> = m
                                .mesh
                                .patches
                                .iter()
                                .filter(|q| {
                                    if q.name == patch.name {
                                        on
                                    } else {
                                        all || sv.patches.contains(&q.name)
                                    }
                                })
                                .map(|q| q.name.clone())
                                .collect();
                            let names = if names.len() == m.mesh.patches.len() {
                                Vec::new()
                            } else {
                                names
                            };
                            if !names.is_empty() || on {
                                action =
                                    Some(("surface.set", json!({"surface": n, "patches": names})));
                            }
                        }
                    }
                    ui.separator();
                    if let Some(a) = self.opacity_row(ui, item) {
                        action = Some(a);
                    }
                    ui.separator();
                    if ui.button(self.i18n.tr("tree-fit")).clicked() {
                        action = Some(("view.fit", json!({ "item": id })));
                        ui.close();
                    }
                    if ui.button(self.i18n.tr("tree-surface-remove")).clicked() {
                        action = Some(("surface.clear", json!({ "surface": n })));
                        ui.close();
                    }
                });
            });
        }
        action
    }

    /// The label of datum surface `k`: its shape or the geometry it is
    /// on.
    pub(crate) fn datum_label(&self, k: usize) -> String {
        let (Some(x), Some(m)) = (self.session.display.datums.get(k), &self.session.mesh) else {
            return String::new();
        };
        let on = match x.added() {
            Some(a) => self.i18n.tr_args(
                "tree-datum-on",
                &[(
                    "geometry",
                    self.session
                        .display
                        .added
                        .get(a)
                        .map_or_else(|| Item::Geometry(a as u32).id(&m.mesh), |g| g.name())
                        .into(),
                )],
            ),
            None => self.i18n.tr(&format!("cutout-shape-{}", x.shape.key())),
        };
        self.i18n.tr_args(
            "tree-datum-label",
            &[("n", (k + 1).into()), ("shape", on.into())],
        )
    }

    /// A row per datum surface: the eye, the label (a click selects, a
    /// double-click fits), and a context menu with its shape or
    /// geometry, the opacity and removing it.
    fn datum_rows(
        &self,
        ui: &mut Ui,
        look: &Look,
        p: &murmel_engine::theme::Palette,
    ) -> Option<(&'static str, Value)> {
        use murmel_engine::cutout::Shape;
        let m = self.session.mesh.as_ref()?;
        let d = &self.session.display;
        let secondary = color(p.text_secondary);
        let mut action = None;
        for (k, x) in d.datums.iter().enumerate() {
            let item = Item::Datum(k as u32);
            let id = item.id(&m.mesh);
            let n = k + 1;
            let label = self.datum_label(k);
            tree_ui::row_with(ui, look, |ui, sel| {
                if self.eye(ui, x.enabled, &label, p).clicked() {
                    action = Some(("datum.set", json!({"datum": n, "enabled": !x.enabled})));
                }
                tree_ui::glyph(ui, look, Some(icon::SQUARE));
                let selected = d.is_selected(item);
                let text = if x.enabled {
                    RichText::new(&label)
                } else {
                    RichText::new(&label).color(secondary)
                };
                let r = {
                    *sel = selected;
                    tree_ui::name(ui, text)
                };
                r.widget_info(|| WidgetInfo::selected(Role::Button, true, selected, label.clone()));
                let r = r.on_hover_text(self.i18n.tr("tree-datum-tip"));
                if r.clicked() {
                    action = Some(("select.item", json!({ "item": id })));
                }
                if r.double_clicked() {
                    action = Some(("view.fit", json!({ "item": id })));
                }
                r.context_menu(|ui| {
                    for sh in Shape::ALL {
                        let text = self.i18n.tr(&format!("cutout-shape-{}", sh.key()));
                        let on = x.geometry.is_none() && x.shape == sh;
                        if ui.radio(on, text).clicked() {
                            action = Some(("datum.set", json!({"datum": n, "shape": sh})));
                            ui.close();
                        }
                    }
                    for (a, g) in d.added.iter().enumerate() {
                        let gid = format!("geometry:{}", a + 1);
                        let on = x.added() == Some(a);
                        let text = self
                            .i18n
                            .tr_args("tree-datum-on", &[("geometry", g.name().into())]);
                        if ui.radio(on, text).clicked() {
                            action = Some(("datum.set", json!({"datum": n, "geometry": gid})));
                            ui.close();
                        }
                    }
                    ui.separator();
                    if let Some(a) = self.opacity_row(ui, item) {
                        action = Some(a);
                    }
                    ui.separator();
                    if ui.button(self.i18n.tr("tree-fit")).clicked() {
                        action = Some(("view.fit", json!({ "item": id })));
                        ui.close();
                    }
                    if ui.button(self.i18n.tr("tree-datum-remove")).clicked() {
                        action = Some(("datum.clear", json!({ "datum": n })));
                        ui.close();
                    }
                });
            });
        }
        action
    }

    /// The row of the liquid of a two-phase result: the eye, its colour,
    /// the label (a click selects it, a double-click fits it), and a
    /// context menu with its colouring, the thin liquid, the opacity,
    /// saving defaults and removing it.
    fn liquid_row(
        &self,
        ui: &mut Ui,
        look: &Look,
        p: &murmel_engine::theme::Palette,
        ramp_ends: Option<(Rgb, Rgb)>,
    ) -> Option<(&'static str, Value)> {
        let d = &self.session.display;
        let l = d.liquid.as_ref()?;
        let item = Item::Liquid;
        let id = item.id(self.session.mesh_or_empty());
        let label = self.i18n.tr("tree-liquid");
        let secondary = color(p.text_secondary);
        let mut action = None;
        tree_ui::row_with(ui, look, |ui, sel| {
            if self.eye(ui, l.enabled, &label, p).clicked() {
                action = Some(("liquid.set", json!({"enabled": !l.enabled})));
            }
            tree_ui::glyph(ui, look, Some(icon::DROPLET));
            let (rect, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), Sense::hover());
            let none = self.session.tokens.mesh.field.none;
            let (a, b) = match l.color {
                IsoColor::Solid => {
                    let c = murmel_engine::extract::liquid_color(d, &self.session.tokens);
                    (c, c)
                }
                IsoColor::Field => ramp_ends.unwrap_or((none, none)),
            };
            let half = Rect::from_min_max(rect.min, rect.center_bottom());
            ui.painter().rect_filled(half, 0.0, color(a));
            let rest = Rect::from_min_max(rect.center_top(), rect.max);
            ui.painter().rect_filled(rest, 0.0, color(b));
            let selected = d.is_selected(item);
            *sel = selected;
            let text = if l.enabled {
                RichText::new(&label)
            } else {
                RichText::new(&label).color(secondary)
            };
            let r = tree_ui::name(ui, text);
            r.widget_info(|| WidgetInfo::selected(Role::Button, true, selected, label.clone()));
            let r = r.on_hover_text(self.i18n.tr("tree-liquid-tip"));
            if r.clicked() {
                action = Some(("select.item", json!({ "item": id })));
            }
            if r.double_clicked() {
                action = Some(("view.fit", json!({ "item": id })));
            }
            r.context_menu(|ui| {
                for c in IsoColor::ALL {
                    let text = self.i18n.tr(&format!("iso-color-{}", c.key()));
                    if ui.radio(l.color == c, text).clicked() {
                        action = Some(("liquid.set", json!({ "color": c.key() })));
                        ui.close();
                    }
                }
                if l.color == IsoColor::Solid
                    && ui.button(self.i18n.tr("tree-color-edit")).clicked()
                {
                    action = Some(("window.color", json!({"item": id, "label": label})));
                    ui.close();
                }
                ui.separator();
                let mut thin = l.thin;
                if ui
                    .checkbox(&mut thin, self.i18n.tr("tree-liquid-thin"))
                    .on_hover_text(self.i18n.tr("tree-liquid-thin-tip"))
                    .clicked()
                {
                    action = Some(("liquid.set", json!({ "thin": thin })));
                    ui.close();
                }
                ui.separator();
                if let Some(a) = self.opacity_row(ui, item) {
                    action = Some(a);
                }
                ui.separator();
                if let Some(a) = self.default_entries(ui, item, &[]) {
                    action = Some(a);
                }
                if let Some(a) = self.view_default_entries(ui, "liquid") {
                    action = Some(a);
                }
                if ui.button(self.i18n.tr("tree-liquid-remove")).clicked() {
                    action = Some(("liquid.clear", json!({})));
                    ui.close();
                }
            });
        });
        action
    }

    /// The label of the schlieren image: its look.
    pub(crate) fn schlieren_label(&self) -> String {
        let Some(x) = &self.session.display.schlieren else {
            return String::new();
        };
        let look = self
            .i18n
            .tr(&format!("schlieren-look-{}", x.image.look.key()));
        self.i18n
            .tr_args("tree-schlieren-label", &[("look", look.into())])
    }

    /// The schlieren image's row: the eye (its colouring on or off), the
    /// label (a click selects it), a context menu with its looks, the
    /// line of sight, the light from the view, the field it is made
    /// from, saving defaults and removing it; under it the line of sight,
    /// the sensitivity and, for the knife edge, its angle, and why the
    /// image along the line of sight cannot be made, if it cannot.
    fn schlieren_rows(
        &self,
        ui: &mut Ui,
        look: &Look,
        p: &murmel_engine::theme::Palette,
    ) -> Option<(&'static str, Value)> {
        use murmel_engine::schlieren::{Look as SLook, MAX_SENSITIVITY, MIN_SENSITIVITY};
        let m = self.session.mesh.as_ref()?;
        let d = &self.session.display;
        let x = d.schlieren.as_ref()?;
        let secondary = color(p.text_secondary);
        let item = Item::Schlieren;
        let id = item.id(&m.mesh);
        let shown = d.schlieren_shown();
        let label = self.schlieren_label();
        let mut action = None;
        tree_ui::row_with(ui, look, |ui, sel| {
            if self.eye(ui, shown, &label, p).clicked() {
                action = Some(("schlieren.set", json!({ "enabled": !shown })));
            }
            tree_ui::glyph(ui, look, Some(icon::SUN));
            let selected = d.is_selected(item);
            let text = if shown {
                RichText::new(&label)
            } else {
                RichText::new(&label).color(secondary)
            };
            let r = {
                *sel = selected;
                tree_ui::name(ui, text)
            };
            r.widget_info(|| WidgetInfo::selected(Role::Button, true, selected, label.clone()));
            let r = r.on_hover_text(self.i18n.tr("tree-schlieren-tip"));
            if r.clicked() {
                action = Some(("select.item", json!({ "item": id })));
            }
            r.context_menu(|ui| {
                for l in SLook::ALL {
                    let text = self.i18n.tr(&format!("schlieren-look-{}", l.key()));
                    if ui.radio(x.image.look == l, text).clicked() {
                        action = Some(("schlieren.set", json!({ "look": l.key() })));
                        ui.close();
                    }
                }
                ui.separator();
                let mut los = x.image.line_of_sight;
                if ui
                    .checkbox(&mut los, self.i18n.tr("tree-schlieren-sight"))
                    .on_hover_text(self.i18n.tr("tree-schlieren-sight-tip"))
                    .clicked()
                {
                    action = Some(("schlieren.set", json!({ "line_of_sight": los })));
                    ui.close();
                }
                if ui
                    .button(self.i18n.tr("cmd-schlieren-light-view"))
                    .on_hover_text(self.i18n.tr("tree-schlieren-light-tip"))
                    .clicked()
                {
                    action = Some(("schlieren.set", json!({ "light": "view" })));
                    ui.close();
                }
                ui.menu_button(self.i18n.tr("tree-schlieren-source"), |ui| {
                    let auto = x.image.source.is_none();
                    if ui
                        .radio(auto, self.i18n.tr("tree-schlieren-source-auto"))
                        .clicked()
                    {
                        action = Some(("schlieren.set", json!({ "source": null })));
                        ui.close();
                    }
                    for f in m.fields.fields() {
                        if f.components != 1
                            || f.location == murmel_mesh::Location::Boundary
                            || f.name == murmel_engine::schlieren::FIELD
                            || m.fields.maker(&f.name).is_some()
                        {
                            continue;
                        }
                        let on = x.image.source.as_deref() == Some(f.name.as_str());
                        if ui.radio(on, &f.name).clicked() {
                            action = Some(("schlieren.set", json!({ "source": f.name })));
                            ui.close();
                        }
                    }
                });
                ui.separator();
                if let Some(a) = self.default_entries(ui, item, &[]) {
                    action = Some(a);
                }
                if ui.button(self.i18n.tr("tree-schlieren-remove")).clicked() {
                    action = Some(("schlieren.clear", json!({})));
                    ui.close();
                }
            });
        });
        // The line of sight, the sensitivity, and the knife edge's angle,
        // under the row.
        ui.horizontal(|ui| {
            ui.add_space(24.0);
            let name = self.i18n.tr("tree-schlieren-sight");
            let mut los = x.image.line_of_sight;
            let r = ui
                .checkbox(&mut los, RichText::new(&name).small())
                .on_hover_text(self.i18n.tr("tree-schlieren-sight-tip"));
            r.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, los, name.clone()));
            r.context_menu(|ui| {
                if let Some(a) = self.default_entries(ui, item, &["line_of_sight"]) {
                    action = Some(a);
                }
            });
            if r.clicked() {
                action = Some(("schlieren.set", json!({ "line_of_sight": los })));
            }
        });
        if x.image.line_of_sight
            && shown
            && let Some(e) = self.session.sight_problem()
        {
            ui.horizontal(|ui| {
                ui.add_space(24.0);
                ui.label(
                    RichText::new(e.message())
                        .small()
                        .color(color(p.status_warn)),
                );
            });
        }
        ui.horizontal(|ui| {
            ui.add_space(24.0);
            let name = self.i18n.tr("tree-schlieren-sensitivity");
            ui.label(RichText::new(&name).small());
            // A drag is held in the window's memory and the image made
            // again once it ends, not at every step: a large mesh takes
            // a while.
            let held = egui::Id::unique("schlieren-sensitivity");
            let mut k = ui
                .data(|d| d.get_temp::<f64>(held))
                .unwrap_or(x.image.sensitivity);
            let speed = 0.02 * k.max(0.01);
            let r = ui
                .add(
                    egui::DragValue::new(&mut k)
                        .range(MIN_SENSITIVITY..=MAX_SENSITIVITY)
                        .speed(speed)
                        .max_decimals(3),
                )
                .on_hover_text(self.i18n.tr("tree-schlieren-sensitivity-tip"));
            r.widget_info(|| WidgetInfo::labeled(Role::SpinButton, true, name.clone()));
            r.context_menu(|ui| {
                if let Some(a) = self.default_entries(ui, item, &["sensitivity"]) {
                    action = Some(a);
                }
            });
            if let Some(k) = held_done(ui, &r, held, k)
                && k != x.image.sensitivity
            {
                action = Some(("schlieren.set", json!({ "sensitivity": k })));
            }
            if x.image.look == SLook::KnifeEdge {
                let name = self.i18n.tr("tree-schlieren-angle");
                ui.label(RichText::new(&name).small());
                let held = egui::Id::unique("schlieren-angle");
                let mut a = ui
                    .data(|d| d.get_temp::<f64>(held))
                    .unwrap_or(x.image.angle);
                let r = ui
                    .add(
                        egui::DragValue::new(&mut a)
                            .range(-360.0..=360.0)
                            .speed(1.0)
                            .suffix("°")
                            .max_decimals(1),
                    )
                    .on_hover_text(self.i18n.tr("tree-schlieren-angle-tip"));
                r.widget_info(|| WidgetInfo::labeled(Role::SpinButton, true, name.clone()));
                r.context_menu(|ui| {
                    if let Some(a) = self.default_entries(ui, item, &["angle"]) {
                        action = Some(a);
                    }
                });
                if let Some(a) = held_done(ui, &r, held, a)
                    && a != x.image.angle
                {
                    action = Some(("schlieren.set", json!({ "angle": a })));
                }
            }
        });
        action
    }

    /// The label of iso-surface `k`: its field and value.
    pub(crate) fn iso_label(&self, k: usize) -> String {
        let (Some(c), Some(m)) = (self.session.display.isos.get(k), &self.session.mesh) else {
            return String::new();
        };
        let f = m.fields.get(&c.field.name);
        let title = c.field.title(f.is_some_and(|f| f.is_vector()));
        let shown = self.shown(&c.field.name);
        let mut value = number(shown.to(c.value));
        if let Some(u) = &shown.unit {
            value = format!("{value} {u}");
        }
        self.i18n.tr_args(
            "tree-iso-label",
            &[
                ("n", (k + 1).into()),
                ("field", title.into()),
                ("value", value.into()),
            ],
        )
    }

    /// The label of the arrows: their field.
    pub(crate) fn arrows_label(&self) -> String {
        let Some(a) = &self.session.display.arrows else {
            return String::new();
        };
        self.i18n
            .tr_args("tree-arrows-label", &[("field", a.field.clone().into())])
    }

    /// An eye button that turns a row's item on or off.
    pub(crate) fn eye(
        &self,
        ui: &mut Ui,
        on: bool,
        label: &str,
        p: &murmel_engine::theme::Palette,
    ) -> egui::Response {
        let name = self.i18n.tr_args(
            if on { "tree-hide" } else { "tree-show" },
            &[("item", label.to_string().into())],
        );
        let b = ui
            .add(
                egui::Button::new(
                    RichText::new(if on { icon::EYE } else { icon::EYE_OFF })
                        .size(14.0)
                        .color(if on {
                            color(p.text_primary)
                        } else {
                            color(p.text_secondary)
                        }),
                )
                .frame(false)
                .min_size(egui::vec2(20.0, 20.0)),
            )
            .on_hover_text(&name);
        b.widget_info(|| WidgetInfo::labeled(Role::Button, true, name.clone()));
        b
    }

    /// The section: slices, then iso-surfaces, the add buttons and the
    /// mesh's look beside them.
    pub(crate) fn extract_section(
        &self,
        ui: &mut Ui,
        look: &Look,
        p: &murmel_engine::theme::Palette,
    ) -> Option<(&'static str, Value)> {
        let mesh = &self.session.mesh.as_ref()?.mesh;
        let has_fields = self
            .session
            .mesh
            .as_ref()
            .is_some_and(|m| !m.fields.is_empty());
        let has_vector = self.session.mesh.as_ref().is_some_and(|m| {
            m.fields
                .names()
                .iter()
                .any(|n| m.fields.get(n).is_some_and(|f| f.is_vector()))
        });
        let d = &self.session.display;
        let secondary = color(p.text_secondary);
        let mut action = None;
        let (mark, _) = tree_ui::Group::Results.colours(p);
        let title = self.i18n.tr("tree-extracts");
        let count = d.slices.len()
            + d.isos.len()
            + usize::from(d.arrows.is_some())
            + d.streams.len()
            + usize::from(d.parcels.is_some())
            + usize::from(d.devices.is_some() && d.device_data.is_some())
            + d.surfaces.len()
            + d.datums.len()
            + usize::from(d.liquid.is_some())
            + usize::from(d.gas.is_some())
            + usize::from(d.schlieren.is_some());
        let liquid_new =
            d.liquid.is_none()
                && self.session.mesh.as_ref().is_some_and(|m| {
                    murmel_engine::liquid::find_field(&m.mesh, &m.fields).is_some()
                });
        let schlieren_new = murmel_tools::commands::schlieren_new(&self.session);
        // The +: every add, the streamline seeds, and the spray's files.
        let adds = [
            (
                d.slices.len() < MAX_SLICES,
                "tree-slice-new",
                "cmd-slice-new",
                ("slice.set", json!({"new": true, "axis": "x"})),
            ),
            (
                has_fields && d.isos.len() < MAX_ISOS,
                "tree-iso-new",
                "tree-iso-new-tip",
                ("iso.set", json!({"new": true})),
            ),
            (
                has_fields && d.surfaces.len() < murmel_engine::surface_values::MAX_SURFACES,
                "tree-surface-new",
                "tree-surface-new-tip",
                ("surface.set", json!({"new": true})),
            ),
            (
                d.datums.len() < murmel_engine::datum::MAX_DATUMS,
                "tree-datum-new",
                "cmd-datum-new",
                ("datum.set", json!({"new": true})),
            ),
            (
                liquid_new,
                "tree-liquid-new",
                "tree-liquid-new-tip",
                ("liquid.set", json!({})),
            ),
            (
                has_fields && d.gas.is_none(),
                "tree-gas-new",
                "tree-gas-new-tip",
                ("window.gas", json!({})),
            ),
            (
                d.schlieren.is_none() && schlieren_new.is_some(),
                "tree-schlieren-new",
                "tree-schlieren-new-tip",
                ("schlieren.set", schlieren_new.unwrap_or_default()),
            ),
            (
                has_vector && d.arrows.is_none(),
                "tree-arrows-new",
                "tree-arrows-new-tip",
                ("arrows.set", json!({})),
            ),
        ];
        let mut added = None;
        let mut add = |ui: &mut Ui| {
            for (show, key, tip, call) in &adds {
                if *show
                    && ui
                        .button(self.i18n.tr(key))
                        .on_hover_text(self.i18n.tr(tip))
                        .clicked()
                {
                    added = Some(call.clone());
                    ui.close();
                }
            }
            if let Some(a) = self.stream_add(ui) {
                added = Some(a);
                ui.close();
            }
            ui.separator();
            if d.parcels.is_none() {
                let b = ui
                    .button(self.i18n.tr("cmd-parcels-open"))
                    .on_hover_text(self.i18n.tr("tree-parcels-open-tip"));
                if b.clicked() {
                    added = Some(("window.parcels_open", json!({})));
                    ui.close();
                }
            } else if d.devices.is_none() || d.device_data.is_none() {
                let b = ui
                    .button(self.i18n.tr("cmd-devices-open"))
                    .on_hover_text(self.i18n.tr("tree-devices-open-tip"));
                if b.clicked() {
                    added = Some(("window.devices_open", json!({})));
                    ui.close();
                }
            }
        };
        let plus = Plus::Menu {
            name: self
                .i18n
                .tr_args("tree-add-to", &[("section", title.clone().into())]),
            add: &mut add,
        };
        tree_ui::section(
            ui,
            look,
            "tree-extracts",
            &title,
            icon::LAYERS,
            mark,
            count,
            Some(plus),
            |ui| {
                let handle = self.handle_target().map(|(t, _)| t);
                // The colour bar's ends, for the swatch of an iso-surface
                // coloured by the field.
                let ramp_ends = match murmel_engine::Legend::of(&self.session).map(|l| l.body) {
                    Some(murmel_engine::legend::Body::Ramp(r)) => {
                        Some((r.sample(0.15), r.sample(0.85)))
                    }
                    _ => None,
                };
                for (k, c) in d.slices.iter().enumerate() {
                    let item = Item::Slice(k as u32);
                    let id = item.id(mesh);
                    let n = k + 1;
                    let label = self.slice_label(k);
                    let (_, picked) = tree_ui::menu_row(
                        ui,
                        look,
                        ("slice", k),
                        |ui, sel| {
                            if self.eye(ui, c.enabled, &label, p).clicked() {
                                action =
                                    Some(("slice.set", json!({"slice": n, "enabled": !c.enabled})));
                            }
                            // lying flat (normal along z) or standing
                            let flat = c.normal[2].abs() > 0.9;
                            tree_ui::glyph(
                                ui,
                                look,
                                Some(if flat { icon::SLICE_Z } else { icon::SLICE_X }),
                            );
                            let selected = d.is_selected(item);
                            let text = if c.enabled {
                                RichText::new(&label)
                            } else {
                                RichText::new(&label).color(secondary)
                            };
                            let r = {
                                *sel = selected;
                                tree_ui::name(ui, text)
                            };
                            // Said, and marked, when another plane could carry
                            // the handles.
                            let moved = handle == Some(crate::clip_handle::Target::Slice(k))
                                && !d.hide_handles
                                && (d.slices.len() > 1 || d.active_clips().next().is_some());
                            let row = if moved {
                                self.i18n
                                    .tr_args("tree-slice-current", &[("row", label.clone().into())])
                            } else {
                                label.clone()
                            };
                            r.widget_info(|| {
                                WidgetInfo::selected(Role::Button, true, selected, row.clone())
                            });
                            let r = r.on_hover_text(self.i18n.tr("tree-slice-tip"));
                            if r.clicked() {
                                action = Some(("select.item", json!({ "item": id })));
                            }
                            if r.double_clicked() {
                                action = Some(("view.fit", json!({ "item": id })));
                            }
                            let icon = ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                self.handle_icon(ui, item, c.enabled, &label, p)
                            });
                            if let Some(a) = icon.inner {
                                action = Some(a);
                            }
                        },
                        |ui| self.slice_menu(ui, k),
                    );
                    if let Some(a) = picked {
                        action = Some(a);
                    }
                }
                for (k, c) in d.isos.iter().enumerate() {
                    let item = Item::Iso(k as u32);
                    let id = item.id(mesh);
                    let n = k + 1;
                    let label = self.iso_label(k);
                    tree_ui::row_with(ui, look, |ui, sel| {
                        if self.eye(ui, c.enabled, &label, p).clicked() {
                            action = Some(("iso.set", json!({"iso": n, "enabled": !c.enabled})));
                        }
                        tree_ui::glyph(ui, look, Some(icon::WAVES));
                        // The swatch: its solid colour, or a ramp when it
                        // takes the field's colours.
                        let (rect, _) =
                            ui.allocate_exact_size(egui::vec2(10.0, 10.0), Sense::hover());
                        match c.color {
                            IsoColor::Solid => {
                                let rgb =
                                    murmel_engine::extract::iso_color(d, &self.session.tokens, k);
                                ui.painter().rect_filled(rect, 2.0, color(rgb));
                            }
                            IsoColor::Field => {
                                let (a, b) = ramp_ends.unwrap_or((
                                    self.session.tokens.mesh.field.none,
                                    self.session.tokens.mesh.field.none,
                                ));
                                let half = Rect::from_min_max(rect.min, rect.center_bottom());
                                ui.painter().rect_filled(half, 0.0, color(a));
                                let rest = Rect::from_min_max(rect.center_top(), rect.max);
                                ui.painter().rect_filled(rest, 0.0, color(b));
                            }
                        }
                        let selected = d.is_selected(item);
                        let text = if c.enabled {
                            RichText::new(&label)
                        } else {
                            RichText::new(&label).color(secondary)
                        };
                        let r = {
                            *sel = selected;
                            tree_ui::name(ui, text)
                        };
                        r.widget_info(|| {
                            WidgetInfo::selected(Role::Button, true, selected, label.clone())
                        });
                        let r = r.on_hover_text(self.i18n.tr("tree-iso-tip"));
                        if r.clicked() {
                            action = Some(("select.item", json!({ "item": id })));
                        }
                        if r.double_clicked() {
                            action = Some(("view.fit", json!({ "item": id })));
                        }
                        r.context_menu(|ui| {
                            for (key, call) in [
                                (
                                    "cmd-iso-solid",
                                    ("iso.set", json!({"iso": n, "color": "solid"})),
                                ),
                                (
                                    "cmd-iso-field",
                                    ("iso.set", json!({"iso": n, "color": "field"})),
                                ),
                            ] {
                                if ui.button(self.i18n.tr(key)).clicked() {
                                    action = Some(call);
                                    ui.close();
                                }
                            }
                            if c.color == IsoColor::Solid
                                && ui.button(self.i18n.tr("tree-color-edit")).clicked()
                            {
                                action =
                                    Some(("window.color", json!({"item": id, "label": label})));
                                ui.close();
                            }
                            ui.separator();
                            if let Some(a) = self.opacity_row(ui, item) {
                                action = Some(a);
                            }
                            ui.separator();
                            if let Some(a) = self.default_entries(ui, item, &[]) {
                                action = Some(a);
                            }
                            if ui.button(self.i18n.tr("tree-iso-remove")).clicked() {
                                action = Some(("iso.clear", json!({ "iso": n })));
                                ui.close();
                            }
                        });
                    });
                }
                if let Some(a) = &d.arrows {
                    let item = Item::Arrows;
                    let id = item.id(mesh);
                    let label = self.arrows_label();
                    let tokens = &self.session.tokens;
                    tree_ui::row_with(ui, look, |ui, sel| {
                        if self.eye(ui, a.enabled, &label, p).clicked() {
                            action = Some(("arrows.set", json!({"enabled": !a.enabled})));
                        }
                        tree_ui::glyph(ui, look, Some(icon::ARROW));
                        let (rect, _) =
                            ui.allocate_exact_size(egui::vec2(10.0, 10.0), Sense::hover());
                        // The own bar's ends (none when the mesh's legend
                        // already shows the same bar), else the mesh's.
                        let own = Legend::own_bars(&self.session)
                            .into_iter()
                            .find(|(o, _)| *o == Owner::Arrows)
                            .and_then(|(_, l)| match l.body {
                                Body::Ramp(r) => Some((r.sample(0.15), r.sample(0.85))),
                                Body::Categories(_) | Body::Hue => None,
                            });
                        let ramp = match a.color {
                            ArrowColor::Solid => None,
                            ArrowColor::Field => Some(ramp_ends),
                            ArrowColor::Magnitude => Some(own.or(ramp_ends)),
                        };
                        match ramp {
                            None => {
                                let rgb = d
                                    .item_color(mesh, tokens, item)
                                    .unwrap_or(tokens.mesh.field.arrow);
                                ui.painter().rect_filled(rect, 2.0, color(rgb));
                            }
                            Some(ends) => {
                                let none = tokens.mesh.field.none;
                                let (lo, hi) = ends.unwrap_or((none, none));
                                let half = Rect::from_min_max(rect.min, rect.center_bottom());
                                ui.painter().rect_filled(half, 0.0, color(lo));
                                let rest = Rect::from_min_max(rect.center_top(), rect.max);
                                ui.painter().rect_filled(rest, 0.0, color(hi));
                            }
                        }
                        let selected = d.is_selected(item);
                        let text = if a.enabled {
                            RichText::new(&label)
                        } else {
                            RichText::new(&label).color(secondary)
                        };
                        let r = {
                            *sel = selected;
                            tree_ui::name(ui, text)
                        };
                        r.widget_info(|| {
                            WidgetInfo::selected(Role::Button, true, selected, label.clone())
                        });
                        let r = r.on_hover_text(self.i18n.tr("tree-arrows-tip"));
                        if r.clicked() {
                            action = Some(("select.item", json!({ "item": id })));
                        }
                        r.context_menu(|ui| {
                            let mut surface = a.surface;
                            if ui
                                .checkbox(&mut surface, self.i18n.tr("prop-on_surface"))
                                .changed()
                            {
                                action = Some(("arrows.set", json!({ "surface": surface })));
                                ui.close();
                            }
                            let mut in_plane = a.in_plane;
                            if ui
                                .checkbox(&mut in_plane, self.i18n.tr("prop-in_plane"))
                                .changed()
                            {
                                action = Some(("arrows.set", json!({ "in_plane": in_plane })));
                                ui.close();
                            }
                            ui.separator();
                            ui.menu_button(self.i18n.tr("tree-arrows-length"), |ui| {
                                for l in Length::ALL {
                                    let text = self.i18n.tr(&format!("arrow-length-{}", l.key()));
                                    if ui.radio(a.length == l, text).clicked() {
                                        action = Some(("arrows.set", json!({ "length": l.key() })));
                                        ui.close();
                                    }
                                }
                            });
                            ui.menu_button(self.i18n.tr("tree-arrows-color"), |ui| {
                                for c in ArrowColor::ALL {
                                    let text = self.i18n.tr(&format!("iso-color-{}", c.key()));
                                    if ui.radio(a.color == c, text).clicked() {
                                        action = Some(("arrows.set", json!({ "color": c.key() })));
                                        ui.close();
                                    }
                                }
                            });
                            if a.color == ArrowColor::Solid
                                && ui.button(self.i18n.tr("tree-color-edit")).clicked()
                            {
                                action =
                                    Some(("window.color", json!({"item": id, "label": label})));
                                ui.close();
                            }
                            ui.separator();
                            if let Some(a) = self.opacity_row(ui, item) {
                                action = Some(a);
                            }
                            ui.separator();
                            if let Some(a) = self.default_entries(ui, item, &[]) {
                                action = Some(a);
                            }
                            if ui.button(self.i18n.tr("tree-arrows-remove")).clicked() {
                                action = Some(("arrows.clear", json!({})));
                                ui.close();
                            }
                        });
                    });
                    // How many and how long, under the row.
                    ui.horizontal(|ui| {
                        ui.add_space(24.0);
                        let name = self.i18n.tr("tree-arrows-density");
                        ui.label(RichText::new(&name).small());
                        let mut n = a.density;
                        let r = ui
                            .add(
                                egui::DragValue::new(&mut n)
                                    .range(MIN_DENSITY..=MAX_DENSITY)
                                    .speed(0.25),
                            )
                            .on_hover_text(self.i18n.tr("tree-arrows-density-tip"));
                        r.widget_info(|| WidgetInfo::labeled(Role::SpinButton, true, name.clone()));
                        r.context_menu(|ui| {
                            if let Some(a) = self.default_entries(ui, Item::Arrows, &["density"]) {
                                action = Some(a);
                            }
                        });
                        if n != a.density {
                            action = Some(("arrows.set", json!({ "density": n })));
                        }
                        let name = self.i18n.tr("tree-arrows-scale");
                        ui.label(RichText::new(&name).small());
                        let mut x = a.scale;
                        let r = ui
                            .add(
                                egui::DragValue::new(&mut x)
                                    .range(0.01..=MAX_SCALE)
                                    .speed(0.02)
                                    .max_decimals(2),
                            )
                            .on_hover_text(self.i18n.tr("tree-arrows-scale-tip"));
                        r.widget_info(|| WidgetInfo::labeled(Role::SpinButton, true, name.clone()));
                        r.context_menu(|ui| {
                            if let Some(a) = self.default_entries(ui, Item::Arrows, &["scale"]) {
                                action = Some(a);
                            }
                        });
                        if x != a.scale && x > 0.0 {
                            action = Some(("arrows.set", json!({ "scale": x })));
                        }
                    });
                    // Nothing to draw them on yet.
                    if a.enabled && !a.surface && !d.slices.iter().any(|x| x.enabled) {
                        ui.horizontal(|ui| {
                            ui.add_space(24.0);
                            ui.label(
                                RichText::new(self.i18n.tr("tree-arrows-nowhere"))
                                    .small()
                                    .color(secondary),
                            );
                        });
                    }
                }
                if let Some(a) = self.stream_rows(ui, look, p, ramp_ends) {
                    action = Some(a);
                }
                if let Some(a) = self.parcel_rows(ui, look, p) {
                    action = Some(a);
                }
                if let Some(a) = self.device_rows(ui, look, p) {
                    action = Some(a);
                }
                if let Some(a) = self.surface_rows(ui, look, p) {
                    action = Some(a);
                }
                if let Some(a) = self.datum_rows(ui, look, p) {
                    action = Some(a);
                }
                if let Some(a) = self.liquid_row(ui, look, p, ramp_ends) {
                    action = Some(a);
                }
                if let Some(a) = self.gas_row(ui, look, p) {
                    action = Some(a);
                }
                if let Some(a) = self.schlieren_rows(ui, look, p) {
                    action = Some(a);
                }
            },
        );
        if let Some(a) = added {
            action = Some(a);
        }
        action
    }

    /// The iso-surfaces of the field the bar shows: their marks beside
    /// the bar (the current one larger), and what a click on the bar at
    /// height `y` does: move the selected iso-surface of this field to
    /// the value there, else add one.
    pub(crate) fn iso_marks(&self, painter: &egui::Painter, bar: Rect, ramp: &Ramp) {
        let Some(shown) = self.session.field_values() else {
            return;
        };
        let d = &self.session.display;
        let current = self.selected_iso();
        for (k, c) in d.isos.iter().enumerate() {
            if !c.enabled || c.field != shown.choice || ramp.hi <= ramp.lo {
                continue;
            }
            let t = ramp.position(ramp.shown.to(c.value));
            if !(0.0..=1.0).contains(&t) {
                continue;
            }
            let y = bar.bottom() - t as f32 * bar.height();
            let big = current == Some(k);
            let s = if big { 6.0 } else { 4.5 };
            let x = bar.right() + 2.0;
            let rgb = murmel_engine::extract::iso_color(d, &self.session.tokens, k);
            let fill = color(rgb);
            let edge = color(self.session.tokens.mesh.field.line);
            painter.add(egui::Shape::convex_polygon(
                vec![
                    Pos2::new(x, y),
                    Pos2::new(x + s * 1.6, y - s),
                    Pos2::new(x + s * 1.6, y + s),
                ],
                fill,
                Stroke::new(1.0, edge),
            ));
        }
    }

    /// The iso-surface selected last, if any.
    fn selected_iso(&self) -> Option<usize> {
        let d = &self.session.display;
        d.selection.iter().rev().find_map(|&i| match i {
            Item::Iso(k) if (k as usize) < d.isos.len() => Some(k as usize),
            _ => None,
        })
    }

    /// The call a click on the colour bar makes at value `v`: move the
    /// selected iso-surface when it is of the field shown, else add one.
    pub(crate) fn iso_click(&self, v: f64) -> Option<(&'static str, Value)> {
        let shown = self.session.field_values()?;
        let d = &self.session.display;
        match self.selected_iso() {
            Some(k) if d.isos[k].field == shown.choice => Some((
                "iso.set",
                json!({"iso": k + 1, "value": v, "enabled": true}),
            )),
            _ if d.isos.len() < MAX_ISOS => Some((
                "iso.set",
                json!({
                    "new": true,
                    "field": shown.choice.name,
                    "component": shown.choice.component,
                    "value": v,
                }),
            )),
            _ => None,
        }
    }
}

/// The value of the file at height `y` of the bar, rounded to a tenth of
/// the ticks' step in the unit shown, so a click gives a short number.
pub(crate) fn bar_value(bar: Rect, ramp: &Ramp, y: f32) -> f64 {
    let t = ((bar.bottom() - y) / bar.height()).clamp(0.0, 1.0) as f64;
    let v = ramp.lo + t * (ramp.hi - ramp.lo);
    let step = match ramp.ticks.as_slice() {
        [a, b, ..] if b > a => (b - a) / 10.0,
        _ => (ramp.hi - ramp.lo) / 100.0,
    };
    ramp.shown.from(if step > 0.0 && step.is_finite() {
        ((v / step).round() * step).clamp(ramp.lo, ramp.hi)
    } else {
        v
    })
}

/// Hold `value` under `held` while its drag value changes, and give it
/// back once the edit is done: the drag ended, the field lost focus, or
/// a typed or arrow-key change landed.
fn held_done(ui: &Ui, r: &egui::Response, held: egui::Id, value: f64) -> Option<f64> {
    if r.changed() {
        ui.data_mut(|d| d.insert_temp(held, value));
    }
    let done =
        r.drag_stopped() || (r.changed() && !r.dragged() && !r.has_focus()) || r.lost_focus();
    if done {
        ui.data_mut(|d| d.remove_temp::<f64>(held))
    } else {
        None
    }
}

/// A number field named `name` for screen readers, starting at `now`;
/// `look` sets its range, speed and digits. The new value once changed.
pub(crate) fn spin(
    ui: &mut Ui,
    now: f64,
    name: String,
    look: impl FnOnce(egui::DragValue<'_>) -> egui::DragValue<'_>,
) -> Option<f64> {
    let mut v = now;
    let r = ui.add(look(egui::DragValue::new(&mut v)));
    r.widget_info(|| WidgetInfo::labeled(Role::SpinButton, true, name.clone()));
    r.changed().then_some(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A click on the bar gives the value at that height, rounded to a
    /// tenth of the ticks' step and kept in the range.
    #[test]
    fn bar_values_are_short() {
        let ramp = Ramp {
            stops: Vec::new(),
            lo: 0.0,
            hi: 10.0,
            ticks: vec![0.0, 2.0, 4.0, 6.0, 8.0, 10.0],
            unit: None,
            bands: None,
            contours: Vec::new(),
            threshold: None,
            shown: Default::default(),
        };
        let bar = Rect::from_min_size(Pos2::new(0.0, 0.0), egui::vec2(16.0, 100.0));
        assert_eq!(bar_value(bar, &ramp, 100.0), 0.0);
        assert_eq!(bar_value(bar, &ramp, 0.0), 10.0);
        assert!((bar_value(bar, &ramp, 66.0) - 3.4).abs() < 1e-9);
        assert_eq!(bar_value(bar, &ramp, -20.0), 10.0);
    }
}
