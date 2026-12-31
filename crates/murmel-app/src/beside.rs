//! Slow actions beside the window (the maintainer's card of 2026-12-25:
//! "slow actions move beside the window, slowest first, each with
//! Cancel"). A call that would hold the window for long runs on a copy of
//! the session on a thread of its own; the window goes on drawing the
//! session as it was, turns and zooms, and takes the copy once the call
//! is done ([`murmel_engine::Session::adopt`]).
//!
//! The order of the calls never changes: while one runs, and while others
//! wait, every further call waits behind them, but for the ones that only
//! move the view ([`moves_the_view`]). A caller that needs its result at
//! once ([`MurmelApp::call_now`]) waits for the line to end first, as the
//! window did before. An agent and the chat get their answer when their
//! call is done.
//!
//! Cancel drops the call that runs: the session was never touched, so the
//! window is as it was before it. The thread stops at its next check, and
//! what it made is dropped with its copy.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use egui::{Key, Modifiers, RichText, Role, Ui, WidgetInfo};
use murmel_engine::Session;
use murmel_engine::journal::Mark;
use murmel_mesh::profile::{self, Progress};
use murmel_tools::{Diagnostic, Envelope};
use serde_json::Value;

use crate::app::MurmelApp;
use crate::busy::work;

/// Calls that draw the scene again go beside the window from this many
/// cells and boundary faces on: about a quarter of a second for the
/// quickest of them on a small computer.
pub(crate) const SLOW_CELLS: usize = 200_000;
/// A file to read or a surface to work through counts one cell for this
/// many bytes.
const BYTES_PER_CELL: u64 = 100;
/// A byte of a STEP file takes about as long as this many bytes of a mesh.
const STEP_WEIGHT: u64 = 32;

/// The calls that go beside the window when the mesh is large. The others
/// are quick, write files, or show their result as you drag through a
/// preview of their own.
const SLOW: &[&str] = &[
    "stream.set",
    "iso.set",
    "slice.set",
    "surface.set",
    "arrows.set",
    "display.color_by",
    "field.derive",
    "field.calculate",
    "field.style",
    "region.set",
    "region.clear",
    "clip.set",
    "clip.clear",
    "display.visibility",
    "display.threshold",
    "display.explode",
    "geometry.add",
    "geometry.set",
    "ride.object",
    "flow.propose",
    "step.set_resolution",
    "edge.detect",
    "edge.propose",
    "heal.check",
    "heal.repair",
    "solid.set",
    "journal.undo",
    "journal.redo",
];

/// Whose exact cut follows a preview while the mouse drags: these stay in
/// the window until the button is released.
const DRAGGED: &[&str] = &["slice.set", "iso.set", "region.set"];

/// The calls that move the view, look at what is under the pointer or do
/// only the window's own things: they run at once, whatever waits.
pub(crate) fn moves_the_view(tool: &str) -> bool {
    (tool.starts_with("view.") && tool != "view.screenshot")
        || tool.starts_with("chat.")
        || tool.ends_with(".hover")
        || tool.ends_with(".at")
        || matches!(tool, "journal.group" | "system.info" | "system.commands")
}

/// What the window does with the result of a call once it is there.
type Then = Box<dyn FnOnce(&mut MurmelApp, &Envelope)>;

/// Who waits for the end of a call.
pub(crate) enum Reply {
    Nobody,
    /// The window itself ([`MurmelApp::call_then`]).
    Window(Then),
    /// An agent over the live bridge.
    Agent(murmel_tools::live::Job),
    /// The chat.
    Chat {
        outcome: mpsc::Sender<murmel_chat::Outcome>,
        cancel: Arc<AtomicBool>,
        progress: Arc<Mutex<String>>,
    },
}

/// A call that waits for its turn.
struct Waiting {
    tool: String,
    input: Value,
    reply: Reply,
}

/// The call that runs beside the window.
struct Running {
    tool: String,
    reply: Reply,
    mark: Mark,
    before: murmel_engine::Camera,
    /// The undo steps before it, for the chat.
    steps: usize,
    progress: Arc<Progress>,
    started: Instant,
    done: mpsc::Receiver<(Envelope, Session)>,
}

/// The call beside the window and those behind it.
#[derive(Default)]
pub(crate) struct Line {
    running: Option<Running>,
    waiting: VecDeque<Waiting>,
    /// Holds the next call beside the window until something comes.
    #[cfg(test)]
    gate: Option<mpsc::Receiver<()>>,
}

impl Line {
    /// Whether nothing runs or waits.
    pub(crate) fn is_empty(&self) -> bool {
        self.running.is_none() && self.waiting.is_empty()
    }

    pub(crate) fn runs(&self) -> bool {
        self.running.is_some()
    }

    /// How far the call is, where it says so.
    pub(crate) fn fraction(&self) -> Option<f32> {
        self.running.as_ref()?.progress.fraction()
    }
}

/// The names given in `input`: two calls that set the same things of the
/// same item differ only in the values. A file to read is one of its own.
fn same_things(a: &Value, b: &Value) -> bool {
    let (Some(a), Some(b)) = (a.as_object(), b.as_object()) else {
        return false;
    };
    let named = |k: &str| {
        matches!(
            k,
            "stream" | "iso" | "slice" | "region" | "geometry" | "field" | "route" | "point"
        )
    };
    !a.contains_key("new")
        && !a.contains_key("path")
        && a.keys().eq(b.keys())
        && a.iter().all(|(k, v)| !named(k) || b.get(k) == Some(v))
}

impl MurmelApp {
    /// Whether `tool` would hold the window for long now.
    fn slow(&self, tool: &str, input: &Value) -> bool {
        // A plane that slides shows the preview at once and is no wait.
        let slides = tool == "clip.set" && input.get("offset").is_some();
        if !SLOW.contains(&tool) || slides || (self.dragging && DRAGGED.contains(&tool)) {
            return false;
        }
        let file = input["path"]
            .as_str()
            .filter(|_| matches!(tool, "geometry.add" | "ride.object"));
        // Only reading its file takes long.
        if tool == "ride.object" && file.is_none() {
            return false;
        }
        let read = file.map_or(0, |p| {
            let p = std::path::Path::new(p);
            let bytes = std::fs::metadata(p).map_or(0, |m| m.len());
            let step = murmel_mesh::step::is_step(p);
            bytes * if step { STEP_WEIGHT } else { 1 } / BYTES_PER_CELL
        });
        let mesh = self
            .session
            .mesh
            .as_ref()
            .map_or(0, |m| m.mesh.cell_count() + m.mesh.boundary.len());
        read as usize + mesh >= self.slow_cells
    }

    /// Put the call in the line when it is slow or must wait for others;
    /// false: the caller runs it now.
    fn line_up(&mut self, tool: &str, input: &Value, reply: Reply) -> Result<(), Reply> {
        if moves_the_view(tool) || (self.line.is_empty() && !self.slow(tool, input)) {
            return Err(reply);
        }
        // A slider gives a value each frame: the last one is what counts.
        if let Some(last) = self.line.waiting.back_mut()
            && last.tool == tool
            && matches!((&last.reply, &reply), (Reply::Nobody, Reply::Nobody))
            && same_things(&last.input, input)
            // Each click adds a point; only a drag of one is a slider.
            && (tool != "route.point" || input["point"].is_number())
        {
            last.input = input.clone();
            return Ok(());
        }
        self.line.waiting.push_back(Waiting {
            tool: tool.into(),
            input: input.clone(),
            reply,
        });
        self.next_in_line();
        Ok(())
    }

    /// Run a tool from the interface; errors go to the status bar. `None`
    /// also while the call runs beside the window or waits: a caller that
    /// needs the result takes [`MurmelApp::call_now`].
    pub(crate) fn call(&mut self, tool: &str, input: Value) -> Option<Value> {
        match self.line_up(tool, &input, Reply::Nobody) {
            Ok(()) => None,
            Err(_) => self.call_now(tool, input),
        }
    }

    /// Run a tool and give its result, after every call before it.
    pub(crate) fn call_now(&mut self, tool: &str, input: Value) -> Option<Value> {
        let e = self.call_envelope(tool, input);
        e.ok().then_some(e.result)
    }

    /// Run a tool and then `then` with its envelope, now or once the call
    /// is done.
    pub(crate) fn call_then(
        &mut self,
        tool: &str,
        input: Value,
        then: impl FnOnce(&mut MurmelApp, &Envelope) + 'static,
    ) {
        if let Err(Reply::Window(then)) = self.line_up(tool, &input, Reply::Window(Box::new(then)))
        {
            let e = self.call_envelope(tool, input);
            then(self, &e);
        }
    }

    /// Run an agent's call and answer it, now or once it is done.
    pub(crate) fn call_for_agent(&mut self, job: murmel_tools::live::Job, input: Value) {
        let tool = job.tool.clone();
        if let Err(Reply::Agent(job)) = self.line_up(&tool, &input, Reply::Agent(job)) {
            // As over the headless server, the settings tools change this
            // window only and never write the person's files (SET001).
            let dir = self.session.config_dir.take();
            let e = self.call_envelope(&tool, input);
            if self.session.config_dir.is_none() {
                self.session.config_dir = dir;
            }
            job.answer(e.to_json());
        }
    }

    /// The chat's call beside the window, when it is one that waits or is
    /// slow.
    pub(crate) fn call_for_chat(
        &mut self,
        tool: &str,
        input: &Value,
    ) -> Option<murmel_chat::Deferred> {
        murmel_tools::find(tool)?;
        // What gives a picture or a file is asked for as before.
        if !SLOW.contains(&tool) {
            return None;
        }
        let (tx, rx) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let progress = Arc::new(Mutex::new(String::new()));
        let reply = Reply::Chat {
            outcome: tx,
            cancel: cancel.clone(),
            progress: progress.clone(),
        };
        self.line_up(tool, input, reply).ok()?;
        Some(murmel_chat::Deferred {
            outcome: rx,
            progress,
            cancel,
        })
    }

    /// Run the calls at the head of the line: the quick ones here, a slow
    /// one beside the window once the session waits for nothing else.
    fn next_in_line(&mut self) {
        while self.line.running.is_none()
            && let Some(next) = self.line.waiting.front()
        {
            let slow = self.slow(&next.tool, &next.input);
            if slow && !self.session.quiet() {
                return;
            }
            let Some(w) = self.line.waiting.pop_front() else {
                return;
            };
            if slow {
                self.run_beside(w);
            } else {
                self.run_here(w);
            }
        }
    }

    fn run_here(&mut self, w: Waiting) {
        let dir = match &w.reply {
            Reply::Agent(_) => self.session.config_dir.take(),
            _ => None,
        };
        let steps = self.session.journal.undo.len();
        let e = self.run_envelope(&w.tool, w.input);
        if dir.is_some() && self.session.config_dir.is_none() {
            self.session.config_dir = dir;
        }
        self.answer(w.reply, &e, steps);
    }

    fn run_beside(&mut self, w: Waiting) {
        let mut copy = self.session.clone();
        if matches!(w.reply, Reply::Agent(_)) {
            copy.config_dir = None;
        }
        let progress = Arc::new(Progress::default());
        let (watched, tool, input) = (progress.clone(), w.tool.clone(), w.input);
        let (tx, rx) = mpsc::channel();
        #[cfg(test)]
        let gate = self.line.gate.take();
        std::thread::spawn(move || {
            #[cfg(test)]
            if let Some(g) = gate {
                let _ = g.recv();
            }
            let e = profile::watch(watched, || murmel_tools::call(&tool, input, &mut copy));
            let _ = tx.send((e, copy));
        });
        self.line.running = Some(Running {
            tool: w.tool,
            reply: w.reply,
            mark: self.session.mark(),
            before: self.session.camera.clone(),
            steps: self.session.journal.undo.len(),
            progress,
            started: Instant::now(),
            done: rx,
        });
    }

    /// Give the result of a call to who waits for it.
    fn answer(&mut self, reply: Reply, e: &Envelope, steps: usize) {
        match reply {
            Reply::Nobody => {}
            Reply::Window(then) => then(self, e),
            Reply::Agent(job) => job.answer(e.to_json()),
            Reply::Chat { outcome, .. } => {
                let now = self.session.journal.undo.len();
                let step = (now > steps).then_some(now);
                let _ = outcome.send(murmel_tools::chat::outcome(e, None, step));
            }
        }
    }

    /// Take the result of the call beside the window.
    fn finish(&mut self, r: Running, e: Envelope, done: Session) {
        if e.ok() {
            self.session.adopt(done, &r.mark);
        } else {
            self.work_failed(work::ACTION);
        }
        let e = self.after_call(&r.tool, &r.before, e);
        self.answer(r.reply, &e, r.steps);
    }

    /// Look whether the call beside the window is done, and go on with
    /// the next.
    pub(crate) fn poll_line(&mut self, ctx: &egui::Context) {
        self.dragging = ctx.input(|i| i.pointer.any_down());
        if self.line.is_empty() {
            return;
        }
        ctx.request_repaint_after(Duration::from_millis(50));
        if let Some(r) = self.line.running.take() {
            if let Reply::Chat {
                cancel, progress, ..
            } = &r.reply
            {
                if let (Some(f), Ok(mut p)) = (r.progress.fraction(), progress.lock()) {
                    *p = format!("{:.0}% {}", 100.0 * f, r.tool);
                }
                if cancel.load(Ordering::Relaxed) {
                    self.line.running = Some(r);
                    self.cancel_action();
                    return;
                }
            }
            match r.done.try_recv() {
                Ok((e, done)) => self.finish(r, e, done),
                Err(mpsc::TryRecvError::Empty) => self.line.running = Some(r),
                Err(mpsc::TryRecvError::Disconnected) => self.stopped(r),
            }
        }
        self.next_in_line();
    }

    /// The thread ended without a result: nothing changed here, and who
    /// waits is told so.
    fn stopped(&mut self, r: Running) {
        self.work_failed(work::ACTION);
        let version = murmel_tools::find(&r.tool).map_or(0, |t| t.version);
        let d = Diagnostic::new("TOOL004", format!("{} stopped unexpectedly", r.tool));
        let e = self.after_call(&r.tool, &r.before, Envelope::failed(&r.tool, version, d));
        self.answer(r.reply, &e, r.steps);
    }

    /// Wait for every call in the line, for one that needs its result.
    pub(crate) fn wait_for_line(&mut self) {
        while !self.line.is_empty() {
            if let Some(r) = self.line.running.take() {
                match r.done.recv() {
                    Ok((e, done)) => self.finish(r, e, done),
                    Err(_) => self.stopped(r),
                }
            } else {
                // What the session itself waits for, it takes now.
                self.session.settle();
                if let Some(w) = self.line.waiting.pop_front() {
                    self.run_here(w);
                }
            }
        }
    }

    /// Drop the call that runs beside the window; the session is as it
    /// was before it. Those behind it go on.
    pub(crate) fn cancel_action(&mut self) {
        let Some(r) = self.line.running.take() else {
            return;
        };
        r.progress.cancel();
        self.work_failed(work::ACTION);
        let version = murmel_tools::find(&r.tool).map_or(0, |t| t.version);
        let d = Diagnostic::new("TOOL003", format!("{} was cancelled in the window", r.tool));
        self.answer(r.reply, &Envelope::failed(&r.tool, version, d), r.steps);
    }

    /// Esc cancels the call beside the window.
    pub(crate) fn escape_action(&mut self, ctx: &egui::Context) {
        if self.line.runs()
            && !ctx.text_edit_focused()
            && self.palette.is_none()
            && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            self.cancel_action();
        }
    }

    /// What the window says of the call beside it: its name, how far it
    /// is where it says so, the seconds and how many wait behind it.
    pub(crate) fn action_text(&self) -> Option<String> {
        let r = self.line.running.as_ref()?;
        let tool = murmel_tools::find(&r.tool)?;
        let seconds = format!("{:.1}", r.started.elapsed().as_secs_f64());
        Some(self.i18n.tr_args(
            "status-action",
            &[
                ("action", self.i18n.tr(tool.label_key).into()),
                ("seconds", seconds.into()),
                ("waiting", self.line.waiting.len().into()),
            ],
        ))
    }

    /// The status bar while a call runs beside the window: what it says
    /// and Cancel.
    pub(crate) fn action_status(&mut self, ui: &mut Ui, said: &mut Vec<String>) -> bool {
        let Some(text) = self.action_text() else {
            return false;
        };
        let cancel = self.i18n.tr("status-loading-cancel");
        let tip = self.i18n.tr("status-action-cancel-tip");
        let b = ui.small_button(&cancel).on_hover_text(&tip);
        let name = format!("{cancel}. {tip}");
        b.widget_info(|| WidgetInfo::labeled(Role::Button, true, name.clone()));
        if b.clicked() {
            self.cancel_action();
        }
        ui.label(RichText::new(&text).small());
        said.push(text);
        true
    }
}

#[cfg(test)]
mod tests {
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable as _;
    use murmel_engine::{ColorBy, RenderMode};
    use serde_json::json;
    use std::sync::mpsc;

    use crate::app::MurmelApp;

    /// The window with the channel open, every slow call beside it.
    fn window() -> Harness<'static, MurmelApp> {
        let mut h = Harness::builder()
            .with_size(egui::vec2(1440.0, 900.0))
            .build_eframe(|cc| {
                let mut app = MurmelApp::new(cc, None).unwrap();
                app.session.config_dir = None;
                app.bridge_path = None;
                app.open_path(
                    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                        .join("../../test-fixtures/channel/foehncraft.vtu"),
                );
                app.slow_cells = 0;
                app
            });
        h.run_steps(3);
        h
    }

    /// Hold the next call beside the window until the sender sends.
    fn hold(h: &mut Harness<'_, MurmelApp>) -> mpsc::Sender<()> {
        let (tx, rx) = mpsc::channel();
        h.state_mut().line.gate = Some(rx);
        tx
    }

    /// Run the window until nothing runs or waits.
    fn until_done(h: &mut Harness<'_, MurmelApp>) {
        let start = std::time::Instant::now();
        while !h.state().line.is_empty() {
            assert!(start.elapsed().as_secs() < 60, "the line never ended");
            std::thread::sleep(std::time::Duration::from_millis(5));
            h.run_steps(1);
        }
        h.run_steps(1);
    }

    fn undo_steps(h: &Harness<'_, MurmelApp>) -> Vec<String> {
        let j = &h.state().session.journal;
        j.undo.iter().map(|s| s.tool.clone()).collect()
    }

    /// Invariant: a slow call runs beside the window: the scene stays as
    /// it was, the view turns, the status bar names the action with a
    /// Cancel, a further call waits, and once the first is done both are
    /// in place in the order they were made, the turning after the call
    /// it came after. A call that needs its result waits for the line.
    /// Breaks when a quick call overtakes a slow one, when the window's
    /// view jumps back, or when the copy is never taken.
    #[test]
    fn slow_calls_run_beside_the_window_in_order() {
        let mut h = window();
        let colored = h.state().session.display.color_by;
        assert_ne!(colored, ColorBy::Quality);
        let go = hold(&mut h);
        let app = h.state_mut();
        assert!(
            app.call("display.color_by", json!({"by": "quality"}))
                .is_none()
        );
        assert!(
            app.call("display.render_mode", json!({"mode": "shaded"}))
                .is_none()
        );
        let camera = app.session.camera.clone();
        assert!(app.call("view.orbit", json!({"yaw_deg": 20.0})).is_some());
        assert_ne!(app.session.camera, camera, "the view turns meanwhile");
        let turned = app.session.camera.clone();
        h.run_steps(4);
        assert_eq!(h.state().session.display.color_by, colored);
        let text = h.state().action_text().unwrap();
        assert!(text.contains("1 more waits"), "{text}");
        assert!(h.state().busy.shown(h.state().now).is_some(), "the glass");
        go.send(()).unwrap();
        until_done(&mut h);
        let s = &h.state().session;
        assert_eq!(s.display.color_by, ColorBy::Quality);
        assert_eq!(s.display.render_mode, RenderMode::Shaded);
        assert_eq!(s.camera, turned);
        assert_eq!(
            undo_steps(&h),
            ["display.color_by", "view.orbit", "display.render_mode"]
        );
        assert!(h.state().error.is_none(), "{:?}", h.state().error);

        // one that needs its result comes after what it follows
        let app = h.state_mut();
        app.call("display.color_by", json!({"by": "patch"}));
        assert!(app.call_now("mesh.info", json!({})).is_some());
        assert!(app.line.is_empty());
        assert_eq!(app.session.display.color_by, ColorBy::Patch);
    }

    /// Invariant: Cancel (the button and Esc) leaves the session as it
    /// was before the call, empties the glass and lets the next call run;
    /// a call that fails says why. The chat gets its answer when its call
    /// is done, or TOOL003 when it was cancelled. Breaks when a cancelled
    /// call still comes into the window, or the chat waits forever.
    #[test]
    fn a_cancelled_call_changes_nothing() {
        let mut h = window();
        let before = h.state().session.display.color_by;
        for esc in [true, false] {
            let go = hold(&mut h);
            let app = h.state_mut();
            app.call("display.color_by", json!({"by": "quality"}));
            app.call("display.render_mode", json!({"mode": "shaded"}));
            h.run_steps(4);
            if esc {
                h.key_press(egui::Key::Escape);
            } else {
                h.get_by_label(
                    "Cancel. Stop this action; everything stays as it was before it (Esc)",
                )
                .click();
            }
            h.run_steps(1);
            let _ = go.send(());
            assert!(h.state().busy.draining(h.state().now), "esc {esc}");
            until_done(&mut h);
            assert_eq!(h.state().session.display.color_by, before);
            let mode = h.state().session.display.render_mode;
            assert_eq!(mode, RenderMode::Shaded, "the next one ran");
            h.run_steps(8);
        }

        let app = h.state_mut();
        app.call(
            "display.color_by",
            json!({"by": "field", "field": "nothing"}),
        );
        until_done(&mut h);
        assert!(h.state().error.is_some());

        let ask = json!({"by": "quality"});
        let app = h.state_mut();
        let d = app.call_for_chat("display.color_by", &ask).unwrap();
        until_done(&mut h);
        let o = d.outcome.try_recv().unwrap();
        assert!(o.ok && o.step.is_some(), "{o:?}");
        let go = hold(&mut h);
        let ask = json!({"by": "patch"});
        let d = h
            .state_mut()
            .call_for_chat("display.color_by", &ask)
            .unwrap();
        d.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        until_done(&mut h);
        drop(go);
        let o = d.outcome.try_recv().unwrap();
        assert!(!o.ok, "{o:?}");
        assert_eq!(h.state().session.display.color_by, ColorBy::Quality);
    }

    /// Invariant (card of 2026-12-30): several files picked at once are
    /// each added, in their order, also while the first is still read, and
    /// in an empty view all of them are framed. Breaks when waiting
    /// files replace one another as a slider's values do.
    #[test]
    fn several_geometries_at_once_are_all_added() {
        let mut h = Harness::builder()
            .with_size(egui::vec2(1440.0, 900.0))
            .build_eframe(|cc| {
                let mut app = MurmelApp::new(cc, None).unwrap();
                app.session.config_dir = None;
                app.bridge_path = None;
                app.slow_cells = 0;
                app
            });
        h.run_steps(3);
        let stl = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-fixtures/stl");
        let names = ["box-binary.stl", "cylinder.stl", "box-named.stl"];
        let go = hold(&mut h);
        h.state_mut()
            .add_geometries(&names.map(|n| stl.join(n)), false);
        go.send(()).unwrap();
        until_done(&mut h);
        let app = h.state_mut();
        assert!(app.error.is_none(), "{:?}", app.error);
        let added: Vec<String> = app.session.display.added.iter().map(|g| g.name()).collect();
        assert_eq!(added, names);
        assert_eq!(undo_steps(&h), ["geometry.add"; 3]);
        let framed = h.state().session.camera.target;
        h.state_mut().call("view.fit", json!({}));
        let fit = h.state().session.camera.target;
        assert!(
            (0..3).all(|k| (framed[k] - fit[k]).abs() < 1e-6),
            "{framed:?} {fit:?}"
        );

        // too many: as many as there is room for, and a word about it
        let many = vec![stl.join(names[0]); 20];
        h.state_mut().add_geometries(&many, true);
        until_done(&mut h);
        assert_eq!(h.state().session.display.added.len(), 16);
        assert!(h.state().error.is_some());
    }

    /// Invariant: what a slider asks for while a call runs is one call,
    /// the last value; another item's or another setting's is not
    /// swallowed. Breaks when a drag queues a call for every frame.
    #[test]
    fn a_slider_waits_with_its_last_value() {
        use super::same_things;
        let set = |n: u32, v: f64| json!({"iso": n, "value": v});
        assert!(same_things(&set(1, 0.2), &set(1, 0.3)));
        assert!(!same_things(&set(1, 0.2), &set(2, 0.3)));
        assert!(!same_things(
            &set(1, 0.2),
            &json!({"iso": 1, "opacity": 0.5})
        ));
        let new = json!({"new": true});
        assert!(!same_things(&new, &new));
        let file = |p: &str| json!({"path": p, "scenery": false});
        assert!(!same_things(&file("a.stl"), &file("b.stl")));
    }

    /// How long the window would stand still for each call, on a mesh of
    /// your own (not a check): the list of slow calls comes from here.
    /// The first line is the copy of the session, which every call beside
    /// the window costs.
    #[test]
    #[ignore = "timing: needs MURMEL_SLOW_MESH, a mesh file with fields"]
    fn how_long_the_calls_take() {
        let mut h = window();
        let app = h.state_mut();
        app.slow_cells = usize::MAX;
        let mesh = std::env::var("MURMEL_SLOW_MESH").unwrap();
        assert!(app.call_now("mesh.open", json!({"path": mesh})).is_some());
        let start = std::time::Instant::now();
        let copy = app.session.clone();
        println!("{:7.0} ms  the copy", start.elapsed().as_secs_f64() * 1e3);
        drop(copy);
        let field = app
            .session
            .mesh
            .as_ref()
            .unwrap()
            .fields
            .names()
            .first()
            .map(|n| n.to_string());
        let calls = [
            ("display.color_by", json!({"by": "quality"})),
            ("display.color_by", json!({"by": "field", "field": field})),
            ("field.style", json!({"mode": "smooth"})),
            ("display.render_mode", json!({"mode": "shaded"})),
            (
                "display.visibility",
                json!({"action": "hide", "items": ["patch:boundary"]}),
            ),
            ("slice.set", json!({"axis": "z"})),
            ("slice.set", json!({"axis": "x", "new": true})),
            ("iso.set", json!({"new": true})),
            ("arrows.set", json!({"enabled": true})),
            ("stream.set", json!({"new": true})),
            ("region.set", json!({"new": true, "shape": "box"})),
            ("region.clear", json!({})),
            ("clip.set", json!({"axis": "y"})),
            ("clip.clear", json!({})),
            ("display.explode", json!({"factor": 0.3})),
            ("display.explode", json!({"factor": 0.0})),
            ("journal.undo", json!({})),
            ("journal.redo", json!({})),
            ("select.item", json!({"item": "patch:boundary"})),
            ("select.clear", json!({})),
            (
                "display.set_color",
                json!({"item": "patch:boundary", "color": "#804020"}),
            ),
            (
                "display.opacity",
                json!({"item": "patch:boundary", "opacity": 0.5}),
            ),
            ("slice.clear", json!({})),
            ("iso.clear", json!({})),
            ("stream.clear", json!({})),
        ];
        for (tool, input) in calls {
            let start = std::time::Instant::now();
            let e = app.call_envelope(tool, input);
            let ms = start.elapsed().as_secs_f64() * 1e3;
            // What a preview still builds on its own thread.
            app.session.settle();
            let rest = start.elapsed().as_secs_f64() * 1e3 - ms;
            let why = e.diagnostics.first().map(|d| d.message.clone());
            println!(
                "{ms:7.0} ms, preview {rest:5.0} ms  {tool} {}",
                why.unwrap_or_default()
            );
        }
    }
}
