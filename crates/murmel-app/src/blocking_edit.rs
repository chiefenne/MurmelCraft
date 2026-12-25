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
//!
//! Stage M3 "Build": the Corners tool's clicks fill the ring of the next
//! block (numbered marks, built at the eighth) and a drag pulls a ring of
//! four into a block; the Section tool (X) shows the duct's section under
//! the pointer, places it with a click and sweeps it with a drag; the
//! Extrude tool (E) grows the outside face under the pointer (Shift its
//! front, Alt straight); the Split tool (S) shows the cut through the
//! edge under the pointer and makes it with a click. A drag calls
//! `block.grow` or `block.extrude` at every move with where it started
//! and where the pointer is; the engine builds again from the gesture's
//! start each time, so the whole drag is one step.
//!
//! Stage M4 "Connect": the Connect tool (B) picks an outside face with a
//! click and connects it with the face clicked next (a bridge, a block in
//! their corner); a second click on the first face fills the closed gap
//! behind it, Shift + click welds the first face onto the second. While
//! the pointer is over a face the block a click would build is drawn,
//! with what the click does beside the pointer (or why it would not).

use egui::{Pos2, Rect, Stroke, Ui};
use murmel_engine::Camera;
use murmel_engine::SnapKind;
use murmel_engine::blocking::{Target, Tool};
use serde_json::json;

use crate::app::MurmelApp;

/// A drag of the Corners, Section or Extrude tool that grows a block:
/// the tool it calls, its input without the pointer, and where it began.
#[derive(Clone, Debug)]
pub(crate) struct Grow {
    pub(crate) tool: &'static str,
    pub(crate) input: serde_json::Value,
    pub(crate) start: Pos2,
}

/// How far the pointer must go before a drag builds (pixels): a press
/// that barely moves builds nothing.
const GROW_SLOP: f32 = 3.0;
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
    /// view changed (every tool but Select; not while a corner is dragged
    /// or a block grown, which ask themselves). `front` (Shift) asks the
    /// Extrude tool for the whole front.
    pub(crate) fn block_hover_at(
        &mut self,
        rect: Rect,
        pointer: Option<Pos2>,
        snap: &str,
        front: bool,
    ) {
        let Some(tool) = self.block_tool() else {
            return;
        };
        if self.block_drag.is_some() || self.block_grow.is_some() {
            return;
        }
        let pointer = pointer.filter(|_| tool != Tool::Select);
        let revision = self.session.blocking.as_ref().map_or(0, |b| b.revision);
        let key = format!(
            "{pointer:?}|{snap}|{front}|{tool:?}|{:?}|{}|{rect:?}|{:?}",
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
            Some(p) => json!({"ndc": ndc(p, rect), "snap": snap, "front": front}),
            None => json!({}),
        };
        murmel_tools::call("block.hover", input, &mut self.session);
        self.block_hover_key = key;
        self.block_hover_revision = self.session.blocking.as_ref().map_or(0, |b| b.revision);
    }

    /// A primary drag that builds instead of moving the view: the
    /// Corners tool pulls a ring of four, the Section tool sweeps the
    /// section under the pointer, the Extrude tool grows the outside face
    /// under it (`front`: Shift, its whole front); `straight` (Alt) moves
    /// the face as it is. Whether the drag is the editor's.
    pub(crate) fn block_grow_start(
        &mut self,
        at: Pos2,
        rect: Rect,
        front: bool,
        straight: bool,
    ) -> bool {
        let Some(tool) = self.block_tool() else {
            return false;
        };
        let from = ndc(at, rect);
        let hover = |s: &mut murmel_engine::Session| {
            murmel_tools::call(
                "block.hover",
                json!({"ndc": from, "front": front}),
                s,
            )
            .result["preview"]
                .clone()
        };
        let input = match tool {
            Tool::Corners => {
                let ring = self
                    .session
                    .blocking
                    .as_ref()
                    .map(|b| b.ring.clone())
                    .unwrap_or_default();
                if ring.len() != 4 {
                    return false;
                }
                json!({"face": ring, "from": from, "straight": straight})
            }
            Tool::Section => {
                let p = hover(&mut self.session);
                let (Some(corners), Some(ties)) = (p["corners"].as_array(), p["ties"].as_array())
                else {
                    return false;
                };
                let face: Vec<serde_json::Value> = corners
                    .iter()
                    .zip(ties)
                    .map(|(c, t)| json!({"at": c, "tie": t}))
                    .collect();
                json!({"face": face, "from": from, "straight": straight})
            }
            Tool::Extrude => {
                let p = hover(&mut self.session);
                if p["faces"].as_array().is_none_or(|f| f.is_empty()) {
                    return false;
                }
                json!({"faces": p["faces"], "from": from, "straight": straight})
            }
            _ => return false,
        };
        let tool = if tool == Tool::Extrude {
            "block.extrude"
        } else {
            "block.grow"
        };
        self.block_grow = Some(crate::blocking_edit::Grow {
            tool,
            input,
            start: at,
        });
        true
    }

    /// The pointer of a drag that grows a block: built again from where
    /// the drag began, once the pointer left the press's place.
    pub(crate) fn block_grow_to(&mut self, p: Pos2, rect: Rect) {
        let Some(g) = self.block_grow.clone() else {
            return;
        };
        if (p - g.start).length() < GROW_SLOP {
            return;
        }
        let mut input = g.input;
        input["ndc"] = json!(ndc(p, rect));
        self.call(g.tool, input);
    }

    /// The end of a drag that grew a block.
    pub(crate) fn block_grow_end(&mut self) {
        self.block_grow = None;
        self.block_hover_key.clear();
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
            .call_now(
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
        match self.block_tool() {
            Some(Tool::Corners) => {
                let r = self.call_now(
                    "block.add_vertex",
                    json!({"ndc": at, "add": shift, "snap": snap}),
                );
                self.block_built_note(r.as_ref());
            }
            Some(Tool::Section) => {
                self.call("block.section", json!({"ndc": at}));
            }
            Some(Tool::Split) => {
                self.call("block.split_block", json!({"ndc": at}));
            }
            Some(Tool::Connect) => {
                let r = self.call_now("block.connect", json!({"ndc": at, "weld": shift}));
                if let Some(n) = r.as_ref().and_then(|r| r["connect"]["welded"].as_u64()) {
                    self.notice = Some(
                        self.i18n
                            .tr_args("blocking-connect-welded", &[("count", n.into())]),
                    );
                    self.notice_since = None;
                }
            }
            _ => {
                self.call("block.pick", json!({"ndc": at, "add": shift}));
            }
        }
        self.block_hover_key.clear();
    }

    /// A sweep that stopped short says why (the duct ends or branches).
    fn block_built_note(&mut self, r: Option<&serde_json::Value>) {
        let stop = r.and_then(|r| r["built"]["stop"].as_str());
        if let Some(stop) = stop {
            self.notice = Some(self.i18n.tr(&format!("blocking-built-stop-{stop}")));
            self.notice_since = None;
        }
    }

    /// The ring of the next block (numbered marks, its first face drawn
    /// round once it has four) and what the tool under the pointer would
    /// build or cut: the duct's section, the faces to extrude, the cut.
    fn block_shapes(&self, ui: &Ui, rect: Rect, cam: &Camera, dark: bool) {
        let Some(b) = self.session.blocking.as_ref() else {
            return;
        };
        let (origin, radius) = self
            .session
            .mesh
            .as_ref()
            .map_or(([0.0; 3], 1.0), |m| (m.surface.origin, m.surface.radius));
        let aspect = (rect.width() / rect.height().max(1.0)) as f64;
        let project = cam.projector(origin, radius, aspect);
        let screen = |p: [f64; 3]| {
            project(p).map(|[x, y]| {
                Pos2::new(
                    rect.left() + ((x + 1.0) * 0.5) as f32 * rect.width(),
                    rect.top() + ((1.0 - y) * 0.5) as f32 * rect.height(),
                )
            })
        };
        let mc = *self.session.tokens.measure.colors(dark);
        let (line, halo) = (color(mc.line), color(mc.halo));
        let probe = color(mc.probe);
        let painter = ui.painter_at(rect);
        let loop_of = |pts: &[Pos2], stroke: Stroke| {
            for k in 0..pts.len() {
                painter.line_segment([pts[k], pts[(k + 1) % pts.len()]], stroke);
            }
        };
        // the ring: its corners numbered as clicked
        let ring: Vec<Pos2> = b
            .ring
            .iter()
            .filter_map(|v| b.file.vertices.get(*v).and_then(|p| screen(*p)))
            .collect();
        if ring.len() == b.ring.len() {
            for face in ring.chunks(4) {
                if face.len() == 4 {
                    loop_of(face, Stroke::new(3.0, halo));
                    loop_of(face, Stroke::new(1.5, probe));
                } else {
                    for w in face.windows(2) {
                        painter.line_segment([w[0], w[1]], Stroke::new(1.5, probe));
                    }
                }
            }
            for (k, at) in ring.iter().enumerate() {
                painter.circle(*at, 7.0, probe, Stroke::new(1.5, halo));
                painter.text(
                    *at,
                    egui::Align2::CENTER_CENTER,
                    (k + 1).to_string(),
                    egui::FontId::proportional(10.0),
                    halo,
                );
            }
        }
        let Some(preview) = b.preview.as_ref() else {
            return;
        };
        use murmel_engine::blocking::Preview;
        let quads: Vec<Vec<Pos2>> = match preview {
            Preview::Section {
                corners, outline, ..
            } => {
                let pts: Vec<Pos2> = outline.iter().filter_map(|p| screen(*p)).collect();
                if pts.len() == outline.len() {
                    loop_of(&pts, Stroke::new(1.0, line));
                }
                vec![corners.iter().filter_map(|p| screen(*p)).collect()]
            }
            Preview::Faces { quads, .. }
            | Preview::Cut { quads, .. }
            | Preview::Connect { quads, .. } => quads
                .iter()
                .map(|q| q.iter().filter_map(|p| screen(*p)).collect())
                .collect(),
        };
        // the Connect tool's first face, drawn round in the probe colour
        if let Preview::Connect { first: Some(f), .. } = preview {
            let q: Vec<Pos2> = f
                .iter()
                .filter_map(|v| b.file.vertices.get(*v).and_then(|p| screen(*p)))
                .collect();
            if q.len() == 4 {
                loop_of(&q, Stroke::new(3.0, halo));
                loop_of(&q, Stroke::new(2.0, probe));
            }
        }
        for q in quads.iter().filter(|q| q.len() == 4) {
            painter.add(egui::Shape::convex_polygon(
                q.clone(),
                line.gamma_multiply(0.18),
                Stroke::NONE,
            ));
            loop_of(q, Stroke::new(3.0, halo));
            loop_of(q, Stroke::new(1.5, line));
            for p in q {
                painter.circle_filled(*p, 3.5, line);
            }
        }
        // what a click or a drag does, beside the pointer
        if let Some(at) = self.viewport_hover {
            let text = match preview {
                Preview::Section { .. } => self.i18n.tr("blocking-preview-section"),
                Preview::Faces { faces, .. } => self
                    .i18n
                    .tr_args("blocking-preview-faces", &[("count", faces.len().into())]),
                Preview::Cut { quads, .. } => self
                    .i18n
                    .tr_args("blocking-preview-cut", &[("count", quads.len().into())]),
                Preview::Connect {
                    action, refused, ..
                } => {
                    use murmel_engine::blocking::Action;
                    match action {
                        Action::Pick if quads.len() > 1 => {
                            self.i18n.tr("blocking-preview-connect-pick-gap")
                        }
                        Action::Pick => self.i18n.tr("blocking-preview-connect-pick"),
                        Action::Fill => self.i18n.tr("blocking-preview-connect-fill"),
                        Action::Bridge => self.i18n.tr("blocking-preview-connect-bridge"),
                        Action::Corner => self.i18n.tr("blocking-preview-connect-corner"),
                        Action::Gap => self.i18n.tr("blocking-preview-connect-gap"),
                        Action::Weld => self.i18n.tr("blocking-preview-connect-weld"),
                        Action::Refused => self.i18n.tr_args(
                            "blocking-preview-connect-refused",
                            &[("why", refused.clone().unwrap_or_default().into())],
                        ),
                    }
                }
            };
            let palette = self.session.tokens.palette(dark).clone();
            let style = Style {
                line,
                probe,
                halo,
                text: color(palette.text_primary),
                bg: color(palette.bg_panel).gamma_multiply(0.92),
            };
            label(
                &painter,
                &style,
                line,
                at + egui::vec2(14.0, 12.0),
                &text,
                true,
                false,
            );
        }
    }

    /// The marker of what the pointer is over (a square on a corner or a
    /// fixed point, a diamond on the work plane or a line, a cross on the
    /// wall) with its name, and while a corner is dragged what a drop
    /// does.
    pub(crate) fn block_overlay(&self, ui: &Ui, rect: Rect, cam: &Camera, dark: bool) {
        let Some(tool) = self.block_tool() else {
            return;
        };
        self.block_shapes(ui, rect, cam, dark);
        if !matches!(tool, Tool::Corners | Tool::Move) {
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
