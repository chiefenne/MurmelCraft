//! The SPH particles panel: docked at the right edge, shown when a
//! particle file opens. What shows (fluid, walls, one body, a slab), its
//! colour, size, colour map and range. The colour bar's title opens the
//! same rows. Every change calls a tool (`particles.open`,
//! `particles.set`, `particles.clear`), and nothing here needs a mesh.

use egui::{RichText, Role, Ui, WidgetInfo};
use murmel_engine::defaults::Kind;
use murmel_engine::particles::{Cut, Form, MAX_SCALE, Show};
use serde_json::{Value, json};

use crate::app::MurmelApp;
use crate::style::color;

type Calls = Vec<(&'static str, Value)>;

fn set(x: Value) -> (&'static str, Value) {
    ("particles.set", x)
}

/// A number with its label; the new value when it changed.
fn number(ui: &mut Ui, label: &str, value: f64, speed: f64, unit: &str) -> Option<f64> {
    let mut x = value;
    ui.horizontal(|ui| {
        ui.label(label);
        let r = ui.add(egui::DragValue::new(&mut x).speed(speed).suffix(unit));
        r.widget_info(|| WidgetInfo::labeled(Role::SpinButton, true, label));
    });
    (x != value).then_some(x)
}

/// The axis of the plane `key` of `particles.set`.
fn axes(ui: &mut Ui, key: &str, normal: [f64; 3], calls: &mut Calls) {
    ui.horizontal(|ui| {
        for (k, axis) in ["x", "y", "z"].into_iter().enumerate() {
            let on = normal[k] == 1.0;
            if ui.selectable_label(on, axis).clicked() && !on {
                calls.push(set(json!({ key: { "axis": axis } })));
            }
        }
    });
}

impl MurmelApp {
    /// Ask for a particle file and show it.
    pub(crate) fn particles_open_dialog(&mut self) {
        let mut d = rfd::FileDialog::new()
            .set_title(self.i18n.tr("cmd-particles-open"))
            .add_filter(self.i18n.tr("open-filter-vtkhdf"), &["vtkhdf", "hdf", "h5"]);
        // FoehnCraft writes them to the sph folder beside the result.
        if let Some(dir) = self
            .session
            .mesh
            .as_ref()
            .and_then(|m| m.path.parent())
            .map(|p| p.join("sph"))
            .filter(|p| p.is_dir())
        {
            d = d.set_directory(dir);
        }
        if let Some(p) = d.pick_file() {
            self.call("particles.open", json!({ "path": p }));
        }
    }

    /// The docked panel.
    pub(crate) fn particles_panel(&mut self, ui: &mut Ui) {
        let secondary = color(self.palette(ui.ctx()).text_secondary);
        let mut calls = Calls::new();
        let (mut open, mut dialog) = (true, false);
        ui.horizontal(|ui| {
            ui.label(RichText::new(self.i18n.tr("particles-title")).strong());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .small_button(self.i18n.tr("particles-hide"))
                    .on_hover_text(self.i18n.tr("particles-hide-tip"))
                    .clicked()
                {
                    open = false;
                }
            });
        });
        ui.separator();
        egui::ScrollArea::vertical()
            .id_salt("particles-rows")
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    dialog = ui.button(self.i18n.tr("cmd-particles-open")).clicked();
                    if self.session.particles.is_some()
                        && ui.button(self.i18n.tr("cmd-particles-clear")).clicked()
                    {
                        calls.push(("particles.clear", json!({})));
                    }
                });
                if let Some(p) = &self.session.particles {
                    let file = p.view().path.file_name().unwrap_or_default();
                    ui.label(file.to_string_lossy());
                    let small = |ui: &mut Ui, text: String| {
                        ui.label(RichText::new(text).small().color(secondary));
                    };
                    if p.view().form == Form::Spheres {
                        small(
                            ui,
                            self.i18n.tr_args(
                                "particles-count",
                                &[
                                    ("drawn", p.drawn_count().into()),
                                    ("total", p.file.len().into()),
                                ],
                            ),
                        );
                    }
                    let key = if p.file.spacing_given {
                        "particles-spacing"
                    } else {
                        "particles-spacing-estimated"
                    };
                    let spacing = crate::panels::number(p.file.spacing);
                    small(ui, self.i18n.tr_args(key, &[("spacing", spacing.into())]));
                    let mut on = p.view().enabled;
                    if ui
                        .checkbox(&mut on, self.i18n.tr("particles-shown"))
                        .changed()
                    {
                        calls.push(set(json!({ "enabled": on })));
                    }
                    ui.separator();
                    self.particle_menu(ui, &mut calls);
                } else {
                    ui.label(self.i18n.tr("particles-none"));
                }
            });
        self.show_particles = open;
        for (tool, input) in calls {
            self.call(tool, input);
        }
        if dialog {
            self.particles_open_dialog();
        }
    }

    /// The settings of the particles, shared by the panel and the title
    /// of their colour bar.
    pub(crate) fn particle_menu(&self, ui: &mut Ui, calls: &mut Calls) {
        let Some(p) = &self.session.particles else {
            return;
        };
        let (v, f) = (p.view(), &p.file);
        ui.set_min_width(240.0);
        // Which particles.
        if f.kind.is_some() {
            ui.label(RichText::new(self.i18n.tr("particles-show")).small());
            ui.horizontal(|ui| {
                for s in Show::ALL {
                    let text = self.i18n.tr(&format!("particles-show-{}", s.key()));
                    if ui.selectable_label(v.show == s, text).clicked() && v.show != s {
                        calls.push(set(json!({ "show": s.key() })));
                    }
                }
            });
        }
        if f.fluids() > 1 {
            let label = self.i18n.tr("particles-fluid");
            let name = |n: Option<u32>| match n {
                Some(n) => self
                    .i18n
                    .tr_args("particles-fluid-n", &[("n", f64::from(n + 1).into())]),
                None => self.i18n.tr("particles-fluid-all"),
            };
            ui.horizontal(|ui| {
                ui.label(&label);
                let fluids = (0..f.fluids() as u32).map(Some);
                crate::field::pick(ui, "particles-fluid", &label, &name(v.fluid), |ui| {
                    for n in std::iter::once(None).chain(fluids) {
                        let on = v.fluid == n;
                        if ui.selectable_label(on, name(n)).clicked() && !on {
                            calls.push(set(json!({ "fluid": n })));
                        }
                    }
                });
            });
        }
        if let Some(bodies) = &f.body {
            let label = self.i18n.tr("particles-body");
            let mut on = v.body.is_some();
            if ui.checkbox(&mut on, &label).changed() {
                let first = bodies.first().copied().unwrap_or(0);
                calls.push(set(json!({ "body": on.then_some(first) })));
            }
            if let Some(b) = v.body
                && let Some(x) = number(ui, &label, f64::from(b), 0.05, "")
            {
                let x = x.round().clamp(0.0, f64::from(u32::MAX)) as u32;
                if x != b {
                    calls.push(set(json!({ "body": x })));
                }
            }
        }
        // Colour: solid, or a field (a vector by its magnitude or a
        // component).
        let label = self.i18n.tr("particles-color");
        ui.label(RichText::new(&label).small());
        let solid = self.i18n.tr("tree-stream-solid");
        let now = v.color.as_ref().map_or(solid.clone(), |c| c.name.clone());
        crate::field::pick(ui, "particles-color", &label, &now, |ui| {
            if ui.selectable_label(v.color.is_none(), &solid).clicked() && v.color.is_some() {
                calls.push(set(json!({ "color": "solid" })));
            }
            for c in &f.columns {
                let on = v.color.as_ref().is_some_and(|x| x.name == c.name);
                if ui.selectable_label(on, &c.name).clicked() && !on {
                    calls.push(set(json!({ "color": c.name })));
                }
            }
        });
        if let Some(choice) = &v.color
            && f.column(&choice.name).is_some_and(|c| c.components == 3)
        {
            let label = self.i18n.tr("particles-component");
            let name =
                |c: murmel_mesh::Component| self.i18n.tr(&format!("field-component-{}", c.name()));
            ui.label(RichText::new(&label).small());
            crate::field::pick(
                ui,
                "particles-component",
                &label,
                &name(choice.component),
                |ui| {
                    for c in murmel_mesh::Component::ALL {
                        let on = choice.component == c;
                        if ui.selectable_label(on, name(c)).clicked() && !on {
                            calls.push(set(json!({ "component": c.name() })));
                        }
                    }
                },
            );
        }
        let label = self.i18n.tr("particles-scale");
        if let Some(x) = number(ui, &label, v.scale, 0.02, "") {
            calls.push(set(json!({ "scale": x.clamp(0.01, MAX_SCALE) })));
        }
        // The fluid as spheres or as the liquid's surface.
        ui.separator();
        ui.label(RichText::new(self.i18n.tr("particles-form")).small());
        ui.horizontal(|ui| {
            for form in Form::ALL {
                let text = self.i18n.tr(&format!("particles-form-{}", form.key()));
                if ui.selectable_label(v.form == form, text).clicked() && v.form != form {
                    calls.push(set(json!({ "form": form.key() })));
                }
            }
        });
        if v.form == Form::Surface || v.section.is_some() {
            ui.horizontal(|ui| {
                ui.label(self.i18n.tr("particles-detail"));
                for d in [1u32, 2, 4] {
                    let text = self.i18n.tr(&format!("particles-detail-{d}"));
                    if ui.selectable_label(v.detail == d, text).clicked() && v.detail != d {
                        calls.push(set(json!({ "detail": d })));
                    }
                }
            });
        }
        if v.form == Form::Surface {
            let mut thin = v.thin;
            let text = self.i18n.tr("particles-thin");
            if ui.checkbox(&mut thin, text).changed() {
                calls.push(set(json!({ "thin": thin })));
            }
            self.material_entry_of(ui, "particles".into());
        }
        if let Some(l) = p.liquid() {
            let (facts, number) = (l.facts, crate::panels::number);
            let say =
                |key: &str, name: &str, x: String| self.i18n.tr_args(key, &[(name, x.into())]);
            let mut lines = vec![say("particles-liquid", "volume", number(facts.volume))];
            if let Some(n) = l.fluid.filter(|_| v.fluid.is_none()) {
                lines.push(say("particles-liquid-fluid", "n", (n + 1).to_string()));
            }
            if v.form == Form::Surface {
                lines.push(say("particles-liquid-drawn", "volume", number(facts.drawn)));
                let pieces = [("pieces", facts.pieces.into())];
                lines.push(self.i18n.tr_args("particles-liquid-pieces", &pieces));
                let percent = number((facts.thin * 1000.0).round() / 10.0);
                lines.push(say("particles-liquid-thin", "percent", percent));
            }
            if l.detail < v.detail {
                lines.push(self.i18n.tr("particles-liquid-coarser"));
            }
            for line in lines {
                ui.label(RichText::new(line).small());
            }
        }
        // The section: its axis, place and whether it cuts.
        let step = f.spacing * 0.25;
        let mut on = v.section.is_some();
        if ui
            .checkbox(&mut on, self.i18n.tr("particles-section"))
            .changed()
        {
            calls.push(set(if on {
                json!({ "section": {} })
            } else {
                json!({ "section": null })
            }));
        }
        if let Some(s) = v.section {
            axes(ui, "section", s.normal, calls);
            let label = self.i18n.tr("particles-section-at");
            if let Some(x) = number(ui, &label, s.at, step, " m") {
                calls.push(set(json!({ "section": { "at": x } })));
            }
            ui.horizontal(|ui| {
                ui.label(self.i18n.tr("particles-section-cut"));
                for cut in Cut::ALL {
                    let text = self
                        .i18n
                        .tr(&format!("particles-section-cut-{}", cut.key()));
                    if ui.selectable_label(s.cut == cut, text).clicked() && s.cut != cut {
                        calls.push(set(json!({ "section": { "cut": cut.key() } })));
                    }
                }
            });
        }
        // The slab: its axis, middle and thickness.
        ui.separator();
        let mut on = v.slab.is_some();
        if ui
            .checkbox(&mut on, self.i18n.tr("particles-slab"))
            .changed()
        {
            calls.push(set(if on {
                json!({ "slab": {} })
            } else {
                json!({ "slab": null })
            }));
        }
        if let Some(s) = v.slab {
            axes(ui, "slab", s.normal, calls);
            let label = self.i18n.tr("particles-slab-at");
            if let Some(x) = number(ui, &label, s.at, step, " m") {
                calls.push(set(json!({ "slab": { "at": x } })));
            }
            let label = self.i18n.tr("particles-slab-thickness");
            if let Some(x) = number(ui, &label, s.thickness, step, " m")
                && x > 0.0
            {
                calls.push(set(json!({ "slab": { "thickness": x } })));
            }
        }
        ui.separator();
        let save = json!({ "kind": Kind::Particles.key() });
        if let Some(c) = self.kind_all_default_entries(ui, Kind::Particles, save) {
            calls.push(c);
        }
        let Some(choice) = &v.color else { return };
        ui.separator();
        let unit = p.file.column(&choice.name).and_then(|c| c.unit);
        let shown = self.session.units.show(&choice.name, unit);
        self.unit_rows(ui, &shown, calls);
        // The colour map, its direction and the range.
        let label = self.i18n.tr("field-map");
        ui.label(RichText::new(&label).small());
        let current = match &v.map {
            Some(id) => self.i18n.tr(&format!("colormap-{id}")),
            None => self.i18n.tr("parcels-map-auto"),
        };
        ui.horizontal(|ui| {
            crate::field::pick(ui, "particles-map", &label, &current, |ui| {
                let auto = self.i18n.tr("parcels-map-auto");
                if ui.selectable_label(v.map.is_none(), auto).clicked() {
                    calls.push(set(json!({ "map": "auto" })));
                }
                for id in murmel_engine::colormap::ids() {
                    let on = v.map.as_deref() == Some(id);
                    let text = self.i18n.tr(&format!("colormap-{id}"));
                    if ui.selectable_label(on, text).clicked() && !on {
                        calls.push(set(json!({ "map": id })));
                    }
                }
            });
            let mut rev = v.reverse;
            if ui
                .checkbox(&mut rev, self.i18n.tr("field-reverse"))
                .changed()
            {
                calls.push(set(json!({ "reverse": rev })));
            }
        });
        let modes = ["field", "shown", "symmetric", "fixed"].map(|k| {
            let key = match k {
                "field" => "particles-range-file".to_string(),
                _ => format!("field-range-{k}"),
            };
            (k, self.i18n.tr(&key))
        });
        let now = p.color_range();
        crate::field::range_rows(ui, &self.i18n, v.range, &modes, now, &shown, &mut |x| {
            calls.push(set(x));
        });
    }
}
