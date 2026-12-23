//! The openings of CAD parts in the Flow space step of Prepare for meshing
//! (requirements FS-09 to FS-16, FS-18, the maintainer's cards of
//! 2026-12-23): Auto proposes, a click on an edge or an end face marks one
//! more, each opening has a name, a role and a straight duct if wanted, a
//! hole left open is shown with what to do about it, and one button makes
//! the space the fluid fills the model. Of an assembly one chooses the
//! parts, names the spaces between them (air, water) and says of each gap
//! between two parts whether it is closed or kept. The choices go to a
//! readable file beside the STEP file. Every change is a `flow.*` tool.

use std::path::PathBuf;

use egui::{Align2, Color32, FontId, Pos2, Rect, RichText, Role, Sense, Stroke, Ui, WidgetInfo};
use murmel_engine::defaults::Kind as DefaultKind;
use murmel_engine::flow_space::{
    At, EDGE_REACH_PX, FlowFacts, FoundFacts, GapFacts, OpeningFacts, PickedFacts, ProblemFacts,
    RimFacts, SpaceFacts,
};
use murmel_engine::prepare::{State, Status, Step};
use murmel_engine::{Camera, ColorBy};
use murmel_mesh::flow_space::{GapState, Kind, Rank, Role as FlowRole};
use serde_json::{Value, json};

use crate::app::MurmelApp;
use crate::lines_step::format_size;
use crate::style::color;

/// How many other holes the step lists before it counts the rest.
const HOLES_LISTED: usize = 12;

/// How many gaps between parts it lists before it counts the rest.
const GAPS_LISTED: usize = 24;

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
    /// The boxes as they were filled, and as typed since.
    boxes: Option<(Boxes, Boxes)>,
    /// The rim of the row under the pointer, drawn thicker.
    lit: Option<RimFacts>,
    /// The gap of the row under the pointer, by its place in the list.
    lit_gap: Option<usize>,
    /// Every hole of the parts, for the state it was looked for.
    found: Option<(u64, Result<Vec<FoundFacts>, String>)>,
    /// The CAD faces the leak runs over, for the state they are of.
    path: Option<(u64, Vec<Triangle>)>,
    /// The CAD faces of the gap shown, for the state they are of.
    gap: Option<((u64, usize), Vec<Triangle>)>,
}

/// What stands in the text boxes of the step.
#[derive(Clone, Default, PartialEq)]
struct Boxes {
    openings: Vec<OpeningBoxes>,
    /// The material of every part, then the one for all of them.
    materials: Vec<String>,
    /// The name of every space.
    spaces: Vec<String>,
    /// The widest gap listed (mm).
    limit: String,
}

#[derive(Clone, Default, PartialEq)]
struct OpeningBoxes {
    name: String,
    /// The length of the duct (mm).
    duct: String,
    space: String,
}

impl Boxes {
    fn of(f: &FlowFacts) -> Boxes {
        let length = |x: f64| if x > 0.0 { mm(x) } else { String::new() };
        Boxes {
            openings: (f.openings.iter())
                .map(|o| OpeningBoxes {
                    name: o.name.clone(),
                    duct: length(o.extend),
                    space: o.space.clone(),
                })
                .collect(),
            materials: (f.parts.iter().map(|p| p.material.clone()))
                .chain([String::new()])
                .collect(),
            spaces: f.spaces.iter().map(|s| s.name.clone()).collect(),
            limit: length(f.gap_limit.unwrap_or(0.0)),
        }
    }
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

fn kind_key(kind: Kind) -> &'static str {
    match kind {
        Kind::Solid => "flow-kind-solid",
        Kind::Porous => "flow-kind-porous",
        Kind::Fluid => "flow-kind-fluid",
    }
}

/// Where the opening with the rim `r` is, for the tools: another part can
/// cut one CAD edge into the rims of several.
fn at_rim(r: &RimFacts) -> Value {
    json!({"rim": {"edges": r.edges, "centre": r.centre}})
}

/// Whether what was typed in a box is to be taken: on Enter or a click
/// elsewhere, not on Esc.
fn entered(ui: &Ui, r: &egui::Response) -> bool {
    r.lost_focus() && !ui.input(|i| i.key_pressed(egui::Key::Escape))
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

    /// Auto of the step: mark the likely openings of the parts chosen.
    pub(crate) fn flow_auto(&mut self) {
        self.stop_flow_pick();
        self.call("flow.propose", json!({}));
    }

    // ---- the panel --------------------------------------------------------------

    /// The openings, what they make, and what to do with it.
    pub(crate) fn openings_section(&mut self, ui: &mut Ui, st: &Status) {
        let p = self.palette(ui.ctx()).clone();
        let secondary = color(p.text_secondary);
        let Some(f) = st.flow.clone() else { return };
        self.openings.lit = None;
        self.openings.lit_gap = None;
        // typed text stays until what it was filled from changes
        let now = Boxes::of(&f);
        let mut boxes = match self.openings.boxes.take() {
            Some((filled, typed)) if filled == now => typed,
            _ => now.clone(),
        };
        if !self.session.flow_measured() {
            // a volume is worked out beside: show it once it is there
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(200));
        }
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
        self.part_list(ui, &f, &mut boxes, &mut acts);
        self.pick_buttons(ui, &f, &mut acts);
        ui.add_space(4.0);
        self.opening_rows(ui, &f, &mut boxes, &mut acts);
        if !f.openings.is_empty() {
            self.space_made(ui, &f, &mut boxes, &mut acts);
        }
        self.gap_list(ui, &f, &mut boxes, &mut acts);
        self.openings.boxes = Some((now, boxes));
        self.other_holes(ui, &mut acts);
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

    /// The solid parts of the file: which ones the flow space is taken out
    /// of, what each is for a solver and what it is made of.
    fn part_list(&mut self, ui: &mut Ui, f: &FlowFacts, boxes: &mut Boxes, acts: &mut Vec<Act>) {
        let chosen: Vec<&str> = (f.parts.iter().filter(|p| p.chosen))
            .map(|p| p.name.as_str())
            .collect();
        let several = f.parts.len() > 1;
        let title = self.i18n.tr_args(
            "flow-parts",
            &[
                ("n", crate::i18n::count(chosen.len()).into()),
                ("all", crate::i18n::count(f.parts.len()).into()),
            ],
        );
        egui::CollapsingHeader::new(RichText::new(title).small())
            .id_salt("flow-parts")
            .show(ui, |ui| {
                if several {
                    let text = self.i18n.tr("flow-parts-all");
                    let mut all = chosen.len() == f.parts.len();
                    ui.horizontal(|ui| {
                        if ui.checkbox(&mut all, &text).changed() && all {
                            let names: Vec<&str> =
                                f.parts.iter().map(|p| p.name.as_str()).collect();
                            acts.push(Act::Call("flow.parts", json!({"parts": names})));
                        }
                    });
                    let same = (f.parts.iter().filter(|p| p.chosen))
                        .map(|p| p.kind)
                        .reduce(|a, b| if a == b { a } else { Kind::Solid });
                    self.solid_row(ui, None, same.unwrap_or_default(), "", boxes, acts);
                    ui.separator();
                }
                for (k, part) in f.parts.iter().enumerate() {
                    if several {
                        let mut on = part.chosen;
                        // one part stays: without any there is nothing to take
                        let last = on && chosen.len() == 1;
                        let r = ui.add_enabled(!last, egui::Checkbox::new(&mut on, &part.name));
                        if self.tip(r, "flow.parts").changed() {
                            let names: Vec<&str> = (f.parts.iter())
                                .filter(|p| if p.name == part.name { on } else { p.chosen })
                                .map(|p| p.name.as_str())
                                .collect();
                            acts.push(Act::Call("flow.parts", json!({"parts": names})));
                        }
                    } else {
                        ui.label(&part.name);
                    }
                    if part.chosen {
                        let at = Some((k, part.name.as_str()));
                        self.solid_row(ui, at, part.kind, &part.material, boxes, acts);
                    }
                }
            });
    }

    /// The kind and the material of one part, or of all of them.
    fn solid_row(
        &self,
        ui: &mut Ui,
        part: Option<(usize, &str)>,
        kind: Kind,
        material: &str,
        boxes: &mut Boxes,
        acts: &mut Vec<Act>,
    ) {
        let k = part.map_or(boxes.materials.len().saturating_sub(1), |(k, _)| k);
        let name = part.map_or_else(|| self.i18n.tr("flow-parts-all"), |(_, n)| n.to_string());
        let set = |mut change: Value| {
            if let (Some(c), Some((_, name))) = (change.as_object_mut(), part) {
                c.insert("parts".into(), json!([name]));
            }
            Act::Call("flow.solid", change)
        };
        let of = |key: &str| self.i18n.tr_args(key, &[("name", name.clone().into())]);
        ui.horizontal(|ui| {
            ui.add_space(18.0);
            let mut now = kind;
            let combo = egui::ComboBox::from_id_salt(("flow-kind", part.map(|(k, _)| k)))
                .width(70.0)
                .selected_text(self.i18n.tr(kind_key(kind)))
                .show_ui(ui, |ui| {
                    for x in Kind::ALL {
                        ui.selectable_value(&mut now, x, self.i18n.tr(kind_key(x)));
                    }
                });
            crate::focus::set_name(ui, combo.response.id, &of("flow-kind"));
            if now != kind {
                acts.push(set(json!({"kind": now})));
            }
            let Some(text) = boxes.materials.get_mut(k) else {
                return;
            };
            let label = of("flow-material");
            let r = ui.add(
                egui::TextEdit::singleline(text)
                    .desired_width(110.0)
                    .hint_text(self.i18n.tr("flow-material-hint")),
            );
            r.widget_info(|| WidgetInfo::labeled(Role::TextInput, true, &label));
            if entered(ui, &r) && text.trim() != material {
                acts.push(set(json!({"material": text.trim()})));
            }
        });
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
    fn opening_rows(&mut self, ui: &mut Ui, f: &FlowFacts, boxes: &mut Boxes, acts: &mut Vec<Act>) {
        // the space an opening leads into matters where there are several
        let named = f.spaces.len() > 1 || f.openings.iter().any(|o| !o.space.is_empty());
        for (k, o) in f.openings.iter().enumerate() {
            let Some(typed) = boxes.openings.get_mut(k) else {
                break;
            };
            let block = ui.scope(|ui| self.opening_row(ui, k, o, typed, named, acts));
            if ui.rect_contains_pointer(block.response.rect) {
                self.openings.lit = Some(o.rim.clone());
            }
            ui.add_space(4.0);
        }
    }

    fn opening_row(
        &self,
        ui: &mut Ui,
        k: usize,
        o: &OpeningFacts,
        typed: &mut OpeningBoxes,
        named: bool,
        acts: &mut Vec<Act>,
    ) {
        let p = self.palette(ui.ctx()).clone();
        let secondary = color(p.text_secondary);
        let dot = self.flow_color(o);
        let OpeningBoxes {
            name,
            duct: length,
            space,
        } = typed;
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
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(egui::vec2(10.0, 16.0), Sense::hover());
            ui.painter().circle_filled(r.center(), 5.0, dot);
            let label = of("flow-name");
            let good = murmel_engine::patches::check_name(name).is_ok();
            let mut line = egui::TextEdit::singleline(name).desired_width(110.0);
            if !good {
                line = line.text_color(color(p.status_error));
            }
            let r = ui.add(line);
            r.widget_info(|| WidgetInfo::labeled(Role::TextInput, true, &label));
            if entered(ui, &r) && good && *name != o.name {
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
            let typed = duct(length);
            let mut line = egui::TextEdit::singleline(length)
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
        if !named {
            return;
        }
        ui.horizontal(|ui| {
            ui.add_space(18.0);
            let tip = self.i18n.tr("flow-into-tip");
            let text = RichText::new(self.i18n.tr("flow-into")).small();
            ui.label(text.color(secondary)).on_hover_text(tip);
            let label = of("flow-into-name");
            let r = ui.add(egui::TextEdit::singleline(space).desired_width(110.0));
            r.widget_info(|| WidgetInfo::labeled(Role::TextInput, true, &label));
            if entered(ui, &r) && space.trim() != o.space {
                acts.push(edit(json!({"space": space.trim()})));
            }
        });
    }

    /// The spaces the openings make, or the hole that is left and what to do
    /// about it.
    fn space_made(&mut self, ui: &mut Ui, f: &FlowFacts, boxes: &mut Boxes, acts: &mut Vec<Act>) {
        let p = self.palette(ui.ctx()).clone();
        if let Some(why) = &f.problem {
            self.problem(ui, f, why, acts);
            return;
        }
        let several = f.spaces.len() > 1;
        for (k, s) in f.spaces.iter().enumerate() {
            if several && let Some(name) = boxes.spaces.get_mut(k) {
                self.space_row(ui, f, s, name, acts);
            }
            let volume = s
                .volume
                .map_or_else(|| self.i18n.tr("flow-measuring"), litres);
            let args = [
                ("openings", s.openings.join(", ").into()),
                ("faces", crate::i18n::count(s.cad_faces.len()).into()),
                ("litres", volume.into()),
            ];
            let text = RichText::new(self.i18n.tr_args("flow-closed", &args));
            let text = if several { text.small() } else { text };
            let c = if s.taken {
                p.status_ok
            } else {
                p.text_secondary
            };
            ui.add(egui::Label::new(text.color(color(c))).wrap());
        }
    }

    /// The name of one of several spaces, and whether it is taken.
    fn space_row(
        &self,
        ui: &mut Ui,
        f: &FlowFacts,
        s: &SpaceFacts,
        name: &mut String,
        acts: &mut Vec<Act>,
    ) {
        let p = self.palette(ui.ctx()).clone();
        let of = |key: &str| self.i18n.tr_args(key, &[("name", s.name.clone().into())]);
        ui.horizontal(|ui| {
            let mut on = s.taken;
            // one space stays: a model without any is none
            let last = on && f.spaces.iter().filter(|s| s.taken).count() == 1;
            let r = ui.add_enabled(!last, egui::Checkbox::without_text(&mut on));
            let label = of("flow-side-take");
            r.widget_info(|| WidgetInfo::selected(Role::CheckBox, !last, on, &label));
            if self.tip_as(r, "flow.space", Some(label), None).changed() {
                let input = json!({"space": s.name, "take": on});
                acts.push(Act::Call("flow.space", input));
            }
            let good = murmel_engine::patches::check_name(name).is_ok();
            let mut line = egui::TextEdit::singleline(name).desired_width(140.0);
            if !good {
                line = line.text_color(color(p.status_error));
            }
            let label = of("flow-side-name");
            let r = ui.add(line);
            r.widget_info(|| WidgetInfo::labeled(Role::TextInput, true, &label));
            if entered(ui, &r) && good && *name != s.name {
                let input = json!({"space": s.name, "name": name});
                acts.push(Act::Call("flow.space", input));
            }
        });
    }

    /// Why the openings make no flow space, and what closes it.
    fn problem(&mut self, ui: &mut Ui, f: &FlowFacts, why: &ProblemFacts, acts: &mut Vec<Act>) {
        let p = self.palette(ui.ctx()).clone();
        let text = RichText::new(self.i18n.tr("flow-open")).color(color(p.status_warn));
        ui.add(egui::Label::new(text).wrap());
        ui.add(egui::Label::new(RichText::new(&why.message).small()).wrap());
        if let Some((k, g)) = why.gap.and_then(|k| Some((k, f.gaps.get(k)?))) {
            self.gap_row(ui, k, g, acts);
        }
        for rim in why.holes.iter().take(HOLES_LISTED) {
            let r = ui.horizontal(|ui| {
                let d = mm(rim.diameter);
                let size = self.i18n.tr_args("flow-diameter", &[("d", d.into())]);
                ui.label(RichText::new(size).small());
                let at = at_rim(rim);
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
                self.openings.lit = Some(rim.clone());
            }
        }
    }

    // ---- the gaps between parts -------------------------------------------------

    /// Each gap between two parts, to close or to keep (the maintainer's
    /// card 9: "show each gap and ask").
    fn gap_list(&mut self, ui: &mut Ui, f: &FlowFacts, boxes: &mut Boxes, acts: &mut Vec<Act>) {
        if f.parts.iter().filter(|p| p.chosen).count() < 2 {
            return;
        }
        self.wall_switch(ui, f, acts);
        // looked for with the openings
        if f.openings.is_empty() && f.gaps.is_empty() {
            return;
        }
        let p = self.palette(ui.ctx()).clone();
        let secondary = color(p.text_secondary);
        let asks = f.gaps.iter().filter(|g| g.asks()).count();
        let args = [
            ("n", crate::i18n::count(f.gaps.len()).into()),
            ("ask", crate::i18n::count(asks).into()),
        ];
        let (key, c) = match asks {
            0 => ("flow-gaps", secondary),
            _ => ("flow-gaps-ask", color(p.status_warn)),
        };
        let title = RichText::new(self.i18n.tr_args(key, &args)).small();
        egui::CollapsingHeader::new(title.color(c))
            .id_salt("flow-gaps")
            .default_open(asks > 0)
            .show(ui, |ui| {
                if f.gaps.len() > 1 {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(self.i18n.tr("flow-gaps-all")).small());
                        for (key, state, id) in [
                            ("cmd-flow-gap-close", "close", "flow.gap:close"),
                            ("cmd-flow-gap-keep", "keep", "flow.gap:keep"),
                        ] {
                            let text = self.i18n.tr(&format!("flow-gap-{state}"));
                            let label = self.i18n.tr(key);
                            let b = ui.small_button(text);
                            b.widget_info(|| WidgetInfo::labeled(Role::Button, true, &label));
                            if self.tip(b, id).clicked() {
                                acts.push(Act::Call("flow.gap", json!({"state": state})));
                            }
                        }
                    });
                }
                // those the fluid gets to first: the others change nothing
                let mut order: Vec<usize> = (0..f.gaps.len()).collect();
                order.sort_by_key(|&k| !f.gaps[k].wet);
                for &k in order.iter().take(GAPS_LISTED) {
                    self.gap_row(ui, k, &f.gaps[k], acts);
                }
                if f.gaps.len() > GAPS_LISTED {
                    let more = crate::i18n::count(f.gaps.len() - GAPS_LISTED);
                    let text = self.i18n.tr_args("flow-others-more", &[("n", more.into())]);
                    ui.label(RichText::new(text).small().color(secondary));
                }
                ui.horizontal(|ui| {
                    let label = self.i18n.tr("flow-gap-limit");
                    ui.label(RichText::new(&label).small().color(secondary))
                        .on_hover_text(self.i18n.tr("flow-gap-limit-tip"));
                    let limit = duct(&boxes.limit);
                    let mut line = egui::TextEdit::singleline(&mut boxes.limit)
                        .desired_width(52.0)
                        .hint_text(self.i18n.tr("flow-gap-limit-auto"));
                    if limit.is_none() {
                        line = line.text_color(color(p.status_error));
                    }
                    let r = ui.add(line);
                    r.widget_info(|| WidgetInfo::labeled(Role::TextInput, true, &label));
                    if entered(ui, &r)
                        && let Some(x) = limit
                        && (x - f.gap_limit.unwrap_or(0.0)).abs() > 1e-9
                    {
                        acts.push(Act::Call("flow.gap", json!({"limit": x})));
                    }
                });
            });
    }

    /// One gap: its parts, its width, and Close or Keep.
    fn gap_row(&mut self, ui: &mut Ui, k: usize, g: &GapFacts, acts: &mut Vec<Act>) {
        let p = self.palette(ui.ctx()).clone();
        let words = self.gap_words(g);
        let block = ui.scope(|ui| {
            let c = if g.asks() {
                p.text_primary
            } else {
                p.text_secondary
            };
            let r = ui.add(egui::Label::new(RichText::new(&words).small().color(color(c))).wrap());
            if !g.wet {
                r.on_hover_text(self.i18n.tr("flow-gap-dry"));
            }
            ui.horizontal(|ui| {
                ui.add_space(18.0);
                for state in [GapState::Close, GapState::Keep] {
                    let name = if state == GapState::Close {
                        "close"
                    } else {
                        "keep"
                    };
                    let text = self.i18n.tr(&format!("flow-gap-{name}"));
                    let on = g.state == state;
                    // it can be kept, or closed in the CAD tool
                    let ready = state == GapState::Keep || g.cannot_close.is_none();
                    let b = egui::Button::selectable(on, RichText::new(&text).small());
                    let b = ui.add_enabled(ready, b);
                    let label = format!("{text}: {words}");
                    b.widget_info(|| WidgetInfo::selected(Role::Button, ready, on, &label));
                    let b = match &g.cannot_close {
                        Some(why) if !ready => b.on_disabled_hover_text(why),
                        _ => self.tip_as(b, "flow.gap", Some(label), None),
                    };
                    if b.clicked() {
                        // a second click takes the answer back
                        let to = if on { "ask" } else { name };
                        let input = json!({"gaps": [k], "state": to});
                        acts.push(Act::Call("flow.gap", input));
                    }
                }
            });
        });
        if ui.rect_contains_pointer(block.response.rect) {
            self.openings.lit_gap = Some(k);
        }
    }

    /// How wide a gap is, in millimetres.
    fn gap_width(&self, g: &GapFacts) -> String {
        let (low, high) = (mm(g.width[0]), mm(g.width[1]));
        if low == high {
            high
        } else {
            format!("{low} – {high}")
        }
    }

    /// The two parts of a gap and how wide it is.
    fn gap_words(&self, g: &GapFacts) -> String {
        self.i18n.tr_args(
            "flow-gap",
            &[
                ("a", g.parts[0].clone().into()),
                ("b", g.parts[1].clone().into()),
                ("width", self.gap_width(g).into()),
            ],
        )
    }

    /// Whether the walls of every part are a patch of their own.
    fn wall_switch(&mut self, ui: &mut Ui, f: &FlowFacts, acts: &mut Vec<Act>) {
        let text = RichText::new(self.i18n.tr("flow-wall-per-part")).small();
        let mut on = f.wall_per_part;
        let r = ui
            .checkbox(&mut on, text)
            .on_hover_text(self.i18n.tr("flow-wall-per-part-tip"));
        if r.changed() {
            acts.push(Act::Call("flow.parts", json!({"wall_per_part": on})));
        }
        r.context_menu(|ui| {
            let kind = DefaultKind::Step;
            let save = json!({"kind": kind.key(), "values": {"wall_per_part": on}});
            if let Some((tool, input)) = self.kind_default_entries(ui, kind, "wall_per_part", save)
            {
                acts.push(Act::Call(tool, input));
            }
        });
    }

    /// The holes that are not marked, with how likely they are openings and
    /// why.
    fn other_holes(&mut self, ui: &mut Ui, acts: &mut Vec<Act>) {
        let p = self.palette(ui.ctx()).clone();
        let secondary = color(p.text_secondary);
        ui.add_space(4.0);
        egui::CollapsingHeader::new(
            RichText::new(self.i18n.tr("flow-others"))
                .small()
                .color(secondary),
        )
        .id_salt("flow-others")
        .show(ui, |ui| {
            let key = self.flow_state();
            if self.openings.found.as_ref().is_none_or(|(k, _)| *k != key) {
                let all = (self.session.flow_found(None))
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
                        let at = at_rim(&h.rim);
                        acts.push(Act::Call("flow.mark", json!({"at": at})));
                    }
                });
                if ui.rect_contains_pointer(r.response.rect) {
                    self.openings.lit = Some(h.rim.clone());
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
                ("flow-use", f.closed)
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
        let small = |ui: &mut Ui, text: String, c: Color32| {
            ui.add(egui::Label::new(RichText::new(text).small().color(c)).wrap());
        };
        small(ui, text, color(c));
        let asks = f.gaps.iter().filter(|g| g.asks()).count();
        let mut taken = f.spaces.iter().filter(|s| s.taken);
        if asks > 0 {
            let n = [("n", crate::i18n::count(asks).into())];
            let text = self.i18n.tr_args("flow-gaps-wait", &n);
            small(ui, text, color(p.status_warn));
        } else if let (Some(first), Some(_)) = (taken.next(), taken.next())
            && let Some(path) = &f.file.path
        {
            let file = path
                .file_name()
                .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
            let args = [("file", file.into()), ("space", first.name.clone().into())];
            let text = self.i18n.tr_args("flow-mesh-one", &args);
            small(ui, text, color(p.text_secondary));
        }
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
                let there = self.session.cad_edge_at(ndc, EDGE_REACH_PX);
                next.edge = there.map(|(e, _)| e);
                // along the same edge the answer stays, unless another part
                // cuts it into the rims of several openings
                let whole = |h: &Hover| matches!(&h.opening, Ok(o) if o.rim.lines.is_empty());
                let kept = next.edge.is_some()
                    && self.openings.hover.as_ref().is_some_and(|h| {
                        h.edge == next.edge && h.key.ends_with(&state) && whole(h)
                    });
                next.opening = match self.openings.hover.take() {
                    Some(h) if kept => h.opening,
                    _ => {
                        let at =
                            there.map_or(At::Ndc(ndc), |(edge, near)| At::EdgeNear { edge, near });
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
                    Some((e, p)) => json!({"edge_near": {"edge": e, "near": p}}),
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
        let lit_gap = self.openings.lit_gap;
        if let Some(k) = lit_gap.filter(|_| !f.used)
            && let Some(g) = f.gaps.get(k)
            && self
                .openings
                .gap
                .as_ref()
                .is_none_or(|(s, _)| *s != (state, k))
        {
            let facets = facets_of(&m.mesh, &g.cad_faces.concat());
            let (triangles, _) = crate::patching::outline_of(&m.mesh, &facets);
            self.openings.gap = Some(((state, k), triangles));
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
        // the lines `all`, moved by `by`
        let draw = |all: &[&[[f64; 3]]], by: [f64; 3], width: f32, c: Color32| {
            for line in all {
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
        let of_edges = |edges: &[usize], width: f32, c: Color32| {
            let all: Vec<&[[f64; 3]]> = (edges.iter())
                .filter_map(|&e| lines.get(e).map(Vec::as_slice))
                .collect();
            draw(&all, [0.0; 3], width, c);
        };
        // a rim: its CAD edges, or the pieces of them another part leaves
        let rim = |r: &RimFacts, by: [f64; 3], width: f32, c: Color32| {
            let all: Vec<&[[f64; 3]]> = if r.lines.is_empty() {
                (r.edges.iter())
                    .filter_map(|&e| lines.get(e).map(Vec::as_slice))
                    .collect()
            } else {
                r.lines.iter().map(Vec::as_slice).collect()
            };
            draw(&all, by, width, c);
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
        if let Some(((_, k), triangles)) = &self.openings.gap
            && lit_gap == Some(*k)
            && !f.used
        {
            fill(triangles, accent.gamma_multiply(0.35));
        }
        // openings of a space left out have no place at the space shown
        let left_out: Vec<&String> = (f.spaces.iter().filter(|s| f.used && !s.taken))
            .flat_map(|s| &s.openings)
            .collect();
        for o in f.openings.iter().filter(|o| !left_out.contains(&&o.name)) {
            let c = self.flow_color(o);
            let on = lit.as_ref().is_some_and(|l| l.is(&o.rim));
            rim(&o.rim, still, if on { 5.0 } else { 3.0 }, c);
            let along = |x: f64| [0, 1, 2].map(|i| o.rim.centre[i] + x * o.rim.out[i]);
            if o.extend > 0.0 && !f.used {
                rim(&o.rim, o.rim.out.map(|x| x * o.extend), 1.5, c);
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
            let on = lit.as_ref().is_some_and(|l| l.is(h));
            rim(h, still, if on { 6.0 } else { 4.0 }, error);
            if let Some(at) = to_screen(h.centre) {
                label(at, &self.i18n.tr("flow-label-open"));
            }
        }
        if let Some(l) = &lit
            && !f.openings.iter().any(|o| o.rim.is(l))
        {
            rim(l, still, 5.0, accent);
        }
        of_edges(&self.openings.edges, 4.0, accent);
        // the gaps nobody decided on, and the one of the row pointed at
        for (k, g) in f.gaps.iter().enumerate() {
            let on = lit_gap == Some(k);
            if let Some(at) = to_screen(g.at).filter(|_| on || g.asks() && !f.used) {
                let c = if on { accent } else { warn };
                painter.circle(at, 5.0, c, Stroke::new(2.0, halo));
                // below it, away from the names of the openings
                let words = if on {
                    self.gap_words(g)
                } else {
                    let width = self.gap_width(g).into();
                    self.i18n.tr_args("flow-label-gap", &[("width", width)])
                };
                label(at + egui::vec2(0.0, 28.0), &words);
            }
        }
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
                rim(&o.rim, still, 4.0, c);
                if let Some(at) = to_screen(o.rim.centre) {
                    label(at, &self.hover_words(o));
                }
            }
            Err(_) => {
                if let Some(e) = h.edge {
                    of_edges(&[e], 3.0, warn);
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
        let taken: Vec<&SpaceFacts> = f.spaces.iter().filter(|s| s.taken).collect();
        let asks = f.gaps.iter().filter(|g| g.asks()).count();
        let volume: Option<f64> = taken.iter().map(|s| s.volume).sum();
        let openings: usize = taken.iter().map(|s| s.openings.len()).sum();
        let (state, line) = match f.used {
            _ if asks > 0 => (
                State::Look,
                self.i18n
                    .tr_args("flow-gaps-wait", &[("n", crate::i18n::count(asks).into())]),
            ),
            true => (
                State::Done,
                self.i18n.tr_args(
                    "flow-check-used",
                    &[
                        ("openings", crate::i18n::count(openings).into()),
                        (
                            "litres",
                            volume
                                .map_or_else(|| self.i18n.tr("flow-measuring"), litres)
                                .into(),
                        ),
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
