//! Opening a large mesh on a thread of its own: the window keeps drawing,
//! the status bar shows the phase and the time so far, and Cancel (or Esc)
//! stops the reader at its next check. Once read, the mesh opens through
//! `mesh.open` (or `session.load`) like any other, from
//! `Session::preloaded`, so the tools, the journal and the agents see the
//! same open as before.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

use egui::{RichText, Role, Ui, WidgetInfo};
use murmel_engine::{Loaded, OpenMode};
use murmel_mesh::MeshError;
use murmel_mesh::profile::{self, Progress};
use murmel_tools::Diagnostic;

use crate::app::MurmelApp;
use crate::busy::work;

/// Meshes of at least this many bytes are read on a thread of their own;
/// smaller ones open at once (a few tenths of a second at most).
pub(crate) const BACKGROUND_BYTES: u64 = 32 << 20;

/// A byte of a STEP file takes about as long as this many bytes of a mesh:
/// its faces are cut into triangles, not read.
const STEP_WEIGHT: u64 = 32;

/// What opens once the mesh is read: the mesh, or the session file that
/// names it.
#[derive(Debug)]
pub(crate) enum Then {
    /// Open the mesh, as the mode asks (`mesh.open`).
    Mesh(PathBuf, OpenMode),
    Session(PathBuf),
}

/// What follows the reader: building the surface that is drawn first.
const SHOWING: profile::Parts = &[
    ("surface.polygons", 90.0),
    ("surface.points", 90.0),
    ("surface.buffers", 400.0),
];

/// A mesh being read on its own thread.
pub(crate) struct Opening {
    pub(crate) path: PathBuf,
    then: Then,
    pub(crate) progress: Arc<Progress>,
    handle: JoinHandle<Result<Loaded, MeshError>>,
    /// The frame time it started at.
    started: f64,
}

/// The bytes of a mesh file, or of the files in a polyMesh folder (the
/// case, `constant` or `polyMesh` folder given).
pub(crate) fn mesh_bytes(path: &Path) -> u64 {
    if path.is_file() {
        return std::fs::metadata(path).map_or(0, |m| m.len());
    }
    let poly = [
        path.to_path_buf(),
        path.join("polyMesh"),
        path.join("constant").join("polyMesh"),
    ]
    .into_iter()
    .find(|d| d.join("faces").is_file() || d.join("faces.gz").is_file());
    poly.and_then(|d| std::fs::read_dir(d).ok())
        .map_or(0, |entries| {
            entries
                .flatten()
                .filter_map(|e| e.metadata().ok())
                .filter(|m| m.is_file())
                .map(|m| m.len())
                .sum()
        })
}

impl MurmelApp {
    /// Read the mesh at `path` on a thread of its own when it is large,
    /// and open it (`then`) once read. False when it is small: the caller
    /// opens it at once.
    pub(crate) fn open_in_background(&mut self, path: PathBuf, then: Then) -> bool {
        let weight = if murmel_mesh::step::is_step(&path) {
            STEP_WEIGHT * mesh_bytes(&path)
        } else if let Some(step) = murmel_mesh::flow_space::step_beside(&path) {
            STEP_WEIGHT * mesh_bytes(&step)
        } else {
            mesh_bytes(&path)
        };
        if weight < self.background_bytes {
            return false;
        }
        // The newer request wins.
        if let Some(o) = self.opening.take() {
            o.progress.cancel();
        }
        let progress = Arc::new(Progress::before(SHOWING));
        let watched = progress.clone();
        // The surface is built for the display and tokens of now; the
        // open builds it again if they change meanwhile.
        self.session.display.start_style = self.session.start_style();
        self.session.display.start_liquid = self.session.start_liquid();
        let display = self.session.display.clone();
        let tokens = self.session.tokens.clone();
        let memory = self.session.patch_memory.clone();
        let from = path.clone();
        // A mesh opens before its files are hashed (the session hashes
        // them afterwards); a session file needs the digest at once, to
        // tell whether its mesh changed, so its mesh is hashed here.
        let hash = matches!(then, Then::Session(_)) || !self.session.hash_after_open;
        let checked = self.session.checked_dir().map(std::path::Path::to_path_buf);
        let fit = match &then {
            Then::Mesh(_, mode) => self.session.fit_for(*mode),
            Then::Session(_) => self.session.budget_fit(),
        };
        // A session names the resolution of its STEP file.
        let resolution = match &then {
            Then::Mesh(..) => self.session.default_resolution(),
            Then::Session(p) => std::fs::read_to_string(p)
                .ok()
                .and_then(|t| murmel_engine::SessionFile::parse(&t).ok())
                .and_then(|f| f.mesh.and_then(|m| m.resolution))
                .unwrap_or_default(),
        };
        #[cfg(test)]
        let gate = self.opening_gate.take();
        let handle = std::thread::spawn(move || {
            #[cfg(test)]
            if let Some(g) = gate {
                let _ = g.recv();
            }
            profile::watch(watched, || {
                let mut l =
                    murmel_engine::load_checked(&from, hash, checked.as_deref(), fit, resolution)?;
                profile::check()?;
                l.prepare(&display, &tokens, &memory);
                Ok(l)
            })
        });
        self.opening = Some(Opening {
            path,
            then,
            progress,
            handle,
            started: self.now,
        });
        true
    }

    /// Stop the mesh being read; the window stays as it is.
    pub(crate) fn cancel_opening(&mut self) {
        if let Some(o) = &self.opening {
            o.progress.cancel();
            self.work_failed(work::OPENING);
        }
    }

    /// Open the mesh read on its own thread once it is read; keep the
    /// window drawing while it is.
    pub(crate) fn poll_opening(&mut self, ctx: &egui::Context) {
        let Some(o) = &self.opening else { return };
        if !o.handle.is_finished() {
            ctx.request_repaint_after(Duration::from_millis(100));
            return;
        }
        let Some(o) = self.opening.take() else { return };
        let cancelled = o.progress.cancelled();
        match o.handle.join() {
            // Cancelled: whatever was read is dropped.
            _ if cancelled => self.work_failed(work::OPENING),
            Ok(Ok(l)) => {
                self.session.preloaded = Some(l);
                self.open_now(o.then);
                // A mesh the call did not take (a session file that names
                // another one now) is not kept.
                self.session.preloaded = None;
            }
            Ok(Err(e)) => {
                self.work_failed(work::OPENING);
                self.set_error(Some(Diagnostic::new(e.code, e.message)));
            }
            // The reader stopped unexpectedly: open the usual way, which
            // reports what went wrong.
            Err(_) => self.open_now(o.then),
        }
    }

    /// Show the blocks read for an overview's regions once they are read,
    /// or say why they could not be; keep looking while they are read.
    pub(crate) fn poll_blocks(&mut self, ctx: &egui::Context) {
        let Some(j) = &self.session.block_job else {
            return;
        };
        if !j.is_done() {
            ctx.request_repaint_after(Duration::from_millis(100));
            return;
        }
        self.session.poll_blocks();
        if let Some((_, Some(e))) = &self.session.blocks_problem {
            self.set_error(Some(Diagnostic::new(e.code, e.message.clone())));
            self.work_failed(work::BLOCKS);
        }
        ctx.request_repaint();
    }

    /// What the window says while blocks are read for the regions: how
    /// many, their cells, the phase and the seconds so far.
    pub(crate) fn blocks_text(&self) -> Option<String> {
        let j = self.session.block_job.as_ref()?;
        let phase = self.phase_text(&j.progress);
        Some(self.i18n.tr_args(
            "status-blocks",
            &[
                ("blocks", j.blocks.len().into()),
                ("cells", (j.cells as f64).into()),
                ("phase", phase.into()),
                (
                    "seconds",
                    format!("{:.1}", j.started.elapsed().as_secs_f64()).into(),
                ),
            ],
        ))
    }

    /// The status bar while blocks are read for the regions: what it
    /// says and Cancel.
    pub(crate) fn blocks_status(&mut self, ui: &mut Ui, said: &mut Vec<String>) -> bool {
        let Some(text) = self.blocks_text() else {
            return false;
        };
        let cancel = self.i18n.tr("status-loading-cancel");
        let tip = self.i18n.tr("status-blocks-cancel-tip");
        let b = ui.small_button(&cancel).on_hover_text(&tip);
        let name = format!("{cancel}. {tip}");
        b.widget_info(|| WidgetInfo::labeled(Role::Button, true, name.clone()));
        if b.clicked() {
            self.session.cancel_blocks();
            self.work_failed(work::BLOCKS);
        }
        ui.label(RichText::new(&text).small());
        said.push(text);
        true
    }

    /// Draw the slices of an overview on its preview grid once it is
    /// read, or say why it could not be; keep looking while it is read.
    pub(crate) fn poll_preview(&mut self, ctx: &egui::Context) {
        let Some(j) = &self.session.preview_job else {
            return;
        };
        if !j.is_done() {
            ctx.request_repaint_after(Duration::from_millis(100));
            return;
        }
        self.session.poll_preview();
        if let Some((_, Some(e))) = &self.session.preview_problem {
            self.set_error(Some(Diagnostic::new(e.code, e.message.clone())));
            self.work_failed(work::PREVIEW);
        }
        ctx.request_repaint();
    }

    /// Find the probes of an overview that the cells shown do not hold in
    /// the blocks of its file ([`murmel_engine::probe_blocks`]), one at a
    /// time in the background; keep looking while one is read.
    pub(crate) fn poll_probes(&mut self, ctx: &egui::Context) {
        if self
            .session
            .mesh
            .as_ref()
            .is_none_or(|m| m.overview.is_none())
        {
            return;
        }
        if self.session.sync_probes() {
            ctx.request_repaint();
        }
        if self.session.probe_blocks.job.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }

    /// Show the streamlines traced through an overview's blocks once
    /// traced ([`murmel_engine::stream_blocks`]), or say why a block
    /// could not be read; keep looking while they are traced.
    pub(crate) fn poll_streams(&mut self, ctx: &egui::Context) {
        let Some(j) = &self.session.probe_blocks.stream_job else {
            return;
        };
        if !j.is_done() {
            ctx.request_repaint_after(Duration::from_millis(100));
            return;
        }
        self.session.poll_streams();
        if let Some(e) = &self.session.probe_blocks.stream_problem {
            self.set_error(Some(Diagnostic::new(e.code, e.message.clone())));
            self.work_failed(work::STREAMS);
        }
        ctx.request_repaint();
    }

    /// What the window says while streamlines are traced through an
    /// overview's blocks: the blocks read and the seconds so far.
    pub(crate) fn streams_text(&self) -> Option<String> {
        let j = self.session.probe_blocks.stream_job.as_ref()?;
        let read = j.read.load(std::sync::atomic::Ordering::Relaxed);
        Some(self.i18n.tr_args(
            "status-streams",
            &[
                ("blocks", read.into()),
                (
                    "seconds",
                    format!("{:.1}", j.started.elapsed().as_secs_f64()).into(),
                ),
            ],
        ))
    }

    /// The status bar while streamlines are traced through the blocks:
    /// what it says and Cancel.
    pub(crate) fn streams_status(&mut self, ui: &mut Ui, said: &mut Vec<String>) -> bool {
        let Some(text) = self.streams_text() else {
            return false;
        };
        let cancel = self.i18n.tr("status-loading-cancel");
        let tip = self.i18n.tr("status-streams-cancel-tip");
        let b = ui.small_button(&cancel).on_hover_text(&tip);
        let name = format!("{cancel}. {tip}");
        b.widget_info(|| WidgetInfo::labeled(Role::Button, true, name.clone()));
        if b.clicked() {
            self.session.cancel_streams();
            self.work_failed(work::STREAMS);
        }
        ui.label(RichText::new(&text).small());
        said.push(text);
        true
    }

    /// Follow the cut of an overview's slices and iso-surfaces through its
    /// blocks: start it once they rest, draw it once cut, and say why a
    /// cut ended without faces (not when stopped).
    pub(crate) fn poll_cuts(&mut self, ctx: &egui::Context) {
        let c = &self.session.probe_blocks;
        if c.cut_job.is_none() && c.cut_rest.is_none() {
            return;
        }
        let running = c.cut_job.as_ref().is_some_and(|j| !j.is_done());
        let had = self.session.probe_blocks.cut_problem.clone();
        self.session.poll_cuts();
        if running {
            ctx.request_repaint_after(Duration::from_millis(100));
            return;
        }
        let now = &self.session.probe_blocks.cut_problem;
        if let Some(e) = now.as_ref().filter(|e| had.as_ref() != Some(*e)) {
            self.set_error(Some(Diagnostic::new(e.code, e.message.clone())));
            self.work_failed(work::CUTS);
        }
        ctx.request_repaint_after(Duration::from_millis(50));
    }

    /// What the window says while slices and iso-surfaces are cut through
    /// an overview's blocks: the blocks gone through, of how many, and the
    /// seconds so far.
    pub(crate) fn cuts_text(&self) -> Option<String> {
        let j = self.session.probe_blocks.cut_job.as_ref()?;
        let done = j.done.load(std::sync::atomic::Ordering::Relaxed);
        Some(self.i18n.tr_args(
            "status-cuts",
            &[
                ("done", done.into()),
                ("blocks", j.blocks.into()),
                (
                    "seconds",
                    format!("{:.1}", j.started.elapsed().as_secs_f64()).into(),
                ),
            ],
        ))
    }

    /// The status bar while slices and iso-surfaces are cut through the
    /// blocks: what it says and Cancel.
    pub(crate) fn cuts_status(&mut self, ui: &mut Ui, said: &mut Vec<String>) -> bool {
        let Some(text) = self.cuts_text() else {
            return false;
        };
        let cancel = self.i18n.tr("status-loading-cancel");
        let tip = self.i18n.tr("status-cuts-cancel-tip");
        let b = ui.small_button(&cancel).on_hover_text(&tip);
        let name = format!("{cancel}. {tip}");
        b.widget_info(|| WidgetInfo::labeled(Role::Button, true, name.clone()));
        if b.clicked() {
            self.session.cancel_cuts();
            self.work_failed(work::CUTS);
        }
        ui.label(RichText::new(&text).small());
        said.push(text);
        true
    }

    /// What the window says while the preview grid of an overview is
    /// read: the phase and the seconds so far.
    pub(crate) fn preview_text(&self) -> Option<String> {
        let j = self.session.preview_job.as_ref()?;
        let phase = self.phase_text(&j.progress);
        Some(self.i18n.tr_args(
            "status-preview",
            &[
                ("phase", phase.into()),
                (
                    "seconds",
                    format!("{:.1}", j.started.elapsed().as_secs_f64()).into(),
                ),
            ],
        ))
    }

    /// The status bar while the preview grid is read: what it says and
    /// Cancel.
    pub(crate) fn preview_status(&mut self, ui: &mut Ui, said: &mut Vec<String>) -> bool {
        let Some(text) = self.preview_text() else {
            return false;
        };
        let cancel = self.i18n.tr("status-loading-cancel");
        let tip = self.i18n.tr("status-preview-cancel-tip");
        let b = ui.small_button(&cancel).on_hover_text(&tip);
        let name = format!("{cancel}. {tip}");
        b.widget_info(|| WidgetInfo::labeled(Role::Button, true, name.clone()));
        if b.clicked() {
            self.session.cancel_preview();
            self.work_failed(work::PREVIEW);
        }
        ui.label(RichText::new(&text).small());
        said.push(text);
        true
    }

    /// Show the badge the digests of the open mesh's files decide once
    /// they are taken; keep looking while they are.
    pub(crate) fn poll_digest(&mut self, ctx: &egui::Context) {
        if self.session.poll_digest() {
            ctx.request_repaint();
        } else if self.session.hashing.is_some() {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
    }

    /// Follow the clip preview: start the builds it needs and draw the
    /// exact cut once it is in place.
    pub(crate) fn poll_surface(&mut self, ctx: &egui::Context) {
        let before = self.session.surface_revision;
        if self.session.poll_surface() {
            ctx.request_repaint_after(Duration::from_millis(30));
        }
        if self.session.surface_revision != before {
            ctx.request_repaint();
        }
    }

    /// Open the mesh, or load the session file, on this thread.
    pub(crate) fn open_now(&mut self, then: Then) {
        match then {
            Then::Mesh(mesh, mode) => {
                if self
                    .call_now(
                        "mesh.open",
                        serde_json::json!({ "path": mesh, "mode": mode }),
                    )
                    .is_some()
                {
                    // Ctrl + S no longer writes the last session over it.
                    self.session_path = None;
                    self.note_import();
                }
            }
            Then::Session(file) => {
                if self
                    .call_now("session.load", serde_json::json!({ "path": file }))
                    .is_some()
                {
                    self.session_path = Some(file);
                }
            }
        }
    }

    /// Say in the status bar that the mesh just opened came in through
    /// a format of another tool (an OpenFOAM polyMesh, a VTK file), as a
    /// drop or Open recent may bring one in without File ▸ Import.
    fn note_import(&mut self) {
        let Some(m) = &self.session.mesh else { return };
        let src = m.source();
        if !src.imported() {
            return;
        }
        let file = m
            .path
            .file_name()
            .map_or(String::new(), |n| n.to_string_lossy().into_owned());
        let origin = self.origin_tag(src.origin, false);
        self.notice = Some(self.i18n.tr_args(
            "status-imported",
            &[("file", file.into()), ("origin", origin.into())],
        ));
        self.notice_since = None;
    }

    /// The phase of a job, and how far the whole job is where its reader
    /// says so ("matching the faces, 62 %").
    pub(crate) fn phase_text(&self, progress: &Progress) -> String {
        let phase = self.i18n.tr(phase_message(progress.phase()));
        let Some(f) = progress.fraction() else {
            return phase;
        };
        let percent = (100.0 * f).floor() as i64;
        self.i18n.tr_args(
            "loading-phase-percent",
            &[("phase", phase.into()), ("percent", percent.into())],
        )
    }

    /// What the window says while a mesh is read: its name, the phase and
    /// the seconds so far.
    pub(crate) fn opening_text(&self) -> Option<String> {
        let o = self.opening.as_ref()?;
        let phase = self.phase_text(&o.progress);
        let file = o
            .path
            .file_name()
            .map_or(String::new(), |n| n.to_string_lossy().into_owned());
        let seconds = format!("{:.1}", (self.now - o.started).max(0.0));
        Some(self.i18n.tr_args(
            "status-loading",
            &[
                ("file", file.into()),
                ("phase", phase.into()),
                ("seconds", seconds.into()),
            ],
        ))
    }

    /// The status bar while a mesh is read: what it says and Cancel.
    pub(crate) fn opening_status(&mut self, ui: &mut Ui, said: &mut Vec<String>) -> bool {
        let Some(text) = self.opening_text() else {
            return false;
        };
        let cancel = self.i18n.tr("status-loading-cancel");
        let tip = self.i18n.tr("status-loading-cancel-tip");
        let b = ui.small_button(&cancel).on_hover_text(&tip);
        let name = format!("{cancel}. {tip}");
        b.widget_info(|| WidgetInfo::labeled(Role::Button, true, name.clone()));
        if b.clicked() {
            self.cancel_opening();
        }
        ui.label(RichText::new(&text).small());
        said.push(text);
        true
    }
}

/// The message the window shows for a phase of the reader (the name of
/// its current `profile::span`).
pub(crate) fn phase_message(phase: &str) -> &'static str {
    match phase {
        "read.xml"
        | "read.numbers"
        | "read.points"
        | "read.faces"
        | "read.owner_neighbour"
        | "read.vtkhdf" => "loading-phase-numbers",
        "read.cells" => "loading-phase-cells",
        "read.overview" => "loading-phase-overview",
        p if p.starts_with("read.blocks") => "loading-phase-blocks",
        "read.preview.cache" => "loading-phase-preview-cache",
        "read.preview.keep" => "loading-phase-preview-keep",
        p if p.starts_with("read.preview") => "loading-phase-preview",
        p if p == "read.topology" || p.starts_with("topology.") => "loading-phase-topology",
        p if p == "open.surface" || p.starts_with("surface.") => "loading-phase-surface",
        p if p.starts_with("blocks.") => "loading-phase-write-blocks",
        _ => "loading-phase-file",
    }
}

#[cfg(test)]
mod tests {
    use super::{SHOWING, phase_message};
    use murmel_engine::Fit;
    use murmel_mesh::profile::{self, Progress};
    use std::sync::Arc;

    /// Read and prepare the mesh at `path` as the window's thread does.
    fn open(path: &std::path::Path, p: &Arc<Progress>) {
        profile::watch(p.clone(), || {
            let mut l =
                murmel_engine::load_checked(path, false, None, Fit::Whole, Default::default())
                    .unwrap();
            l.prepare(
                &Default::default(),
                &murmel_engine::Tokens::builtin().unwrap(),
                &Default::default(),
            );
        });
    }

    /// Invariant: every reader names its parts by the names of its own
    /// spans, so an opening passes through all of them and the glass
    /// comes to the last one, whatever the format. Breaks when a span is
    /// renamed or a reader stops naming its parts: the level would then
    /// stand still, or never be known.
    #[test]
    fn an_opening_passes_through_all_its_parts() {
        let fixtures = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-fixtures");
        for file in [
            "channel/foehncraft.vtu",
            "vtkhdf/channel_fields.vtkhdf",
            "openfoam/channel_ascii",
            "fluent/channel_hex.msh",
        ] {
            let p = Arc::new(Progress::before(SHOWING));
            open(&fixtures.join(file), &p);
            assert_eq!(p.to_come(), Vec::<&str>::new(), "{file}");
            assert!(p.fraction() > Some(0.8), "{file}: {:?}", p.fraction());
        }
    }

    /// How the level grows with the time, for a mesh of your own (not a
    /// check): the shares of the parts are right where the two agree.
    #[test]
    #[ignore = "timing: needs MURMEL_PROGRESS_MESH, a mesh file"]
    fn the_level_over_the_time() {
        let path = std::path::PathBuf::from(std::env::var("MURMEL_PROGRESS_MESH").unwrap());
        let p = Arc::new(Progress::before(SHOWING));
        let q = p.clone();
        let start = std::time::Instant::now();
        let job = std::thread::spawn(move || open(&path, &q));
        let mut seen = Vec::new();
        while !job.is_finished() {
            let t = start.elapsed().as_secs_f64();
            seen.push((t, p.fraction().unwrap_or(-1.0), p.phase()));
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        job.join().unwrap();
        let all = start.elapsed().as_secs_f64();
        for (t, f, phase) in seen.iter().step_by((seen.len() / 25).max(1)) {
            println!(
                "{:5.1} % of the time: {:5.1} %  {phase}",
                100.0 * t / all,
                100.0 * f
            );
        }
    }

    /// Invariant: while the cell faces are linked, the window says
    /// "matching the faces" through every step of the linking
    /// (`topology.*`), not only at its start, and "reading the cells of
    /// the blocks" through every step of a region's read
    /// (`read.blocks.*`), and the same for the preview grid
    /// (`read.preview.*`). Dropping the `topology.` arm
    /// would show "reading the file" for most of that time. The window test
    /// of a background open reads the text once, before the reader starts,
    /// so it would not notice.
    #[test]
    fn the_steps_of_linking_show_as_matching_the_faces() {
        for p in ["read.topology", "topology.buckets", "topology.rest"] {
            assert_eq!(phase_message(p), "loading-phase-topology", "{p}");
        }
        assert_eq!(phase_message("read.stream"), "loading-phase-file");
        // and every step of reading a region's blocks as reading them
        for p in ["read.blocks", "read.blocks.points", "read.blocks.join"] {
            assert_eq!(phase_message(p), "loading-phase-blocks", "{p}");
        }
        // and of the preview grid as sampling it
        for p in ["read.preview", "read.preview.cells", "read.preview.fields"] {
            assert_eq!(phase_message(p), "loading-phase-preview", "{p}");
        }
        // but a grid kept from before as read, or being kept, as such
        assert_eq!(
            phase_message("read.preview.cache"),
            "loading-phase-preview-cache"
        );
        assert_eq!(
            phase_message("read.preview.keep"),
            "loading-phase-preview-keep"
        );
    }
}
