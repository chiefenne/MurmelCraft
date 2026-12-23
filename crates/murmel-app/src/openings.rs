//! The openings of a CAD part in the Flow space step of Prepare for
//! meshing (requirements FS-09 to FS-14, FS-18, the maintainer's cards of
//! 2026-12-23): Auto proposes, a click on an edge or an end face marks one
//! more, each opening has a name, a role and a straight duct if wanted, a
//! hole left open is shown with what to do about it, and one button makes
//! the space the fluid fills the model. The choices go to a readable file
//! beside the STEP file. Every change is a `flow.*` tool.

use std::path::PathBuf;

use egui::{Align2, Color32, FontId, Pos2, Rect, RichText, Role, Sense, Stroke, Ui, WidgetInfo};
use murmel_engine::flow_space::{
    At, EDGE_REACH_PX, FlowFacts, FoundFacts, OpeningFacts, PickedFacts, RimFacts,
};
use murmel_engine::prepare::{State, Status, Step};
use murmel_engine::{Camera, ColorBy};
use murmel_mesh::flow_space::{Rank, Role as FlowRole};
use serde_json::{Value, json};

use crate::app::MurmelApp;
use crate::lines_step::format_size;
use crate::style::color;

/// How many other holes the step lists before it counts the rest.
const HOLES_LISTED: usize = 12;

/// What a click in the viewport does while a pick mode of the step is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FlowPick {
    /// Mark the opening under the pointer.
    Opening,
    /// Say that the fluid touches the CAD face under the pointer.
    Inside,
}

type Triangle = [[f64; 3]; 3];
type Segment = [[f64; 3]; 2];

/// What the pointer is on in a pick mode.
struct Hover {
    /// The pointer, the camera and the state it was asked for.
    key: String,
    /// The CAD edge it is on: moving along it asks nothing again.
    edge: Option<usize>,
    opening: Result<PickedFacts, String>,
    /// The CAD face, in the Inside mode.
    face: Vec<Triangle>,
    border: Vec<Segment>,
}

/// The step's own state of the openings.
#[derive(Default)]
pub(crate) struct OpeningsUi {
    pub(crate) pick: Option<FlowPick>,
    hover: Option<Hover>,
    /// CAD edges taken one by one with Shift, until they close round an
    /// opening.
    pub(crate) edges: Vec<usize>,
    /// The solid part chosen in a file with several.
    part: Option<String>,
    /// The name and duct boxes as typed, and the state they were filled
    /// from.
    boxes: Option<(u64, Vec<[String; 2]>)>,
    /// The rim of the row under the pointer, drawn thicker.
    lit: Option<Vec<usize>>,
    /// Every hole of the part, for the state it was looked for.
    found: Option<(String, Result<Vec<FoundFacts>, String>)>,
    /// The CAD faces the leak runs over, for the state they are of.
    path: Option<(u64, Vec<Triangle>)>,
}

/// What a control of the step asks for.
enum Act {
    Call(&'static str, Value),
    Pick(Option<FlowPick>),
    Save,
}

fn role_key(role: FlowRole) -> &'static str {
    match role {
        FlowRole::Wall => "flow-role-wall",
        FlowRole::Inlet => "role-inlet",
        FlowRole::Outlet => "role-outlet",
        FlowRole::Symmetry => "role-symmetry",
    }
}

/// Millimetres as the boxes show them.
fn mm(metres: f64) -> String {
    format_size(1000.0 * metres)
}

/// The length typed in a duct box, in metres: 0 for an empty box, `None`
/// for one that holds no length.
fn duct(text: &str) -> Option<f64> {
    let t = text.trim().replace(',', ".");
    if t.is_empty() {
        return Some(0.0);
    }
    let x = t.parse::<f64>().ok()?;
    (x.is_finite() && x >= 0.0).then_some(x / 1000.0)
}

/// A volume in litres with four digits.
fn litres(cubic_metres: f64) -> String {
    let l = 1000.0 * cubic_metres;
    let digits = (3 - l.abs().max(1e-12).log10().floor() as i32).clamp(0, 9) as usize;
    format!("{l:.digits$}")
}

impl MurmelApp {
    /// Whether the panel shows the Flow space step of a CAD model.
    fn flow_step_open(&self) -> bool {
        self.show_prepare
            && self.prepare_step == Step::FlowSpace
            && self.session.step_model().is_some()
    }

    /// The pick mode of the step, while it is open.
    pub(crate) fn flow_picking(&self) -> Option<FlowPick> {
        self.openings.pick.filter(|_| self.flow_step_open())
    }

    /// The state of the model and its marks: what is kept with it is of
    /// this state.
    fn flow_state(&self) -> u64 {
        self.session.patches.as_ref().map_or(0, |e| e.state())
    }

    /// Start a pick mode of the step, or stop it when it is on. Openings
    /// are marked on the part, so it shows again when its flow space did.
    pub(crate) fn toggle_flow_pick(&mut self, what: FlowPick) {
        if self.session.step_model().is_none() {
            return;
        }
        let on = self.flow_picking() != Some(what);
        self.open_prepare(Step::FlowSpace);
        self.stop_flow_pick();
        if !on {
            return;
        }
        if self.session.flow_used() {
            self.call("flow.use", json!({"on": false}));
        }
        self.measuring = None;
        self.snap_hover = None;
        self.arm_zoom_box(false);
        self.openings.pick = Some(what);
    }

    /// Stop the pick mode; the CAD edges chosen so far are let go.
    pub(crate) fn stop_flow_pick(&mut self) {
        self.openings.pick = None;
        self.openings.hover = None;
        self.openings.edges.clear();
    }

    /// The status bar's hint in a pick mode of the step.
    pub(crate) fn flow_hint(&self) -> Option<String> {
        Some(match self.flow_picking()? {
            FlowPick::Inside => self.i18n.tr("flow-hint-inside"),
            FlowPick::Opening if self.openings.edges.is_empty() => {
                self.i18n.tr("flow-hint-opening")
            }
            FlowPick::Opening => self.i18n.tr_args(
                "flow-hint-edges",
                &[("n", crate::i18n::count(self.openings.edges.len()).into())],
            ),
        })
    }

    /// The part `flow.propose` and the list of holes work on.
    fn flow_part_name(&self, f: &FlowFacts) -> Option<String> {
        self.openings
            .part
            .clone()
            .filter(|p| f.parts.contains(p))
            .or_else(|| f.part.clone())
    }

    /// Auto of the step: mark the likely openings of the part chosen.
    pub(crate) fn flow_auto(&mut self, st: &Status) {
        let part = st.flow.as_ref().and_then(|f| self.flow_part_name(f));
        self.stop_flow_pick();
        self.call(
            "flow.propose",
            part.map_or_else(|| json!({}), |p| json!({"part": p})),
        );
    }

    // ---- the panel --------------------------------------------------------------

    /// The openings, what they make, and what to do with it.
    pub(crate) fn openings_section(&mut self, ui: &mut Ui, st: &Status) {
        let p = self.palette(ui.ctx()).clone();
        let secondary = color(p.text_secondary);
        let Some(f) = st.flow.clone() else { return };
        self.openings.lit = None;
        ui.separator();
        ui.add_space(4.0);
        ui.label(RichText::new(self.i18n.tr("flow-openings")).color(color(p.text_primary)));
        let small = |ui: &mut Ui, text: String, c: Color32| {
            ui.add(egui::Label::new(RichText::new(text).small().color(c)).wrap());
        };
        if f.parts.is_empty() {
            small(ui, self.i18n.tr("flow-no-solid"), secondary);
            return;
        }
        // said until the first one is marked: the list needs the room
        if f.openings.is_empty() {
            small(ui, self.i18n.tr("flow-lead"), secondary);
            ui.add_space(4.0);
        }
        let mut acts = Vec::new();
        self.part_choice(ui, &f);
        self.pick_buttons(ui, &f, &mut acts);
        ui.add_space(4.0);
        self.opening_rows(ui, &f, &mut acts);
        if !f.openings.is_empty() {
            self.space_made(ui, &f, &mut acts);
        }
        self.other_holes(ui, &f, &mut acts);
        if !f.openings.is_empty() {
            ui.add_space(6.0);
            self.use_and_save(ui, &f, &mut acts);
        }
        for a in acts {
            match a {
                Act::Call(tool, input) => {
                    self.call(tool, input);
                }
                Act::Pick(None) => self.stop_flow_pick(),
                Act::Pick(Some(what)) => self.toggle_flow_pick(what),
                Act::Save => self.flow_save(),
            }
        }
    }

    /// Which solid of the file, when it has several.
    fn part_choice(&mut self, ui: &mut Ui, f: &FlowFacts) {
        if f.parts.len() < 2 {
            return;
        }
        let label = self.i18n.tr("flow-part");
        let now = self.flow_part_name(f);
        let shown = now
            .clone()
            .unwrap_or_else(|| self.i18n.tr("flow-part-none"));
        let mut chosen = now.clone();
        ui.horizontal(|ui| {
            ui.label(RichText::new(&label).small());
            let combo = egui::ComboBox::from_id_salt("flow-part")
                .width(ui.available_width() - 8.0)
                .selected_text(shown)
                .show_ui(ui, |ui| {
                    for part in &f.parts {
                        ui.selectable_value(&mut chosen, Some(part.clone()), part);
                    }
                });
            crate::focus::set_name(ui, combo.response.id, &label);
        });
        if chosen != now {
            self.openings.part = chosen;
            self.openings.found = None;
        }
    }

    fn pick_buttons(&mut self, ui: &mut Ui, f: &FlowFacts, acts: &mut Vec<Act>) {
        let on = self.flow_picking();
        ui.horizontal(|ui| {
            let mut button = |what: FlowPick, id: &str, key: &str| {
                let text = self.i18n.tr(key);
                let r = ui.add(egui::Button::selectable(on == Some(what), &text));
                r.widget_info(|| {
                    WidgetInfo::selected(Role::Button, true, on == Some(what), text.clone())
                });
                if self.tip(r, id).clicked() {
                    acts.push(Act::Pick(Some(what)));
                }
            };
            button(FlowPick::Opening, "window.flow_mark", "flow-mark");
            // naming a wall only matters where the openings leave a choice
            if !f.inside.is_empty() || f.spaces.len() > 1 || f.problem.is_some() {
                button(FlowPick::Inside, "window.flow_inside", "flow-inside");
            }
        });
    }

    /// One block per opening: name and role, size and duct, Remove.
    fn opening_rows(&mut self, ui: &mut Ui, f: &FlowFacts, acts: &mut Vec<Act>) {
        let p = self.palette(ui.ctx()).clone();
        let secondary = color(p.text_secondary);
        let state = self.flow_state();
        let fresh = matches!(&self.openings.boxes, Some((s, b)) if *s == state && b.len() == f.openings.len());
        if !fresh {
            let boxes = (f.openings.iter())
                .map(|o| {
                    let length = if o.extend > 0.0 {
                        mm(o.extend)
                    } else {
                        String::new()
                    };
                    [o.name.clone(), length]
                })
                .collect();
            self.openings.boxes = Some((state, boxes));
        }
        for (k, o) in f.openings.iter().enumerate() {
            let block = ui.scope(|ui| self.opening_row(ui, k, o, secondary, acts));
            if ui.rect_contains_pointer(block.response.rect) {
                self.openings.lit = Some(o.rim.edges.clone());
            }
            ui.add_space(4.0);
        }
    }

    fn opening_row(
        &mut self,
        ui: &mut Ui,
        k: usize,
        o: &OpeningFacts,
        secondary: Color32,
        acts: &mut Vec<Act>,
    ) {
        let p = self.palette(ui.ctx()).clone();
        let dot = self.flow_color(o);
        let Some([mut name, mut length]) =
            (self.openings.boxes.as_ref()).and_then(|(_, b)| b.get(k).cloned())
        else {
            return;
        };
        let edit = |change: Value| {
            let mut input = json!({"opening": o.name});
            if let (Some(i), Value::Object(c)) = (input.as_object_mut(), change) {
                i.extend(c);
            }
            Act::Call("flow.edit", input)
        };
        let of = |key: &str| {
            let name = o.name.clone().into();
            self.i18n.tr_args(key, &[("name", name)])
        };
        let entered = |ui: &Ui, r: &egui::Response| {
            r.lost_focus() && !ui.input(|i| i.key_pressed(egui::Key::Escape))
        };
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(egui::vec2(10.0, 16.0), Sense::hover());
            ui.painter().circle_filled(r.center(), 5.0, dot);
            let label = of("flow-name");
            let good = murmel_engine::patches::check_name(&name).is_ok();
            let mut line = egui::TextEdit::singleline(&mut name).desired_width(110.0);
            if !good {
                line = line.text_color(color(p.status_error));
            }
            let r = ui.add(line);
            r.widget_info(|| WidgetInfo::labeled(Role::TextInput, true, &label));
            if entered(ui, &r) && good && name != o.name {
                acts.push(edit(json!({"name": name})));
            }
            let label = of("flow-role");
            let mut role = o.role;
            let combo = egui::ComboBox::from_id_salt(("flow-role", k))
                .width(84.0)
                .selected_text(self.i18n.tr(role_key(role)))
                .show_ui(ui, |ui| {
                    for r in FlowRole::ALL {
                        ui.selectable_value(&mut role, r, self.i18n.tr(role_key(r)));
                    }
                });
            crate::focus::set_name(ui, combo.response.id, &label);
            if role != o.role {
                acts.push(edit(json!({"role": role})));
            }
            let text = of("flow-remove");
            let b = ui.small_button("×");
            b.widget_info(|| WidgetInfo::labeled(Role::Button, true, &text));
            if self.tip_as(b, "flow.remove", Some(text), None).clicked() {
                acts.push(Act::Call("flow.remove", json!({"openings": [o.name]})));
            }
        });
        ui.horizontal(|ui| {
            ui.add_space(18.0);
            let size = self
                .i18n
                .tr_args("flow-diameter", &[("d", mm(o.rim.diameter).into())]);
            let r = ui.label(RichText::new(size).small().color(secondary));
            if !o.note.is_empty() {
                r.on_hover_text(&o.note);
            }
            ui.label(
                RichText::new(self.i18n.tr("flow-duct"))
                    .small()
                    .color(secondary),
            )
            .on_hover_text(self.i18n.tr("flow-duct-tip"));
            let label = of("flow-duct-name");
            let typed = duct(&length);
            let mut line = egui::TextEdit::singleline(&mut length)
                .desired_width(52.0)
                .hint_text("0");
            if typed.is_none() {
                line = line.text_color(color(p.status_error));
            }
            let r = ui.add(line);
            r.widget_info(|| WidgetInfo::labeled(Role::TextInput, true, &label));
            if entered(ui, &r)
                && let Some(x) = typed
                && (x - o.extend).abs() > 1e-9
            {
                acts.push(edit(json!({"extend": x})));
            }
        });
        if let Some(b) = (self.openings.boxes.as_mut()).and_then(|(_, b)| b.get_mut(k)) {
            *b = [name, length];
        }
    }

    /// The space the openings make, or the hole that is left and what to do
    /// about it.
    fn space_made(&mut self, ui: &mut Ui, f: &FlowFacts, acts: &mut Vec<Act>) {
        let p = self.palette(ui.ctx()).clone();
        let line = |ui: &mut Ui, text: String, c: Color32| {
            ui.add(egui::Label::new(RichText::new(text).color(c)).wrap());
        };
        if let Some(gap) = &f.problem {
            line(ui, self.i18n.tr("flow-open"), color(p.status_warn));
            ui.add(egui::Label::new(RichText::new(&gap.message).small()).wrap());
            for rim in gap.holes.iter().take(HOLES_LISTED) {
                let r = ui.horizontal(|ui| {
                    let d = mm(rim.diameter);
                    let size = self.i18n.tr_args("flow-diameter", &[("d", d.into())]);
                    ui.label(RichText::new(size).small());
                    let at = json!({"edges": rim.edges});
                    let text = self.i18n.tr("flow-hole-open");
                    if ui.small_button(&text).clicked() {
                        acts.push(Act::Call("flow.mark", json!({"at": at})));
                    }
                    let text = self.i18n.tr("flow-hole-close");
                    if ui.small_button(&text).clicked() {
                        acts.push(Act::Call("flow.mark", json!({"at": at, "role": "wall"})));
                    }
                });
                if ui.rect_contains_pointer(r.response.rect) {
                    self.openings.lit = Some(rim.edges.clone());
                }
            }
            return;
        }
        for s in &f.spaces {
            let args = [
                ("openings", s.openings.join(", ").into()),
                ("faces", crate::i18n::count(s.cad_faces.len()).into()),
                ("litres", litres(s.volume).into()),
            ];
            let text = self.i18n.tr_args("flow-closed", &args);
            line(ui, text, color(p.status_ok));
        }
        if f.spaces.len() > 1 {
            let text = self.i18n.tr("flow-several");
            line(ui, text, color(p.status_warn));
        }
    }

    /// The holes that are not marked, with how likely they are openings and
    /// why.
    fn other_holes(&mut self, ui: &mut Ui, f: &FlowFacts, acts: &mut Vec<Act>) {
        let p = self.palette(ui.ctx()).clone();
        let secondary = color(p.text_secondary);
        let Some(part) = self.flow_part_name(f) else {
            return;
        };
        ui.add_space(4.0);
        egui::CollapsingHeader::new(
            RichText::new(self.i18n.tr("flow-others"))
                .small()
                .color(secondary),
        )
        .id_salt("flow-others")
        .show(ui, |ui| {
            let key = format!("{part}|{}", self.flow_state());
            if self.openings.found.as_ref().is_none_or(|(k, _)| *k != key) {
                let all = (self.session.flow_found(Some(&part)))
                    .map(|(_, all)| all.into_iter().filter(|h| h.marked.is_none()).collect())
                    .map_err(|e| e.message);
                self.openings.found = Some((key, all));
            }
            let Some((_, found)) = &self.openings.found else {
                return;
            };
            let found = match found {
                Ok(all) => all.clone(),
                Err(e) => {
                    ui.label(RichText::new(e).small().color(secondary));
                    return;
                }
            };
            if found.is_empty() {
                ui.label(
                    RichText::new(self.i18n.tr("flow-others-none"))
                        .small()
                        .color(secondary),
                );
            }
            for h in found.iter().take(HOLES_LISTED) {
                let r = ui.horizontal(|ui| {
                    let rank = match h.rank {
                        Rank::Likely => "flow-rank-likely",
                        Rank::Possible => "flow-rank-possible",
                        Rank::Unlikely => "flow-rank-unlikely",
                    };
                    let d = mm(h.rim.diameter);
                    let size = self.i18n.tr_args("flow-diameter", &[("d", d.into())]);
                    let text = format!("{size}, {}", self.i18n.tr(rank));
                    ui.label(RichText::new(text).small())
                        .on_hover_text(&h.reason);
                    if ui.small_button(self.i18n.tr("flow-hole-open")).clicked() {
                        let at = json!({"edges": h.rim.edges});
                        acts.push(Act::Call("flow.mark", json!({"at": at})));
                    }
                });
                if ui.rect_contains_pointer(r.response.rect) {
                    self.openings.lit = Some(h.rim.edges.clone());
                }
            }
            if found.len() > HOLES_LISTED {
                let more = crate::i18n::count(found.len() - HOLES_LISTED);
                let text = self.i18n.tr_args("flow-others-more", &[("n", more.into())]);
                ui.label(RichText::new(text).small().color(secondary));
            }
        });
    }

    fn use_and_save(&mut self, ui: &mut Ui, f: &FlowFacts, acts: &mut Vec<Act>) {
        let p = self.palette(ui.ctx()).clone();
        ui.horizontal_wrapped(|ui| {
            let (key, ready) = if f.used {
                ("flow-show-part", true)
            } else {
                ("flow-use", f.closed && f.spaces.len() == 1)
            };
            let text = self.i18n.tr(key);
            let button = if f.used {
                egui::Button::new(&text)
            } else {
                egui::Button::new(RichText::new(&text).color(color(p.bg_app))).fill(color(p.accent))
            };
            let b = ui.add_enabled(ready, button);
            b.widget_info(|| WidgetInfo::labeled(Role::Button, ready, &text));
            if self.tip(b, "flow.use").clicked() {
                acts.push(Act::Pick(None));
                acts.push(Act::Call("flow.use", json!({"on": !f.used})));
            }
            let text = self.i18n.tr("flow-save");
            let b = ui.button(&text);
            if self.tip(b, "window.flow_save").clicked() {
                acts.push(Act::Save);
            }
        });
        let (text, c) = match &f.file.path {
            Some(path) if !f.file.unsaved_changes => {
                let name = path
                    .file_name()
                    .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
                let args = [("name", name.into())];
                (self.i18n.tr_args("flow-saved", &args), p.text_secondary)
            }
            _ => (self.i18n.tr("flow-unsaved"), p.status_warn),
        };
        ui.add(egui::Label::new(RichText::new(text).small().color(color(c))).wrap());
    }

    // ---- the file -----------------------------------------------------------------

    /// Write the choices beside the STEP file; when a file of someone else
    /// is there, ask for the name.
    pub(crate) fn flow_save(&mut self) {
        let e = murmel_tools::call("flow.save", json!({}), &mut self.session);
        let there = e.diagnostics.first().is_some_and(|d| d.code == "FLOW005")
            && self.session.flow_path().is_some_and(|p| p.exists());
        if !there {
            self.flow_written(e);
            return;
        }
        let Some(path) = self.session.flow_path() else {
            return;
        };
        let mut d = rfd::FileDialog::new()
            .set_title(self.i18n.tr("cmd-flow-save"))
            .add_filter(self.i18n.tr("flow-filter"), &["toml"]);
        if let Some(dir) = path.parent() {
            d = d.set_directory(dir);
        }
        if let Some(name) = path.file_name() {
            d = d.set_file_name(name.to_string_lossy());
        }
        // the dialog asked before it gave a name that is there
        if let Some(to) = d.save_file() {
            let input = json!({"path": flow_name(to), "overwrite": true});
            let e = murmel_tools::call("flow.save", input, &mut self.session);
            self.flow_written(e);
        }
    }

    fn flow_written(&mut self, e: murmel_tools::Envelope) {
        self.prepare_cache = None;
        if e.ok() {
            self.notice_written(&e.result);
        } else {
            self.set_error(e.diagnostics.into_iter().next());
        }
    }

    /// Read a flow space file of the open STEP file.
    pub(crate) fn flow_load_dialog(&mut self) {
        let mut d = rfd::FileDialog::new()
            .set_title(self.i18n.tr("cmd-flow-load"))
            .add_filter(self.i18n.tr("flow-filter"), &["toml"]);
        if let Some(dir) = self.session.step_path().as_deref().and_then(|p| p.parent()) {
            d = d.set_directory(dir);
        }
        if let Some(path) = d.pick_file() {
            self.call("flow.load", json!({"path": path}));
            self.open_prepare(Step::FlowSpace);
        }
    }

    // ---- pointing -------------------------------------------------------------------

    /// What is under the pointer in a pick mode; asked again only when the
    /// pointer, the view or the marks changed.
    pub(crate) fn flow_hover(&mut self, rect: Rect, pos: Option<Pos2>) {
        let Some(what) = self.flow_picking() else {
            return;
        };
        let Some(pos) = pos else {
            self.openings.hover = None;
            return;
        };
        let state = format!(
            "{:?}|{}|{}",
            self.session.camera,
            self.session.surface_revision,
            self.flow_state()
        );
        let key = format!("{pos:?}|{rect:?}|{state}");
        if self.openings.hover.as_ref().is_some_and(|h| h.key == key) {
            return;
        }
        let ndc = crate::viewport::ndc(pos, rect);
        let mut next = Hover {
            key,
            edge: None,
            opening: Err(String::new()),
            face: Vec::new(),
            border: Vec::new(),
        };
        match what {
            FlowPick::Opening => {
                next.edge = (self.session.cad_edge_at(ndc, EDGE_REACH_PX)).map(|(e, _)| e);
                // along the same edge the answer stays
                let kept = next.edge.is_some()
                    && self
                        .openings
                        .hover
                        .as_ref()
                        .is_some_and(|h| h.edge == next.edge && h.key.ends_with(&state));
                next.opening = match self.openings.hover.take() {
                    Some(h) if kept => h.opening,
                    _ => {
                        let at = next.edge.map_or(At::Ndc(ndc), At::Edge);
                        self.session.flow_at(&at).map_err(|e| e.message)
                    }
                };
            }
            FlowPick::Inside => {
                if let (Ok((face, _)), Some(m)) = (
                    self.session.cad_face_at(&At::Ndc(ndc)),
                    self.session.mesh.as_ref(),
                ) {
                    let facets = facets_of(&m.mesh, &[face]);
                    (next.face, next.border) = crate::patching::outline_of(&m.mesh, &facets);
                }
            }
        }
        self.openings.hover = Some(next);
    }

    /// A click in a pick mode: mark the opening, or with Shift take one CAD
    /// edge after the other until they close round one.
    pub(crate) fn flow_click(&mut self, pos: Pos2, rect: Rect, shift: bool) {
        let Some(what) = self.flow_picking() else {
            return;
        };
        let ndc = crate::viewport::ndc(pos, rect);
        match what {
            FlowPick::Inside => {
                self.call("flow.inside", json!({"at": {"ndc": ndc}}));
            }
            FlowPick::Opening if shift => {
                let Some((e, _)) = self.session.cad_edge_at(ndc, EDGE_REACH_PX) else {
                    return;
                };
                let edges = &mut self.openings.edges;
                match edges.iter().position(|&x| x == e) {
                    Some(k) => {
                        edges.remove(k);
                    }
                    None => edges.push(e),
                }
                let at = At::Edges(edges.clone());
                if self.session.flow_at(&at).is_ok() {
                    let at = json!({"edges": self.openings.edges});
                    self.openings.edges.clear();
                    self.call("flow.mark", json!({"at": at}));
                }
            }
            FlowPick::Opening => {
                self.openings.edges.clear();
                let at = match self.session.cad_edge_at(ndc, EDGE_REACH_PX) {
                    Some((e, _)) => json!({"edge": e}),
                    None => json!({"ndc": ndc}),
                };
                self.call("flow.mark", json!({"at": at}));
            }
        }
        self.openings.hover = None;
    }

    /// The colour of an opening: that of its patch while the picture
    /// shows the flow space by patch, else that of its role.
    fn flow_color(&self, o: &OpeningFacts) -> Color32 {
        let (tokens, display) = (&self.session.tokens, &self.session.display);
        if display.color_by == ColorBy::Patch
            && self.session.flow_used()
            && let Some(m) = &self.session.mesh
            && let Some(k) = m.mesh.patches.iter().position(|p| p.name == o.name)
        {
            return color(display.patch_color(tokens, k as u32));
        }
        color(tokens.role_color(murmel_mesh::flow_space::patch_role(o.role)))
    }

    /// The openings over the picture while the step is open: each rim in
    /// its colour ([`Self::flow_color`]) with its name and an arrow the way the fluid
    /// goes, its duct as an outline, the holes left open in red, and what
    /// the pointer is on (like the measurements: screenshots leave them
    /// out).
    pub(crate) fn flow_overlay(&mut self, ui: &Ui, rect: Rect, cam: &Camera, dark: bool) {
        if !self.flow_step_open() {
            return;
        }
        let Some(f) = self.prepare_status().flow else {
            return;
        };
        let Some(m) = &self.session.mesh else { return };
        let Some(model) = &m.mesh.step else { return };
        let state = self.flow_state();
        let path = f.problem.as_ref().filter(|_| !f.used);
        if self.openings.path.as_ref().is_none_or(|(s, _)| *s != state) {
            let faces = path.map_or(&[][..], |p| &p.cad_faces);
            let facets = facets_of(&m.mesh, faces);
            let (triangles, _) = crate::patching::outline_of(&m.mesh, &facets);
            self.openings.path = Some((state, triangles));
        }
        let aspect = (rect.width() / rect.height().max(1.0)) as f64;
        let project = cam.projector(m.surface.origin, m.surface.radius, aspect);
        let to_screen = |p: [f64; 3]| -> Option<Pos2> {
            let [x, y] = project(p)?;
            Some(Pos2::new(
                rect.left() + ((x + 1.0) * 0.5) as f32 * rect.width(),
                rect.top() + ((1.0 - y) * 0.5) as f32 * rect.height(),
            ))
        };
        let p = self.session.tokens.palette(dark);
        let (accent, error, warn) = (color(p.accent), color(p.status_error), color(p.status_warn));
        let halo = color(p.bg_app).gamma_multiply(0.8);
        let (text, back) = (
            color(p.text_primary),
            color(p.bg_panel).gamma_multiply(0.92),
        );
        let painter = ui.painter_at(rect);
        let fill = |triangles: &[Triangle], c: Color32| {
            let mut mesh = egui::Mesh::default();
            for t in triangles {
                if let [Some(a), Some(b), Some(d)] = t.map(to_screen) {
                    let i = mesh.vertices.len() as u32;
                    for q in [a, b, d] {
                        mesh.colored_vertex(q, c);
                    }
                    mesh.add_triangle(i, i + 1, i + 2);
                }
            }
            painter.add(egui::Shape::mesh(mesh));
        };
        let lines = model.part_lines();
        // the CAD edges `edges`, moved by `by`
        let rim = |edges: &[usize], by: [f64; 3], width: f32, c: Color32| {
            for line in edges.iter().filter_map(|&e| lines.get(e)) {
                let points: Vec<Pos2> = line
                    .iter()
                    .filter_map(|q| to_screen([0, 1, 2].map(|i| q[i] + by[i])))
                    .collect();
                if points.len() > 1 {
                    painter.add(egui::Shape::line(
                        points.clone(),
                        Stroke::new(width + 2.0, halo),
                    ));
                    painter.add(egui::Shape::line(points, Stroke::new(width, c)));
                }
            }
        };
        let label = |at: Pos2, words: &str| {
            let font = FontId::proportional(12.0);
            let galley = painter.layout_no_wrap(words.to_string(), font, text);
            let r = Align2::CENTER_BOTTOM.anchor_size(at, galley.size());
            painter.rect_filled(r.expand(3.0), 3.0, back);
            painter.galley(r.min, galley, text);
        };
        let still = [0.0; 3];
        let lit = self.openings.lit.clone();
        if let Some((_, triangles)) = &self.openings.path {
            fill(triangles, warn.gamma_multiply(0.3));
        }
        for o in &f.openings {
            let c = self.flow_color(o);
            let on = lit.as_ref() == Some(&o.rim.edges);
            rim(&o.rim.edges, still, if on { 5.0 } else { 3.0 }, c);
            let along = |x: f64| [0, 1, 2].map(|i| o.rim.centre[i] + x * o.rim.out[i]);
            if o.extend > 0.0 && !f.used {
                rim(&o.rim.edges, o.rim.out.map(|x| x * o.extend), 1.5, c);
                if let (Some(a), Some(b)) = (to_screen(along(0.0)), to_screen(along(o.extend))) {
                    painter.extend(egui::Shape::dashed_line(
                        &[a, b],
                        Stroke::new(1.0, c),
                        4.0,
                        3.0,
                    ));
                }
            }
            // the fluid comes in at an inlet and goes out at an outlet
            let length = 0.7 * o.rim.diameter.max(0.02 * m.surface.radius);
            let (near, far) = (along(o.extend), along(o.extend + length));
            let ends = match o.role {
                FlowRole::Inlet => Some((far, near)),
                FlowRole::Outlet => Some((near, far)),
                FlowRole::Wall | FlowRole::Symmetry => None,
            };
            if let Some((a, b)) = ends
                && let (Some(a), Some(b)) = (to_screen(a), to_screen(b))
                && (b - a).length() > 6.0
            {
                painter.arrow(a, b - a, Stroke::new(4.0, halo));
                painter.arrow(a, b - a, Stroke::new(2.0, c));
            }
            if let Some(at) = to_screen(far) {
                label(at, &o.name);
            }
        }
        for h in f.problem.iter().flat_map(|p| &p.holes) {
            let on = lit.as_ref() == Some(&h.edges);
            rim(&h.edges, still, if on { 6.0 } else { 4.0 }, error);
            if let Some(at) = to_screen(h.centre) {
                label(at, &self.i18n.tr("flow-label-open"));
            }
        }
        if let Some(edges) = &lit
            && !f.openings.iter().any(|o| o.rim.edges == *edges)
        {
            rim(edges, still, 5.0, accent);
        }
        rim(&self.openings.edges, still, 4.0, accent);
        let Some(h) = &self.openings.hover else {
            return;
        };
        fill(&h.face, accent.gamma_multiply(0.3));
        for s in &h.border {
            if let [Some(a), Some(b)] = s.map(to_screen) {
                painter.line_segment([a, b], Stroke::new(1.5, accent));
            }
        }
        match &h.opening {
            Ok(o) => {
                let c = if o.problem.is_some() { warn } else { accent };
                rim(&o.rim.edges, still, 4.0, c);
                if let Some(at) = to_screen(o.rim.centre) {
                    label(at, &self.hover_words(o));
                }
            }
            Err(_) => {
                if let Some(e) = h.edge {
                    rim(&[e], still, 3.0, warn);
                }
            }
        }
    }

    /// What the opening under the pointer is, in a few words.
    fn hover_words(&self, o: &PickedFacts) -> String {
        let size = size_words(self, &o.rim);
        if let Some(name) = &o.marked {
            return format!("{name}, {size}");
        }
        if let Some(why) = &o.problem {
            return format!("{size}: {why}");
        }
        match o.rank {
            Some(Rank::Unlikely) if !o.reason.is_empty() => format!("{size}: {}", o.reason),
            _ => size,
        }
    }

    /// The Check step's row of the flow space; none while nothing is
    /// marked.
    pub(crate) fn flow_check_row(&self, st: &Status) -> Option<(State, String, String)> {
        let f = st.flow.as_ref().filter(|f| !f.openings.is_empty())?;
        let (state, line) = match (f.used, f.spaces.first()) {
            (true, Some(s)) => (
                State::Done,
                self.i18n.tr_args(
                    "flow-check-used",
                    &[
                        ("openings", crate::i18n::count(s.openings.len()).into()),
                        ("litres", litres(s.volume).into()),
                    ],
                ),
            ),
            _ if f.closed => (State::Look, self.i18n.tr("flow-check-unused")),
            _ => (State::Look, self.i18n.tr("flow-open")),
        };
        Some((state, self.i18n.tr("flow-openings"), line))
    }
}

fn size_words(app: &MurmelApp, rim: &RimFacts) -> String {
    let d = mm(rim.diameter);
    app.i18n.tr_args("flow-diameter", &[("d", d.into())])
}

/// The facets of the CAD faces `faces`.
fn facets_of(mesh: &murmel_mesh::Mesh, faces: &[usize]) -> Vec<usize> {
    let Some(model) = &mesh.step else {
        return Vec::new();
    };
    if faces.is_empty() {
        return Vec::new();
    }
    (model.facet_face.iter().enumerate())
        .filter(|(_, f)| faces.contains(&(**f as usize)))
        .map(|(k, _)| k)
        .collect()
}

/// `path` with the ending KoflCraft knows the file by.
fn flow_name(path: PathBuf) -> PathBuf {
    if murmel_mesh::flow_space::is_flow_space(&path) {
        return path;
    }
    let name = path
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let stem = name.strip_suffix(".toml").unwrap_or(&name);
    path.with_file_name(format!("{stem}{}", murmel_mesh::flow_space::SUFFIX))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: a duct box is millimetres, a comma is a decimal point,
    /// an empty box takes the duct away, and a box that holds no length
    /// changes nothing. Breaks when typed millimetres reach the tool as
    /// metres.
    #[test]
    fn a_duct_is_typed_in_millimetres() {
        assert_eq!(duct("12,5"), Some(0.0125));
        assert_eq!(duct(" "), Some(0.0));
        for bad in ["x", "-1", "inf"] {
            assert_eq!(duct(bad), None, "{bad}");
        }
    }

    /// Invariant: a flow space file always gets the ending both programs
    /// know it by, once. Breaks when a save dialog's `.toml` is written as
    /// it is and KoflCraft takes the file for something else.
    #[test]
    fn the_file_gets_its_ending_once() {
        for (typed, want) in [
            ("a/pump.flow.toml", "a/pump.flow.toml"),
            ("a/pump.toml", "a/pump.flow.toml"),
            ("a/pump", "a/pump.flow.toml"),
        ] {
            assert_eq!(flow_name(typed.into()), PathBuf::from(want));
        }
        assert_eq!(litres(0.0031094783), "3.109");
        assert_eq!(litres(0.000023509), "0.02351");
    }
}
