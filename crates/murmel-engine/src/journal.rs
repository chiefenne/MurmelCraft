//! The tool journal (UI spec, Principles: "Undo is the tool journal").
//! Every call of a tool that changes the camera or the display records
//! the state before it; undo goes back to that state and redo forward
//! again. Calls inside one group (the window groups each mouse gesture
//! and each run of wheel steps) make one step, so undo steps are
//! gestures, not frames.
//!
//! The selection and the pick filter are not part of a step: undo and
//! redo leave them as they are, as CAD tools do. Opening a mesh starts a
//! new journal. Settings are files and are not undone.

use crate::camera::Camera;
use crate::display::Display;
use crate::session::Session;

/// Steps kept; the oldest go first.
pub const MAX_STEPS: usize = 200;

/// The undoable state of a session: camera and display, without the
/// selection, the pick filter and the quality and field value caches.
#[derive(Clone, Debug, PartialEq)]
pub struct Snapshot {
    pub camera: Camera,
    pub display: Display,
    /// The render settings and the porous structure's own material
    /// (`render.*`).
    pub look: crate::look::Look,
    pub sky: Option<std::sync::Arc<crate::sky::Sky>>,
    pub porous_material: Option<crate::look::Material>,
    /// How the SPH particles are drawn (`particles.set`).
    pub particles: Option<crate::particles::ParticleView>,
    /// The units chosen for now (`display.set_unit`).
    pub units: crate::shown_units::Chosen,
}

impl Snapshot {
    pub fn of(s: &Session) -> Self {
        let mut display = s.display.clone();
        display.selection.clear();
        display.pick = Default::default();
        display.quality = None;
        display.field_values = None;
        display.region_cells = None;
        display.ride_draw = None;
        display.edge_lines = Default::default();
        Self {
            camera: s.own_camera().clone(),
            display,
            look: s.look,
            sky: s.sky.clone(),
            porous_material: s.porous_material,
            particles: s.particles.as_ref().map(|p| p.view().clone()),
            units: s.units.now.clone(),
        }
    }

    /// Put this state back into `s`, keeping its selection, pick filter
    /// and quality; the surface is rebuilt only when the display changed.
    fn restore(mut self, s: &mut Session) {
        // The particles of the step open now, under the settings of then;
        // a field this step's file lacks leaves them as they are.
        if let (Some(v), Some(p)) = (self.particles, s.particles.as_mut()) {
            let _ = p.set(v);
        }
        self.display.particles_shown = s.particles.as_ref().is_some_and(|p| p.view().enabled);
        // Saved views, measurements and probes are part of a step but not
        // of the picture.
        let mut now = Snapshot::of(s).display;
        now.views.clone_from(&self.display.views);
        now.measurements.clone_from(&self.display.measurements);
        now.probes.clone_from(&self.display.probes);
        now.ride.clone_from(&self.display.ride);
        now.routes.clone_from(&self.display.routes);
        let redraw = now != self.display;
        // A ride under way keeps the view; the step's is there after it.
        match &mut s.riding {
            Some(r) => r.before = self.camera,
            None => s.camera = self.camera,
        }
        s.look = self.look;
        s.sky = self.sky;
        s.units.now = self.units;
        s.porous_material = self.porous_material;
        let mut d = self.display;
        d.selection = std::mem::take(&mut s.display.selection);
        d.pick = s.display.pick;
        d.ride_draw = s.display.ride_draw;
        d.edge_lines = std::mem::take(&mut s.display.edge_lines);
        d.quality = s.display.quality.take();
        d.field_values = s.display.field_values.take();
        // Found again by the redraw when the regions differ.
        d.region_cells = s.display.region_cells.take();
        // The values of the time step open now: streamlines traced on it,
        // and its parcel file under the restored parcel settings.
        d.stream_traces = if d.streams == s.display.streams {
            s.display.stream_traces.take()
        } else {
            None
        };
        if let (Some(v), Some(now)) = (d.parcels.as_mut(), s.display.parcels.as_ref()) {
            v.path.clone_from(&now.path);
            d.parcel_data = s.display.parcel_data.clone();
        }
        // Probes and measurements of a step name the cells of the mesh
        // shown then; an overview's regions may show other blocks now.
        if let Some(m) = s.mesh.as_ref().filter(|m| m.blocks.is_some()) {
            let halo = m.blocks.as_ref().map(|b| b.subset.halo.as_slice());
            crate::session::anchor_to(&mut d, &m.mesh, halo);
        }
        s.display = d;
        if redraw {
            s.redraw();
        }
    }
}

/// One step: the tool that made it and the state on the other side of it
/// (before it on the undo stack, after it on the redo stack).
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub tool: String,
    pub state: Snapshot,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Journal {
    pub undo: Vec<Step>,
    pub redo: Vec<Step>,
    /// A group is open; `true` once it has recorded its step.
    group: Option<bool>,
    /// The steps recorded since the journal began, also those gone.
    recorded: usize,
}

impl Journal {
    /// Open (`true`) or close a group. Opening an open group keeps it.
    pub fn group(&mut self, open: bool) {
        self.group = match (open, self.group) {
            (true, Some(recorded)) => Some(recorded),
            (true, None) => Some(false),
            (false, _) => None,
        };
    }

    pub fn group_open(&self) -> bool {
        self.group.is_some()
    }

    /// Record a call of `tool` that turned `before` into `after`. A call
    /// that changed nothing, or a later call of a group that already has
    /// its step, records nothing. A new step drops the redo stack.
    pub fn record(&mut self, tool: &str, before: Snapshot, after: &Snapshot) {
        if &before == after || self.group == Some(true) {
            return;
        }
        if let Some(recorded) = &mut self.group {
            *recorded = true;
        }
        self.push(Step {
            tool: tool.into(),
            state: before,
        });
    }

    fn push(&mut self, step: Step) {
        self.recorded += 1;
        self.undo.push(step);
        if self.undo.len() > MAX_STEPS {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    /// Forget every step (a new mesh).
    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

/// Where a session was when a call began on a copy of it ([`Session::mark`]).
#[derive(Clone, Debug)]
pub struct Mark {
    camera: Camera,
    recorded: usize,
}

impl Session {
    /// Remember where the session is, before a copy of it goes to another
    /// thread to run a call there.
    pub fn mark(&self) -> Mark {
        Mark {
            camera: self.camera.clone(),
            recorded: self.journal.recorded,
        }
    }

    /// Whether a call may run on a copy of the session: nothing the
    /// session waits for would be taken by the copy (the digest of a mesh
    /// just opened is not: it is taken once the call is done).
    pub fn quiet(&self) -> bool {
        self.preview.is_none()
            && self.extras_preview.is_none()
            && self.block_job.is_none()
            && self.preview_job.is_none()
            && self.convert_job.is_none()
            && self.probe_blocks.idle()
    }

    /// Go on with `done`, the copy made at `mark` on which one call ran
    /// meanwhile. Only the view may have moved here since then (every
    /// other call waits its turn), so the view stays as it is now, its
    /// steps come after the call's in the journal, and so do the things
    /// that are the window's own: its size, the chat, the SpaceMouse.
    pub fn adopt(&mut self, mut done: Session, mark: &Mark) {
        if self.camera != mark.camera {
            let made = self.journal.recorded.saturating_sub(mark.recorded);
            let from = self.journal.undo.len().saturating_sub(made);
            let now = Snapshot::of(&done);
            for (k, step) in self.journal.undo.split_off(from).into_iter().enumerate() {
                // The view the first one started from is the one the call
                // left, when it moved it.
                let camera = if k == 0 {
                    now.camera.clone()
                } else {
                    step.state.camera
                };
                done.journal.push(Step {
                    tool: step.tool,
                    state: Snapshot {
                        camera,
                        ..now.clone()
                    },
                });
            }
            done.camera = self.camera.clone();
        }
        done.journal.group = self.journal.group;
        done.viewport = self.viewport;
        done.config_dir = self.config_dir.take();
        std::mem::swap(&mut done.chat, &mut self.chat);
        done.spacemouse_device = self.spacemouse_device.take();
        done.spacemouse_reconnect = self.spacemouse_reconnect;
        done.spacemouse_link = self.spacemouse_link.clone();
        *self = done;
    }

    /// Go back one step; the tool it undid, or `None` when there is none.
    pub fn undo(&mut self) -> Option<String> {
        self.journal.group(false);
        let step = self.journal.undo.pop()?;
        self.journal.redo.push(Step {
            tool: step.tool.clone(),
            state: Snapshot::of(self),
        });
        step.state.restore(self);
        Some(step.tool)
    }

    /// Go forward one undone step; the tool it redid, or `None`.
    pub fn redo(&mut self) -> Option<String> {
        self.journal.group(false);
        let step = self.journal.redo.pop()?;
        self.journal.undo.push(Step {
            tool: step.tool.clone(),
            state: Snapshot::of(self),
        });
        step.state.restore(self);
        Some(step.tool)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::display::{ColorBy, Item};
    use crate::theme::Tokens;

    fn session() -> Session {
        Session::new(Tokens::builtin().unwrap())
    }

    /// Change the camera of `s` as a tool would, recording the step.
    fn orbit(s: &mut Session, deg: f64) {
        let before = Snapshot::of(s);
        s.camera.orbit(deg, 0.0);
        let after = Snapshot::of(s);
        s.journal.record("view.orbit", before, &after);
    }

    /// Invariant: undo returns to the state before a step and redo to the
    /// state after it; a new step drops the redo stack; a call that
    /// changes nothing records nothing. Breaks when undo restores the
    /// wrong side of a step or redo survives a new change; the tool tests
    /// only call through the registry.
    #[test]
    fn undo_and_redo_walk_the_steps() {
        let mut s = session();
        let c0 = s.camera.clone();
        orbit(&mut s, 10.0);
        let c1 = s.camera.clone();
        orbit(&mut s, 0.0);
        assert_eq!(s.journal.undo.len(), 1);
        assert_eq!(s.undo().as_deref(), Some("view.orbit"));
        assert_eq!(s.camera, c0);
        assert_eq!(s.undo(), None);
        assert_eq!(s.redo().as_deref(), Some("view.orbit"));
        assert_eq!(s.camera, c1);
        s.undo();
        orbit(&mut s, 5.0);
        assert!(s.journal.redo.is_empty());
        assert_eq!(s.redo(), None);
    }

    /// Invariant: all calls inside a group make one step, which undoes
    /// to the state before the group. Breaks when a drag of 60 frames
    /// needs 60 undos (the spec asks for gestures, not frames).
    #[test]
    fn a_group_is_one_step() {
        let mut s = session();
        let c0 = s.camera.clone();
        s.journal.group(true);
        for _ in 0..30 {
            orbit(&mut s, 1.0);
        }
        s.journal.group(true);
        orbit(&mut s, 1.0);
        s.journal.group(false);
        orbit(&mut s, 1.0);
        assert_eq!(s.journal.undo.len(), 2);
        s.undo();
        s.undo();
        assert_eq!(s.camera, c0);
    }

    /// Invariant: undo and redo leave the selection as it is and restore
    /// the display; the journal keeps at most MAX_STEPS steps. Breaks when
    /// undoing a colour change also drops the selection.
    #[test]
    fn selection_is_not_undone() {
        let mut s = session();
        s.display.selection = vec![Item::Mesh];
        let before = Snapshot::of(&s);
        s.display.color_by = ColorBy::Patch;
        let after = Snapshot::of(&s);
        s.journal.record("display.color_by", before, &after);
        s.undo();
        assert_eq!(s.display.color_by, ColorBy::default());
        assert_eq!(s.display.selection, vec![Item::Mesh]);
        for i in 0..MAX_STEPS + 10 {
            orbit(&mut s, 1.0 + i as f64);
        }
        assert_eq!(s.journal.undo.len(), MAX_STEPS);
    }

    /// Invariant: a call made on a copy of the session comes back as if
    /// it had run here when it began: the view turned meanwhile stays
    /// turned, undo takes back the turning first and the call after it,
    /// and redo brings both again. Breaks when the copy brings its old
    /// view back, or when the steps made meanwhile are lost or come
    /// before the call's.
    #[test]
    fn a_call_beside_the_window_keeps_the_order() {
        let mut s = session();
        orbit(&mut s, 5.0);
        let start = s.camera.clone();
        let mark = s.mark();
        let mut copy = s.clone();
        let before = Snapshot::of(&copy);
        copy.display.color_by = ColorBy::Quality;
        let after = Snapshot::of(&copy);
        copy.journal.record("display.color_by", before, &after);

        orbit(&mut s, 10.0);
        orbit(&mut s, 20.0);
        s.viewport = [640.0, 480.0];
        let turned = s.camera.clone();
        s.adopt(copy, &mark);
        assert_eq!(s.camera, turned);
        assert_eq!(s.viewport, [640.0, 480.0]);
        assert_eq!(s.display.color_by, ColorBy::Quality);
        let tools: Vec<&str> = s.journal.undo.iter().map(|s| s.tool.as_str()).collect();
        assert_eq!(
            tools,
            ["view.orbit", "display.color_by", "view.orbit", "view.orbit"]
        );
        s.undo();
        s.undo();
        assert_eq!(s.camera, start);
        assert_eq!(
            s.display.color_by,
            ColorBy::Quality,
            "the call is still there"
        );
        s.undo();
        assert_ne!(s.display.color_by, ColorBy::Quality);
        for _ in 0..3 {
            s.redo();
        }
        assert_eq!(s.camera, turned);
        assert_eq!(s.display.color_by, ColorBy::Quality);
    }
}
