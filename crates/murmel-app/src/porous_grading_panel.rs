//! The grading's rows of the Porous structure panel (plan "Porous
//! structures in a housing", stage 3, PS-38): walls, cells and a second
//! type that change across the part. For each of them a curve along x, y,
//! z and r whose points are dragged, the same numbers as boxes, and a
//! formula; the places the formulas measure from; and what came of it.
//! Every change calls `porous.grade`.

use std::collections::HashMap;

use egui::{EventFilter, Key, Pos2, Rect, RichText, Sense, Stroke, Ui, WidgetInfo, pos2, vec2};
use murmel_engine::porous::Porous;
use murmel_engine::porous::mesh_porous::file::{FormName, GeneratorSpec};
use murmel_engine::porous::mesh_porous::grade::{
    AXES, AxisSpec, BlendSpec, Combine, ConstantSpec, CurvesSpec, DatumSpec, EachSpec, FormulaSpec,
    GradeChange, MAX_AROUND, MAX_DATUMS, MAX_POINTS, PlaneSpec, PowerSpec, ProfileSpec, RangeSpec,
    TableSpec, cell_profiles, variables,
};
use murmel_engine::porous::mesh_porous::{Generator, TpmsType};
use murmel_engine::theme::Palette;
use serde_json::json;

use crate::app::MurmelApp;
use crate::panels::number;
use crate::porous_panel::{TYPES, slider, type_name};
use crate::style::color;

type Calls = Vec<(&'static str, serde_json::Value)>;

/// What is graded.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Part {
    #[default]
    Walls,
    Cells,
    Blend,
}

impl Part {
    fn key(self) -> &'static str {
        match self {
            Self::Walls => "walls",
            Self::Cells => "cells",
            Self::Blend => "blend",
        }
    }
}

/// The section's state.
#[derive(Clone, Debug, Default)]
pub struct GradingRows {
    pub part: Part,
    /// Open the section and scroll to it on the next frame.
    pub reveal: bool,
    /// Curves being dragged that take a moment to follow, so they reach
    /// the structure when the drag ends.
    pub held: Option<(Part, CurvesSpec)>,
    /// Walls and cells not graded yet: whether what is added first is a
    /// length (else a factor).
    pub sum: [bool; 2],
    /// The formulas being typed: what the structure had, and the text.
    pub texts: HashMap<String, (String, String)>,
}

const KINDS: [&str; 6] = ["none", "constant", "linear", "power", "smooth", "table"];

fn kind_of(p: Option<&ProfileSpec>) -> &'static str {
    match p {
        None => "none",
        Some(ProfileSpec::Constant(_)) => "constant",
        Some(ProfileSpec::Linear(_)) => "linear",
        Some(ProfileSpec::Power(_)) => "power",
        Some(ProfileSpec::Smooth(_)) => "smooth",
        Some(ProfileSpec::Table(_)) => "table",
    }
}

/// `v` to about a hundredth of `span`, so a drag gives numbers one would
/// type.
fn tidy(v: f64, span: f64) -> f64 {
    let digits = 2.0 - span.abs().max(1e-9).log10().floor();
    let m = 10f64.powf(digits);
    (v * m).round() / m
}

/// A measured length with four digits.
fn short(v: f64) -> String {
    let digits = 3.0 - v.abs().max(1e-12).log10().floor();
    let m = 10f64.powf(digits);
    number((v * m).round() / m)
}

/// The points of a profile that can be dragged.
fn points(p: &ProfileSpec, across: [f64; 2]) -> Vec<[f64; 2]> {
    match p {
        ProfileSpec::Constant(c) => vec![[0.5 * (across[0] + across[1]), c.value]],
        ProfileSpec::Linear(l) | ProfileSpec::Smooth(l) => {
            vec![[l.over[0], l.from], [l.over[1], l.to]]
        }
        ProfileSpec::Power(l) => vec![[l.over[0], l.from], [l.over[1], l.to]],
        ProfileSpec::Table(t) => t.points.clone(),
    }
}

/// The profile with its points moved.
fn with_points(p: &ProfileSpec, q: Vec<[f64; 2]>) -> ProfileSpec {
    let (Some(a), Some(b)) = (q.first().copied(), q.last().copied()) else {
        return p.clone();
    };
    let range = || RangeSpec {
        over: [a[0], b[0]],
        from: a[1],
        to: b[1],
    };
    match p {
        ProfileSpec::Constant(_) => ProfileSpec::Constant(ConstantSpec { value: a[1] }),
        ProfileSpec::Linear(_) => ProfileSpec::Linear(range()),
        ProfileSpec::Smooth(_) => ProfileSpec::Smooth(range()),
        ProfileSpec::Power(l) => ProfileSpec::Power(PowerSpec {
            over: [a[0], b[0]],
            from: a[1],
            to: b[1],
            exponent: l.exponent,
        }),
        ProfileSpec::Table(_) => ProfileSpec::Table(TableSpec { points: q }),
    }
}

/// The profile as another kind, as near to what it was as that kind can
/// come; `start` is what an axis without one begins with.
fn as_kind(p: Option<&ProfileSpec>, kind: &str, start: &RangeSpec) -> Option<ProfileSpec> {
    let range = match p {
        None => start.clone(),
        Some(ProfileSpec::Constant(c)) => RangeSpec {
            over: start.over,
            from: c.value,
            to: c.value,
        },
        Some(q) => {
            let q = points(q, start.over);
            match (q.first(), q.last()) {
                (Some(a), Some(b)) if a[0] < b[0] => RangeSpec {
                    over: [a[0], b[0]],
                    from: a[1],
                    to: b[1],
                },
                _ => start.clone(),
            }
        }
    };
    Some(match kind {
        "constant" => ProfileSpec::Constant(ConstantSpec {
            value: if p.is_none() { range.to } else { range.from },
        }),
        "linear" => ProfileSpec::Linear(range),
        "smooth" => ProfileSpec::Smooth(range),
        "power" => ProfileSpec::Power(PowerSpec {
            over: range.over,
            from: range.from,
            to: range.to,
            exponent: 2.0,
        }),
        "table" => ProfileSpec::Table(TableSpec {
            points: table_of(p.unwrap_or(&ProfileSpec::Linear(range)), start.over),
        }),
        _ => return None,
    })
}

/// A profile's values as a table: its ends, and three places between them
/// where it is bent.
fn table_of(p: &ProfileSpec, across: [f64; 2]) -> Vec<[f64; 2]> {
    let shape = p.profile();
    let ends = points(p, across);
    let (a, b) = match (p, ends.first(), ends.last()) {
        (ProfileSpec::Constant(_), ..) => (across[0], across[1]),
        (ProfileSpec::Table(_), ..) => return ends,
        (_, Some(a), Some(b)) => (a[0], b[0]),
        _ => return ends,
    };
    let bent = matches!(p, ProfileSpec::Power(_) | ProfileSpec::Smooth(_));
    let steps = if bent { 4 } else { 2 };
    let values = shape.range();
    let tall = (values[1] - values[0]).max(1e-6);
    (0..=steps)
        .map(|i| {
            let x = a + (b - a) * f64::from(i) / f64::from(steps);
            let inside = i > 0 && i < steps;
            let v = shape.at(x);
            if inside {
                [tidy(x, b - a), tidy(v, tall)]
            } else {
                [x, v]
            }
        })
        .collect()
}

/// A profile's values as lengths added to `base` where they were factors
/// on it, or the other way round.
fn converted(p: &ProfileSpec, base: f64, to: Combine) -> ProfileSpec {
    let v = |x: f64| {
        let y = match to {
            Combine::Sum => (x - 1.0) * base,
            Combine::Product => 1.0 + x / base,
        };
        (y * 1e4).round() / 1e4
    };
    match p {
        ProfileSpec::Constant(c) => ProfileSpec::Constant(ConstantSpec { value: v(c.value) }),
        _ => {
            let q = points(p, [0.0, 1.0]);
            with_points(p, q.iter().map(|q| [q[0], v(q[1])]).collect())
        }
    }
}

/// The same for a formula; twice gives the text back.
fn converted_formula(f: &str, base: f64, to: Combine) -> String {
    let sum = ("((".to_string(), format!(") - 1) * {base}"));
    let product = ("1 + (".to_string(), format!(") / {base}"));
    let (made, undone) = match to {
        Combine::Sum => (sum, product),
        Combine::Product => (product, sum),
    };
    f.strip_prefix(undone.0.as_str())
        .and_then(|x| x.strip_suffix(undone.1.as_str()))
        .map_or_else(|| format!("{}{f}{}", made.0, made.1), str::to_string)
}

fn each_mut(e: &mut EachSpec, i: usize) -> &mut Option<String> {
    match i {
        0 => &mut e.x,
        1 => &mut e.y,
        2 => &mut e.z,
        _ => &mut e.r,
    }
}

/// What a curve is drawn over and may hold.
struct Frame<'a> {
    /// The curve's name, for its points and boxes.
    name: &'a str,
    /// Where the structure runs along the axis.
    across: [f64; 2],
    /// The value that changes nothing.
    neutral: f64,
    /// What a sensible change of the value is.
    scale: f64,
    /// The values it may hold.
    limits: [f64; 2],
    /// What the mouse does, and the entry that takes a point away.
    tip: &'a str,
    remove: &'a str,
}

/// What a curve did this frame.
#[derive(Default)]
struct Moved {
    profile: Option<ProfileSpec>,
    dragging: bool,
}

/// The curve of a profile with its points to drag: double-click adds a
/// point and makes it a table, right-click offers to take one away; with
/// the focus on a point the arrow keys move it.
fn curve(ui: &mut Ui, colors: &Palette, f: &Frame, p: &ProfileSpec) -> Moved {
    let shape = p.profile();
    let q = points(p, f.across);
    let id = ui.scope_id().with(("porous-curve", f.name));
    // What the picture spans: held while a point is dragged, so it does
    // not run away under the pointer.
    let held: Option<[f64; 4]> = ui.data(|d| d.get_temp(id));
    let [x0, x1, y0, y1] = held.unwrap_or_else(|| {
        let (mut x0, mut x1) = (f.across[0], f.across[1]);
        let r = shape.range();
        let (mut y0, mut y1) = (r[0].min(f.neutral), r[1].max(f.neutral));
        for a in &q {
            x0 = x0.min(a[0]);
            x1 = x1.max(a[0]);
        }
        let pad = 0.25 * (y1 - y0).max(f.scale);
        y0 = (y0 - pad).max(f.limits[0]);
        y1 = (y1 + pad).min(f.limits[1]);
        [x0, x1.max(x0 + 1e-9), y0, y1.max(y0 + 1e-9)]
    });
    let secondary = color(colors.text_secondary);
    let size = vec2(ui.available_width().clamp(180.0, 420.0), 104.0);
    let (outer, back) = ui.allocate_exact_size(size, Sense::click());
    back.widget_info(|| WidgetInfo::labeled(egui::Role::Image, true, f.name));
    // Clear of the panel's scroll bar, which would take the last point's
    // drag.
    let plot = Rect::from_min_max(outer.min + vec2(38.0, 7.0), outer.max - vec2(18.0, 18.0));
    let at = |a: [f64; 2]| {
        let t = (a[0] - x0) / (x1 - x0);
        let u = (a[1] - y0) / (y1 - y0);
        pos2(
            egui::lerp(plot.x_range(), t as f32),
            egui::lerp(plot.bottom()..=plot.top(), u as f32),
        )
    };
    let of = |s: Pos2| {
        let t = f64::from((s.x - plot.left()) / plot.width());
        let u = f64::from((plot.bottom() - s.y) / plot.height());
        [x0 + t * (x1 - x0), y0 + u * (y1 - y0)]
    };
    let paint = ui.painter();
    paint.rect(
        plot,
        2.0,
        color(colors.bg_app),
        Stroke::new(1.0, color(colors.line)),
        egui::StrokeKind::Outside,
    );
    let level = at([x0, f.neutral]).y;
    paint.extend(egui::Shape::dashed_line(
        &[pos2(plot.left(), level), pos2(plot.right(), level)],
        Stroke::new(1.0, secondary.gamma_multiply(0.6)),
        4.0,
        4.0,
    ));
    let font = egui::FontId::proportional(10.0);
    for (y, value) in [(plot.top(), y1), (plot.bottom(), y0)] {
        let text = number(value);
        let place = pos2(plot.left() - 5.0, y);
        paint.text(
            place,
            egui::Align2::RIGHT_CENTER,
            text,
            font.clone(),
            secondary,
        );
    }
    for (x, value, align) in [
        (plot.left(), x0, egui::Align2::LEFT_TOP),
        (plot.right(), x1, egui::Align2::RIGHT_TOP),
    ] {
        let place = pos2(x, plot.bottom() + 4.0);
        paint.text(place, align, number(value), font.clone(), secondary);
    }
    let accent = color(colors.accent);
    let columns = (plot.width() / 2.0).ceil().max(2.0) as usize;
    let mut places: Vec<f64> = (0..=columns)
        .map(|i| x0 + (x1 - x0) * i as f64 / columns as f64)
        .chain(q.iter().map(|a| a[0]))
        .collect();
    places.sort_by(f64::total_cmp);
    let line: Vec<Pos2> = places.iter().map(|&x| at([x, shape.at(x)])).collect();
    paint
        .with_clip_rect(plot.expand(1.5))
        .add(egui::Shape::line(line, Stroke::new(1.8, accent)));

    let mut out = Moved::default();
    let table = matches!(p, ProfileSpec::Table(_));
    let single = matches!(p, ProfileSpec::Constant(_));
    let least = 1e-3 * (x1 - x0);
    for (i, a) in q.iter().enumerate() {
        let centre = at(*a);
        let r = ui.interact(
            Rect::from_center_size(centre, vec2(18.0, 18.0)),
            id.with(i),
            Sense::click_and_drag(),
        );
        let name = format!("{}: {} · {}", f.name, i + 1, number(a[0]));
        r.widget_info(|| WidgetInfo::slider(true, a[1], &name));
        let mut to = *a;
        if r.dragged()
            && let Some(s) = r.interact_pointer_pos()
        {
            out.dragging = true;
            to = of(s);
            // The ends of the structure hold a point that comes near.
            for end in f.across {
                if (to[0] - end).abs() < 0.015 * (x1 - x0) {
                    to[0] = end;
                }
            }
        }
        if r.has_focus() {
            ui.memory_mut(|m| {
                m.set_focus_lock_filter(
                    r.id,
                    EventFilter {
                        horizontal_arrows: true,
                        vertical_arrows: true,
                        ..Default::default()
                    },
                )
            });
            let steps = ui.input(|i| {
                let k = |k| f64::from(i.num_presses(k) as u32);
                [
                    k(Key::ArrowRight) - k(Key::ArrowLeft),
                    k(Key::ArrowUp) - k(Key::ArrowDown),
                ]
            });
            to[0] += 0.02 * steps[0] * (x1 - x0);
            to[1] += 0.02 * steps[1] * (y1 - y0);
        }
        if to != *a {
            let inner = |k: usize| q.get(k).map(|b| b[0]);
            let before = i.checked_sub(1).and_then(inner).map_or(x0, |b| b + least);
            let after = inner(i + 1).map_or(x1, |b| b - least);
            let ends = f.across.contains(&to[0]);
            to[0] = if single {
                a[0]
            } else if ends {
                to[0].clamp(before, after.max(before))
            } else {
                tidy(to[0], x1 - x0).clamp(before, after.max(before))
            };
            to[1] = tidy(to[1], y1 - y0).clamp(y0.max(f.limits[0]), y1.min(f.limits[1]));
            let mut moved = q.clone();
            moved[i] = to;
            out.profile = Some(with_points(p, moved)).filter(|n| n != p);
        }
        let lit = r.hovered() || r.dragged() || r.has_focus();
        let ring = if lit {
            colors.text_primary
        } else {
            colors.bg_panel
        };
        ui.painter().circle(
            centre,
            if lit { 5.5 } else { 4.5 },
            accent,
            Stroke::new(1.5, color(ring)),
        );
        if table && q.len() > 2 {
            r.context_menu(|ui| {
                if ui.button(f.remove).clicked() {
                    let mut left = q.clone();
                    left.remove(i);
                    out.profile = Some(with_points(p, left));
                    ui.close();
                }
            });
        }
        if !r.dragged() {
            r.on_hover_text(format!("{}: {}", number(a[0]), number(a[1])));
        }
    }
    if back.double_clicked()
        && let Some(s) = back.interact_pointer_pos().filter(|s| plot.contains(*s))
        && q.len() < MAX_POINTS
    {
        let new = of(s);
        let mut all = table_of(p, f.across);
        // A point beside one that is there moves that one.
        all.retain(|a| (a[0] - new[0]).abs() > 0.02 * (x1 - x0));
        all.push([
            tidy(new[0], x1 - x0),
            tidy(new[1], y1 - y0).clamp(f.limits[0], f.limits[1]),
        ]);
        all.sort_by(|a, b| a[0].total_cmp(&b[0]));
        out.profile = Some(ProfileSpec::Table(TableSpec { points: all }));
    }
    back.on_hover_text(f.tip);
    ui.data_mut(|d| {
        if out.dragging {
            d.insert_temp(id, [x0, x1, y0, y1]);
        } else if held.is_some() {
            d.remove::<[f64; 4]>(id);
        }
    });
    out
}

/// A number box named `name`; whether it changed.
fn value(ui: &mut Ui, name: String, x: &mut f64, speed: f64, limits: [f64; 2]) -> egui::Response {
    let r = ui.add(
        egui::DragValue::new(x)
            .speed(speed)
            .range(limits[0]..=limits[1])
            .clamp_existing_to_range(false)
            .max_decimals(4),
    );
    r.widget_info(|| WidgetInfo::labeled(egui::Role::SpinButton, true, name.as_str()));
    r
}

impl MurmelApp {
    /// Open the panel at its grading section.
    pub(crate) fn open_porous_grading(&mut self) {
        self.porous.open = true;
        self.porous.grading.reveal = true;
    }

    /// The numbers of a profile as boxes.
    fn porous_profile_numbers(&self, ui: &mut Ui, f: &Frame, p: &ProfileSpec) -> Moved {
        let mut out = Moved::default();
        let wide = f.across[1] - f.across[0];
        let everywhere = [f64::NEG_INFINITY, f64::INFINITY];
        let mut q = points(p, f.across);
        let mut next = p.clone();
        let mut boxed = |ui: &mut Ui, name: String, x: &mut f64, speed: f64, limits| {
            let r = value(ui, name, x, speed, limits);
            out.dragging |= r.dragged();
            r.changed()
        };
        if let ProfileSpec::Table(_) = p {
            let mut gone = None;
            let mut changed = false;
            egui::Grid::new(("porous-points", f.name))
                .num_columns(3)
                .show(ui, |ui| {
                    ui.label(self.i18n.tr("porous-grade-at"));
                    ui.label(self.i18n.tr("porous-grade-value"));
                    ui.end_row();
                    let old = q.clone();
                    for (i, a) in q.iter_mut().enumerate() {
                        let n = i + 1;
                        let place = format!("{}: {n} {}", f.name, self.i18n.tr("porous-grade-at"));
                        let least = 1e-3 * wide;
                        let near = [
                            i.checked_sub(1)
                                .map_or(everywhere[0], |k| old[k][0] + least),
                            old.get(n).map_or(everywhere[1], |b| b[0] - least),
                        ];
                        changed |= boxed(ui, place, &mut a[0], wide / 300.0, near);
                        let name =
                            format!("{}: {n} {}", f.name, self.i18n.tr("porous-grade-value"));
                        changed |= boxed(ui, name, &mut a[1], f.scale / 200.0, f.limits);
                        if old.len() > 2 {
                            let r = ui.small_button("×").on_hover_text(f.remove);
                            let name = format!("{}: {} {n}", f.remove, f.name);
                            r.widget_info(|| {
                                WidgetInfo::labeled(egui::Role::Button, true, name.as_str())
                            });
                            if r.clicked() {
                                gone = Some(i);
                            }
                        }
                        ui.end_row();
                    }
                });
            if let Some(i) = gone {
                q.remove(i);
                changed = true;
            }
            if q.len() < MAX_POINTS {
                let r = ui.small_button(self.i18n.tr("porous-grade-point-add"));
                let name = format!("{}: {}", self.i18n.tr("porous-grade-point-add"), f.name);
                r.widget_info(|| WidgetInfo::labeled(egui::Role::Button, true, name.as_str()));
                if r.clicked() {
                    // In the middle of the widest gap, on the line.
                    let widest = q
                        .windows(2)
                        .enumerate()
                        .max_by(|a, b| (a.1[1][0] - a.1[0][0]).total_cmp(&(b.1[1][0] - b.1[0][0])))
                        .map(|(i, w)| (i + 1, 0.5 * (w[0][0] + w[1][0])));
                    if let Some((i, x)) = widest {
                        q.insert(i, [x, p.profile().at(x)]);
                        changed = true;
                    }
                }
            }
            if changed {
                next = with_points(p, q);
            }
        } else if let ProfileSpec::Constant(c) = p {
            ui.horizontal(|ui| {
                ui.label(self.i18n.tr("porous-grade-value"));
                let mut x = c.value;
                let name = format!("{}: {}", f.name, self.i18n.tr("porous-grade-value"));
                if boxed(ui, name, &mut x, f.scale / 200.0, f.limits) {
                    next = ProfileSpec::Constant(ConstantSpec { value: x });
                }
            });
        } else if q.len() == 2 {
            let mut changed = false;
            ui.horizontal_wrapped(|ui| {
                for (i, key) in ["porous-grade-from", "porous-grade-to"]
                    .into_iter()
                    .enumerate()
                {
                    let label = self.i18n.tr(key);
                    ui.label(&label);
                    let name = format!("{}: {label}", f.name);
                    changed |= boxed(ui, name, &mut q[i][1], f.scale / 200.0, f.limits);
                    let at = self.i18n.tr("porous-grade-at");
                    ui.label(&at);
                    let other = q[1 - i][0];
                    let near = if i == 0 {
                        [everywhere[0], other - 1e-3 * wide]
                    } else {
                        [other + 1e-3 * wide, everywhere[1]]
                    };
                    let name = format!("{}: {label} {at}", f.name);
                    changed |= boxed(ui, name, &mut q[i][0], wide / 300.0, near);
                }
                next = with_points(p, q.clone());
                if let ProfileSpec::Power(l) = &mut next {
                    let label = self.i18n.tr("porous-grade-exponent");
                    ui.label(&label);
                    let name = format!("{}: {label}", f.name);
                    changed |= boxed(ui, name, &mut l.exponent, 0.02, [0.05, 20.0]);
                }
            });
            if !changed {
                next = p.clone();
            }
        }
        out.profile = Some(next).filter(|n| n != p);
        out
    }

    /// The curves along the axes of `along` and what they became; whether
    /// one is being dragged.
    fn porous_curves(
        &self,
        ui: &mut Ui,
        colors: &Palette,
        c: &CurvesSpec,
        part: Part,
        along: &[Along],
    ) -> (Option<CurvesSpec>, bool) {
        let mut next = c.clone();
        let mut dragging = false;
        let what = self.i18n.tr(&format!("porous-grade-{}", part.key()));
        let tip = self.i18n.tr("porous-grade-curve-tip");
        let remove = self.i18n.tr("porous-grade-point-remove");
        for a in along {
            let now = c.profiles()[a.axis];
            let kind = kind_of(now);
            let axis = self
                .i18n
                .tr(&format!("porous-grade-along-{}", AXES[a.axis]));
            let name = format!("{what}: {axis}");
            ui.push_id(("porous-along", a.axis), |ui| {
                ui.horizontal(|ui| {
                    ui.label(&axis);
                    let shown = self.i18n.tr(&format!("porous-grade-kind-{kind}"));
                    let full = format!("{name}: {shown}");
                    egui::ComboBox::from_id_salt("porous-kind")
                        .selected_text(shown)
                        .show_ui(ui, |ui| {
                            for k in KINDS {
                                let text = self.i18n.tr(&format!("porous-grade-kind-{k}"));
                                if ui.selectable_label(kind == k, text).clicked() && kind != k {
                                    *next.profile_mut(a.axis) = as_kind(now, k, &a.start);
                                }
                            }
                        })
                        .response
                        .widget_info(|| {
                            WidgetInfo::labeled(egui::Role::ComboBox, true, full.as_str())
                        });
                });
                let Some(p) = now else { return };
                let frame = Frame {
                    name: &name,
                    across: a.start.over,
                    neutral: a.neutral,
                    scale: a.scale,
                    limits: a.limits,
                    tip: &tip,
                    remove: &remove,
                };
                for m in [
                    curve(ui, colors, &frame, p),
                    self.porous_profile_numbers(ui, &frame, p),
                ] {
                    dragging |= m.dragging;
                    if let Some(p) = m.profile {
                        *next.profile_mut(a.axis) = Some(p);
                    }
                }
            });
        }
        (Some(next).filter(|n| n != c), dragging)
    }

    /// A formula's field with Apply; the new text once it is applied
    /// (`None` for an empty one).
    fn porous_formula_row(
        &self,
        ui: &mut Ui,
        texts: &mut HashMap<String, (String, String)>,
        name: &str,
        label: &str,
        now: Option<&str>,
        hint: &str,
    ) -> Option<Option<String>> {
        let now = now.unwrap_or_default();
        let (of, text) = texts
            .entry(name.to_string())
            .or_insert_with(|| (now.to_string(), now.to_string()));
        if of != now {
            *of = now.to_string();
            *text = now.to_string();
        }
        let mut apply = false;
        ui.horizontal(|ui| {
            if !label.is_empty() {
                ui.label(label);
            }
            let wide = (ui.available_width() - 64.0).max(120.0);
            let r = ui.add(
                egui::TextEdit::singleline(text)
                    .font(egui::TextStyle::Monospace)
                    .hint_text(hint)
                    .desired_width(wide),
            );
            r.widget_info(|| WidgetInfo::labeled(egui::Role::TextInput, true, name));
            apply = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            let b = ui.add_enabled(
                text.trim() != now,
                egui::Button::new(self.i18n.tr("porous-formula-apply")).small(),
            );
            let full = format!("{}: {name}", self.i18n.tr("porous-formula-apply"));
            b.widget_info(|| {
                WidgetInfo::labeled(egui::Role::Button, text.trim() != now, full.as_str())
            });
            apply |= b.clicked();
        });
        let text = text.trim();
        (apply && text != now).then(|| (!text.is_empty()).then(|| text.to_string()))
    }

    /// The formula rows: one, or for the cells one for all axes or one
    /// for each.
    fn porous_formulas(
        &self,
        ui: &mut Ui,
        texts: &mut HashMap<String, (String, String)>,
        c: &CurvesSpec,
        part: Part,
        axes: &[usize],
        housed: bool,
    ) -> Option<CurvesSpec> {
        let mut next = c.clone();
        let what = self.i18n.tr(&format!("porous-grade-{}", part.key()));
        let label = self.i18n.tr("porous-grade-formula");
        let hint = match (part, c.combine, housed) {
            (Part::Blend, _, true) => "smoothstep(0, 10, d_housing)",
            (Part::Blend, _, false) => "smoothstep(0, 10, z)",
            (_, Combine::Product, true) => "1 + 0.5 * exp(-d_housing / 2)",
            (_, Combine::Product, false) => "1 + 0.3 * sin(z / 3)",
            (_, Combine::Sum, true) => "0.2 * exp(-d_housing / 2)",
            (_, Combine::Sum, false) => "0.1 * sin(z / 3)",
        };
        let each = match &c.formula {
            Some(FormulaSpec::Each(e)) => Some(e.clone()),
            _ => None,
        };
        if part == Part::Cells {
            ui.horizontal(|ui| {
                ui.label(&label);
                for (is, key) in [
                    (each.is_none(), "porous-grade-formula-one"),
                    (each.is_some(), "porous-grade-formula-each"),
                ] {
                    if ui.selectable_label(is, self.i18n.tr(key)).clicked() && !is {
                        next.formula = Some(match &c.formula {
                            Some(FormulaSpec::Each(e)) => FormulaSpec::One(
                                [&e.x, &e.y, &e.z, &e.r]
                                    .into_iter()
                                    .flatten()
                                    .next()
                                    .cloned()
                                    .unwrap_or_default(),
                            ),
                            one => {
                                let text = match one {
                                    Some(FormulaSpec::One(t)) => Some(t.clone()),
                                    _ => None,
                                };
                                let mut e = EachSpec::default();
                                for &i in axes {
                                    *each_mut(&mut e, i) = text.clone();
                                }
                                FormulaSpec::Each(e)
                            }
                        });
                    }
                }
            });
        }
        if let Some(mut e) = each {
            for &i in axes {
                let axis = self.i18n.tr(&format!("porous-grade-along-{}", AXES[i]));
                let name = format!("{what}: {label} {axis}");
                let slot = each_mut(&mut e, i);
                if let Some(t) =
                    self.porous_formula_row(ui, texts, &name, &axis, slot.as_deref(), hint)
                {
                    *slot = t;
                    next.formula = Some(FormulaSpec::Each(e.clone()));
                }
            }
        } else {
            if part != Part::Cells {
                ui.label(&label);
            }
            let now = match &c.formula {
                Some(FormulaSpec::One(t)) => Some(t.as_str()),
                _ => None,
            };
            let name = format!("{what}: {label}");
            if let Some(t) = self.porous_formula_row(ui, texts, &name, "", now, hint) {
                next.formula = t.map(FormulaSpec::One);
            }
        }
        Some(next).filter(|n| n != c)
    }

    /// Curves and formulas of one graded quantity; pushes the change.
    #[allow(clippy::too_many_arguments)]
    fn porous_quantity(
        &self,
        ui: &mut Ui,
        s: &Porous,
        g: &mut GradingRows,
        c: &CurvesSpec,
        part: Part,
        along: &[Along],
        put: impl Fn(Option<CurvesSpec>) -> GradeChange,
        calls: &mut Calls,
    ) {
        let colors = self.palette(ui.ctx()).clone();
        // A size by formula is solved in the whole part, which takes a
        // moment: such curves reach the structure when the drag ends.
        let slow = part == Part::Cells && c.formula.is_some();
        let held = g.held.take().filter(|h| slow && h.0 == part).map(|h| h.1);
        let shown = held.as_ref().unwrap_or(c);
        let (moved, dragging) = self.porous_curves(ui, &colors, shown, part, along);
        let axes: Vec<usize> = along.iter().map(|a| a.axis).collect();
        let typed =
            self.porous_formulas(ui, &mut g.texts, c, part, &axes, s.file.housing.is_some());
        let next = moved.or_else(|| held.clone());
        if slow && dragging {
            g.held = next.map(|n| (part, n));
            return;
        }
        if let Some(n) = typed.or(next).filter(|n| n != c) {
            let n = (!n.is_empty()).then_some(n);
            calls.push(("porous.grade", json!(put(n))));
        }
    }

    pub(crate) fn porous_grading_rows(
        &self,
        ui: &mut Ui,
        s: &Porous,
        g: &mut GradingRows,
        formula: &str,
        calls: &mut Calls,
    ) {
        let Some(zone) = s.file.zones.get(s.zone) else {
            return;
        };
        let reveal = std::mem::take(&mut g.reveal);
        let graded = zone.grade.is_some();
        let title = self.i18n.tr("porous-grading");
        let head = if graded {
            format!("{title} · {}", self.i18n.tr("porous-grading-on"))
        } else {
            title
        };
        let r = egui::CollapsingHeader::new(RichText::new(head).strong())
            .id_salt("porous-grading")
            .default_open(graded)
            .open(reveal.then_some(true))
            .show(ui, |ui| self.porous_grading_body(ui, s, g, formula, calls));
        if reveal {
            r.header_response.scroll_to_me(Some(egui::Align::TOP));
        }
    }

    fn porous_grading_body(
        &self,
        ui: &mut Ui,
        s: &Porous,
        g: &mut GradingRows,
        formula: &str,
        calls: &mut Calls,
    ) {
        let (Some(zone), Some(gen_)) = (s.file.zones.get(s.zone), s.generator()) else {
            return;
        };
        let colors = self.palette(ui.ctx()).clone();
        let secondary = color(colors.text_secondary);
        let grade = zone.grade.clone().unwrap_or_default();
        let tpms = match &zone.generator {
            GeneratorSpec::Tpms(t) => Some(t),
            GeneratorSpec::Honeycomb(_) => None,
        };
        if tpms.is_none() && g.part == Part::Blend {
            g.part = Part::Walls;
        }
        ui.horizontal(|ui| {
            for part in [Part::Walls, Part::Cells, Part::Blend] {
                if part == Part::Blend && tpms.is_none() {
                    continue;
                }
                let is = match part {
                    Part::Walls => grade.thickness.is_some(),
                    Part::Cells => grade.cell.is_some(),
                    Part::Blend => grade.blend.is_some(),
                };
                let mut text = RichText::new(self.i18n.tr(&format!("porous-grade-{}", part.key())));
                if is {
                    text = text.strong();
                }
                let tip = self.i18n.tr(&format!("porous-grade-{}-tip", part.key()));
                if ui
                    .selectable_label(g.part == part, text)
                    .on_hover_text(tip)
                    .clicked()
                {
                    g.part = part;
                }
            }
        });
        let extent = s.extent().unwrap_or([[0.0, 1.0]; 4]);
        let around = zone.frame.as_ref().and_then(|f| f.cylindrical);
        match g.part {
            Part::Walls => self.porous_wall_rows(ui, s, g, gen_, extent, calls),
            Part::Cells => {
                self.porous_around_row(
                    ui,
                    gen_,
                    extent,
                    around.map(|a| a.around),
                    &grade.cell,
                    calls,
                );
                self.porous_cell_rows(ui, s, g, gen_, extent, around.is_some(), calls);
            }
            Part::Blend => {
                if let Some(t) = tpms {
                    self.porous_blend_rows(ui, s, g, t.kind, t.form, formula, extent, calls);
                }
            }
        }
        let names: Vec<String> = variables(s.structure.housing.as_ref(), &s.file.datums)
            .into_iter()
            .filter(|n| n != "d_housing" || s.file.housing.is_some())
            .collect();
        ui.label(
            RichText::new(
                self.i18n
                    .tr_args("porous-grade-names", &[("names", names.join(", ").into())]),
            )
            .small()
            .color(secondary),
        )
        .on_hover_text(self.i18n.tr("porous-grade-names-tip"));
        self.porous_datum_rows(ui, s, calls);
        self.porous_graded_lines(ui, s, &colors);
        if s.zone().is_some_and(|z| !z.is_plain())
            && ui
                .button(self.i18n.tr("porous-grade-none"))
                .on_hover_text(self.i18n.tr("porous-grade-none-tip"))
                .clicked()
        {
            calls.push((
                "porous.grade",
                json!({"thickness": null, "cell": null, "blend": null, "around": null}),
            ));
        }
    }

    /// Whether the numbers are factors or lengths; the curves in the
    /// other way when switched.
    fn porous_combine(
        &self,
        ui: &mut Ui,
        c: &CurvesSpec,
        bases: &[(usize, f64)],
    ) -> Option<CurvesSpec> {
        let mut out = None;
        ui.horizontal(|ui| {
            ui.label(self.i18n.tr("porous-grade-combine"));
            for to in [Combine::Product, Combine::Sum] {
                let is = c.combine == to;
                let text = self.i18n.tr(&format!("porous-grade-combine-{}", to.name()));
                let tip = self
                    .i18n
                    .tr(&format!("porous-grade-combine-{}-tip", to.name()));
                if ui.selectable_label(is, text).on_hover_text(tip).clicked() && !is {
                    let mut n = CurvesSpec {
                        combine: to,
                        ..CurvesSpec::default()
                    };
                    for &(i, base) in bases {
                        *n.profile_mut(i) = c.profiles()[i].map(|p| converted(p, base, to));
                    }
                    let same = bases.windows(2).all(|w| w[0].1 == w[1].1);
                    n.formula = match &c.formula {
                        Some(FormulaSpec::One(f)) if same => {
                            let base = bases.first().map_or(1.0, |b| b.1);
                            Some(FormulaSpec::One(converted_formula(f, base, to)))
                        }
                        Some(f) => {
                            let mut e = EachSpec::default();
                            for &(i, base) in bases {
                                let text = match f {
                                    FormulaSpec::One(t) => Some(t),
                                    FormulaSpec::Each(o) => [&o.x, &o.y, &o.z, &o.r][i].as_ref(),
                                };
                                *each_mut(&mut e, i) = text.map(|t| converted_formula(t, base, to));
                            }
                            Some(FormulaSpec::Each(e))
                        }
                        None => None,
                    };
                    out = Some(n);
                }
            }
        });
        out
    }

    fn porous_wall_rows(
        &self,
        ui: &mut Ui,
        s: &Porous,
        g: &mut GradingRows,
        gen_: &Generator,
        extent: [[f64; 2]; 4],
        calls: &mut Calls,
    ) {
        let Some(zone) = s.file.zones.get(s.zone) else {
            return;
        };
        let form = match &zone.generator {
            GeneratorSpec::Tpms(t) => t.form,
            GeneratorSpec::Honeycomb(_) => FormName::Sheet,
        };
        if form == FormName::Surface {
            ui.label(self.i18n.tr("porous-grade-no-wall"));
            return;
        }
        let period = smallest_period(gen_);
        // A network has no wall of its own to be a factor on.
        let wall = wall_of(gen_);
        let grade = zone.grade.clone().unwrap_or_default();
        let mut c = grade.thickness.unwrap_or_default();
        let change = |c: Option<CurvesSpec>| GradeChange {
            thickness: Some(c),
            ..GradeChange::default()
        };
        match wall {
            Some(wall) => {
                if c.is_empty() && g.sum[0] {
                    c.combine = Combine::Sum;
                }
                let bases: Vec<(usize, f64)> = (0..4).map(|i| (i, wall)).collect();
                if let Some(n) = self.porous_combine(ui, &c, &bases) {
                    if n.is_empty() {
                        // Nothing to convert yet: what is added next is
                        // of the way chosen.
                        g.sum[0] = n.combine == Combine::Sum;
                    } else {
                        calls.push(("porous.grade", json!(change(Some(n)))));
                    }
                }
            }
            None => {
                c.combine = Combine::Sum;
                ui.label(self.i18n.tr("porous-grade-network"));
            }
        }
        let sum = c.combine == Combine::Sum;
        let base = wall.unwrap_or(0.1 * period);
        let along: Vec<Along> = (0..4)
            .map(|i| Along::length(i, extent[i], base, sum, [1.0, 1.5]))
            .collect();
        self.porous_quantity(ui, s, g, &c, Part::Walls, &along, change, calls);
    }

    /// Whether whole cells go round the z axis, and how many.
    fn porous_around_row(
        &self,
        ui: &mut Ui,
        gen_: &Generator,
        extent: [[f64; 2]; 4],
        around: Option<u32>,
        cell: &Option<CurvesSpec>,
        calls: &mut Calls,
    ) {
        ui.horizontal(|ui| {
            let label = self.i18n.tr("porous-grade-around");
            let mut on = around.is_some();
            if ui
                .checkbox(&mut on, &label)
                .on_hover_text(self.i18n.tr("porous-grade-around-tip"))
                .changed()
            {
                // Cells as wide as they are deep halfway out; the curve
                // along x is then the one along r.
                let cell_x = gen_.period()[0].unwrap_or(1.0);
                let n = (std::f64::consts::PI * extent[3][1] / cell_x).round();
                let cell = cell.clone().map(|mut c| {
                    let (from, to) = if on { (0, 3) } else { (3, 0) };
                    let p = c.profile_mut(from).take();
                    *c.profile_mut(1) = None;
                    *c.profile_mut(to) = p;
                    if let Some(FormulaSpec::Each(e)) = &mut c.formula {
                        let t = each_mut(e, from).take();
                        e.y = None;
                        *each_mut(e, to) = t;
                    }
                    c
                });
                let change = GradeChange {
                    around: Some(on.then_some(n.clamp(3.0, 2000.0) as u32)),
                    cell: cell.map(Some),
                    ..GradeChange::default()
                };
                calls.push(("porous.grade", json!(change)));
            }
            if let Some(n) = around {
                let mut x = f64::from(n);
                let r = value(
                    ui,
                    self.i18n.tr("porous-grade-around-number"),
                    &mut x,
                    0.1,
                    [3.0, f64::from(MAX_AROUND)],
                );
                if r.changed() && x.round() != f64::from(n) {
                    calls.push(("porous.grade", json!({"around": x.round() as u32})));
                }
            }
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn porous_cell_rows(
        &self,
        ui: &mut Ui,
        s: &Porous,
        g: &mut GradingRows,
        gen_: &Generator,
        extent: [[f64; 2]; 4],
        around: bool,
        calls: &mut Calls,
    ) {
        let Some(zone) = s.file.zones.get(s.zone) else {
            return;
        };
        let mut c = zone
            .grade
            .as_ref()
            .and_then(|g| g.cell.clone())
            .unwrap_or_default();
        let period = gen_.period();
        let bases: Vec<(usize, f64)> = cell_profiles(gen_, around)
            .into_iter()
            .map(|(axis, profile)| (profile, period[axis].unwrap_or(1.0)))
            .collect();
        let change = |c: Option<CurvesSpec>| GradeChange {
            cell: Some(c),
            ..GradeChange::default()
        };
        if c.is_empty() && g.sum[1] {
            c.combine = Combine::Sum;
        }
        if let Some(n) = self.porous_combine(ui, &c, &bases) {
            if n.is_empty() {
                g.sum[1] = n.combine == Combine::Sum;
            } else {
                calls.push(("porous.grade", json!(change(Some(n)))));
            }
        }
        let sum = c.combine == Combine::Sum;
        let along: Vec<Along> = bases
            .iter()
            .map(|&(i, base)| Along::length(i, extent[i], base, sum, [1.0, 0.6]))
            .collect();
        self.porous_quantity(ui, s, g, &c, Part::Cells, &along, change, calls);
    }

    /// The second type and its weight.
    #[allow(clippy::too_many_arguments)]
    fn porous_blend_rows(
        &self,
        ui: &mut Ui,
        s: &Porous,
        g: &mut GradingRows,
        first: TpmsType,
        form: FormName,
        formula: &str,
        extent: [[f64; 2]; 4],
        calls: &mut Calls,
    ) {
        let now = s
            .file
            .zones
            .get(s.zone)
            .and_then(|z| z.grade.as_ref())
            .and_then(|g| g.blend.clone());
        let along: Vec<Along> = (0..4)
            .map(|i| Along {
                axis: i,
                start: RangeSpec {
                    over: extent[i],
                    from: 0.0,
                    to: 1.0,
                },
                neutral: 0.0,
                scale: 1.0,
                limits: [0.0, 1.0],
            })
            .collect();
        let change = |b: Option<BlendSpec>| GradeChange {
            blend: Some(b),
            ..GradeChange::default()
        };
        ui.horizontal(|ui| {
            let label = self.i18n.tr("porous-grade-second");
            ui.label(&label);
            let shown = match &now {
                Some(b) => self.i18n.tr(&format!("porous-type-{}", type_name(b.kind))),
                None => self.i18n.tr("porous-grade-kind-none"),
            };
            let name = format!("{label}: {shown}");
            egui::ComboBox::from_id_salt("porous-second")
                .selected_text(shown)
                .show_ui(ui, |ui| {
                    let none = self.i18n.tr("porous-grade-kind-none");
                    if ui.selectable_label(now.is_none(), none).clicked() && now.is_some() {
                        calls.push(("porous.grade", json!(change(None))));
                    }
                    for k in TYPES.iter().filter(|k| **k != type_name(first)) {
                        let is = now.as_ref().is_some_and(|b| type_name(b.kind) == *k);
                        let text = self.i18n.tr(&format!("porous-type-{k}"));
                        if ui.selectable_label(is, text).clicked() && !is {
                            // Across the longest way, until told otherwise.
                            let far = |i: &usize| extent[*i][1] - extent[*i][0];
                            let long = (0..3).max_by(|a, b| far(a).total_cmp(&far(b))).unwrap_or(2);
                            let mut start = CurvesSpec::default();
                            *start.profile_mut(long) =
                                Some(ProfileSpec::Linear(along[long].start.clone()));
                            let weight = now.as_ref().map_or(start, |b| b.weight.clone());
                            let mut blend = json!({"type": k, "weight": weight});
                            if *k == "formula" {
                                blend["formula"] = json!(formula);
                            }
                            calls.push(("porous.grade", json!({ "blend": blend })));
                        }
                    }
                })
                .response
                .widget_info(|| WidgetInfo::labeled(egui::Role::ComboBox, true, name.as_str()));
        });
        let Some(b) = now else { return };
        if b.kind == TpmsType::Formula {
            let name = self.i18n.tr("porous-grade-second-formula");
            let shown = self.i18n.tr("porous-formula");
            let old = b.formula.as_deref();
            if let Some(Some(t)) =
                self.porous_formula_row(ui, &mut g.texts, &name, &shown, old, formula)
            {
                let b = BlendSpec {
                    formula: Some(t),
                    ..b.clone()
                };
                calls.push(("porous.grade", json!(change(Some(b)))));
            }
        }
        if form == FormName::Network {
            let mut x = b.level.unwrap_or(0.0);
            let label = self.i18n.tr("porous-grade-second-level");
            if slider(ui, label, &mut x, -1.2..=1.2, false) {
                let b = BlendSpec {
                    level: Some(x),
                    ..b.clone()
                };
                calls.push(("porous.grade", json!(change(Some(b)))));
            }
        }
        ui.label(self.i18n.tr("porous-grade-weight"));
        let put = |w: Option<CurvesSpec>| {
            // Without a weight there is no second type.
            change(w.map(|weight| BlendSpec {
                weight,
                ..b.clone()
            }))
        };
        self.porous_quantity(ui, s, g, &b.weight, Part::Blend, &along, put, calls);
    }

    /// The named places formulas measure from.
    fn porous_datum_rows(&self, ui: &mut Ui, s: &Porous, calls: &mut Calls) {
        let old = &s.file.datums;
        let mut all = old.clone();
        // What a new one starts at: the middle of what is shown.
        let middle = s.corners().map_or([0.0; 3], |c| {
            [0, 1, 2].map(|k| {
                let sum: f64 = c.iter().map(|p| p[k]).sum();
                (sum / 8.0 * 1e3).round() / 1e3
            })
        });
        let along = s.zone().map_or([0.0, 0.0, 1.0], |z| z.frame.axes[2]);
        ui.horizontal(|ui| {
            ui.label(self.i18n.tr("porous-datums"))
                .on_hover_text(self.i18n.tr("porous-datums-tip"));
            ui.add_enabled_ui(old.len() < MAX_DATUMS, |ui| {
                for kind in ["point", "axis", "plane"] {
                    let label = self.i18n.tr(&format!("porous-datum-{kind}"));
                    let r = ui.small_button(&label);
                    let name = format!("{}: {label}", self.i18n.tr("porous-datum-add"));
                    r.widget_info(|| WidgetInfo::labeled(egui::Role::Button, true, name.as_str()));
                    if r.clicked() {
                        let name = (1..)
                            .map(|n| format!("{kind}_{n}"))
                            .find(|n| old.iter().all(|d| d.name != *n))
                            .unwrap_or_default();
                        all.push(DatumSpec {
                            name,
                            point: (kind == "point").then_some(middle),
                            axis: (kind == "axis").then_some(AxisSpec {
                                through: middle,
                                along,
                            }),
                            plane: (kind == "plane").then_some(PlaneSpec {
                                through: middle,
                                normal: along,
                            }),
                        });
                    }
                }
            });
        });
        let speed = s.extent().map_or(0.05, |e| (e[3][1] / 200.0).max(1e-4));
        let everywhere = [f64::NEG_INFINITY, f64::INFINITY];
        let mut gone = None;
        for (i, d) in all.iter_mut().enumerate() {
            let name = d.name.clone();
            let three = |ui: &mut Ui, key: &str, x: &mut [f64; 3], speed: f64| {
                let label = self.i18n.tr(key);
                ui.horizontal(|ui| {
                    ui.label(&label);
                    for (k, axis) in ["x", "y", "z"].into_iter().enumerate() {
                        let full = format!("{name}: {label} {axis}");
                        value(ui, full, &mut x[k], speed, everywhere);
                    }
                });
            };
            ui.horizontal(|ui| {
                ui.monospace(murmel_engine::porous::mesh_porous::grade::distance_name(
                    &name,
                ));
                let tip = self.i18n.tr("porous-datum-remove");
                let r = ui.small_button("×").on_hover_text(&tip);
                let full = format!("{tip}: {name}");
                r.widget_info(|| WidgetInfo::labeled(egui::Role::Button, true, full.as_str()));
                if r.clicked() {
                    gone = Some(i);
                }
            });
            if let Some(p) = &mut d.point {
                three(ui, "porous-datum-at", p, speed);
            }
            if let Some(a) = &mut d.axis {
                three(ui, "porous-datum-at", &mut a.through, speed);
                three(ui, "porous-datum-along", &mut a.along, 0.01);
            }
            if let Some(p) = &mut d.plane {
                three(ui, "porous-datum-at", &mut p.through, speed);
                three(ui, "porous-datum-normal", &mut p.normal, 0.01);
            }
        }
        if let Some(i) = gone {
            all.remove(i);
        }
        if all != *old {
            calls.push(("porous.grade", json!({ "datums": all })));
        }
    }

    /// What the grading gives, and what is not as it should be.
    fn porous_graded_lines(&self, ui: &mut Ui, s: &Porous, colors: &Palette) {
        let Some(r) = s.graded() else { return };
        let small = |t: String| RichText::new(t).small();
        let secondary = color(colors.text_secondary);
        let place = |at: [f64; 3]| at.map(short).join(", ");
        let network = wall_of_shown(s).is_none();
        let wall = if network {
            "porous-graded-struts"
        } else {
            "porous-graded-walls"
        };
        let round = s.zone().is_some_and(|z| z.around.is_some());
        let (x, y) = if round {
            ("porous-graded-cell-out", "porous-graded-cell-round")
        } else {
            ("porous-graded-cell-x", "porous-graded-cell-y")
        };
        for (key, span) in [
            (wall, &r.thickness),
            (x, &r.cell_x),
            (y, &r.cell_y),
            ("porous-graded-cell-z", &r.cell_z),
        ] {
            // What stays as set above needs no line.
            let Some(span) = span
                .as_ref()
                .filter(|s| s.max.value - s.min.value > 1e-6 * s.max.value.abs())
            else {
                continue;
            };
            let text = self.i18n.tr_args(
                key,
                &[
                    ("min", short(span.min.value).into()),
                    ("max", short(span.max.value).into()),
                ],
            );
            let tip = self.i18n.tr_args(
                "porous-graded-places",
                &[
                    ("min", place(span.min.at).into()),
                    ("max", place(span.max.at).into()),
                ],
            );
            ui.label(small(text).color(secondary)).on_hover_text(tip);
        }
        if let Some(m) = &r.farthest_from_asked {
            let text = self.i18n.tr_args(
                "porous-graded-miss",
                &[
                    ("asked", short(m.asked).into()),
                    ("got", short(m.got).into()),
                ],
            );
            ui.label(small(text).color(secondary))
                .on_hover_text(place(m.at));
        }
        for p in &r.problems {
            ui.label(small(p.clone()).color(color(colors.status_error)));
        }
    }
}

/// One axis a curve can run along.
struct Along {
    axis: usize,
    /// Where the structure runs, and the values a new curve starts with.
    start: RangeSpec,
    neutral: f64,
    scale: f64,
    limits: [f64; 2],
}

impl Along {
    /// For a length: factors on `base`, or with `sum` lengths added to it;
    /// `from` and `to` are the factors a new curve starts with.
    fn length(axis: usize, over: [f64; 2], base: f64, sum: bool, [from, to]: [f64; 2]) -> Self {
        let v = |f: f64| {
            if sum { tidy((f - 1.0) * base, base) } else { f }
        };
        Self {
            axis,
            start: RangeSpec {
                over,
                from: v(from),
                to: v(to),
            },
            neutral: if sum { 0.0 } else { 1.0 },
            scale: if sum { base } else { 1.0 },
            limits: [if sum { f64::NEG_INFINITY } else { 0.0 }, f64::INFINITY],
        }
    }
}

fn smallest_period(g: &Generator) -> f64 {
    g.period()
        .iter()
        .flatten()
        .fold(f64::INFINITY, |a, b| a.min(*b))
}

/// The wall of a sheet or a honeycomb.
fn wall_of(g: &Generator) -> Option<f64> {
    match g {
        Generator::Tpms(t) => match t.form {
            murmel_engine::porous::mesh_porous::tpms::Form::Sheet { wall } => Some(wall),
            _ => None,
        },
        Generator::Honeycomb(h) => Some(h.wall),
    }
}

fn wall_of_shown(s: &Porous) -> Option<f64> {
    s.generator().and_then(wall_of)
}
