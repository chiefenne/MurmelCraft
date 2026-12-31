//! The ride along a streamline in the window (docs/streamline-ride.md):
//! the bar below the viewport while a ride is under way, its clock, the
//! drags and the SpaceMouse that turn the head, and the viewport's menu
//! entries that start one ("Fly along this line", "Fly through this
//! point"). Everything calls the `ride.*` tools, so agents and scripts do
//! the same.
//!
//! The bar: back to the start, previous stop, fly or stand, next stop; a
//! slider along the way with a mark for each stop (drag it to move the
//! stop, click it to go there, right-click it for its views and seconds);
//! the time; Stop here, Keep this view and Full turn; the menu of the stop
//! stood at; the object in front; the ride's settings; and Leave.

use egui::containers::menu::{MenuButton, MenuConfig};
use egui::{Key, Modifiers, Pos2, Rect, RichText, Role, Sense, Stroke, Ui, WidgetInfo, pos2, vec2};
use murmel_engine::MeshLook;
use murmel_engine::defaults::Kind;
use murmel_engine::look::Preset;
use murmel_engine::ride::{
    Glance, Horizon, MAX_FOLLOW, MAX_FOV_DEG, MAX_HOLD, MAX_SECONDS, MIN_FOLLOW, MIN_FOV_DEG,
    MIN_SECONDS, Pace, Ride, View,
};
use murmel_engine::rider::{Axis, MAX_SIZE, MIN_SIZE, Own, Shape};
use serde_json::{Value, json};

use crate::app::MurmelApp;
use crate::extracts::spin;
use crate::field::pick;
use crate::focus::Region;
use crate::player::Glyph;
use crate::style::color;

/// A line counts as under the pointer within this many points.
const REACH: f32 = 8.0;
/// The longest step of the clock: after a frame that took longer the ride
/// goes on from where it was instead of jumping.
const LONGEST_STEP: f64 = 0.1;
/// Seconds of the ride a wheel step moves, a point of scrolling.
const WHEEL: f64 = 0.01;

type Call = (&'static str, Value);

/// The ride's state in the window.
#[derive(Default)]
pub(crate) struct RideView {
    /// The time of the last frame that moved the ride.
    last: Option<f64>,
    /// The stop whose mark is dragged, from 1.
    mark: Option<u64>,
    /// What the viewport's menu can ride: what was under the pointer when
    /// it opened.
    line: Option<(usize, usize)>,
    point: Option<[f64; 3]>,
    /// The SpaceMouse turns the head.
    puck: bool,
    /// A file of your own was just chosen as the object: ask which way it
    /// flies.
    pub(crate) ask: bool,
}

impl MurmelApp {
    /// Shift + F: get on the ride set (without one, the longest line of
    /// the streamlines) and fly, or leave it.
    pub(crate) fn toggle_ride(&mut self) {
        // What was flown until now becomes the path the ride then takes.
        self.end_record();
        if self.session.riding.is_some() {
            self.call("ride.end", json!({}));
        } else if self.route.open && self.route_is_new_way() {
            self.fly_route();
        } else if self.session.display.ride.is_some() {
            self.call("ride.play", json!({"playing": true}));
        } else {
            self.fly(json!({}));
        }
    }

    /// Set the ride and fly.
    pub(crate) fn fly(&mut self, track: Value) {
        self.call_then("ride.set", track, |app, e| {
            if e.ok() {
                app.call("ride.play", json!({"playing": true}));
            }
        });
    }

    /// Move the ride on while it plays. Called once per frame.
    pub(crate) fn play_ride(&mut self, ctx: &egui::Context) {
        if !self.session.riding.as_ref().is_some_and(|r| r.playing) {
            self.ride.last = None;
            return;
        }
        if let Some(last) = self.ride.last.replace(self.now) {
            let dt = (self.now - last).clamp(0.0, LONGEST_STEP);
            if dt > 0.0 && self.call_now("ride.go", json!({ "by": dt })).is_none() {
                self.call("ride.play", json!({"playing": false}));
            }
        }
        ctx.request_repaint();
    }

    /// Turn the head by a drag of the view: what is seen follows the
    /// pointer, as a map does.
    pub(crate) fn look_by_drag(&mut self, dx: f64, dy: f64, height: f32) {
        let fov = self
            .session
            .display
            .ride
            .as_ref()
            .map_or(65.0, |r| r.how.fov_deg);
        let k = fov / f64::from(height.max(1.0));
        self.call("ride.look", json!({"by": [dx * k, dy * k], "held": true}));
    }

    /// Let the head go: while the ride flies it turns back.
    pub(crate) fn look_let_go(&mut self) {
        if self.session.riding.as_ref().is_some_and(|r| r.held) {
            self.call("ride.look", json!({"held": false}));
        }
    }

    /// The wheel moves the ride along its way.
    pub(crate) fn ride_by_wheel(&mut self, points: f32) {
        self.call("ride.go", json!({"by": f64::from(points) * WHEEL}));
    }

    /// The SpaceMouse during a ride: its turns turn the head, a push or
    /// pull moves along the way; let go, the head is let go.
    pub(crate) fn ride_by_puck(&mut self, raw: Option<[f64; 6]>, dt: f64) {
        let Some(raw) = raw else {
            if std::mem::take(&mut self.ride.puck) {
                self.look_let_go();
            }
            return;
        };
        self.ride.puck = true;
        let ([yaw, pitch], along) = self.session.spacemouse.ride(raw, dt);
        self.call("ride.look", json!({"by": [yaw, pitch], "held": true}));
        if along != 0.0 {
            self.call("ride.go", json!({ "by": along }));
        }
    }

    /// Remember what the viewport's menu, opened at `at`, can ride.
    pub(crate) fn ride_menu_at(&mut self, at: Option<Pos2>, rect: Rect) {
        self.ride.line = None;
        self.ride.point = None;
        let vector = |m: &murmel_engine::OpenMesh| {
            m.fields
                .names()
                .into_iter()
                .any(|n| m.fields.get(n).is_some_and(|f| f.is_vector()))
        };
        if !self.session.mesh.as_ref().is_some_and(vector) {
            return;
        }
        let Some(at) = at else { return };
        let hit = murmel_tools::call(
            "inspect.at",
            json!({"ndc": crate::viewport::ndc(at, rect)}),
            &mut self.session,
        );
        let p = &hit.result["hit"]["point"];
        self.ride.point = serde_json::from_value(p.clone()).ok();
        // Behind solid walls a line does not show.
        let solid = self.session.display.geometry_shown()
            && self.session.display.geometry.look == MeshLook::Faces
            && hit.result["hit"]["patch"].is_string();
        self.ride.line = self.line_at(at, rect, self.ride.point.filter(|_| solid));
    }

    /// The streamline drawn within reach of `at` (the set and its line,
    /// from 0), the nearest on screen; `wall`: a point no line is seen
    /// behind.
    fn line_at(&self, at: Pos2, rect: Rect, wall: Option<[f64; 3]>) -> Option<(usize, usize)> {
        let d = &self.session.display;
        let m = self.session.mesh.as_ref()?;
        let cam = &self.session.camera;
        let aspect = f64::from(rect.width() / rect.height().max(1.0));
        let place = cam.projector(m.surface.origin, m.surface.radius, aspect);
        let eye = cam.eye();
        let far = wall.map(|w| 1.001 * eye.distance(w.into()));
        let mut best: Option<(f32, usize, usize)> = None;
        for (k, t) in d.stream_traces.as_ref()?.0.iter().enumerate() {
            let shown = d.streams.get(k).is_some_and(|s| s.enabled);
            let Some(t) = t.as_ref().filter(|_| shown) else {
                continue;
            };
            for (n, l) in t.lines.iter().enumerate() {
                let mut last: Option<Pos2> = None;
                for p in &l.points {
                    let hidden = far.is_some_and(|f| eye.distance((*p).into()) > f);
                    let q = place(*p).filter(|_| !hidden).map(|[x, y]| {
                        pos2(
                            rect.left() + ((x + 1.0) * 0.5) as f32 * rect.width(),
                            rect.top() + ((1.0 - y) * 0.5) as f32 * rect.height(),
                        )
                    });
                    if let (Some(a), Some(b)) = (last, q) {
                        let ab = b - a;
                        let x = ((at - a).dot(ab) / ab.length_sq().max(1e-6)).clamp(0.0, 1.0);
                        let away = (a + ab * x - at).length();
                        if away < best.map_or(REACH, |b| b.0) {
                            best = Some((away, k, n));
                        }
                    }
                    last = q;
                }
            }
        }
        best.map(|(_, k, n)| (k, n))
    }

    /// What the mouse and the first keys do during a ride, for the status
    /// bar.
    pub(crate) fn ride_hint(&self) -> Option<String> {
        self.session.riding.as_ref()?;
        Some(self.i18n.tr_args(
            "ride-hint",
            &[
                ("play", self.key_or_none("ride.play:toggle").into()),
                ("leave", self.key_or_none("ride.end").into()),
            ],
        ))
    }

    /// The viewport menu's entries for the ride; true when there were any.
    pub(crate) fn ride_entries(&mut self, ui: &mut Ui) -> bool {
        let mut go = None;
        if let Some((k, n)) = self.ride.line
            && ui.button(self.i18n.tr("ride-along-line")).clicked()
        {
            go = Some(json!({"stream": k + 1, "line": n + 1}));
        }
        if let Some(p) = self.ride.point
            && ui.button(self.i18n.tr("ride-through-point")).clicked()
        {
            go = Some(json!({ "point": p }));
        }
        if let Some(track) = go {
            self.fly(track);
            ui.close();
        }
        self.ride.line.is_some() || self.ride.point.is_some()
    }

    /// The bar, while a ride is under way.
    pub(crate) fn ride_bar(&mut self, ui: &mut Ui) {
        let (Ok(way), Some(ride), Some(r)) = (
            self.session.ride_way(),
            self.session.display.ride.clone(),
            self.session.riding.clone(),
        ) else {
            return;
        };
        let p = self.palette(ui.ctx()).clone();
        let line = &way.timeline;
        let now = line.at(r.time);
        let mut calls: Vec<Call> = Vec::new();
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let start = self.glyph_button(ui, Glyph::First, "ride-start", true);
            self.focus.offer(Region::Ride, &start);
            if start.clicked() {
                calls.push(("ride.go", json!({"to": "start"})));
            }
            let previous = self.glyph_button(ui, Glyph::Previous, "ride-previous", true);
            if previous.clicked() {
                calls.push(("ride.go", json!({"to": "previous"})));
            }
            let (g, key) = if r.playing {
                (Glyph::Pause, "ride-stand")
            } else {
                (Glyph::Play, "ride-fly")
            };
            if self.glyph_button(ui, g, key, true).clicked() {
                calls.push(("ride.play", json!({"playing": !r.playing})));
            }
            if self
                .glyph_button(ui, Glyph::Next, "ride-next", true)
                .clicked()
            {
                calls.push(("ride.go", json!({"to": "next"})));
            }
            ui.add_space(4.0);
            // The rest from the right; the slider takes what is left.
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let leave = ui.button(self.i18n.tr("ride-leave"));
                if self.tip(leave, "ride.end").clicked() {
                    calls.push(("ride.end", json!({})));
                }
                let settings = open_menu(ui, self.i18n.tr("ride-settings"), |ui| {
                    if let Some(c) = self.ride_settings(ui, &ride) {
                        calls.push(c);
                    }
                });
                self.tip(settings, "ride");
                let object = open_menu(ui, self.i18n.tr("ride-object"), |ui| {
                    if let Some(c) = self.object_menu(ui, &ride) {
                        calls.push(c);
                    }
                });
                self.tip(object, "ride.object");
                ui.separator();
                for (key, id, call) in [
                    (
                        "ride-turn",
                        "ride.keep:turn",
                        ("ride.keep", json!({"turn": true})),
                    ),
                    ("ride-keep", "ride.keep:view", ("ride.keep", json!({}))),
                ] {
                    let b = ui.button(self.i18n.tr(key));
                    if self.tip(b, id).clicked() {
                        calls.push(call);
                    }
                }
                match now.stop {
                    // Stood at a stop: its own menu, for the keyboard too.
                    Some(k) => {
                        let name = self.i18n.tr_args("ride-stop", &[("n", (k + 1).into())]);
                        open_menu(ui, name.clone(), |ui| {
                            if let Some(c) = self.stop_menu(ui, &ride, k) {
                                calls.push(c);
                            }
                        })
                        .widget_info(|| WidgetInfo::labeled(Role::Button, true, name.clone()));
                    }
                    None => {
                        let b = ui.button(self.i18n.tr("ride-stop-here"));
                        if self.tip(b, "ride.stop:here").clicked() {
                            calls.push(("ride.stop", json!({})));
                        }
                    }
                }
                ui.separator();
                let text = self.i18n.tr_args(
                    "ride-time",
                    &[
                        ("t", format!("{:.1}", r.time).into()),
                        ("total", format!("{:.1}", line.total).into()),
                    ],
                );
                ui.label(RichText::new(text).small().monospace());
                self.way_slider(ui, &ride, now.share, way.path.first(), &p, &mut calls);
            });
        });
        for (id, input) in calls {
            if id == "window.export_movie" {
                self.open_movie();
                continue;
            }
            if id == "window.color" {
                let label = self.i18n.tr("ride-object-colored");
                self.open_color_edit(crate::color_edit::RIDE_OBJECT, &label, false);
                continue;
            }
            if id == "ride.object" && input["path"].is_string() {
                self.ride_file(input);
                continue;
            }
            let moved = id == "ride.stop" && input.get("at").is_some();
            let e = self.call_now(id, input);
            // The stop dragged may have passed another one.
            if moved && let Some(e) = e {
                self.ride.mark = e["stop"].as_u64();
            }
        }
    }

    /// The slider along the way with the stops' marks over it.
    fn way_slider(
        &mut self,
        ui: &mut Ui,
        ride: &Ride,
        share: f64,
        first: f64,
        p: &murmel_engine::theme::Palette,
        calls: &mut Vec<Call>,
    ) {
        let name = self.i18n.tr("ride-slider");
        ui.spacing_mut().slider_width = (ui.available_width() - 8.0).max(60.0);
        let mut at = share;
        let r = ui.add(egui::Slider::new(&mut at, first..=1.0).show_value(false));
        r.widget_info(|| WidgetInfo::slider(true, share, name.clone()));
        let r = self.tip_as(r, "ride.go", Some(name), None);
        if r.changed() && at != share {
            calls.push(("ride.go", json!({ "share": at })));
        }
        // As the slider maps its values: inset by its handle.
        let inset = 0.5 * r.rect.height() * 0.8;
        let track = r.rect.x_range().shrink(inset.min(0.4 * r.rect.width()));
        let to_x = |s: f64| egui::lerp(track.min..=track.max, ((s - first) / (1.0 - first)) as f32);
        let to_share = |x: f32| {
            let k = f64::from((x - track.min) / track.span().max(1.0)).clamp(0.0, 1.0);
            first + (1.0 - first) * k
        };
        if !ui.input(|i| i.pointer.any_down()) {
            self.ride.mark = None;
        }
        for (k, stop) in ride.stops.iter().enumerate() {
            let x = to_x(stop.at.max(first));
            let top = r.rect.center().y - 14.0;
            let area = Rect::from_center_size(pos2(x, top + 5.0), vec2(12.0, 12.0));
            let name = self.i18n.tr_args(
                "ride-stop-at",
                &[
                    ("n", (k + 1).into()),
                    ("at", format!("{:.0}", 100.0 * stop.at).into()),
                ],
            );
            let m = ui.interact(
                area,
                ui.scope_id().with(("ride-stop", k)),
                Sense::click_and_drag(),
            );
            m.widget_info(|| WidgetInfo::labeled(Role::Button, true, name.clone()));
            let ink = if m.hovered() || m.has_focus() || self.ride.mark == Some(k as u64 + 1) {
                color(p.text_primary)
            } else {
                color(p.accent)
            };
            ui.painter().add(egui::Shape::convex_polygon(
                vec![pos2(x - 5.0, top), pos2(x + 5.0, top), pos2(x, top + 9.0)],
                ink,
                Stroke::NONE,
            ));
            if m.drag_started() {
                self.ride.mark = Some(k as u64 + 1);
            }
            if m.clicked() {
                calls.push(("ride.go", json!({"stop": k + 1})));
            }
            let m = self.tip_as(m, "ride.stop", Some(name), None);
            egui::Popup::context_menu(&m)
                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                .show(|ui| {
                    if let Some(c) = self.stop_menu(ui, ride, k) {
                        calls.push(c);
                    }
                });
        }
        if let Some(n) = self.ride.mark
            && let Some(x) = ui.input(|i| i.pointer.latest_pos()).map(|p| p.x)
            && let Some(stop) = ride.stops.get(n as usize - 1)
        {
            let at = to_share(x);
            if (at - stop.at).abs() > 1e-4 {
                calls.push(("ride.stop", json!({"stop": n, "at": at})));
            }
        }
    }

    /// The menu of stop `k` (from 0): its views and seconds.
    fn stop_menu(&self, ui: &mut Ui, ride: &Ride, k: usize) -> Option<Call> {
        let stop = ride.stops.get(k)?;
        let n = k + 1;
        let mut picked = None;
        ui.label(RichText::new(self.i18n.tr_args("ride-stop", &[("n", n.into())])).strong());
        let unit = self.i18n.tr("ride-seconds-unit");
        let turned = |deg: f64, none: &str, plus: &str, minus: &str| {
            let whole = deg.round().abs();
            if whole == 0.0 {
                return self.i18n.tr(none);
            }
            let key = if deg > 0.0 { plus } else { minus };
            self.i18n
                .tr_args(key, &[("deg", format!("{whole:.0}").into())])
        };
        fn seconds<'a>(d: egui::DragValue<'a>, lo: f64, unit: &str) -> egui::DragValue<'a> {
            d.range(lo..=MAX_HOLD)
                .speed(0.05)
                .max_decimals(1)
                .suffix(unit)
        }
        egui::Grid::new(("ride-stop", k))
            .num_columns(3)
            .show(ui, |ui| {
                if stop.looks.is_empty() {
                    let name = self.i18n.tr("ride-stop-hold");
                    ui.label(&name);
                    if let Some(v) = spin(ui, stop.hold, name, |d| seconds(d, 0.0, &unit)) {
                        picked = Some(("ride.stop", json!({"stop": n, "hold": v})));
                    }
                    ui.end_row();
                }
                for (j, look) in stop.looks.iter().enumerate() {
                    let text = match look {
                        Glance::View {
                            yaw_deg, pitch_deg, ..
                        } => self.i18n.tr_args(
                            "ride-view-n",
                            &[
                                ("n", (j + 1).into()),
                                (
                                    "side",
                                    turned(*yaw_deg, "ride-ahead", "ride-left", "ride-right")
                                        .into(),
                                ),
                                (
                                    "height",
                                    turned(*pitch_deg, "ride-level", "ride-up", "ride-down").into(),
                                ),
                            ],
                        ),
                        Glance::Turn { .. } => {
                            self.i18n.tr_args("ride-turn-n", &[("n", (j + 1).into())])
                        }
                    };
                    ui.label(&text);
                    if let Some(v) =
                        spin(ui, look.seconds(), text.clone(), |d| seconds(d, 0.1, &unit))
                    {
                        picked =
                            Some(("ride.keep", json!({"stop": n, "view": j + 1, "seconds": v})));
                    }
                    let name = self
                        .i18n
                        .tr_args("ride-view-remove", &[("n", (j + 1).into())]);
                    let b = ui.small_button("×").on_hover_text(&name);
                    b.widget_info(|| WidgetInfo::labeled(Role::Button, true, name.clone()));
                    if b.clicked() {
                        picked = Some((
                            "ride.keep",
                            json!({"stop": n, "view": j + 1, "remove": true}),
                        ));
                    }
                    ui.end_row();
                }
            });
        let mut circle = stop.circle;
        if ui
            .checkbox(&mut circle, self.i18n.tr("ride-stop-circle"))
            .on_hover_text(self.i18n.tr("ride-stop-circle-tip"))
            .changed()
        {
            picked = Some(("ride.stop", json!({"stop": n, "circle": circle})));
        }
        ui.separator();
        if ui.button(self.i18n.tr("ride-stop-remove")).clicked() {
            picked = Some(("ride.stop", json!({"stop": n, "remove": true})));
            ui.close();
        }
        picked
    }

    /// The ride's settings: how it looks, how fast it goes, and keeping
    /// them as your default.
    fn ride_settings(&self, ui: &mut Ui, ride: &Ride) -> Option<Call> {
        let how = ride.how;
        let mut picked: Option<Call> = None;
        let mut set = |v: Value| picked = Some(("ride.set", v));
        egui::Grid::new("ride-settings")
            .num_columns(2)
            .show(ui, |ui| {
                ui.label(self.i18n.tr("default-ride-view"));
                ui.horizontal(|ui| {
                    for (v, key) in [
                        (View::Behind, "ride-view-behind"),
                        (View::Nose, "ride-view-nose"),
                    ] {
                        if ui
                            .selectable_label(how.view == v, self.i18n.tr(key))
                            .clicked()
                        {
                            set(json!({ "view": v }));
                        }
                    }
                });
                ui.end_row();
                ui.label(self.i18n.tr("default-ride-horizon"));
                ui.horizontal(|ui| {
                    for (v, key) in [
                        (Horizon::Level, "ride-horizon-level"),
                        (Horizon::Bank, "ride-horizon-bank"),
                    ] {
                        if ui
                            .selectable_label(how.horizon == v, self.i18n.tr(key))
                            .clicked()
                        {
                            set(json!({ "horizon": v }));
                        }
                    }
                });
                ui.end_row();
                ui.label(self.i18n.tr("default-ride-pace"));
                ui.horizontal(|ui| {
                    for (v, key) in [
                        (Pace::Flow, "ride-pace-flow"),
                        (Pace::Constant, "ride-pace-constant"),
                    ] {
                        if ui
                            .selectable_label(how.pace == v, self.i18n.tr(key))
                            .clicked()
                        {
                            set(json!({ "pace": v }));
                        }
                    }
                });
                ui.end_row();
                for (field, now, lo, hi, speed, digits) in [
                    ("seconds", how.seconds, MIN_SECONDS, MAX_SECONDS, 0.2, 1),
                    ("fov_deg", how.fov_deg, MIN_FOV_DEG, MAX_FOV_DEG, 0.3, 0),
                    ("follow", how.follow, MIN_FOLLOW, MAX_FOLLOW, 0.01, 2),
                    ("hold", how.hold, 0.0, MAX_HOLD, 0.05, 1),
                ] {
                    let name = self.i18n.tr(&format!("default-ride-{field}"));
                    ui.label(&name);
                    if let Some(v) = spin(ui, now, name, |d| {
                        d.range(lo..=hi).speed(speed).max_decimals(digits)
                    }) {
                        let mut o = serde_json::Map::new();
                        o.insert(field.into(), json!(v));
                        set(Value::Object(o));
                    }
                    ui.end_row();
                }
            });
        let mut wait = how.wait;
        if ui
            .checkbox(&mut wait, self.i18n.tr("default-ride-wait"))
            .on_hover_text(self.i18n.tr("ride-wait-tip"))
            .changed()
        {
            set(json!({ "wait": wait }));
        }
        let mut readout = how.readout;
        if ui
            .checkbox(&mut readout, self.i18n.tr("default-ride-readout"))
            .changed()
        {
            set(json!({ "readout": readout }));
        }
        if readout {
            ui.horizontal(|ui| {
                let name = self.i18n.tr("ride-readout-field");
                ui.label(&name);
                let auto = self.i18n.tr("ride-readout-field-auto");
                let now = ride.value.clone().unwrap_or_else(|| auto.clone());
                pick(ui, "ride-readout-field", &name, &now, |ui| {
                    if ui.selectable_label(ride.value.is_none(), &auto).clicked() {
                        set(json!({ "value": null }));
                    }
                    let fields = self.session.mesh.as_ref().map(|m| &m.fields);
                    for f in fields.into_iter().flat_map(|s| s.names_by_kind().0) {
                        let on = ride.value.as_deref() == Some(f);
                        if ui.selectable_label(on, f).clicked() {
                            set(json!({ "value": f }));
                        }
                    }
                });
            });
        }
        ui.separator();
        if ui.button(self.i18n.tr("ride-movie")).clicked() {
            picked = Some(("window.export_movie", Value::Null));
            ui.close();
        }
        if let Some(c) = self.kind_all_default_entries(ui, Kind::Ride, json!({"kind": "ride"})) {
            picked = Some(c);
        }
        ui.separator();
        if ui.button(self.i18n.tr("ride-remove")).clicked() {
            picked = Some(("ride.clear", json!({})));
            ui.close();
        }
        picked
    }

    /// The object in front: which, how large, its colour and material, and
    /// for a file of your own its nose and its top.
    fn object_menu(&self, ui: &mut Ui, ride: &Ride) -> Option<Call> {
        let o = &ride.object;
        let mut picked: Option<Call> = None;
        let mut set = |v: Value| picked = Some(("ride.object", v));
        if ui
            .selectable_label(!o.shown, self.i18n.tr("ride-object-none"))
            .clicked()
        {
            set(json!({"shown": false}));
        }
        for shape in Shape::ALL {
            let on = o.shown && o.own.is_none() && o.shape == shape;
            let name = self.i18n.tr(&format!("ride-object-{}", shape.key()));
            if ui.selectable_label(on, name).clicked() {
                set(json!({ "shape": shape }));
            }
        }
        for path in self.session.rider_files() {
            let on = o.shown && o.own.as_ref().is_some_and(|own| own.path == path);
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            let row = ui.selectable_label(on, name);
            if row.on_hover_text(path.display().to_string()).clicked() {
                set(json!({ "path": path }));
                ui.close();
            }
        }
        if ui
            .button(self.i18n.tr("ride-object-file"))
            .on_hover_text(self.i18n.tr("ride-object-file-tip"))
            .clicked()
        {
            ui.close();
            if let Some(path) = self.object_dialog() {
                set(json!({ "path": path }));
            }
        }
        if let Some(why) = self.session.rider_problem() {
            ui.label(RichText::new(why).small());
        }
        if ride.how.view == View::Nose {
            ui.label(RichText::new(self.i18n.tr("ride-object-from-nose")).small());
        }
        ui.separator();
        if let Some(own) = &o.own
            && let Some(v) = self.object_axes(ui, own)
        {
            set(v);
        }
        let mut recolor = false;
        egui::Grid::new("ride-object")
            .num_columns(2)
            .show(ui, |ui| {
                let name = self.i18n.tr("default-ride_object-size");
                ui.label(&name);
                if let Some(v) = spin(ui, o.size, name, |d| {
                    d.range(MIN_SIZE..=MAX_SIZE).speed(0.01).max_decimals(2)
                }) {
                    set(json!({ "size": v }));
                }
                ui.end_row();
                let name = self.i18n.tr("default-ride_object-color");
                ui.label(&name);
                // A window of its own: a picker in a menu closes with it.
                recolor = ui.button(self.i18n.tr("tree-color-edit")).clicked();
                if recolor {
                    ui.close();
                }
                ui.end_row();
                let name = self.i18n.tr("default-ride_object-material");
                ui.label(&name);
                let own = self.i18n.tr("ride-object-material-own");
                let label = |m: Preset| self.i18n.tr(&format!("render-preset-{}", m.key()));
                let now = o.material.map_or(own.clone(), label);
                pick(ui, "ride-object-material", &name, &now, |ui| {
                    if ui.selectable_label(o.material.is_none(), &own).clicked() {
                        set(json!({ "material": null }));
                    }
                    for m in Preset::ALL {
                        if ui
                            .selectable_label(o.material == Some(m), label(m))
                            .clicked()
                        {
                            set(json!({ "material": m }));
                        }
                    }
                });
                ui.end_row();
            });
        ui.separator();
        if let Some(c) =
            self.kind_all_default_entries(ui, Kind::RideObject, json!({"kind": "ride_object"}))
        {
            picked = Some(c);
        }
        if recolor {
            picked = Some(("window.color", Value::Null));
        }
        picked
    }

    /// The six directions for the nose and the top of a file of your own.
    fn object_axes(&self, ui: &mut Ui, own: &Own) -> Option<Value> {
        let mut picked = None;
        for (key, text, now) in [
            ("nose", "ride-object-nose", own.nose),
            ("top", "ride-object-top", own.top),
        ] {
            let text = self.i18n.tr(text);
            ui.label(&text);
            ui.horizontal(|ui| {
                for a in Axis::ALL {
                    let label = a.key().to_uppercase();
                    // The top cannot lie along the nose.
                    if key == "top" && a.along(own.nose) {
                        continue;
                    }
                    let b = ui.selectable_label(a == now, &label);
                    b.widget_info(|| {
                        WidgetInfo::selected(
                            Role::RadioButton,
                            true,
                            a == now,
                            format!("{text} {label}"),
                        )
                    });
                    if b.clicked() {
                        picked = Some(json!({ key: a }));
                    }
                }
            });
        }
        picked
    }

    /// Ask for a file of your own.
    fn object_dialog(&self) -> Option<std::path::PathBuf> {
        self.file_dialog(self.i18n.tr("ride-object-file"))
            .add_filter(
                self.i18n.tr("open-filter-geometry"),
                &["stl", "STL", "step", "STEP", "stp", "STP"],
            )
            .pick_file()
    }

    /// Take the file as the object, and ask which way it flies when
    /// nothing is known of it.
    pub(crate) fn ride_file(&mut self, input: Value) {
        self.call_then("ride.object", input, |app, e| {
            app.ride.ask = e.ok() && e.result["guessed"] == true;
        });
    }

    /// The question which way a file of your own flies, asked once: what is
    /// chosen shows at once in the ride, and is remembered.
    pub(crate) fn ride_ask(&mut self, ctx: &egui::Context) {
        let own = self
            .session
            .display
            .ride
            .as_ref()
            .and_then(|r| r.object.own.clone())
            .filter(|_| self.ride.ask && self.session.riding.is_some());
        let Some(own) = own else {
            self.ride.ask = false;
            return;
        };
        let mut open = true;
        let mut call = None;
        let mut sure = false;
        egui::Window::new(self.i18n.tr("ride-object-ask-title"))
            .open(&mut open)
            .resizable(false)
            .collapsible(false)
            .default_width(300.0)
            .anchor(egui::Align2::RIGHT_BOTTOM, vec2(-16.0, -64.0))
            .show(ctx, |ui| {
                ui.label(
                    self.i18n
                        .tr_args("ride-object-ask", &[("name", own.name().into())]),
                );
                call = self.object_axes(ui, &own);
                ui.add_space(4.0);
                sure = ui.button(self.i18n.tr("ride-object-ask-done")).clicked();
            });
        if sure {
            // Also a guess that was right is remembered.
            call = Some(json!({"nose": own.nose, "top": own.top}));
        }
        if let Some(input) = call {
            self.call("ride.object", input);
        }
        let esc = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        self.ride.ask = open && !sure && !esc;
    }
}

/// A menu of the ride's bar. It stays open while several of its values
/// are changed, and closes at a click beside it or with Esc: closing at
/// every click, as menus do, left no time to type a number.
fn open_menu(ui: &mut Ui, text: String, add: impl FnOnce(&mut Ui)) -> egui::Response {
    MenuButton::new(text)
        .config(MenuConfig::new().close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside))
        .ui(ui, add)
        .0
}
