//! The menu bar in the title row, drawn from the table of
//! `murmel_tools::menus` (in the window on every system, the maintainer's
//! card of 2026-11-25), and the windows only the menus open: Undo history
//! and About.

use egui::{Button, RichText, Role, Ui, WidgetInfo};
use murmel_tools::commands::{Command, Run};
use murmel_tools::menus::{Entry, menus, resolve};
use murmel_tools::needs::{self, Need};
use serde_json::json;

use crate::app::MurmelApp;
use crate::commands::key_text;
use crate::focus::Region;
use crate::style::color;

/// The repository, for the Help menu's pages.
pub const REPO: &str = "https://github.com/chiefenne/MurmelCraft";

/// What a click in a menu asks for.
pub(crate) enum Picked {
    Command(Command),
    /// A file of File ▸ Open recent.
    Recent(murmel_engine::recent::Entry),
}

impl MurmelApp {
    /// Whether a command applies now, and if not, why (a translation
    /// key).
    pub(crate) fn applies(&self, c: &Command) -> Result<(), &'static str> {
        if !needs::met(c, &self.session) {
            return Err(match needs::need(c) {
                Need::Mesh(_) => "menu-needs-mesh",
                _ => "menu-needs-scene",
            });
        }
        // The pick mode needs a surface model: an STL or a surface file.
        if (c.id == "window.define_patches" || c.id.starts_with("window.patch_tool:"))
            && !self.patch_surface()
        {
            return Err("menu-needs-surface");
        }
        // Undo steps back the patch edits while the patch editor is open.
        if c.id == "journal.undo" && self.patch_editing() {
            let steps = self
                .session
                .patches
                .as_ref()
                .is_some_and(|e| !e.undo_steps().is_empty());
            return if steps { Ok(()) } else { Err("menu-not-now") };
        }
        if matches!(c.run, Run::Dynamic(..)) && c.input(&self.session).is_none() {
            return Err("menu-not-now");
        }
        Ok(())
    }

    /// The name of a menu item: Undo and Redo name the step they walk.
    fn item_label(&self, c: &Command) -> String {
        if c.id == "journal.undo"
            && self.patch_editing()
            && let Some(tool) = self
                .session
                .patches
                .as_ref()
                .and_then(|e| e.undo_steps().last().map(|t| t.to_string()))
            && let Some(t) = murmel_tools::find(&tool)
        {
            return self.i18n.tr_args(
                "menu-undo-step",
                &[("step", self.i18n.tr(t.label_key).into())],
            );
        }
        let step = match c.id.as_str() {
            "journal.undo" => self.session.journal.undo.last(),
            "journal.redo" => self.session.journal.redo.last(),
            _ => None,
        };
        match step.and_then(|s| murmel_tools::find(&s.tool)) {
            Some(t) => {
                let key = if c.id == "journal.undo" {
                    "menu-undo-step"
                } else {
                    "menu-redo-step"
                };
                self.i18n
                    .tr_args(key, &[("step", self.i18n.tr(t.label_key).into())])
            }
            None => self.i18n.tr(&c.label_key),
        }
    }

    /// The menu bar: one button per menu; a click on an item runs its
    /// command after the bar is drawn.
    pub(crate) fn menu_bar(&mut self, ui: &mut Ui) {
        let mut run: Option<Picked> = None;
        let name = self.i18n.tr("menu-bar");
        let mut used = self.menus_w;
        let bar = egui::MenuBar::new().ui(ui, |ui| {
            let start = ui.cursor().min.x;
            for (n, m) in menus().iter().enumerate() {
                let r = ui.menu_button(self.i18n.tr(&m.label_key()), |ui| {
                    ui.set_min_width(220.0);
                    self.menu_entries(ui, &m.entries, &mut run);
                });
                if n == 0 {
                    self.focus.offer(Region::Title, &r.response);
                }
            }
            used = ui.cursor().min.x - start;
        });
        if (used - self.menus_w).abs() > 0.5 {
            self.menus_w = used;
            ui.ctx().request_repaint();
        }
        bar.response
            .widget_info(|| WidgetInfo::labeled(Role::MenuBar, true, name.clone()));
        match run {
            Some(Picked::Command(c)) => {
                let ctx = ui.ctx().clone();
                self.run_command(&ctx, &c);
            }
            Some(Picked::Recent(e)) => self.open_recent(e),
            None => {}
        }
    }

    /// Open a file of File ▸ Open recent again, as it was opened.
    pub(crate) fn open_recent(&mut self, e: murmel_engine::recent::Entry) {
        use murmel_engine::recent::Kind;
        match e.kind {
            Kind::Mesh | Kind::Session => self.open_path(e.path),
            k => {
                self.call(k.tool(), json!({ "path": e.path }));
            }
        }
    }

    /// The files opened lately, each a button named by its file and
    /// folder; a file gone since is greyed out.
    fn recent_entries(&self, ui: &mut Ui, run: &mut Option<Picked>) {
        let files = self
            .session
            .recent_dir()
            .map(murmel_engine::recent::load)
            .unwrap_or_default();
        if files.is_empty() {
            ui.add_enabled(false, Button::new(self.i18n.tr("recent-empty")));
        }
        for e in files {
            let name = e
                .path
                .file_name()
                .map(|f| f.to_string_lossy().into_owned())
                .unwrap_or_else(|| e.path.display().to_string());
            let dir = e
                .path
                .parent()
                .and_then(|d| d.file_name())
                .map(|d| d.to_string_lossy().into_owned())
                .unwrap_or_default();
            let there = e.path.exists();
            let label = if there {
                name
            } else {
                self.i18n
                    .tr_args("recent-missing", &[("name", name.into())])
            };
            let secondary = color(self.palette(ui.ctx()).text_secondary);
            // Where it comes from, beside its folder (the maintainer's
            // card of 2026-11-25: one list, a tag per entry).
            use murmel_engine::origin::Origin;
            use murmel_engine::recent::Kind;
            let tag = match (e.kind, e.origin) {
                (Kind::Mesh, Some(o)) => Some(self.origin_tag(o, e.imported)),
                (Kind::Mesh, None) => None,
                (Kind::Session, _) => Some(self.i18n.tr("origin-session")),
                (Kind::Series | Kind::Parcels | Kind::Charts, _) => {
                    Some(self.origin_tag(Origin::Foehncraft, false))
                }
            };
            let side = match tag {
                Some(t) if dir.is_empty() => t,
                Some(t) => format!("{dir} · {t}"),
                None => dir,
            };
            let b = ui
                .add_enabled(
                    there,
                    Button::new(label).shortcut_text(RichText::new(side).color(secondary)),
                )
                .on_hover_text(e.path.display().to_string())
                .on_disabled_hover_text(e.path.display().to_string());
            if b.clicked() {
                *run = Some(Picked::Recent(e));
            }
        }
    }

    fn menu_entries(&self, ui: &mut Ui, entries: &[Entry], run: &mut Option<Picked>) {
        for e in entries {
            match e {
                Entry::Separator => {
                    ui.separator();
                }
                Entry::Recent => self.recent_entries(ui, run),
                Entry::Sub(key, sub) => {
                    ui.menu_button(self.i18n.tr(key), |ui| {
                        ui.set_min_width(220.0);
                        self.menu_entries(ui, sub, run);
                    });
                }
                _ => {
                    for c in resolve(e, &self.commands) {
                        self.menu_item(ui, c, run);
                    }
                }
            }
        }
    }

    fn menu_item(&self, ui: &mut Ui, c: &Command, run: &mut Option<Picked>) {
        let label = self.item_label(c);
        let keys = c.keys.first().map(|k| key_text(k)).unwrap_or_default();
        let secondary = color(self.palette(ui.ctx()).text_secondary);
        let why = self.applies(c).err();
        let b = ui.add_enabled(
            why.is_none(),
            Button::new(label).shortcut_text(RichText::new(keys).color(secondary)),
        );
        let b = match why {
            Some(key) => b.on_disabled_hover_text(self.i18n.tr(key)),
            None => self.tip(b, &c.id),
        };
        if b.clicked() {
            *run = Some(Picked::Command(c.clone()));
        }
    }

    /// Copy the view to the clipboard, rendered at the viewport's size in
    /// pixels.
    pub(crate) fn copy_image(&mut self, ctx: &egui::Context) {
        let ppp = ctx.pixels_per_point() as f64;
        let [w, h] = self.session.viewport;
        let side = |v: f64| ((v * ppp).round() as u32).clamp(1, murmel_render::MAX_SIDE);
        match murmel_render::render_session(&self.session, side(w), side(h)) {
            Ok(shot) => ctx.copy_image(egui::ColorImage::from_rgba_unmultiplied(
                [shot.width as usize, shot.height as usize],
                &shot.rgba,
            )),
            Err(e) => self.set_error(Some(murmel_tools::Diagnostic::new(e.code, e.message))),
        }
    }

    /// Edit ▸ Undo history: the steps to undo (newest last) and to redo;
    /// a click on one walks there with journal.undo or journal.redo.
    pub(crate) fn history_window(&mut self, ctx: &egui::Context) {
        if !self.history_open {
            return;
        }
        let p = self.palette(ctx).clone();
        let mut open = true;
        let mut walk: Option<(&'static str, usize)> = None;
        let label = |tool: &str| {
            murmel_tools::find(tool)
                .map(|t| self.i18n.tr(t.label_key))
                .unwrap_or_else(|| tool.to_string())
        };
        let undo: Vec<String> = self
            .session
            .journal
            .undo
            .iter()
            .map(|s| label(&s.tool))
            .collect();
        let redo: Vec<String> = self
            .session
            .journal
            .redo
            .iter()
            .rev()
            .map(|s| label(&s.tool))
            .collect();
        egui::Window::new(self.i18n.tr("undo-history-title"))
            .open(&mut open)
            .collapsible(false)
            .default_width(320.0)
            .show(ctx, |ui| {
                if undo.is_empty() && redo.is_empty() {
                    ui.label(
                        RichText::new(self.i18n.tr("undo-history-empty"))
                            .color(color(p.text_secondary)),
                    );
                    return;
                }
                ui.label(
                    RichText::new(self.i18n.tr("undo-history-tip"))
                        .small()
                        .color(color(p.text_secondary)),
                );
                egui::ScrollArea::vertical()
                    .max_height(420.0)
                    .show(ui, |ui| {
                        let n = undo.len();
                        for (k, name) in undo.iter().enumerate() {
                            // Undoing back to step k takes n − k calls.
                            if ui.selectable_label(false, name).clicked() {
                                walk = Some(("journal.undo", n - k));
                            }
                        }
                        ui.add_enabled(
                            false,
                            Button::selectable(true, self.i18n.tr("undo-history-now")),
                        );
                        for (k, name) in redo.iter().enumerate() {
                            let r = ui.selectable_label(
                                false,
                                RichText::new(name).color(color(p.text_secondary)),
                            );
                            if r.clicked() {
                                walk = Some(("journal.redo", k + 1));
                            }
                        }
                    });
            });
        if let Some((tool, n)) = walk {
            for _ in 0..n {
                self.call(tool, json!({}));
            }
        }
        self.history_open &= open;
    }

    /// Help ▸ About: version, licence and the repository.
    pub(crate) fn about_window(&mut self, ctx: &egui::Context) {
        if !self.about_open {
            return;
        }
        let p = self.palette(ctx).clone();
        let mut open = true;
        egui::Window::new(self.i18n.tr("about-title"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(360.0)
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    if let Some(t) = &self.logo {
                        ui.add(egui::Image::new(t).fit_to_exact_size(egui::vec2(96.0, 96.0)));
                    }
                    ui.heading(self.i18n.tr("app-name"));
                    ui.label(self.i18n.tr_args(
                        "about-version",
                        &[("version", env!("CARGO_PKG_VERSION").into())],
                    ));
                    ui.add_space(6.0);
                    ui.label(self.i18n.tr("about-text"));
                    ui.label(
                        RichText::new(self.i18n.tr("about-licence"))
                            .small()
                            .color(color(p.text_secondary)),
                    );
                    ui.add_space(6.0);
                    ui.hyperlink_to(self.i18n.tr("about-repo"), REPO);
                });
            });
        self.about_open &= open;
    }
}

#[cfg(test)]
mod tests {
    use egui_kittest::Harness;
    use egui_kittest::kittest::{NodeT, Queryable};
    use murmel_tools::needs::{Need, need};
    use serde_json::json;

    use crate::app::MurmelApp;

    /// The reasons `applies` gives for the commands `ids`.
    fn why(h: &Harness<'_, MurmelApp>, ids: &[&str]) -> Vec<Option<&'static str>> {
        let app = h.state();
        ids.iter()
            .map(|id| {
                let c = app.commands.iter().find(|c| c.id == *id).unwrap();
                app.applies(c).err()
            })
            .collect()
    }

    /// Invariant: the window greys out a command for want of a mesh only
    /// when `murmel_tools::needs` lists it. With an empty window what
    /// opens or adds something is on, and what needs something to look
    /// at says so; with a porous structure alone the whole Cutout and
    /// Clip menus, the pictures and the toolbar's Clip buttons work, and
    /// the tree lists the plane and the cutout so they can be changed
    /// there. Breaks when a menu, the toolbar or the tree asks for a
    /// mesh of its own accord (the maintainer's Mac test of 2026-12-23,
    /// and those of 12-08, 12-21 and 12-22 before it). The list itself
    /// is held to the tools by its own test, without a window.
    #[test]
    fn a_porous_structure_greys_out_only_what_reads_a_mesh() {
        let mut h = Harness::builder()
            .with_size(egui::vec2(1400.0, 900.0))
            .build_eframe(|cc| {
                let mut app = MurmelApp::new(cc, None).unwrap();
                app.session.config_dir = None;
                app.bridge_path = None;
                app.session.spacemouse.enabled = false;
                app
            });
        h.run_steps(3);
        let always = [
            "window.open",
            "window.import_step",
            "window.import_stl",
            "window.geometry_add",
            "window.scenery_add",
            "window.parcels_open",
            "window.porous",
            "porous.new:tpms",
            "window.particles_open",
            "window.run_monitor",
            "window.chat",
            "window.settings",
            "window.page_setup",
            "window.render",
            "window.session_load",
        ];
        assert_eq!(why(&h, &always), vec![None; always.len()]);
        let seen = [
            "view.fit",
            "clip.set:x",
            "cutout.set:new-box",
            "window.export_image",
            "window.copy_image",
            "window.print",
        ];
        assert_eq!(why(&h, &seen), vec![Some("menu-needs-scene"); seen.len()]);

        h.state_mut().call("porous.new", json!({"family": "tpms"}));
        h.run_steps(3);
        assert_eq!(why(&h, &seen), vec![None; seen.len()]);
        for c in &h.state().commands {
            assert_eq!(
                h.state().applies(c) == Err("menu-needs-mesh"),
                matches!(need(c), Need::Mesh(_)),
                "{}",
                c.id
            );
        }
        // the toolbar's Clip X, then a cutout: both in the tree
        let x = h.get_by_label("Clip normal to X");
        assert!(!x.accesskit_node().is_disabled());
        x.click();
        h.state_mut()
            .call("cutout.set", json!({"new": true, "shape": "box"}));
        h.run_steps(3);
        assert_eq!(h.state().session.display.clips.len(), 1);
        assert!(h.query_by_label("Cutout 1: box").is_some());
        assert!(h.query_all_by_label_contains("Clip 1:").next().is_some());
        let changes = [
            "cutout.set:toggle",
            "cutout.set:invert",
            "cutout.set:targets-geometry",
            "cutout.clear",
            "clip.set:flip",
            "clip.set:more",
            "clip.clear",
            "window.save_view",
        ];
        assert_eq!(why(&h, &changes), vec![None; changes.len()]);
    }
}
