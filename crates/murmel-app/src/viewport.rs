//! The viewport: the mesh drawn by `murmel-render` into a texture that
//! egui shows, the mouse mapped through the navigation bindings to view
//! tools, the view note and the axis triad.

use egui::{Color32, PointerButton, Pos2, Rect, RichText, Role, Sense, Ui, WidgetInfo};
use murmel_engine::navigation::{Action, Button, Mods, OrbitPivot};
use murmel_render::{MeshRenderer, View};
use serde_json::json;

use crate::app::MurmelApp;
use crate::i18n::count;
use crate::style::color;

/// How often the window looks again while the line-of-sight image is
/// being made on its threads (milliseconds).
const SIGHT_POLL_MS: u64 = 50;

/// The pointer resting over the viewport: where, since when, and what
/// `inspect.at` found there once it rested 400 ms (UI spec, Picking).
pub struct Hover {
    pub pos: Pos2,
    pub since: f64,
    /// The camera and surface the answer belongs to.
    pub key: String,
    pub asked: bool,
    pub hit: Option<serde_json::Value>,
}

/// How long the pointer rests before the tooltip asks (UI spec).
pub(crate) const HOVER_SECONDS: f64 = 0.4;

pub struct GpuView {
    renderer: MeshRenderer,
    texture: Option<(egui::TextureId, [u32; 2])>,
    last: Option<String>,
    pub adapter: String,
    /// The device's errors, shown in the status bar instead of ending
    /// the window.
    errors: murmel_render::GpuErrors,
}

impl GpuView {
    pub fn new(rs: &egui_wgpu::RenderState) -> Self {
        let info = rs.adapter.get_info();
        Self {
            renderer: MeshRenderer::new(&rs.device),
            texture: None,
            last: None,
            adapter: format!("{:?} · {}", info.backend, info.name),
            errors: murmel_render::GpuErrors::catch(&rs.device),
        }
    }
}

fn mods(m: egui::Modifiers) -> Mods {
    Mods {
        cmd: m.mac_cmd,
        shift: m.shift,
        ctrl: m.ctrl,
        alt: m.alt,
    }
}

impl MurmelApp {
    pub(crate) fn viewport(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        let rect = ui.max_rect();
        self.viewport_rect = rect;
        let resp = ui.interact(
            rect,
            ui.scope_id().with("viewport"),
            Sense::click_and_drag(),
        );
        // The canvas takes the focus (F6), and keeps the arrow keys for
        // orbiting instead of letting egui move the focus with them.
        self.focus.viewport = Some(resp.id);
        self.focus.offer(crate::focus::Region::Viewport, &resp);
        ui.memory_mut(|m| {
            m.set_focus_lock_filter(
                resp.id,
                egui::EventFilter {
                    horizontal_arrows: true,
                    vertical_arrows: true,
                    ..Default::default()
                },
            )
        });
        let size = [rect.width() as f64, rect.height() as f64];
        if size[0] >= 1.0 && size[1] >= 1.0 && self.session.viewport != size {
            self.session.viewport = size;
        }
        self.navigate(ui, &resp, rect);
        self.hold_flat();
        let dark = self.dark(ui.ctx());
        let cam = self.shown_camera(ui.ctx());
        let cam = self.rock_camera(ui.ctx(), cam, resp.hovered());
        self.draw_mesh(ui, frame, rect, dark, &cam);
        self.visit_front(
            &ui.painter_at(rect),
            rect,
            &self.palette(ui.ctx()).clone(),
            &cam,
        );
        self.flat_overlay(ui, rect, &cam, dark);
        self.overlays(ui, rect, dark, &cam);
        self.busy_in_view(ui, rect, dark);
        if self.export.open {
            self.frame_guide(ui, rect);
        }
        let (hover_pos, alt, ctrl, shift) = ui.input(|i| {
            (
                i.pointer.hover_pos(),
                i.modifiers.alt,
                i.modifiers.ctrl || i.modifiers.command,
                i.modifiers.shift,
            )
        });
        self.viewport_hover = hover_pos.filter(|_| resp.hovered());
        let pointer = hover_pos
            .filter(|_| resp.hovered() && self.drag.is_none())
            .map(|p| (p, alt));
        self.measure_overlay(ui, rect, &cam, dark, pointer);
        if self.patching.is_some() {
            self.patch_hover(ui.ctx(), rect, pointer.map(|(p, _)| p));
            self.patch_overlay(ui, rect, &cam, dark, pointer.map(|(p, _)| p));
        }
        self.flow_hover(rect, pointer.map(|(p, _)| p));
        self.flow_overlay(ui, rect, &cam, dark);
        self.block_hover_at(
            rect,
            pointer.map(|(p, _)| p),
            crate::blocking_edit::snap(ctrl, alt),
            shift,
        );
        self.block_overlay(ui, rect, &cam, dark);
        if self.edges_active() {
            self.edge_hover_at(rect, pointer.map(|(p, _)| p));
        } else if self.lines.tip.is_some() || self.session.display.edge_lines.hover.is_some() {
            self.edge_hover_at(rect, None);
        }
        if self.session.display.edge_lines.lines.is_some() || self.lines.band.is_some() {
            self.lines_overlay(ui, rect, &cam, dark);
        }
        let free = match self.session.display.color_by {
            murmel_engine::ColorBy::Quality => {
                self.quality_legend(ui, rect, dark);
                rect.right() - 16.0
            }
            murmel_engine::ColorBy::Field => self.field_legend(ui, rect, dark),
            _ => {
                self.legend(ui, rect, dark);
                rect.right() - 16.0
            }
        };
        self.own_legends(ui, rect, dark, free);
        // During a ride they would hang in the middle of the view.
        if self.session.riding.is_none() {
            self.clip_handles(ui, rect, &cam, dark);
            self.stream_handles(ui, rect, &cam, dark);
        }
        self.record_view(ui, &cam);
        self.routes_overlay(ui, rect, &cam, dark);
        // a flat view does not turn
        if self.flat().is_none() {
            self.view_cube(ui, rect, &cam, dark);
        }
        self.draw_band(ui);
        // The pick mode shows a crosshair, so it is plain whether Shift + B
        // turned it on or off.
        let picking = self.patching.is_some() || self.flow_picking().is_some() || self.routing();
        let placing = matches!(
            self.block_tool(),
            Some(
                murmel_engine::blocking::Tool::Corners
                    | murmel_engine::blocking::Tool::Section
                    | murmel_engine::blocking::Tool::Split
                    | murmel_engine::blocking::Tool::Connect
            )
        );
        if (self.zoom_armed || self.band.is_some() || picking || placing) && resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        }

        let desc = self.describe();
        resp.widget_info(|| WidgetInfo::labeled(Role::Canvas, true, desc.clone()));
        let sel = !self.session.display.selection.is_empty();
        let has_scene = self.session.has_scene();
        // A right-click inside the dashed outline opens that plane's menu
        // first (the maintainer's card of 2026-12-13).
        if resp.secondary_clicked() {
            self.menu_plane = resp
                .interact_pointer_pos()
                .filter(|&at| inside(&self.handle_outline, at))
                .and_then(|_| self.handle_target())
                .map(|(t, _)| t);
            let at = resp.interact_pointer_pos();
            self.flat_menu_at(at.unwrap_or_default(), resp.rect);
            self.ride_menu_at(at, rect);
            self.route_menu_at(at);
        }
        resp.context_menu(|ui| {
            if let Some((block, at)) = self.flat_menu {
                let picked = self.flat_menu(ui, block, Some(at));
                self.flat_menu_done(ui.ctx(), picked);
                ui.separator();
            }
            // the view of 2D blocks does not turn and cuts nothing
            if self.flat().is_some() {
                if ui.button(self.i18n.tr("menu-fit")).clicked() {
                    self.call("view.fit", json!({}));
                    ui.close();
                }
                return;
            }
            let plane = match self.menu_plane {
                Some(crate::clip_handle::Target::Slice(k)) => {
                    ui.label(RichText::new(self.slice_label(k)).strong());
                    Some(self.slice_menu(ui, k))
                }
                Some(crate::clip_handle::Target::Clip(k)) => {
                    ui.label(
                        RichText::new(
                            self.i18n
                                .tr_args("viewport-menu-clip", &[("n", (k + 1).into())]),
                        )
                        .strong(),
                    );
                    Some(self.clip_menu(ui, k))
                }
                None => None,
            };
            if let Some(picked) = plane {
                if let Some((tool, input)) = picked {
                    self.picked_call(tool, input);
                }
                ui.separator();
            }
            if self.route_entries(ui) {
                ui.separator();
            }
            if self.ride_entries(ui) {
                ui.separator();
            }
            if self.patching.is_some() {
                self.patch_tool_menu(ui);
                ui.separator();
            }
            if sel {
                for (key, cmd) in [
                    ("menu-hide", "display.visibility:hide"),
                    ("menu-isolate", "display.visibility:isolate"),
                    ("menu-fit-selection", "view.fit:selection"),
                ] {
                    let b = egui::Button::new(self.i18n.tr(key)).shortcut_text(self.key_of(cmd));
                    if ui.add(b).clicked() {
                        if let Some(c) = self.commands.iter().find(|c| c.id == cmd).cloned() {
                            let ctx = ui.ctx().clone();
                            self.run_command(&ctx, &c);
                        }
                        ui.close();
                    }
                }
            }
            if has_scene && ui.button(self.i18n.tr("menu-show-all")).clicked() {
                self.call("display.visibility", json!({"action": "show_all"}));
                ui.close();
            }
            if has_scene {
                let cmd = "display.handles:toggle";
                let b = egui::Button::new(self.i18n.tr("cmd-handles-toggle"))
                    .shortcut_text(self.key_of(cmd));
                if ui.add(b).clicked() {
                    if let Some(c) = self.commands.iter().find(|c| c.id == cmd).cloned() {
                        let ctx = ui.ctx().clone();
                        self.run_command(&ctx, &c);
                    }
                    ui.close();
                }
            }
            ui.menu_button(self.i18n.tr("menu-view-cube"), |ui| {
                self.cube_menu(ui, true)
            });
            ui.separator();
            for (key, call) in [
                ("menu-fit", ("view.fit", json!({}))),
                ("menu-home", ("view.standard", json!({"view": "home"}))),
                ("view-front", ("view.standard", json!({"view": "front"}))),
                ("view-top", ("view.standard", json!({"view": "top"}))),
                ("view-right", ("view.standard", json!({"view": "right"}))),
            ] {
                if ui.button(self.i18n.tr(key)).clicked() {
                    self.call(call.0, call.1);
                    ui.close();
                }
            }
        });
    }

    fn describe(&self) -> String {
        let (cells, faces) = self.session.mesh.as_ref().map_or((0, 0), |m| {
            // An overview draws no cells: it tells those of the file.
            let cells = match (&m.overview, &m.blocks) {
                (Some(_), None) => m.cells(),
                _ => m.surface.cells,
            };
            (cells, m.surface.faces)
        });
        let view = match self.session.camera.standard() {
            Some(v) => self.i18n.tr(&format!("view-{}", v.name())),
            None => self.i18n.tr("viewport-view-custom"),
        };
        let out = self.i18n.tr_args(
            "viewport-description",
            &[
                ("view", view.into()),
                ("cells", count(cells).into()),
                ("faces", count(faces).into()),
                ("colour", self.color_by_name().into()),
            ],
        );
        match murmel_tools::ride::readout_text(&self.session, &self.i18n) {
            Some(text) => format!("{out} · {text}"),
            None => out,
        }
    }

    /// Mouse to view tools, through the bindings. A press that moves less
    /// than egui's drag threshold is a click, so a drag never picks.
    fn navigate(&mut self, ui: &Ui, resp: &egui::Response, rect: Rect) {
        let (m, scroll, pinch, hover) = ui.input(|i| {
            (
                mods(i.modifiers),
                i.smooth_scroll_delta.y,
                i.zoom_delta(),
                i.pointer.hover_pos(),
            )
        });
        let nav = self.session.navigation.clone();
        if resp.drag_started() {
            let button = [
                (PointerButton::Primary, Button::Primary),
                (PointerButton::Secondary, Button::Secondary),
                (PointerButton::Middle, Button::Middle),
            ]
            .into_iter()
            .find(|(b, _)| resp.dragged_by(*b))
            .map(|(_, b)| b);
            // An armed zoom to box takes the primary drag, whatever the
            // bindings say.
            // The pick mode's Box and Brush take a plain primary drag.
            let start = ui.input(|i| i.pointer.press_origin());
            if button == Some(Button::Primary)
                && m == Mods::NONE
                && self.patch_drags()
                && let Some(at) = start
            {
                self.patch_drag_start(at);
            }
            // The Move tool of the Blocking editor: a drag that starts
            // on a corner moves the corner.
            if button == Some(Button::Primary)
                && (m == Mods::NONE
                    || m == (Mods {
                        alt: true,
                        ..Mods::NONE
                    }))
                && let Some(at) = start
            {
                self.block_drag_start(at, rect);
            }
            // 2D blocks: a drag from a corner moves it.
            if button == Some(Button::Primary)
                && m == Mods::NONE
                && let Some(at) = start
            {
                self.flat_drag_start(at, rect);
            }
            // Stage M3: the Corners tool pulls a ring of four, the
            // Section tool sweeps, the Extrude tool grows a face (Shift
            // its front, Alt straight).
            if button == Some(Button::Primary)
                && !m.ctrl
                && !m.cmd
                && self.block_drag.is_none()
                && let Some(at) = start
            {
                self.block_grow_start(at, rect, m.shift, m.alt);
            }
            // In the Edges step a primary drag draws a box of lines:
            // plain sets the selection, Shift adds and Ctrl (Cmd) takes
            // away, unless that drag is bound to the view.
            if button == Some(Button::Primary)
                && self.edges_active()
                && !self.zoom_armed
                && let Some(at) = start
            {
                let mode = if m == Mods::NONE {
                    Some("set")
                } else if m
                    == (Mods {
                        shift: true,
                        ..Mods::NONE
                    })
                {
                    Some("add")
                } else if m
                    == (Mods {
                        ctrl: true,
                        ..Mods::NONE
                    })
                    || m == (Mods {
                        cmd: true,
                        ..Mods::NONE
                    })
                {
                    Some("remove")
                } else {
                    None
                };
                if let Some(mode) = mode
                    && (m == Mods::NONE || nav.drag(Button::Primary, m).is_none())
                {
                    self.lines.band = Some((at, at, mode));
                }
            }
            self.drag = match button {
                _ if self.patch_drag.is_some()
                    || self.lines.band.is_some()
                    || self.block_drag.is_some()
                    || self.flat_drag.is_some()
                    || self.block_grow.is_some() =>
                {
                    None
                }
                Some(Button::Primary) if self.zoom_armed => Some(Action::ZoomBox),
                Some(b) => nav.drag(b, m),
                None => None,
            };
            // The flat view of 2D blocks does not turn: the drags that
            // turn move it.
            if self.flat().is_some() && matches!(self.drag, Some(Action::Orbit | Action::Roll)) {
                self.drag = Some(Action::Pan);
            }
            self.orbit_release();
            if self.drag == Some(Action::ZoomBox) {
                let start = ui.input(|i| i.pointer.press_origin());
                self.band = start.map(|p| (p, p));
            }
            if self.drag == Some(Action::Orbit) {
                let start = ui.input(|i| i.pointer.press_origin());
                self.orbit_pivot = match nav.orbit_pivot {
                    OrbitPivot::Cursor => self.pivot_at(start.map(|p| ndc(p, rect))),
                    OrbitPivot::Model => self.pivot_at(None),
                    OrbitPivot::View => None,
                };
                self.orbit_press();
            }
        }
        if resp.dragged()
            && self.patch_drag.is_some()
            && let Some(p) = resp.interact_pointer_pos()
        {
            self.patch_drag_to(p, rect);
        }
        if resp.dragged()
            && self.block_drag.is_some()
            && let Some(p) = resp.interact_pointer_pos()
            && resp.drag_delta() != egui::Vec2::ZERO
        {
            self.block_drag_to(p, rect, m.alt);
        }
        if resp.dragged()
            && self.flat_drag.is_some()
            && let Some(p) = resp.interact_pointer_pos()
        {
            self.flat_drag_to(p, rect);
        }
        if resp.dragged()
            && self.block_grow.is_some()
            && let Some(p) = resp.interact_pointer_pos()
            && resp.drag_delta() != egui::Vec2::ZERO
        {
            self.block_grow_to(p, rect);
        }
        if resp.dragged()
            && let (Some((a, _, mode)), Some(p)) = (self.lines.band, resp.interact_pointer_pos())
        {
            self.lines.band = Some((a, rect.clamp(p), mode));
        }
        if resp.dragged() {
            let d = resp.drag_delta();
            let (dx, dy) = (d.x as f64, d.y as f64);
            match self.drag {
                // During a ride every drag of the view turns the head.
                Some(a) if self.session.riding.is_some() && a != Action::ZoomBox => {
                    self.look_by_drag(dx, dy, rect.height());
                }
                Some(Action::Orbit) => self.orbit_by_drag(dx, dy),
                Some(Action::Roll) => {
                    // Turn about the view direction as the pointer turns
                    // about the viewport centre.
                    if let Some(p) = resp.interact_pointer_pos() {
                        let c = rect.center();
                        let (a, b) = (p - d - c, p - c);
                        if a.length() > 8.0 && b.length() > 8.0 {
                            let deg = (a.x * b.y - a.y * b.x).atan2(a.dot(b)).to_degrees();
                            self.call("view.rotate", json!({"axis": "z", "deg": -deg as f64}));
                        }
                    }
                }
                Some(Action::Pan) => {
                    self.call("view.pan", json!({"dx_px": dx, "dy_px": dy}));
                }
                Some(Action::Zoom) => {
                    let sign = if nav.invert_zoom { -1.0 } else { 1.0 };
                    let f = (sign * dy * nav.zoom_speed * 2.0).exp();
                    self.call("view.zoom", json!({"factor": f}));
                }
                Some(Action::ZoomBox) => {
                    if let (Some((a, _)), Some(p)) = (self.band, resp.interact_pointer_pos()) {
                        self.band = Some((a, rect.clamp(p)));
                    }
                }
                _ => {}
            }
        }
        if resp.drag_stopped() {
            if self.patch_drag.is_some() {
                self.patch_drag_end(rect, nav.click_slop_px);
            }
            if self.lines.band.is_some() {
                self.edge_band_end(rect, nav.click_slop_px);
            }
            if self.block_drag.is_some() {
                self.block_drag_end();
            }
            if self.block_grow.is_some() {
                self.block_grow_end();
            }
            self.flat_drag_end();
            if self.drag == Some(Action::ZoomBox) {
                self.finish_band(rect, nav.click_slop_px);
            }
            self.look_let_go();
            self.drag = None;
            self.orbit_release();
        }
        let plain = Mods { shift: false, ..m };
        let click = resp
            .clicked_by(PointerButton::Primary)
            .then(|| resp.interact_pointer_pos())
            .flatten();
        if let Some(p) = click {
            // While measuring a click places a point (Alt: unsnapped);
            // else a click on a measurement's label selects it, and
            // elsewhere picks what is under it.
            if self.measuring.is_some() {
                self.measure_click(p, rect, m.alt);
            } else if self.patching.is_some() {
                self.patch_click(p, rect);
            } else if self.flow_picking().is_some() {
                self.flow_click(p, rect, m.shift);
            } else if self.routing() {
                self.route_click(p, rect);
            } else if self.edges_active() {
                self.edge_click(p, rect, m.shift, m.ctrl || m.cmd);
            } else if self.show_blocking && self.session.has_blocking() {
                // the Blocking editor: the Corners tool places a corner
                // where the click lands; else the front item under the
                // pointer (BE-61). Shift adds.
                self.block_click(
                    p,
                    rect,
                    m.shift,
                    crate::blocking_edit::snap(m.ctrl || m.cmd, m.alt),
                );
            } else if let Some(item) = self.measure_label_at(p) {
                let id = item.id(self.session.mesh_or_empty());
                self.call("select.item", json!({"item": id, "add": m.shift}));
            } else if nav.click(Button::Primary, plain) == Some(Action::Pick) {
                self.call("select.pick", json!({"ndc": ndc(p, rect), "add": m.shift}));
            }
        }
        self.hover(ui, resp, rect, hover);
        if resp.double_clicked_by(PointerButton::Middle)
            && nav.double_click(Button::Middle, m) == Some(Action::Fit)
        {
            self.call("view.fit", json!({}));
        }
        if !resp.hovered() {
            return;
        }
        let cursor = hover.filter(|_| nav.zoom_to_cursor).map(|p| ndc(p, rect));
        let sign = if nav.invert_zoom { -1.0 } else { 1.0 };
        if scroll != 0.0 && self.session.riding.is_some() {
            self.ride_by_wheel(scroll);
        } else if scroll != 0.0 && nav.scroll(m) == Some(Action::Zoom) {
            let f = (-sign * scroll as f64 * nav.zoom_speed).exp();
            self.call("view.zoom", json!({"factor": f, "cursor_ndc": cursor}));
        }
        if self.session.riding.is_none()
            && (pinch - 1.0).abs() > 1e-4
            && nav.pinch(Mods::NONE) == Some(Action::Zoom)
        {
            let f = 1.0 / pinch as f64;
            self.call("view.zoom", json!({"factor": f, "cursor_ndc": cursor}));
        }
    }

    /// The end of a rubber-band drag: zoom into the box, unless it is
    /// thinner than a click (then nothing happens); one box per press of
    /// W or the toolbar button (the maintainer's card of 2026-11-25).
    fn finish_band(&mut self, rect: Rect, slop: f64) {
        let band = self.band.take();
        self.zoom_armed = false;
        let Some((a, b)) = band else { return };
        let r = Rect::from_two_pos(a, b);
        if (r.width() as f64) < slop || (r.height() as f64) < slop {
            return;
        }
        self.call(
            "view.zoom_box",
            json!({"from_ndc": ndc(a, rect), "to_ndc": ndc(b, rect)}),
        );
    }

    /// The rubber band: a thin accent outline over a faint accent fill.
    fn draw_band(&self, ui: &Ui) {
        let Some((a, b)) = self.band else { return };
        let accent = color(self.palette(ui.ctx()).accent);
        let r = Rect::from_two_pos(a, b);
        let p = ui.painter();
        p.rect_filled(r, 0.0, accent.gamma_multiply(0.12));
        p.rect_stroke(
            r,
            0.0,
            egui::Stroke::new(1.5, accent),
            egui::StrokeKind::Middle,
        );
    }

    /// The point an orbit turns about (UI spec, Viewport): the point
    /// under `at` of the mesh, a cut, a result or an added geometry,
    /// looking through what is drawn see-through, or the centre of the faces shown when the
    /// pointer is over empty space.
    pub(crate) fn pivot_at(&mut self, at: Option<[f64; 2]>) -> Option<[f64; 3]> {
        if let Some(at) = at {
            let e = murmel_tools::call(
                "inspect.at",
                json!({ "ndc": at, "opaque": true }),
                &mut self.session,
            );
            let p = &e.result["hit"]["point"];
            if let Some(v) = p.as_array().filter(|v| v.len() == 3) {
                let c = |i: usize| v[i].as_f64();
                if let (Some(x), Some(y), Some(z)) = (c(0), c(1), c(2)) {
                    return Some([x, y, z]);
                }
            }
        }
        // Without a mesh, the middle of all there is.
        let Some(m) = &self.session.mesh else {
            let b = self.session.scene_bounds();
            return (!b.is_empty()).then(|| b.center());
        };
        m.surface
            .visible_bounds
            .or(m.surface.bounds)
            .map(|b| b.center())
    }

    /// Ask `inspect.at` once the pointer rests, and show the answer as a
    /// tooltip; the status bar shows the point.
    fn hover(&mut self, ui: &Ui, resp: &egui::Response, rect: Rect, pos: Option<Pos2>) {
        let key = format!(
            "{:?}|{}",
            self.session.camera, self.session.surface_revision
        );
        // While measuring the snap marker says what is under the pointer;
        // while a clip preview waits for its exact cut, nothing is asked
        // (a tool would wait for the cut).
        let Some(pos) = pos.filter(|_| {
            resp.hovered()
                && self.drag.is_none()
                && self.measuring.is_none()
                && self.patching.is_none()
                && self.flow_picking().is_none()
                && !self.routing()
                && self.session.preview.is_none()
        }) else {
            self.hover = None;
            return;
        };
        let now = self.now;
        let fresh = match &self.hover {
            Some(h) => (h.pos - pos).length() > 1.0 || h.key != key,
            None => true,
        };
        if fresh {
            self.hover = Some(Hover {
                pos,
                since: now,
                key: key.clone(),
                asked: false,
                hit: None,
            });
        }
        let Some(h) = &mut self.hover else { return };
        if !h.asked {
            if now - h.since >= HOVER_SECONDS {
                h.asked = true;
                let e = murmel_tools::call(
                    "inspect.at",
                    json!({"ndc": ndc(pos, rect)}),
                    &mut self.session,
                );
                h.hit = e
                    .ok()
                    .then(|| e.result["hit"].clone())
                    .filter(|v| !v.is_null());
            } else {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_secs_f64(HOVER_SECONDS));
            }
        }
        let Some(hit) = self.hover.as_ref().and_then(|h| h.hit.clone()) else {
            return;
        };
        let text = self.hover_text(&hit);
        resp.clone().on_hover_ui_at_pointer(|ui| {
            ui.label(RichText::new(text).monospace());
        });
    }

    fn hover_text(&self, hit: &serde_json::Value) -> String {
        let s = |k: &str| hit[k].as_str().unwrap_or("").to_string();
        let num = |k: &str| {
            s(k).split_once(':')
                .map_or(String::new(), |(_, n)| n.to_string())
        };
        let mut lines = Vec::new();
        if hit["cell"].is_string() {
            lines.push(self.i18n.tr_args(
                "hover-cell",
                &[
                    ("id", num("cell").into()),
                    ("kind", self.i18n.tr(&format!("kind-{}", s("kind"))).into()),
                    ("zone", s("zone").into()),
                ],
            ));
        }
        if hit["patch"].is_string() {
            lines.push(self.i18n.tr_args(
                "hover-face",
                &[
                    ("id", num("face").into()),
                    ("patch", s("patch").into()),
                    ("role", self.i18n.tr(&format!("role-{}", s("role"))).into()),
                ],
            ));
        } else if hit["face"].is_string() {
            lines.push(
                self.i18n
                    .tr_args("hover-open-face", &[("id", num("face").into())]),
            );
        } else {
            lines.push(self.i18n.tr("hover-section"));
        }
        lines.join("\n")
    }

    fn draw_mesh(
        &mut self,
        ui: &Ui,
        frame: &mut eframe::Frame,
        rect: Rect,
        dark: bool,
        cam: &murmel_engine::Camera,
    ) {
        let p = self.session.tokens.palette(dark).clone();
        let painter = ui.painter_at(rect);
        // Something may pass behind the model (burrow/visit.rs): it is
        // painted first and the model then drawn on a clear ground.
        let clear = self.visit_behind(&painter, rect, &p, cam);
        let (Some(rs), Some(g)) = (frame.wgpu_render_state(), self.gpu.as_mut()) else {
            painter.rect_filled(rect, 0.0, color(p.viewport_bottom));
            return;
        };
        let ppp = ui.ctx().pixels_per_point();
        let px = [
            ((rect.width() * ppp).round() as u32).clamp(1, murmel_render::MAX_SIDE),
            ((rect.height() * ppp).round() as u32).clamp(1, murmel_render::MAX_SIDE),
        ];
        // The field's range, map and style are uniforms: a change of them
        // draws again without a new surface.
        let field = self.session.field_paint();
        // During a clip drag: the surface without the moving planes, cut
        // by them on the GPU, and the thin layer of the cells they cross
        // over it, until the exact cut is in place.
        let drawn = self.session.drawn();
        let (surface, revision, planes, kinds, layer) = match &drawn {
            Some(d) => (
                Some(d.surface),
                d.revision,
                d.planes.as_slice(),
                d.kinds.as_slice(),
                d.layer,
            ),
            None => (None, self.session.surface_revision, &[][..], &[][..], None),
        };
        let layer_key = layer.map(|(_, r)| r);
        // During a slice drag: the moving slices drawn from the field's
        // grid until their exact faces are in place.
        let slice = self.session.slice_drawn();
        let slice_key = slice.as_ref().map(|d| {
            (
                &d.polygons,
                d.grid.as_ref().map(|g| g.id),
                &d.hide_faces,
                &d.hide_edges,
                &d.clips,
            )
        });
        // A new iso value: ray cast through its field's grid until its
        // exact surface is in place.
        let iso = self.session.iso_drawn();
        let iso_key = iso.as_ref().map(|d| {
            (
                d.texels.id,
                d.color,
                d.field.as_ref().map(|g| g.id),
                &d.hide_faces,
                &d.clips,
            )
        });
        // The schlieren image along the line of sight: rays through the
        // preview grid while the view moves, the exact image once it
        // rests (made on threads; draw again until it is in).
        // The porous structure shown: its code by id, its numbers as they
        // are (a change of a wall draws again with the same pipeline).
        let porous = self.session.porous_drawn();
        let porous_key = porous.as_ref().map(|d| {
            (
                (d.code_id, d.params, d.corners, d.color, d.form),
                (&d.clips, d.material, d.view),
                d.housed.as_ref().map(|h| (h.params, h.texels_id)),
                d.graded.as_ref().map(|g| g.id),
            )
        });
        // The particles shown: the instances by id, the rest as they are.
        let particles = self.session.particles_drawn();
        let particles_key = particles.as_ref().map(|d| {
            (
                [
                    Some(d.instances.id),
                    d.surface.as_ref().map(|s| s.id),
                    d.section.as_ref().map(|s| s.id),
                ],
                d.shift,
                d.radius,
                d.paint,
                d.solid,
                d.none,
                &d.planes,
            )
        });
        // Flames, smoke and fog: their grid by id.
        let gas = self.session.gas_drawn();
        let gas_key = gas.as_ref().map(|d| (d.grid.id, &d.clips));
        // The render settings and the materials drawn.
        let look = self.session.look;
        let materials = self.session.material_slots();
        let sight = self.session.sight_drawn(px);
        let sight_key = sight.as_ref().map(|d| d.key());
        if sight.as_ref().is_some_and(|d| d.pending) {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(SIGHT_POLL_MS));
        }
        // While the view moves the edges are left out if frames with
        // them are slow (the maintainer's card: over 33 ms).
        let display = &self.session.display;
        let gap = ui.input(|i| i.unstable_dt) as f64;
        let on_faces = display.draw_edges() && display.mesh_faces();
        // So are the clear bodies behind the nearest one.
        let hideable = on_faces || self.session.clear_bodies();
        let moving = self
            .moving_edges
            .frame(self.now, gap, cam, (revision, px), hideable);
        match moving.repaint {
            Some(s) if s <= 0.0 => ui.ctx().request_repaint(),
            Some(s) => ui
                .ctx()
                .request_repaint_after(std::time::Duration::from_secs_f64(s)),
            None => {}
        }
        let edges = display.draw_edges() && !(moving.hide && on_faces);
        let clear_layers = if moving.hide {
            1
        } else {
            murmel_render::CLEAR_LAYERS
        };
        let cutouts: Vec<_> = display.active_cutouts().copied().collect();
        let blocks = self.session.block_draw();
        let blocks_key = blocks
            .as_ref()
            .map(|b| (b.revision, format!("{:?}", b.look)));
        let rider = self.session.rider_drawn();
        let rider_key = rider.as_ref().map(murmel_engine::rider::RiderDraw::key);
        let key = format!(
            "{cam:?}|{rider_key:?}|{blocks_key:?}|{revision}|{planes:?}|{kinds:?}|{cutouts:?}|{layer_key:?}|{slice_key:?}|{iso_key:?}|{porous_key:?}|{particles_key:?}|{sight_key:?}|{px:?}|{dark}|{clear}|{:?}|{edges}|{clear_layers}|{field:?}|{}|{look:?}|{:?}|{materials:?}|{gas_key:?}",
            display.render_mode,
            display.geometry_alpha(),
            self.session.sky.as_ref().map(|k| k.id)
        );
        if g.last.as_deref() != Some(key.as_str()) {
            g.renderer.render(
                &rs.device,
                &rs.queue,
                &View {
                    surface,
                    revision,
                    camera: cam,
                    size: px,
                    floor_color: self.session.tokens.mesh.floor.linear(),
                    bg_top: p.viewport_top.linear(),
                    bg_bottom: p.viewport_bottom.linear(),
                    bg_angle: 0.0,
                    faces: self.session.display.draw_faces(),
                    edges,
                    line_width: 1.0,
                    transparent: clear,
                    field: field.as_ref(),
                    scale: ppp,
                    clip_planes: planes,
                    clip_kinds: kinds,
                    cutouts: &cutouts,
                    layer,
                    slice: slice.as_ref(),
                    iso: iso.as_ref(),
                    porous: porous.as_ref(),
                    particles: particles.as_ref(),
                    gas: gas.as_ref(),
                    geometry_alpha: self.session.display.geometry_alpha(),
                    sight: sight.as_ref(),
                    blocks: blocks.as_ref(),
                    rider: rider.as_ref(),
                    tile: None,
                    look,
                    sky: self.session.sky.as_deref(),
                    materials: &materials,
                    clear_layers,
                },
            );
            if let Some(view) = g.renderer.egui_view() {
                let mut r = rs.renderer.write();
                match g.texture {
                    Some((id, s)) if s == px => {
                        r.update_egui_texture_from_wgpu_texture(
                            &rs.device,
                            view,
                            wgpu::FilterMode::Linear,
                            id,
                        );
                    }
                    Some((id, _)) => {
                        r.update_egui_texture_from_wgpu_texture(
                            &rs.device,
                            view,
                            wgpu::FilterMode::Linear,
                            id,
                        );
                        g.texture = Some((id, px));
                    }
                    None => {
                        let id =
                            r.register_native_texture(&rs.device, view, wgpu::FilterMode::Linear);
                        g.texture = Some((id, px));
                    }
                }
            }
            g.last = Some(key);
        }
        if let Some((id, _)) = g.texture {
            painter.image(
                id,
                rect,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );
        }
        if let Some(e) = g.errors.take() {
            self.error = Some(murmel_tools::Diagnostic::new(e.code, e.message));
            self.error_since = None;
        }
    }

    fn overlays(&self, ui: &Ui, rect: Rect, dark: bool, cam: &murmel_engine::Camera) {
        let p = self.session.tokens.palette(dark);
        let painter = ui.painter_at(rect);
        let body = egui::FontId::proportional(13.0);
        // What is being opened, while nothing is shown. An empty view
        // stays empty (the maintainer's wish of 2027-01-01).
        if !self.session.has_scene()
            && let Some(text) = self.opening_text()
        {
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                text,
                body.clone(),
                color(p.text_secondary),
            );
        }
        // View note, top left.
        let proj = cam.projection;
        let note = format!(
            "{} · {}",
            self.i18n.tr(&format!(
                "render-mode-{}",
                self.session.display.render_mode.key()
            )),
            if cam.is_orthographic() {
                self.i18n.tr("projection-orthographic")
            } else {
                self.i18n.tr(&format!("projection-{}", proj.key()))
            }
        );
        let galley = painter.layout_no_wrap(note, body, color(p.text_primary));
        let at = rect.min + egui::vec2(16.0, 16.0 + self.cube_room().0);
        let bg = Rect::from_min_size(at, galley.size() + egui::vec2(20.0, 10.0));
        painter.rect_filled(bg, 6.0, color(p.bg_panel).gamma_multiply(0.92));
        painter.galley(at + egui::vec2(10.0, 5.0), galley, Color32::WHITE);

        // The readout of a ride, bottom centre as in its movies.
        if let Some(text) = murmel_tools::ride::readout_text(&self.session, &self.i18n) {
            let font = egui::FontId::monospace(13.0);
            let galley = painter.layout_no_wrap(text, font, color(p.text_primary));
            let size = galley.size() + egui::vec2(20.0, 10.0);
            let at = rect.center_bottom() - egui::vec2(0.5 * size.x, 16.0 + size.y);
            let bg = Rect::from_min_size(at, size);
            painter.rect_filled(bg, 6.0, color(p.bg_panel).gamma_multiply(0.92));
            painter.galley(at + egui::vec2(10.0, 5.0), galley, Color32::WHITE);
        }

        // Axis triad, bottom left: X red, Y green, Z blue.
        let t = &self.session.tokens.mesh;
        let origin = Pos2::new(
            rect.left() + 48.0 + self.cube_room().1,
            rect.bottom() - 48.0,
        );
        let (right, up) = cam.basis();
        let len = 28.0;
        let mut axes = [
            (glam_dir(0), t.axis_x, "X"),
            (glam_dir(1), t.axis_y, "Y"),
            (glam_dir(2), t.axis_z, "Z"),
        ];
        // Draw the axis pointing away first.
        let to_eye = cam.to_eye();
        axes.sort_by(|a, b| {
            let da: f64 = (0..3).map(|k| a.0[k] * to_eye[k]).sum();
            let db: f64 = (0..3).map(|k| b.0[k] * to_eye[k]).sum();
            da.total_cmp(&db)
        });
        for (dir, c, label) in axes {
            let sx: f64 = (0..3).map(|k| dir[k] * right[k]).sum();
            let sy: f64 = (0..3).map(|k| dir[k] * up[k]).sum();
            let end = origin + egui::vec2(sx as f32 * len, -sy as f32 * len);
            painter.line_segment([origin, end], egui::Stroke::new(2.0, color(c)));
            painter.text(
                origin + (end - origin) * 1.3,
                egui::Align2::CENTER_CENTER,
                label,
                egui::FontId::proportional(11.0),
                color(c),
            );
        }
    }
}

fn glam_dir(k: usize) -> [f64; 3] {
    let mut d = [0.0; 3];
    d[k] = 1.0;
    d
}

/// A screen point as normalised device coordinates (-1..1, y up).
pub(crate) fn ndc(p: Pos2, rect: Rect) -> [f64; 2] {
    let x = (p.x - rect.left()) / rect.width().max(1.0) * 2.0 - 1.0;
    let y = 1.0 - (p.y - rect.top()) / rect.height().max(1.0) * 2.0;
    [x as f64, y as f64]
}

/// Whether `at` lies inside the polygon `ring` on screen (even-odd rule;
/// Shimrat, "Algorithm 112: position of point relative to polygon",
/// CACM 1962).
fn inside(ring: &[egui::Pos2], at: egui::Pos2) -> bool {
    let mut odd = false;
    let n = ring.len();
    for i in 0..n {
        let (a, b) = (ring[i], ring[(i + n - 1) % n]);
        if (a.y > at.y) != (b.y > at.y) && at.x < (b.x - a.x) * (at.y - a.y) / (b.y - a.y) + a.x {
            odd = !odd;
        }
    }
    odd
}
