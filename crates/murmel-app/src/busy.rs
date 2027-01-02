//! The busy indicator in the window (`murmel_busy`, the maintainer's
//! cards of 2026-12-25): a small one beside the pointer while work
//! runs beside the window, a large one in the empty view while a mesh
//! opens. A plain ring is the default; the beer glass is there for those
//! who ask for it (`settings.set_busy`, and Tips and tricks says so). The
//! words, the seconds and Cancel stay in the status bar, which is what a
//! screen reader reads.

use std::sync::atomic::Ordering;

use egui::{Id, LayerId, Order, Rect, RichText, Sense, Ui, vec2};
use murmel_busy::{Job, Look, Shown, Size};
use murmel_engine::settings::Indicator;
use serde_json::json;

use crate::app::MurmelApp;
use crate::style::color;

/// The height of the glass at the pointer and in the empty view, points.
const AT_POINTER: f32 = 34.0;
const IN_VIEW: f32 = 150.0;
/// The glass's place below and right of the pointer's tip.
const OFFSET: egui::Vec2 = vec2(15.0, 17.0);

/// The work the window can wait for. The keys tell [`murmel_busy::Busy`]
/// one from another.
pub(crate) mod work {
    pub const OPENING: &str = "opening";
    pub const CONVERT: &str = "convert";
    pub const BLOCKS: &str = "blocks";
    pub const PREVIEW: &str = "preview";
    pub const STREAMS: &str = "streams";
    pub const CUTS: &str = "cuts";
    pub const CUTTING: &str = "cutting";
    pub const FOEHN: &str = "foehn";
    pub const MOVIE: &str = "movie";
    pub const PICTURE: &str = "picture";
    pub const RANGE: &str = "range";
    pub const HISTORY: &str = "history";
    pub const ACTION: &str = "action";
}

/// `done` of `total` as a progress; unknown until the total is.
fn part(done: usize, total: usize) -> Option<f32> {
    (total > 0).then_some(done as f32 / total as f32)
}

impl MurmelApp {
    /// The work going on beside the window, in the order the status bar
    /// names it, and how far it is where that is known.
    pub(crate) fn busy_job(&self) -> Option<Job> {
        let s = &self.session;
        let job = |key, progress| Some(Job { key, progress });
        if let Some(o) = &self.opening
            && !o.progress.cancelled()
        {
            return job(work::OPENING, o.progress.fraction());
        }
        if let Some(j) = &s.convert_job {
            return job(work::CONVERT, j.progress.fraction());
        }
        if let Some(j) = &s.block_job {
            return job(work::BLOCKS, j.progress.fraction());
        }
        if let Some(j) = &s.preview_job {
            return job(work::PREVIEW, j.progress.fraction());
        }
        if s.probe_blocks.stream_job.is_some() {
            return job(work::STREAMS, None);
        }
        if let Some(j) = &s.probe_blocks.cut_job {
            return job(work::CUTS, part(j.done.load(Ordering::Relaxed), j.blocks));
        }
        if self.cutting() {
            return job(work::CUTTING, None);
        }
        if self.foehn_job.is_some() {
            return job(work::FOEHN, None);
        }
        if let Some(j) = &self.movie_job {
            return job(work::MOVIE, part(j.progress.done(), j.progress.total()));
        }
        if let Some(j) = &self.picture_job {
            return job(work::PICTURE, part(j.progress.done(), j.progress.total()));
        }
        if let Some((done, total)) = self.steps_range.progress() {
            return job(work::RANGE, part(done, total));
        }
        if let Some((done, total)) = self.history.progress() {
            return job(work::HISTORY, part(done, total));
        }
        if self.line.runs() {
            return job(work::ACTION, self.line.fraction());
        }
        None
    }

    /// What the status bar says for the work that has no line of its own
    /// there: it is what the glass at the pointer stands for.
    pub(crate) fn busy_text(&self) -> Option<String> {
        let j = self.busy_job()?;
        let steps = |key: &str, done: usize, total: usize| {
            self.i18n.tr_args(
                key,
                &[("done", (done as i64).into()), ("n", (total as i64).into())],
            )
        };
        match j.key {
            work::CUTTING => Some(self.i18n.tr("flow-space-cutting")),
            work::FOEHN => self.foehn_job.as_ref().map(|j| {
                let s = format!("{:.0}", j.started.elapsed().as_secs_f64());
                self.i18n
                    .tr_args("derived-foehn-running", &[("seconds", s.into())])
            }),
            work::MOVIE => self
                .movie_job
                .as_ref()
                .map(|j| steps("status-movie", j.progress.done(), j.progress.total())),
            work::PICTURE => self.picture_job.as_ref().map(|j| self.traced_so_far(j)),
            work::RANGE => self
                .steps_range
                .progress()
                .map(|(done, total)| steps("status-steps-range", done, total)),
            work::HISTORY => self
                .history
                .progress()
                .map(|(done, total)| steps("status-history", done, total)),
            _ => None,
        }
    }

    /// The status bar for the work of [`Self::busy_text`].
    pub(crate) fn busy_status(&self, ui: &mut Ui, said: &mut Vec<String>) -> bool {
        let Some(text) = self.busy_text() else {
            return false;
        };
        ui.label(RichText::new(&text).small());
        said.push(text);
        true
    }

    /// The work `key` failed or was cancelled: the glass empties.
    pub(crate) fn work_failed(&mut self, key: &'static str) {
        self.busy.failed(self.now, key);
    }

    /// The indicator's colours in the theme shown.
    fn busy_look(&self, dark: bool) -> Look {
        let b = self.session.tokens.busy.colors(dark);
        let p = self.session.tokens.palette(dark);
        Look {
            line: color(b.line),
            glass: color(b.glass),
            inside: color(b.inside),
            handle: color(b.handle),
            dimple: color(b.dimple),
            shine: color(b.shine),
            shadow: color(b.shadow),
            beer: b.beer.map(color),
            red: b.red.map(color),
            foam: color(b.foam),
            foam_shade: color(b.foam_shade),
            ring: color(p.accent),
            ring_track: color(p.line),
            ring_failed: color(p.status_error),
        }
    }

    /// Paint the glass, or the ring, `height` points high with its middle
    /// at `at`.
    pub(crate) fn paint_busy(
        &self,
        painter: &egui::Painter,
        at: egui::Pos2,
        height: f32,
        s: &Shown,
        dark: bool,
    ) {
        self.paint_indicator(self.session.busy.indicator, painter, at, height, s, dark);
    }

    /// The same for the `indicator` named, whichever is chosen.
    pub(crate) fn paint_indicator(
        &self,
        indicator: Indicator,
        painter: &egui::Painter,
        at: egui::Pos2,
        height: f32,
        s: &Shown,
        dark: bool,
    ) {
        let look = self.busy_look(dark);
        match indicator {
            Indicator::Beer => {
                let rect = Rect::from_center_size(at, Size::of_height(height));
                self.glass.borrow_mut().paint(
                    painter,
                    rect,
                    s,
                    &look,
                    self.now,
                    self.session.busy.motion,
                );
            }
            Indicator::Ring => {
                // A ring as wide as the glass reads as heavy as it.
                let rect = Rect::from_center_size(at, vec2(0.65, 0.65) * height);
                murmel_busy::ring(painter, rect, s, &look);
            }
        }
    }

    /// The indicator inside a panel, in `rect`, for work that is named
    /// beside it there.
    pub(crate) fn busy_inline(&self, ui: &Ui, rect: Rect, progress: Option<f32>) {
        let motion = self.session.busy.motion;
        let s = Shown::inline(progress, self.now, motion);
        let dark = self.dark(ui.ctx());
        self.paint_busy(ui.painter(), rect.center(), rect.height(), &s, dark);
        if motion {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs_f64(
                    murmel_busy::FRAME_SECONDS,
                ));
        }
    }

    /// The large indicator in the view, above the words that name the
    /// mesh being opened, while nothing else is shown there. A right
    /// click on it offers the other indicator.
    pub(crate) fn busy_in_view(&mut self, ui: &mut Ui, rect: Rect, dark: bool) {
        if self.busy.work() == Some(work::OPENING) {
            self.busy_large = !self.session.has_scene();
        }
        if !self.busy_large {
            return;
        }
        let Some(s) = self.busy.shown(self.now) else {
            if self.busy.work().is_none() {
                self.busy_large = false;
            }
            return;
        };
        let at = rect.center() - vec2(0.0, IN_VIEW / 2.0 + 24.0);
        self.paint_busy(&ui.painter_at(rect), at, IN_VIEW, &s, dark);
        let area = Rect::from_center_size(at, Size::of_height(IN_VIEW));
        let r = ui.interact(area, Id::unique("busy-large"), Sense::click());
        let name = self.i18n.tr("busy-name");
        r.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::ProgressIndicator, true, name.clone())
        });
        let mut chosen = None;
        r.context_menu(|ui| {
            for i in Indicator::ALL {
                let label = self.i18n.tr(&format!("settings-busy-{}", i.key()));
                if ui.radio(self.session.busy.indicator == i, label).clicked() {
                    chosen = Some(i);
                    ui.close();
                }
            }
        });
        if let Some(i) = chosen {
            self.call("settings.set_busy", json!({ "indicator": i }));
        }
    }

    /// Follow the work, paint the small indicator beside the pointer, and
    /// wake the window for the next picture. The last thing of a frame,
    /// so it knows the work that ended in it.
    pub(crate) fn follow_busy(&mut self, ctx: &egui::Context) {
        self.busy.motion = self.session.busy.motion;
        self.busy.follow(self.now, self.busy_job());
        if let Some(s) = self.busy.next(self.now) {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(s));
        }
        let Some(s) = self.busy.shown(self.now).filter(|_| !self.busy_large) else {
            return;
        };
        // Not while a button is held: a drag needs its eyes free.
        let Some(tip) = ctx.input(|i| i.pointer.hover_pos().filter(|_| !i.pointer.any_down()))
        else {
            return;
        };
        let size = Size::of_height(AT_POINTER);
        let screen = ctx.content_rect();
        let mut min = tip + OFFSET;
        // At the right and lower edge it changes sides.
        if min.x + size.x > screen.right() {
            min.x = tip.x - 4.0 - size.x;
        }
        if min.y + size.y > screen.bottom() {
            min.y = tip.y - 4.0 - size.y;
        }
        let painter = ctx.layer_painter(LayerId::new(Order::Foreground, Id::unique("busy-small")));
        self.paint_busy(&painter, min + size / 2.0, AT_POINTER, &s, self.dark(ctx));
    }

    /// Settings ▸ Busy indicator: the beer glass or the ring, and whether
    /// it moves.
    pub(crate) fn busy_settings(&mut self, ui: &mut Ui) {
        self.settings_heading(ui, "settings-busy");
        ui.horizontal(|ui| {
            for i in Indicator::ALL {
                let label = self.i18n.tr(&format!("settings-busy-{}", i.key()));
                if ui.radio(self.session.busy.indicator == i, label).clicked() {
                    self.call("settings.set_busy", json!({ "indicator": i }));
                }
            }
            let mut m = self.session.busy.motion;
            if ui
                .checkbox(&mut m, self.i18n.tr("settings-busy-motion"))
                .changed()
            {
                self.call("settings.set_busy", json!({ "motion": m }));
            }
        });
    }
}
