//! Flight paths from files and to them in the Flight path window
//! (docs/streamline-ride.md): the File menu, and, for a path just read,
//! what the file leaves open: the unit of a list of points and which
//! curve of a STEP file. Both read the file again (`route.load`).

use std::path::PathBuf;

use egui::Ui;
use murmel_engine::route::Route;
use murmel_mesh::units::Units;
use serde_json::{Value, json};

use crate::app::MurmelApp;
use crate::field::pick;
use crate::panels::number;

type Call = (&'static str, Value);

/// The file a path was read from.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Loaded {
    /// The path, from 0, and its points as read: one that was changed
    /// since is not read again over the changes.
    route: usize,
    points: usize,
    ends: [[f64; 3]; 2],
    path: PathBuf,
    unit: Option<Units>,
    /// Points in the file.
    read: u64,
    curve: usize,
    curves: Vec<f64>,
    step: bool,
}

impl Loaded {
    /// From the result of `route.load`.
    pub(crate) fn of(route: usize, result: &Value) -> Option<Loaded> {
        let f = &result["file"];
        let points: Vec<[f64; 3]> =
            serde_json::from_value(result["route"]["points"].clone()).ok()?;
        let path = PathBuf::from(f["path"].as_str()?);
        Some(Loaded {
            route,
            points: points.len(),
            ends: [*points.first()?, *points.last()?],
            unit: f["unit"].as_str().and_then(Units::of),
            read: f["points"].as_u64()?,
            curve: f["curve"].as_u64()? as usize,
            curves: serde_json::from_value(f["curves"].clone()).ok()?,
            step: murmel_engine::geometry::is_step(&path),
            path,
        })
    }

    /// Whether `r`, path `k`, is still what was read.
    fn is(&self, k: usize, r: &Route) -> bool {
        self.route == k
            && r.shape.is_none()
            && r.points.len() == self.points
            && r.points.first() == Some(&self.ends[0])
            && r.points.last() == Some(&self.ends[1])
    }
}

impl MurmelApp {
    /// Ask for the file of a path and read it into a path of its own, or
    /// into the one shown when it has no points.
    pub(crate) fn route_load_dialog(&mut self) {
        let picked = self
            .file_dialog(self.i18n.tr("cmd-route-load"))
            .add_filter(
                self.i18n.tr("route-file-filter"),
                &[
                    "csv", "CSV", "txt", "TXT", "dat", "DAT", "step", "STEP", "stp", "STP",
                ],
            )
            .pick_file();
        if let Some(path) = picked {
            self.load_route(&path);
        }
    }

    /// Read the path in the file at `path` and show it.
    pub(crate) fn load_route(&mut self, path: &std::path::Path) {
        let empty = self
            .route_shown()
            .filter(|k| self.session.display.routes[*k].points.is_empty());
        let mut input = json!({ "path": path });
        match empty {
            Some(k) => input["route"] = json!(k + 1),
            None => input["new"] = json!(true),
        }
        if self.call("route.load", input).is_some() {
            if !self.route.open {
                self.open_route();
                self.route.which = self.route.loaded.as_ref().map_or(0, |l| l.route);
            }
            self.route.step_back = true;
        }
    }

    /// Ask for a CSV file and write the path shown.
    pub(crate) fn route_save_dialog(&mut self) {
        let k = self
            .route_shown()
            .filter(|k| !self.session.display.routes[*k].points.is_empty());
        let Some(k) = k else {
            // Says that there is no path to write.
            self.call("route.save", json!({"path": ""}));
            return;
        };
        // A name as people type it, without what file names cannot have.
        let name: String = self
            .route_name(k)
            .chars()
            .map(|c| if "/\\:*?\"<>|".contains(c) { '-' } else { c })
            .collect();
        let picked = self
            .file_dialog(self.i18n.tr("cmd-route-save"))
            .add_filter("CSV", &["csv"])
            .set_file_name(format!("{name}.csv"))
            .save_file();
        if let Some(path) = picked {
            self.call("route.save", json!({"path": path, "route": k + 1}));
        }
    }

    /// The window's File menu.
    pub(crate) fn route_file_menu(&mut self, ui: &mut Ui, own: Option<&Route>) {
        let (mut load, mut save) = (false, false);
        let menu = ui.menu_button(self.i18n.tr("route-file"), |ui| {
            let b = ui.button(self.i18n.tr("route-load"));
            load = self.tip(b, "window.route_load").clicked();
            let some = own.is_some_and(|r| !r.points.is_empty());
            let b = ui.add_enabled(some, egui::Button::new(self.i18n.tr("route-save")));
            save = self.tip(b, "window.route_save").clicked();
            if load || save {
                ui.close();
            }
        });
        menu.response.on_hover_text(self.i18n.tr("route-file-tip"));
        if load {
            self.route_load_dialog();
        } else if save {
            self.route_save_dialog();
        }
    }

    /// For a path just read: its file, and the unit of its numbers or the
    /// curve taken, each to be changed.
    pub(crate) fn route_file_row(&self, ui: &mut Ui, own: Option<&Route>, calls: &mut Vec<Call>) {
        let (Some(k), Some(r), Some(l)) = (self.route_shown(), own, &self.route.loaded) else {
            return;
        };
        if !l.is(k, r) {
            return;
        }
        let again = |also: Value| {
            let mut input = json!({ "path": l.path, "route": k + 1 });
            if let (Some(o), Some(a)) = (input.as_object_mut(), also.as_object()) {
                o.extend(a.clone());
            }
            ("route.load", input)
        };
        let file = l.path.file_name().unwrap_or_default().to_string_lossy();
        ui.horizontal(|ui| {
            ui.label(
                self.i18n
                    .tr_args("route-file-of", &[("file", file.into_owned().into())]),
            )
            .on_hover_text(
                self.i18n
                    .tr_args("route-file-points", &[("n", (l.read as i64).into())]),
            );
            if !l.step {
                let name = self.i18n.tr("route-file-unit");
                let own = self.i18n.tr("route-file-unit-mesh");
                ui.label(&name);
                let now = l.unit.map_or(own.as_str(), |u| u.name());
                pick(ui, "route-file-unit", &name, now, |ui| {
                    for u in Units::ALL {
                        if ui.selectable_label(l.unit == Some(u), u.name()).clicked() {
                            calls.push(again(json!({ "unit": u.name() })));
                        }
                    }
                });
            } else if l.curves.len() > 1 {
                let unit = self.session.unit().name();
                let text = |n: usize| {
                    let long = l.curves.get(n - 1).copied().unwrap_or_default();
                    self.i18n.tr_args(
                        "route-file-curve-n",
                        &[
                            ("n", (n as i64).into()),
                            ("of", (l.curves.len() as i64).into()),
                            ("length", format!("{} {unit}", number(long)).into()),
                        ],
                    )
                };
                let name = self.i18n.tr("route-file-curve");
                ui.label(&name);
                pick(ui, "route-file-curve", &name, &text(l.curve), |ui| {
                    for n in 1..=l.curves.len().min(MOST_CURVES) {
                        if ui.selectable_label(n == l.curve, text(n)).clicked() {
                            calls.push(again(json!({ "curve": n })));
                        }
                    }
                });
            }
        });
    }
}

/// The most curves of a file the window offers, the longest first.
const MOST_CURVES: usize = 40;
