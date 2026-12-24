//! The housing's rows of the Porous structure panel (plan "Porous
//! structures in a housing", stage 4): which surface the structure is in,
//! its ports with their use, the join at the wall, and where the
//! structure's cells start. Every change calls `porous.house`,
//! `porous.unhouse` or `porous.set`.

use egui::{RichText, Ui};
use murmel_engine::porous::Porous;
use murmel_engine::porous::mesh_porous::file::GeneratorSpec;
use murmel_engine::porous::mesh_porous::housing::{
    Across, HousingSpec, Kind, MAX_PORTS, Passage, PortSpec, Role,
};
use murmel_engine::porous::mesh_porous::wgsl::Shown;
use serde_json::{Value, json};

use crate::app::MurmelApp;
use crate::style::color;

type Calls = Vec<(&'static str, Value)>;

/// A number box named `label` for a length from 0 up; the new value once
/// it changed. With `rest` only when the drag has ended, for what takes
/// a moment to follow.
fn length(ui: &mut Ui, label: &str, name: &str, value: f64, most: f64, rest: bool) -> Option<f64> {
    let id = ui.scope_id().with(("porous-length", name));
    let held: Option<f64> = ui.data(|d| d.get_temp(id));
    let mut x = held.unwrap_or(value);
    ui.label(label);
    let r = ui.add(
        egui::DragValue::new(&mut x)
            .range(0.0..=most)
            .clamp_existing_to_range(false)
            .speed(most / 400.0)
            .max_decimals(3),
    );
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, name));
    if rest && r.dragged() {
        ui.data_mut(|d| d.insert_temp(id, x));
        return None;
    }
    if held.is_some() {
        ui.data_mut(|d| d.remove::<f64>(id));
    }
    (x != value).then_some(x)
}

/// Whether opening `at` is one of `ports`.
fn is_port(ports: &[PortSpec], at: [f64; 3], radius: f64) -> bool {
    ports.iter().any(|p| {
        let d: f64 = (0..3).map(|k| (p.at[k] - at[k]).powi(2)).sum();
        d.sqrt() < 0.1 * radius
    })
}

impl MurmelApp {
    /// Ask for the housing's file and put the structure into it.
    pub(crate) fn porous_house_dialog(&mut self) {
        if self.session.porous.is_none() {
            return;
        }
        let picked = rfd::FileDialog::new()
            .set_title(self.i18n.tr("cmd-porous-house-file"))
            .add_filter("STL, STEP", &["stl", "STL", "step", "stp", "STEP", "STP"])
            .pick_file();
        if let Some(path) = picked {
            self.porous_call("porous.house", json!({ "path": path }));
        }
    }

    pub(crate) fn porous_housing_rows(
        &self,
        ui: &mut Ui,
        s: &Porous,
        calls: &mut Calls,
        dialogs: &mut Vec<&'static str>,
    ) {
        let p = self.palette(ui.ctx()).clone();
        let secondary = color(p.text_secondary);
        ui.label(RichText::new(self.i18n.tr("porous-housing")).strong());
        let choose = |ui: &mut Ui, dialogs: &mut Vec<&'static str>| {
            if ui.button(self.i18n.tr("porous-house-file")).clicked() {
                dialogs.push("house");
            }
        };
        let Some(h) = &s.file.housing else {
            let open = murmel_tools::porous::surface_in_view(&self.session);
            ui.horizontal(|ui| {
                let tip = self.i18n.tr("porous-house-open-tip");
                let b = ui.add_enabled(
                    open.is_some(),
                    egui::Button::new(self.i18n.tr("porous-house-open")),
                );
                if b.on_hover_text(&tip).on_disabled_hover_text(&tip).clicked() {
                    calls.push(("porous.house", json!({})));
                }
                choose(ui, dialogs);
            });
            ui.label(
                RichText::new(self.i18n.tr("porous-housing-none"))
                    .small()
                    .color(secondary),
            );
            return;
        };
        let name = h.file.rsplit(['/', '\\']).next().unwrap_or(&h.file);
        ui.label(name).on_hover_text(&h.file);
        if let Some(e) = s.problem() {
            ui.label(RichText::new(e).small().color(color(p.status_error)));
        }
        ui.horizontal(|ui| {
            choose(ui, dialogs);
            if ui
                .button(self.i18n.tr("porous-unhouse"))
                .on_hover_text(self.i18n.tr("porous-unhouse-tip"))
                .clicked()
            {
                calls.push(("porous.unhouse", json!({})));
            }
        });
        let Some(shown) = &s.housing else {
            return;
        };
        self.choice(
            ui,
            "porous-show",
            &["structure", "solid"],
            if s.show == Shown::Fused {
                "solid"
            } else {
                "structure"
            },
            |v| calls.push(("porous.set", json!({"show": v}))),
        );
        self.porous_surface_rows(ui, h, shown.body.bounds(), calls);
        ui.separator();
        self.porous_port_rows(ui, s, h, calls);
        ui.separator();
        self.porous_join_rows(ui, s, calls);
    }

    /// `label` and one selectable name for each of `values`
    /// (`<label>-<value>`).
    fn choice(
        &self,
        ui: &mut Ui,
        label: &str,
        values: &[&str],
        now: &str,
        mut pick: impl FnMut(&str),
    ) {
        ui.horizontal(|ui| {
            ui.label(self.i18n.tr(label));
            for v in values {
                let r = ui
                    .selectable_label(now == *v, self.i18n.tr(&format!("{label}-{v}")))
                    .on_hover_text(self.i18n.tr(&format!("{label}-tip")));
                if r.clicked() && now != *v {
                    pick(v);
                }
            }
        });
    }

    /// What the housing's file is and its unit.
    fn porous_surface_rows(
        &self,
        ui: &mut Ui,
        h: &HousingSpec,
        (lo, hi): ([f64; 3], [f64; 3]),
        calls: &mut Calls,
    ) {
        self.choice(ui, "porous-kind", &["solid", "flow"], h.kind.name(), |v| {
            calls.push(("porous.set", json!({"housing_kind": v})))
        });
        if h.file.to_ascii_lowercase().ends_with(".stl") {
            self.choice(
                ui,
                "porous-stl-units",
                &["mm", "cm", "m", "in"],
                h.units.as_deref().unwrap_or("mm"),
                |v| calls.push(("porous.set", json!({"housing_units": v}))),
            );
        }
        let size = |k: usize| {
            format!("{:.4}", hi[k] - lo[k])
                .trim_end_matches('0')
                .trim_end_matches('.')
                .to_string()
        };
        ui.label(
            RichText::new(self.i18n.tr_args(
                "porous-housing-size",
                &[
                    ("x", size(0).into()),
                    ("y", size(1).into()),
                    ("z", size(2).into()),
                ],
            ))
            .small()
            .color(color(self.palette(ui.ctx()).text_secondary)),
        );
        if h.kind == Kind::Flow {
            let label = self.i18n.tr("porous-housing-wall");
            let most = 0.25 * (0..3).map(|k| hi[k] - lo[k]).fold(f64::INFINITY, f64::min);
            ui.horizontal(|ui| {
                if let Some(x) = length(ui, &label, &label, h.wall.unwrap_or(0.0), most, true) {
                    calls.push(("porous.set", json!({"housing_wall": x})));
                }
            });
        }
    }

    fn porous_port_rows(&self, ui: &mut Ui, s: &Porous, h: &HousingSpec, calls: &mut Calls) {
        ui.label(RichText::new(self.i18n.tr("porous-ports")).strong());
        for (k, q) in h.ports.iter().enumerate() {
            let set = |patch: Value| {
                let mut patch = patch;
                patch["name"] = json!(q.name);
                ("porous.set", json!({ "port": patch }))
            };
            let head = match q.role {
                Some(Role::Inlet) => format!("{} · {}", q.name, self.i18n.tr("porous-role-inlet")),
                Some(Role::Outlet) => {
                    format!("{} · {}", q.name, self.i18n.tr("porous-role-outlet"))
                }
                None => q.name.clone(),
            };
            egui::CollapsingHeader::new(head)
                .id_salt(("porous-port", k))
                .show(ui, |ui| {
                    ui.push_id(k, |ui| {
                        self.choice(
                            ui,
                            "porous-role",
                            &["inlet", "outlet"],
                            match q.role {
                                Some(Role::Inlet) => "inlet",
                                Some(Role::Outlet) => "outlet",
                                None => "",
                            },
                            |v| calls.push(set(json!({"role": v}))),
                        );
                        self.choice(
                            ui,
                            "porous-passage",
                            &["both", "a", "b"],
                            q.passage.name(),
                            |v| calls.push(set(json!({"passage": v}))),
                        );
                        let most = 4.0 * q.radius;
                        ui.horizontal(|ui| {
                            let label = self.i18n.tr("porous-clear");
                            let name = format!("{label}: {}", q.name);
                            let now = q.clear.unwrap_or(0.0);
                            if let Some(x) = length(ui, &label, &name, now, most, false) {
                                calls.push(set(json!({"clear": x})));
                            }
                            if q.passage != Passage::Both {
                                let label = self.i18n.tr("porous-seal");
                                let name = format!("{label}: {}", q.name);
                                let now = q.seal.unwrap_or(0.0);
                                let x = length(ui, &label, &name, now, most, false);
                                if let Some(x) = x.filter(|x| *x > 0.0) {
                                    calls.push(set(json!({"seal": x})));
                                }
                            }
                        });
                        if q.clear.is_some() {
                            self.choice(
                                ui,
                                "porous-across",
                                &["housing", "port"],
                                match q.across {
                                    Across::Housing => "housing",
                                    Across::Port => "port",
                                },
                                |v| calls.push(set(json!({"across": v}))),
                            );
                        }
                        if ui
                            .button(self.i18n.tr("porous-port-remove"))
                            .on_hover_text(self.i18n.tr("porous-port-remove-tip"))
                            .clicked()
                        {
                            let mut left = h.ports.clone();
                            left.remove(k);
                            calls.push(("porous.set", json!({ "ports": left })));
                        }
                    });
                });
        }
        // Openings of the surface that are no port yet.
        let free: Vec<_> = s
            .housing
            .iter()
            .flat_map(|x| x.openings.iter())
            .filter(|o| !is_port(&h.ports, o.at, o.radius))
            .take(MAX_PORTS)
            .collect();
        if free.is_empty() || h.ports.len() >= MAX_PORTS {
            return;
        }
        ui.menu_button(self.i18n.tr("porous-port-add"), |ui| {
            for o in free {
                let place = o.at.map(|x| format!("{x:.1}")).join(", ");
                let text = self.i18n.tr_args(
                    "porous-opening",
                    &[
                        ("at", place.into()),
                        ("radius", format!("{:.2}", o.radius).into()),
                    ],
                );
                if ui.button(text).clicked() {
                    let mut ports = json!(h.ports);
                    let name = (1..)
                        .map(|n| format!("port_{n}"))
                        .find(|n| h.ports.iter().all(|q| q.name != *n));
                    if let Some(list) = ports.as_array_mut() {
                        list.push(json!({
                            "name": name, "at": o.at, "out": o.out, "radius": o.radius,
                        }));
                    }
                    calls.push(("porous.set", json!({ "ports": ports })));
                    ui.close();
                }
            }
        })
        .response
        .on_hover_text(self.i18n.tr("porous-port-add-tip"));
    }

    fn porous_join_rows(&self, ui: &mut Ui, s: &Porous, calls: &mut Calls) {
        let Some(z) = s.file.zones.get(s.zone) else {
            return;
        };
        ui.horizontal(|ui| {
            ui.label(RichText::new(self.i18n.tr("porous-join")).strong());
            if ui
                .small_button(self.i18n.tr("porous-join-usual"))
                .on_hover_text(self.i18n.tr("porous-join-usual-tip"))
                .clicked()
            {
                calls.push(("porous.set", json!({"usual_join": true})));
            }
        });
        let j = z.join.clone().unwrap_or_default();
        // The smallest period bounds every length of the join.
        let period = s
            .generator()
            .map_or([None; 3], |g| g.period())
            .iter()
            .flatten()
            .fold(f64::INFINITY, |a, b| a.min(*b));
        let ramp = j.ramp.as_ref();
        let honeycomb = matches!(z.generator, GeneratorSpec::Honeycomb(_));
        egui::Grid::new("porous-join")
            .num_columns(2)
            .show(ui, |ui| {
                let mut row = |key: &str, field: &str, now: f64, most: f64| {
                    let label = self.i18n.tr(key);
                    if let Some(x) = length(ui, &label, &label, now, most, false) {
                        calls.push(("porous.set", json!({"join": {field: x}})));
                    }
                    ui.end_row();
                };
                row(
                    "porous-join-fillet",
                    "fillet",
                    j.fillet.unwrap_or(0.0),
                    0.5 * period,
                );
                row(
                    "porous-join-ramp",
                    "ramp",
                    ramp.map_or(0.0, |r| r.band),
                    4.0 * period,
                );
                if let Some(to) = ramp.and_then(|r| r.to) {
                    row("porous-join-ramp-to", "ramp_to", to, 0.45 * period);
                }
                if let Some(add) = ramp.and_then(|r| r.add) {
                    row("porous-join-ramp-add", "ramp_add", add, 0.45 * period);
                }
                row("porous-join-skin", "skin", j.skin.unwrap_or(0.0), period);
                if honeycomb {
                    row(
                        "porous-join-fill",
                        "fill_below",
                        j.fill_below.unwrap_or(0.0),
                        0.9,
                    );
                }
            });
        // Where the cells start and how they stand.
        ui.horizontal(|ui| {
            let label = self.i18n.tr("porous-origin");
            ui.label(&label)
                .on_hover_text(self.i18n.tr("porous-origin-tip"));
            let at = s.zone().map_or([0.0; 3], |z| z.frame.origin);
            let mut o = at;
            for (k, axis) in ["x", "y", "z"].into_iter().enumerate() {
                let name = format!("{label} {axis}");
                let r = ui.add(
                    egui::DragValue::new(&mut o[k])
                        .speed(period / 100.0)
                        .max_decimals(3)
                        .prefix(format!("{axis} ")),
                );
                r.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::SpinButton, true, name.clone())
                });
            }
            if o != at {
                calls.push(("porous.set", json!({ "origin": o })));
            }
        });
        ui.horizontal(|ui| {
            ui.label(self.i18n.tr("porous-along"))
                .on_hover_text(self.i18n.tr("porous-along-tip"));
            let now = s.zone().map_or([0.0, 0.0, 1.0], |z| z.frame.axes[2]);
            for (k, axis) in ["x", "y", "z"].into_iter().enumerate() {
                let mut to = [0.0; 3];
                to[k] = 1.0;
                let is = now[k].abs() > 0.999;
                if ui.selectable_label(is, axis).clicked() && !is {
                    calls.push(("porous.set", json!({ "along": to })));
                }
            }
        });
    }
}
