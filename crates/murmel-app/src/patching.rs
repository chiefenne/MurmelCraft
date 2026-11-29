//! Naming the boundary patches of a surface model in the window (patch
//! picking plan, phase 3): the Boundaries menu, the pick mode, the name
//! popup and the patch panel. Every change is a `patch.*` tool call, so
//! the window does nothing an agent cannot.
//!
//! - Pick mode ("Define patches"): the facet under the pointer is
//!   outlined at once (`patch.at`); once the pointer rests, the plane a
//!   click would take is shown faintly (`patch.preview`). A click opens
//!   the name popup.
//! - Name popup: the next free name of the role named last, selected so
//!   typing replaces it; a name that holds a role (`inlet_main`) sets it
//!   until a role is chosen by hand. Enter or OK runs
//!   `patch.select_plane`, Esc or Cancel drops the pick.
//! - Patch panel: a row per patch (`patch.list`) with its colour, role,
//!   facets and area; rename, role, merge, clear, and the buttons for the
//!   rest, undo and the files.
//!
//! - Pick tools (the maintainer's cards of 2026-11-29): buttons in the
//!   panel and the Boundaries menu choose what the pointer does. Flat
//!   (`patch.select_plane`), Smooth (`patch.grow`: across edges gentler
//!   than the edge angle, keeping out of patches already named) and
//!   Normal (`patch.select_normal`) work from a click and preview on
//!   hover; Box (`patch.select_box`) drags a rectangle and Brush
//!   (`patch.brush`) paints; both open the popup when the drag ends.
//!   Their angles and the brush radius are your defaults
//!   (`[defaults.patches]`).
//!
//! While the editor is open (the pick mode or the panel), Ctrl + Z steps
//! back the last patch edit (`patch.undo`), since the session's journal
//! never undoes the model.

use std::collections::HashMap;

use egui::{Color32, Key, Modifiers, Pos2, Rect, RichText, Role, Sense, Stroke, Ui, WidgetInfo};
use murmel_engine::defaults::Kind;
use murmel_engine::patches::PickSettings;
use murmel_engine::{Camera, Item};
use murmel_mesh::PatchRole;
use serde_json::{Value, json};

use crate::app::MurmelApp;
use crate::i18n::count;
use crate::panels::number;
use crate::style::color;

/// The most facets of a plane preview filled in; past this only the
/// first ones are drawn (the count says how many it takes).
pub const PREVIEW_LIMIT: usize = 100_000;
/// The most points of a brush stroke sent to `patch.brush`.
const MAX_STROKE: usize = 400;

/// `patch.list` as the panel read it, and the surface revision, the
/// patch history's length and the file it was read for.
pub type ListCache = ((u64, usize, Option<std::path::PathBuf>), Value);
/// A triangle and a line segment of a preview, in model coordinates.
type Triangle = [[f64; 3]; 3];
type Segment = [[f64; 3]; 2];

/// What the pointer does in the pick mode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PatchTool {
    #[default]
    Flat,
    Smooth,
    Normal,
    Box,
    Brush,
}

impl PatchTool {
    pub const ALL: [PatchTool; 5] = [
        PatchTool::Flat,
        PatchTool::Smooth,
        PatchTool::Normal,
        PatchTool::Box,
        PatchTool::Brush,
    ];

    /// Its name in command ids (`window.patch_tool:<key>`) and strings.
    pub fn key(self) -> &'static str {
        match self {
            PatchTool::Flat => "flat",
            PatchTool::Smooth => "smooth",
            PatchTool::Normal => "normal",
            PatchTool::Box => "box",
            PatchTool::Brush => "brush",
        }
    }

    pub fn from_key(k: &str) -> Option<PatchTool> {
        PatchTool::ALL.into_iter().find(|t| t.key() == k)
    }

    /// The selection of `patch.preview` and the tool that takes it.
    pub fn tools(self) -> (&'static str, &'static str) {
        match self {
            PatchTool::Flat => ("select_plane", "patch.select_plane"),
            PatchTool::Smooth => ("grow", "patch.grow"),
            PatchTool::Normal => ("select_normal", "patch.select_normal"),
            PatchTool::Box => ("select_box", "patch.select_box"),
            PatchTool::Brush => ("brush", "patch.brush"),
        }
    }

    /// It works by dragging, not by a click.
    pub fn drags(self) -> bool {
        matches!(self, PatchTool::Box | PatchTool::Brush)
    }
}

/// A box or a brush stroke being dragged, in screen points.
#[derive(Clone, Debug)]
pub enum PatchDrag {
    Box(Pos2, Pos2),
    Brush(Vec<Pos2>),
}

/// The pick mode while it is on.
#[derive(Default)]
pub struct Patching {
    /// The facet under the pointer.
    pub hover: Option<FacetHover>,
    /// The plane a click on the hovered facet would take, once the
    /// pointer rested.
    pub preview: Option<Preview>,
    /// The name popup after a click.
    pub popup: Option<NamePopup>,
}

/// The facet under the pointer, as `patch.at` gave it.
pub struct FacetHover {
    /// The pointer, the view and the surface it was asked for.
    key: String,
    /// When the pointer came to this facet.
    since: f64,
    pub facet: Option<usize>,
    corners: Vec<[f64; 3]>,
    /// The patch it is in now.
    pub patch: String,
}

/// What a pick takes (`patch.preview`), and its facets' triangles and
/// border for drawing.
pub struct Preview {
    /// The preview's input, as text: the pick it shows.
    key: String,
    revision: u64,
    pub count: usize,
    pub area: f64,
    /// The patches its facets are in now, with how many.
    pub from: Vec<(String, usize)>,
    triangles: Vec<Triangle>,
    border: Vec<Segment>,
    /// The fill as drawn last, kept while the view stays.
    drawn: Option<(String, egui::Mesh)>,
}

/// The name popup of a pick.
pub struct NamePopup {
    /// The tool that takes the pick, and its input without name and role.
    pub tool: &'static str,
    pub input: Value,
    /// The preview it shows.
    key: String,
    /// Where it opened.
    pub at: Pos2,
    pub name: String,
    pub role: PatchRole,
    /// The role was chosen by hand, so a name no longer sets it.
    pub role_chosen: bool,
    /// The name field still needs the focus and its text selected.
    focus: bool,
    /// Why the last OK was refused.
    pub problem: Option<String>,
}

impl MurmelApp {
    /// Whether the open mesh is a surface model the patch tools edit.
    pub(crate) fn patch_surface(&self) -> bool {
        self.session
            .mesh
            .as_ref()
            .is_some_and(murmel_engine::patches::editable)
    }

    /// Whether the patch editor is open in the window: the pick mode or
    /// the patch panel. Ctrl + Z then steps back the patch edits.
    pub(crate) fn patch_editing(&self) -> bool {
        (self.patching.is_some() || self.show_patches) && self.patch_surface()
    }

    /// Start the pick mode ("Define patches"), or stop it when it is on.
    /// Starting it opens the patch panel and colours the model by patch,
    /// so each patch named shows in its own colour.
    pub(crate) fn toggle_patching(&mut self) {
        if self.patching.is_some() {
            self.patching = None;
            return;
        }
        // Say why nothing starts, rather than nothing at all.
        if !self.patch_surface() {
            self.notice = Some(self.i18n.tr("menu-needs-surface"));
            return;
        }
        self.measuring = None;
        self.snap_hover = None;
        self.arm_zoom_box(false);
        self.patching = Some(Patching::default());
        self.patch_drag = None;
        self.show_patches = true;
        if self.pick.is_none() {
            self.pick = Some(murmel_engine::patches::PickSettings::from_defaults(
                &self.session.defaults,
            ));
        }
        if self.session.display.color_by != murmel_engine::ColorBy::Patch {
            self.call("display.color_by", json!({"by": "patch"}));
        }
    }

    /// Choose what a click (or a drag) in the pick mode does; the pick
    /// mode starts when it is off.
    pub(crate) fn set_patch_tool(&mut self, t: PatchTool) {
        self.patch_tool = t;
        self.patch_drag = None;
        if let Some(p) = self.patching.as_mut() {
            p.hover = None;
            p.preview = None;
        } else {
            self.toggle_patching();
        }
    }

    /// The status bar's hint in the pick mode.
    pub(crate) fn patch_hint(&self) -> Option<String> {
        let p = self.patching.as_ref()?;
        Some(if p.popup.is_some() {
            self.i18n.tr("patch-hint-popup")
        } else {
            self.i18n
                .tr(&format!("patch-hint-{}", self.patch_tool.key()))
        })
    }

    /// The pointer over the viewport in the pick mode: ask `patch.at` for
    /// the facet under it when it moved, and `patch.preview` for the
    /// plane once it rested there.
    pub(crate) fn patch_hover(&mut self, ctx: &egui::Context, rect: Rect, pos: Option<Pos2>) {
        let rev = self.session.surface_revision;
        let Some(p) = &mut self.patching else { return };
        if p.popup.is_some() {
            return;
        }
        let Some(pos) = pos.filter(|_| !self.patch_tool.drags() && self.patch_drag.is_none())
        else {
            p.hover = None;
            if self.patch_drag.is_none() {
                p.preview = None;
            }
            return;
        };
        let key = format!("{pos:?}|{:?}|{rev}|{rect:?}", self.session.camera);
        if p.hover.as_ref().is_none_or(|h| h.key != key) {
            let e = murmel_tools::call(
                "patch.at",
                json!({"seed": {"ndc": crate::viewport::ndc(pos, rect)}}),
                &mut self.session,
            );
            let facet = e
                .ok()
                .then(|| e.result["facet"].as_u64())
                .flatten()
                .map(|f| f as usize);
            let corners = e.result["corners"]
                .as_array()
                .map(|c| c.iter().filter_map(point).collect())
                .unwrap_or_default();
            let patch = e.result["patch"].as_str().unwrap_or_default().to_string();
            let Some(p) = &mut self.patching else { return };
            let since = match &p.hover {
                Some(h) if h.facet == facet => h.since,
                _ => self.now,
            };
            p.hover = Some(FacetHover {
                key,
                since,
                facet,
                corners,
                patch,
            });
        }
        let Some(p) = &self.patching else { return };
        let Some(h) = &p.hover else { return };
        let Some(facet) = h.facet else { return };
        let since = h.since;
        let (input, _, _) = self.click_pick(facet);
        let key = input.to_string();
        let fresh = p
            .preview
            .as_ref()
            .is_some_and(|v| v.key == key && v.revision == rev);
        if fresh {
            return;
        }
        if self.now - since >= crate::viewport::HOVER_SECONDS {
            let v = self.preview_of(input);
            if let Some(p) = &mut self.patching {
                p.preview = v;
            }
        } else {
            if let Some(p) = &mut self.patching {
                p.preview = None;
            }
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(
                crate::viewport::HOVER_SECONDS,
            ));
        }
    }

    /// The pick of the click tool from `facet`: `patch.preview`'s input
    /// (with its `tool`), and the tool that takes it with its input.
    fn click_pick(&self, facet: usize) -> (Value, &'static str, Value) {
        let pick = self.pick.unwrap_or_default();
        let (name, tool) = self.patch_tool.tools();
        let input = match self.patch_tool {
            PatchTool::Smooth => {
                json!({"seed": {"facet": facet}, "feature_angle_deg": pick.feature_angle_deg})
            }
            PatchTool::Normal => {
                json!({"seed": {"facet": facet}, "max_angle_deg": pick.normal_angle_deg})
            }
            _ => json!({"seed": {"facet": facet}}),
        };
        let mut preview = input.clone();
        preview["tool"] = json!(name);
        (preview, tool, input)
    }

    /// What a pick takes, from `patch.preview` with `input`, with its
    /// triangles and border read from the open mesh.
    fn preview_of(&mut self, input: Value) -> Option<Preview> {
        let key = input.to_string();
        let mut asked = input;
        asked["limit"] = json!(PREVIEW_LIMIT);
        let e = murmel_tools::call("patch.preview", asked, &mut self.session);
        if !e.ok() {
            return None;
        }
        let r = &e.result;
        let facets: Vec<usize> = r["facets"]
            .as_array()?
            .iter()
            .filter_map(|v| v.as_u64().map(|f| f as usize))
            .collect();
        let m = &self.session.mesh.as_ref()?.mesh;
        let (triangles, border) = outline_of(m, &facets);
        Some(Preview {
            key,
            revision: self.session.surface_revision,
            count: r["count"].as_u64().unwrap_or(0) as usize,
            area: r["area"].as_f64().unwrap_or(0.0),
            from: r["from"]
                .as_array()
                .map(|v| {
                    v.iter()
                        .map(|f| {
                            (
                                f["name"].as_str().unwrap_or_default().to_string(),
                                f["facets"].as_u64().unwrap_or(0) as usize,
                            )
                        })
                        .collect()
                })
                .unwrap_or_default(),
            triangles,
            border,
            drawn: None,
        })
    }

    /// A click in the viewport in the pick mode: the facet under it, what
    /// the tool takes from it, and the name popup.
    pub(crate) fn patch_click(&mut self, pos: Pos2, rect: Rect) {
        if self.patch_tool.drags() || self.patching.as_ref().is_none_or(|p| p.popup.is_some()) {
            return;
        }
        let e = murmel_tools::call(
            "patch.at",
            json!({"seed": {"ndc": crate::viewport::ndc(pos, rect)}}),
            &mut self.session,
        );
        let Some(facet) = e
            .ok()
            .then(|| e.result["facet"].as_u64())
            .flatten()
            .map(|f| f as usize)
        else {
            return;
        };
        let (preview, tool, input) = self.click_pick(facet);
        self.open_patch_popup(pos, preview, tool, input);
    }

    /// Show what a pick takes and ask for its name.
    fn open_patch_popup(&mut self, pos: Pos2, preview: Value, tool: &'static str, input: Value) {
        let key = preview.to_string();
        let rev = self.session.surface_revision;
        let have = self
            .patching
            .as_ref()
            .and_then(|p| p.preview.as_ref())
            .is_some_and(|v| v.key == key && v.revision == rev);
        if !have {
            let v = self.preview_of(preview);
            if let Some(p) = &mut self.patching {
                p.preview = v;
            }
        }
        let role = self.last_patch_role;
        let name = self.next_patch_name(role);
        if let Some(p) = &mut self.patching {
            p.popup = Some(NamePopup {
                tool,
                input,
                key,
                at: pos,
                name,
                role,
                role_chosen: false,
                focus: true,
                problem: None,
            });
        }
    }

    /// Whether a primary drag in the viewport is the pick tool's (Box or
    /// Brush in the pick mode, no popup open).
    pub(crate) fn patch_drags(&self) -> bool {
        self.patch_tool.drags() && self.patching.as_ref().is_some_and(|p| p.popup.is_none())
    }

    /// A drag of the Box or the Brush starts at `at`.
    pub(crate) fn patch_drag_start(&mut self, at: Pos2) {
        self.patch_drag = Some(match self.patch_tool {
            PatchTool::Brush => PatchDrag::Brush(vec![at]),
            _ => PatchDrag::Box(at, at),
        });
        if let Some(p) = &mut self.patching {
            p.hover = None;
            p.preview = None;
        }
    }

    /// The drag moved on to `at`.
    pub(crate) fn patch_drag_to(&mut self, at: Pos2, rect: Rect) {
        let at = rect.clamp(at);
        match &mut self.patch_drag {
            Some(PatchDrag::Box(_, b)) => *b = at,
            Some(PatchDrag::Brush(points))
                if points.last().is_none_or(|l| (*l - at).length() >= 2.0) =>
            {
                points.push(at);
            }
            _ => {}
        }
    }

    /// The drag ended: what the box or the stroke takes, and the popup.
    /// A box thinner than a click takes nothing.
    pub(crate) fn patch_drag_end(&mut self, rect: Rect, slop: f64) {
        let Some(d) = self.patch_drag.take() else {
            return;
        };
        let ndc = |p: Pos2| crate::viewport::ndc(p, rect);
        let (end, preview) = match d {
            PatchDrag::Box(a, b) => {
                let r = Rect::from_two_pos(a, b);
                if (r.width() as f64) < slop || (r.height() as f64) < slop {
                    return;
                }
                (b, json!({"from_ndc": ndc(a), "to_ndc": ndc(b)}))
            }
            PatchDrag::Brush(points) => {
                // At most a few hundred points: closer ones add nothing
                // a radius of several pixels does not cover.
                let step = points.len().div_ceil(MAX_STROKE).max(1);
                let mut stroke: Vec<[f64; 2]> =
                    points.iter().step_by(step).map(|p| ndc(*p)).collect();
                let Some(last) = points.last() else { return };
                if step > 1 {
                    stroke.push(ndc(*last));
                }
                let r = self.pick.unwrap_or_default().brush_px;
                (*last, json!({"stroke": stroke, "radius_px": r}))
            }
        };
        let (name, tool) = self.patch_tool.tools();
        let mut asked = preview.clone();
        asked["tool"] = json!(name);
        self.open_patch_popup(end, asked, tool, preview);
    }

    /// The name a new patch of `role` gets by default.
    fn next_patch_name(&self, role: PatchRole) -> String {
        match self.session.patch_table() {
            Some((t, _)) => murmel_engine::patches::next_name(&t.patches, role),
            None => role.name().to_string(),
        }
    }

    /// Drop the name popup: the pick is not taken.
    pub(crate) fn cancel_patch_popup(&mut self) {
        if let Some(p) = &mut self.patching {
            p.popup = None;
        }
    }

    /// The hovered facet's outline and the plane preview, over the
    /// viewport (like the measurements: screenshots leave them out).
    pub(crate) fn patch_overlay(
        &mut self,
        ui: &Ui,
        rect: Rect,
        cam: &Camera,
        dark: bool,
        pointer: Option<Pos2>,
    ) {
        let Some(m) = &self.session.mesh else { return };
        let (origin, radius) = (m.surface.origin, m.surface.radius);
        let aspect = (rect.width() / rect.height().max(1.0)) as f64;
        let project = cam.projector(origin, radius, aspect);
        let to_screen = |p: [f64; 3]| -> Option<Pos2> {
            let [x, y] = project(p)?;
            Some(Pos2::new(
                rect.left() + ((x + 1.0) * 0.5) as f32 * rect.width(),
                rect.top() + ((1.0 - y) * 0.5) as f32 * rect.height(),
            ))
        };
        let palette = self.session.tokens.palette(dark).clone();
        let accent = color(palette.accent);
        let halo = color(palette.bg_app).gamma_multiply(0.8);
        let selection = color(self.session.tokens.mesh.selection);
        let text = color(palette.text_primary);
        let bg = color(palette.bg_panel).gamma_multiply(0.92);
        let key = format!("{cam:?}|{rect:?}");
        let painter = ui.painter_at(rect);
        // The box or the stroke being dragged, and the brush under the
        // pointer.
        let brush = self.pick.unwrap_or_default().brush_px as f32;
        match &self.patch_drag {
            Some(PatchDrag::Box(a, b)) => {
                let r = Rect::from_two_pos(*a, *b);
                painter.rect_filled(r, 0.0, accent.gamma_multiply(0.12));
                painter.rect_stroke(r, 0.0, Stroke::new(1.5, accent), egui::StrokeKind::Middle);
            }
            Some(PatchDrag::Brush(points)) => {
                let trail = accent.gamma_multiply(0.3);
                if points.len() > 1 {
                    painter.add(egui::Shape::line(
                        points.clone(),
                        Stroke::new(2.0 * brush, trail),
                    ));
                }
                for p in points.iter().take(1).chain(points.last()) {
                    painter.circle_filled(*p, brush, trail);
                }
            }
            None => {}
        }
        if self.patch_tool == PatchTool::Brush
            && let Some(at) = pointer
            && self.patching.as_ref().is_some_and(|p| p.popup.is_none())
        {
            painter.circle_stroke(at, brush, Stroke::new(1.5, accent));
        }
        let Some(p) = &mut self.patching else { return };
        let picked = p.popup.is_some();
        if let Some(v) = &mut p.preview {
            let fill = accent.gamma_multiply(if picked { 0.45 } else { 0.25 });
            let key = format!("{key}|{picked}");
            if v.drawn.as_ref().is_none_or(|(k, _)| *k != key) {
                let mut mesh = egui::Mesh::default();
                for t in &v.triangles {
                    let [Some(a), Some(b), Some(c)] = t.map(to_screen) else {
                        continue;
                    };
                    let i = mesh.vertices.len() as u32;
                    for q in [a, b, c] {
                        mesh.colored_vertex(q, fill);
                    }
                    mesh.add_triangle(i, i + 1, i + 2);
                }
                v.drawn = Some((key, mesh));
            }
            if let Some((_, mesh)) = &v.drawn {
                painter.add(egui::Shape::mesh(mesh.clone()));
            }
            let width = if picked { 2.0 } else { 1.5 };
            for [a, b] in &v.border {
                if let (Some(a), Some(b)) = (to_screen(*a), to_screen(*b)) {
                    painter.line_segment([a, b], Stroke::new(width, accent));
                }
            }
        }
        if picked {
            return;
        }
        if let Some(h) = &p.hover {
            let pts: Option<Vec<Pos2>> = h.corners.iter().map(|c| to_screen(*c)).collect();
            if let Some(mut pts) = pts.filter(|p| p.len() >= 3) {
                let n = pts.len() as f32;
                let mid = pts.iter().fold(egui::Vec2::ZERO, |a, p| a + p.to_vec2()) / n;
                pts.push(pts[0]);
                painter.add(egui::Shape::line(pts.clone(), Stroke::new(4.0, halo)));
                painter.add(egui::Shape::line(pts, Stroke::new(2.0, selection)));
                // The patch the facet is in now.
                let at = mid.to_pos2() + egui::vec2(14.0, -14.0);
                let font = egui::FontId::proportional(12.0);
                let galley = painter.layout_no_wrap(h.patch.clone(), font, text);
                let r = Rect::from_min_size(at, galley.size()).expand(3.0);
                painter.rect_filled(r, 3.0, bg);
                painter.galley(at, galley, text);
            }
        }
    }

    /// The name popup: name, role, what the pick takes, OK and Cancel.
    pub(crate) fn name_popup(&mut self, ctx: &egui::Context) {
        let Some(mut popup) = self.patching.as_mut().and_then(|p| p.popup.take()) else {
            return;
        };
        let (count_now, area, from) = self
            .patching
            .as_ref()
            .and_then(|p| p.preview.as_ref())
            .filter(|v| v.key == popup.key)
            .map_or((0, 0.0, Vec::new()), |v| (v.count, v.area, v.from.clone()));
        let enter = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
        let screen = ctx.content_rect();
        let at = Pos2::new(
            (popup.at.x + 16.0)
                .min(screen.right() - 300.0)
                .max(screen.left()),
            (popup.at.y + 16.0)
                .min(screen.bottom() - 220.0)
                .max(screen.top()),
        );
        let mut accept = enter;
        let mut cancel = false;
        let title = self.i18n.tr("patch-popup-title");
        egui::Area::new(egui::Id::unique("patch-name-popup"))
            .order(egui::Order::Foreground)
            .fixed_pos(at)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_width(280.0);
                    let head = ui.label(RichText::new(&title).strong());
                    head.widget_info(|| WidgetInfo::labeled(Role::Label, true, title.clone()));
                    ui.label(self.i18n.tr_args(
                        "patch-popup-found",
                        &[
                            ("count", count(count_now).into()),
                            ("area", number(area).into()),
                        ],
                    ));
                    if !from.is_empty() {
                        let list = from
                            .iter()
                            .map(|(n, k)| format!("{n} ({})", count(*k)))
                            .collect::<Vec<_>>()
                            .join(", ");
                        ui.label(
                            RichText::new(
                                self.i18n
                                    .tr_args("patch-popup-from", &[("patches", list.into())]),
                            )
                            .small(),
                        );
                    }
                    ui.add_space(4.0);
                    let name_label = self.i18n.tr("patch-popup-name");
                    ui.label(&name_label);
                    let edit = egui::TextEdit::singleline(&mut popup.name)
                        .desired_width(f32::INFINITY)
                        .show(ui);
                    let r = edit.response;
                    crate::focus::set_name(ui, r.id, &name_label);
                    if std::mem::take(&mut popup.focus) {
                        r.request_focus();
                        let mut state = edit.state;
                        state
                            .cursor
                            .set_char_range(Some(egui::text::CCursorRange::two(
                                egui::text::CCursor::new(0),
                                egui::text::CCursor::new(popup.name.chars().count()),
                            )));
                        state.store(ui.ctx(), r.id);
                    }
                    if r.changed() {
                        popup.problem = None;
                        let guess = PatchRole::guess(&popup.name);
                        if !popup.role_chosen && guess != PatchRole::Unspecified {
                            popup.role = guess;
                        }
                    }
                    let valid = murmel_engine::patches::check_name(&popup.name);
                    let role_label = self.i18n.tr("patch-popup-role");
                    let before = popup.role;
                    ui.label(&role_label);
                    let combo = egui::ComboBox::from_id_salt("patch-popup-role")
                        .width(ui.available_width())
                        .selected_text(self.i18n.tr(&format!("role-{}", popup.role.name())))
                        .show_ui(ui, |ui| {
                            for r in PatchRole::ALL {
                                ui.selectable_value(
                                    &mut popup.role,
                                    r,
                                    self.i18n.tr(&format!("role-{}", r.name())),
                                );
                            }
                        });
                    crate::focus::set_name(ui, combo.response.id, &role_label);
                    if popup.role != before {
                        popup.role_chosen = true;
                    }
                    if let Err(e) = &valid {
                        ui.label(
                            RichText::new(self.i18n.tr("patch-popup-bad-name"))
                                .small()
                                .color(color(self.palette(ui.ctx()).status_error)),
                        )
                        .on_hover_text(&e.message);
                    }
                    if let Some(why) = &popup.problem {
                        ui.label(
                            RichText::new(why)
                                .small()
                                .color(color(self.palette(ui.ctx()).status_error)),
                        );
                    }
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        let ok = ui.add_enabled(
                            valid.is_ok(),
                            egui::Button::new(self.i18n.tr("patch-popup-ok"))
                                .shortcut_text(crate::commands::key_text("Enter")),
                        );
                        if ok.clicked() {
                            accept = true;
                        }
                        let c = ui.add(
                            egui::Button::new(self.i18n.tr("patch-popup-cancel"))
                                .shortcut_text(crate::commands::key_text("Escape")),
                        );
                        if c.clicked() {
                            cancel = true;
                        }
                    });
                });
            });
        if cancel {
            return;
        }
        if accept && murmel_engine::patches::check_name(&popup.name).is_ok() {
            let mut input = popup.input.clone();
            input["name"] = json!(popup.name);
            input["role"] = json!(popup.role.name());
            let e = self.call_envelope(popup.tool, input);
            if e.ok() {
                self.last_patch_role = popup.role;
                if let Some(p) = &mut self.patching {
                    p.preview = None;
                    p.hover = None;
                }
                return;
            }
            popup.problem = e.diagnostics.first().map(|d| d.message.clone());
        }
        if let Some(p) = &mut self.patching {
            p.popup = Some(popup);
        }
    }

    /// The patches as `patch.list` gives them, read again when the
    /// surface or the patch history changed.
    fn patch_rows(&mut self) -> Option<Value> {
        let key = (
            self.session.surface_revision,
            self.session
                .patches
                .as_ref()
                .map_or(0, |e| e.undo_steps().len()),
            self.session.mesh.as_ref().map(|m| m.path.clone()),
        );
        if let Some((k, v)) = &self.patch_list
            && *k == key
        {
            return Some(v.clone());
        }
        let e = murmel_tools::call("patch.list", json!({}), &mut self.session);
        let v = e.ok().then_some(e.result)?;
        self.patch_list = Some((key, v.clone()));
        Some(v)
    }

    /// The patch panel: the pick mode's switch, a row per patch, and the
    /// buttons for the rest, undo and the files.
    /// The viewport's context menu in the pick mode: the pick tools, the
    /// patch panel and Stop picking.
    pub(crate) fn patch_tool_menu(&mut self, ui: &mut Ui) {
        let mut chosen = None;
        for t in PatchTool::ALL {
            let on = self.patch_tool == t;
            let label = self.i18n.tr(&format!("patch-tool-{}", t.key()));
            let b = ui.add(egui::Button::new(&label).selected(on));
            b.widget_info(|| WidgetInfo::selected(Role::Button, true, on, label.clone()));
            if b.clicked() {
                chosen = Some(t);
                ui.close();
            }
        }
        if let Some(t) = chosen {
            self.set_patch_tool(t);
        }
        ui.separator();
        if !self.show_patches && ui.button(self.i18n.tr("cmd-patch-panel")).clicked() {
            self.show_patches = true;
            ui.close();
        }
        let stop = egui::Button::new(self.i18n.tr("patch-menu-stop")).shortcut_text("Esc");
        if ui.add(stop).clicked() {
            self.patching = None;
            self.patch_drag = None;
            ui.close();
        }
    }

    /// The pick tools: one button each, then the setting of the chosen
    /// one (right-click keeps it as the default) and what it does.
    fn patch_tools(&mut self, ui: &mut Ui, secondary: Color32) {
        let mut chosen = None;
        ui.horizontal_wrapped(|ui| {
            for t in PatchTool::ALL {
                let on = self.patch_tool == t && self.patching.is_some();
                let label = self.i18n.tr(&format!("patch-tool-{}", t.key()));
                let id = format!("window.patch_tool:{}", t.key());
                let b = ui.selectable_label(on, &label);
                let line = self.i18n.tr(&format!("patch-hint-{}", t.key()));
                let b = self.tip_as(b, &id, None, Some(line));
                b.widget_info(|| WidgetInfo::selected(Role::Button, true, on, label.clone()));
                if b.clicked() {
                    chosen = Some(t);
                }
            }
        });
        if let Some(t) = chosen {
            self.set_patch_tool(t);
        }
        let mut pick = self
            .pick
            .unwrap_or_else(|| PickSettings::from_defaults(&self.session.defaults));
        let setting: Option<(&'static str, &mut f64, std::ops::RangeInclusive<f64>, &str)> =
            match self.patch_tool {
                PatchTool::Smooth => Some((
                    "feature_angle_deg",
                    &mut pick.feature_angle_deg,
                    1.0..=90.0,
                    "°",
                )),
                PatchTool::Normal => Some((
                    "normal_angle_deg",
                    &mut pick.normal_angle_deg,
                    1.0..=90.0,
                    "°",
                )),
                PatchTool::Brush => Some(("brush_px", &mut pick.brush_px, 2.0..=100.0, " px")),
                PatchTool::Flat | PatchTool::Box => None,
            };
        let mut save = None;
        if let Some((key, value, range, suffix)) = setting {
            let label = self.i18n.tr(&format!("patch-setting-{key}"));
            ui.horizontal(|ui| {
                ui.label(RichText::new(&label).small());
                let r = ui.add(
                    egui::Slider::new(value, range)
                        .suffix(suffix)
                        .max_decimals(0),
                );
                r.widget_info(|| WidgetInfo::labeled(Role::Slider, true, &label));
                let v = *value;
                r.context_menu(|ui| {
                    save = self.kind_default_entries(
                        ui,
                        Kind::Patches,
                        key,
                        json!({"kind": Kind::Patches.key(), "values": {key: v}}),
                    );
                });
            });
        }
        if self.pick != Some(pick) {
            self.pick = Some(pick);
            if let Some(p) = self.patching.as_mut() {
                p.preview = None;
            }
        }
        if let Some((tool, input)) = save {
            self.call(tool, input);
        }
        ui.label(
            RichText::new(
                self.i18n
                    .tr(&format!("patch-hint-{}", self.patch_tool.key())),
            )
            .small()
            .color(secondary),
        );
    }

    pub(crate) fn patch_panel(&mut self, ui: &mut Ui) {
        let p = self.palette(ui.ctx()).clone();
        let secondary = color(p.text_secondary);
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(self.i18n.tr("patch-panel-title").to_uppercase())
                    .small()
                    .color(secondary),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let b = ui.small_button(self.i18n.tr("patch-panel-close"));
                if b.clicked() {
                    self.show_patches = false;
                    self.patching = None;
                }
            });
        });
        if !self.patch_surface() {
            ui.label(
                RichText::new(self.i18n.tr("patch-panel-no-surface"))
                    .small()
                    .color(secondary),
            );
            return;
        }
        let on = self.patching.is_some();
        let label = self.i18n.tr("cmd-define-patches");
        let b = ui.add(
            egui::Button::new(&label)
                .selected(on)
                .shortcut_text(self.key_of("window.define_patches")),
        );
        let b = self.tip(b, "window.define_patches");
        b.widget_info(|| WidgetInfo::selected(Role::Button, true, on, label.clone()));
        if b.clicked() {
            self.toggle_patching();
        }
        self.patch_tools(ui, secondary);
        ui.add_space(4.0);
        let Some(list) = self.patch_rows() else {
            return;
        };
        let total = list["facets"].as_u64().unwrap_or(0) as usize;
        let without = list["without_role"].as_u64().unwrap_or(0) as usize;
        ui.label(
            RichText::new(self.i18n.tr_args(
                "patch-panel-summary",
                &[
                    ("facets", count(total).into()),
                    ("without", count(without).into()),
                ],
            ))
            .small()
            .color(secondary),
        );
        ui.separator();
        let rows: Vec<Value> = list["patches"].as_array().cloned().unwrap_or_default();
        let mut action: Option<(&'static str, Value)> = None;
        egui::ScrollArea::vertical()
            .max_height((ui.available_height() - 150.0).max(80.0))
            .auto_shrink([false, true])
            .show(ui, |ui| {
                for r in &rows {
                    if let Some(a) = self.patch_row(ui, r, &p) {
                        action = Some(a);
                    }
                }
            });
        ui.separator();
        let undo = self
            .session
            .patches
            .as_ref()
            .map_or(0, |e| e.undo_steps().len());
        for (cmd, enabled) in [
            ("patch.rest:walls", without > 0),
            ("patch.undo", undo > 0),
            ("patch.clear:all", true),
        ] {
            let label = self
                .commands
                .iter()
                .find(|c| c.id == cmd)
                .map_or(String::new(), |c| self.i18n.tr(&c.label_key));
            let b = ui.add_enabled(
                enabled,
                egui::Button::new(&label).shortcut_text(self.key_of(cmd)),
            );
            let b = self.tip(b, cmd);
            if b.clicked()
                && let Some(c) = self.commands.iter().find(|c| c.id == cmd).cloned()
            {
                let ctx = ui.ctx().clone();
                self.run_command(&ctx, &c);
            }
        }
        ui.horizontal_wrapped(|ui| {
            for (cmd, key) in [
                ("window.patch_load", "cmd-patch-load"),
                ("window.patch_save", "cmd-patch-save"),
                ("window.patch_export_stl", "cmd-patch-export-stl"),
            ] {
                let b = ui.button(self.i18n.tr(key));
                if self.tip(b, cmd).clicked()
                    && let Some(c) = self.commands.iter().find(|c| c.id == cmd).cloned()
                {
                    let ctx = ui.ctx().clone();
                    self.run_command(&ctx, &c);
                }
            }
        });
        match action {
            Some(("window.color", input)) => {
                let field = |k: &str| input[k].as_str().unwrap_or_default().to_string();
                self.open_color_edit(&field("item"), &field("label"));
            }
            Some((id, input)) => {
                self.call(id, input);
            }
            None => {}
        }
    }

    /// One row of the patch panel: colour, name (click selects, Shift adds,
    /// double-click renames), role, facets and area, and its menu.
    fn patch_row(
        &mut self,
        ui: &mut Ui,
        r: &Value,
        p: &murmel_engine::theme::Palette,
    ) -> Option<(&'static str, Value)> {
        let name = r["name"].as_str()?.to_string();
        let role = PatchRole::parse(r["role"].as_str().unwrap_or_default());
        let facets = r["facets"].as_u64().unwrap_or(0) as usize;
        let area = r["area"].as_f64().unwrap_or(0.0);
        let planar = r["planar"].as_bool().unwrap_or(false);
        let m = self.session.mesh.as_ref()?;
        let item = Item::parse(&format!("patch:{name}"), &m.mesh)?;
        let swatch = self
            .session
            .display
            .item_color(&m.mesh, &self.session.tokens, item);
        let selected = self.session.display.is_selected(item);
        let id = format!("patch:{name}");
        let mut action = None;
        let shift = ui.input(|i| i.modifiers.shift);
        ui.horizontal(|ui| {
            if let Some(c) = swatch {
                let (rect, resp) = ui.allocate_exact_size(egui::vec2(12.0, 12.0), Sense::click());
                ui.painter().rect_filled(rect, 2.0, color(c));
                let tip = self
                    .i18n
                    .tr_args("patch-row-color", &[("name", name.clone().into())]);
                resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, tip.clone()));
                if resp.on_hover_text(&tip).clicked() {
                    action = Some(("window.color", json!({"item": id, "label": name})));
                }
            }
            let editing = self.patch_rename.as_ref().is_some_and(|(n, _)| *n == name);
            if editing {
                let mut done = None;
                if let Some((_, text)) = &mut self.patch_rename {
                    let r = ui.add(egui::TextEdit::singleline(text).desired_width(110.0));
                    crate::focus::set_name(
                        ui,
                        r.id,
                        &self
                            .i18n
                            .tr_args("patch-row-rename", &[("name", name.clone().into())]),
                    );
                    if !r.has_focus() && !r.lost_focus() {
                        r.request_focus();
                    }
                    if r.lost_focus() {
                        let enter = ui.input(|i| i.key_pressed(Key::Enter));
                        done = Some(enter.then(|| text.trim().to_string()));
                    }
                }
                if let Some(to) = done {
                    self.patch_rename = None;
                    if let Some(to) = to.filter(|t| !t.is_empty() && *t != name) {
                        action = Some(("patch.rename", json!({"from": name, "to": to})));
                    }
                }
            } else {
                let row = self.i18n.tr_args(
                    "patch-row",
                    &[
                        ("name", name.clone().into()),
                        (
                            "role",
                            self.i18n.tr(&format!("role-{}", role.name())).into(),
                        ),
                        ("count", count(facets).into()),
                    ],
                );
                let l = ui.selectable_label(selected, &name);
                l.widget_info(|| WidgetInfo::selected(Role::Button, true, selected, row.clone()));
                let l = l.on_hover_text(
                    self.i18n.tr_args(
                        "patch-row-tip",
                        &[
                            ("area", number(area).into()),
                            (
                                "shape",
                                self.i18n
                                    .tr(if planar {
                                        "patch-row-planar"
                                    } else {
                                        "patch-row-curved"
                                    })
                                    .into(),
                            ),
                        ],
                    ),
                );
                if l.double_clicked() {
                    self.patch_rename = Some((name.clone(), name.clone()));
                } else if l.clicked() {
                    action = Some(("select.item", json!({"item": id, "add": shift})));
                }
                l.context_menu(|ui| {
                    if ui.button(self.i18n.tr("patch-menu-rename")).clicked() {
                        self.patch_rename = Some((name.clone(), name.clone()));
                        ui.close();
                    }
                    let others: Vec<String> = self.selected_patches();
                    let merge = others.iter().any(|o| *o != name);
                    if ui
                        .add_enabled(
                            merge,
                            egui::Button::new(self.i18n.tr("patch-menu-merge-here")),
                        )
                        .clicked()
                    {
                        let mut names = vec![name.clone()];
                        names.extend(others.into_iter().filter(|o| *o != name));
                        action = Some(("patch.merge", json!({"patches": names, "name": name})));
                        ui.close();
                    }
                    if ui.button(self.i18n.tr("patch-menu-clear")).clicked() {
                        action = Some(("patch.clear", json!({ "name": name })));
                        ui.close();
                    }
                    ui.separator();
                    if ui.button(self.i18n.tr("tree-fit")).clicked() {
                        action = Some(("view.fit", json!({ "item": id })));
                        ui.close();
                    }
                    if ui.button(self.i18n.tr("tree-isolate")).clicked() {
                        action = Some((
                            "display.visibility",
                            json!({"action": "isolate", "items": [id]}),
                        ));
                        ui.close();
                    }
                });
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(count(facets))
                        .monospace()
                        .color(color(p.text_secondary)),
                );
                let mut chosen = role;
                let label = self
                    .i18n
                    .tr_args("patch-row-role", &[("name", name.clone().into())]);
                let c = egui::ComboBox::from_id_salt(("patch-role", &name))
                    .width(96.0)
                    .selected_text(self.i18n.tr(&format!("role-{}", role.name())))
                    .show_ui(ui, |ui| {
                        for r in PatchRole::ALL {
                            ui.selectable_value(
                                &mut chosen,
                                r,
                                self.i18n.tr(&format!("role-{}", r.name())),
                            );
                        }
                    });
                crate::focus::set_name(ui, c.response.id, &label);
                if chosen != role {
                    action = Some((
                        "patch.set_role",
                        json!({"name": name, "role": chosen.name()}),
                    ));
                }
            });
        });
        action
    }

    /// The names of the patches selected (in the tree, the panel or the
    /// viewport).
    pub(crate) fn selected_patches(&self) -> Vec<String> {
        let Some(m) = &self.session.mesh else {
            return Vec::new();
        };
        self.session
            .display
            .selection
            .iter()
            .filter_map(|i| match i {
                Item::Patch(p) => m.mesh.patches.get(*p as usize).map(|p| p.name.clone()),
                _ => None,
            })
            .collect()
    }

    /// Boundaries ▸ Load patches…: a KoflCraft patch map or a surface file
    /// of the open STL (`patch.load`).
    pub(crate) fn patch_load_dialog(&mut self) {
        if !self.patch_surface() {
            return;
        }
        let picked = self
            .patch_file_dialog(self.i18n.tr("patch-load-title"))
            .add_filter(
                self.i18n.tr("patch-filter-load"),
                &["json", "vtkhdf", "hdf"],
            )
            .pick_file();
        if let Some(path) = picked {
            self.call("patch.load", json!({ "path": path }));
        }
    }

    /// Boundaries ▸ Save surface…: the surface file with its patches
    /// (`patch.save`), beside the STL by default.
    pub(crate) fn patch_save_dialog(&mut self) {
        if !self.patch_surface() {
            return;
        }
        let picked = self
            .patch_file_dialog(self.i18n.tr("patch-save-title"))
            .add_filter(self.i18n.tr("patch-filter-surface"), &["vtkhdf"])
            .set_file_name(self.patch_file_name("vtkhdf"))
            .save_file();
        if let Some(path) = picked {
            let path = with_extension(path, "vtkhdf");
            if let Some(r) = self.call("patch.save", json!({ "path": path })) {
                self.notice_written(&r);
            }
        }
    }

    /// Boundaries ▸ Export STL with named solids…: the STL and the
    /// KoflCraft patch map beside it (`patch.export_stl`).
    pub(crate) fn patch_export_dialog(&mut self) {
        if !self.patch_surface() {
            return;
        }
        let stem = self.patch_file_name("stl").replace(".stl", "_named.stl");
        let picked = self
            .patch_file_dialog(self.i18n.tr("patch-export-title"))
            .add_filter(self.i18n.tr("import-filter-stl"), &["stl"])
            .set_file_name(stem)
            .save_file();
        if let Some(path) = picked {
            let path = with_extension(path, "stl");
            if let Some(r) = self.call("patch.export_stl", json!({ "path": path })) {
                self.notice_written(&r);
            }
        }
    }

    fn patch_file_dialog(&self, title: String) -> rfd::FileDialog {
        let d = rfd::FileDialog::new().set_title(title);
        match self.session.mesh.as_ref().and_then(|m| m.path.parent()) {
            Some(dir) => d.set_directory(dir),
            None => d,
        }
    }

    /// The open model's file name with another extension.
    fn patch_file_name(&self, ext: &str) -> String {
        self.session
            .mesh
            .as_ref()
            .and_then(|m| m.path.file_stem())
            .map_or(format!("surface.{ext}"), |s| {
                format!("{}.{ext}", s.to_string_lossy())
            })
    }

    /// "Wrote <files>" in the status bar after a save or an export.
    fn notice_written(&mut self, r: &Value) {
        let files: Vec<String> = ["path", "map_path"]
            .iter()
            .filter_map(|k| r[*k].as_str())
            .filter_map(|p| {
                std::path::Path::new(p)
                    .file_name()
                    .map(|f| f.to_string_lossy().into_owned())
            })
            .collect();
        if !files.is_empty() {
            let text = self
                .i18n
                .tr_args("patch-written", &[("files", files.join(", ").into())]);
            self.notice = Some(text);
            self.notice_since = None;
        }
    }
}

/// A path ending in `ext` (a save dialog may leave it off).
fn with_extension(path: std::path::PathBuf, ext: &str) -> std::path::PathBuf {
    if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(ext))
    {
        path
    } else {
        let mut s = path.into_os_string();
        s.push(format!(".{ext}"));
        s.into()
    }
}

fn point(v: &Value) -> Option<[f64; 3]> {
    let a = v.as_array()?;
    Some([
        a.first()?.as_f64()?,
        a.get(1)?.as_f64()?,
        a.get(2)?.as_f64()?,
    ])
}

/// The triangles of `facets` (each polygon as a fan) and their border:
/// the edges only one of them has.
pub(crate) fn outline_of(m: &murmel_mesh::Mesh, facets: &[usize]) -> (Vec<Triangle>, Vec<Segment>) {
    let mut triangles = Vec::new();
    let mut edges: HashMap<(u32, u32), u32> = HashMap::new();
    for &f in facets {
        if f >= m.boundary.len() {
            continue;
        }
        let nodes = m.boundary.get(f);
        let pt = |k: u32| m.points[k as usize];
        for i in 1..nodes.len().saturating_sub(1) {
            triangles.push([pt(nodes[0]), pt(nodes[i]), pt(nodes[i + 1])]);
        }
        for i in 0..nodes.len() {
            let (a, b) = (nodes[i], nodes[(i + 1) % nodes.len()]);
            *edges.entry((a.min(b), a.max(b))).or_default() += 1;
        }
    }
    let mut border: Vec<Segment> = edges
        .into_iter()
        .filter(|(_, n)| *n == 1)
        .map(|((a, b), _)| [m.points[a as usize], m.points[b as usize]])
        .collect();
    border.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    (triangles, border)
}

#[cfg(test)]
mod tests {
    use murmel_mesh::{Mesh, Polygons};

    /// Invariant: the preview's border is the edges only one facet of the
    /// pick has, each polygon is drawn as a fan of triangles. Breaks if
    /// inner edges are drawn as the border (two facets of a square) or a
    /// quad loses a triangle.
    #[test]
    #[allow(clippy::field_reassign_with_default)]
    fn a_pick_is_drawn_as_its_triangles_and_border() {
        let mut m = Mesh::default();
        m.points = vec![
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
            [2.0, 0.0, 0.0],
            [2.0, 1.0, 0.0],
        ];
        let mut b = Polygons::new();
        b.push([0, 1, 2]);
        b.push([0, 2, 3]);
        b.push([1, 4, 5, 2]);
        m.boundary = b;
        let (t, e) = super::outline_of(&m, &[0, 1]);
        assert_eq!(t.len(), 2);
        assert_eq!(e.len(), 4, "the square's four sides, not its diagonal");
        let (t, e) = super::outline_of(&m, &[0, 1, 2]);
        assert_eq!(t.len(), 4, "the quad as two triangles");
        assert_eq!(e.len(), 6, "the 2 x 1 rectangle's six sides");
    }
}
