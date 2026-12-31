//! Flight paths of your own in the window (docs/streamline-ride.md): the
//! Flight path window (Alt + F) and what it adds to the viewport while it
//! is open. A click adds a point at the end: on what is under the pointer,
//! off the walls, or over empty space in the plane square to the view
//! through the point before. A click on the line adds one there; a dot is
//! dragged in the plane through it square to the view; its menu removes
//! it. The table takes typed coordinates, so everything works from the
//! keyboard too. Everything calls the `route.*` tools; a drag is one undo
//! step, as with the seeds' handles.
//!
//! A ready-made shape ([`murmel_engine::route_shape`]) shows two handles
//! instead of its points, and its values instead of the table; both call
//! `route.shape`.
//!
//! The line is painted by egui over the picture, with the places where it
//! goes through a wall in the warning colour, so that a path inside solid
//! walls can be seen and grabbed; screenshots leave it out, and so does a
//! ride.

use egui::{
    CursorIcon, FontId, Pos2, Rect, RichText, Role, Sense, Stroke, Ui, WidgetInfo, pos2, vec2,
};
use murmel_engine::Camera;
use murmel_engine::defaults::Kind;
use murmel_engine::ride::Track;
use murmel_engine::route::{Look, MAX_HEIGHT, MAX_ROUTES, Route, Shape, length};
use murmel_engine::route_shape::{MAX_TURNS, MIN_TURNS, openings};
use serde_json::{Value, json};

use crate::app::MurmelApp;
use crate::extracts::spin;
use crate::field::pick;
use crate::panels::number;
use crate::route_file::Loaded;
use crate::route_record::{Recorded, Recorder};
use crate::stream_handle::view_plane_hit;
use crate::style::color;

/// How near the pointer must come to a point and to the line.
const HIT: f32 = 10.0;
const REACH: f32 = 7.0;
const DOT: f32 = 5.0;
const HALO: f32 = 1.6;
/// More points than this carry no numbers in the view.
const NUMBERED: usize = 60;
/// How many rows of the table show at once.
const ROWS: f32 = 9.0;

type Call = (&'static str, Value);

/// A drag of a point under way.
#[derive(Clone, Copy, Debug)]
struct Drag {
    point: usize,
    /// Where it was, and where the pointer met the plane through it.
    start: [f64; 3],
    grab: [f64; 3],
}

/// The curve of a path as it was when it was worked out.
struct Drawn {
    of: Route,
    line: Vec<[f64; 3]>,
    /// The point of yours each piece follows, from 0.
    follows: Vec<u32>,
    /// How far along each point of the line is, as a share.
    along: Vec<f64>,
}

/// The flight paths' state in the window.
#[derive(Default)]
pub(crate) struct RouteView {
    pub(crate) open: bool,
    /// The path the window shows, from 0.
    pub(crate) which: usize,
    /// The point clicked last, from 0.
    chosen: Option<usize>,
    drag: Option<Drag>,
    /// The point the viewport's menu was opened on.
    menu: Option<usize>,
    /// Step back until all of the path is in view: a new circle or spiral
    /// goes round the model, mostly out of sight.
    pub(crate) step_back: bool,
    /// The name being typed.
    name: Option<String>,
    /// The file the path shown came from, until its points change.
    pub(crate) loaded: Option<Loaded>,
    /// The flight being recorded, and the last one recorded.
    pub(crate) recorder: Option<Recorder>,
    pub(crate) recorded: Option<Recorded>,
    drawn: Vec<Option<Drawn>>,
    /// Where the points and the line of the path shown were drawn.
    pub(crate) spots: Vec<(usize, Pos2)>,
    line: Vec<Option<Pos2>>,
}

impl Drawn {
    fn new(r: &Route) -> Drawn {
        let (line, follows) = r.curve();
        let whole = length(&line).max(f64::MIN_POSITIVE);
        let mut along = Vec::with_capacity(line.len());
        let mut s = 0.0;
        for (i, p) in line.iter().enumerate() {
            if i > 0 {
                s += length(&[line[i - 1], *p]);
            }
            along.push(s / whole);
        }
        Drawn {
            of: r.clone(),
            line,
            follows,
            along,
        }
    }
}

/// The nearest place of the segment `a`–`b` to `p` on screen: how far off
/// it is, and how far along the segment.
fn nearest(a: Pos2, b: Pos2, p: Pos2) -> (f32, f32) {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_sq().max(1e-6)).clamp(0.0, 1.0);
    ((a + ab * t).distance(p), t)
}

/// `shape` as `route.shape` takes it.
fn shape_input(shape: &Shape) -> Value {
    let mut v = serde_json::to_value(shape).unwrap_or_default()[shape.key()].take();
    if let Some(o) = v.as_object_mut() {
        o.insert("shape".into(), json!(shape.key()));
    }
    v
}

/// Whether `input` asks `route.shape` for a shape that was not there.
pub(crate) fn new_shape(input: &Value) -> bool {
    let also = |k: &str| matches!(k, "shape" | "route" | "new");
    let own = input.as_object();
    own.is_some_and(|o| {
        o.contains_key("shape")
            && o.keys()
                .all(|k| also(k) || (k == "axis" && o["shape"] == "line"))
    })
}

/// The axes by name, as `route.shape` takes them.
const AXES: [(&str, [f64; 3]); 6] = [
    ("x", [1.0, 0.0, 0.0]),
    ("y", [0.0, 1.0, 0.0]),
    ("z", [0.0, 0.0, 1.0]),
    ("-x", [-1.0, 0.0, 0.0]),
    ("-y", [0.0, -1.0, 0.0]),
    ("-z", [0.0, 0.0, -1.0]),
];

impl MurmelApp {
    /// The path the window shows, from 0.
    pub(crate) fn route_shown(&self) -> Option<usize> {
        let n = self.session.display.routes.len();
        n.checked_sub(1).map(|last| self.route.which.min(last))
    }

    /// Whether clicks in the view set points now.
    pub(crate) fn routing(&self) -> bool {
        self.route.open
            && self.route.recorder.is_none()
            && self.session.riding.is_none()
            && self.flat().is_none()
    }

    pub(crate) fn toggle_route(&mut self) {
        self.route.open = !self.route.open;
        if self.route.open {
            self.open_route();
        }
    }

    /// Show the window; other tools that take the clicks stop.
    pub(crate) fn open_route(&mut self) {
        self.route.open = true;
        self.stop_flow_pick();
        self.measuring = None;
        self.snap_hover = None;
        self.patching = None;
        if let Some(Track::Route { route, .. }) =
            self.session.display.ride.as_ref().map(|r| &r.track)
        {
            self.route.which = *route as usize - 1;
        }
    }

    /// `input` of a `route.*` tool for the path the window shows.
    pub(crate) fn of_route(&self, mut input: Value) -> Value {
        if let (Some(k), Some(o)) = (self.route_shown(), input.as_object_mut())
            && !o.contains_key("new")
        {
            // A new shape does not take the place of points set by hand.
            let r = &self.session.display.routes[k];
            if o.contains_key("shape") && r.shape.is_none() && !r.points.is_empty() {
                o.insert("new".into(), json!(true));
            }
        }
        if let (Some(k), Some(o)) = (self.route_shown(), input.as_object_mut())
            && !o.contains_key("new")
            && !o.contains_key("all")
        {
            o.insert("route".into(), json!(k + 1));
        }
        input
    }

    /// The window follows the path a tool made or changed.
    pub(crate) fn route_called(&mut self, id: &str, result: &Value) {
        if !matches!(
            id,
            "route.set" | "route.point" | "route.shape" | "route.load" | "route.record"
        ) {
            return;
        }
        if let Some(n) = result["route"]["route"].as_u64() {
            let k = n as usize - 1;
            if k != self.route.which {
                self.route.name = None;
                self.route.chosen = None;
            }
            self.route.which = k;
            if id == "route.load" {
                self.route.loaded = Loaded::of(k, result);
            }
        }
    }

    pub(crate) fn route_name(&self, k: usize) -> String {
        let named = self.session.display.routes.get(k);
        named.and_then(|r| r.name.clone()).unwrap_or_else(|| {
            self.i18n
                .tr_args("route-n", &[("n", ((k + 1) as i64).into())])
        })
    }

    /// The status bar's hint while the window is open.
    pub(crate) fn route_hint(&self) -> Option<String> {
        self.routing().then(|| {
            if self.route_shape().is_some() {
                return self.i18n.tr("route-hint-shape");
            }
            self.i18n.tr_args(
                "route-hint",
                &[("eye", self.key_or_none("route.point:eye").into())],
            )
        })
    }

    /// The shape of the path the window shows.
    fn route_shape(&self) -> Option<Shape> {
        self.session.display.routes.get(self.route_shown()?)?.shape
    }

    /// The curve of path `k`, worked out when it changed.
    fn drawn(&mut self, k: usize) -> Option<&Drawn> {
        let r = self.session.display.routes.get(k)?;
        if self.route.drawn.len() <= k {
            self.route.drawn.resize_with(k + 1, || None);
        }
        let kept = &mut self.route.drawn[k];
        if kept.as_ref().is_none_or(|d| {
            d.of.points != r.points || (d.of.closed, d.of.shape) != (r.closed, r.shape)
        }) {
            *kept = Some(Drawn::new(r));
        }
        kept.as_ref()
    }

    /// The paths over the picture, and, while the window is open, the
    /// points of the one it shows.
    pub(crate) fn routes_overlay(&mut self, ui: &Ui, rect: Rect, cam: &Camera, dark: bool) {
        self.route.spots.clear();
        self.route.line.clear();
        let editing = self.routing();
        let shown = self.route_shown();
        if self.session.riding.is_some() || shown.is_none() {
            self.route.drag = None;
            return;
        }
        let (origin, radius) = self.session.frame();
        let aspect = f64::from(rect.width() / rect.height().max(1.0));
        if std::mem::take(&mut self.route.step_back)
            && let Some(d) = shown.and_then(|k| self.drawn(k))
        {
            let mut far = cam.clone();
            for _ in 0..20 {
                let place = far.projector(origin, radius, aspect);
                let seen =
                    |p: &[f64; 3]| place(*p).is_some_and(|q| q.iter().all(|v| v.abs() < 0.95));
                if d.line.iter().all(seen) {
                    break;
                }
                far.distance *= 1.15;
            }
            if far.distance != cam.distance {
                self.session.camera.distance = far.distance;
                ui.ctx().request_repaint();
            }
        }
        let place = cam.projector(origin, radius, aspect);
        let to_screen = |p: [f64; 3]| {
            place(p).map(|[x, y]| {
                pos2(
                    rect.left() + ((x + 1.0) * 0.5) as f32 * rect.width(),
                    rect.top() + ((1.0 - y) * 0.5) as f32 * rect.height(),
                )
            })
        };
        let p = self.session.tokens.palette(dark).clone();
        let shade = color(self.session.tokens.gizmo.shade);
        let painter = ui.painter_at(rect);
        for k in 0..self.session.display.routes.len() {
            let mine = editing && Some(k) == shown;
            if !self.session.display.routes[k].shown && !mine {
                continue;
            }
            let marks = self.session.route_marks(k);
            let Some(d) = self.drawn(k) else { continue };
            let ink = color(if mine || !editing {
                p.accent
            } else {
                p.text_secondary
            });
            let warn = color(p.status_warn);
            let line: Vec<Option<Pos2>> = d.line.iter().map(|q| to_screen(*q)).collect();
            // Within a step of a crossing counts as the crossing, so it
            // shows however short it is.
            let through = |s: f64| {
                marks
                    .parts
                    .iter()
                    .any(|m| m[0] - 2e-3 <= s && s <= m[1] + 2e-3)
            };
            for run in line.split(Option::is_none) {
                let run: Vec<Pos2> = run.iter().flatten().copied().collect();
                painter.add(egui::Shape::line(
                    run.clone(),
                    Stroke::new(4.0, shade.gamma_multiply(0.6)),
                ));
                painter.add(egui::Shape::line(run, Stroke::new(2.0, ink)));
            }
            for (i, w) in line.windows(2).enumerate() {
                if let [Some(a), Some(b)] = *w
                    && through(0.5 * (d.along[i] + d.along[i + 1]))
                {
                    painter.line_segment([a, b], Stroke::new(3.5, warn));
                }
            }
            for at in &marks.at {
                if let Some(at) = to_screen(*at) {
                    painter.circle_stroke(at, 7.0, Stroke::new(4.0, shade.gamma_multiply(0.6)));
                    painter.circle_stroke(at, 7.0, Stroke::new(2.0, warn));
                }
            }
            if mine {
                self.route.line = line;
            }
        }
        let Some(k) = shown.filter(|_| editing) else {
            self.route.drag = None;
            return;
        };
        let shape = self.session.display.routes[k].shape;
        let points = match &shape {
            Some(s) => s.handles().to_vec(),
            None => self.session.display.routes[k].points.clone(),
        };
        self.route.spots = points
            .iter()
            .enumerate()
            .filter_map(|(i, q)| Some((i, to_screen(*q)?)))
            .collect();
        let pointer = ui.input(|i| i.pointer.latest_pos());
        let held = ui.input(|i| i.pointer.any_down());
        if !held || self.route.drag.is_some_and(|d| d.point >= points.len()) {
            self.route.drag = None;
        }
        let hot = match self.route.drag {
            Some(d) => Some(d.point),
            None => pointer.and_then(|q| self.route_dot_at(q)),
        };
        if let Some(i) = hot {
            self.drag_route_point(ui, rect, cam, (k, i), points[i]);
        }
        let dot = color(self.session.tokens.gizmo.colors(dark).slide);
        for &(i, at) in &self.route.spots {
            let big = hot == Some(i);
            let r = if big { DOT * 1.3 } else { DOT };
            painter.circle_filled(at, r + HALO, shade);
            painter.circle_filled(at, r, dot);
            if self.route.chosen == Some(i) {
                painter.circle_stroke(at, r + 3.5, Stroke::new(2.0, color(p.accent)));
            }
            if shape.is_none() && (big || points.len() <= NUMBERED) {
                let text = (i + 1).to_string();
                let font = FontId::proportional(12.0);
                let to = at + vec2(9.0, -9.0);
                let g = painter.layout_no_wrap(text, font, color(p.text_primary));
                let bg = Rect::from_min_size(to - vec2(0.0, g.size().y), g.size());
                painter.rect_filled(bg.expand2(vec2(3.0, 1.0)), 3.0, color(p.bg_raised));
                painter.galley(bg.min, g, color(p.text_primary));
            }
        }
    }

    /// The point under `at`, from 0.
    fn route_dot_at(&self, at: Pos2) -> Option<usize> {
        self.route
            .spots
            .iter()
            .map(|(i, q)| (*i, q.distance(at)))
            .filter(|x| x.1 < HIT)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|x| x.0)
    }

    /// The handle of point `i` of path `k` at `point`.
    fn drag_route_point(
        &mut self,
        ui: &Ui,
        rect: Rect,
        cam: &Camera,
        (k, i): (usize, usize),
        point: [f64; 3],
    ) {
        let Some(at) = self.route.spots.iter().find(|s| s.0 == i).map(|s| s.1) else {
            return;
        };
        let area = if self.route.drag.is_some() {
            rect
        } else {
            Rect::from_center_size(at, vec2(2.0 * HIT, 2.0 * HIT))
        };
        let r = ui.interact(area, ui.scope_id().with(("route-point", i)), Sense::drag());
        let shape = self.session.display.routes[k].shape;
        let (name, tip) = match &shape {
            None => (
                self.i18n
                    .tr_args("route-point", &[("n", ((i + 1) as i64).into())]),
                "route-point-tip",
            ),
            Some(s) => {
                let line = matches!(s, Shape::Line { .. });
                let (name, tip) = match (line, i) {
                    (true, 0) => ("route-from", "route-end-tip"),
                    (true, _) => ("route-to", "route-end-tip"),
                    (false, 0) => ("route-center", "route-center-tip"),
                    (false, _) => ("route-start", "route-start-tip"),
                };
                (self.i18n.tr(name), tip)
            }
        };
        r.widget_info(|| WidgetInfo::labeled(Role::Slider, true, name.clone()));
        if r.hovered() || r.dragged() {
            ui.ctx().set_cursor_icon(if r.dragged() {
                CursorIcon::Grabbing
            } else {
                CursorIcon::Grab
            });
        }
        let aspect = f64::from(rect.width() / rect.height().max(1.0));
        let hit = |q: Pos2, through: [f64; 3]| {
            view_plane_hit(cam, crate::viewport::ndc(q, rect), aspect, through)
        };
        let q = r.interact_pointer_pos();
        if r.drag_started()
            && let Some(q) = q
        {
            self.route.chosen = Some(i);
            self.route.drag = Some(Drag {
                point: i,
                start: point,
                grab: hit(q, point).unwrap_or(point),
            });
        }
        if !r.dragged() {
            if self.route.drag.is_none() {
                r.on_hover_text(self.i18n.tr(tip));
            }
            return;
        }
        if let (Some(d), Some(q)) = (self.route.drag, q)
            && r.drag_delta() != egui::Vec2::ZERO
            && let Some(h) = hit(q, d.start)
        {
            let to = [0, 1, 2].map(|c| d.start[c] + h[c] - d.grab[c]);
            if to == point {
                return;
            }
            if let Some(s) = &shape {
                if let Some(s) = s.dragged(i, to) {
                    let input = self.of_route(shape_input(&s));
                    self.call("route.shape", input);
                }
            } else {
                let input = json!({"route": k + 1, "point": i + 1, "at": to});
                self.call("route.point", input);
            }
        }
    }

    /// The place of the line under `at`: after which point of yours
    /// (from 1) it is, and where in the mesh.
    fn route_line_at(&self, at: Pos2) -> Option<(usize, [f64; 3])> {
        let d = self.route.drawn.get(self.route_shown()?)?.as_ref()?;
        let mut best: Option<(f32, usize, [f64; 3])> = None;
        for (i, w) in self.route.line.windows(2).enumerate() {
            let [Some(a), Some(b)] = *w else { continue };
            let (away, t) = nearest(a, b, at);
            if away < best.map_or(REACH, |b| b.0) {
                let (p, q, t) = (d.line[i], d.line[i + 1], f64::from(t));
                let there = [0, 1, 2].map(|c| p[c] + (q[c] - p[c]) * t);
                best = Some((away, d.follows[i] as usize + 1, there));
            }
        }
        best.map(|(_, after, there)| (after, there))
    }

    /// A click in the view while the window is open.
    pub(crate) fn route_click(&mut self, at: Pos2, rect: Rect) {
        if let Some(i) = self.route_dot_at(at) {
            self.route.chosen = Some(i);
            return;
        }
        // A shape's points follow from its values.
        if self.route_shape().is_some() {
            return;
        }
        if let Some((after, there)) = self.route_line_at(at) {
            self.route.chosen = Some(after);
            let input = self.of_route(json!({"at": there, "after": after}));
            self.call("route.point", input);
            return;
        }
        let own = self
            .route_shown()
            .map(|k| self.session.display.routes[k].clone());
        let height = own.as_ref().map_or_else(
            || {
                let v = self.session.defaults.get(Kind::Route, "height");
                v.and_then(Value::as_f64)
                    .unwrap_or(murmel_engine::route::HEIGHT)
            },
            |r| r.height,
        );
        let ndc = crate::viewport::ndc(at, rect);
        let there = match self.session.route_place(ndc, height) {
            Some(p) => Some(p.at),
            // Over nothing: as deep as the point before.
            None => {
                let last = own.as_ref().and_then(|r| r.points.last().copied());
                let deep = last.unwrap_or_else(|| self.session.scene_bounds().center());
                let aspect = f64::from(rect.width() / rect.height().max(1.0));
                view_plane_hit(&self.session.camera, ndc, aspect, deep)
            }
        };
        if let Some(there) = there {
            self.route.chosen = Some(own.map_or(0, |r| r.points.len()));
            let input = self.of_route(json!({ "at": there }));
            self.call("route.point", input);
        }
    }

    /// Remember the point the viewport's menu was opened on.
    pub(crate) fn route_menu_at(&mut self, at: Option<Pos2>) {
        self.route.menu = at
            .filter(|_| self.routing() && self.route_shape().is_none())
            .and_then(|at| self.route_dot_at(at));
    }

    /// The viewport menu's entry for that point; true when there is one.
    pub(crate) fn route_entries(&mut self, ui: &mut Ui) -> bool {
        let Some(i) = self.route.menu else {
            return false;
        };
        let name = self
            .i18n
            .tr_args("route-remove-point", &[("n", ((i + 1) as i64).into())]);
        if ui.button(name).clicked() {
            let input = self.of_route(json!({"point": i + 1, "remove": true}));
            self.call("route.point", input);
            self.route.chosen = None;
            self.route.menu = None;
            ui.close();
        }
        true
    }

    /// The Flight path window.
    pub(crate) fn route_window(&mut self, ctx: &egui::Context) {
        // It would hang in the way of a ride, and comes back after it.
        if !self.route.open || self.session.riding.is_some() {
            return;
        }
        let shown = self.route_shown();
        let marks = shown.map(|k| self.session.route_marks(k));
        let whole = shown
            .and_then(|k| self.drawn(k))
            .map_or(0.0, |d| length(&d.line));
        let own = shown.map(|k| self.session.display.routes[k].clone());
        let p = self.palette(ctx).clone();
        let (mut open, mut calls) = (true, Vec::<Call>::new());
        let (mut fly, mut record) = (false, false);
        let corner = self.viewport_rect.right_top() + vec2(-430.0, 70.0);
        egui::Window::new(self.i18n.tr("route-title"))
            .id(egui::Id::unique("flight-path"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(400.0)
            .default_pos(corner)
            .show(ctx, |ui| {
                self.route_chooser(ui, own.as_ref(), &mut calls);
                record = self.route_record_row(ui, own.as_ref(), &mut calls);
                self.route_file_row(ui, own.as_ref(), &mut calls);
                let shape = own.as_ref().and_then(|r| r.shape);
                let how = match (self.record_hint(), shape) {
                    (Some(h), _) => h,
                    (_, Some(_)) => self.i18n.tr("route-how-shape"),
                    _ => self.i18n.tr_args(
                        "route-how",
                        &[("eye", self.key_or_none("route.point:eye").into())],
                    ),
                };
                ui.label(RichText::new(how).color(color(p.text_secondary)));
                let Some(r) = own.as_ref() else { return };
                match &shape {
                    Some(s) => self.route_shape_rows(ui, s, &mut calls),
                    None => self.route_table(ui, r, &mut calls),
                }
                self.route_look_row(ui, r, &mut calls);
                ui.horizontal(|ui| {
                    if shape.is_none() {
                        let mut closed = r.closed;
                        let c = ui.checkbox(&mut closed, self.i18n.tr("route-closed"));
                        if self.tip(c, "route.set:closed").changed() {
                            calls.push(("route.set", json!({ "closed": closed })));
                        }
                    }
                    let mut on = r.shown;
                    let c = ui.checkbox(&mut on, self.i18n.tr("route-drawn"));
                    if self.tip(c, "route.set:shown").changed() {
                        calls.push(("route.set", json!({ "shown": on })));
                    }
                });
                // Only clicks take it, and a shape takes none.
                if shape.is_none() {
                    ui.horizontal(|ui| {
                        let name = self.i18n.tr("default-route-height");
                        let l = ui.label(&name);
                        let mut v = 100.0 * r.height;
                        let s = ui.add(
                            egui::DragValue::new(&mut v)
                                .range(0.0..=100.0 * MAX_HEIGHT)
                                .speed(0.05)
                                .max_decimals(2)
                                .suffix(" %"),
                        );
                        s.widget_info(|| WidgetInfo::labeled(Role::SpinButton, true, name.clone()));
                        let s = s.on_hover_text(self.i18n.tr("route-height-tip"));
                        if s.changed() {
                            calls.push(("route.set", json!({"height": v / 100.0})));
                        }
                        for x in [&s, &l] {
                            x.context_menu(|ui| {
                                let save = json!({"kind": "route", "values": {"height": r.height}});
                                if let Some(c) =
                                    self.kind_default_entries(ui, Kind::Route, "height", save)
                                {
                                    calls.push(c);
                                }
                            });
                        }
                    });
                }
                ui.separator();
                let unit = self.session.unit().name();
                ui.label(self.i18n.tr_args(
                    "route-length",
                    &[("length", format!("{} {unit}", number(whole)).into())],
                ));
                let walls = marks.as_ref().map_or(0, |m| m.at.len());
                if walls > 0 {
                    let text = self
                        .i18n
                        .tr_args("route-walls", &[("n", (walls as i64).into())]);
                    ui.label(RichText::new(text).color(color(p.status_warn)));
                }
                let ready = whole > 0.0;
                let b = ui.add_enabled(ready, egui::Button::new(self.i18n.tr("route-fly")));
                let b = b.on_disabled_hover_text(self.i18n.tr("route-too-few"));
                fly = self.tip(b, "window.ride").clicked();
            });
        for (id, input) in calls {
            if id == crate::route_record::SMOOTH {
                self.smooth_recorded(input["smooth_s"].as_f64().unwrap_or_default());
                continue;
            }
            let input = if id.starts_with("route.") {
                self.of_route(input)
            } else {
                input
            };
            self.route.step_back |= new_shape(&input) || id == "route.load";
            if id == "route.clear" || input["remove"] == true {
                self.route.chosen = None;
            }
            self.call(id, input);
        }
        if fly {
            self.end_record();
            self.fly_route();
        }
        self.route.open = open;
        if record {
            self.toggle_record();
        }
    }

    /// Whether the path the window shows can be flown and is not the way
    /// of the ride set.
    pub(crate) fn route_is_new_way(&self) -> bool {
        let Some(k) = self.route_shown() else {
            return false;
        };
        let ridden = self.session.display.ride.as_ref().map(|r| &r.track);
        let mine = matches!(ridden, Some(Track::Route { route, .. }) if *route as usize == k + 1);
        !mine && self.session.display.routes[k].points.len() > 1
    }

    /// Fly along the path the window shows.
    pub(crate) fn fly_route(&mut self) {
        if let Some(k) = self.route_shown() {
            self.fly(json!({"route": k + 1}));
        }
    }

    /// Which path, a new one, its name, and removing it.
    fn route_chooser(&mut self, ui: &mut Ui, own: Option<&Route>, calls: &mut Vec<Call>) {
        let n = self.session.display.routes.len();
        ui.horizontal(|ui| {
            if let Some(k) = self.route_shown() {
                let name = self.i18n.tr("route-which");
                let now = self.route_name(k);
                pick(ui, "route-which", &name, &now, |ui| {
                    for j in 0..n {
                        if ui.selectable_label(j == k, self.route_name(j)).clicked() {
                            self.route.which = j;
                            self.route.chosen = None;
                            self.route.name = None;
                        }
                    }
                });
            }
            let b = ui.add_enabled(n < MAX_ROUTES, egui::Button::new(self.i18n.tr("route-new")));
            if self.tip(b, "route.set:new").clicked() {
                calls.push(("route.set", json!({"new": true})));
            }
            let menu = ui.menu_button(self.i18n.tr("route-shapes"), |ui| {
                self.route_shapes(ui, calls);
            });
            menu.response
                .on_hover_text(self.i18n.tr("route-shapes-tip"));
            self.route_file_menu(ui, own);
            if own.is_some() {
                let b = ui.button(self.i18n.tr("route-remove"));
                if self.tip(b, "route.clear").clicked() {
                    calls.push(("route.clear", json!({})));
                }
            }
        });
        let Some(r) = own else { return };
        ui.horizontal(|ui| {
            let l = ui.label(self.i18n.tr("route-name"));
            let mut text = self
                .route
                .name
                .clone()
                .unwrap_or_else(|| r.name.clone().unwrap_or_default());
            let hint = self.route_name(self.route.which);
            let e = ui
                .add(
                    egui::TextEdit::singleline(&mut text)
                        .hint_text(hint)
                        .desired_width(220.0),
                )
                .labelled_by(l.id);
            if e.changed() {
                self.route.name = Some(text.clone());
            }
            if e.lost_focus() && self.route.name.take().is_some() {
                calls.push(("route.set", json!({ "name": text })));
            }
        });
    }

    /// The ready-made shapes to choose from.
    fn route_shapes(&self, ui: &mut Ui, calls: &mut Vec<Call>) {
        let mut offer = |ui: &mut Ui, key: &str, input: Value| {
            if ui.button(self.i18n.tr(key)).clicked() {
                calls.push(("route.shape", input));
                ui.close();
            }
        };
        let mesh = self.session.mesh.as_ref().map(|m| m.domain());
        if mesh.is_some_and(|m| openings(m).len() > 1) {
            offer(ui, "route-line-openings", json!({"shape": "line"}));
        }
        for (key, axis) in [
            ("route-line-x", "x"),
            ("route-line-y", "y"),
            ("route-line-z", "z"),
        ] {
            offer(ui, key, json!({"shape": "line", "axis": axis}));
        }
        ui.separator();
        offer(ui, "route-circle", json!({"shape": "circle"}));
        offer(ui, "route-spiral", json!({"shape": "spiral"}));
    }

    /// Three coordinates to type; the new place when one changed.
    fn route_place_spins(&self, ui: &mut Ui, name: &str, now: [f64; 3]) -> Option<[f64; 3]> {
        let speed = (self.session.scene_bounds().radius() / 250.0).max(1e-9);
        let height = ui.spacing().interact_size.y;
        let mut to = None;
        for (c, axis) in ["x", "y", "z"].into_iter().enumerate() {
            // As wide as the longest number, so the columns stand still.
            let v = ui
                .allocate_ui(vec2(92.0, height), |ui| {
                    ui.set_min_width(92.0);
                    spin(ui, now[c], format!("{name}, {axis}"), |d| {
                        d.speed(speed)
                            .prefix(format!("{axis} "))
                            .custom_formatter(|v, _| number(v))
                    })
                })
                .inner;
            if let Some(v) = v {
                let mut at = now;
                at[c] = v;
                to = Some(at);
            }
        }
        to
    }

    /// The values of a shape.
    fn route_shape_rows(&mut self, ui: &mut Ui, shape: &Shape, calls: &mut Vec<Call>) {
        let b = self.session.scene_bounds();
        let speed = (b.radius() / 250.0).max(1e-9);
        let kind = shape.key();
        ui.strong(self.i18n.tr(&format!("route-shape-{kind}")));
        let set = |calls: &mut Vec<Call>, key: &str, v: Value| {
            let mut input = json!({ "shape": kind });
            input[key] = v;
            calls.push(("route.shape", input));
        };
        egui::Grid::new("route-shape")
            .num_columns(2)
            .show(ui, |ui| {
                let value = |ui: &mut Ui,
                             calls: &mut Vec<Call>,
                             name: &str,
                             key: &'static str,
                             now: f64| {
                    let label = self.i18n.tr(name);
                    let l = ui.label(&label);
                    let mut v = now;
                    let mut d = egui::DragValue::new(&mut v).custom_formatter(|v, _| number(v));
                    d = match key {
                        "turns" => d.speed(0.02).range(-MAX_TURNS..=MAX_TURNS),
                        "start_deg" => d.speed(0.5).suffix("°"),
                        _ => d.speed(speed).range(0.0..=f64::MAX),
                    };
                    let r = ui.add(d);
                    r.widget_info(|| WidgetInfo::labeled(Role::SpinButton, true, label.clone()));
                    if r.changed() {
                        // Turns pass their gap round 0 on the way to the
                        // other side.
                        let v = if key == "turns" && v.abs() < MIN_TURNS {
                            if v < now { -MIN_TURNS } else { MIN_TURNS }
                        } else {
                            v
                        };
                        if key != "radius" || v > 0.0 {
                            set(calls, key, json!(v));
                        }
                    }
                    // What can be your default: the turns, and the radius as
                    // a share of the model.
                    let (own, share) = match key {
                        "turns" => ("turns", now),
                        "radius" if b.radius() > 0.0 => ("round", now / b.radius()),
                        _ => ("", 0.0),
                    };
                    if !own.is_empty() {
                        for x in [&r, &l] {
                            x.context_menu(|ui| {
                                let save = json!({"kind": "route_shape", "values": {own: share}});
                                if let Some(c) =
                                    self.kind_default_entries(ui, Kind::RouteShape, own, save)
                                {
                                    calls.push(c);
                                }
                            });
                        }
                    }
                    ui.end_row();
                };
                match *shape {
                    Shape::Line { from, to } => {
                        for (name, key, now) in
                            [("route-from", "from", from), ("route-to", "to", to)]
                        {
                            let label = self.i18n.tr(name);
                            ui.label(&label);
                            ui.horizontal(|ui| {
                                if let Some(at) = self.route_place_spins(ui, &label, now) {
                                    set(calls, key, json!(at));
                                }
                                self.route_opening(ui, &label, |patch| {
                                    set(calls, key, json!(patch))
                                });
                            });
                            ui.end_row();
                        }
                    }
                    Shape::Circle {
                        center,
                        axis,
                        radius,
                        start_deg,
                    } => {
                        self.route_round_rows(ui, center, axis, |key, v| set(calls, key, v));
                        value(ui, calls, "route-radius", "radius", radius);
                        value(ui, calls, "route-start-deg", "start_deg", start_deg);
                    }
                    Shape::Spiral {
                        center,
                        axis,
                        radius,
                        end_radius,
                        length,
                        turns,
                        start_deg,
                    } => {
                        self.route_round_rows(ui, center, axis, |key, v| set(calls, key, v));
                        value(ui, calls, "route-radius", "radius", radius);
                        value(ui, calls, "route-end-radius", "end_radius", end_radius);
                        value(ui, calls, "route-spiral-length", "length", length);
                        value(ui, calls, "default-route_shape-turns", "turns", turns);
                        value(ui, calls, "route-start-deg", "start_deg", start_deg);
                    }
                }
            });
        let b = ui.button(self.i18n.tr("route-free"));
        if self.tip(b, "route.shape:free").clicked() {
            calls.push(("route.shape", json!({"free": true})));
        }
    }

    /// The centre and the axis of a circle or a spiral.
    fn route_round_rows(
        &self,
        ui: &mut Ui,
        center: [f64; 3],
        axis: [f64; 3],
        mut set: impl FnMut(&str, Value),
    ) {
        let label = self.i18n.tr("route-center");
        ui.label(&label);
        ui.horizontal(|ui| {
            if let Some(at) = self.route_place_spins(ui, &label, center) {
                set("center", json!(at));
            }
        });
        ui.end_row();
        let label = self.i18n.tr("route-axis");
        ui.label(&label);
        let now = AXES
            .iter()
            .find(|a| a.1 == axis)
            .map_or_else(|| axis.map(number).join(", "), |a| a.0.to_string());
        pick(ui, "route-axis", &label, &now, |ui| {
            for (name, dir) in AXES {
                if ui.selectable_label(dir == axis, name).clicked() {
                    set("axis", json!(name));
                }
            }
        });
        ui.end_row();
    }

    /// A menu of the openings and the other patches for an end of a line.
    fn route_opening(&self, ui: &mut Ui, end: &str, mut chosen: impl FnMut(&str)) {
        let Some(mesh) = self.session.mesh.as_ref().map(|m| m.domain()) else {
            return;
        };
        let first = openings(mesh);
        let rest = mesh.patches.iter().map(|p| p.name.as_str());
        let all: Vec<&str> = first
            .iter()
            .copied()
            .chain(rest.filter(|n| !first.contains(n)))
            .collect();
        let tip = self.i18n.tr("route-on-patch");
        let menu = ui.menu_button(self.i18n.tr("route-patch"), |ui| {
            egui::ScrollArea::vertical()
                .max_height(300.0)
                .show(ui, |ui| {
                    for (k, name) in all.iter().enumerate() {
                        if k == first.len() && k > 0 {
                            ui.separator();
                        }
                        if ui.button(*name).clicked() {
                            chosen(name);
                            ui.close();
                        }
                    }
                });
        });
        let named = format!("{end}: {tip}");
        menu.response
            .on_hover_text(tip)
            .widget_info(|| WidgetInfo::labeled(Role::Button, true, named.clone()));
    }

    /// Where the ride along the path looks.
    fn route_look_row(&self, ui: &mut Ui, r: &Route, calls: &mut Vec<Call>) {
        let label = self.i18n.tr("route-look");
        ui.horizontal(|ui| {
            ui.label(&label)
                .on_hover_text(self.i18n.tr("route-look-tip"));
            let key = match r.look {
                Look::Ahead => "route-look-ahead",
                Look::Center => "route-look-center",
                Look::At(_) => "route-look-at",
                Look::Flown => "route-look-flown",
            };
            pick(ui, "route-look", &label, &self.i18n.tr(key), |ui| {
                // A place starts where the view is turned about now.
                let place = r.target().unwrap_or(self.session.camera.target);
                let flown = (!r.aims.is_empty()).then(|| ("route-look-flown", json!("flown")));
                for (k, v) in flown.into_iter().chain([
                    ("route-look-ahead", json!("ahead")),
                    ("route-look-center", json!("center")),
                    ("route-look-at", json!(place)),
                ]) {
                    let on = k == key;
                    if ui.selectable_label(on, self.i18n.tr(k)).clicked() && !on {
                        calls.push(("route.set", json!({ "look": v })));
                    }
                }
            });
        });
        if let Look::At(p) = r.look {
            ui.horizontal(|ui| {
                if let Some(at) = self.route_place_spins(ui, &label, p) {
                    calls.push(("route.set", json!({ "look": at })));
                }
            });
        }
    }

    /// The points, each with its coordinates to type and a button that
    /// removes it.
    fn route_table(&mut self, ui: &mut Ui, r: &Route, calls: &mut Vec<Call>) {
        if r.points.is_empty() {
            return;
        }
        let size = 2.0 * self.session.scene_bounds().radius();
        let speed = (size / 500.0).max(1e-9);
        let height = ui.spacing().interact_size.y;
        let row = height + ui.spacing().item_spacing.y;
        egui::ScrollArea::vertical()
            .id_salt("route-points")
            .max_height(ROWS * row)
            .show_rows(ui, height, r.points.len(), |ui, rows| {
                for i in rows {
                    let n = i + 1;
                    ui.horizontal(|ui| {
                        let on = self.route.chosen == Some(i);
                        let name = self
                            .i18n
                            .tr_args("route-point", &[("n", (n as i64).into())]);
                        let b = ui.add_sized(
                            vec2(38.0, height),
                            egui::Button::new(n.to_string()).selected(on),
                        );
                        b.widget_info(|| {
                            WidgetInfo::selected(Role::Button, true, on, name.clone())
                        });
                        if b.clicked() {
                            self.route.chosen = Some(i);
                        }
                        for (c, axis) in ["x", "y", "z"].into_iter().enumerate() {
                            let label = format!("{name}, {axis}");
                            let now = r.points[i][c];
                            // As wide as the longest number, so the
                            // columns stand still.
                            let v = ui
                                .allocate_ui(vec2(104.0, height), |ui| {
                                    ui.set_min_width(104.0);
                                    spin(ui, now, label, |d| {
                                        d.speed(speed)
                                            .prefix(format!("{axis} "))
                                            .custom_formatter(|v, _| number(v))
                                    })
                                })
                                .inner;
                            if let Some(v) = v {
                                let mut at = r.points[i];
                                at[c] = v;
                                calls.push(("route.point", json!({"point": n, "at": at})));
                            }
                        }
                        let name = self
                            .i18n
                            .tr_args("route-remove-point", &[("n", (n as i64).into())]);
                        let b = ui.small_button("×").on_hover_text(&name);
                        b.widget_info(|| WidgetInfo::labeled(Role::Button, true, name.clone()));
                        if b.clicked() {
                            calls.push(("route.point", json!({"point": n, "remove": true})));
                        }
                    });
                }
            });
    }
}
