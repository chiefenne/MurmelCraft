//! The keyboard map, the command palette (Ctrl + K) and the shortcut
//! sheet (Ctrl + /). All three read the command table of `murmel-tools`, so a
//! key, a palette entry and the sheet always agree, and each ends in a
//! call of a registered tool.

use egui::{Key, KeyboardShortcut, Modifiers, RichText};
use murmel_tools::commands::{Command, Run, Scope};

use crate::app::MurmelApp;
use crate::busy::work;
use crate::style::color;

/// A key of the table (`Ctrl+Alt+1`) as an egui shortcut; `Ctrl` is the
/// Command key on macOS.
pub fn shortcut(key: &str) -> Option<KeyboardShortcut> {
    let mut parts: Vec<&str> = key.split('+').collect();
    let k = Key::from_name(parts.pop()?)?;
    let mut m = Modifiers::NONE;
    for p in parts {
        m |= match p {
            "Ctrl" => Modifiers::COMMAND,
            "Alt" => Modifiers::ALT,
            "Shift" => Modifiers::SHIFT,
            _ => return None,
        };
    }
    Some(KeyboardShortcut::new(m, k))
}

/// Take a press of `s` from this frame's input. A shortcut with Alt
/// (Option on macOS) also matches by the key's place on the keyboard:
/// Option + a digit types a character on a Mac (Option + 7 is `|` on a
/// German layout), and egui reports that character as the key, so a
/// logical match alone missed the views (docs/pitfalls.md).
pub fn consume(i: &mut egui::InputState, s: &KeyboardShortcut) -> bool {
    if !s.modifiers.alt {
        return i.consume_shortcut(s);
    }
    let mut hit = false;
    i.events.retain(|e| {
        let m = matches!(
            e,
            egui::Event::Key { key, physical_key, pressed: true, modifiers, .. }
                if (*key == s.logical_key || *physical_key == Some(s.logical_key))
                    && modifiers.matches_logically(s.modifiers)
        );
        hit |= m;
        !m
    });
    hit
}

/// Whether this frame's presses of `s` only repeat a key held down.
fn held(i: &egui::InputState, s: &KeyboardShortcut) -> bool {
    !i.events.iter().any(|e| {
        matches!(
            e,
            egui::Event::Key { key, pressed: true, repeat: false, .. }
                if *key == s.logical_key
        )
    })
}

/// A key as shown to the user: `Ctrl + K`, `Cmd + K` on macOS.
pub fn key_text(key: &str) -> String {
    let (ctrl, alt) = crate::i18n::modifier_names();
    key.split('+')
        .map(|p| match p {
            "Ctrl" => ctrl,
            "Alt" => alt,
            "Plus" => "+",
            "Minus" => "−",
            "Equals" => "=",
            "Escape" => "Esc",
            "Slash" => "/",
            other => other,
        })
        .map(|p| match murmel_engine::keys::spacemouse_button(p) {
            Some(n) => format!("SpaceMouse {n}"),
            None => p.to_string(),
        })
        .collect::<Vec<_>>()
        .join(" + ")
}

/// The keys a focused widget uses itself: the arrows (with or without
/// Shift) and Esc.
fn widget_key(s: &KeyboardShortcut) -> bool {
    let plain = !s.modifiers.command && !s.modifiers.alt;
    plain
        && matches!(
            s.logical_key,
            Key::ArrowLeft
                | Key::ArrowRight
                | Key::ArrowUp
                | Key::ArrowDown
                | Key::Escape
                | Key::Space
        )
}

/// The keys of the Blocking editor that 2D blocks take too.
const FLAT_KEYS: [&str; 3] = ["block.undo", "block.redo", "block.delete"];

impl MurmelApp {
    /// Run a command: call its tool, or do its window action.
    pub(crate) fn run_command(&mut self, ctx: &egui::Context, c: &Command) {
        // While Prepare for meshing is open on a surface model, Save
        // writes its surface file (the maintainer's card 8 of
        // 2026-12-10), not the session.
        // While the Blocking panel is open, Save writes the blocking
        // (BE-08).
        if c.id == "window.session_save" && self.show_blocking && self.session.has_blocking() {
            self.block_save();
            ctx.request_repaint();
            return;
        }
        if c.id == "window.session_save" && self.show_prepare && self.patch_surface() {
            self.prepare_save();
            ctx.request_repaint();
            return;
        }
        if let Run::Window(_) = c.run {
            match c.id.as_str() {
                "window.open" => self.open_dialog(),
                "window.import" => self.import_dialog(),
                "window.import_openfoam" => self.import_openfoam_dialog(),
                "window.import_fluent" => self.import_fluent_dialog(),
                "window.import_vtk" => self.import_vtk_dialog(),
                "window.import_step" => self.import_step_dialog(),
                "window.import_stl" => self.import_stl_dialog(),
                "window.parcels_open" => self.parcels_open_dialog(),
                "window.sky_open" => self.sky_open_dialog(),
                "window.devices_open" => self.devices_open_dialog(),
                "window.geometry_add" => self.geometry_add_dialog(false),
                "window.scenery_add" => self.geometry_add_dialog(true),
                "window.series_open" => self.series_open_dialog(),
                "window.ride" => self.toggle_ride(),
                "window.route" => self.toggle_route(),
                "window.route_load" => self.route_load_dialog(),
                "window.route_save" => self.route_save_dialog(),
                "window.route_record" => self.toggle_record(),
                "window.charts_open" => self.charts_open_dialog(),
                "window.charts_export" => self.charts_export_dialog(),
                "window.run_monitor" => self.toggle_run_monitor(),
                "window.runs_open" => self.runs_open_dialog(),
                "window.runs_export" => self.runs_export_dialog(),
                "window.screenshot" => self.screenshot_dialog(),
                "window.slice_export" => self.slice_export_dialog(None),
                "window.export_image" => self.export.open = true,
                "window.restore_view" => self.restore_view_dialog(),
                "window.export_again" => self.export_again(),
                "window.export_movie" => self.open_movie(),
                "window.derived" => self.open_derived(),
                "window.gas" => self.gas.open = true,
                "window.porous" => self.open_porous(),
                "window.particles" => self.show_particles = !self.show_particles,
                "window.particles_open" => self.particles_open_dialog(),
                "window.porous_window" => self.porous_own_window(!self.porous.own),
                "window.render" => self.open_render(),
                "window.render_window" => self.render_own_window(!self.render.own),
                "window.porous_open" => self.porous_open_dialog(),
                "window.porous_grading" => self.open_porous_grading(),
                "window.porous_house" => self.porous_house_dialog(),
                "window.porous_save" => self.porous_save_dialog(),
                "window.porous_surface" => self.porous_surface_dialog(),
                "window.probe_history" => self.open_probe_history(),
                "window.calculator" => self.open_calculator(),
                "window.session_save" => self.save_session(false),
                "window.session_save_as" => self.save_session(true),
                "window.session_load" => self.load_session_dialog(),
                "window.palette" => self.open_palette(String::new()),
                "window.shortcuts" => self.shortcuts_open = !self.shortcuts_open,
                "window.tree" => self.show_tree = !self.show_tree,
                "window.chat" => self.toggle_chat(),
                "window.chat_window" => self.chat_own_window(!self.chat_own),
                "window.properties" => self.show_props = !self.show_props,
                "window.filter" => {
                    self.show_tree = true;
                    self.focus_filter = true;
                }
                "window.settings" => self.settings_open = true,
                "window.spacemouse" => self.spacemouse_open = true,
                "window.save_view" => self.save_view(),
                "window.zoom_box" => self.arm_zoom_box(!self.zoom_armed),
                "window.edit_shortcuts" => self.open_bindings(crate::shortcuts::Tab::Keys),
                "window.measure_distance" => self.toggle_measuring(crate::measure::Mode::Distance),
                "window.measure_angle" => self.toggle_measuring(crate::measure::Mode::Angle),
                "window.probe" => self.toggle_measuring(crate::measure::Mode::Probe),
                "window.define_patches" => self.toggle_patching(),
                "window.prepare" => self.toggle_prepare(),
                id if id.starts_with("window.prepare_step:") => {
                    if let Some(step) = id
                        .strip_prefix("window.prepare_step:")
                        .and_then(murmel_engine::prepare::Step::from_key)
                    {
                        self.open_prepare(step);
                    }
                }
                "window.prepare_save" => self.prepare_save(),
                "window.blocking" => self.toggle_blocking(),
                "window.block_open" => self.block_open_dialog(),
                "window.block_new" => self.block_new_dialog(),
                "window.block_save" => self.block_save(),
                "feature.small" => self.open_prepare(murmel_engine::prepare::Step::SmallFeatures),
                "window.feature_next" => self.feature_step(true),
                "window.feature_previous" => self.feature_step(false),
                id if id.starts_with("window.patch_tool:") => {
                    if let Some(t) = id
                        .strip_prefix("window.patch_tool:")
                        .and_then(crate::patching::PatchTool::from_key)
                    {
                        self.set_patch_tool(t);
                    }
                }
                "window.flow_mark" => {
                    self.toggle_flow_pick(crate::openings::FlowPick::Opening);
                }
                "window.flow_inside" => {
                    self.toggle_flow_pick(crate::openings::FlowPick::Inside);
                }
                "window.flow_save" => self.flow_save(),
                "window.flow_load" => self.flow_load_dialog(),
                "window.patch_load" => self.patch_load_dialog(),
                "window.patch_save" => self.patch_save_dialog(),
                "window.patch_export_stl" => self.patch_export_dialog(),
                "window.next_region" => self.cycle_region(ctx, true),
                "window.previous_region" => self.cycle_region(ctx, false),
                "window.quit" => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                "window.minimize" => ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true)),
                "window.fullscreen" => {
                    let on = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(!on));
                }
                "window.undo_history" => self.history_open = !self.history_open,
                "window.copy_image" => self.copy_image(ctx),
                "window.copy_export_look" => self.copy_export_look(ctx),
                "window.about" => self.about_open = true,
                "window.tricks" => self.open_tricks(),
                "window.export_pdf" => self.export_pdf_dialog(),
                "window.print" => self.print_page(),
                "window.page_setup" => self.page_setup_open = true,
                // F1: the page of the tip showing, else the manual opens
                // or closes.
                "window.manual" => match crate::tips::tip_page(ctx) {
                    Some(page) => self.open_help(Some(page)),
                    None if self.help_view.is_some() => self.help_view = None,
                    None => self.open_help(None),
                },
                "window.help_tools" => ctx.open_url(egui::OpenUrl::new_tab(format!(
                    "{}/blob/main/docs/tools.md",
                    crate::menus::REPO
                ))),
                "window.help_agents" => ctx.open_url(egui::OpenUrl::new_tab(format!(
                    "{}/blob/main/docs/mcp.md",
                    crate::menus::REPO
                ))),
                "window.report_issue" => ctx.open_url(egui::OpenUrl::new_tab(format!(
                    "{}/issues/new",
                    crate::menus::REPO
                ))),
                "window.color_by" => {
                    let q = self.i18n.tr("toolbar-color-by");
                    self.open_palette(q);
                }
                _ => {}
            }
            ctx.request_repaint();
            return;
        }
        // While the patch editor or Prepare for meshing is open, Undo and
        // Redo walk the panel's own history: the journal never undoes
        // the model.
        let routed = match c.id.as_str() {
            "journal.undo" => Some("prepare.undo"),
            "journal.redo" => Some("prepare.redo"),
            _ => None,
        };
        if let Some(id) = routed
            && self.patch_editing()
        {
            if let Some(u) = self.commands.iter().find(|c| c.id == id).cloned()
                && let Some((tool, input)) = u.input(&self.session)
            {
                self.call(tool, input);
            }
            return;
        }
        // The CAD faces are cut on a thread, so the window keeps drawing.
        if let Some(preset) =
            c.id.strip_prefix("step.set_resolution:")
                .and_then(murmel_mesh::step::Preset::named)
        {
            self.cut_at(preset.into());
            ctx.request_repaint();
            return;
        }
        if let Some((tool, mut input)) = c.input(&self.session) {
            // The flight paths' commands take the path the window shows,
            // and the point added where you are is seen in it.
            if tool.starts_with("route.") {
                let seen = c.id == "route.point:eye" || c.id.starts_with("route.shape:");
                if seen && !self.route.open {
                    self.open_route();
                }
                input = self.of_route(input);
                self.route.step_back |= crate::route::new_shape(&input);
            }
            self.call(tool, input);
        }
    }

    /// Arm or drop zoom to box; dropping it also drops a band being
    /// dragged.
    pub(crate) fn arm_zoom_box(&mut self, on: bool) {
        self.zoom_armed = on;
        if !on {
            self.band = None;
            if self.drag == Some(murmel_engine::navigation::Action::ZoomBox) {
                self.drag = None;
            }
        }
    }

    /// The keys of a command as shown (`W`, `Cmd + K`), joined; empty
    /// when it has none.
    /// Keyboard keys only: a tip or a menu does not name SpaceMouse
    /// buttons (the Shortcuts and SpaceMouse windows list them).
    pub(crate) fn key_of(&self, id: &str) -> String {
        self.commands
            .iter()
            .find(|c| c.id == id)
            .map(|c| {
                c.keys
                    .iter()
                    .filter(|k| !murmel_engine::keys::is_spacemouse(k))
                    .map(|k| key_text(k))
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default()
    }

    /// A command's keys as shown, or "no key".
    pub(crate) fn key_or_none(&self, id: &str) -> String {
        let k = self.key_of(id);
        if k.is_empty() {
            self.i18n.tr("bindings-no-key")
        } else {
            k
        }
    }

    /// The keys of the table, more modifiers first: egui matches
    /// modifiers logically, so a plain H would also take Alt + H
    /// (docs/pitfalls.md).
    pub(crate) fn keys(&mut self, ctx: &egui::Context) {
        // A key being recorded in the shortcut editor takes the keyboard.
        if self.record_key(ctx) {
            return;
        }
        let mut keyed: Vec<(KeyboardShortcut, Command)> = Vec::new();
        // The Blocking editor's own keys act while its panel shows a
        // blocking, and come first there: they win over the others.
        let editor = self.block_tool().is_some();
        // 2D blocks take the few of them they have.
        let flat = self.flat().is_some();
        // The ride's own keys act while it is under way, and win too.
        let riding = self.session.riding.is_some();
        for c in &self.commands {
            if c.scope() == Scope::Riding && !riding {
                continue;
            }
            if c.editor() && !editor && !(flat && FLAT_KEYS.contains(&c.id.as_str())) {
                continue;
            }
            for k in &c.keys {
                if let Some(s) = shortcut(k) {
                    keyed.push((s, c.clone()));
                }
            }
        }
        keyed.sort_by_key(|(s, c)| {
            (
                std::cmp::Reverse(
                    [s.modifiers.command, s.modifiers.alt, s.modifiers.shift]
                        .iter()
                        .filter(|b| **b)
                        .count(),
                ),
                match c.scope() {
                    Scope::Riding => 0,
                    Scope::Editor => 1,
                    Scope::Always => 2,
                },
            )
        });
        let typing = ctx.text_edit_focused();
        // Esc stops a mesh being read before anything else.
        if self.opening.is_some()
            && !typing
            && self.palette.is_none()
            && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            self.cancel_opening();
        }
        // Then the blocks being read for an overview's regions.
        if self.session.block_job.is_some()
            && !typing
            && self.palette.is_none()
            && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            self.session.cancel_blocks();
            self.work_failed(work::BLOCKS);
        }
        // Then the preview grid being read for an overview's slices.
        if self.session.preview_job.is_some()
            && !typing
            && self.palette.is_none()
            && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            self.session.cancel_preview();
            self.work_failed(work::PREVIEW);
        }
        // Then a mesh being converted to a blocked file.
        if self.session.convert_job.is_some()
            && !typing
            && self.palette.is_none()
            && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            self.session.cancel_convert();
            self.work_failed(work::CONVERT);
        }
        // Then the streamlines being traced through an overview's blocks.
        if self.session.probe_blocks.stream_job.is_some()
            && !typing
            && self.palette.is_none()
            && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            self.session.cancel_streams();
            self.work_failed(work::STREAMS);
        }
        // Then the slices and iso-surfaces being cut through an overview's
        // blocks.
        if self.session.probe_blocks.cut_job.is_some()
            && !typing
            && self.palette.is_none()
            && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            self.session.cancel_cuts();
            self.work_failed(work::CUTS);
        }
        // Then the action beside the window.
        self.escape_action(ctx);
        // Esc drops an armed zoom to box (or the band being dragged).
        if (self.zoom_armed || self.band.is_some())
            && !typing
            && self.palette.is_none()
            && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            self.arm_zoom_box(false);
        }
        // Esc drops the name popup (the pick is not taken), even from its
        // name field, and else stops the pick mode, before it clears the
        // selection.
        if let Some(pt) = &self.patching
            && self.palette.is_none()
            && (pt.popup.is_some() || !typing)
            && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            if pt.popup.is_some() {
                self.cancel_patch_popup();
            } else {
                self.patching = None;
            }
        }
        // So does it with the pick modes of the Flow space step.
        if self.flow_picking().is_some()
            && !typing
            && self.palette.is_none()
            && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            self.stop_flow_pick();
        }
        // Esc lets a dragged corner of 2D blocks go: it stays.
        if self.flat_drag.is_some()
            && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            self.flat_drag = None;
        }
        // Esc puts the Blocking editor's tool back to Select (and lets a
        // dragged corner go) before it clears the selection.
        if self
            .block_tool()
            .is_some_and(|t| t != murmel_engine::blocking::Tool::Select)
            && !typing
            && self.palette.is_none()
            && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            // the corners picked for the next block go first
            let ring = self
                .session
                .blocking
                .as_ref()
                .is_some_and(|b| !b.ring.is_empty());
            // then the Connect tool's first face
            let first = self.session.blocking.as_ref().is_some_and(|b| {
                b.tool == murmel_engine::blocking::Tool::Connect && b.first_face().is_some()
            });
            if ring {
                self.call("block.ring", serde_json::json!({"corners": []}));
            } else if first {
                self.call("block.select", serde_json::json!({"clear": true}));
            } else {
                self.call("block.tool", serde_json::json!({"tool": "select"}));
            }
        }
        // Esc stops measuring before it clears the selection.
        if self.measuring.is_some()
            && !typing
            && self.palette.is_none()
            && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            self.measuring = None;
            self.snap_hover = None;
        }
        // Esc ends a recording, which keeps what was flown.
        if self.route.recorder.is_some()
            && !typing
            && self.palette.is_none()
            && !egui::Popup::is_any_open(ctx)
            && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            self.end_record();
        }
        // Esc closes the Flight path window, which takes the clicks.
        if self.routing()
            && !typing
            && self.palette.is_none()
            && !egui::Popup::is_any_open(ctx)
            && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            self.route.open = false;
        }
        // A widget the keyboard reached keeps the arrows (tree rows,
        // sliders, the next button) and Esc (leave it); the viewport and
        // a clicked button leave them to the view (docs/pitfalls.md).
        let widget_keys = self.focus.widget_keys();
        let menu = egui::Popup::is_any_open(ctx);
        let over_ride =
            self.session.riding.is_some() && (self.ride.ask || self.color_edit.is_some());
        for (s, c) in keyed {
            // Only a text field keeps the keys; a clicked button must not
            // swallow F, H or Esc (docs/pitfalls.md). The palette and the
            // filter work from a text field too.
            // A plain letter (S) types itself there.
            let always = matches!(
                c.id.as_str(),
                "window.palette"
                    | "window.filter"
                    | "window.next_region"
                    | "window.previous_region"
            ) && (s.modifiers.command
                || s.modifiers.alt
                || s.logical_key.name().chars().count() != 1);
            if typing && !always {
                continue;
            }
            if widget_keys && widget_key(&s) {
                continue;
            }
            // Esc closes an open menu first, and what is open over a ride
            // before the ride.
            if s.logical_key == Key::Escape && (menu || over_ride) {
                continue;
            }
            if self.palette.is_some() && c.id != "window.palette" {
                continue;
            }
            // The same key turns the clip plane off again, so a key held
            // down must not switch it on and off as it repeats.
            let once = matches!(c.id.as_str(), "clip.set:x" | "clip.set:y" | "clip.set:z");
            let repeats = once && ctx.input(|i| held(i, &s));
            if ctx.input_mut(|i| consume(i, &s)) && !repeats {
                if c.id == "window.palette" && self.palette.is_some() {
                    self.palette = None;
                } else {
                    self.run_command(ctx, &c);
                    // The letter that opened the search is no text of it.
                    if c.id == "window.palette"
                        && let Some(p) = self.palette.as_mut()
                        && !s.modifiers.command
                        && !s.modifiers.alt
                    {
                        p.swallow = 2;
                    }
                }
            }
        }
    }

    /// The shortcut sheet (Ctrl + /): every keyed command by group.
    pub(crate) fn shortcuts_window(&mut self, ctx: &egui::Context) {
        if !self.shortcuts_open {
            return;
        }
        let p = self.palette(ctx).clone();
        let mut open = true;
        let mut edit = false;
        egui::Window::new(self.i18n.tr("shortcuts-title"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(640.0)
            .show(ctx, |ui| {
                let groups: Vec<&str> = murmel_tools::commands::GROUPS
                    .iter()
                    .copied()
                    .filter(|g| {
                        self.commands
                            .iter()
                            .any(|c| c.group == *g && !c.keys.is_empty())
                    })
                    .collect();
                ui.columns(2, |cols| {
                    for (n, g) in groups.iter().enumerate() {
                        let ui = &mut cols[if n < 1 { 0 } else { 1 }];
                        ui.label(
                            RichText::new(self.i18n.tr(&format!("group-{g}")).to_uppercase())
                                .small()
                                .color(color(p.text_secondary)),
                        );
                        egui::Grid::new(format!("keys-{g}"))
                            .num_columns(2)
                            .spacing([12.0, 4.0])
                            .show(ui, |ui| {
                                for c in self.commands.iter().filter(|c| c.group == *g) {
                                    if c.keys.is_empty() {
                                        continue;
                                    }
                                    let keys = c
                                        .keys
                                        .iter()
                                        .map(|k| key_text(k))
                                        .collect::<Vec<_>>()
                                        .join(", ");
                                    ui.label(RichText::new(keys).monospace());
                                    ui.label(self.i18n.tr(&c.label_key));
                                    ui.end_row();
                                }
                            });
                        ui.add_space(8.0);
                    }
                });
                ui.label(
                    RichText::new(self.i18n.tr("shortcuts-palette-only"))
                        .small()
                        .color(color(p.text_secondary)),
                );
                if ui.button(self.i18n.tr("shortcuts-edit")).clicked() {
                    edit = true;
                }
            });
        if edit {
            self.open_bindings(crate::shortcuts::Tab::Keys);
        }
        self.shortcuts_open &= open;
    }

    /// Ask for a CSV file and write slice `slice`'s values (the current
    /// slice when `None`; its menu's "Export values to CSV…").
    pub(crate) fn slice_export_dialog(&mut self, slice: Option<u64>) {
        let Some(k) = slice
            .map(|n| n as usize)
            .or_else(|| self.session.display.current_slice().map(|k| k + 1))
        else {
            return;
        };
        let picked = rfd::FileDialog::new()
            .set_title(self.i18n.tr("cmd-slice-export"))
            .add_filter("CSV", &["csv"])
            .set_file_name(format!("slice-{k}.csv"))
            .save_file();
        if let Some(path) = picked {
            self.call(
                "slice.export",
                serde_json::json!({"slice": k, "path": path}),
            );
        }
    }

    /// Run a call a menu picked: the windows' own (`window.*`) here, the
    /// rest through the registry.
    pub(crate) fn picked_call(&mut self, tool: &str, input: serde_json::Value) {
        match tool {
            "window.slice_export" => self.slice_export_dialog(input["slice"].as_u64()),
            _ => {
                self.call(tool, input);
            }
        }
    }

    pub(crate) fn screenshot_dialog(&mut self) {
        let picked = rfd::FileDialog::new()
            .set_title(self.i18n.tr("screenshot-title"))
            .add_filter("PNG", &["png"])
            .set_file_name("murmelcraft.png")
            .save_file();
        if let Some(path) = picked {
            let [w, h] = self.session.viewport;
            self.call(
                "view.screenshot",
                serde_json::json!({"path": path, "width": w.round() as u32, "height": h.round() as u32}),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use murmel_tools::commands::commands;

    use super::*;

    /// Invariant: every key of the command table parses into an egui
    /// shortcut, so no key in the sheet is dead in the window, except the
    /// SpaceMouse buttons, which are never taken for keyboard keys.
    #[test]
    fn every_key_parses() {
        for c in commands() {
            for k in &c.keys {
                // SpaceMouse buttons run through crate::puck instead.
                let puck = murmel_engine::keys::is_spacemouse(k);
                assert!(shortcut(k).is_some() != puck, "{}: {k}", c.id);
            }
        }
        let s = shortcut("Ctrl+Alt+1").unwrap();
        assert!(s.modifiers.command && s.modifiers.alt && s.logical_key == Key::Num1);
    }

    /// Invariant: Option + 7 on a Mac keyboard whose layout types a
    /// character there (`|` on a German layout: egui's key is Pipe, the
    /// physical key Num7) runs Alt + 7, while a plain 7 shortcut does not
    /// take it. Breaks if the views match only the logical key again
    /// (the maintainer's Mac test, 2026-11-24); no other test sends a key
    /// whose logical and physical keys differ.
    #[test]
    fn option_digit_matches_by_place() {
        let press = |key, physical| egui::Event::Key {
            key,
            physical_key: Some(physical),
            pressed: true,
            repeat: false,
            modifiers: Modifiers::ALT,
        };
        let run = |event: egui::Event, s: KeyboardShortcut| {
            let ctx = egui::Context::default();
            let mut hit = false;
            let raw = egui::RawInput {
                events: vec![event],
                ..Default::default()
            };
            let mut out = ctx.run_ui(raw, |ui| {
                hit = ui.ctx().input_mut(|i| consume(i, &s));
            });
            out.textures_delta.clear();
            hit
        };
        let alt7 = shortcut("Alt+7").unwrap();
        assert!(run(press(Key::Pipe, Key::Num7), alt7));
        assert!(run(press(Key::Num7, Key::Num7), alt7), "US layout");
        assert!(!run(press(Key::Pipe, Key::Num7), shortcut("7").unwrap()));
        assert!(!run(press(Key::Pipe, Key::Num3), alt7));
    }
}
