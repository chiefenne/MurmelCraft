//! Recording a flight in the window (docs/streamline-ride.md): Shift + R
//! starts it, the view is then flown by mouse, keys or SpaceMouse as
//! always, and Shift + R, Esc or Stop ends it. Where the view was looked
//! at from and how, frame by frame, goes to `route.record` once at the
//! end, so a recording is one undo step. What was recorded is kept until
//! its path changes, so that Smoothing can be set afterwards.

use std::path::PathBuf;

use egui::{Role, Sense, Ui, WidgetInfo, vec2};
use murmel_engine::Camera;
use murmel_engine::defaults::Kind;
use murmel_engine::route::Route;
use murmel_engine::route_record::{MAX_SECONDS, MAX_SMOOTH, Recording};
use serde_json::{Value, json};

use crate::app::MurmelApp;
use crate::style::color;

type Call = (&'static str, Value);

/// The time between two places taken.
const STEP: f64 = 1.0 / 30.0;

/// A flight as it was flown.
#[derive(Clone, Debug, Default, PartialEq)]
struct Track {
    places: Vec<[f64; 3]>,
    aims: Vec<[f64; 3]>,
    seconds: Vec<f64>,
}

impl Track {
    fn lasts(&self) -> f64 {
        self.seconds.last().copied().unwrap_or_default()
    }

    fn add(&mut self, t: f64, place: [f64; 3], aim: [f64; 3]) {
        // A window that shows nothing new draws no frames: until just
        // before this one the view stood where it was.
        if let (Some(p), Some(a)) = (self.places.last(), self.aims.last())
            && t - self.lasts() > 2.5 * STEP
        {
            let (p, a) = (*p, *a);
            self.places.push(p);
            self.aims.push(a);
            self.seconds.push(t - STEP);
        }
        self.places.push(place);
        self.aims.push(aim);
        self.seconds.push(t);
    }

    fn moved(&self) -> bool {
        self.places.windows(2).any(|w| w[0] != w[1])
    }
}

/// A recording under way.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Recorder {
    began: f64,
    now: f64,
    /// The model it flies through; another one ends it.
    model: Option<PathBuf>,
    track: Track,
}

/// A flight recorded, and the path made of it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Recorded {
    route: usize,
    points: Vec<[f64; 3]>,
    smooth_s: f64,
    track: Track,
}

impl MurmelApp {
    /// The file of the model shown; the steps of a series are one.
    fn recorded_model(&self) -> Option<PathBuf> {
        let mesh = self.session.mesh.as_ref();
        mesh.filter(|_| self.session.series.is_none())
            .map(|m| m.path.clone())
    }

    /// Shift + R: record from now on, or end the recording.
    pub(crate) fn toggle_record(&mut self) {
        if self.route.recorder.is_some() {
            self.end_record();
            return;
        }
        if self.session.riding.is_some() {
            self.call("ride.end", json!({}));
        }
        self.route.recorder = Some(Recorder {
            began: self.now,
            now: self.now,
            model: self.recorded_model(),
            track: Track::default(),
        });
    }

    /// Take the view as it is drawn now, `cam`, while recording. Called
    /// once per frame.
    pub(crate) fn record_view(&mut self, ui: &Ui, cam: &Camera) {
        let model = self.recorded_model();
        let Some(r) = &mut self.route.recorder else {
            return;
        };
        if r.model != model {
            self.route.recorder = None;
            return;
        }
        r.now = self.now;
        let t = self.now - r.began;
        if r.track.places.is_empty() || t - r.track.lasts() >= STEP - 1e-6 {
            let aim = (-cam.to_eye()).into();
            r.track.add(t.min(MAX_SECONDS), cam.eye().into(), aim);
        }
        if t >= MAX_SECONDS {
            self.end_record();
        }
        // The seconds count on while the view stands still.
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(200));
    }

    /// End the recording, if there is one, and make a path of it.
    pub(crate) fn end_record(&mut self) {
        let Some(r) = self.route.recorder.take() else {
            return;
        };
        if !r.track.moved() {
            self.notice = Some(self.i18n.tr("route-record-still"));
            return;
        }
        let empty = self
            .route_shown()
            .filter(|k| self.session.display.routes[*k].points.is_empty());
        let input = match empty {
            Some(k) => json!({"route": k + 1}),
            None => json!({"new": true}),
        };
        self.make_recorded(r.track, input);
    }

    /// Call `route.record` with `track` and `also`, and show the path.
    fn make_recorded(&mut self, track: Track, also: Value) {
        let mut input = json!({
            "places": track.places,
            "aims": track.aims,
            "seconds": track.seconds,
        });
        if let (Some(o), Some(a)) = (input.as_object_mut(), also.as_object()) {
            o.extend(a.clone());
        }
        self.call_then("route.record", input, move |app, e| {
            let Some(k) = e.result["route"]["route"].as_u64() else {
                return;
            };
            let k = k as usize - 1;
            if !app.route.open {
                app.open_route();
            }
            app.route.which = k;
            app.route.recorded = app.session.display.routes.get(k).map(|r| Recorded {
                route: k,
                points: r.points.clone(),
                smooth_s: e.result["recording"]["smooth_s"]
                    .as_f64()
                    .unwrap_or_default(),
                track,
            });
        });
    }

    /// The status bar's hint while recording.
    pub(crate) fn record_hint(&self) -> Option<String> {
        self.route.recorder.as_ref()?;
        Some(self.i18n.tr_args(
            "route-record-hint",
            &[("stop", self.key_or_none("window.route_record").into())],
        ))
    }

    fn recording_text(&self) -> Option<String> {
        let r = self.route.recorder.as_ref()?;
        let s = (r.now - r.began).floor() as i64;
        Some(
            self.i18n
                .tr_args("route-recording", &[("seconds", s.into())]),
        )
    }

    /// The red dot over the view while recording, with Stop.
    pub(crate) fn record_badge(&mut self, ctx: &egui::Context) {
        let Some(text) = self.recording_text() else {
            return;
        };
        let red = color(self.palette(ctx).status_error);
        let at = self.viewport_rect.center_top() + vec2(0.0, 14.0);
        let mut stop = false;
        egui::Area::new(egui::Id::unique("flight-recording"))
            .order(egui::Order::Middle)
            .pivot(egui::Align2::CENTER_TOP)
            .fixed_pos(at)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
                        ui.painter().circle_filled(r.center(), 5.0, red);
                        ui.label(text);
                        let b = ui.button(self.i18n.tr("route-record-stop"));
                        stop = b
                            .on_hover_text(self.i18n.tr("route-record-stop-tip"))
                            .clicked();
                    });
                });
            });
        if stop {
            self.end_record();
        }
    }

    /// The window's row: Record, and for a path just recorded how much of
    /// the hand is smoothed out. True when recording was asked for.
    pub(crate) fn route_record_row(
        &self,
        ui: &mut Ui,
        own: Option<&Route>,
        calls: &mut Vec<Call>,
    ) -> bool {
        let mut record = false;
        ui.horizontal(|ui| {
            let going = self.route.recorder.is_some();
            let b = ui.add_enabled(!going, egui::Button::new(self.i18n.tr("route-record")));
            record = self
                .tip(b, "window.route_record")
                .on_hover_text(self.i18n.tr("route-record-tip"))
                .clicked();
            let (Some(k), Some(r), Some(f)) = (self.route_shown(), own, &self.route.recorded)
            else {
                return;
            };
            if f.route != k || r.points != f.points || r.shape.is_some() || going {
                return;
            }
            ui.label(self.i18n.tr_args(
                "route-record-of",
                &[("seconds", (f.track.lasts().round() as i64).into())],
            ));
            let name = self.i18n.tr("default-route_record-smooth_s");
            let l = ui.label(&name);
            let mut v = f.smooth_s;
            let s = ui.add(
                egui::DragValue::new(&mut v)
                    .range(0.0..=MAX_SMOOTH)
                    .speed(0.01)
                    .max_decimals(2)
                    .suffix(" s"),
            );
            s.widget_info(|| WidgetInfo::labeled(Role::SpinButton, true, name.clone()));
            let s = s.on_hover_text(self.i18n.tr("route-record-smooth-tip"));
            if s.changed() {
                calls.push((SMOOTH, json!({ "smooth_s": v })));
            }
            for x in [&s, &l] {
                x.context_menu(|ui| {
                    let save = json!({"kind": "route_record", "values": Recording { smooth_s: v }});
                    if let Some(c) =
                        self.kind_default_entries(ui, Kind::RouteRecord, "smooth_s", save)
                    {
                        calls.push(c);
                    }
                });
            }
        });
        record
    }

    /// Smooth the flight recorded last over `smooth_s` seconds instead.
    pub(crate) fn smooth_recorded(&mut self, smooth_s: f64) {
        if let Some(f) = self.route.recorded.clone() {
            let also = json!({"route": f.route + 1, "smooth_s": smooth_s});
            self.make_recorded(f.track, also);
        }
    }
}

/// What the row asks the window for: not a call as it stands, for the
/// places are too many to copy on each frame.
pub(crate) const SMOOTH: &str = "route.record";
