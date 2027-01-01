//! The window: title bar, toolbar, viewport and status bar (V0.1 of the
//! UI spec). The window holds no state of its own beyond what it draws:
//! every action is a call of a registered tool on the session.

use std::path::PathBuf;

use egui::{Align, Color32, Layout, RichText, Role, Sense, Ui, WidgetInfo};
use murmel_engine::navigation::OrbitStyle;
use murmel_engine::{Session, Theme, Tokens, settings};
use murmel_tools::Diagnostic;
use serde_json::{Value, json};

use crate::focus::Region;
use crate::i18n::{I18n, count};
use crate::import;
use crate::style::{self, color, icon};
use crate::viewport::GpuView;

pub struct MurmelApp {
    pub(crate) session: Session,
    pub(crate) i18n: I18n,
    pub(crate) gpu: Option<GpuView>,
    pub(crate) error: Option<Diagnostic>,
    /// When the status bar first showed `error`; it goes away
    /// `ERROR_SECONDS` later, or sooner when a journalled call works.
    pub(crate) error_since: Option<f64>,
    /// A note in the status bar that is not a problem ("Imported …"),
    /// shown while there is no error, for as long as an error is.
    pub(crate) notice: Option<String>,
    pub(crate) notice_since: Option<f64>,
    /// The session file last saved or loaded, where Ctrl + S saves.
    pub(crate) session_path: Option<PathBuf>,
    pub(crate) drag: Option<murmel_engine::navigation::Action>,
    /// The pointer resting over the viewport, and what `inspect.at` found
    /// under it (the hover tooltip and the cursor coordinates).
    pub(crate) hover: Option<crate::viewport::Hover>,
    pub(crate) settings_open: bool,
    pub(crate) installed_theme: Option<Theme>,
    pub(crate) logo: Option<egui::TextureHandle>,
    /// Side panels shown (T and P toggle them). The properties stay
    /// hidden until the person asks for them: opening a file or
    /// selecting never shows them.
    pub(crate) show_tree: bool,
    pub(crate) show_props: bool,
    pub(crate) tree_filter: String,
    /// The saved view being renamed in the tree: its name and the text
    /// typed so far.
    pub(crate) view_edit: Option<(String, String)>,
    pub(crate) focus_filter: bool,
    pub(crate) props: Option<crate::panels::PropsCache>,
    /// The command table (keys, palette, shortcut sheet).
    pub(crate) commands: Vec<murmel_tools::commands::Command>,
    /// The `[keys]` the command table was built with.
    pub(crate) keys_built: murmel_engine::keys::KeyMap,
    /// The shortcut editor, while it is open.
    pub(crate) bindings: Option<crate::shortcuts::Editor>,
    pub(crate) palette: Option<crate::palette::Palette>,
    pub(crate) burrow: crate::burrow::Burrow,
    /// What the search remembers (search-history.toml), read when it
    /// first opens.
    pub(crate) search_history: murmel_engine::search_history::History,
    pub(crate) search_history_read: bool,
    /// The last input of each tool run from the search, which its form
    /// starts from.
    pub(crate) last_inputs: std::collections::HashMap<String, serde_json::Value>,
    /// The section of Settings to scroll to when it next shows.
    pub(crate) settings_jump: Option<&'static str>,
    pub(crate) shortcuts_open: bool,
    /// The SpaceMouse window (crates/murmel-app/src/puck.rs).
    pub(crate) spacemouse_open: bool,
    /// Edit ▸ Undo history is open.
    pub(crate) history_open: bool,
    /// Help ▸ About is open.
    pub(crate) about_open: bool,
    pub(crate) tricks: crate::tricks::Tricks,
    /// File ▸ Page setup is open.
    pub(crate) page_setup_open: bool,
    /// The Help panel (the manual) while it is open.
    pub(crate) help_view: Option<crate::help_panel::HelpView>,
    /// The 250 ms flight to a new view: the camera it started from and
    /// when (UI spec, View cube).
    pub(crate) flight: Option<(murmel_engine::Camera, f64)>,
    /// The time of the frame, for flights started by a tool call.
    pub(crate) now: f64,
    /// When the player last showed a step (while a series plays).
    pub(crate) played_at: Option<f64>,
    /// The ride along a streamline (crates/murmel-app/src/ride.rs).
    pub(crate) ride: crate::ride::RideView,
    pub(crate) route: crate::route::RouteView,
    /// The next step of the playing series, read on its own thread.
    pub(crate) ahead: Option<crate::player::Ahead>,
    /// The edges hidden while the view moves when frames with them are
    /// slow.
    pub(crate) moving_edges: crate::edges::MovingEdges,
    /// The rotate row under the view cube: axis and degrees.
    pub(crate) rotate_axis: murmel_engine::ScreenAxis,
    pub(crate) rotate_deg: f64,
    /// The quality threshold while its slider is dragged (the surface is
    /// rebuilt when the drag ends).
    pub(crate) threshold_edit: Option<f64>,
    pub(crate) histogram: Option<crate::quality::HistogramCache>,
    /// The world point the current viewport orbit turns about.
    pub(crate) orbit_pivot: Option<[f64; 3]>,
    /// Free orbit: whether the view was upside down when the drag began.
    pub(crate) orbit_upside: Option<bool>,
    /// Zoom to box is armed (W or the toolbar): the next primary drag
    /// draws the rubber band.
    pub(crate) zoom_armed: bool,
    /// The rubber band being dragged: where it started and where the
    /// pointer is now.
    pub(crate) band: Option<(egui::Pos2, egui::Pos2)>,
    /// The toolbar leaves out group names when the full one does not fit;
    /// the width the full one needs, as last measured.
    pub(crate) toolbar_compact: bool,
    pub(crate) toolbar_full: f32,
    /// The floating view cube's position while its grip is dragged
    /// (saved by `settings.set_view_cube` when the drag ends).
    pub(crate) cube_move: Option<[f64; 2]>,
    /// The cube was dragged last frame, so auto-hide keeps it shown.
    pub(crate) cube_busy: bool,
    /// The auto-hide distance while it is edited.
    pub(crate) cube_distance_edit: Option<f64>,
    /// The memory budget being typed or dragged (GiB), set when done.
    pub(crate) memory_edit: Option<f64>,
    /// A large mesh that is not blocked, asked about ([`crate::convert`]).
    pub(crate) convert_offer: Option<murmel_engine::convert::Offer>,
    /// "Convert large meshes without asking", ticked in the question.
    pub(crate) convert_remember: bool,
    /// Until when a run of wheel steps keeps its undo group open.
    wheel_until: f64,
    /// The SpaceMouse (crates/murmel-app/src/puck.rs).
    pub(crate) puck: crate::puck::Puck,
    /// A drag of a clip plane handle under way.
    pub(crate) clip_drag: Option<crate::clip_handle::ClipDrag>,
    /// Where the clip plane's handles were drawn last frame.
    pub(crate) clip_spots: Vec<crate::clip_handle::Spot>,
    /// The dashed outline of the plane that carries the handles, on
    /// screen as last drawn (empty while hidden): a right-click inside it
    /// opens that plane's menu.
    pub(crate) handle_outline: Vec<egui::Pos2>,
    /// The plane whose menu the viewport's right-click menu starts with
    /// (the click was inside its outline).
    pub(crate) menu_plane: Option<crate::clip_handle::Target>,
    /// The tilt arc whose rotation plane is drawn this frame (hovered or
    /// dragged), for the window tests.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) rotation_plane: Option<crate::clip_handle::Handle>,
    /// A drag of a streamline seed handle under way.
    pub(crate) stream_drag: Option<crate::stream_handle::StreamDrag>,
    /// Where the seed handles were drawn last frame.
    pub(crate) stream_spots: Vec<crate::stream_handle::SeedSpot>,
    /// The colour window of a tree item, while open.
    pub(crate) color_edit: Option<crate::color_edit::ColorEdit>,
    /// The export window and its settings (File, "Export image…").
    pub(crate) export: crate::export_dialog::ExportDialog,
    /// The movie window and its settings (File, "Export movie…").
    pub(crate) movie: crate::movie_dialog::MovieDialog,
    /// The Derived fields window ("Derived fields…").
    pub(crate) derived: crate::derived::DerivedWindow,
    /// The Porous structure window.
    pub(crate) porous: crate::porous_panel::PorousWindow,
    /// The SPH particles panel is open.
    pub(crate) show_particles: bool,
    pub(crate) render: crate::render_panel::RenderPanel,
    /// The Probe history window and its reading.
    pub(crate) history: crate::probe_history::HistoryWindow,
    pub(crate) runs_ui: crate::run_monitor::RunMonitorWindow,
    /// The colour range over the steps of a series, read on its own
    /// thread (range mode steps).
    pub(crate) steps_range: crate::player::StepsRangeJob,
    /// The movie being made on its own thread, if one is.
    pub(crate) movie_job: Option<crate::movie_dialog::MovieJob>,
    /// A `foehn post derive` the Derived fields window started.
    pub(crate) foehn_job: Option<murmel_tools::foehn::Running>,
    /// The large mesh being read on its own thread, if one is.
    pub(crate) opening: Option<crate::opening::Opening>,
    /// The slow call beside the window and those waiting behind it.
    pub(crate) line: crate::beside::Line,
    /// Cells from which on calls go beside the window (tests set 0).
    pub(crate) slow_cells: usize,
    /// A mouse button is held.
    pub(crate) dragging: bool,
    /// The busy indicator: what it shows, whether it is the large one in
    /// the view, and the pictures of the glass (busy.rs).
    pub(crate) busy: murmel_busy::Busy,
    pub(crate) busy_large: bool,
    /// States of the indicator to draw over the window (busy_pictures.rs).
    #[cfg(test)]
    pub(crate) busy_sheet: Option<Vec<murmel_busy::Shown>>,
    pub(crate) glass: std::cell::RefCell<murmel_busy::Glass>,
    /// Meshes of at least this many bytes are read on their own thread.
    pub(crate) background_bytes: u64,
    /// The next background read waits for a message here (window tests
    /// hold it to click Cancel in time).
    #[cfg(test)]
    pub(crate) opening_gate: Option<std::sync::mpsc::Receiver<()>>,
    /// Keyboard focus: F6 regions, the focus ring, the arrow keys.
    pub(crate) focus: crate::focus::Focus,
    /// The width of the panel toggles at the right of the toolbar, as
    /// last drawn (the groups take the rest).
    toggles_w: f32,
    /// The same for the buttons at the right of the title bar.
    title_buttons_w: f32,
    /// The width the menus took in the last frame: egui's menu bar takes
    /// the whole row, so it is drawn in a part of this width only.
    pub(crate) menus_w: f32,
    /// The live bridge: where the window listens for agents (`None`: it
    /// does not), the listener while agents are allowed, why it could not
    /// start, and whether it was tried since agents were last allowed.
    pub(crate) bridge_path: Option<PathBuf>,
    pub(crate) bridge: Option<murmel_tools::live::Listener>,
    pub(crate) bridge_problem: Option<Diagnostic>,
    pub(crate) bridge_tried: bool,
    /// The measure mode (M, Shift + M, Shift + P) while it is on.
    pub(crate) measuring: Option<crate::measure::Measuring>,
    /// What measure points snap to (the toolbar's Snap menu).
    pub(crate) snap_kinds: Vec<murmel_engine::SnapKind>,
    /// The snap under the pointer, while nothing moves.
    pub(crate) snap_hover: Option<crate::measure::SnapHover>,
    /// Where the labels of measurements and probes were drawn last frame.
    pub(crate) measure_labels: Vec<crate::measure::Label>,
    /// The measurement or probe being renamed in the tree: its id and
    /// the text typed so far.
    pub(crate) measure_edit: Option<(String, String)>,
    /// The patch pick mode ("Define patches") while it is on.
    pub(crate) patching: Option<crate::patching::Patching>,
    /// The openings of a CAD part in the Flow space step.
    pub(crate) openings: crate::openings::OpeningsUi,
    /// The Prepare for meshing panel shows (right of the viewport).
    pub(crate) show_prepare: bool,
    /// The Blocking panel shows (right of the viewport, while a blocking
    /// is open).
    pub(crate) show_blocking: bool,
    /// The corner the Move tool drags (stage M2).
    pub(crate) block_drag: Option<usize>,
    /// The corner of 2D blocks being dragged, and the values of the
    /// panel being set ([`crate::flat_panel`]).
    pub(crate) flat_drag: Option<crate::flat_panel::CornerDrag>,
    pub(crate) flat_draft: crate::flat_panel::Draft,
    /// The 2D block and the place a right click opened the menu on, and
    /// the split its entry under the pointer would make, with the pass it
    /// was asked in.
    pub(crate) flat_menu: Option<(usize, [f64; 2])>,
    pub(crate) flat_split: Option<(u64, crate::flat_panel::Split)>,
    /// The drag that grows a block (stage M3: pull, sweep, extrude).
    pub(crate) block_grow: Option<crate::blocking_edit::Grow>,
    /// What `block.hover` was last asked for, so it is asked once per
    /// pointer place and view.
    pub(crate) block_hover_key: String,
    pub(crate) block_hover_revision: u64,
    /// The coordinates typed for a new corner in the Blocking panel.
    pub(crate) block_typed: [f64; 3],
    /// Since when the pointer rests on the viewport (the rock view of the
    /// Blocking editor starts 2.5 s after).
    pub(crate) rest_since: Option<f64>,
    /// The step of the panel that shows.
    pub(crate) prepare_step: murmel_engine::prepare::Step,
    /// The panel's status as last read, and for what.
    pub(crate) prepare_cache: Option<crate::prepare::StatusCache>,
    /// The Edges and Small features steps' own state.
    pub(crate) lines: crate::lines_step::LinesUi,
    /// The Flow space step's own state: the boxes and the running cut.
    pub(crate) resolution: crate::flow_space_step::ResolutionUi,
    /// `zone.list` as last read, and for which state ([`crate::zones_ui`]).
    pub(crate) heal_list: Option<crate::heal_step::HealList>,
    pub(crate) zone_list: Option<(u64, serde_json::Value)>,
    /// The chat panel is open (Shift + S).
    pub(crate) show_chat: bool,
    /// The chat is in a window of its own, not docked.
    pub(crate) chat_own: bool,
    /// What the chat panel keeps between frames: the line typed, the
    /// rows opened.
    pub(crate) chat_state: murmel_chat::panel::PanelState,
    /// The chat wakes the window when its assistant sends something.
    pub(crate) chat_wake: bool,
    /// The three programs' logos for the chat's rows (loaded when the
    /// panel first shows).
    pub(crate) chat_logos: Option<murmel_chat::panel::Logos>,
    /// The programs as the chat's side panel shows them, and when they
    /// were looked at.
    pub(crate) chat_programs: Vec<murmel_chat::panel::Program>,
    pub(crate) chat_looked: Option<std::time::Instant>,
    /// Where the chat panel was drawn last frame: files dropped there go
    /// to the chat, not to File, Open.
    pub(crate) chat_rect: Option<egui::Rect>,
    /// Files dropped while the chat shows, and when: they wait for the
    /// pointer's place (a drag from another program reports none).
    pub(crate) chat_drop: Option<(Vec<PathBuf>, f64)>,
    /// The role named last in the name popup; the next popup suggests
    /// the next free name of it.
    pub(crate) last_patch_role: murmel_mesh::PatchRole,
    /// `patch.list` as the patch panel last read it, and for what.
    pub(crate) patch_list: Option<crate::patching::ListCache>,
    /// What the pointer does in the pick mode (the panel's tool buttons).
    pub(crate) patch_tool: crate::patching::PatchTool,
    /// The pick tools' angles and brush radius, from your defaults when
    /// the pick mode first starts.
    pub(crate) pick: Option<murmel_engine::patches::PickSettings>,
    /// A box or a brush stroke being dragged in the pick mode.
    pub(crate) patch_drag: Option<crate::patching::PatchDrag>,
    /// The patch being renamed in the panel: its name and the text typed.
    pub(crate) patch_rename: Option<(String, String)>,
    /// A click on a patch's colour swatch waiting to switch its colour
    /// off or on: the patch's id and when it was clicked. It runs once
    /// the double-click time has passed, so a double-click opens the
    /// colour picker instead.
    pub(crate) swatch_click: Option<(String, f64)>,
    /// Where the viewport was drawn last frame (the SpaceMouse's cursor
    /// point, the window tests).
    pub(crate) viewport_rect: egui::Rect,
    /// The pointer over the viewport last frame, nothing in front of it
    /// (the SpaceMouse turns and zooms about it).
    pub(crate) viewport_hover: Option<egui::Pos2>,
}

/// A pause of the wheel this long (seconds) ends its undo step.
const WHEEL_PAUSE: f64 = 0.3;
/// How long a message stays in the status bar after it is first shown.
const ERROR_SECONDS: f64 = 10.0;

/// The height the list Colour by may take, in points: the quantities of a
/// usual result, the line and what follows it show without scrolling.
pub(crate) const LIST_HEIGHT: f32 = 640.0;

impl MurmelApp {
    pub fn new(cc: &eframe::CreationContext<'_>, open: Option<PathBuf>) -> Result<Self, String> {
        let tokens = Tokens::builtin()?;
        style::install(&cc.egui_ctx, &tokens);
        let mut session = Session::new(tokens);
        session.flow_waits = false;
        // The window opens a mesh first and hashes its files afterwards
        // (remembering them, so an unchanged file is not hashed again),
        // and a clip plane being dragged is cut on the GPU while the exact
        // cut is built on a thread of its own.
        session.hash_after_open = true;
        session.remember_checked = true;
        // Files opened go to File ▸ Open recent.
        session.remember_recent = true;
        session.cache_dir = settings::cache_dir();
        session.defer_clips = true;
        session.defer_blocks = true;
        // The window starts coloured by patch (the maintainer's card of
        // 2026-11-30); a saved default (view.color_by) wins. Patch colours
        // are remembered by name in patch-colors.toml.
        session.display.color_by = murmel_engine::ColorBy::Patch;
        session.remember_colors = true;
        // The chat's assistant answers on a thread of its own; the window
        // runs its calls every frame (chat_panel.rs).
        session.chat.background = true;
        let mut error = None;
        if let Some(dir) = settings::config_dir() {
            let (st, nav, problems) = settings::load(&dir, cfg!(target_os = "macos"));
            session.theme = st.theme;
            session.navigation = nav;
            session.view_cube = st.view_cube;
            session.spacemouse = st.spacemouse;
            session.agents = st.agents.enabled;
            session.defaults = st.defaults;
            session.formulas = st.formulas;
            session.export_presets = st.export_presets;
            session.keys = st.keys;
            murmel_tools::commands::adopt_new_keys(&mut session.keys, &st.keys_defaults);
            session.help = st.help;
            session.tree = st.tree;
            session.busy = st.busy;
            session.page = st.page;
            session.chat.provider = st.chat.provider;
            session.chat.pictures = st.chat.pictures;
            session.chat.web = st.chat.web;
            session.chat.python.clone_from(&st.chat.python);
            session.chat.models = st.chat.models;
            session.chat.local_url = st.chat.local_url;
            session.chat.cost_cap_usd = st.chat.cost_cap_usd;
            session.chat.text_size = st.chat.text_size;
            session.memory_budget = st.memory.budget_gib;
            session.convert_large = st.memory.convert_large;
            murmel_engine::defaults::start_view(&mut session);
            session.load_patch_colors();
            let mut problems = problems;
            if let Err(e) = session.set_colors(st.colors) {
                problems.push(format!("settings.toml colors: {e}"));
            }
            problems.extend(murmel_tools::commands::key_problems(&session.keys));
            if let Some(p) = problems.into_iter().next() {
                error = Some(Diagnostic::new("SET001", p));
            }
        }
        // A result opens coloured by its velocity (the maintainer's ask of
        // 2026-12-29), a mesh without one in the start colouring.
        session.display.start_color = Some(session.display.color_by);
        let keys = session.keys.clone();
        let gpu = cc.wgpu_render_state.as_ref().map(GpuView::new);
        let mut app = Self {
            session,
            i18n: I18n::english()?,
            gpu,
            error,
            error_since: None,
            notice: None,
            notice_since: None,
            session_path: None,
            drag: None,
            hover: None,
            settings_open: false,
            installed_theme: None,
            show_tree: true,
            show_props: false,
            tree_filter: String::new(),
            view_edit: None,
            focus_filter: false,
            props: None,
            commands: murmel_tools::commands::with_keys(&keys),
            keys_built: keys,
            bindings: None,
            palette: None,
            burrow: Default::default(),
            search_history: Default::default(),
            search_history_read: false,
            last_inputs: Default::default(),
            settings_jump: None,
            shortcuts_open: false,
            spacemouse_open: false,
            history_open: false,
            about_open: false,
            tricks: Default::default(),
            page_setup_open: false,
            help_view: None,
            flight: None,
            played_at: None,
            ride: Default::default(),
            route: Default::default(),
            ahead: None,
            now: 0.0,
            moving_edges: Default::default(),
            rotate_axis: murmel_engine::ScreenAxis::Z,
            rotate_deg: 90.0,
            threshold_edit: None,
            histogram: None,
            orbit_pivot: None,
            orbit_upside: None,
            zoom_armed: false,
            band: None,
            toolbar_compact: false,
            toolbar_full: 0.0,
            cube_move: None,
            cube_busy: false,
            cube_distance_edit: None,
            memory_edit: None,
            convert_offer: None,
            convert_remember: false,
            wheel_until: 0.0,
            puck: crate::puck::Puck::default(),
            clip_drag: None,
            clip_spots: Vec::new(),
            handle_outline: Vec::new(),
            menu_plane: None,
            rotation_plane: None,
            stream_drag: None,
            stream_spots: Vec::new(),
            color_edit: None,
            export: Default::default(),
            movie: Default::default(),
            derived: Default::default(),
            porous: Default::default(),
            show_particles: false,
            render: Default::default(),
            movie_job: None,
            foehn_job: None,
            history: Default::default(),
            runs_ui: Default::default(),
            steps_range: Default::default(),
            opening: None,
            line: Default::default(),
            slow_cells: crate::beside::SLOW_CELLS,
            dragging: false,
            busy: murmel_busy::Busy::default(),
            busy_large: false,
            #[cfg(test)]
            busy_sheet: None,
            glass: Default::default(),
            background_bytes: crate::opening::BACKGROUND_BYTES,
            #[cfg(test)]
            opening_gate: None,
            focus: crate::focus::Focus::default(),
            toggles_w: 90.0,
            title_buttons_w: 110.0,
            menus_w: 420.0,
            bridge_path: murmel_tools::live::socket_path(),
            bridge: None,
            bridge_problem: None,
            bridge_tried: false,
            measuring: None,
            snap_kinds: murmel_engine::SnapKind::DEFAULT.to_vec(),
            snap_hover: None,
            measure_labels: Vec::new(),
            measure_edit: None,
            patching: None,
            openings: Default::default(),
            show_prepare: false,
            show_blocking: false,
            block_drag: None,
            flat_drag: None,
            flat_draft: None,
            flat_menu: None,
            flat_split: None,
            block_grow: None,
            block_hover_key: String::new(),
            block_hover_revision: 0,
            block_typed: [0.0; 3],
            rest_since: None,
            prepare_step: murmel_engine::prepare::Step::Patches,
            prepare_cache: None,
            lines: Default::default(),
            resolution: Default::default(),
            heal_list: None,
            zone_list: None,
            show_chat: false,
            chat_own: false,
            chat_state: Default::default(),
            chat_wake: false,
            chat_logos: None,
            chat_programs: Vec::new(),
            chat_looked: None,
            chat_rect: None,
            chat_drop: None,
            last_patch_role: murmel_mesh::PatchRole::Inlet,
            patch_list: None,
            patch_rename: None,
            swatch_click: None,
            patch_tool: Default::default(),
            pick: None,
            patch_drag: None,
            viewport_rect: egui::Rect::NOTHING,
            viewport_hover: None,
            logo: style::logo_rgba(128).map(|(w, h, rgba)| {
                cc.egui_ctx.load_texture(
                    "murmelcraft-logo",
                    egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba),
                    egui::TextureOptions::LINEAR,
                )
            }),
        };
        app.share_keys();
        if let Some(p) = open {
            app.open_path(p);
        }
        Ok(app)
    }

    /// Call a tool on the session; a failure goes to the status bar.
    /// The same, with the whole envelope (for the agents' calls).
    pub(crate) fn call_envelope(&mut self, id: &str, input: Value) -> murmel_tools::Envelope {
        if !crate::beside::moves_the_view(id) {
            self.wait_for_line();
        }
        self.run_envelope(id, input)
    }

    /// Run a tool here and now (`beside.rs` keeps the order).
    pub(crate) fn run_envelope(&mut self, id: &str, input: Value) -> murmel_tools::Envelope {
        let before = self.session.camera.clone();
        let e = murmel_tools::call(id, input, &mut self.session);
        self.after_call(id, &before, e)
    }

    /// What the window does after a call of `id` that began with the view
    /// at `before`.
    pub(crate) fn after_call(
        &mut self,
        id: &str,
        before: &murmel_engine::Camera,
        e: murmel_tools::Envelope,
    ) -> murmel_tools::Envelope {
        // Jumps of the view fly there in 250 ms; drags and wheel steps
        // follow the pointer directly.
        if e.ok()
            && matches!(
                id,
                "view.standard"
                    | "view.rotate"
                    | "view.fit"
                    | "views.go"
                    | "feature.go"
                    | "heal.go"
                    | "journal.undo"
                    | "journal.redo"
            )
            && *before != self.session.camera
        {
            let from = match &self.flight {
                Some((a, t0)) => murmel_engine::Camera::lerp(
                    a,
                    before,
                    (self.now - t0) / crate::cube::FLIGHT_SECONDS,
                ),
                None => before.clone(),
            };
            self.flight = Some((from, self.now));
        }
        if e.ok() {
            self.route_called(id, &e.result);
        }
        // A new or opened porous structure shows its window.
        if e.ok() && matches!(id, "porous.new" | "porous.open" | "porous.house") {
            self.porous.open = true;
        }
        // So do particles just opened (not each step of a series).
        if e.ok() && matches!(id, "particles.open") {
            self.show_particles = true;
        }
        if e.ok() {
            // The person (or an agent) moved on: an older message no
            // longer describes what is on screen.
            if id == "mesh.open" || murmel_tools::JOURNALED.contains(&id) {
                self.set_error(None);
            }
            // Points placed on another mesh mean nothing on this one.
            if matches!(id, "mesh.open" | "mesh.close" | "session.load") {
                self.measuring = None;
                self.snap_hover = None;
                self.measure_edit = None;
                self.patching = None;
                self.patch_rename = None;
            }
            // Prepare for meshing opens by itself on an STL or a surface
            // file (the maintainer's card 10 of 2026-12-10) and closes on
            // a volume mesh.
            if matches!(id, "mesh.open" | "mesh.close" | "session.load") {
                self.show_prepare = id != "mesh.close" && self.patch_surface();
                // a CAD model starts at its flow space (the maintainer's
                // card of 2026-12-23), an STL at Heal while there is
                // something to heal, else straight at Patches (his
                // card of 2026-12-11)
                let st = murmel_engine::prepare::status(&self.session);
                self.prepare_step = if st.step_file.is_some() {
                    murmel_engine::prepare::Step::FlowSpace
                } else if st.surface
                    && matches!(
                        st.state(murmel_engine::prepare::Step::Heal),
                        murmel_engine::prepare::State::Look | murmel_engine::prepare::State::Stop
                    )
                {
                    murmel_engine::prepare::Step::Heal
                } else {
                    murmel_engine::prepare::Step::Patches
                };
            }
            if matches!(id, "mesh.open" | "mesh.close" | "session.load") {
                self.lines = Default::default();
                self.resolution = Default::default();
                self.openings = Default::default();
            }
            self.after_block_call(id);
            // Undo and Redo of the panel go to the step of the edit.
            if matches!(id, "prepare.undo" | "prepare.redo")
                && self.show_prepare
                && let Some(step) = e.result["step"]
                    .as_str()
                    .and_then(murmel_engine::prepare::Step::from_key)
                && step != self.prepare_step
            {
                self.open_prepare(step);
            }
            if matches!(
                id,
                "session.load" | "mesh.open" | "geometry.add" | "route.load"
            ) {
                // The first warning (a changed mesh, skipped items; what
                // is wrong with an STL surface; CAD faces of a STEP file
                // not drawn; a flight path far from the model) shows in
                // the status bar.
                let first = e.result["warnings"]
                    .as_array()
                    .and_then(|w| {
                        w.iter().find(|w| {
                            id != "mesh.open"
                                || w["code"]
                                    .as_str()
                                    .is_some_and(|c| murmel_mesh::WARNINGS.contains(&c))
                        })
                    })
                    .and_then(|w| {
                        let c = murmel_tools::code(w["code"].as_str()?)?;
                        Some(Diagnostic::new(c.code, w["message"].as_str()?))
                    });
                self.set_error(first);
            }
        } else {
            self.set_error(e.diagnostics.first().cloned());
        }
        e
    }

    /// Show a message in the status bar (or none); its time starts when
    /// it is first drawn.
    pub(crate) fn set_error(&mut self, d: Option<Diagnostic>) {
        self.error = d;
        self.error_since = None;
    }

    /// Drop the status bar's message `ERROR_SECONDS` after it was first
    /// shown, and wake the window then if nothing else does.
    fn expire_error(&mut self, ctx: &egui::Context) {
        if let Some(n) = self.notice_since
            && self.now - n > ERROR_SECONDS
        {
            self.notice = None;
            self.notice_since = None;
        } else if self.notice.is_some() {
            let since = *self.notice_since.get_or_insert(self.now);
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(
                (since + ERROR_SECONDS - self.now).max(0.05),
            ));
        }
        if self.error.is_none() {
            return;
        }
        let since = *self.error_since.get_or_insert(self.now);
        let left = since + ERROR_SECONDS - self.now;
        if left <= 0.0 {
            self.set_error(None);
        } else {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(left));
        }
    }

    /// Group the calls of one mouse gesture (while a button is held) and
    /// of one run of wheel or pinch steps (until a pause of
    /// `WHEEL_PAUSE`) into one undo step (UI spec: undo steps are
    /// gestures, not frames).
    fn group_steps(&mut self, ctx: &egui::Context) {
        let (held, wheel) = ctx.input(|i| {
            (
                i.pointer.any_down(),
                i.smooth_scroll_delta != egui::Vec2::ZERO || i.zoom_delta() != 1.0,
            )
        });
        if wheel {
            self.wheel_until = self.now + WHEEL_PAUSE;
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(WHEEL_PAUSE));
        }
        // A SpaceMouse gesture is one step too, until the cap rests.
        // A corner dragged by the Move tool keeps its gesture open for
        // the frame of the drop, so the weld there is the drag's step.
        let want = held
            || self.now < self.wheel_until
            || self.now < self.puck.until
            || self.block_drag.is_some()
            || self.block_grow.is_some();
        if want != self.session.journal.group_open() {
            self.call("journal.group", json!({ "open": want }));
        }
    }

    /// Open a mesh, or load a session file (`*.murmel`). A large mesh (a
    /// session's too) is read on a thread of its own first.
    pub(crate) fn open_path(&mut self, path: PathBuf) {
        self.open_path_as(path, murmel_engine::OpenMode::Fit);
    }

    /// [`MurmelApp::open_path`], a mesh opening as `mode` asks.
    pub(crate) fn open_path_as(&mut self, path: PathBuf, mode: murmel_engine::OpenMode) {
        use crate::opening::Then;
        // work comes first: a file opened is a file seen
        self.close_egg();
        let session = path
            .extension()
            .is_some_and(|e| e == murmel_engine::session_file::EXTENSION);
        if session {
            let mesh = std::fs::read_to_string(&path)
                .ok()
                .and_then(|t| murmel_engine::SessionFile::parse(&t).ok())
                .and_then(|f| f.mesh_path(&path))
                .filter(|m| self.session.mesh.as_ref().is_none_or(|o| &o.path != m));
            let background =
                mesh.is_some_and(|m| self.open_in_background(m, Then::Session(path.clone())));
            if !background {
                self.open_now(Then::Session(path));
            }
        } else if path.extension().is_some_and(|e| e == "json")
            && std::fs::read(&path).is_ok_and(|b| murmel_engine::flat::is_flat(&b))
        {
            // 2D blocks dropped on the window or named on the command line
            self.call("block.open", json!({"path": path}));
        } else if self.offer_convert(&path, mode) {
            // converted first, or asked
        } else if !self.open_in_background(path.clone(), Then::Mesh(path.clone(), mode)) {
            self.open_now(Then::Mesh(path, mode));
        }
    }

    /// Save the session where it was saved or loaded last; a new name
    /// (`ask`), or the first save, asks for the file.
    pub(crate) fn save_session(&mut self, ask: bool) {
        let path = match (&self.session_path, ask) {
            (Some(p), false) => Some(p.clone()),
            _ => {
                let ext = murmel_engine::session_file::EXTENSION;
                let mesh = self.session.mesh.as_ref().map(|m| m.path.clone());
                let stem = mesh
                    .as_ref()
                    .and_then(|p| p.file_stem())
                    .map_or("session".into(), |s| s.to_string_lossy().into_owned());
                let mut d = rfd::FileDialog::new()
                    .set_title(self.i18n.tr("session-save-title"))
                    .add_filter(self.i18n.tr("open-filter-session"), &[ext])
                    .set_file_name(format!("{stem}.{ext}"));
                if let Some(dir) = mesh.as_ref().and_then(|p| p.parent()) {
                    d = d.set_directory(dir);
                }
                d.save_file()
            }
        };
        if let Some(p) = path
            && self
                .call_now("session.save", json!({ "path": p }))
                .is_some()
        {
            self.session_path = Some(p);
        }
    }

    pub(crate) fn load_session_dialog(&mut self) {
        let picked = rfd::FileDialog::new()
            .set_title(self.i18n.tr("session-load-title"))
            .add_filter(
                self.i18n.tr("open-filter-session"),
                &[murmel_engine::session_file::EXTENSION],
            )
            .pick_file();
        if let Some(p) = picked {
            self.open_path(p);
        }
    }

    /// File ▸ Open: only the files of our three tools are listed, with
    /// no "All files" filter, so the system dialog greys out the rest
    /// (macOS; Linux and Windows hide them). Other tools' formats come in
    /// through File ▸ Import (the maintainer's cards of 2026-11-25).
    pub(crate) fn open_dialog(&mut self) {
        let session = murmel_engine::session_file::EXTENSION;
        let picked = self
            .file_dialog(self.i18n.tr("cmd-open"))
            .add_filter(
                self.i18n.tr("open-filter-ours"),
                &[session, "vtu", "vtkhdf", "toml"],
            )
            .add_filter(self.i18n.tr("open-filter-session"), &[session])
            .add_filter(self.i18n.tr("open-filter-meshes"), &["vtu", "vtkhdf"])
            // the system asks for the last part of an ending alone
            .add_filter(self.i18n.tr("open-filter-flow"), &["toml"])
            .pick_file();
        if let Some(p) = picked {
            self.open_path(p);
        }
    }

    /// The toolbar's Import and File ▸ Import ▸ Import a file: one dialog
    /// for every format of another tool, the other files greyed out
    /// (macOS; Linux and Windows hide them), so the format need not be
    /// said first (the maintainer's ask of 2027-01-01).
    ///
    /// An OpenFOAM mesh is a folder. The macOS dialog takes files and
    /// folders at once; where the system's cannot, a `.foam` file in the
    /// case stands for it, and Import ▸ OpenFOAM polyMesh takes folders.
    pub(crate) fn import_dialog(&mut self) {
        let dialog = |app: &Self, title: &str| {
            import::ALL.iter().fold(
                app.file_dialog(app.i18n.tr(title))
                    .add_filter(app.i18n.tr("import-filter-all"), &import::every()),
                |d, (key, endings)| d.add_filter(app.i18n.tr(key), endings),
            )
        };
        #[cfg(target_os = "macos")]
        let picked = {
            let mut picked = dialog(self, "import-title-folders").pick_file_or_folder();
            // Any other folder is a step on the way to a file: look into
            // it, as the dialog does on a double-click.
            while let Some(dir) = picked.as_deref().filter(|p| import::only_a_folder(p)) {
                picked = dialog(self, "import-title-again")
                    .set_directory(dir)
                    .pick_file_or_folder();
            }
            picked
        };
        #[cfg(not(target_os = "macos"))]
        let picked = dialog(self, "import-title").pick_file();
        if let Some(p) = picked {
            self.open_path(p);
        }
    }

    /// File ▸ Import ▸ OpenFOAM polyMesh: a case, `constant` or
    /// `polyMesh` folder.
    pub(crate) fn import_openfoam_dialog(&mut self) {
        let picked = self
            .file_dialog(self.i18n.tr("import-openfoam-title"))
            .pick_folder();
        if let Some(p) = picked {
            self.open_path(p);
        }
    }

    /// File ▸ Import ▸ Fluent mesh: a Fluent `.msh` (ASCII or binary, 3D)
    /// of a mesher. Import only, not Open: no Craft tool writes it (the
    /// maintainer's card of 2026-12-05).
    pub(crate) fn import_fluent_dialog(&mut self) {
        let picked = self
            .file_dialog(self.i18n.tr("import-fluent-title"))
            .add_filter(self.i18n.tr("import-filter-fluent"), import::FLUENT)
            .pick_file();
        if let Some(p) = picked {
            self.open_path(p);
        }
    }

    /// File ▸ Import ▸ VTK file: a .vtu or VTKHDF file of another tool.
    pub(crate) fn import_vtk_dialog(&mut self) {
        let picked = self
            .file_dialog(self.i18n.tr("import-vtk-title"))
            .add_filter(self.i18n.tr("import-filter-vtk"), import::VTK)
            .pick_file();
        if let Some(p) = picked {
            self.open_path(p);
        }
    }

    /// File ▸ Import ▸ STEP model: a CAD model (AP203, AP214 or AP242),
    /// opened as the model to work on (the maintainer's card of
    /// 2026-12-23), its faces cut into triangles at your default
    /// resolution.
    pub(crate) fn import_step_dialog(&mut self) {
        let picked = self
            .file_dialog(self.i18n.tr("import-step-title"))
            .add_filter(self.i18n.tr("import-filter-step"), import::STEP)
            .pick_file();
        if let Some(p) = picked {
            self.open_path(p);
        }
    }

    /// File ▸ Import ▸ STL surface: an STL of a CAD tool (ASCII or
    /// binary), opened as a surface whose named solids are its patches
    /// (the maintainer's card of 2026-11-29).
    pub(crate) fn import_stl_dialog(&mut self) {
        let picked = self
            .file_dialog(self.i18n.tr("import-stl-title"))
            .add_filter(self.i18n.tr("import-filter-stl"), import::STL)
            .pick_file();
        if let Some(p) = picked {
            self.open_path(p);
        }
    }

    /// A file dialog titled `title`, in the folder of the open mesh.
    pub(crate) fn file_dialog(&self, title: String) -> rfd::FileDialog {
        let d = rfd::FileDialog::new().set_title(title);
        match self.session.mesh.as_ref().and_then(|m| m.path.parent()) {
            Some(dir) => d.set_directory(dir),
            None => d,
        }
    }

    /// The tag of where the open mesh comes from: "KoflCraft",
    /// "OpenFOAM, imported".
    pub(crate) fn origin_tag(
        &self,
        origin: murmel_engine::origin::Origin,
        imported: bool,
    ) -> String {
        let name = self.i18n.tr(&format!("origin-{}", origin.key()));
        if imported {
            self.i18n
                .tr_args("origin-imported", &[("origin", name.into())])
        } else {
            name
        }
    }

    pub(crate) fn dark(&self, ctx: &egui::Context) -> bool {
        ctx.theme() == egui::Theme::Dark
    }

    fn apply_theme(&mut self, ctx: &egui::Context) {
        if self.installed_theme == Some(self.session.theme) {
            return;
        }
        ctx.set_theme(match self.session.theme {
            Theme::Dark => egui::ThemePreference::Dark,
            Theme::Light => egui::ThemePreference::Light,
            Theme::System => egui::ThemePreference::System,
        });
        self.installed_theme = Some(self.session.theme);
    }

    pub(crate) fn palette(&self, ctx: &egui::Context) -> &murmel_engine::theme::Palette {
        self.session.tokens.palette(self.dark(ctx))
    }

    fn title_bar(&mut self, ui: &mut Ui) {
        let p = self.palette(ui.ctx()).clone();
        let logo = color(self.session.tokens.mesh.logo);
        ui.horizontal_centered(|ui| {
            let (r, resp) = ui.allocate_exact_size(egui::vec2(22.0, 22.0), Sense::hover());
            match &self.logo {
                Some(t) => {
                    ui.painter().image(
                        t.id(),
                        r,
                        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                        Color32::WHITE,
                    );
                }
                None => {
                    ui.painter().rect_filled(r, 6.0, logo);
                }
            }
            let name = self.i18n.tr("app-name");
            resp.widget_info(|| WidgetInfo::labeled(Role::Image, true, name.clone()));
            // The menus beside the logo; the window's own title bar names
            // the application.
            // egui's menu bar takes all the width it is given, which hid
            // the file name and the buttons at the right: give it only
            // what its menus took.
            let h = ui.available_height();
            ui.allocate_ui(egui::vec2(self.menus_w.max(80.0), h), |ui| {
                self.menu_bar(ui)
            });
            ui.add_space(8.0);
            let file = self
                .session
                .mesh
                .as_ref()
                .map(|m| {
                    let name = m.path.file_name().map(|f| f.to_string_lossy().into_owned());
                    let dir = m
                        .path
                        .parent()
                        .and_then(|d| d.file_name())
                        .map(|d| d.to_string_lossy().into_owned());
                    match (dir, name) {
                        (Some(d), Some(n)) => format!("{d} / {n}"),
                        (_, Some(n)) => n,
                        _ => String::new(),
                    }
                })
                .unwrap_or_else(|| self.i18n.tr("app-no-file"));
            ui.add(egui::Label::new(RichText::new(file).color(color(p.text_secondary))).truncate());
            if let Some(m) = &self.session.mesh {
                let src = m.source();
                let tag = self.origin_tag(src.origin, src.imported());
                ui.label(
                    RichText::new(format!("· {tag}"))
                        .small()
                        .color(color(p.text_secondary)),
                );
            }
            // The buttons at the right, drawn left to right so that Tab
            // visits them in the order they show.
            let w = self.title_buttons_w;
            ui.add_space((ui.available_width() - w).max(0.0));
            let start = ui.cursor().min.x;
            let (glyph, next) = match self.session.theme {
                Theme::Dark => (icon::MOON, Theme::Light),
                Theme::Light => (icon::SUN, Theme::System),
                Theme::System => (icon::MONITOR, Theme::Dark),
            };
            let theme = self
                .i18n
                .tr(&format!("theme-{}", theme_key(self.session.theme)));
            let name = self.i18n.tr_args("theme-name", &[("theme", theme.into())]);
            let b = icon_button(ui, glyph, &name, "", false);
            let b = self.tip_as(b, "settings.set_theme", Some(name.clone()), None);
            self.focus.offer(Region::Title, &b);
            if b.clicked() {
                self.call("settings.set_theme", json!({ "theme": next }));
            }
            // Search or ask (the maintainer's card of 2026-12-01): a box
            // that opens the search, with its key.
            let name = self.i18n.tr("search-box");
            let key = self.key_of("window.palette");
            let key = key.split(", ").next().unwrap_or_default().to_string();
            let b = ui.add(
                egui::Button::new(
                    RichText::new(format!("{}  {name}", icon::SEARCH))
                        .color(color(p.text_secondary)),
                )
                .shortcut_text(RichText::new(key).monospace().small())
                .selected(self.palette.is_some())
                .min_size(egui::vec2(190.0, 26.0)),
            );
            b.widget_info(|| WidgetInfo::labeled(Role::Button, true, name.clone()));
            self.focus.offer(Region::Title, &b);
            if self.tip(b, "window.palette").clicked() {
                self.open_palette(String::new());
            }
            let settings = self.i18n.tr("settings-title");
            let b = icon_button(ui, icon::SETTINGS, &settings, "", self.settings_open);
            let b = self.tip_as(
                b,
                "window.settings",
                None,
                Some(self.i18n.tr("settings-tip")),
            );
            if b.clicked() {
                self.settings_open = !self.settings_open;
            }
            self.title_buttons_w = b.rect.max.x - start;
        });
    }

    /// The toolbar: the panel toggles at the right, the groups from the
    /// left. When the window is too narrow for all groups they scroll
    /// sideways under the toggles instead of drawing over them.
    fn toolbar(&mut self, ui: &mut Ui) {
        // Groups first and the toggles after them, so that Tab visits the
        // toolbar from left to right; the groups take what the toggles
        // (as wide as last frame) leave.
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            let room = (ui.available_width() - self.toggles_w).max(0.0);
            let size = egui::vec2(room, ui.available_height());
            ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
                ui.set_width(room);
                let out = egui::ScrollArea::horizontal()
                    .id_salt("toolbar-groups")
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                    .show(ui, |ui| {
                        let size = egui::vec2(0.0, ui.available_height());
                        ui.allocate_ui_with_layout(
                            size,
                            Layout::left_to_right(Align::Center),
                            |ui| self.toolbar_groups(ui),
                        );
                    });
                // Compact (no group names, short Colour by) when the full
                // toolbar would not fit, so the last group (Select, Faces)
                // never scrolls out of sight; the full width is measured
                // whenever the full toolbar is shown.
                let room = out.inner_rect.width();
                if !self.toolbar_compact {
                    self.toolbar_full = out.content_size.x;
                }
                let compact = needs_compact(self.toolbar_full, room);
                if compact != self.toolbar_compact {
                    self.toolbar_compact = compact;
                    ui.ctx().request_repaint();
                }
            });
            let start = ui.cursor().min.x;
            ui.separator();
            let tree = self.i18n.tr("toolbar-tree");
            let b = icon_button(ui, icon::LAYERS, &tree, "", self.show_tree);
            let line = self.i18n.tr("toolbar-tree-tip");
            if self.tip_as(b, "window.tree", None, Some(line)).clicked() {
                self.show_tree = !self.show_tree;
            }
            let props = self.i18n.tr("toolbar-properties");
            let b = icon_button(ui, icon::INFO, &props, "", self.show_props);
            let line = self.i18n.tr("toolbar-properties-tip");
            let b = self.tip_as(b, "window.properties", None, Some(line));
            if b.clicked() {
                self.show_props = !self.show_props;
            }
            let w = b.rect.max.x - start;
            if (w - self.toggles_w).abs() > 0.5 {
                self.toggles_w = w;
                ui.ctx().request_repaint();
            }
        });
    }

    /// The name of a toolbar group, left out when the toolbar is compact.
    fn group_label(&self, ui: &mut Ui, group: &str, secondary: Color32) {
        if !self.toolbar_compact {
            ui.label(
                RichText::new(
                    self.i18n
                        .tr(&format!("toolbar-group-{group}"))
                        .to_uppercase(),
                )
                .small()
                .color(secondary),
            );
        }
    }

    /// The groups of the toolbar: Open and Import, View, Display, Clip and Select.
    fn toolbar_groups(&mut self, ui: &mut Ui) {
        let secondary = color(self.palette(ui.ctx()).text_secondary);
        let open = self.i18n.tr("toolbar-open");
        let b = ui.add(egui::Button::new(
            RichText::new(format!("{}  {open}", icon::FOLDER_OPEN)).size(13.0),
        ));
        let b = self.tip_as(
            b,
            "window.open",
            None,
            Some(self.i18n.tr("toolbar-open-tip")),
        );
        b.widget_info(|| WidgetInfo::labeled(Role::Button, true, open.clone()));
        self.focus.offer(Region::Toolbar, &b);
        if b.clicked() {
            self.open_dialog();
        }
        let import = self.i18n.tr("toolbar-import");
        let b = ui.add(egui::Button::new(
            RichText::new(format!("{}  {import}", icon::IMPORT)).size(13.0),
        ));
        let line = self.i18n.tr("toolbar-import-tip");
        let b = self.tip_as(b, "window.import", None, Some(line));
        b.widget_info(|| WidgetInfo::labeled(Role::Button, true, import.clone()));
        if b.clicked() {
            self.import_dialog();
        }
        ui.separator();
        self.group_label(ui, "view", secondary);
        let fit = self.i18n.tr("toolbar-fit");
        let b = icon_button(ui, icon::SCAN, &fit, "", false);
        let line = self.i18n.tr("toolbar-fit-tip");
        if self.tip_as(b, "view.fit", None, Some(line)).clicked() {
            self.call("view.fit", json!({}));
        }
        let home = self.i18n.tr("toolbar-home");
        let b = icon_button(ui, icon::HOUSE, &home, "", false);
        let line = self.i18n.tr("toolbar-home-tip");
        if self
            .tip_as(b, "view.standard:home", None, Some(line))
            .clicked()
        {
            self.call("view.standard", json!({"view": "home"}));
        }
        let zoom = self.i18n.tr("toolbar-zoom-box");
        let tip = self.i18n.tr("toolbar-zoom-box-tip");
        let armed = self.zoom_armed;
        let b = icon_button(ui, icon::SCAN_SEARCH, &zoom, "", armed);
        let b = self.tip_as(b, "window.zoom_box", None, Some(tip));
        b.widget_info(|| WidgetInfo::selected(Role::Button, true, armed, zoom.clone()));
        if b.clicked() {
            self.arm_zoom_box(!armed);
        }
        let proj = self.session.camera.projection;
        let glyph = if self.session.camera.is_orthographic() {
            icon::SQUARE
        } else {
            icon::BOX
        };
        let short = self.i18n.tr(&format!("projection-short-{}", proj.key()));
        let long = self.i18n.tr(&format!("projection-{}", proj.key()));
        // The schlieren image along the line of sight keeps the view
        // orthographic (parallel light) while it shows.
        let sight = self.session.sight_shown();
        let b = ui.add_enabled(
            !sight,
            egui::Button::new(RichText::new(format!("{glyph}  {short}"))),
        );
        let b = if sight {
            b.on_disabled_hover_text(self.i18n.tr("toolbar-projection-sight"))
        } else {
            b
        };
        let line = self.i18n.tr("toolbar-projection-tip");
        let b = self.tip_as(b, "view.projection:next", Some(long.clone()), Some(line));
        let name = self
            .i18n
            .tr_args("projection-name", &[("mode", long.clone().into())]);
        b.widget_info(|| WidgetInfo::labeled(Role::Button, true, name.clone()));
        if b.clicked() {
            self.call("view.set_camera", json!({ "projection": proj.next() }));
        }
        // Right-click: start the window with this projection.
        let mut keep = None;
        b.context_menu(|ui| keep = self.view_default_entries(ui, "projection"));
        if let Some((tool, input)) = keep {
            self.call(tool, input);
        }
        // Mouse orbit: free past the poles, or a level turntable.
        let style = match self.session.navigation.orbit {
            OrbitStyle::Free => "free",
            OrbitStyle::Turntable => "turntable",
        };
        let short = self.i18n.tr(&format!("toolbar-orbit-{style}"));
        let b = ui.add(egui::Button::new(RichText::new(short.clone())));
        let line = self.i18n.tr("toolbar-orbit-tip");
        let long = self.i18n.tr(&format!("settings-orbit-{style}-tip"));
        let b = self.tip_as(
            b,
            "settings.orbit:toggle",
            Some(short.clone()),
            Some(format!("{long} {line}")),
        );
        let name = self
            .i18n
            .tr_args("toolbar-orbit-name", &[("style", short.into())]);
        b.widget_info(|| WidgetInfo::labeled(Role::Button, true, name.clone()));
        if b.clicked()
            && let Some(c) = self
                .commands
                .iter()
                .find(|c| c.id == "settings.orbit:toggle")
            && let Some((tool, input)) = c.input(&self.session)
        {
            self.call(tool, input);
        }
        ui.separator();
        self.group_label(ui, "display", secondary);
        let mode = self.session.display.render_mode;
        let mut pick_mode = None;
        let current = self.i18n.tr(&format!("render-mode-{}", mode.key()));
        let name = self
            .i18n
            .tr_args("render-mode-name", &[("mode", current.clone().into())]);
        let r = egui::ComboBox::from_id_salt("render-mode")
            .selected_text(current)
            .show_ui(ui, |ui| {
                for (i, m) in murmel_engine::RenderMode::ALL.into_iter().enumerate() {
                    let name = self.i18n.tr(&format!("render-mode-{}", m.key()));
                    if ui
                        .selectable_label(m == mode, format!("{}  {name}", i + 1))
                        .clicked()
                    {
                        pick_mode = Some(m);
                    }
                }
            });
        let line = self.i18n.tr("toolbar-render-mode-tip");
        let r = self.tip_as(
            r.response,
            "display.render_mode",
            Some(name.clone()),
            Some(line),
        );
        r.widget_info(|| WidgetInfo::labeled(Role::ComboBox, true, name.clone()));
        if let Some(m) = pick_mode.filter(|&m| m != mode) {
            self.call("display.render_mode", json!({ "mode": m }));
        }
        // Right-click: start the window in this render mode (a menu id of
        // its own, as the combo box's list has the response's).
        let mut keep = None;
        egui::Popup::context_menu(&r)
            .id(r.id.with("keep-default"))
            .show(|ui| keep = self.view_default_entries(ui, "render_mode"));
        if let Some((tool, input)) = keep {
            self.call(tool, input);
        }
        let by = self.session.display.color_by;
        let metric = self.session.display.metric;
        let mut pick = None;
        let mut open_derived = false;
        let label = self.i18n.tr("toolbar-color-by");
        let current = self.color_by_name();
        let text = if self.toolbar_compact {
            current.clone()
        } else {
            format!("{label}: {current}")
        };
        let r = egui::ComboBox::from_id_salt("color-by")
            .selected_text(text)
            .height(LIST_HEIGHT)
            .show_ui(ui, |ui| {
                // The quantities of a result come first, each by name (the
                // legend picks the component and the style); below a line,
                // what is not physics: the labels a mesher or solver
                // writes, the parts of the mesh and its quality.
                let (physical, labels) = self
                    .session
                    .fields()
                    .map(|f| {
                        let own = |v: Vec<&str>| v.into_iter().map(String::from).collect();
                        let (a, b) = f.names_by_kind();
                        (own(a), own(b))
                    })
                    .unwrap_or_else(|| (Vec::<String>::new(), Vec::<String>::new()));
                let shown = (by == murmel_engine::ColorBy::Field)
                    .then(|| self.session.display.field.as_ref().map(|c| c.name.clone()))
                    .flatten();
                let mut field_rows = |ui: &mut Ui, names: &[String]| {
                    for n in names {
                        let on = shown.as_ref() == Some(n);
                        let text = self
                            .i18n
                            .tr_args("field-menu-item", &[("name", n.clone().into())]);
                        if ui.selectable_label(on, text).clicked() && !on {
                            pick = Some(json!({"by": "field", "field": n}));
                        }
                    }
                };
                field_rows(ui, &physical);
                if !(physical.is_empty() && labels.is_empty()) {
                    if ui
                        .selectable_label(false, self.i18n.tr("cmd-derived"))
                        .clicked()
                    {
                        open_derived = true;
                    }
                    ui.separator();
                }
                field_rows(ui, &labels);
                for c in murmel_engine::ColorBy::ALL {
                    if matches!(
                        c,
                        murmel_engine::ColorBy::Quality | murmel_engine::ColorBy::Field
                    ) {
                        continue;
                    }
                    let name = self.i18n.tr(&format!("color-by-{}", c.key()));
                    if ui.selectable_label(c == by, name).clicked() {
                        pick = Some(json!({ "by": c }));
                    }
                }
                ui.separator();
                let quality = self.i18n.tr("color-by-quality");
                for m in murmel_engine::Metric::ALL {
                    let name = format!(
                        "{quality}: {}",
                        self.i18n.tr(&format!("metric-{}", m.key()))
                    );
                    let on = by == murmel_engine::ColorBy::Quality && m == metric;
                    if ui.selectable_label(on, name).clicked() && !on {
                        pick = Some(json!({"by": "quality", "metric": m}));
                    }
                }
            });
        let line = self.i18n.tr("toolbar-color-by-tip");
        let title = format!("{label}: {current}");
        let named = title.clone();
        r.response
            .widget_info(|| WidgetInfo::labeled(Role::ComboBox, true, named.clone()));
        // Right-click: start the window in this colouring (solid, patch,
        // role, cell type or zone).
        let r = self.tip_as(r.response, "window.color_by", Some(title), Some(line));
        let mut keep = None;
        if murmel_engine::defaults::START_COLORS.contains(&by) {
            egui::Popup::context_menu(&r)
                .id(r.id.with("keep-default"))
                .show(|ui| keep = self.view_default_entries(ui, "color_by"));
        }
        if let Some((tool, input)) = keep {
            self.call(tool, input);
        }
        if let Some(input) = pick.filter(|i| {
            i["by"] != json!(by) || i.get("metric").is_some() || i.get("field").is_some()
        }) {
            self.call("display.color_by", input);
        }
        if open_derived {
            self.open_derived();
        }
        self.explode_control(ui);
        ui.separator();
        self.clip_group(ui, secondary);
        ui.separator();
        self.measure_group(ui);
        ui.separator();
        self.select_group(ui, secondary);
    }

    /// The name of the colouring, with the metric in colour mode quality.
    pub(crate) fn color_by_name(&self) -> String {
        let d = &self.session.display;
        let by = self.i18n.tr(&format!("color-by-{}", d.color_by.key()));
        match d.color_by {
            murmel_engine::ColorBy::Quality => format!(
                "{by}: {}",
                self.i18n.tr(&format!("metric-{}", d.metric.key()))
            ),
            murmel_engine::ColorBy::Field => match self.session.field_values() {
                Some(v) => format!("{by}: {}", v.choice.title(v.vector)),
                None => by,
            },
            murmel_engine::ColorBy::Category => match &d.category {
                Some(n) => format!("{by}: {n}"),
                None => by,
            },
            _ => by,
        }
    }

    /// The Explode toggle beside the colouring, with the factor while
    /// it is on: the blocks (a whole-number cell field such as BlockId)
    /// or the zones drawn apart.
    fn explode_control(&mut self, ui: &mut Ui) {
        let has_mesh = self.session.mesh.is_some();
        let current = self.session.display.explode.as_ref().map(|e| e.factor);
        let name = self.i18n.tr("toolbar-explode");
        let line = self.i18n.tr("toolbar-explode-tip");
        ui.add_enabled_ui(has_mesh, |ui| {
            let b = ui.add(egui::Button::new(name.clone()).selected(current.is_some()));
            let b = self.tip_as(b, "display.explode:on", Some(name.clone()), Some(line));
            b.widget_info(|| WidgetInfo::labeled(Role::Button, true, name.clone()));
            if b.clicked() {
                let factor = if current.is_some() { 0.0 } else { 0.3 };
                self.call("display.explode", json!({ "factor": factor }));
            }
            if let Some(f) = current {
                let mut v = f;
                let r = ui.add(
                    egui::DragValue::new(&mut v)
                        .range(0.05..=4.0)
                        .speed(0.01)
                        .max_decimals(2),
                );
                r.widget_info(|| WidgetInfo::labeled(Role::SpinButton, true, name.clone()));
                if r.changed() && (v - f).abs() > 1e-9 {
                    self.call("display.explode", json!({ "factor": v }));
                }
            }
        });
    }

    /// The Clip group of the toolbar: the axis buttons (X, Y, Z), the
    /// cut mode, flip and the plane's position.
    fn clip_group(&mut self, ui: &mut Ui, secondary: Color32) {
        self.group_label(ui, "clip", secondary);
        let clip = self.session.display.clip().copied();
        let has_scene = self.session.has_scene();
        ui.add_enabled_ui(has_scene, |ui| {
            for (axis, n) in [("x", 0), ("y", 1), ("z", 2)] {
                let active = murmel_tools::commands::clips_along(&self.session, n);
                let name = self.i18n.tr(&format!("cmd-clip-{axis}"));
                let b = ui.add(
                    egui::Button::new(RichText::new(axis.to_uppercase()).size(13.0))
                        .selected(active)
                        .min_size(egui::vec2(28.0, 28.0)),
                );
                let b = self.tip(b, &format!("clip.set:{axis}"));
                b.widget_info(|| WidgetInfo::labeled(Role::Button, true, name.clone()));
                if b.clicked() {
                    let input = murmel_tools::commands::clip_axis(&self.session, n);
                    self.call("clip.set", input);
                }
            }
            let Some(c) = clip else {
                return;
            };
            let mode = c.mode;
            let mut pick = None;
            let current = self.i18n.tr(&format!("clip-mode-{}", mode.key()));
            let name = self
                .i18n
                .tr_args("clip-mode-name", &[("mode", current.clone().into())]);
            let r = egui::ComboBox::from_id_salt("clip-mode")
                .selected_text(current)
                .show_ui(ui, |ui| {
                    for m in murmel_engine::ClipMode::ALL {
                        let name = self.i18n.tr(&format!("clip-mode-{}", m.key()));
                        if ui.selectable_label(m == mode, name).clicked() {
                            pick = Some(m);
                        }
                    }
                });
            let line = self.i18n.tr("toolbar-clip-mode-tip");
            self.tip_as(r.response, "clip.set", Some(name.clone()), Some(line))
                .widget_info(|| WidgetInfo::labeled(Role::ComboBox, true, name.clone()));
            if let Some(m) = pick.filter(|&m| m != mode) {
                self.call("clip.set", json!({ "mode": m }));
            }
            let flip = self.i18n.tr("toolbar-clip-flip");
            let b = ui.button(flip);
            let line = self.i18n.tr("toolbar-clip-flip-tip");
            if self.tip_as(b, "clip.set:flip", None, Some(line)).clicked() {
                self.call("clip.set", json!({"flip": true}));
            }
            let bounds = self.session.scene_bounds();
            if !bounds.is_empty() {
                let (off, [lo, hi]) = c.offset(&bounds);
                let mut v = off;
                let name = self.i18n.tr("toolbar-clip-position");
                let r = ui.add_sized(
                    [120.0, 20.0],
                    egui::Slider::new(&mut v, lo..=hi).show_value(false),
                );
                let line = self.i18n.tr("toolbar-clip-position-tip");
                let r = self.tip_as(r, "clip.set", Some(name.clone()), Some(line));
                r.widget_info(|| WidgetInfo::slider(true, v, name.clone()));
                if r.changed() && v != off {
                    self.call("clip.set", json!({ "offset": v }));
                }
            }
        });
    }

    /// The Select group: what a click picks (cells or faces).
    fn select_group(&mut self, ui: &mut Ui, secondary: Color32) {
        self.group_label(ui, "select", secondary);
        let now = self.session.display.pick;
        for t in murmel_engine::PickTarget::ALL {
            let label = self.i18n.tr(&format!("toolbar-pick-{}", t.key()));
            let tip = self.i18n.tr(&format!("cmd-pick-{}", t.key()));
            let b = ui.add(egui::Button::new(RichText::new(&label).size(13.0)).selected(now == t));
            let b = self.tip(b, &format!("select.filter:{}", t.key()));
            b.widget_info(|| WidgetInfo::selected(Role::Button, true, now == t, tip.clone()));
            if b.clicked() && now != t {
                self.call("select.filter", json!({ "target": t }));
            }
        }
    }

    fn hint(&self) -> String {
        use murmel_engine::navigation::{Action, Button, Gesture};
        if self.zoom_armed || self.band.is_some() {
            return self.i18n.tr("zoom-box-hint");
        }
        if let Some(h) = self.measure_hint() {
            return h;
        }
        if let Some(h) = self.ride_hint() {
            return h;
        }
        if let Some(h) = self.record_hint() {
            return h;
        }
        if let Some(h) = self.route_hint() {
            return h;
        }
        if let Some(h) = self.patch_hint() {
            return h;
        }
        if let Some(h) = self.flow_hint() {
            return h;
        }
        if self.flat().is_some() {
            return self.i18n.tr("flat-hint");
        }
        let nav = &self.session.navigation;
        let describe = |action: Action| -> Option<String> {
            let b = nav.of(action).next()?;
            let mut parts = Vec::new();
            for (on, key) in [
                (b.mods.cmd, "mod-cmd"),
                (b.mods.ctrl, "mod-ctrl"),
                (b.mods.alt, "mod-alt"),
                (b.mods.shift, "mod-shift"),
            ] {
                if on {
                    parts.push(self.i18n.tr(key));
                }
            }
            parts.push(self.i18n.tr(match (b.gesture, b.button) {
                (Gesture::Scroll, _) => "input-scroll",
                (Gesture::Pinch, _) => "input-pinch",
                (_, Some(Button::Secondary)) => "input-secondary",
                (_, Some(Button::Middle)) => "input-middle",
                _ => "input-primary",
            }));
            Some(parts.join(" + "))
        };
        let mut out = Vec::new();
        for (a, key) in [
            (Action::Orbit, "hint-orbit"),
            (Action::Pan, "hint-pan"),
            (Action::Zoom, "hint-zoom"),
        ] {
            if let Some(input) = describe(a) {
                out.push(self.i18n.tr_args(key, &[("input", input.into())]));
            }
        }
        out.join(" · ")
    }

    fn status_bar(&mut self, ui: &mut Ui) {
        let p = self.palette(ui.ctx()).clone();
        let secondary = color(p.text_secondary);
        // What the bar says, for its node in the accessibility tree: the
        // message first, then the hint.
        let mut said: Vec<String> = Vec::new();
        let hint = self.hint();
        ui.horizontal_centered(|ui| {
            ui.label(RichText::new(&hint).small().color(secondary));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(self.session.unit().name())
                        .small()
                        .color(secondary),
                );
                self.agents_badge(ui, &mut said);
                self.puck_badge(ui, &mut said);
                if let Some(g) = &self.gpu {
                    ui.label(RichText::new(g.adapter.clone()).small().color(secondary));
                }
                if let Some(p) = self
                    .hover
                    .as_ref()
                    .and_then(|h| h.hit.as_ref())
                    .and_then(|h| h["point"].as_array())
                {
                    let c = |k: usize| {
                        format!("{:.4}", p.get(k).and_then(|v| v.as_f64()).unwrap_or(0.0))
                    };
                    ui.label(
                        RichText::new(self.i18n.tr_args(
                            "status-cursor",
                            &[("x", c(0).into()), ("y", c(1).into()), ("z", c(2).into())],
                        ))
                        .monospace()
                        .color(secondary),
                    );
                }
                let ms = ui.input(|i| i.stable_dt) * 1000.0;
                ui.label(
                    RichText::new(
                        self.i18n
                            .tr_args("status-frame", &[("ms", format!("{ms:.1}").into())]),
                    )
                    .monospace()
                    .color(secondary),
                );
                if self.opening_status(ui, &mut said)
                    || self.convert_status(ui, &mut said)
                    || self.blocks_status(ui, &mut said)
                    || self.preview_status(ui, &mut said)
                    || self.streams_status(ui, &mut said)
                    || self.cuts_status(ui, &mut said)
                    || self.busy_status(ui, &mut said)
                    || self.action_status(ui, &mut said)
                {
                } else if self.error.is_none()
                    && let Some(n) = &self.notice
                {
                    ui.label(RichText::new(n).small().color(secondary));
                    said.push(n.clone());
                } else if let Some(e) =
                    // What went wrong comes after the glass has emptied.
                    self
                        .error
                        .as_ref()
                        .filter(|_| !self.busy.draining(self.now))
                {
                    let text = self.i18n.tr_args(
                        "status-error",
                        &[
                            ("code", e.code.into()),
                            ("message", e.message.clone().into()),
                        ],
                    );
                    // A warning (a session's changed mesh) is amber.
                    let red = color(if e.severity == murmel_tools::Severity::Warning {
                        p.status_warn
                    } else {
                        p.status_error
                    });
                    ui.label(RichText::new(&text).small().color(red))
                        .on_hover_text(e.fix.unwrap_or(""));
                    // The alert glyph is painted left of the text, not
                    // put in it: a screen reader would read it.
                    let (g, _) = ui.allocate_exact_size(egui::vec2(14.0, 16.0), Sense::hover());
                    ui.painter().text(
                        g.center(),
                        egui::Align2::CENTER_CENTER,
                        icon::ALERT,
                        egui::FontId::proportional(12.0),
                        red,
                    );
                    said.push(text);
                } else if let Some(m) = &self.session.mesh {
                    let s = (m.surface.cells, m.surface.faces);
                    let sel = &self.session.display.selection;
                    let cells = self.i18n.tr_args(
                        "status-cells",
                        &[("cells", count(s.0).into()), ("faces", count(s.1).into())],
                    );
                    if sel.len() > 1 {
                        let text = self
                            .i18n
                            .tr_args("status-selected-many", &[("count", sel.len().into())]);
                        ui.label(RichText::new(&text).small());
                        said.push(text);
                    } else if let Some(&sel) = sel.first() {
                        let id = sel.id(&m.mesh);
                        let (area, name) = id.split_once(':').unwrap_or(("mesh", ""));
                        let name = if area == "kind" {
                            self.i18n.tr(&format!("kind-{name}"))
                        } else if id == "geometry:surface" {
                            self.i18n.tr("tree-mesh-surface")
                        } else {
                            name.to_string()
                        };
                        let area = self.i18n.tr(&format!("props-area-{area}"));
                        let text = self.i18n.tr_args(
                            "status-selected",
                            &[("area", area.into()), ("item", name.into())],
                        );
                        ui.label(RichText::new(&text).small());
                        said.push(text);
                    }
                    ui.label(RichText::new(&cells).small());
                    said.push(cells);
                    if let Some(r) = &self.session.series {
                        let text = match murmel_tools::series::shown_time(&self.session) {
                            Some(t) => self.i18n.tr_args(
                                "status-series-time",
                                &[
                                    ("time", format!("{t:.4}").into()),
                                    ("step", (r.entry().step as i64).into()),
                                ],
                            ),
                            None => self.i18n.tr_args(
                                "status-series-step",
                                &[("step", (r.entry().step as i64).into())],
                            ),
                        };
                        ui.label(RichText::new(&text).small().monospace());
                        said.push(text);
                    }
                }
            });
        });
        // The bar as one status node F6 can reach, so a screen reader
        // reads its message.
        said.push(hint);
        let name = said.join(". ");
        let resp = ui.interact(
            ui.max_rect(),
            ui.scope_id().with("status-node"),
            Sense::focusable_noninteractive(),
        );
        resp.widget_info(|| WidgetInfo::labeled(Role::Status, true, name.clone()));
        self.focus.offer(Region::Status, &resp);
    }

    fn settings_window(&mut self, ctx: &egui::Context) {
        if !self.settings_open {
            return;
        }
        let mut open = true;
        let title = self.i18n.tr("settings-title");
        let max_h = (ctx.content_rect().height() - 120.0).max(200.0);
        egui::Window::new(title)
            .open(&mut open)
            .resizable(false)
            .collapsible(false)
            .default_width(300.0)
            .show(ctx, |ui| {
                // Taller than a small screen: it scrolls.
                egui::ScrollArea::vertical()
                    .max_height(max_h)
                    .show(ui, |ui| {
                        self.settings_heading(ui, "settings-theme");
                        for t in [Theme::Dark, Theme::Light, Theme::System] {
                            let label = self.i18n.tr(&format!("theme-{}", theme_key(t)));
                            if ui.radio(self.session.theme == t, label).clicked() {
                                self.call("settings.set_theme", json!({ "theme": t }));
                            }
                        }
                        ui.add_space(8.0);
                        self.settings_heading(ui, "settings-tree");
                        ui.horizontal(|ui| {
                            for rows in murmel_engine::settings::TreeRows::ALL {
                                let label = self.i18n.tr(&format!("settings-tree-{}", rows.key()));
                                if ui.radio(self.session.tree.rows == rows, label).clicked() {
                                    self.call("settings.set_tree", json!({ "rows": rows }));
                                }
                            }
                        });
                        ui.add_space(8.0);
                        self.busy_settings(ui);
                        ui.add_space(8.0);
                        // The heading and the editor of every key and mouse binding
                        // on one line, so the window grows no taller.
                        ui.horizontal(|ui| {
                            self.settings_heading(ui, "settings-navigation");
                            if ui.small_button(self.i18n.tr("shortcuts-edit")).clicked() {
                                self.open_bindings(crate::shortcuts::Tab::Mouse);
                            }
                        });
                        let current = self.session.navigation.preset.clone();
                        for p in murmel_engine::navigation::PRESETS {
                            let label = self.i18n.tr(&format!("preset-{p}"));
                            if ui.radio(current == *p, label).clicked() {
                                self.call("settings.set_bindings", json!({ "preset": p }));
                            }
                        }
                        if current == "custom" {
                            let _ = ui.radio(true, self.i18n.tr("preset-custom"));
                        }
                        if ui
                            .small_button(self.i18n.tr("settings-spacemouse"))
                            .clicked()
                        {
                            self.spacemouse_open = true;
                        }
                        let mut z = self.session.navigation.zoom_to_cursor;
                        if ui
                            .checkbox(&mut z, self.i18n.tr("settings-zoom-to-cursor"))
                            .changed()
                        {
                            self.call("settings.set_bindings", json!({ "zoom_to_cursor": z }));
                        }
                        let mut inv = self.session.navigation.invert_zoom;
                        if ui
                            .checkbox(&mut inv, self.i18n.tr("settings-invert-zoom"))
                            .changed()
                        {
                            self.call("settings.set_bindings", json!({ "invert_zoom": inv }));
                        }
                        self.orbit_style_row(ui);
                        ui.add_space(8.0);
                        self.settings_heading(ui, "settings-view-cube");
                        self.cube_menu(ui, false);
                        ui.add_space(8.0);
                        self.agents_settings(ui);
                        ui.add_space(8.0);
                        self.tip_settings(ui);
                        ui.add_space(8.0);
                        self.settings_heading(ui, "settings-colors");
                        ui.horizontal(|ui| {
                            let current = self.session.tokens.mesh.solid;
                            let mut rgb = current.0;
                            let name = self.i18n.tr("settings-mesh-color");
                            let r = egui::color_picker::color_edit_button_srgb(ui, &mut rgb);
                            r.widget_info(|| {
                                WidgetInfo::labeled(Role::ColorWell, true, name.clone())
                            });
                            ui.label(&name);
                            if rgb != current.0 {
                                let hex = murmel_engine::Rgb(rgb).hex();
                                self.call("settings.set_colors", json!({ "solid": hex }));
                            }
                        });
                        self.sides_settings(ui);
                        // The clip handles in the theme shown (the other
                        // theme's are set when it shows, or by the tool).
                        let dark = self.dark(ui.ctx());
                        let theme = if dark { "dark" } else { "light" };
                        let g = *self.session.tokens.gizmo.colors(dark);
                        for (key, current) in
                            [("slide", g.slide), ("tilt", g.tilt), ("tilt2", g.tilt2)]
                        {
                            ui.horizontal(|ui| {
                                let mut rgb = current.0;
                                let name = self.i18n.tr(&format!("settings-gizmo-{key}"));
                                let r = egui::color_picker::color_edit_button_srgb(ui, &mut rgb);
                                r.widget_info(|| {
                                    WidgetInfo::labeled(Role::ColorWell, true, name.clone())
                                });
                                ui.label(&name);
                                if rgb != current.0 {
                                    let hex = murmel_engine::Rgb(rgb).hex();
                                    self.call(
                                        "settings.set_colors",
                                        json!({ "gizmo": { theme: { key: hex } } }),
                                    );
                                }
                            });
                        }
                        if self.session.colors != murmel_engine::MeshColors::default()
                            && ui.button(self.i18n.tr("settings-reset-colors")).clicked()
                        {
                            self.call("settings.set_colors", json!({"reset": true}));
                        }
                        ui.add_space(8.0);
                        self.defaults_settings(ui);
                        ui.add_space(8.0);
                        self.memory_settings(ui);
                        if let Some(d) = &self.session.config_dir {
                            ui.add_space(8.0);
                            ui.label(
                                RichText::new(self.i18n.tr_args(
                                    "settings-file",
                                    &[("path", d.display().to_string().into())],
                                ))
                                .small(),
                            );
                        }
                    });
            });
        self.settings_open &= open;
    }
}

impl MurmelApp {
    /// The memory budget: half the computer's memory, or one you set. A
    /// blocked mesh that needs more opens as an overview.
    fn memory_settings(&mut self, ui: &mut Ui) {
        use murmel_engine::memory::{MAX_GIB, MIN_GIB, gib, system_bytes};
        self.settings_heading(ui, "settings-memory");
        let mut automatic = self.session.memory_budget.is_none();
        let label = match system_bytes() {
            Some(b) => self
                .i18n
                .tr_args("settings-memory-half", &[("total", gib(b).into())]),
            None => self.i18n.tr("settings-memory-half-unknown"),
        };
        if ui.checkbox(&mut automatic, label).changed() {
            let input = if automatic {
                json!({ "automatic": true })
            } else {
                json!({ "budget_gib": gib(self.session.budget_bytes()).max(MIN_GIB) })
            };
            self.call("settings.set_memory", input);
        }
        if self.session.memory_budget.is_some() {
            let name = self.i18n.tr("settings-memory-budget");
            let mut g = self
                .memory_edit
                .or(self.session.memory_budget)
                .unwrap_or(MIN_GIB);
            ui.horizontal(|ui| {
                ui.label(&name);
                let r = ui.add(
                    egui::DragValue::new(&mut g)
                        .range(MIN_GIB..=MAX_GIB)
                        .speed(0.25)
                        .suffix(" GB")
                        .max_decimals(2),
                );
                r.widget_info(|| WidgetInfo::labeled(Role::SpinButton, true, name.clone()));
                if r.changed() {
                    self.memory_edit = Some(g);
                }
                let done = r.drag_stopped()
                    || (r.changed() && !r.dragged() && !r.has_focus())
                    || r.lost_focus();
                if done && let Some(v) = self.memory_edit.take() {
                    self.call("settings.set_memory", json!({ "budget_gib": v }));
                }
            });
        }
        let mut convert = self.session.convert_large;
        if ui
            .checkbox(&mut convert, self.i18n.tr("settings-memory-convert"))
            .changed()
        {
            self.call("settings.set_memory", json!({ "convert_large": convert }));
        }
        ui.label(
            RichText::new(self.i18n.tr_args(
                "settings-memory-note",
                &[("budget", gib(self.session.budget_bytes()).into())],
            ))
            .small(),
        );
    }

    /// Name the pane `ui` is drawn in and remember where it is (F6).
    fn region(&mut self, ui: &Ui, region: Region) {
        crate::focus::name_pane(ui, &self.i18n.tr(region.key()));
        self.focus.region(region, ui.max_rect());
    }

    /// F6 and Shift + F6: focus the first widget of the next region.
    pub(crate) fn cycle_region(&mut self, ctx: &egui::Context, forward: bool) {
        if let Some((_, id)) = self.focus.next(ctx, forward) {
            ctx.memory_mut(|m| m.request_focus(id));
            self.focus.visible = true;
        }
    }
}

pub(crate) fn theme_key(t: Theme) -> &'static str {
    match t {
        Theme::Dark => "dark",
        Theme::Light => "light",
        Theme::System => "system",
    }
}

/// A 28 px icon button with an accessible name and a tooltip.
pub(crate) fn icon_button(
    ui: &mut Ui,
    glyph: &str,
    name: &str,
    tip: &str,
    selected: bool,
) -> egui::Response {
    let b = ui.add(
        egui::Button::new(RichText::new(glyph).size(16.0))
            .selected(selected)
            .min_size(egui::vec2(28.0, 28.0)),
    );
    // An empty tip: the caller adds a rich one (crate::tips).
    let b = if tip.is_empty() {
        b
    } else {
        b.on_hover_text(tip)
    };
    let name = name.to_string();
    b.widget_info(|| WidgetInfo::labeled(Role::Button, true, name.clone()));
    b
}

impl eframe::App for MurmelApp {
    /// The chat's scripts and jobs end with the window.
    fn on_exit(&mut self) {
        self.session.chat.shut_down();
    }

    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.now = ctx.input(|i| i.time);
        self.settle_swatch_click(&ctx);
        self.expire_error(&ctx);
        self.focus.begin(&ctx);
        self.apply_theme(&ctx);
        self.apply_tip_delay(&ctx);
        self.puck(&ctx);
        self.group_steps(&ctx);
        self.serve_agents(&ctx);
        self.pump_chat(&ctx);
        self.rebuild_commands();
        self.egg_keys(&ctx);
        self.keys(&ctx);
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .filter(|p| !p.as_os_str().is_empty())
                .collect()
        });
        // with the chat open, a drop on it goes to the chat
        if let Some(paths) = self.route_drop(&ctx, dropped)
            && let Some(p) = paths.into_iter().next()
        {
            if crate::run_monitor::is_run_path(&p) {
                self.open_run(p);
            } else {
                self.open_path(p);
            }
        }
        let p = self.palette(&ctx).clone();
        let bar = |fill: murmel_engine::Rgb| {
            egui::Frame::NONE
                .fill(color(fill))
                .inner_margin(egui::Margin::symmetric(12, 0))
                .stroke(egui::Stroke::new(1.0, color(p.line)))
        };
        egui::Panel::top("title")
            .exact_size(36.0)
            .frame(bar(p.bg_app))
            .show(ui, |ui| {
                self.region(ui, Region::Title);
                self.title_bar(ui)
            });
        egui::Panel::top("toolbar")
            .exact_size(40.0)
            .frame(bar(p.bg_panel))
            .show(ui, |ui| {
                self.region(ui, Region::Toolbar);
                self.toolbar(ui)
            });
        egui::Panel::bottom("status")
            .exact_size(24.0)
            .frame(bar(p.bg_app))
            .show(ui, |ui| {
                self.region(ui, Region::Status);
                self.status_bar(ui)
            });
        if self.session.series.is_some() {
            egui::Panel::bottom("player")
                .exact_size(34.0)
                .frame(bar(p.bg_panel))
                .show(ui, |ui| {
                    self.region(ui, Region::Player);
                    self.player_bar(ui)
                });
        }
        if self.session.riding.is_some() {
            egui::Panel::bottom("ride")
                .exact_size(38.0)
                .frame(bar(p.bg_panel))
                .show(ui, |ui| {
                    self.region(ui, Region::Ride);
                    self.ride_bar(ui)
                });
        }
        if self.session.charts.as_ref().is_some_and(|c| c.visible) {
            egui::Panel::bottom("charts")
                .default_size(300.0)
                .size_range(180.0..=640.0)
                .resizable(true)
                .frame(
                    egui::Frame::NONE
                        .fill(color(p.bg_panel))
                        .inner_margin(egui::Margin::symmetric(12, 4))
                        .stroke(egui::Stroke::new(1.0, color(p.line))),
                )
                .show(ui, |ui| {
                    self.region(ui, Region::Charts);
                    self.chart_panel(ui)
                });
        }
        if self.show_tree {
            egui::Panel::left("tree")
                .default_size(264.0)
                .size_range(200.0..=480.0)
                .resizable(true)
                .frame(
                    egui::Frame::NONE
                        .fill(color(p.bg_panel))
                        .inner_margin(egui::Margin::symmetric(10, 0)),
                )
                .show(ui, |ui| {
                    self.region(ui, Region::Tree);
                    self.model_tree(ui)
                });
        }
        if let Some(page) = crate::tips::take_open(&ctx) {
            self.open_help(Some(page));
        }
        if self.help_view.is_some() {
            egui::Panel::right("help")
                .default_size(380.0)
                .size_range(280.0..=640.0)
                .resizable(true)
                .frame(
                    egui::Frame::NONE
                        .fill(color(p.bg_panel))
                        .inner_margin(egui::Margin::symmetric(12, 6))
                        .stroke(egui::Stroke::new(1.0, color(p.line))),
                )
                .show(ui, |ui| {
                    self.region(ui, Region::Help);
                    self.help_panel(ui)
                });
        }
        if self.show_chat && self.chat_own {
            self.chat_rect = None;
            self.chat_window(&ctx);
        } else if self.show_chat {
            // no margin: the chat paints its own grounds to the edges;
            // from 640 points on its side panel shows beside the chat, so
            // it opens that wide and the side panel shows at once (the
            // maintainer's Mac test of 2026-12-10)
            let r = egui::Panel::right("chat")
                .default_size(murmel_chat::panel::WIDE_FROM + 40.0)
                .size_range(320.0..=1100.0)
                .resizable(true)
                .frame(
                    egui::Frame::NONE
                        .fill(color(p.bg_panel))
                        .stroke(egui::Stroke::new(1.0, color(p.line))),
                )
                .show(ui, |ui| {
                    self.region(ui, Region::Chat);
                    self.chat_panel(ui)
                });
            self.chat_rect = Some(r.response.rect);
        } else {
            self.chat_rect = None;
        }
        if self.show_blocking {
            egui::Panel::right("blocking")
                .default_size(300.0)
                .size_range(240.0..=520.0)
                .resizable(true)
                .frame(
                    egui::Frame::NONE
                        .fill(color(p.bg_panel))
                        .inner_margin(egui::Margin::symmetric(12, 0))
                        .stroke(egui::Stroke::new(1.0, color(p.line))),
                )
                .show(ui, |ui| {
                    self.region(ui, Region::Blocking);
                    self.blocking_panel(ui)
                });
        } else if self.show_prepare {
            egui::Panel::right("prepare")
                .default_size(300.0)
                .size_range(240.0..=520.0)
                .resizable(true)
                .frame(
                    egui::Frame::NONE
                        .fill(color(p.bg_panel))
                        .inner_margin(egui::Margin::symmetric(12, 0))
                        .stroke(egui::Stroke::new(1.0, color(p.line))),
                )
                .show(ui, |ui| {
                    self.region(ui, Region::Patches);
                    self.prepare_panel(ui)
                });
        }
        self.take_render_ask();
        if self.render.open && !self.render.own {
            egui::Panel::right("render")
                .default_size(330.0)
                .size_range(280.0..=560.0)
                .resizable(true)
                .frame(
                    egui::Frame::NONE
                        .fill(color(p.bg_panel))
                        .inner_margin(egui::Margin::symmetric(12, 6))
                        .stroke(egui::Stroke::new(1.0, color(p.line))),
                )
                .show(ui, |ui| {
                    self.region(ui, Region::Render);
                    self.render_panel(ui)
                });
        }
        if self.porous.open && !self.porous.own {
            // docked like the Prepare and Blocking panels; its Detach
            // button moves it into a window of its own
            egui::Panel::right("porous")
                .default_size(340.0)
                .size_range(280.0..=560.0)
                .resizable(true)
                .frame(
                    egui::Frame::NONE
                        .fill(color(p.bg_panel))
                        .inner_margin(egui::Margin::symmetric(12, 6))
                        .stroke(egui::Stroke::new(1.0, color(p.line))),
                )
                .show(ui, |ui| {
                    self.region(ui, Region::Porous);
                    self.porous_panel(ui)
                });
        }
        if self.show_particles {
            egui::Panel::right("particles")
                .default_size(300.0)
                .size_range(260.0..=520.0)
                .resizable(true)
                .frame(
                    egui::Frame::NONE
                        .fill(color(p.bg_panel))
                        .inner_margin(egui::Margin::symmetric(12, 6))
                        .stroke(egui::Stroke::new(1.0, color(p.line))),
                )
                .show(ui, |ui| {
                    self.region(ui, Region::Particles);
                    self.particles_panel(ui)
                });
        }
        if self.show_props {
            egui::Panel::right("properties")
                .default_size(304.0)
                .size_range(220.0..=520.0)
                .resizable(true)
                .frame(
                    egui::Frame::NONE
                        .fill(color(p.bg_panel))
                        .inner_margin(egui::Margin::symmetric(12, 0)),
                )
                .show(ui, |ui| {
                    self.region(ui, Region::Properties);
                    self.properties(ui)
                });
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(color(p.viewport_bottom)))
            .show(ui, |ui| {
                self.region(ui, Region::Viewport);
                if !self.egg_view(ui) {
                    self.viewport(ui, frame)
                }
            });
        self.settings_window(&ctx);
        self.ride_ask(&ctx);
        self.spacemouse_window(&ctx);
        self.shortcuts_window(&ctx);
        self.history_window(&ctx);
        self.about_window(&ctx);
        self.tricks_window(&ctx);
        self.duck_window(&ctx);
        self.page_setup_window(&ctx);
        self.bindings_window(&ctx);
        self.palette_window(&ctx);
        self.name_popup(&ctx);
        self.color_window(&ctx);
        self.export_window(&ctx);
        self.derived_window(&ctx);
        self.route_window(&ctx);
        self.record_badge(&ctx);
        self.porous_window(&ctx);
        self.render_window(&ctx);
        self.convert_window(&ctx);
        self.poll_movie(&ctx);
        self.poll_line(&ctx);
        self.probe_history_window(&ctx);
        self.run_monitor_window(&ctx);
        // What these take in would be lost when the call beside the
        // window brings its session back; they look again after it.
        if !self.line.runs() {
            self.poll_foehn(&ctx);
            self.poll_probe_history(&ctx);
            self.follow_runs(&ctx);
            self.play_series(&ctx);
            self.play_ride(&ctx);
            self.read_steps_range(&ctx);
            self.poll_opening(&ctx);
            self.poll_cutting(&ctx);
            self.poll_blocks(&ctx);
            self.poll_preview(&ctx);
            self.poll_probes(&ctx);
            self.poll_streams(&ctx);
            self.poll_cuts(&ctx);
            self.poll_convert(&ctx);
            self.poll_digest(&ctx);
            self.poll_surface(&ctx);
        }
        self.movie_window(&ctx);
        self.follow_busy(&ctx);
        #[cfg(test)]
        self.paint_busy_sheet(&ctx);
        crate::focus::ring(&ctx, &self.focus, color(p.accent));
        self.focus.end(&ctx);
    }
}

/// Whether the toolbar must leave out its group names: when the full
/// toolbar, `full` points wide, is wider than the `room` it has (with half
/// a point for rounding). The full width is measured only while the full
/// toolbar shows, so the decision does not flicker.
pub(crate) fn needs_compact(full: f32, room: f32) -> bool {
    full > room + 0.5
}

#[cfg(test)]
mod toolbar_tests {
    /// Invariant: the toolbar turns compact exactly when the full one
    /// would scroll its last group (Select, Faces) out of sight, and back
    /// when there is room again. Breaks when the comparison is turned
    /// around or the full width is compared with itself; the window is
    /// otherwise checked by hand (a 1280 px window with colour by
    /// quality, which hid Faces before).
    #[test]
    fn compact_only_when_the_full_toolbar_does_not_fit() {
        assert!(super::needs_compact(1260.0, 1100.0));
        assert!(!super::needs_compact(1100.0, 1100.0));
        assert!(!super::needs_compact(1000.0, 1300.0));
    }
}
