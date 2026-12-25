//! The Flow space step of Prepare for meshing (requirements FS-04 to
//! FS-07, the maintainer's cards of 2026-12-23): step 1 of a STEP file,
//! before Heal. It shows what the file holds and how finely its CAD faces
//! are cut into triangles: a preset (Coarse, Normal, Fine) or own values;
//! below are the openings of the flow space (`crate::openings`).
//! The cut runs on a thread, so the window keeps drawing; the change
//! itself is `step.set_resolution`, one undo step of the panel.

use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

use egui::{RichText, Role, Ui, WidgetInfo};
use murmel_engine::defaults::Kind;
use murmel_engine::prepare::{State, Status};
use murmel_mesh::step::{Preset, Resolution, StepBrep, StepFacts};
use murmel_mesh::{Mesh, MeshError};
use murmel_tools::Diagnostic;
use serde_json::json;

use crate::app::MurmelApp;
use crate::lines_step::format_size;
use crate::style::color;

/// How many names or reasons a line of the step lists before it counts
/// the rest.
const LISTED: usize = 4;

/// The step's own state: the boxes as typed, and the cut being made.
#[derive(Default)]
pub(crate) struct ResolutionUi {
    /// The resolution the boxes were filled from.
    filled_for: Option<Resolution>,
    /// Largest distance (mm), largest angle (degrees), longest edge (mm);
    /// empty: the preset's.
    boxes: [String; 3],
    cutting: Option<Cutting>,
}

/// The faces of the open STEP file being cut on a thread of their own.
struct Cutting {
    resolution: Resolution,
    brep: Arc<StepBrep>,
    handle: JoinHandle<Result<Mesh, MeshError>>,
}

/// The number typed in a box: `None` for an empty box, an error for one
/// that holds no positive number.
fn typed(text: &str) -> Result<Option<f64>, ()> {
    let t = text.trim().replace(',', ".");
    if t.is_empty() {
        return Ok(None);
    }
    match t.parse::<f64>() {
        Ok(x) if x.is_finite() && x > 0.0 => Ok(Some(x)),
        _ => Err(()),
    }
}

/// The resolution the boxes ask for on top of `preset`; `None` while one
/// of them holds no number.
fn asked(preset: Preset, boxes: &[String; 3]) -> Option<Resolution> {
    let [chord, angle, edge] = boxes.each_ref().map(|b| typed(b));
    let metres = |x: Option<f64>| x.map(|mm| mm / 1000.0);
    Some(Resolution {
        preset,
        chord: metres(chord.ok()?),
        angle_deg: angle.ok()?,
        max_edge: metres(edge.ok()?),
    })
}

impl MurmelApp {
    /// Cut the faces of the open STEP file at `resolution`, on a thread;
    /// [`MurmelApp::poll_cutting`] sets it once done. A newer request
    /// replaces an older one.
    pub(crate) fn cut_at(&mut self, resolution: Resolution) {
        let Some(m) = &self.session.mesh else { return };
        let Some(model) = &m.mesh.step else { return };
        if model.resolution == resolution {
            self.resolution.cutting = None;
            self.resolution.filled_for = None;
            return;
        }
        let mesh = m.mesh.clone();
        self.resolution.cutting = Some(Cutting {
            resolution,
            brep: model.brep.clone(),
            handle: std::thread::spawn(move || murmel_mesh::step::at_resolution(&mesh, resolution)),
        });
    }

    /// Set the resolution once its triangles are cut; keep the window
    /// drawing while they are.
    pub(crate) fn poll_cutting(&mut self, ctx: &egui::Context) {
        let Some(c) = &self.resolution.cutting else {
            return;
        };
        if !c.handle.is_finished() {
            ctx.request_repaint_after(Duration::from_millis(50));
            return;
        }
        let Some(c) = self.resolution.cutting.take() else {
            return;
        };
        // Another model opened meanwhile: the cut is for nothing.
        let same = self
            .session
            .step_model()
            .is_some_and(|m| Arc::ptr_eq(&m.brep, &c.brep));
        if !same {
            return;
        }
        match c.handle.join() {
            Ok(Err(e)) => {
                self.work_failed(crate::busy::work::CUTTING);
                self.set_error(Some(Diagnostic::new(e.code, e.message)));
            }
            done => {
                if let Ok(Ok(mesh)) = done {
                    self.session.recut = Some((c.resolution, c.brep, mesh));
                }
                self.call("step.set_resolution", json!(c.resolution));
                self.session.recut = None;
            }
        }
        self.resolution.filled_for = None;
        ctx.request_repaint();
    }

    /// Whether the faces are being cut at another resolution.
    pub(crate) fn cutting(&self) -> bool {
        self.resolution.cutting.is_some()
    }

    /// The step's body.
    pub(crate) fn flow_space_step(&mut self, ui: &mut Ui, st: &Status) {
        let p = self.palette(ui.ctx()).clone();
        let secondary = color(p.text_secondary);
        let small = |ui: &mut Ui, text: String, c| {
            ui.label(RichText::new(text).small().color(c));
        };
        small(ui, self.i18n.tr("flow-space-lead"), secondary);
        let Some(f) = &st.step_file else {
            return;
        };
        ui.add_space(6.0);
        egui::Grid::new("step-facts")
            .num_columns(2)
            .spacing([10.0, 3.0])
            .show(ui, |ui| {
                for (key, value) in self.step_rows(f) {
                    ui.label(RichText::new(self.i18n.tr(key)).small().color(secondary));
                    ui.add(egui::Label::new(RichText::new(value).small()).wrap());
                    ui.end_row();
                }
            });
        ui.add_space(8.0);
        self.resolution_controls(ui, f);
        ui.add_space(8.0);
        let line = if self.cutting() {
            self.i18n.tr("flow-space-cutting")
        } else {
            self.i18n.tr_args(
                "flow-space-triangles",
                &[
                    ("triangles", crate::i18n::count(f.triangles).into()),
                    ("distance", mm(f.largest_distance).into()),
                ],
            )
        };
        ui.label(line);
        for text in self.step_problems(f) {
            small(ui, text, color(p.status_warn));
        }
        if !f.notes.is_empty() {
            ui.add_space(4.0);
            egui::CollapsingHeader::new(
                RichText::new(self.i18n.tr("flow-space-notes"))
                    .small()
                    .color(secondary),
            )
            .id_salt("step-notes")
            .show(ui, |ui| {
                for n in &f.notes {
                    small(ui, n.clone(), secondary);
                }
            });
        }
        ui.add_space(8.0);
        self.openings_section(ui, st);
    }

    /// What the file holds, as rows of a name and a value.
    fn step_rows(&self, f: &StepFacts) -> Vec<(&'static str, String)> {
        let count = |n: usize| crate::i18n::count(n);
        let mut rows = Vec::new();
        if !f.system.is_empty() {
            rows.push(("flow-space-system", f.system.clone()));
        }
        rows.push((
            "flow-space-unit",
            self.i18n.tr_args(
                "flow-space-unit-value",
                &[("unit", f.unit.to_lowercase().into())],
            ),
        ));
        rows.push(("flow-space-bodies", count(f.bodies)));
        let kinds: Vec<String> = f
            .kinds
            .iter()
            .map(|(k, n)| {
                let key = format!("flow-space-kind-{k}");
                let name = if self.i18n.has(&key) {
                    self.i18n.tr(&key)
                } else {
                    k.clone()
                };
                format!("{} {name}", count(*n))
            })
            .collect();
        rows.push((
            "flow-space-faces",
            format!("{} ({})", count(f.faces), kinds.join(", ")),
        ));
        if !f.materials.is_empty() {
            let names: Vec<String> = f.materials.keys().cloned().collect();
            rows.push(("flow-space-materials", self.listed(&names)));
        }
        if !f.hidden.is_empty() {
            rows.push(("flow-space-hidden", self.listed(&f.hidden)));
        }
        rows
    }

    /// The first names of `all` and how many more there are.
    fn listed(&self, all: &[String]) -> String {
        let first = all[..all.len().min(LISTED)].join(", ");
        if all.len() <= LISTED {
            return first;
        }
        self.i18n.tr_args(
            "flow-space-more",
            &[
                ("first", first.into()),
                ("n", crate::i18n::count(all.len() - LISTED).into()),
            ],
        )
    }

    /// What is missing from the picture or coarser than asked.
    fn step_problems(&self, f: &StepFacts) -> Vec<String> {
        let mut out = Vec::new();
        if !f.skipped.is_empty() {
            out.push(self.i18n.tr_args(
                "flow-space-skipped",
                &[
                    ("n", crate::i18n::count(f.skipped.len()).into()),
                    ("what", self.listed(&f.skipped).into()),
                ],
            ));
        }
        if let Some(first) = f.refused.first() {
            out.push(self.i18n.tr_args(
                "flow-space-refused",
                &[
                    ("n", crate::i18n::count(f.refused.len()).into()),
                    ("body", first.body.clone().into()),
                    ("reason", first.reason.clone().into()),
                ],
            ));
        }
        if !f.coarser.is_empty() {
            out.push(self.i18n.tr_args(
                "flow-space-coarser",
                &[("n", crate::i18n::count(f.coarser.len()).into())],
            ));
        }
        out
    }

    /// The presets, the own values and the button that cuts at them.
    fn resolution_controls(&mut self, ui: &mut Ui, f: &StepFacts) {
        let p = self.palette(ui.ctx()).clone();
        let wanted = self
            .resolution
            .cutting
            .as_ref()
            .map_or(f.resolution, |c| c.resolution);
        if self.resolution.filled_for != Some(wanted) {
            self.resolution.filled_for = Some(wanted);
            let metres = |x: Option<f64>| x.map_or(String::new(), |m| format_size(1000.0 * m));
            self.resolution.boxes = [
                metres(wanted.chord),
                wanted.angle_deg.map_or(String::new(), format_size),
                metres(wanted.max_edge),
            ];
        }
        ui.label(self.i18n.tr("flow-space-resolution"));
        let mut cut = None;
        let mut save = None;
        ui.horizontal(|ui| {
            for preset in Preset::ALL {
                let label = self.i18n.tr(&format!("resolution-{}", preset.name()));
                let id = format!("step.set_resolution:{}", preset.name());
                let r = ui.selectable_label(wanted.preset == preset, &label);
                let r = self.tip(r, &id);
                if r.clicked() {
                    // a preset is a fresh start: own values go
                    cut = Some(preset.into());
                }
                r.context_menu(|ui| {
                    save = self.kind_default_entries(
                        ui,
                        Kind::Step,
                        "preset",
                        json!({"kind": Kind::Step.key(), "values": {"preset": preset}}),
                    );
                });
                if save.is_some() {
                    break;
                }
            }
        });
        // the presets do for most parts: the boxes are folded away until an
        // own value is set, so the openings fit below
        let own = wanted.chord.or(wanted.angle_deg).or(wanted.max_edge);
        let asked = egui::CollapsingHeader::new(
            RichText::new(self.i18n.tr("flow-space-own"))
                .small()
                .color(color(p.text_secondary)),
        )
        .id_salt("step-own")
        .default_open(own.is_some())
        .show(ui, |ui| self.own_values(ui, f, wanted))
        .body_returned
        .unwrap_or_default();
        if let Some((tool, input)) = save.or(asked.1) {
            self.call(tool, input);
        }
        if let Some(r) = cut.or(asked.0) {
            self.cut_at(r);
        }
    }

    /// The boxes of the own values and their button: the resolution to cut
    /// at and the default to save, if asked for.
    fn own_values(
        &mut self,
        ui: &mut Ui,
        f: &StepFacts,
        wanted: Resolution,
    ) -> (
        Option<Resolution>,
        Option<(&'static str, serde_json::Value)>,
    ) {
        let p = self.palette(ui.ctx()).clone();
        let (mut cut, mut save) = (None, None);
        let hints = [
            format_size(1000.0 * f.chord),
            format_size(f.angle_deg),
            f.max_edge
                .map_or(String::new(), |m| format_size(1000.0 * m)),
        ];
        let mut enter = false;
        let keys = ["flow-space-chord", "flow-space-angle", "flow-space-edge"];
        egui::Grid::new("step-own-values")
            .num_columns(2)
            .spacing([10.0, 4.0])
            .show(ui, |ui| {
                for (k, key) in keys.into_iter().enumerate() {
                    let label = self.i18n.tr(key);
                    let tip = self.i18n.tr(&format!("{key}-tip"));
                    ui.label(RichText::new(&label).small()).on_hover_text(tip);
                    let text = &mut self.resolution.boxes[k];
                    let good = typed(text).is_ok();
                    let mut edit = egui::TextEdit::singleline(text)
                        .desired_width(80.0)
                        .hint_text(&hints[k]);
                    if !good {
                        edit = edit.text_color(color(p.status_error));
                    }
                    let r = ui.add(edit);
                    r.widget_info(|| WidgetInfo::labeled(Role::TextInput, true, &label));
                    enter |= r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    let own = typed(&self.resolution.boxes[k]).ok().flatten();
                    if k == 1 {
                        r.context_menu(|ui| {
                            let v = own.unwrap_or(f.angle_deg);
                            save = self.kind_default_entries(
                                ui,
                                Kind::Step,
                                "angle_deg",
                                json!({"kind": Kind::Step.key(), "values": {"angle_deg": v}}),
                            );
                        });
                    }
                    ui.end_row();
                }
            });
        let own = asked(wanted.preset, &self.resolution.boxes);
        let ready = own.is_some_and(|r| r != wanted);
        let text = self.i18n.tr("flow-space-apply");
        let b = ui.add_enabled(ready, egui::Button::new(&text));
        let b = self.tip(b, "step.set_resolution");
        if (b.clicked() || enter) && ready {
            cut = own;
        }
        (cut, save)
    }

    /// The Check step's row of this step; none without a STEP file.
    pub(crate) fn flow_space_row(&self, st: &Status) -> Option<(State, String, String)> {
        let f = st.step_file.as_ref()?;
        let missing = f.refused.len() + f.skipped.len();
        let line = if missing > 0 {
            self.i18n.tr_args(
                "flow-space-check-missing",
                &[("n", crate::i18n::count(missing).into())],
            )
        } else {
            self.i18n.tr_args(
                "flow-space-check-done",
                &[
                    ("faces", crate::i18n::count(f.faces).into()),
                    ("triangles", crate::i18n::count(f.triangles).into()),
                ],
            )
        };
        Some((
            st.state(murmel_engine::prepare::Step::FlowSpace),
            self.i18n.tr("prepare-step-flow_space"),
            line,
        ))
    }
}

/// A length of the model (metres) in millimetres.
fn mm(x: f64) -> String {
    format_size(1000.0 * x)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: the boxes are millimetres and degrees, a comma is a
    /// decimal point, an empty box leaves the preset's value, and a box
    /// without a positive number asks for nothing. Breaks when a typed
    /// millimetre reaches the tool as a metre.
    #[test]
    fn the_boxes_give_metres_and_degrees() {
        let boxes = |a: &str, b: &str, c: &str| [a.into(), b.into(), c.into()];
        let r = asked(Preset::Fine, &boxes("0,05", "", " 2 ")).unwrap();
        assert_eq!(r.preset, Preset::Fine);
        assert_eq!(r.chord, Some(0.05 / 1000.0));
        assert_eq!((r.angle_deg, r.max_edge), (None, Some(0.002)));
        for bad in ["x", "0", "-1", "inf"] {
            assert_eq!(asked(Preset::Normal, &boxes(bad, "", "")), None, "{bad}");
        }
    }
}
