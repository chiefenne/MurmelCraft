//! The Heal step of Prepare for meshing (PM-17, PM-18,
//! `docs/heal-and-problem-zones.md` section 3): step 1, before Patches
//! (the maintainer's card of 2026-12-11). One row per check with its
//! count, and under it its items, each with its place and its repairs.
//! The checks and repairs are KoflCraft's ([`murmel_engine::heal`]);
//! every button calls a tool (`heal.check`, `heal.go`, `heal.repair`).

use egui::{RichText, Sense, Stroke, Ui, vec2};
use murmel_engine::prepare::{State, Status};
use serde_json::{Value, json};

use crate::app::MurmelApp;
use crate::style::color;

/// The items of one check drawn at most; J walks them all.
const DRAWN: usize = 20;

/// The items as last read, and for which model and check.
pub type HealList = ((u64, u64), Vec<Value>);

impl MurmelApp {
    /// The items of the last check (none before one was made).
    fn heal_listing(&mut self) -> Vec<Value> {
        let checked = self.prepare_status().heal.is_some_and(|h| h.checked);
        if !checked {
            return Vec::new();
        }
        let key = (self.session.surface_revision, self.session.heal_count());
        if let Some((k, v)) = &self.heal_list
            && *k == key
        {
            return v.clone();
        }
        let items = self.session.heal_items(false).map_or(Vec::new(), |l| l.0);
        self.heal_list = Some((key, items.clone()));
        items
    }

    /// J and Shift + J in the Heal step: the next or the previous item,
    /// framed.
    pub(crate) fn heal_item_step(&mut self, forward: bool) {
        let items = self.heal_listing();
        let n = items.len();
        if n == 0 {
            return;
        }
        let number = |v: &Value| v["number"].as_u64();
        let on = self.session.display.heal.as_ref().map(|d| d.number);
        let place = items
            .iter()
            .position(|v| on.is_some() && number(v) == on.map(u64::from));
        let next = match (place, forward) {
            (None, true) => 0,
            (None, false) => n - 1,
            (Some(k), true) => (k + 1) % n,
            (Some(k), false) => (k + n - 1) % n,
        };
        self.call("heal.go", json!({ "number": number(&items[next]) }));
    }

    pub(crate) fn heal_step(&mut self, ui: &mut Ui, st: &Status) {
        let p = self.palette(ui.ctx()).clone();
        let secondary = color(p.text_secondary);
        let small = |text: String, ink: egui::Color32| RichText::new(text).small().color(ink);
        ui.label(small(self.i18n.tr("heal-lead"), secondary));
        let Some(heal) = &st.heal else {
            return;
        };
        ui.add_space(4.0);
        let (line, ink) = if !heal.checked {
            ("heal-not-checked", p.status_warn)
        } else if heal.refused {
            ("heal-refused", p.status_error)
        } else if heal.items > 0 {
            ("heal-look", p.status_warn)
        } else {
            ("heal-nothing", p.status_ok)
        };
        ui.label(small(self.i18n.tr(line), color(ink)));
        if !heal.repairable && heal.items > 0 {
            ui.label(small(self.i18n.tr("heal-step-file"), secondary));
        }
        ui.horizontal(|ui| {
            let text = self.i18n.tr(if heal.checked {
                "heal-check-again"
            } else {
                "heal-check-now"
            });
            let b = ui.button(&text);
            if self.tip(b, "heal.check").clicked() {
                self.call("heal.check", json!({}));
            }
            if heal.repairable && heal.items > 0 {
                let b = ui.button(self.i18n.tr("heal-repair-all"));
                if self.tip(b, "heal.repair:all").clicked() {
                    self.call("heal.repair", json!({"repairs": "all"}));
                }
            }
        });
        ui.add_space(4.0);
        let items = self.heal_listing();
        for c in &heal.checks {
            // KoflCraft meshes one closed shell
            let pieces = c.check == "loose_pieces" && heal.refused;
            let state = match c.count {
                None => State::Open,
                Some(0) => State::Done,
                Some(_) if c.stops > 0 || pieces => State::Stop,
                Some(_) => State::Look,
            };
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                ui.painter().circle_filled(
                    r.center(),
                    5.5,
                    crate::prepare::step_state_color(state, &p),
                );
                let head = self.i18n.tr(&format!("heal-check-{}", c.check));
                ui.label(RichText::new(head).color(color(p.text_primary)));
                let count = match c.count {
                    Some(n) => crate::i18n::count(n),
                    None => "–".to_string(),
                };
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(small(count, secondary));
                });
            });
            let of = |v: &&Value| v["check"].as_str() == Some(c.check);
            for item in items.iter().filter(of).take(DRAWN) {
                self.heal_row(ui, &p, item);
                ui.add_space(3.0);
            }
            let more = c.count.unwrap_or(0).saturating_sub(DRAWN);
            if more > 0 {
                let text = self
                    .i18n
                    .tr_args("heal-more", &[("n", crate::i18n::count(more).into())]);
                ui.label(small(text, secondary));
            }
            ui.add_space(2.0);
        }
        ui.add_space(4.0);
        if !heal.log.is_empty() {
            let head = self.i18n.tr_args(
                "heal-log",
                &[("n", crate::i18n::count(heal.log.len()).into())],
            );
            egui::CollapsingHeader::new(small(head, secondary))
                .id_salt("heal-log")
                .show(ui, |ui| {
                    for line in &heal.log {
                        ui.label(small(line.clone(), secondary));
                    }
                });
        }
        ui.label(small(
            self.i18n.tr_args(
                "heal-weld-tolerance",
                &[("tol", format!("{:.3e}", heal.weld_tolerance).into())],
            ),
            secondary,
        ));
    }

    /// One item: what it is, its place and its repairs, the proposed one
    /// first.
    fn heal_row(&mut self, ui: &mut Ui, p: &murmel_engine::theme::Palette, item: &Value) {
        let number = item["number"].as_u64().unwrap_or(0);
        let on = self
            .session
            .display
            .heal
            .as_ref()
            .is_some_and(|d| u64::from(d.number) == number);
        let ink = if item["stops_mesh"] == true {
            color(p.status_error)
        } else {
            color(p.status_warn)
        };
        egui::Frame::NONE
            .stroke(Stroke::new(
                if on { 1.5 } else { 1.0 },
                if on { color(p.accent) } else { ink },
            ))
            .corner_radius(6.0)
            .inner_margin(egui::Margin::same(6))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let what = item["what"].as_str().unwrap_or("");
                ui.label(
                    RichText::new(format!("{number}: {what}"))
                        .small()
                        .color(color(p.text_primary)),
                );
                ui.horizontal_wrapped(|ui| {
                    let b = ui.small_button(self.i18n.tr("prepare-small-go"));
                    if self.tip(b, "heal.go").clicked() {
                        self.call("heal.go", json!({ "number": number }));
                    }
                    let repairs = item["repairs"].as_array().cloned().unwrap_or_default();
                    for r in &repairs {
                        let key = murmel_engine::heal::repair_name(r);
                        let text = self.i18n.tr(&format!("heal-option-{key}"));
                        let b = ui.small_button(&text);
                        if self.tip_as(b, "heal.repair", Some(text), None).clicked() {
                            self.call("heal.repair", json!({"items": [number], "repair": r}));
                        }
                    }
                    if repairs.is_empty() {
                        let what = if item["stops_mesh"] == true {
                            "heal-in-cad"
                        } else {
                            "heal-can-stay"
                        };
                        ui.label(
                            RichText::new(self.i18n.tr(what))
                                .small()
                                .color(color(p.text_secondary)),
                        );
                    }
                });
            });
    }
}
