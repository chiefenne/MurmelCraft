//! The pointer in the Blocking editor, stage M2 "Corners" (plan "Manual
//! mesh blocking editor", Final design, Interaction): the Corners tool
//! (Q) places a corner where a click lands, the Move tool (V) drags a
//! corner (a tied one slides on its wall or line; Alt lifts it off) and
//! welds it to the corner it is dropped on, and a marker under the
//! pointer names what a click would land on (BE-30: a corner, the work
//! plane, a corner of sharp lines, a triangle corner, a sharp line, the
//! wall, inside the wall by the inset). Ctrl snaps to the wall only, Alt
//! to nothing. Every action is a `block.*` tool call; a drag is one step
//! of the editor's history, the weld at its end included.

use egui::{Pos2, Rect, Ui};
use murmel_engine::Camera;
use murmel_engine::SnapKind;
use murmel_engine::blocking::{Target, Tool};
use serde_json::json;

use crate::app::MurmelApp;
use crate::measure::{Style, label, snap_marker};
use crate::style::color;
use crate::viewport::ndc;

/// What a click snaps to with these keys held (BE-30): Alt nothing,
/// Ctrl (Cmd) the wall only, else everything.
pub(crate) fn snap(ctrl: bool, alt: bool) -> &'static str {
    if alt {
        "none"
    } else if ctrl {
        "wall"
    } else {
        "all"
    }
}

impl MurmelApp {
    /// The editor's tool while the Blocking panel shows a blocking.
    pub(crate) fn block_tool(&self) -> Option<Tool> {
        self.session
            .blocking
            .as_ref()
            .filter(|_| self.show_blocking)
            .map(|b| b.tool)
    }

    /// Prepare ▸ New blocking…: where the new blocking is written.
    pub(crate) fn block_new_dialog(&mut self) {
        let mut d = rfd::FileDialog::new()
            .set_title(self.i18n.tr("cmd-block-new"))
            .add_filter(self.i18n.tr("blocking-file-kind"), &["json"])
            .set_file_name("topo.json");
        if let Some(dir) = self
            .session
            .mesh
            .as_ref()
            .and_then(|m| m.path.parent().map(std::path::Path::to_path_buf))
        {
            d = d.set_directory(dir);
        }
        if let Some(path) = d.save_file() {
            self.call("block.new", json!({"path": path}));
        }
    }

    /// Ask `block.hover` what the pointer is over, when it moved or the
    /// view changed (the Corners and Move tools; not while a corner is
    /// dragged, which asks itself).
    pub(crate) fn block_hover_at(&mut self, rect: Rect, pointer: Option<Pos2>, snap: &str) {
        let Some(tool) = self.block_tool() else {
            return;
        };
        if self.block_drag.is_some() {
            return;
        }
        let pointer = pointer.filter(|_| tool != Tool::Select);
        let revision = self.session.blocking.as_ref().map_or(0, |b| b.revision);
        let key = format!(
            "{pointer:?}|{snap}|{:?}|{}|{rect:?}|{:?}",
            self.session.camera,
            self.session.surface_revision,
            self.session
                .display
                .active_clip()
                .map(|c| (c.origin, c.normal))
        );
        if self.block_hover_key == key && self.block_hover_revision == revision {
            return;
        }
        let input = match pointer {
            Some(p) => json!({"ndc": ndc(p, rect), "snap": snap}),
            None => json!({}),
        };
        murmel_tools::call("block.hover", input, &mut self.session);
        self.block_hover_key = key;
        self.block_hover_revision = self.session.blocking.as_ref().map_or(0, |b| b.revision);
    }

    /// A primary drag starts on a corner with the Move tool: it moves the
    /// corner instead of the view.
    pub(crate) fn block_drag_start(&mut self, at: Pos2, rect: Rect) -> bool {
        if self.block_tool() != Some(Tool::Move) {
            return false;
        }
        let e = murmel_tools::call(
            "block.hover",
            json!({"ndc": ndc(at, rect)}),
            &mut self.session,
        );
        let Some(v) = e.result["target"]["corner"].as_u64() else {
            return false;
        };
        self.block_drag = Some(v as usize);
        true
    }

    /// The dragged corner follows the pointer (tied, it slides on its
    /// target; with Alt it is lifted off and freed); the corner under it,
    /// the dragged one left out, is what a drop welds it to (not with
    /// Alt).
    pub(crate) fn block_drag_to(&mut self, p: Pos2, rect: Rect, alt: bool) {
        let Some(v) = self.block_drag else { return };
        let at = ndc(p, rect);
        if self
            .call(
                "block.move_vertex",
                json!({"vertex": v, "ndc": at, "lift": alt}),
            )
            .is_none()
        {
            self.block_drag = None;
            return;
        }
        murmel_tools::call(
            "block.hover",
            json!({"ndc": at, "except": v, "snap": snap(false, alt)}),
            &mut self.session,
        );
    }

    /// The drop: on another corner the dragged one is welded to it, in
    /// the same step as the drag (BE-26 in part).
    pub(crate) fn block_drag_end(&mut self) {
        let Some(v) = self.block_drag else { return };
        let onto = self
            .session
            .blocking
            .as_ref()
            .and_then(|b| b.hover.as_ref())
            .and_then(Target::corner);
        if let Some(c) = onto.filter(|c| *c != v) {
            self.call("block.weld_vertices", json!({"pairs": [[v, c]]}));
        }
        self.block_drag = None;
        self.block_hover_key.clear();
    }

    /// A click in the viewport while the Blocking panel shows a blocking:
    /// the Corners tool places a corner where it lands (or picks the
    /// corner there); the others pick (BE-61). Shift adds to the
    /// selection.
    pub(crate) fn block_click(&mut self, p: Pos2, rect: Rect, shift: bool, snap: &str) {
        let at = ndc(p, rect);
        if self.block_tool() == Some(Tool::Corners) {
            self.call(
                "block.add_vertex",
                json!({"ndc": at, "add": shift, "snap": snap}),
            );
        } else {
            self.call("block.pick", json!({"ndc": at, "add": shift}));
        }
        self.block_hover_key.clear();
    }

    /// The marker of what the pointer is over (a square on a corner or a
    /// fixed point, a diamond on the work plane or a line, a cross on the
    /// wall) with its name, and while a corner is dragged what a drop
    /// does.
    pub(crate) fn block_overlay(&self, ui: &Ui, rect: Rect, cam: &Camera, dark: bool) {
        let Some(tool) = self.block_tool() else {
            return;
        };
        if tool == Tool::Select {
            return;
        }
        let Some(b) = self.session.blocking.as_ref() else {
            return;
        };
        let Some(t) = b.hover.as_ref() else { return };
        let (origin, radius) = self
            .session
            .mesh
            .as_ref()
            .map_or(([0.0; 3], 1.0), |m| (m.surface.origin, m.surface.radius));
        let aspect = (rect.width() / rect.height().max(1.0)) as f64;
        let Some([x, y]) = cam.project(origin, radius, aspect, t.at()) else {
            return;
        };
        let at = Pos2::new(
            rect.left() + ((x + 1.0) * 0.5) as f32 * rect.width(),
            rect.top() + ((1.0 - y) * 0.5) as f32 * rect.height(),
        );
        let palette = self.session.tokens.palette(dark).clone();
        let mc = *self.session.tokens.measure.colors(dark);
        let style = Style {
            line: color(mc.line),
            probe: color(mc.probe),
            halo: color(mc.halo),
            text: color(palette.text_primary),
            bg: color(palette.bg_panel).gamma_multiply(0.92),
        };
        let painter = ui.painter_at(rect);
        let kind = match t.key() {
            "corner" | "line_corner" | "triangle_corner" => SnapKind::Node,
            "work_plane" | "line" => SnapKind::Edge,
            _ => SnapKind::Surface,
        };
        snap_marker(&painter, at, kind, style.line, style.halo);
        let text = match (t, self.block_drag, tool) {
            (Target::Corner { corner, .. }, Some(_), _) => self
                .i18n
                .tr_args("blocking-snap-weld", &[("n", (*corner).into())]),
            (Target::Corner { corner, .. }, None, Tool::Move) => self
                .i18n
                .tr_args("blocking-snap-drag", &[("n", (*corner).into())]),
            (Target::Corner { corner, .. }, None, _) => self
                .i18n
                .tr_args("blocking-snap-corner", &[("n", (*corner).into())]),
            (
                Target::Wall {
                    tie: Some(murmel_engine::blocking::Tie::Line { line, .. }),
                    ..
                },
                _,
                _,
            ) => self
                .i18n
                .tr_args("blocking-snap-line", &[("n", (*line).into())]),
            (Target::Inside { by, .. }, _, _) => self
                .i18n
                .tr_args("blocking-snap-inside", &[("by", format!("{by:.4}").into())]),
            (t, _, _) => match t.key() {
                "line_corner" => self.i18n.tr("blocking-snap-line-corner"),
                "triangle_corner" => self.i18n.tr("blocking-snap-triangle-corner"),
                "free" => self.i18n.tr("blocking-snap-free"),
                "work_plane" => self.i18n.tr("blocking-snap-work-plane"),
                _ => self.i18n.tr("blocking-snap-wall"),
            },
        };
        label(
            &painter,
            &style,
            style.line,
            at + egui::vec2(10.0, 8.0),
            &text,
            true,
            false,
        );
    }
}
