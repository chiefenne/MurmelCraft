//! The Heal step of Prepare for meshing (PM-17, PM-18,
//! `docs/heal-and-problem-zones.md` section 3): step 1, before Patches
//! (the maintainer's card of 2026-12-11). Its checks are visible but
//! inactive until the heal module of KoflCraft's shared crate exists;
//! meanwhile each shows what MurmelCraft's STL import found.

use egui::{RichText, Sense, Ui, vec2};

use murmel_engine::prepare::{State, Status};

use crate::app::MurmelApp;
use crate::style::color;

impl MurmelApp {
    pub(crate) fn heal_step(&mut self, ui: &mut Ui, st: &Status) {
        let p = self.palette(ui.ctx()).clone();
        let secondary = color(p.text_secondary);
        ui.label(
            RichText::new(self.i18n.tr("heal-lead"))
                .small()
                .color(secondary),
        );
        let Some(heal) = &st.heal else {
            return;
        };
        ui.add_space(4.0);
        if heal.refused {
            ui.label(
                RichText::new(self.i18n.tr("heal-refused"))
                    .small()
                    .color(color(p.status_error)),
            );
        }
        ui.label(
            RichText::new(self.i18n.tr("heal-waits"))
                .small()
                .color(color(p.status_warn)),
        );
        ui.add_space(4.0);
        for c in &heal.checks {
            let count = c.import_count;
            let found = count.unwrap_or(0) > 0;
            let state = match count {
                None => State::Open,
                Some(_) if found => {
                    if matches!(c.check, "holes" | "non_manifold") {
                        State::Stop
                    } else {
                        State::Look
                    }
                }
                Some(_) => State::Done,
            };
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                ui.painter().circle_filled(
                    r.center(),
                    5.5,
                    crate::prepare::step_state_color(state, &p),
                );
                ui.vertical(|ui| {
                    let head = self.i18n.tr(&format!("heal-check-{}", c.check));
                    let line = match count {
                        Some(n) => self
                            .i18n
                            .tr_args("heal-import-count", &[("n", crate::i18n::count(n).into())]),
                        None => self.i18n.tr("heal-import-none"),
                    };
                    ui.add_enabled(false, egui::Label::new(RichText::new(head)));
                    ui.label(RichText::new(line).small().color(secondary));
                    let options: Vec<String> = c
                        .options
                        .iter()
                        .map(|o| self.i18n.tr(&format!("heal-option-{o}")))
                        .collect();
                    ui.label(
                        RichText::new(
                            self.i18n.tr_args(
                                "heal-options",
                                &[("options", options.join(" · ").into())],
                            ),
                        )
                        .small()
                        .color(secondary.gamma_multiply(0.8)),
                    );
                });
            });
            ui.add_space(2.0);
        }
        ui.add_space(4.0);
        ui.label(
            RichText::new(self.i18n.tr_args(
                "heal-weld-tolerance",
                &[("tol", format!("{:.3e}", heal.weld_tolerance).into())],
            ))
            .small()
            .color(secondary),
        );
    }
}
