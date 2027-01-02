//! The commands of the window: the keyboard map and the command palette
//! (UI spec, "Keyboard map and accessibility"). Each command is a call of
//! a registered tool with a fixed input, or with an input read from the
//! session (the selection, the next projection); the few that only change
//! the window (panels, the palette itself, file dialogs) are marked
//! `Window` and name the tool they end in, if any.
//!
//! The table is data, so the window, the shortcut sheet, `docs/keys.md`
//! and the tests all read the same keys.

use murmel_engine::keys::KeyMap;
use murmel_engine::navigation::{OrbitPivot, OrbitStyle};
use murmel_engine::{
    ColorBy, FieldMode, Item, Metric, Projection, Quality, RenderMode, Session, StandardView,
};
use murmel_mesh::PatchRole;
use murmel_mesh::step::Preset;
use murmel_mesh::units::Units;
use serde_json::{Value, json};

/// What a command does.
#[derive(Clone, Debug)]
pub enum Run {
    /// Call `tool` with a fixed input.
    Tool(&'static str, Value),
    /// Call `tool` with an input read from the session; `None` when the
    /// command does not apply now (nothing selected, no mesh).
    Dynamic(&'static str, fn(&Session) -> Option<Value>),
    /// A front-end action, named by the id after `window.`; it calls the
    /// tool given, if any, once the window has what it needs (a path from
    /// a file dialog).
    Window(Option<&'static str>),
}

/// When a command's keys act: the same key may run one command in each
/// scope, and the narrower scope wins while it holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Scope {
    Always,
    /// While the Blocking panel is open ([`EDITOR`]).
    Editor,
    /// While a ride along a streamline is under way ([`RIDING`]).
    Riding,
}

/// One command of the keyboard map and the palette.
#[derive(Clone, Debug)]
pub struct Command {
    /// `area.verb` or `area.verb:argument`; window actions are `window.*`.
    pub id: String,
    /// Translation key of the name shown in the palette and the sheet.
    pub label_key: String,
    /// Palette group (translation key `group-<group>`).
    pub group: &'static str,
    /// Keys, like `Ctrl+K`, `Alt+1`, `Shift+Left` or `F1`, in the form
    /// of [`murmel_engine::keys::canonical`]. `Ctrl` is the Command key
    /// on macOS. Empty for palette-only commands. [`with_keys`] puts
    /// your keys here.
    pub keys: Vec<String>,
    pub run: Run,
}

impl Command {
    /// Whether the command is one of the Blocking editor's own keys
    /// ([`EDITOR`]): it acts only while the Blocking panel is open.
    pub fn editor(&self) -> bool {
        self.scope() == Scope::Editor
    }

    /// When the command's keys act.
    pub fn scope(&self) -> Scope {
        match self.group {
            EDITOR => Scope::Editor,
            RIDING => Scope::Riding,
            _ => Scope::Always,
        }
    }

    /// The tool this command calls in the end, if any.
    pub fn tool(&self) -> Option<&'static str> {
        match &self.run {
            Run::Tool(t, _) | Run::Dynamic(t, _) => Some(t),
            Run::Window(t) => *t,
        }
    }

    /// The input to call the tool with now; `None` for a window command
    /// or one that does not apply.
    pub fn input(&self, s: &Session) -> Option<(&'static str, Value)> {
        match &self.run {
            Run::Tool(t, v) => Some((t, v.clone())),
            Run::Dynamic(t, f) => f(s).map(|v| (*t, v)),
            Run::Window(_) => None,
        }
    }
}

/// The palette groups in the order of the shortcut sheet; every command's
/// group is one of them (a test checks).
/// The group of the Blocking editor's own keys (the Final design, keys
/// decided 2026-12-14): they apply while the Blocking panel is open and
/// win there over MurmelCraft's other keys, so they may share a key with
/// one of those; within the group a key is bound once.
pub const EDITOR: &str = "editor";
/// The group of the ride's own keys: they apply while a ride along a
/// streamline is under way (Space, comma and period then belong to it, not
/// to the time series).
pub const RIDING: &str = "riding";

pub const GROUPS: &[&str] = &[
    "view",
    "edit",
    "file",
    "window",
    "display",
    "geometry",
    "field",
    "clip",
    "cutout",
    "slice",
    "ride",
    RIDING,
    "region",
    "patch",
    "blocking",
    EDITOR,
    "measure",
    "series",
    "runs",
    "selection",
    "settings",
    "help",
];

/// The views with keys (the numeric keypad's layout: 1 front, 3 right,
/// 7 top; Ctrl for the opposite view). egui cannot tell the keypad's
/// digits from the top row's, so the views take Alt (decided 2026-11-23)
/// and the plain digits stay the render modes.
const VIEW_KEYS: [(&str, &str); 6] = [
    ("front", "Alt+1"),
    ("back", "Ctrl+Alt+1"),
    ("right", "Alt+3"),
    ("left", "Ctrl+Alt+3"),
    ("top", "Alt+7"),
    ("bottom", "Ctrl+Alt+7"),
];

/// The corners selected in the open blocking, in the order picked;
/// `None` without a blocking.
fn selected_corners(s: &Session) -> Option<Vec<usize>> {
    let b = s.blocking.as_ref()?;
    Some(
        b.selection
            .iter()
            .filter_map(|p| match p {
                murmel_engine::blocking::Pick::Corner(v) => Some(*v),
                _ => None,
            })
            .collect(),
    )
}

/// The selected block edge of the open blocking, if one is.
fn selected_edge(s: &Session) -> Option<[usize; 2]> {
    s.blocking.as_ref()?.selection.iter().find_map(|p| match p {
        murmel_engine::blocking::Pick::Edge(e) => Some(*e),
        _ => None,
    })
}

/// How many selected faces of the open blocking are outside faces.
fn selected_outside_faces(s: &Session) -> Option<usize> {
    let b = s.blocking.as_ref()?;
    Some(
        b.selection
            .iter()
            .filter(|p| match p {
                murmel_engine::blocking::Pick::Face(k) => b.outside_face(*k).is_some(),
                _ => false,
            })
            .count(),
    )
}

/// The ids of the selected items (the mesh left out); `None` when there
/// are none.
fn selected(s: &Session) -> Option<Vec<String>> {
    let mesh = s.mesh_or_empty();
    let ids: Vec<String> = s
        .display
        .selection
        .iter()
        .filter(|&&i| i != Item::Mesh)
        .map(|i| i.id(mesh))
        .collect();
    (!ids.is_empty()).then_some(ids)
}

/// The input of `schlieren.set` that makes a new schlieren image: from
/// the density or the temperature, else from the scalar field shown;
/// `None` when the result has none of them (the tree's add button and the
/// commands use it).
pub fn schlieren_new(s: &Session) -> Option<Value> {
    use murmel_engine::schlieren;
    let m = s.mesh.as_ref()?;
    if m.fields.is_empty() {
        return None;
    }
    if schlieren::source(&m.fields, &schlieren::Image::default()).is_ok() {
        return Some(json!({}));
    }
    let shown = s
        .display
        .field
        .as_ref()
        .filter(|_| s.display.color_by == ColorBy::Field)?;
    let f = m.fields.fields().iter().find(|f| {
        f.name == shown.name
            && f.components == 1
            && f.location != murmel_mesh::Location::Boundary
            && f.name != schlieren::FIELD
    })?;
    Some(json!({"source": f.name}))
}

/// The command that gives the schlieren image look `l` (made if there is
/// none yet); a plain function per look, as [`Run::Dynamic`] holds no
/// captured state.
fn schlieren_look(l: murmel_engine::schlieren::Look) -> fn(&Session) -> Option<Value> {
    use murmel_engine::schlieren::Look;
    fn with(s: &Session, l: Look) -> Option<Value> {
        let mut input = match &s.display.schlieren {
            Some(_) => json!({"enabled": true}),
            None => schlieren_new(s)?,
        };
        input["look"] = json!(l.key());
        Some(input)
    }
    match l {
        Look::Exponential => |s| with(s, Look::Exponential),
        Look::KnifeEdge => |s| with(s, Look::KnifeEdge),
        Look::Colour => |s| with(s, Look::Colour),
        Look::Shadowgraph => |s| with(s, Look::Shadowgraph),
    }
}

/// The geometry the Geometry commands act on, with whether it shows and
/// its look: the case's, or without a mesh the added one selected last,
/// else the one added last.
fn geometry_now(s: &Session) -> Option<(String, bool, murmel_engine::MeshLook)> {
    let d = &s.display;
    if s.mesh.is_some() && d.surface_stands() {
        let g = &d.mesh_surface;
        return Some(("geometry:surface".into(), g.shown, g.look));
    }
    if s.mesh.is_some() {
        return Some(("geometry:case".into(), d.geometry.shown, d.geometry_look()));
    }
    let k = crate::geometry::current(s)?;
    let g = &d.added[k];
    Some((format!("geometry:{}", k + 1), g.shown, g.look))
}

/// The command that gives that geometry the look `l`; a plain function
/// per look, as for [`schlieren_look`].
fn geometry_look(l: murmel_engine::MeshLook) -> fn(&Session) -> Option<Value> {
    use murmel_engine::MeshLook;
    fn with(s: &Session, l: MeshLook) -> Option<Value> {
        let (id, ..) = geometry_now(s)?;
        Some(json!({ "geometry": id, "look": l }))
    }
    match l {
        MeshLook::Faces => |s| with(s, MeshLook::Faces),
        MeshLook::SeeThrough => |s| with(s, MeshLook::SeeThrough),
        MeshLook::Outline => |s| with(s, MeshLook::Outline),
    }
}

/// Whether the open mesh has a surface to show in its place.
fn has_surface(s: &Session) -> bool {
    s.mesh.is_some() && !s.display.surface_model
}

/// The commands that give the mesh's surface its lines and its colours.
fn surface_lines(l: murmel_engine::mesh_surface::SurfaceLines) -> fn(&Session) -> Option<Value> {
    use murmel_engine::mesh_surface::SurfaceLines as L;
    match l {
        L::None => |s| has_surface(s).then(|| json!({"lines": "none"})),
        L::Features => |s| has_surface(s).then(|| json!({"lines": "features"})),
        L::Mesh => |s| has_surface(s).then(|| json!({"lines": "mesh"})),
    }
}

fn surface_paint(c: murmel_engine::mesh_surface::SurfacePaint) -> fn(&Session) -> Option<Value> {
    use murmel_engine::mesh_surface::SurfacePaint as P;
    match c {
        P::Solid => |s| has_surface(s).then(|| json!({"color": "solid"})),
        P::Patch => |s| has_surface(s).then(|| json!({"color": "patch"})),
    }
}

/// The input that cuts the open STEP file at `preset`.
fn resolution(s: &Session, preset: Preset) -> Option<Value> {
    s.step_model().map(|_| json!({"preset": preset}))
}

/// The input that says the open surface model is in `unit`.
fn model_unit(s: &Session, unit: Units) -> Option<Value> {
    let m = s.mesh.as_ref()?;
    (surface_open(s) && !m.mesh.metadata.contains_key("step_sha256"))
        .then(|| json!({ "unit": unit }))
}

/// Whether gaps between the parts of the open STEP file are listed.
fn any_gap(s: &Session) -> bool {
    s.flow_facts().is_some_and(|f| !f.gaps.is_empty())
}

/// Whether the open mesh is a surface model the patch tools edit.
fn surface_open(s: &Session) -> bool {
    s.mesh
        .as_ref()
        .is_some_and(murmel_engine::patches::editable)
}

/// A surface whose triangles the Heal step can repair: not a STEP file's,
/// which are cut from its CAD faces.
fn healable(s: &Session) -> bool {
    surface_open(s) && s.step_model().is_none()
}

/// The value of the current quality metric at or above which `share` of
/// the cells lie (the worst ones); `None` without a mesh.
fn worst_share(s: &Session, share: f64) -> Option<f64> {
    let m = s.mesh.as_ref()?;
    let owned;
    let q = match &s.display.quality {
        Some(q) => q.as_ref(),
        None => {
            owned = Quality::compute(&m.mesh);
            &owned
        }
    };
    let mut v: Vec<f32> = q.values(s.display.metric).to_vec();
    if v.is_empty() {
        return None;
    }
    v.sort_unstable_by(|a, b| a.total_cmp(b));
    let k = ((v.len() as f64 * (1.0 - share)).floor() as usize).min(v.len() - 1);
    Some(v[k] as f64)
}

/// Move the clip plane by `share` of its range (towards the side cut
/// away for a positive share, so more is cut).
fn clip_step(s: &Session, share: f64) -> Option<Value> {
    let c = *s.display.clip()?;
    let (off, [lo, hi]) = c.offset(&s.scene_bounds());
    Some(json!({"offset": (off - share * (hi - lo)).clamp(lo, hi)}))
}

/// Whether the current clip plane cuts now, normal to world axis `k`
/// (0 is x), whichever side it cuts away.
pub fn clips_along(s: &Session, k: usize) -> bool {
    s.display
        .active_clip()
        .is_some_and(|c| c.normal[k].abs() > 0.999)
}

/// The X, Y and Z of the clip plane: along world axis `k`, or off when it
/// already cuts along it (the maintainer's ask of 2026-12-24). The
/// toolbar's buttons use it too.
pub fn clip_axis(s: &Session, k: usize) -> Value {
    if clips_along(s, k) {
        json!({"enabled": false})
    } else {
        let axis = ["x", "y", "z"][k];
        json!({ "axis": axis })
    }
}

/// The input of a `Dynamic` command, read from the session.
type Input = fn(&Session) -> Option<Value>;

/// A tilt of the clip plane, when there is one.
fn tilt(s: &Session, axis: &str, deg: f64) -> Option<Value> {
    s.display
        .clip()
        .map(|_| json!({ "axis": axis, "deg": deg }))
}

/// The saved view `by` places after the one the camera is at (the first
/// or the last when it is at none), wrapping round.
fn step_view(s: &Session, by: isize) -> Option<Value> {
    let views = &s.display.views;
    if views.is_empty() {
        return None;
    }
    let n = views.len() as isize;
    let k = match views.iter().position(|v| v.camera == s.camera) {
        Some(at) => (at as isize + by).rem_euclid(n),
        None if by > 0 => 0,
        None => n - 1,
    };
    Some(json!({"name": views[k as usize].name}))
}

fn cmd(
    id: impl Into<String>,
    label_key: impl Into<String>,
    group: &'static str,
    keys: &[&'static str],
    run: Run,
) -> Command {
    Command {
        id: id.into(),
        label_key: label_key.into(),
        group,
        keys: keys.iter().map(|k| k.to_string()).collect(),
        run,
    }
}

/// What turns part `k` of the gas on or off: a new one from the field
/// found by its name, else the one shown.
pub fn gas_part(s: &Session, k: murmel_engine::gas::Kind) -> Option<Value> {
    use murmel_engine::gas;
    let m = s.mesh.as_ref()?;
    if let Some(p) = s.display.gas.as_ref().and_then(|g| g.part(k)) {
        return Some(json!({"part": k, "enabled": !p.enabled}));
    }
    if gas::find_field(&m.fields, k).is_some() {
        return Some(json!({"part": k}));
    }
    let shown = s.display.field.as_ref().map(|f| f.name.as_str());
    let name = (shown.into_iter())
        .chain(m.fields.names())
        .find(|n| gas::usable(&m.fields, n, false))?;
    Some(json!({"part": k, "field": name}))
}

/// Every command, in the order of the shortcut sheet.
pub fn commands() -> Vec<Command> {
    use Run::{Dynamic, Tool, Window};
    let mut v = vec![
        cmd(
            "window.open",
            "cmd-open",
            "file",
            &["Ctrl+O"],
            Window(Some("mesh.open")),
        ),
        // File ▸ Import: the formats of other tools (the maintainer's
        // cards of 2026-11-25; no default key, Ctrl+Shift+O is free).
        // The first takes every format in one dialog, as the toolbar's
        // Import button does.
        cmd(
            "window.import",
            "cmd-import",
            "file",
            &[],
            Window(Some("mesh.open")),
        ),
        cmd(
            "window.import_openfoam",
            "cmd-import-openfoam",
            "file",
            &[],
            Window(Some("mesh.open")),
        ),
        cmd(
            "window.import_fluent",
            "cmd-import-fluent",
            "file",
            &[],
            Window(Some("mesh.open")),
        ),
        cmd(
            "window.import_vtk",
            "cmd-import-vtk",
            "file",
            &[],
            Window(Some("mesh.open")),
        ),
        cmd(
            "window.import_step",
            "cmd-import-step",
            "file",
            &[],
            Window(Some("mesh.open")),
        ),
        cmd(
            "window.import_stl",
            "cmd-import-stl",
            "file",
            &[],
            Window(Some("mesh.open")),
        ),
        cmd(
            "mesh.close",
            "cmd-close",
            "file",
            &["Ctrl+W"],
            Dynamic("mesh.close", |s| {
                // (a porous structure has its own Close)
                let d = &s.display;
                (s.mesh.is_some()
                    || s.particles.is_some()
                    || !d.added.is_empty()
                    || d.parcels.is_some()
                    || d.devices.is_some())
                .then(|| json!({}))
            }),
        ),
        cmd(
            "recent.clear",
            "cmd-recent-clear",
            "file",
            &[],
            Tool("recent.clear", json!({})),
        ),
        cmd(
            "search.clear_history",
            "cmd-search-clear-history",
            "file",
            &[],
            Tool("search.clear_history", json!({})),
        ),
        cmd(
            "window.session_save",
            "cmd-session-save",
            "file",
            &["Ctrl+S"],
            Window(Some("session.save")),
        ),
        cmd(
            "window.session_save_as",
            "cmd-session-save-as",
            "file",
            &["Ctrl+Shift+S"],
            Window(Some("session.save")),
        ),
        cmd(
            "window.session_load",
            "cmd-session-load",
            "file",
            &[],
            Window(Some("session.load")),
        ),
        cmd(
            "window.screenshot",
            "cmd-screenshot",
            "file",
            &[],
            Window(Some("view.screenshot")),
        ),
        cmd(
            "window.export_image",
            "cmd-export-image",
            "file",
            &["Ctrl+Shift+E"],
            Window(Some("export.image")),
        ),
        cmd(
            "window.export_again",
            "cmd-export-again",
            "file",
            &["Ctrl+Alt+E"],
            Window(Some("export.image")),
        ),
        cmd(
            "window.restore_view",
            "cmd-restore-view",
            "file",
            &[],
            Window(Some("export.restore_view")),
        ),
        cmd(
            "window.slice_export",
            "cmd-slice-export",
            "file",
            &[],
            Window(Some("slice.export")),
        ),
        cmd(
            "window.export_movie",
            "cmd-export-movie",
            "file",
            &["Ctrl+Shift+M"],
            Window(Some("export.movie")),
        ),
        // Closes the window (macOS takes Cmd + Q itself first, to the same
        // end).
        cmd("window.quit", "cmd-quit", "file", &["Ctrl+Q"], Window(None)),
        cmd(
            "window.palette",
            "cmd-palette",
            "window",
            &["S", "Ctrl+K"],
            Window(None),
        ),
        // The chat panel (the maintainer's card of 2026-12-01: Shift+S,
        // beside S for search); its lines end in chat.send.
        cmd(
            "window.chat",
            "cmd-chat",
            "window",
            &["Shift+S"],
            Window(Some("chat.send")),
        ),
        // The chat in a window of its own, for a second screen (the
        // maintainer's card of 2026-12-09); the same again docks it.
        cmd(
            "window.chat_window",
            "cmd-chat-window",
            "window",
            &[],
            Window(Some("chat.send")),
        ),
        cmd(
            "chat.new",
            "cmd-chat-new",
            "window",
            &[],
            Tool("chat.new", json!({})),
        ),
        cmd(
            "chat.stop",
            "cmd-chat-stop",
            "window",
            &[],
            Tool("chat.stop", json!({})),
        ),
        cmd(
            "window.shortcuts",
            "cmd-shortcuts",
            "window",
            &["Ctrl+Slash"],
            Window(None),
        ),
        cmd("window.tree", "cmd-tree", "window", &["T"], Window(None)),
        cmd(
            "window.properties",
            "cmd-properties",
            "window",
            &["P"],
            Window(None),
        ),
        cmd(
            "window.filter",
            "cmd-filter",
            "window",
            &["Ctrl+F"],
            Window(None),
        ),
        cmd(
            "window.next_region",
            "cmd-next-region",
            "window",
            &["F6"],
            Window(None),
        ),
        cmd(
            "window.previous_region",
            "cmd-previous-region",
            "window",
            &["Shift+F6"],
            Window(None),
        ),
        cmd(
            "window.settings",
            "cmd-settings",
            "window",
            &[],
            Window(None),
        ),
        cmd(
            "window.minimize",
            "cmd-minimize",
            "window",
            &["Ctrl+M"],
            Window(None),
        ),
        cmd(
            "window.fullscreen",
            "cmd-fullscreen",
            "window",
            &["F11"],
            Window(None),
        ),
        // The shortcut editor: keys (settings.set_keys) and mouse bindings
        // (settings.set_bindings) in one window.
        cmd(
            "window.edit_shortcuts",
            "cmd-edit-shortcuts",
            "settings",
            &[],
            Window(Some("settings.set_keys")),
        ),
        // The SpaceMouse page: speeds, axes, mode and the buttons.
        cmd(
            "window.spacemouse",
            "cmd-spacemouse",
            "settings",
            &[],
            Window(Some("settings.set_spacemouse")),
        ),
        // Connect again when the puck does not answer (another program
        // held the driver, or the first connection did not take).
        cmd(
            "spacemouse.reconnect",
            "cmd-spacemouse-reconnect",
            "settings",
            &["Alt+M"],
            Tool("spacemouse.reconnect", json!({})),
        ),
        cmd(
            "view.fit",
            "cmd-fit",
            "view",
            // The SpaceMouse's right side button (the maintainer's card of
            // 2026-11-29: left Home, right Fit).
            &["F", "SpaceMouse2"],
            Tool("view.fit", json!({})),
        ),
        // Arms the rubber band: the next drag in the viewport draws a box
        // and zooms into it, then the mouse navigates again (one box per
        // press, the maintainer's card of 2026-11-25). Z is the Z clip.
        cmd(
            "window.zoom_box",
            "cmd-zoom-box",
            "view",
            &["W"],
            Window(Some("view.zoom_box")),
        ),
        cmd(
            "view.standard:home",
            "cmd-home",
            "view",
            // R beside F: fit, then home, is the full view reset (the
            // maintainer's request of 2026-12-22).
            &["Home", "R", "SpaceMouse1"],
            Tool("view.standard", json!({"view": "home"})),
        ),
    ];
    for view in StandardView::cube() {
        let name = view.name();
        let keys: Vec<&'static str> = VIEW_KEYS
            .iter()
            .filter(|(n, _)| *n == name)
            .map(|(_, k)| *k)
            .collect();
        v.push(cmd(
            format!("view.standard:{name}"),
            format!("view-{name}"),
            "view",
            &keys,
            Tool("view.standard", json!({ "view": name })),
        ));
    }
    v.push(cmd(
        "view.projection:next",
        "cmd-projection-next",
        "view",
        &["5"],
        Dynamic("view.set_camera", |s| {
            Some(json!({"projection": s.camera.projection.next()}))
        }),
    ));
    for p in [
        Projection::PerspectiveOrthoFaces,
        Projection::Perspective,
        Projection::Orthographic,
    ] {
        v.push(cmd(
            format!("view.projection:{}", p.key()),
            format!("projection-{}", p.key()),
            "view",
            &[],
            Tool("view.set_camera", json!({ "projection": p })),
        ));
    }
    // The plane handles and their dashed outline, one switch (the
    // maintainer's cards of 2026-12-13: Shift + H, beside H hide and
    // Alt + H show all).
    v.push(cmd(
        "display.handles:toggle",
        "cmd-handles-toggle",
        "view",
        &["Shift+H"],
        Dynamic("display.handles", |s| {
            Some(json!({"show": s.display.hide_handles}))
        }),
    ));
    // How a mouse orbit turns (the maintainer's card of 2027-01-01:
    // screen axes by default): the switch steps
    // through the styles, so one key compares them.
    v.push(cmd(
        "settings.orbit:toggle",
        "cmd-orbit-style-toggle",
        "view",
        &[],
        Dynamic("settings.set_bindings", |s| {
            Some(json!({"orbit": s.navigation.orbit.next()}))
        }),
    ));
    for style in OrbitStyle::ALL {
        v.push(cmd(
            format!("settings.orbit:{}", style.key()),
            format!("cmd-orbit-style-{}", style.key()),
            "view",
            &[],
            Tool("settings.set_bindings", json!({ "orbit": style })),
        ));
    }
    for pivot in OrbitPivot::ALL {
        v.push(cmd(
            format!("settings.orbit_pivot:{}", pivot.key()),
            format!("cmd-orbit-pivot-{}", pivot.key()),
            "view",
            &[],
            Tool("settings.set_bindings", json!({ "orbit_pivot": pivot })),
        ));
    }
    // The way back to a level horizon after a free turn.
    v.push(cmd(
        "view.orbit:level",
        "cmd-orbit-level",
        "view",
        &[],
        Tool("view.set_camera", json!({ "roll_deg": 0.0 })),
    ));
    // What the window shows while work goes on (the maintainer's cards of
    // 2026-12-25).
    for i in murmel_engine::settings::Indicator::ALL {
        v.push(cmd(
            format!("settings.busy:{}", i.key()),
            format!("cmd-busy-{}", i.key()),
            "view",
            &[],
            Tool("settings.set_busy", json!({ "indicator": i })),
        ));
    }
    // The unit of temperatures; the colour bar's menu has every quantity
    // (the maintainer's ask of 2027-01-01).
    for (name, unit) in [("celsius", "°C"), ("kelvin", "K"), ("fahrenheit", "°F")] {
        v.push(cmd(
            format!("display.set_unit:{name}"),
            format!("cmd-unit-{name}"),
            "view",
            &[],
            Tool(
                "display.set_unit",
                json!({"quantity": "temperature", "unit": unit}),
            ),
        ));
    }
    v.push(cmd(
        "settings.set_units:reset",
        "cmd-units-reset",
        "view",
        &[],
        Tool("settings.set_units", json!({"reset": true})),
    ));
    // The model tree's row height (the maintainer's card of 2026-12-08).
    for rows in murmel_engine::settings::TreeRows::ALL {
        v.push(cmd(
            format!("settings.tree:{}", rows.key()),
            format!("cmd-tree-rows-{}", rows.key()),
            "view",
            &[],
            Tool("settings.set_tree", json!({ "rows": rows })),
        ));
    }
    for (dir, key, yaw, pitch) in [
        ("left", "Left", 15.0, 0.0),
        ("right", "Right", -15.0, 0.0),
        ("up", "Up", 0.0, -15.0),
        ("down", "Down", 0.0, 15.0),
    ] {
        v.push(cmd(
            format!("view.orbit:{dir}"),
            format!("cmd-orbit-{dir}"),
            "view",
            &[key],
            Tool("view.orbit", json!({"yaw_deg": yaw, "pitch_deg": pitch})),
        ));
    }
    for (dir, key, f) in [
        (
            "left",
            "Shift+Left",
            (|s| Some(json!({"dx_px": -0.05 * s.viewport[1]}))) as fn(&Session) -> Option<Value>,
        ),
        ("right", "Shift+Right", |s| {
            Some(json!({"dx_px": 0.05 * s.viewport[1]}))
        }),
        ("up", "Shift+Up", |s| {
            Some(json!({"dy_px": -0.05 * s.viewport[1]}))
        }),
        ("down", "Shift+Down", |s| {
            Some(json!({"dy_px": 0.05 * s.viewport[1]}))
        }),
    ] {
        v.push(cmd(
            format!("view.pan:{dir}"),
            format!("cmd-pan-{dir}"),
            "view",
            &[key],
            Dynamic("view.pan", f),
        ));
    }
    v.push(cmd(
        "window.save_view",
        "cmd-views-save",
        "view",
        &["Ctrl+B"],
        // The window names the view in the person's language.
        Window(Some("views.save")),
    ));
    v.push(cmd(
        "views.go:next",
        "cmd-views-next",
        "view",
        &["V"],
        Dynamic("views.go", |s| step_view(s, 1)),
    ));
    v.push(cmd(
        "views.go:previous",
        "cmd-views-previous",
        "view",
        &["Shift+V"],
        Dynamic("views.go", |s| step_view(s, -1)),
    ));
    v.push(cmd(
        "view.zoom:in",
        "cmd-zoom-in",
        "view",
        &["Plus", "Equals"],
        Tool("view.zoom", json!({"factor": 0.8})),
    ));
    v.push(cmd(
        "view.zoom:out",
        "cmd-zoom-out",
        "view",
        &["Minus"],
        Tool("view.zoom", json!({"factor": 1.25})),
    ));
    for (axis, sign, deg) in [
        ("z", "plus", 90.0),
        ("z", "minus", -90.0),
        ("x", "plus", 90.0),
        ("x", "minus", -90.0),
        ("y", "plus", 90.0),
        ("y", "minus", -90.0),
    ] {
        v.push(cmd(
            format!("view.rotate:{axis}-{sign}"),
            format!("cmd-rotate-{axis}-{sign}"),
            "view",
            &[],
            Tool("view.rotate", json!({"axis": axis, "deg": deg})),
        ));
    }
    // Render settings (the maintainer's cards of 2026-12-21): the panel,
    // in a window of its own, each light and each material preset for
    // every surface.
    v.push(cmd(
        "window.render",
        "cmd-render",
        "view",
        &[],
        Window(Some("render.set")),
    ));
    v.push(cmd(
        "window.render_window",
        "cmd-render-window",
        "view",
        &[],
        Window(None),
    ));
    v.push(cmd(
        "window.sky_open",
        "cmd-sky-open",
        "view",
        &[],
        Window(Some("render.set")),
    ));
    // (your own sky has its file first: window.sky_open)
    let built_in =
        |e: &murmel_engine::look::Environment| *e != murmel_engine::look::Environment::Sky;
    for e in murmel_engine::look::Environment::ALL
        .into_iter()
        .filter(built_in)
    {
        v.push(cmd(
            format!("render.set:{}", e.key()),
            format!("cmd-render-env-{}", e.key()),
            "view",
            &[],
            Tool("render.set", json!({"environment": e.key()})),
        ));
    }
    v.push(cmd(
        "render.set:smooth",
        "cmd-render-smooth",
        "view",
        &[],
        Dynamic("render.set", |s| Some(json!({"smooth": !s.look.smooth}))),
    ));
    v.push(cmd(
        "render.set:floor",
        "cmd-render-floor",
        "view",
        &[],
        Dynamic("render.set", |s| {
            Some(json!({"floor": !s.look.floor.shown}))
        }),
    ));
    for p in murmel_engine::look::Preset::ALL {
        v.push(cmd(
            format!("render.material:{}", p.key()),
            format!("cmd-render-preset-{}", p.key()),
            "view",
            &[],
            Tool("render.material", json!({"preset": p.key()})),
        ));
    }
    for (i, m) in RenderMode::ALL.into_iter().enumerate() {
        const DIGITS: [&str; 4] = ["1", "2", "3", "4"];
        v.push(cmd(
            format!("display.render_mode:{}", m.key()),
            format!("render-mode-{}", m.key()),
            "display",
            &[DIGITS[i]],
            Tool("display.render_mode", json!({"mode": m})),
        ));
    }
    // The case's geometry: G shows or hides it (its cells still give
    // the results), its look in the palette (plan of 2026-12-01).
    v.push(cmd(
        "geometry.set:toggle",
        "cmd-geometry-toggle",
        "geometry",
        &["G"],
        Dynamic("geometry.set", |s| {
            let (id, shown, _) = geometry_now(s)?;
            Some(json!({"geometry": id, "shown": !shown}))
        }),
    ));
    for l in murmel_engine::MeshLook::ALL {
        v.push(cmd(
            format!("geometry.set:look-{}", l.key()),
            format!("cmd-geometry-look-{}", l.key()),
            "geometry",
            &[],
            Dynamic("geometry.set", geometry_look(l)),
        ));
    }
    // Alt+T: the geometry see-through, or back to its faces.
    v.push(cmd(
        "geometry.set:see-through",
        "cmd-geometry-see-through",
        "geometry",
        &["Alt+T"],
        Dynamic("geometry.set", |s| {
            let (id, _, now) = geometry_now(s)?;
            let look = if now == murmel_engine::MeshLook::SeeThrough {
                murmel_engine::MeshLook::Faces
            } else {
                murmel_engine::MeshLook::SeeThrough
            };
            Some(json!({ "geometry": id, "look": look, "shown": true }))
        }),
    ));
    // Shift+T: the volume mesh, or its surface in its place (the
    // maintainer's cards of 2026-12-30).
    v.push(cmd(
        "geometry.surface:toggle",
        "cmd-mesh-surface-toggle",
        "geometry",
        &["Shift+T"],
        Dynamic("geometry.surface", |s| {
            has_surface(s).then(|| json!({"toggle": true}))
        }),
    ));
    v.push(cmd(
        "geometry.surface:outer_only",
        "cmd-mesh-surface-outer",
        "geometry",
        &[],
        Dynamic("geometry.surface", |s| {
            has_surface(s).then(|| json!({"outer_only": !s.display.mesh_surface.outer_only}))
        }),
    ));
    for l in murmel_engine::mesh_surface::SurfaceLines::ALL {
        v.push(cmd(
            format!("geometry.surface:lines-{}", l.key()),
            format!("cmd-mesh-surface-lines-{}", l.key()),
            "geometry",
            &[],
            Dynamic("geometry.surface", surface_lines(l)),
        ));
    }
    for c in murmel_engine::mesh_surface::SurfacePaint::ALL {
        v.push(cmd(
            format!("geometry.surface:color-{}", c.key()),
            format!("cmd-mesh-surface-color-{}", c.key()),
            "geometry",
            &[],
            Dynamic("geometry.surface", surface_paint(c)),
        ));
    }
    // More geometries beside the case's (stage 4): add one from a file,
    // remove the one selected or all.
    v.push(cmd(
        "window.geometry_add",
        "cmd-geometry-add",
        "geometry",
        &["Shift+G"],
        Window(Some("geometry.add")),
    ));
    v.push(cmd(
        "window.scenery_add",
        "cmd-scenery-add",
        "geometry",
        &[],
        Window(Some("geometry.add")),
    ));
    v.push(cmd(
        "geometry.remove",
        "cmd-geometry-remove",
        "geometry",
        &[],
        Dynamic("geometry.remove", |s| {
            (!s.display.added.is_empty()).then(|| json!({}))
        }),
    ));
    v.push(cmd(
        "geometry.remove:all",
        "cmd-geometry-remove-all",
        "geometry",
        &[],
        Dynamic("geometry.remove", |s| {
            (!s.display.added.is_empty()).then(|| json!({"all": true}))
        }),
    ));
    v.push(cmd(
        "window.color_by",
        "cmd-color-by-menu",
        "display",
        &["C"],
        Window(None),
    ));
    for c in ColorBy::ALL.into_iter().filter(|&c| c != ColorBy::Quality) {
        v.push(cmd(
            format!("display.color_by:{}", c.key()),
            format!("cmd-color-by-{}", c.key()),
            "display",
            &[],
            Tool("display.color_by", json!({"by": c})),
        ));
    }
    v.push(cmd(
        "display.explode:on",
        "cmd-explode-on",
        "display",
        &[],
        Tool("display.explode", json!({"factor": 0.3})),
    ));
    v.push(cmd(
        "display.explode:off",
        "cmd-explode-off",
        "display",
        &[],
        Tool("display.explode", json!({"factor": 0.0})),
    ));
    // Fields: the colouring one key away (B cycles flat, smooth and
    // banded; L turns the contour lines on and off), the rest in the
    // palette. They act on the field shown now.
    v.push(cmd(
        "field.style:next_mode",
        "cmd-field-next-mode",
        "field",
        &["B"],
        Dynamic("field.style", |s| {
            let v = s.field_values()?;
            let next = match s.field_style().mode {
                FieldMode::Flat => FieldMode::Smooth,
                FieldMode::Smooth => FieldMode::Banded,
                FieldMode::Banded => FieldMode::Flat,
            };
            Some(json!({"field": v.choice.name, "mode": next}))
        }),
    ));
    v.push(cmd(
        "field.style:lines",
        "cmd-field-lines",
        "field",
        &["L"],
        Dynamic("field.style", |s| {
            let v = s.field_values()?;
            Some(json!({"field": v.choice.name, "lines": !s.field_style().lines}))
        }),
    ));
    for m in FieldMode::ALL {
        v.push(cmd(
            format!("field.style:{}", m.key()),
            format!("cmd-field-mode-{}", m.key()),
            "field",
            &[],
            Tool("field.style", json!({ "mode": m })),
        ));
    }
    v.push(cmd(
        "field.style:reverse",
        "cmd-field-reverse",
        "field",
        &[],
        Dynamic("field.style", |s| {
            let v = s.field_values()?;
            Some(json!({"field": v.choice.name, "reverse": !s.field_style().reverse}))
        }),
    ));
    for r in ["field", "shown", "symmetric", "fixed", "steps"] {
        v.push(cmd(
            format!("field.style:range-{r}"),
            format!("cmd-field-range-{r}"),
            "field",
            &[],
            Tool("field.style", json!({ "range": r })),
        ));
    }
    v.push(cmd(
        "field.style:map-auto",
        "cmd-field-map-auto",
        "field",
        &[],
        Tool("field.style", json!({"map": "auto"})),
    ));
    for id in murmel_engine::colormap::ids() {
        v.push(cmd(
            format!("field.style:map-{id}"),
            format!("colormap-{id}"),
            "field",
            &[],
            Tool("field.style", json!({ "map": id })),
        ));
    }
    v.push(cmd(
        "field.style:reset",
        "cmd-field-reset",
        "field",
        &[],
        Tool("field.style", json!({"reset": true})),
    ));
    // Derived fields: the catalogue window, and each quantity at once
    // with its inputs found by name.
    v.push(cmd(
        "window.derived",
        "cmd-derived",
        "field",
        &[],
        Window(Some("field.derive")),
    ));
    // The calculator: the same window, its formula field focused.
    v.push(cmd(
        "window.calculator",
        "cmd-calculator",
        "field",
        &[],
        Window(Some("field.calculate")),
    ));
    for q in murmel_engine::derive::Quantity::ALL {
        v.push(cmd(
            format!("field.derive:{}", q.key()),
            format!("cmd-derive-{}", q.key()),
            "field",
            &[],
            Tool("field.derive", json!({"quantity": q.key()})),
        ));
    }
    for m in Metric::ALL {
        v.push(cmd(
            format!("display.color_by:quality-{}", m.key()),
            format!("cmd-color-by-quality-{}", m.key()),
            "display",
            &[],
            Tool("display.color_by", json!({"by": "quality", "metric": m})),
        ));
    }
    v.push(cmd(
        "display.threshold:worst",
        "cmd-threshold-worst",
        "display",
        &[],
        Dynamic("display.threshold", |s| {
            worst_share(s, 0.1).map(|t| json!({ "value": t }))
        }),
    ));
    v.push(cmd(
        "display.threshold:clear",
        "cmd-threshold-clear",
        "display",
        &[],
        Dynamic("display.threshold", |s| {
            s.display.threshold.map(|_| json!({ "value": null }))
        }),
    ));
    let axes: [(&str, &'static str, Input); 3] = [
        ("x", "X", |s| Some(clip_axis(s, 0))),
        ("y", "Y", |s| Some(clip_axis(s, 1))),
        ("z", "Z", |s| Some(clip_axis(s, 2))),
    ];
    for (axis, key, input) in axes {
        v.push(cmd(
            format!("clip.set:{axis}"),
            format!("cmd-clip-{axis}"),
            "clip",
            &[key],
            Dynamic("clip.set", input),
        ));
    }
    v.push(cmd(
        "clip.set:new",
        "cmd-clip-new",
        "clip",
        &["Alt+C"],
        Dynamic("clip.set", |s| {
            (s.has_scene() && s.display.clips.len() < crate::tools::MAX_CLIPS)
                .then(|| json!({"new": true, "axis": "x"}))
        }),
    ));
    v.push(cmd(
        "select.item:next_clip",
        "cmd-clip-next",
        "clip",
        &[],
        Dynamic("select.item", |s| {
            let n = s.display.clips.len();
            let k = (s.display.current_clip()? + 1) % n;
            Some(json!({"item": Item::Clip(k as u32).id(s.mesh_or_empty())}))
        }),
    ));
    v.push(cmd(
        "clip.set:view",
        "cmd-clip-view",
        "clip",
        &[],
        Tool("clip.set", json!({"axis": "view"})),
    ));
    v.push(cmd(
        "clip.set:flip",
        "cmd-clip-flip",
        "clip",
        &["Shift+C"],
        Dynamic("clip.set", |s| {
            s.display.clip().map(|_| json!({"flip": true}))
        }),
    ));
    for m in murmel_engine::ClipMode::ALL {
        v.push(cmd(
            format!("clip.set:{}", m.key()),
            format!("cmd-clip-{}", m.key()),
            "clip",
            &[],
            Tool("clip.set", json!({ "mode": m })),
        ));
    }
    // The clip plane by keys: Alt + Shift + Up and Down slide it (as
    // Shift + arrows pan the camera), Alt + arrows tilt it (as the
    // arrows orbit the camera).
    for (dir, step, key) in [
        ("more", 0.05, "Alt+Shift+Up"),
        ("less", -0.05, "Alt+Shift+Down"),
    ] {
        v.push(cmd(
            format!("clip.set:{dir}"),
            format!("cmd-clip-{dir}"),
            "clip",
            &[key],
            Dynamic(
                "clip.set",
                if step > 0.0 {
                    |s| clip_step(s, 0.05)
                } else {
                    |s| clip_step(s, -0.05)
                },
            ),
        ));
    }
    // The normal turns towards the screen side named: about the screen's
    // up axis for left and right, about its right axis for up and down.
    let tilts: [(&str, &'static str, Input); 4] = [
        ("left", "Alt+Left", |s| tilt(s, "y", -5.0)),
        ("right", "Alt+Right", |s| tilt(s, "y", 5.0)),
        ("up", "Alt+Up", |s| tilt(s, "x", -5.0)),
        ("down", "Alt+Down", |s| tilt(s, "x", 5.0)),
    ];
    for (dir, key, input) in tilts {
        v.push(cmd(
            format!("clip.rotate:{dir}"),
            format!("cmd-clip-tilt-{dir}"),
            "clip",
            &[key],
            Dynamic("clip.rotate", input),
        ));
    }
    v.push(cmd(
        "clip.set:toggle",
        "cmd-clip-toggle",
        "clip",
        &[],
        Dynamic("clip.set", |s| {
            s.display.clip().map(|c| json!({"enabled": !c.enabled}))
        }),
    ));
    v.push(cmd(
        "clip.clear",
        "cmd-clip-clear",
        "clip",
        &[],
        Dynamic("clip.clear", |s| s.display.clip().map(|_| json!({}))),
    ));
    v.push(cmd(
        "clip.clear:all",
        "cmd-clip-clear-all",
        "clip",
        &[],
        Dynamic("clip.clear", |s| {
            (!s.display.clips.is_empty()).then(|| json!({"all": true}))
        }),
    ));
    // Cutouts (plan stage 5): Alt + O adds a box about the mesh's centre;
    // the others add a shape, turn the current one off and on, invert it
    // or remove it.
    v.push(cmd(
        "cutout.set:new",
        "cmd-cutout-new",
        "cutout",
        &["Alt+O"],
        Dynamic("cutout.set", |s| {
            (s.has_scene() && s.display.cutouts.len() < murmel_engine::cutout::MAX_CUTOUTS)
                .then(|| json!({"new": true}))
        }),
    ));
    for sh in murmel_engine::cutout::Shape::ALL {
        v.push(cmd(
            format!("cutout.set:new-{}", sh.key()),
            format!("cmd-cutout-new-{}", sh.key()),
            "cutout",
            &[],
            Tool("cutout.set", json!({"new": true, "shape": sh})),
        ));
    }
    v.push(cmd(
        "cutout.set:toggle",
        "cmd-cutout-toggle",
        "cutout",
        &[],
        Dynamic("cutout.set", |s| {
            let k = s.display.current_cutout()?;
            Some(json!({"cutout": k + 1, "enabled": !s.display.cutouts[k].enabled}))
        }),
    ));
    v.push(cmd(
        "cutout.set:invert",
        "cmd-cutout-invert",
        "cutout",
        &[],
        Dynamic("cutout.set", |s| {
            let k = s.display.current_cutout()?;
            Some(json!({"cutout": k + 1, "invert": !s.display.cutouts[k].invert}))
        }),
    ));
    let targets: [(&str, InputOf); 3] = [
        ("all", |s| cutout_targets(s, "all")),
        ("geometry", |s| cutout_targets(s, "geometry")),
        ("results", |s| cutout_targets(s, "results")),
    ];
    for (t, f) in targets {
        v.push(cmd(
            format!("cutout.set:targets-{t}"),
            format!("cmd-cutout-targets-{t}"),
            "cutout",
            &[],
            Dynamic("cutout.set", f),
        ));
    }
    v.push(cmd(
        "cutout.clear",
        "cmd-cutout-clear",
        "cutout",
        &[],
        Dynamic("cutout.clear", |s| {
            (!s.display.cutouts.is_empty()).then(|| json!({}))
        }),
    ));
    v.push(cmd(
        "cutout.clear:all",
        "cmd-cutout-clear-all",
        "cutout",
        &[],
        Dynamic("cutout.clear", |s| {
            (!s.display.cutouts.is_empty()).then(|| json!({"all": true}))
        }),
    ));
    // Slices are placed like clip planes (decided 2026-11-24): Shift +
    // X, Y, Z set the current one's normal (adding one when there is
    // none), Alt + S adds one.
    for (axis, key) in [("x", "Shift+X"), ("y", "Shift+Y"), ("z", "Shift+Z")] {
        v.push(cmd(
            format!("slice.set:{axis}"),
            format!("cmd-slice-{axis}"),
            "slice",
            &[key],
            Tool("slice.set", json!({ "axis": axis })),
        ));
    }
    v.push(cmd(
        "slice.set:new",
        "cmd-slice-new",
        "slice",
        &["Alt+S"],
        Dynamic("slice.set", |s| {
            (s.mesh.is_some() && s.display.slices.len() < murmel_engine::extract::MAX_SLICES)
                .then(|| json!({"new": true, "axis": "x"}))
        }),
    ));
    v.push(cmd(
        "slice.set:view",
        "cmd-slice-view",
        "slice",
        &[],
        Tool("slice.set", json!({"axis": "view"})),
    ));
    v.push(cmd(
        "slice.set:series",
        "cmd-slice-series",
        "slice",
        &[],
        Dynamic("slice.set", |s| {
            s.display.current_slice().map(|_| json!({"count": 5}))
        }),
    ));
    v.push(cmd(
        "slice.set:single",
        "cmd-slice-single",
        "slice",
        &[],
        Dynamic("slice.set", |s| {
            let k = s.display.current_slice()?;
            (s.display.slices[k].count > 1).then(|| json!({"count": 1}))
        }),
    ));
    v.push(cmd(
        "slice.set:toggle",
        "cmd-slice-toggle",
        "slice",
        &[],
        Dynamic("slice.set", |s| {
            let k = s.display.current_slice()?;
            Some(json!({"enabled": !s.display.slices[k].enabled}))
        }),
    ));
    v.push(cmd(
        "slice.clear",
        "cmd-slice-clear",
        "slice",
        &[],
        Dynamic("slice.clear", |s| {
            s.display.current_slice().map(|_| json!({}))
        }),
    ));
    v.push(cmd(
        "slice.clear:all",
        "cmd-slice-clear-all",
        "slice",
        &[],
        Dynamic("slice.clear", |s| {
            (!s.display.slices.is_empty()).then(|| json!({"all": true}))
        }),
    ));
    v.push(cmd(
        "iso.set:new",
        "cmd-iso-new",
        "slice",
        &["Alt+I"],
        Dynamic("iso.set", |s| {
            let fields = s.mesh.as_ref().map(|m| !m.fields.is_empty())?;
            (fields && s.display.isos.len() < murmel_engine::extract::MAX_ISOS)
                .then(|| json!({"new": true}))
        }),
    ));
    for c in murmel_engine::IsoColor::ALL {
        v.push(cmd(
            format!("iso.set:{}", c.key()),
            format!("cmd-iso-{}", c.key()),
            "slice",
            &[],
            match c {
                murmel_engine::IsoColor::Solid => Dynamic("iso.set", |s| {
                    s.display.current_iso().map(|_| json!({"color": "solid"}))
                }),
                murmel_engine::IsoColor::Field => Dynamic("iso.set", |s| {
                    s.display.current_iso().map(|_| json!({"color": "field"}))
                }),
            },
        ));
    }
    v.push(cmd(
        "iso.set:toggle",
        "cmd-iso-toggle",
        "slice",
        &[],
        Dynamic("iso.set", |s| {
            let k = s.display.current_iso()?;
            Some(json!({"enabled": !s.display.isos[k].enabled}))
        }),
    ));
    v.push(cmd(
        "iso.clear",
        "cmd-iso-clear",
        "slice",
        &[],
        Dynamic("iso.clear", |s| s.display.current_iso().map(|_| json!({}))),
    ));
    v.push(cmd(
        "iso.clear:all",
        "cmd-iso-clear-all",
        "slice",
        &[],
        Dynamic("iso.clear", |s| {
            (!s.display.isos.is_empty()).then(|| json!({"all": true}))
        }),
    ));
    // Surface values (plan of 2026-12-01, stage 3): Alt + U adds the
    // field shown on every patch.
    v.push(cmd(
        "surface.set:new",
        "cmd-surface-new",
        "slice",
        &["Alt+U"],
        Dynamic("surface.set", |s| {
            let fields = s.mesh.as_ref().map(|m| !m.fields.is_empty())?;
            (fields && s.display.surfaces.len() < murmel_engine::surface_values::MAX_SURFACES)
                .then(|| json!({"new": true}))
        }),
    ));
    v.push(cmd(
        "surface.set:toggle",
        "cmd-surface-toggle",
        "slice",
        &[],
        Dynamic("surface.set", |s| {
            let k = s.display.current_surface()?;
            Some(json!({"surface": k + 1, "enabled": !s.display.surfaces[k].enabled}))
        }),
    ));
    v.push(cmd(
        "surface.clear",
        "cmd-surface-clear",
        "slice",
        &[],
        Dynamic("surface.clear", |s| {
            s.display.current_surface().map(|_| json!({}))
        }),
    ));
    v.push(cmd(
        "surface.clear:all",
        "cmd-surface-clear-all",
        "slice",
        &[],
        Dynamic("surface.clear", |s| {
            (!s.display.surfaces.is_empty()).then(|| json!({"all": true}))
        }),
    ));
    // Datum surfaces (plan stage 6): Alt + D adds a sphere about the
    // mesh's middle; the others add a box or a cylinder, the field on the
    // added geometry selected (else the last), and switch or remove one.
    v.push(cmd(
        "datum.set:new",
        "cmd-datum-new",
        "slice",
        &["Alt+D"],
        Dynamic("datum.set", |s| {
            (s.mesh.is_some() && s.display.datums.len() < murmel_engine::datum::MAX_DATUMS)
                .then(|| json!({"new": true}))
        }),
    ));
    for sh in murmel_engine::cutout::Shape::ALL {
        v.push(cmd(
            format!("datum.set:new-{}", sh.key()),
            format!("cmd-datum-new-{}", sh.key()),
            "slice",
            &[],
            Tool("datum.set", json!({"new": true, "shape": sh})),
        ));
    }
    v.push(cmd(
        "datum.set:on-geometry",
        "cmd-datum-on-geometry",
        "slice",
        &[],
        Dynamic("datum.set", |s| {
            let k = s
                .display
                .selection
                .iter()
                .rev()
                .find_map(|i| match i {
                    murmel_engine::Item::Geometry(k) => Some(*k as usize),
                    _ => None,
                })
                .or_else(|| s.display.added.len().checked_sub(1))?;
            Some(json!({"new": true, "geometry": format!("geometry:{}", k + 1)}))
        }),
    ));
    v.push(cmd(
        "datum.set:toggle",
        "cmd-datum-toggle",
        "slice",
        &[],
        Dynamic("datum.set", |s| {
            let k = s.display.current_datum()?;
            Some(json!({"datum": k + 1, "enabled": !s.display.datums[k].enabled}))
        }),
    ));
    v.push(cmd(
        "datum.clear",
        "cmd-datum-clear",
        "slice",
        &[],
        Dynamic("datum.clear", |s| {
            s.display.current_datum().map(|_| json!({}))
        }),
    ));
    v.push(cmd(
        "datum.clear:all",
        "cmd-datum-clear-all",
        "slice",
        &[],
        Dynamic("datum.clear", |s| {
            (!s.display.datums.is_empty()).then(|| json!({"all": true}))
        }),
    ));
    // The liquid of a two-phase result: Alt + W shows it, from the
    // liquid's share of the cells found by its name, or hides it again.
    v.push(cmd(
        "liquid.set:toggle",
        "cmd-liquid-toggle",
        "slice",
        &["Alt+W"],
        Dynamic("liquid.set", |s| {
            let m = s.mesh.as_ref()?;
            match &s.display.liquid {
                Some(l) => Some(json!({"enabled": !l.enabled})),
                None => murmel_engine::liquid::find_field(&m.mesh, &m.fields).map(|_| json!({})),
            }
        }),
    ));
    for c in murmel_engine::IsoColor::ALL {
        v.push(cmd(
            format!("liquid.set:{}", c.key()),
            format!("cmd-liquid-{}", c.key()),
            "slice",
            &[],
            Dynamic(
                "liquid.set",
                match c {
                    murmel_engine::IsoColor::Solid => |s| {
                        s.display.liquid.as_ref()?;
                        Some(json!({"color": "solid"}))
                    },
                    murmel_engine::IsoColor::Field => |s| {
                        s.display.liquid.as_ref()?;
                        Some(json!({"color": "field"}))
                    },
                },
            ),
        ));
    }
    v.push(cmd(
        "liquid.set:thin",
        "cmd-liquid-thin",
        "slice",
        &[],
        Dynamic("liquid.set", |s| {
            Some(json!({"thin": !s.display.liquid.as_ref()?.thin}))
        }),
    ));
    v.push(cmd(
        "liquid.clear",
        "cmd-liquid-clear",
        "slice",
        &[],
        Dynamic("liquid.clear", |s| {
            s.display.liquid.as_ref().map(|_| json!({}))
        }),
    ));
    // Flames, smoke and fog: their window, all of it on and off, and
    // each part from the field found by its name, else the one shown.
    v.push(cmd(
        "window.gas",
        "cmd-gas",
        "slice",
        &[],
        Window(Some("gas.set")),
    ));
    v.push(cmd(
        "gas.set:toggle",
        "cmd-gas-toggle",
        "slice",
        &["Alt+G"],
        Dynamic("gas.set", |s| match &s.display.gas {
            Some(g) => Some(json!({"enabled": !g.enabled})),
            None => gas_part(s, murmel_engine::gas::Kind::Fire),
        }),
    ));
    for (k, run) in [
        (
            murmel_engine::gas::Kind::Fire,
            (|s| gas_part(s, murmel_engine::gas::Kind::Fire)) as fn(&Session) -> Option<Value>,
        ),
        (murmel_engine::gas::Kind::Glow, |s| {
            gas_part(s, murmel_engine::gas::Kind::Glow)
        }),
        (murmel_engine::gas::Kind::Smoke, |s| {
            gas_part(s, murmel_engine::gas::Kind::Smoke)
        }),
        (murmel_engine::gas::Kind::Fog, |s| {
            gas_part(s, murmel_engine::gas::Kind::Fog)
        }),
    ] {
        v.push(cmd(
            format!("gas.set:part-{}", k.key()),
            format!("cmd-gas-{}", k.key()),
            "slice",
            &[],
            Dynamic("gas.set", run),
        ));
    }
    v.push(cmd(
        "gas.set:fine",
        "cmd-gas-fine",
        "slice",
        &[],
        Dynamic("gas.set", |s| {
            use murmel_engine::gas::Detail;
            let fine = s.display.gas.as_ref()?.detail == Detail::Fine;
            let to = if fine { Detail::Normal } else { Detail::Fine };
            Some(json!({"detail": to}))
        }),
    ));
    v.push(cmd(
        "gas.clear",
        "cmd-gas-clear",
        "slice",
        &[],
        Dynamic("gas.clear", |s| s.display.gas.as_ref().map(|_| json!({}))),
    ));
    // Vector arrows: Alt + V shows them (on the slices; the field shown
    // if it is a vector, else the file's first) or hides them again.
    v.push(cmd(
        "arrows.set:toggle",
        "cmd-arrows-toggle",
        "slice",
        &["Alt+V"],
        Dynamic("arrows.set", |s| {
            let m = s.mesh.as_ref()?;
            match &s.display.arrows {
                Some(a) => Some(json!({"enabled": !a.enabled})),
                None => {
                    let vector = m
                        .fields
                        .names()
                        .iter()
                        .any(|n| m.fields.get(n).is_some_and(|f| f.is_vector()));
                    vector.then(|| json!({"enabled": true}))
                }
            }
        }),
    ));
    v.push(cmd(
        "arrows.set:surface",
        "cmd-arrows-surface",
        "slice",
        &[],
        Dynamic("arrows.set", |s| {
            s.display
                .arrows
                .as_ref()
                .map(|a| json!({"surface": !a.surface}))
        }),
    ));
    v.push(cmd(
        "arrows.set:in_plane",
        "cmd-arrows-in-plane",
        "slice",
        &[],
        Dynamic("arrows.set", |s| {
            s.display
                .arrows
                .as_ref()
                .map(|a| json!({"in_plane": !a.in_plane}))
        }),
    ));
    v.push(cmd(
        "arrows.set:denser",
        "cmd-arrows-denser",
        "slice",
        &[],
        Dynamic("arrows.set", |s| {
            let a = s.display.arrows.as_ref()?;
            let d = (a.density * 3 / 2).min(murmel_engine::glyph::MAX_DENSITY);
            (d != a.density).then(|| json!({"density": d}))
        }),
    ));
    v.push(cmd(
        "arrows.set:sparser",
        "cmd-arrows-sparser",
        "slice",
        &[],
        Dynamic("arrows.set", |s| {
            let a = s.display.arrows.as_ref()?;
            let d = (a.density * 2 / 3).max(murmel_engine::glyph::MIN_DENSITY);
            (d != a.density).then(|| json!({"density": d}))
        }),
    ));
    v.push(cmd(
        "arrows.set:longer",
        "cmd-arrows-longer",
        "slice",
        &[],
        Dynamic("arrows.set", |s| {
            let a = s.display.arrows.as_ref()?;
            let x = (a.scale * 1.5).min(murmel_engine::glyph::MAX_SCALE);
            (x != a.scale).then(|| json!({"scale": x}))
        }),
    ));
    v.push(cmd(
        "arrows.set:shorter",
        "cmd-arrows-shorter",
        "slice",
        &[],
        Dynamic("arrows.set", |s| {
            let a = s.display.arrows.as_ref()?;
            Some(json!({"scale": a.scale / 1.5}))
        }),
    ));
    for c in murmel_engine::glyph::ArrowColor::ALL {
        use murmel_engine::glyph::ArrowColor as C;
        v.push(cmd(
            format!("arrows.set:{}", c.key()),
            format!("cmd-arrows-{}", c.key()),
            "slice",
            &[],
            match c {
                C::Solid => Dynamic("arrows.set", |s| {
                    s.display.arrows.as_ref().map(|_| json!({"color": "solid"}))
                }),
                C::Field => Dynamic("arrows.set", |s| {
                    s.display.arrows.as_ref().map(|_| json!({"color": "field"}))
                }),
                C::Magnitude => Dynamic("arrows.set", |s| {
                    s.display
                        .arrows
                        .as_ref()
                        .map(|_| json!({"color": "magnitude"}))
                }),
            },
        ));
    }
    for l in murmel_engine::glyph::Length::ALL {
        use murmel_engine::glyph::Length as L;
        v.push(cmd(
            format!("arrows.set:length-{}", l.key()),
            format!("cmd-arrows-length-{}", l.key()),
            "slice",
            &[],
            match l {
                L::Magnitude => Dynamic("arrows.set", |s| {
                    s.display
                        .arrows
                        .as_ref()
                        .map(|_| json!({"length": "magnitude"}))
                }),
                L::Floor => Dynamic("arrows.set", |s| {
                    s.display
                        .arrows
                        .as_ref()
                        .map(|_| json!({"length": "floor"}))
                }),
                L::Equal => Dynamic("arrows.set", |s| {
                    s.display
                        .arrows
                        .as_ref()
                        .map(|_| json!({"length": "equal"}))
                }),
            },
        ));
    }
    v.push(cmd(
        "arrows.clear",
        "cmd-arrows-clear",
        "slice",
        &[],
        Dynamic("arrows.clear", |s| {
            s.display.arrows.as_ref().map(|_| json!({}))
        }),
    ));
    // The schlieren image (the maintainer's cards of 2026-12-09): Alt + K
    // (the knife edge) makes it, from the view's direction (along the
    // line of sight on a 3-D result, on the planes of a 2-D one), or
    // shows and hides it; the palette switches its look, takes the light
    // from the view again, makes it more or less sensitive, or removes
    // it.
    v.push(cmd(
        "schlieren.set:toggle",
        "cmd-schlieren-toggle",
        "slice",
        &["Alt+K"],
        Dynamic("schlieren.set", |s| match &s.display.schlieren {
            Some(_) => Some(json!({"enabled": !s.display.schlieren_shown()})),
            None => schlieren_new(s),
        }),
    ));
    for l in murmel_engine::schlieren::Look::ALL {
        v.push(cmd(
            format!("schlieren.set:{}", l.key()),
            format!("cmd-schlieren-{}", l.key()),
            "slice",
            &[],
            Dynamic("schlieren.set", schlieren_look(l)),
        ));
    }
    // Stage 2: along the line of sight through the volume, or on the
    // planes (Alt + Shift + K switches; made along it if there is none).
    v.push(cmd(
        "schlieren.set:line-of-sight",
        "cmd-schlieren-line-of-sight",
        "slice",
        &["Alt+Shift+K"],
        Dynamic("schlieren.set", |s| match &s.display.schlieren {
            Some(x) => Some(json!({"line_of_sight": !x.image.line_of_sight, "enabled": true})),
            None => {
                let mut input = schlieren_new(s)?;
                input["line_of_sight"] = json!(true);
                Some(input)
            }
        }),
    ));
    v.push(cmd(
        "schlieren.set:light-view",
        "cmd-schlieren-light-view",
        "slice",
        &[],
        Dynamic("schlieren.set", |s| {
            s.display
                .schlieren
                .as_ref()
                .map(|_| json!({"light": "view"}))
        }),
    ));
    v.push(cmd(
        "schlieren.set:more",
        "cmd-schlieren-more",
        "slice",
        &[],
        Dynamic("schlieren.set", |s| {
            let k = s.display.schlieren.as_ref()?.image.sensitivity;
            let x = (k * 1.5).min(murmel_engine::schlieren::MAX_SENSITIVITY);
            (x != k).then(|| json!({"sensitivity": x}))
        }),
    ));
    v.push(cmd(
        "schlieren.set:less",
        "cmd-schlieren-less",
        "slice",
        &[],
        Dynamic("schlieren.set", |s| {
            let k = s.display.schlieren.as_ref()?.image.sensitivity;
            let x = (k / 1.5).max(murmel_engine::schlieren::MIN_SENSITIVITY);
            (x != k).then(|| json!({"sensitivity": x}))
        }),
    ));
    v.push(cmd(
        "schlieren.clear",
        "cmd-schlieren-clear",
        "slice",
        &[],
        Dynamic("schlieren.clear", |s| {
            s.display.schlieren.as_ref().map(|_| json!({}))
        }),
    ));
    // Spray parcels (D268): open a parcel file, show or hide them, size
    // them by diameter, remove them.
    v.push(cmd(
        "window.parcels_open",
        "cmd-parcels-open",
        "file",
        &[],
        Window(Some("parcels.open")),
    ));
    v.push(cmd(
        "parcels.set:toggle",
        "cmd-parcels-toggle",
        "slice",
        &[],
        Dynamic("parcels.set", |s| {
            s.display
                .parcels
                .as_ref()
                .map(|p| json!({"enabled": !p.enabled}))
        }),
    ));
    v.push(cmd(
        "parcels.set:size",
        "cmd-parcels-size",
        "slice",
        &[],
        Dynamic("parcels.set", |s| {
            let p = s.display.parcels.as_ref()?;
            let data = s.display.parcel_data.as_ref()?;
            data.field(murmel_engine::parcel::DIAMETER)?;
            Some(json!({"size": match p.size {
                murmel_engine::parcel::Size::Fixed => "diameter",
                murmel_engine::parcel::Size::Diameter => "fixed",
            }}))
        }),
    ));
    v.push(cmd(
        "parcels.clear",
        "cmd-parcels-clear",
        "slice",
        &[],
        Dynamic("parcels.clear", |s| {
            s.display.parcels.as_ref().map(|_| json!({}))
        }),
    ));
    // SPH particles: open a file, show or hide them, the fluid alone or
    // with the walls, a slab through them, remove them.
    v.push(cmd(
        "window.particles_open",
        "cmd-particles-open",
        "file",
        &[],
        Window(Some("particles.open")),
    ));
    v.push(cmd(
        "window.particles",
        "cmd-particles-panel",
        "view",
        &[],
        Window(None),
    ));
    v.push(cmd(
        "particles.set:toggle",
        "cmd-particles-toggle",
        "slice",
        &[],
        Dynamic("particles.set", |s| {
            let v = s.particles.as_ref()?.view();
            Some(json!({"enabled": !v.enabled}))
        }),
    ));
    v.push(cmd(
        "particles.set:walls",
        "cmd-particles-walls",
        "slice",
        &[],
        Dynamic("particles.set", |s| {
            let p = s.particles.as_ref()?;
            p.file.kind.as_ref()?;
            let fluid = p.view().show == murmel_engine::particles::Show::Fluid;
            Some(json!({"show": if fluid { "all" } else { "fluid" }}))
        }),
    ));
    v.push(cmd(
        "particles.set:slab",
        "cmd-particles-slab",
        "slice",
        &[],
        Dynamic("particles.set", |s| {
            let v = s.particles.as_ref()?.view();
            Some(match v.slab {
                Some(_) => json!({"slab": null}),
                None => json!({"slab": {}}),
            })
        }),
    ));
    v.push(cmd(
        "particles.set:surface",
        "cmd-particles-surface",
        "slice",
        &[],
        Dynamic("particles.set", |s| {
            use murmel_engine::particles::Form;
            let v = s.particles.as_ref()?.view();
            Some(json!({"form": match v.form {
                Form::Spheres => Form::Surface.key(),
                Form::Surface => Form::Spheres.key(),
            }}))
        }),
    ));
    v.push(cmd(
        "particles.set:thin",
        "cmd-particles-thin",
        "slice",
        &[],
        Dynamic("particles.set", |s| {
            let v = s.particles.as_ref()?.view();
            (v.form == murmel_engine::particles::Form::Surface).then(|| json!({"thin": !v.thin}))
        }),
    ));
    v.push(cmd(
        "particles.set:section",
        "cmd-particles-section",
        "slice",
        &[],
        Dynamic("particles.set", |s| {
            let v = s.particles.as_ref()?.view();
            Some(match v.section {
                Some(_) => json!({"section": null}),
                None => json!({"section": {}}),
            })
        }),
    ));
    v.push(cmd(
        "particles.clear",
        "cmd-particles-clear",
        "slice",
        &[],
        Dynamic("particles.clear", |s| {
            s.particles.as_ref().map(|_| json!({}))
        }),
    ));
    // Porous structures (plan "Porous structures in a housing", stage
    // 2): the window, a new lattice or honeycomb, open, save, the exact
    // surface, show or hide, close.
    v.push(cmd(
        "window.porous",
        "cmd-porous",
        "geometry",
        &[],
        Window(None),
    ));
    // The panel in a window of its own; the same again docks it (the
    // maintainer's Mac test of 2026-12-21).
    v.push(cmd(
        "window.porous_window",
        "cmd-porous-window",
        "geometry",
        &[],
        Window(None),
    ));
    v.push(cmd(
        "porous.new:tpms",
        "cmd-porous-new-tpms",
        "geometry",
        &[],
        Tool("porous.new", json!({"family": "tpms"})),
    ));
    v.push(cmd(
        "porous.new:honeycomb",
        "cmd-porous-new-honeycomb",
        "geometry",
        &[],
        Tool("porous.new", json!({"family": "honeycomb"})),
    ));
    v.push(cmd(
        "window.porous_open",
        "cmd-porous-open",
        "file",
        &[],
        Window(Some("porous.open")),
    ));
    v.push(cmd(
        "window.porous_save",
        "cmd-porous-save",
        "file",
        &[],
        Window(Some("porous.save")),
    ));
    v.push(cmd(
        "window.porous_surface",
        "cmd-porous-surface",
        "geometry",
        &[],
        Window(Some("porous.surface")),
    ));
    v.push(cmd(
        "porous.set:toggle",
        "cmd-porous-toggle",
        "geometry",
        &[],
        Dynamic("porous.set", |s| {
            s.porous.as_ref().map(|p| json!({"shown": !p.shown}))
        }),
    ));
    // In a housing (stage 4): the open surface or a file, out again, the
    // structure alone or the solid.
    v.push(cmd(
        "porous.house",
        "cmd-porous-house",
        "geometry",
        &[],
        Dynamic("porous.house", |s| {
            s.porous.as_ref()?;
            crate::porous::surface_in_view(s).map(|p| json!({ "path": p }))
        }),
    ));
    v.push(cmd(
        "window.porous_house",
        "cmd-porous-house-file",
        "geometry",
        &[],
        Window(Some("porous.house")),
    ));
    v.push(cmd(
        "porous.set:solid",
        "cmd-porous-solid",
        "geometry",
        &[],
        Dynamic("porous.set", |s| {
            let p = s.porous.as_ref()?;
            p.housing.as_ref()?;
            let solid = p.show == murmel_engine::porous::mesh_porous::wgsl::Shown::Fused;
            Some(json!({"show": if solid { "structure" } else { "solid" }}))
        }),
    ));
    v.push(cmd(
        "porous.unhouse",
        "cmd-porous-unhouse",
        "geometry",
        &[],
        Dynamic("porous.unhouse", |s| {
            s.porous.as_ref()?.file.housing.as_ref().map(|_| json!({}))
        }),
    ));
    // Walls and cells that change across the part (stage 3).
    v.push(cmd(
        "window.porous_grading",
        "cmd-porous-grading",
        "geometry",
        &[],
        Window(Some("porous.grade")),
    ));
    v.push(cmd(
        "porous.grade:none",
        "cmd-porous-grade-none",
        "geometry",
        &[],
        Dynamic("porous.grade", |s| {
            let p = s.porous.as_ref()?;
            p.zone().filter(|z| !z.is_plain())?;
            Some(json!({"thickness": null, "cell": null, "blend": null, "around": null}))
        }),
    ));
    v.push(cmd(
        "porous.close",
        "cmd-porous-close",
        "geometry",
        &[],
        Dynamic("porous.close", |s| s.porous.as_ref().map(|_| json!({}))),
    ));
    // Injector devices (FoehnCraft D345, ID2m): open a device file, show
    // or hide them or their parts, remove them.
    v.push(cmd(
        "window.devices_open",
        "cmd-devices-open",
        "file",
        &[],
        Window(Some("devices.open")),
    ));
    v.push(cmd(
        "devices.set:toggle",
        "cmd-devices-toggle",
        "slice",
        &[],
        Dynamic("devices.set", |s| {
            s.display
                .devices
                .as_ref()
                .map(|d| json!({"enabled": !d.enabled}))
        }),
    ));
    v.push(cmd(
        "devices.set:surface",
        "cmd-devices-surface",
        "slice",
        &[],
        Dynamic("devices.set", |s| {
            s.display
                .devices
                .as_ref()
                .map(|d| json!({"surface": !d.surface}))
        }),
    ));
    v.push(cmd(
        "devices.set:lines",
        "cmd-devices-lines",
        "slice",
        &[],
        Dynamic("devices.set", |s| {
            s.display.devices.as_ref().map(|d| {
                let on = !(d.axes || d.cones);
                json!({"axes": on, "cones": on})
            })
        }),
    ));
    v.push(cmd(
        "devices.clear",
        "cmd-devices-clear",
        "slice",
        &[],
        Dynamic("devices.clear", |s| {
            s.display.devices.as_ref().map(|_| json!({}))
        }),
    ));
    // The ride along a streamline: Shift + F gets on (the longest line of
    // the current set, or the ride set) and off; its other keys act while
    // it is under way.
    v.push(cmd(
        "window.ride",
        "cmd-ride",
        "ride",
        &["Shift+F"],
        Window(Some("ride.play")),
    ));
    type Ask = fn(&Session) -> Option<Value>;
    type Row = (
        &'static str,
        &'static str,
        &'static str,
        &'static [&'static str],
        &'static str,
        Ask,
    );
    let riding: [Row; 20] = [
        (
            "ride.play:toggle",
            "cmd-ride-play",
            RIDING,
            &["Space"],
            "ride.play",
            |s| s.riding.as_ref().map(|r| json!({"playing": !r.playing})),
        ),
        (
            "ride.go:next",
            "cmd-ride-next",
            RIDING,
            &["Period"],
            "ride.go",
            |s| s.riding.as_ref().map(|_| json!({"to": "next"})),
        ),
        (
            "ride.go:previous",
            "cmd-ride-previous",
            RIDING,
            &["Comma"],
            "ride.go",
            |s| s.riding.as_ref().map(|_| json!({"to": "previous"})),
        ),
        (
            "ride.go:start",
            "cmd-ride-start",
            RIDING,
            &["Home"],
            "ride.go",
            |s| s.riding.as_ref().map(|_| json!({"to": "start"})),
        ),
        (
            "ride.set:view",
            "cmd-ride-view",
            RIDING,
            &["V"],
            "ride.set",
            |s| {
                use murmel_engine::ride::View;
                let v = match s.display.ride.as_ref()?.how.view {
                    View::Behind => View::Nose,
                    View::Nose => View::Behind,
                };
                Some(json!({ "view": v }))
            },
        ),
        (
            "ride.set:horizon",
            "cmd-ride-horizon",
            RIDING,
            &["B"],
            "ride.set",
            |s| {
                use murmel_engine::ride::Horizon;
                let h = match s.display.ride.as_ref()?.how.horizon {
                    Horizon::Level => Horizon::Bank,
                    Horizon::Bank => Horizon::Level,
                };
                Some(json!({ "horizon": h }))
            },
        ),
        (
            "ride.object:shown",
            "cmd-ride-object",
            RIDING,
            &["O"],
            "ride.object",
            |s| Some(json!({"shown": !s.display.ride.as_ref()?.object.shown})),
        ),
        (
            "ride.set:readout",
            "cmd-ride-readout",
            RIDING,
            &["N"],
            "ride.set",
            |s| Some(json!({"readout": !s.display.ride.as_ref()?.how.readout})),
        ),
        (
            "ride.stop:here",
            "cmd-ride-stop",
            RIDING,
            &["X"],
            "ride.stop",
            |s| s.riding.as_ref().map(|_| json!({})),
        ),
        (
            "ride.keep:view",
            "cmd-ride-keep",
            RIDING,
            &["K"],
            "ride.keep",
            |s| s.riding.as_ref().map(|_| json!({})),
        ),
        (
            "ride.keep:turn",
            "cmd-ride-turn",
            RIDING,
            &["U"],
            "ride.keep",
            |s| s.riding.as_ref().map(|_| json!({"turn": true})),
        ),
        (
            "ride.look:left",
            "cmd-ride-look-left",
            RIDING,
            &["Left"],
            "ride.look",
            |s| s.riding.as_ref().map(|_| json!({"by": [10.0, 0.0]})),
        ),
        (
            "ride.look:right",
            "cmd-ride-look-right",
            RIDING,
            &["Right"],
            "ride.look",
            |s| s.riding.as_ref().map(|_| json!({"by": [-10.0, 0.0]})),
        ),
        (
            "ride.look:up",
            "cmd-ride-look-up",
            RIDING,
            &["Up"],
            "ride.look",
            |s| s.riding.as_ref().map(|_| json!({"by": [0.0, 10.0]})),
        ),
        (
            "ride.look:down",
            "cmd-ride-look-down",
            RIDING,
            &["Down"],
            "ride.look",
            |s| s.riding.as_ref().map(|_| json!({"by": [0.0, -10.0]})),
        ),
        (
            "ride.end",
            "cmd-ride-end",
            RIDING,
            &["Escape", "Shift+F"],
            "ride.end",
            |s| s.riding.as_ref().map(|_| json!({})),
        ),
        (
            "ride.set:pace",
            "cmd-ride-pace",
            "ride",
            &[],
            "ride.set",
            |s| {
                use murmel_engine::ride::Pace;
                let p = match s.display.ride.as_ref()?.how.pace {
                    Pace::Flow => Pace::Constant,
                    Pace::Constant => Pace::Flow,
                };
                Some(json!({ "pace": p }))
            },
        ),
        (
            "ride.set:wait",
            "cmd-ride-wait",
            "ride",
            &[],
            "ride.set",
            |s| Some(json!({"wait": !s.display.ride.as_ref()?.how.wait})),
        ),
        (
            "ride.stop:clear",
            "cmd-ride-stops-clear",
            "ride",
            &[],
            "ride.stop",
            |s| {
                let r = s.display.ride.as_ref()?;
                (!r.stops.is_empty()).then(|| json!({"remove": true, "all": true}))
            },
        ),
        (
            "ride.clear",
            "cmd-ride-clear",
            "ride",
            &[],
            "ride.clear",
            |s| s.display.ride.as_ref().map(|_| json!({})),
        ),
    ];
    for (id, key, group, keys, tool, input) in riding {
        v.push(cmd(id, key, group, keys, Dynamic(tool, input)));
    }
    // Flight paths of your own: Alt + F opens their window, where clicks
    // set the points; A adds one where the view is looked at from.
    v.push(cmd(
        "window.route",
        "cmd-route",
        "ride",
        &["Alt+F"],
        Window(Some("route.set")),
    ));
    for (id, label, tool) in [
        ("window.route_load", "cmd-route-load", "route.load"),
        ("window.route_save", "cmd-route-save", "route.save"),
    ] {
        v.push(cmd(id, label, "ride", &[], Window(Some(tool))));
    }
    v.push(cmd(
        "window.route_record",
        "cmd-route-record",
        "ride",
        &["Shift+R"],
        Window(Some("route.record")),
    ));
    let paths: [Row; 10] = [
        (
            "route.point:eye",
            "cmd-route-eye",
            "ride",
            &["A"],
            "route.point",
            |s| s.has_scene().then(|| json!({"eye": true})),
        ),
        (
            "route.set:new",
            "cmd-route-new",
            "ride",
            &[],
            "route.set",
            |s| {
                let more = s.display.routes.len() < murmel_engine::route::MAX_ROUTES;
                (more && s.has_scene()).then(|| json!({"new": true}))
            },
        ),
        (
            "route.set:closed",
            "cmd-route-closed",
            "ride",
            &[],
            "route.set",
            |s| {
                let r = &s.display.routes[crate::route::current(s)?];
                r.shape.is_none().then(|| json!({"closed": !r.closed}))
            },
        ),
        (
            "route.set:shown",
            "cmd-route-shown",
            "ride",
            &[],
            "route.set",
            |s| {
                let r = &s.display.routes[crate::route::current(s)?];
                Some(json!({"shown": !r.shown}))
            },
        ),
        (
            "route.shape:line",
            "cmd-route-line",
            "ride",
            &[],
            "route.shape",
            |s| s.has_scene().then(|| json!({"shape": "line"})),
        ),
        (
            "route.shape:circle",
            "cmd-route-circle",
            "ride",
            &[],
            "route.shape",
            |s| s.has_scene().then(|| json!({"shape": "circle"})),
        ),
        (
            "route.shape:spiral",
            "cmd-route-spiral",
            "ride",
            &[],
            "route.shape",
            |s| s.has_scene().then(|| json!({"shape": "spiral"})),
        ),
        (
            "route.shape:free",
            "cmd-route-free",
            "ride",
            &[],
            "route.shape",
            |s| {
                let r = &s.display.routes[crate::route::current(s)?];
                r.shape.is_some().then(|| json!({"free": true}))
            },
        ),
        (
            "route.clear",
            "cmd-route-clear",
            "ride",
            &[],
            "route.clear",
            |s| crate::route::current(s).map(|_| json!({})),
        ),
        (
            "route.clear:all",
            "cmd-route-clear-all",
            "ride",
            &[],
            "route.clear",
            |s| crate::route::current(s).map(|_| json!({"all": true})),
        ),
    ];
    for (id, key, group, keys, tool, input) in paths {
        v.push(cmd(id, key, group, keys, Dynamic(tool, input)));
    }
    // Time series (D268): open one, play or pause it (Space), step on
    // and back (. and ,), go to the first or the last step.
    v.push(cmd(
        "window.series_open",
        "cmd-series-open",
        "series",
        &[],
        Window(Some("series.open")),
    ));
    v.push(cmd(
        "series.play:toggle",
        "cmd-series-play",
        "series",
        &["Space"],
        Dynamic("series.play", |s| {
            let r = s.series.as_ref()?;
            (r.len() > 1).then(|| json!({"playing": !r.playback.playing}))
        }),
    ));
    let steps: [(&str, &str, &[&'static str], Input); 4] = [
        ("series.go:next", "cmd-series-next", &["Period"], |s| {
            s.series.as_ref().map(|_| json!({"by": 1}))
        }),
        (
            "series.go:previous",
            "cmd-series-previous",
            &["Comma"],
            |s| s.series.as_ref().map(|_| json!({"by": -1})),
        ),
        ("series.go:first", "cmd-series-first", &[], |s| {
            s.series.as_ref().map(|_| json!({"to": "first"}))
        }),
        ("series.go:last", "cmd-series-last", &[], |s| {
            s.series.as_ref().map(|_| json!({"to": "last"}))
        }),
    ];
    for (id, key, keys, input) in steps {
        v.push(cmd(id, key, "series", keys, Dynamic("series.go", input)));
    }
    // Charts and statistics of a run (D268, second milestone): open the
    // tables of an output folder, show or hide the panel, pick a chart,
    // save it as a picture.
    v.push(cmd(
        "window.charts_open",
        "cmd-charts-open",
        "series",
        &[],
        Window(Some("charts.open")),
    ));
    v.push(cmd(
        "charts.show:toggle",
        "cmd-charts-toggle",
        "series",
        &[],
        Dynamic("charts.show", |s| {
            s.charts.as_ref().map(|c| json!({"visible": !c.visible}))
        }),
    ));
    for kind in murmel_engine::chart::ChartKind::ALL {
        if kind == murmel_engine::chart::ChartKind::Columns {
            continue;
        }
        v.push(cmd(
            format!("charts.show:{}", kind.key()),
            format!("cmd-charts-{}", kind.key().replace('_', "-")),
            "series",
            &[],
            Dynamic(
                "charts.show",
                match kind {
                    murmel_engine::chart::ChartKind::MassFlow => |s: &Session| {
                        s.charts
                            .as_ref()
                            .map(|_| json!({"chart": "mass_flow", "visible": true}))
                    },
                    murmel_engine::chart::ChartKind::Cumulative => |s: &Session| {
                        s.charts
                            .as_ref()
                            .map(|_| json!({"chart": "cumulative", "visible": true}))
                    },
                    murmel_engine::chart::ChartKind::Penetration => |s: &Session| {
                        s.charts
                            .as_ref()
                            .map(|_| json!({"chart": "penetration", "visible": true}))
                    },
                    murmel_engine::chart::ChartKind::Diameters => |s: &Session| {
                        s.charts
                            .as_ref()
                            .map(|_| json!({"chart": "diameters", "visible": true}))
                    },
                    _ => |s: &Session| {
                        s.charts
                            .as_ref()
                            .map(|_| json!({"chart": "histogram", "visible": true}))
                    },
                },
            ),
        ));
    }
    v.push(cmd(
        "window.charts_export",
        "cmd-charts-export",
        "series",
        &[],
        Window(Some("charts.export")),
    ));
    // The Run monitor (the maintainer's cards of 2026-12-07): open its
    // window, open runs, follow them, x over steps or time, export.
    v.push(cmd(
        "window.run_monitor",
        "cmd-run-monitor",
        "runs",
        &["Shift+L"],
        Window(None),
    ));
    v.push(cmd(
        "window.runs_open",
        "cmd-runs-open",
        "runs",
        &[],
        Window(Some("runs.open")),
    ));
    v.push(cmd(
        "runs.refresh",
        "cmd-runs-refresh",
        "runs",
        &["F5"],
        Tool("runs.refresh", json!({})),
    ));
    v.push(cmd(
        "runs.plot:follow",
        "cmd-runs-follow",
        "runs",
        &[],
        Dynamic("runs.plot", |s| {
            (!s.runs.runs.is_empty()).then(|| json!({"follow": !s.runs.spec.follow}))
        }),
    ));
    v.push(cmd(
        "runs.plot:x_index",
        "cmd-runs-x-index",
        "runs",
        &[],
        Dynamic("runs.plot", |s| {
            (!s.runs.runs.is_empty()).then(|| json!({"x": "index"}))
        }),
    ));
    v.push(cmd(
        "runs.plot:x_time",
        "cmd-runs-x-time",
        "runs",
        &[],
        Dynamic("runs.plot", |s| {
            (!s.runs.runs.is_empty()).then(|| json!({"x": "time"}))
        }),
    ));
    v.push(cmd(
        "runs.plot:x_all",
        "cmd-runs-x-all",
        "runs",
        &[],
        Dynamic("runs.plot", |s| {
            (!s.runs.runs.is_empty()).then(|| json!({"x_min": null, "x_max": null}))
        }),
    ));
    v.push(cmd(
        "window.runs_export",
        "cmd-runs-export",
        "runs",
        &[],
        Window(Some("runs.export")),
    ));
    v.push(cmd(
        "runs.close",
        "cmd-runs-close",
        "runs",
        &[],
        Tool("runs.close", json!({})),
    ));
    // Streamlines: Alt + L adds a seed line across the mesh near the low
    // end of its longest side (where a duct's inlet usually is), or turns
    // the current set on and off.
    v.push(cmd(
        "stream.set:toggle",
        "cmd-stream-toggle",
        "slice",
        &["Alt+L"],
        Dynamic("stream.set", |s| {
            let m = s.mesh.as_ref()?;
            match s.display.current_stream() {
                Some(k) => Some(json!({
                    "stream": k + 1,
                    "enabled": !s.display.streams[k].enabled,
                })),
                None => {
                    let vector = m
                        .fields
                        .names()
                        .iter()
                        .any(|n| m.fields.get(n).is_some_and(|f| f.is_vector()));
                    vector.then(|| json!({"new": true, "seed": "line"}))
                }
            }
        }),
    ));
    for kind in murmel_engine::Seed::KINDS {
        v.push(cmd(
            format!("stream.set:new_{kind}"),
            format!("cmd-stream-new-{kind}"),
            "slice",
            &[],
            match kind {
                "line" => Dynamic("stream.set", |s| new_stream(s, "line")),
                "sphere" => Dynamic("stream.set", |s| new_stream(s, "sphere")),
                "patch" => Dynamic("stream.set", |s| new_stream(s, "patch")),
                _ => Dynamic("stream.set", |s| new_stream(s, "plane")),
            },
        ));
    }
    for d in murmel_engine::Direction::ALL {
        v.push(cmd(
            format!("stream.set:{}", d.key()),
            format!("cmd-stream-{}", d.key()),
            "slice",
            &[],
            match d {
                murmel_engine::Direction::Forward => Dynamic("stream.set", |s| {
                    s.display
                        .current_stream()
                        .map(|_| json!({"direction": "forward"}))
                }),
                murmel_engine::Direction::Backward => Dynamic("stream.set", |s| {
                    s.display
                        .current_stream()
                        .map(|_| json!({"direction": "backward"}))
                }),
                murmel_engine::Direction::Both => Dynamic("stream.set", |s| {
                    s.display
                        .current_stream()
                        .map(|_| json!({"direction": "both"}))
                }),
            },
        ));
    }
    v.push(cmd(
        "stream.set:tubes",
        "cmd-stream-tubes",
        "slice",
        &[],
        Dynamic("stream.set", |s| {
            let k = s.display.current_stream()?;
            Some(json!({"look": match s.display.streams[k].look {
                murmel_engine::Look::Lines => "tubes",
                murmel_engine::Look::Tubes => "lines",
            }}))
        }),
    ));
    v.push(cmd(
        "stream.set:arrowheads",
        "cmd-stream-arrowheads",
        "slice",
        &[],
        Dynamic("stream.set", |s| {
            let k = s.display.current_stream()?;
            Some(json!({"arrowheads": !s.display.streams[k].arrowheads}))
        }),
    ));
    v.push(cmd(
        "stream.set:more",
        "cmd-stream-more",
        "slice",
        &[],
        Dynamic("stream.set", |s| {
            let k = s.display.current_stream()?;
            let n = s.display.streams[k].count;
            let more = (n * 3 / 2).max(n + 1).min(murmel_engine::stream::MAX_COUNT);
            (more != n).then(|| json!({"count": more}))
        }),
    ));
    v.push(cmd(
        "stream.set:fewer",
        "cmd-stream-fewer",
        "slice",
        &[],
        Dynamic("stream.set", |s| {
            let k = s.display.current_stream()?;
            let n = s.display.streams[k].count;
            let fewer = (n * 2 / 3).max(murmel_engine::stream::MIN_COUNT);
            (fewer != n).then(|| json!({"count": fewer}))
        }),
    ));
    v.push(cmd(
        "stream.set:solid",
        "cmd-stream-solid",
        "slice",
        &[],
        Dynamic("stream.set", |s| {
            s.display
                .current_stream()
                .map(|_| json!({"color": "solid"}))
        }),
    ));
    v.push(cmd(
        "stream.set:field",
        "cmd-stream-field",
        "slice",
        &[],
        Dynamic("stream.set", |s| {
            s.display
                .current_stream()
                .map(|_| json!({"color": "field"}))
        }),
    ));
    v.push(cmd(
        "stream.clear",
        "cmd-stream-clear",
        "slice",
        &[],
        Dynamic("stream.clear", |s| {
            s.display.current_stream().map(|_| json!({}))
        }),
    ));
    v.push(cmd(
        "stream.clear:all",
        "cmd-stream-clear-all",
        "slice",
        &[],
        Dynamic("stream.clear", |s| {
            (!s.display.streams.is_empty()).then(|| json!({"all": true}))
        }),
    ));
    for l in murmel_engine::MeshLook::ALL {
        v.push(cmd(
            format!("display.mesh_look:{}", l.key()),
            format!("cmd-mesh-look-{}", l.key()),
            "geometry",
            &[],
            Tool("display.mesh_look", json!({ "look": l })),
        ));
    }
    // Regions of interest: Alt + R adds a box in the middle of the mesh,
    // or turns the current region on and off.
    v.push(cmd(
        "region.set:toggle",
        "cmd-region-toggle",
        "region",
        &["Alt+R"],
        Dynamic("region.set", |s| {
            s.mesh.as_ref()?;
            Some(match s.display.current_region() {
                Some(k) => json!({
                    "region": k + 1,
                    "enabled": !s.display.regions[k].enabled,
                }),
                None => json!({"new": true, "shape": "box"}),
            })
        }),
    ));
    // Alt + Shift + R: the current box, sphere or slab region cuts flat,
    // or whole cells again.
    v.push(cmd(
        "region.set:cut",
        "cmd-region-cut",
        "region",
        &["Alt+Shift+R"],
        Dynamic("region.set", |s| {
            let k = s.display.current_region()?;
            let r = &s.display.regions[k];
            r.shape.cuts_flat().then(|| {
                let cut = match r.cut {
                    murmel_engine::ClipMode::Flat => "crinkle",
                    murmel_engine::ClipMode::Crinkle => "flat",
                };
                json!({"region": k + 1, "cut": cut})
            })
        }),
    ));
    for shape in ["box", "sphere", "slab"] {
        v.push(cmd(
            format!("region.set:{shape}"),
            format!("cmd-region-{shape}"),
            "region",
            &[],
            Dynamic(
                "region.set",
                match shape {
                    "box" => |s: &Session| {
                        s.mesh
                            .as_ref()
                            .map(|_| json!({"new": true, "shape": "box"}))
                    },
                    "sphere" => |s: &Session| {
                        s.mesh
                            .as_ref()
                            .map(|_| json!({"new": true, "shape": "sphere"}))
                    },
                    _ => |s: &Session| {
                        s.mesh
                            .as_ref()
                            .map(|_| json!({"new": true, "shape": "slab"}))
                    },
                },
            ),
        ));
    }
    v.push(cmd(
        "region.set:picked",
        "cmd-region-picked",
        "region",
        &[],
        Dynamic("region.set", |s| {
            let cells: Vec<u32> = s
                .display
                .selection
                .iter()
                .filter_map(|i| match i {
                    Item::Cell(c) => Some(*c),
                    _ => None,
                })
                .collect();
            (!cells.is_empty())
                .then(|| json!({"new": true, "shape": "cells", "cells": cells, "rings": 1}))
        }),
    ));
    v.push(cmd(
        "region.set:zone",
        "cmd-region-zone",
        "region",
        &[],
        Dynamic("region.set", |s| {
            let m = s.mesh.as_ref()?;
            let z = s.display.selection.iter().rev().find_map(|i| match i {
                Item::Zone(z) => Some(*z),
                _ => None,
            })?;
            m.mesh
                .zones
                .get(z as usize)
                .map(|name| json!({"new": true, "shape": "zone", "zone": name}))
        }),
    ));
    v.push(cmd(
        "region.set:patch",
        "cmd-region-patch",
        "region",
        &[],
        Dynamic("region.set", |s| {
            let m = s.mesh.as_ref()?;
            let p = s.display.selection.iter().rev().find_map(|i| match i {
                Item::Patch(p) => Some(*p),
                _ => None,
            })?;
            m.mesh
                .patches
                .get(p as usize)
                .map(|pa| json!({"new": true, "shape": "patch", "patch": pa.name, "layers": 3}))
        }),
    ));
    v.push(cmd(
        "region.clear",
        "cmd-region-clear",
        "region",
        &[],
        Dynamic("region.clear", |s| {
            s.display.current_region().map(|k| json!({"region": k + 1}))
        }),
    ));
    v.push(cmd(
        "region.clear:all",
        "cmd-region-clear-all",
        "region",
        &[],
        Dynamic("region.clear", |s| {
            (!s.display.regions.is_empty()).then(|| json!({"all": true}))
        }),
    ));
    v.push(cmd(
        "display.visibility:hide",
        "cmd-hide",
        "selection",
        &["H"],
        Dynamic("display.visibility", |s| {
            selected(s).map(|ids| json!({"action": "hide", "items": ids}))
        }),
    ));
    v.push(cmd(
        "display.visibility:isolate",
        "cmd-isolate",
        "selection",
        &["I"],
        Dynamic("display.visibility", |s| {
            selected(s).map(|ids| json!({"action": "isolate", "items": ids}))
        }),
    ));
    v.push(cmd(
        "display.visibility:show_all",
        "cmd-show-all",
        "selection",
        &["Alt+H"],
        Dynamic("display.visibility", |s| {
            s.has_scene().then(|| json!({"action": "show_all"}))
        }),
    ));
    // Patch colours switched off and on (the maintainer's ask of
    // 2026-11-30: large patches such as the walls hide the small ones);
    // no keys of their own, bind them in Shortcuts.
    v.push(cmd(
        "display.color_switch:selection",
        "cmd-color-switch",
        "selection",
        &[],
        Dynamic("display.color_switch", |s| {
            let m = s.mesh.as_ref()?;
            let ids: Vec<String> = s
                .display
                .selection
                .iter()
                .filter(|i| matches!(i, Item::Patch(_)))
                .map(|i| i.id(&m.mesh))
                .collect();
            (!ids.is_empty()).then(|| json!({"items": ids}))
        }),
    ));
    v.push(cmd(
        "display.color_switch:walls_off",
        "cmd-color-off-walls",
        "display",
        &[],
        Dynamic("display.color_switch", |s| {
            s.mesh
                .as_ref()
                .filter(|m| m.mesh.patches.iter().any(|p| p.role == PatchRole::Wall))
                .map(|_| json!({"role": "wall", "on": false}))
        }),
    ));
    v.push(cmd(
        "display.color_switch:all_on",
        "cmd-color-on-all",
        "display",
        &[],
        Dynamic("display.color_switch", |s| {
            (!s.display.color_off.is_empty()).then(|| json!({"all": true, "on": true}))
        }),
    ));
    // The inside colour of geometries, and of a volume mesh's faces (the
    // maintainer's cards of 2026-12-30: "all switchable by the user").
    v.push(cmd(
        "display.sides:toggle",
        "cmd-sides-toggle",
        "display",
        &[],
        Dynamic("display.sides", |s| {
            Some(json!({"on": !s.display.sides.on}))
        }),
    ));
    v.push(cmd(
        "display.sides:mesh",
        "cmd-sides-mesh",
        "display",
        &[],
        Dynamic("display.sides", |s| {
            // a switch that would show nothing turns both on
            let shows = s.display.sides.on && s.display.sides.mesh;
            Some(if shows {
                json!({"volume": false})
            } else {
                json!({"on": true, "volume": true})
            })
        }),
    ));
    v.push(cmd(
        "display.sides:swap",
        "cmd-sides-swap",
        "selection",
        &[],
        Dynamic("display.sides", |s| {
            let item = s
                .display
                .selection
                .iter()
                .rev()
                .copied()
                .find(|&i| murmel_engine::sides::Sides::takes(i))?;
            let on = !s.display.sides.swapped.contains(&item);
            Some(json!({"item": item.id(s.mesh_or_empty()), "swap": on}))
        }),
    ));
    v.push(cmd(
        "settings.patch_colors:forget_all",
        "cmd-forget-patch-colors",
        "display",
        &[],
        Tool("settings.patch_colors", json!({"forget_all": true})),
    ));
    // Measuring (UI spec addition, 2026-11-24): M and Shift + M start
    // the window's measure mode, whose clicks end in measure.add; P is
    // the Properties panel, so probes take Shift + P.
    v.push(cmd(
        "window.measure_distance",
        "cmd-measure-distance",
        "measure",
        &["M"],
        Window(Some("measure.add")),
    ));
    v.push(cmd(
        "window.measure_angle",
        "cmd-measure-angle",
        "measure",
        &["Shift+M"],
        Window(Some("measure.add")),
    ));
    v.push(cmd(
        "window.probe",
        "cmd-probe",
        "measure",
        &["Shift+P"],
        Window(Some("probe.add")),
    ));
    v.push(cmd(
        "window.probe_history",
        "cmd-probe-history",
        "measure",
        &[],
        Window(Some("probe.history")),
    ));
    v.push(cmd(
        "measure.remove:selected",
        "cmd-measure-remove-selected",
        "measure",
        &["Delete", "Backspace"],
        Dynamic("measure.remove", |s| {
            let m = s.mesh.as_ref()?;
            let ids: Vec<String> = s
                .display
                .selection
                .iter()
                .filter(|i| matches!(i, Item::Measure(_) | Item::Probe(_)))
                .map(|i| i.id(&m.mesh))
                .collect();
            (!ids.is_empty()).then(|| json!({ "items": ids }))
        }),
    ));
    v.push(cmd(
        "measure.remove:all",
        "cmd-measure-remove-all",
        "measure",
        &[],
        Dynamic("measure.remove", |s| {
            let d = &s.display;
            (s.mesh.is_some() && !(d.measurements.is_empty() && d.probes.is_empty()))
                .then(|| json!({"all": true}))
        }),
    ));
    v.push(cmd(
        "view.fit:selection",
        "cmd-fit-selection",
        "selection",
        &[],
        Dynamic("view.fit", |s| {
            let it = s.display.current().filter(|&i| i != Item::Mesh)?;
            Some(json!({"item": it.id(s.mesh_or_empty())}))
        }),
    ));
    v.push(cmd(
        "select.clear",
        "cmd-clear-selection",
        "selection",
        &["Escape"],
        Dynamic("select.clear", |s| {
            (!s.display.selection.is_empty()).then(|| json!({}))
        }),
    ));
    for t in murmel_engine::PickTarget::ALL {
        v.push(cmd(
            format!("select.filter:{}", t.key()),
            format!("cmd-pick-{}", t.key()),
            "selection",
            &[],
            Tool("select.filter", json!({ "target": t })),
        ));
    }
    v.push(cmd(
        "journal.undo",
        "cmd-undo",
        "edit",
        &["Ctrl+Z"],
        Dynamic("journal.undo", |s| {
            (!s.journal.undo.is_empty()).then(|| json!({}))
        }),
    ));
    v.push(cmd(
        "journal.redo",
        "cmd-redo",
        "edit",
        &["Ctrl+Shift+Z"],
        Dynamic("journal.redo", |s| {
            (!s.journal.redo.is_empty()).then(|| json!({}))
        }),
    ));
    // Prepare for meshing (the Prepare menu, the maintainer's cards of
    // 2026-12-10): the panel and its four steps, its Auto, its one
    // history and its save. B is the field colouring, so the panel takes
    // Shift + B, which started the pick mode before the panel had steps.
    v.push(cmd(
        "window.prepare",
        "cmd-prepare",
        "patch",
        &["Shift+B"],
        Window(Some("prepare.status")),
    ));
    for step in murmel_engine::prepare::Step::ALL {
        let key = step.key();
        v.push(cmd(
            format!("window.prepare_step:{key}"),
            format!("cmd-prepare-step-{key}"),
            "patch",
            &[],
            Window(Some("prepare.status")),
        ));
    }
    // The unit of the numbers of a surface model, which an STL does not say.
    for (name, input) in [
        (
            "mm",
            (|s| model_unit(s, Units::Millimetres)) as fn(&Session) -> _,
        ),
        ("cm", |s| model_unit(s, Units::Centimetres)),
        ("m", |s| model_unit(s, Units::Metres)),
        ("in", |s| model_unit(s, Units::Inches)),
    ] {
        v.push(cmd(
            format!("prepare.set_unit:{name}"),
            format!("cmd-prepare-unit-{name}"),
            "patch",
            &[],
            Dynamic("prepare.set_unit", input),
        ));
    }
    // How finely the faces of the open STEP file are cut (FS-05); own
    // values are the Flow space step's.
    for (name, input) in [
        (
            "coarse",
            (|s| resolution(s, Preset::Coarse)) as fn(&Session) -> _,
        ),
        ("normal", |s| resolution(s, Preset::Normal)),
        ("fine", |s| resolution(s, Preset::Fine)),
    ] {
        v.push(cmd(
            format!("step.set_resolution:{name}"),
            format!("cmd-step-resolution-{name}"),
            "patch",
            &[],
            Dynamic("step.set_resolution", input),
        ));
    }
    // The openings of a CAD part and the space the fluid fills behind them
    // (FS-09 to FS-14, FS-18): found by Auto, marked by pointing at the picture,
    // used as the model, and kept in a file beside the STEP file.
    v.push(cmd(
        "flow.propose",
        "cmd-flow-propose",
        "patch",
        &[],
        Dynamic("flow.propose", |s| {
            s.step_model().is_some().then(|| json!({}))
        }),
    ));
    for (id, label, tool) in [
        ("window.flow_mark", "cmd-flow-mark", "flow.mark"),
        ("window.flow_inside", "cmd-flow-inside", "flow.inside"),
    ] {
        v.push(cmd(id, label, "patch", &[], Window(Some(tool))));
    }
    v.push(cmd(
        "flow.use",
        "cmd-flow-use",
        "patch",
        &[],
        Dynamic("flow.use", |s| {
            let f = s.flow_facts()?;
            (f.used || f.closed).then(|| json!({"on": !f.used}))
        }),
    ));
    // the gaps between the parts of an assembly, all at once (FS-15)
    v.push(cmd(
        "flow.gap:close",
        "cmd-flow-gap-close",
        "patch",
        &[],
        Dynamic("flow.gap", |s| {
            any_gap(s).then(|| json!({"state": "close"}))
        }),
    ));
    v.push(cmd(
        "flow.gap:keep",
        "cmd-flow-gap-keep",
        "patch",
        &[],
        Dynamic("flow.gap", |s| any_gap(s).then(|| json!({"state": "keep"}))),
    ));
    for (id, label, tool) in [
        ("window.flow_save", "cmd-flow-save", "flow.save"),
        ("window.flow_load", "cmd-flow-load", "flow.load"),
    ] {
        v.push(cmd(id, label, "patch", &[], Window(Some(tool))));
    }
    v.push(cmd(
        "prepare.auto:patches",
        "cmd-prepare-auto-patches",
        "patch",
        &[],
        Dynamic("prepare.auto", |s| {
            surface_open(s).then(|| json!({"step": "patches"}))
        }),
    ));
    v.push(cmd(
        "prepare.auto:all",
        "cmd-prepare-auto-all",
        "patch",
        &[],
        Dynamic("prepare.auto", |s| {
            surface_open(s).then(|| json!({"step": "all"}))
        }),
    ));
    v.push(cmd(
        "prepare.undo",
        "cmd-prepare-undo",
        "patch",
        &[],
        Dynamic("prepare.undo", |s| {
            (surface_open(s) && murmel_engine::prepare::status(s).undo > 0).then(|| json!({}))
        }),
    ));
    v.push(cmd(
        "prepare.redo",
        "cmd-prepare-redo",
        "patch",
        &[],
        Dynamic("prepare.redo", |s| {
            (surface_open(s) && murmel_engine::prepare::status(s).redo > 0).then(|| json!({}))
        }),
    ));
    v.push(cmd(
        "window.prepare_save",
        "cmd-prepare-save",
        "patch",
        &[],
        Window(Some("prepare.save")),
    ));
    // The Blocking editor, stage M1 (plan "Manual mesh blocking
    // editor"): open, show and save a blocking, what a click picks, its
    // depth cues. Its own keys (group EDITOR) arrive with its tools,
    // stage M2 on.
    v.push(cmd(
        "window.block_new",
        "cmd-block-new",
        "blocking",
        &[],
        Window(Some("block.new")),
    ));
    v.push(cmd(
        "window.block_open",
        "cmd-block-open",
        "blocking",
        &[],
        Window(Some("block.open")),
    ));
    v.push(cmd(
        "window.blocking",
        "cmd-blocking",
        "blocking",
        &[],
        Window(Some("block.info")),
    ));
    v.push(cmd(
        "window.block_save",
        "cmd-block-save",
        "blocking",
        &[],
        Window(Some("block.save")),
    ));
    v.push(cmd(
        "block.close",
        "cmd-block-close",
        "blocking",
        &[],
        Dynamic("block.close", |s| s.has_blocking().then(|| json!({}))),
    ));
    v.push(cmd(
        "block.select:clear",
        "cmd-block-select-clear",
        "blocking",
        &[],
        Dynamic("block.select", |s| {
            let flat = s.flat.as_ref().is_some_and(|f| !f.selection.is_empty());
            (flat || s.blocking.as_ref().is_some_and(|b| !b.selection.is_empty()))
                .then(|| json!({"clear": true}))
        }),
    ));
    for f in murmel_engine::blocking::Filter::ALL {
        v.push(cmd(
            format!("block.filter:{}", f.key()),
            format!("cmd-block-filter-{}", f.key()),
            "blocking",
            &[],
            match f {
                murmel_engine::blocking::Filter::Any => Dynamic("block.filter", |s| {
                    s.blocking.is_some().then(|| json!({"filter": "any"}))
                }),
                murmel_engine::blocking::Filter::Corners => Dynamic("block.filter", |s| {
                    s.blocking.is_some().then(|| json!({"filter": "corners"}))
                }),
                murmel_engine::blocking::Filter::Edges => Dynamic("block.filter", |s| {
                    s.blocking.is_some().then(|| json!({"filter": "edges"}))
                }),
                murmel_engine::blocking::Filter::Faces => Dynamic("block.filter", |s| {
                    s.blocking.is_some().then(|| json!({"filter": "faces"}))
                }),
                murmel_engine::blocking::Filter::Blocks => Dynamic("block.filter", |s| {
                    s.blocking.is_some().then(|| json!({"filter": "blocks"}))
                }),
            },
        ));
    }
    v.push(cmd(
        "block.look:hidden",
        "cmd-block-look-hidden",
        "blocking",
        &[],
        Dynamic("block.look", |s| {
            s.blocking.as_ref().map(|b| {
                use murmel_engine::blocking::Hidden;
                let next = match b.look.hidden {
                    Hidden::Dimmed => Hidden::Shown,
                    Hidden::Shown => Hidden::Off,
                    Hidden::Off => Hidden::Dimmed,
                };
                json!({"hidden": next.key()})
            })
        }),
    ));
    v.push(cmd(
        "block.look:halos",
        "cmd-block-look-halos",
        "blocking",
        &[],
        Dynamic("block.look", |s| {
            s.blocking.as_ref().map(|b| json!({"halos": !b.look.halos}))
        }),
    ));
    v.push(cmd(
        "block.look:rock",
        "cmd-block-look-rock",
        "blocking",
        &[],
        Dynamic("block.look", |s| {
            s.blocking.as_ref().map(|b| json!({"rock": !b.look.rock}))
        }),
    ));
    // The editor's own keys (stage M2 "Corners"): they act while the
    // Blocking panel is open and win there over the other keys (V is the
    // view's elsewhere, Ctrl + Z the view's undo).
    for t in murmel_engine::blocking::Tool::ALL {
        use murmel_engine::blocking::Tool;
        let keys: &[&'static str] = match t {
            Tool::Select => &[],
            Tool::Corners => &["Q"],
            Tool::Section => &["X"],
            Tool::Extrude => &["E"],
            Tool::Connect => &["B"],
            Tool::Split => &["S"],
            Tool::Move => &["V"],
        };
        v.push(cmd(
            format!("block.tool:{}", t.key()),
            format!("cmd-block-tool-{}", t.key()),
            EDITOR,
            keys,
            match t {
                Tool::Select => Dynamic("block.tool", |s| {
                    s.blocking.is_some().then(|| json!({"tool": "select"}))
                }),
                Tool::Corners => Dynamic("block.tool", |s| {
                    s.blocking.is_some().then(|| json!({"tool": "corners"}))
                }),
                Tool::Section => Dynamic("block.tool", |s| {
                    s.blocking.is_some().then(|| json!({"tool": "section"}))
                }),
                Tool::Extrude => Dynamic("block.tool", |s| {
                    s.blocking.is_some().then(|| json!({"tool": "extrude"}))
                }),
                Tool::Connect => Dynamic("block.tool", |s| {
                    s.blocking.is_some().then(|| json!({"tool": "connect"}))
                }),
                Tool::Split => Dynamic("block.tool", |s| {
                    s.blocking.is_some().then(|| json!({"tool": "split"}))
                }),
                Tool::Move => Dynamic("block.tool", |s| {
                    s.blocking.is_some().then(|| json!({"tool": "move"}))
                }),
            },
        ));
    }
    v.push(cmd(
        "block.undo",
        "cmd-block-undo",
        EDITOR,
        &["Ctrl+Z"],
        Dynamic("block.undo", |s| {
            let flat = s.flat.as_ref().is_some_and(|f| f.steps().0 > 0);
            (flat
                || s.blocking
                    .as_ref()
                    .is_some_and(|b| !b.history.undo_steps().is_empty()))
            .then(|| json!({}))
        }),
    ));
    v.push(cmd(
        "block.redo",
        "cmd-block-redo",
        EDITOR,
        &["Ctrl+Shift+Z"],
        Dynamic("block.redo", |s| {
            let flat = s.flat.as_ref().is_some_and(|f| f.steps().1 > 0);
            (flat
                || s.blocking
                    .as_ref()
                    .is_some_and(|b| !b.history.redo_steps().is_empty()))
            .then(|| json!({}))
        }),
    ));
    v.push(cmd(
        "block.remove_vertex",
        "cmd-block-remove-vertex",
        EDITOR,
        &[],
        Dynamic("block.remove_vertex", |s| {
            selected_corners(s)
                .filter(|v| !v.is_empty())
                .map(|v| json!({"vertices": v}))
        }),
    ));
    // Stage M3 "Build": Delete takes the selected blocks, else the
    // selected corners; the ring, a block of the ring, a split at the
    // middle and the cells of a chain from the palette.
    v.push(cmd(
        "block.delete",
        "cmd-block-delete",
        EDITOR,
        // Backspace too: the big delete key of a Mac keyboard is
        // Backspace, its forward Delete needs fn (docs/pitfalls.md).
        &["Delete", "Backspace"],
        Dynamic("block.delete", |s| {
            if let Some(f) = &s.flat {
                let block = |p: &_| matches!(p, murmel_engine::flat::FlatPick::Block(_));
                return f.selection.iter().any(block).then(|| json!({}));
            }
            let b = s.blocking.as_ref()?;
            b.selection
                .iter()
                .any(|p| {
                    matches!(
                        p,
                        murmel_engine::blocking::Pick::Block(_)
                            | murmel_engine::blocking::Pick::Corner(_)
                    )
                })
                .then(|| json!({}))
        }),
    ));
    v.push(cmd(
        "block.remove_block",
        "cmd-block-remove-block",
        EDITOR,
        &[],
        Dynamic("block.remove_block", |s| {
            let blocks: Vec<usize> = s
                .blocking
                .as_ref()?
                .selection
                .iter()
                .filter_map(|p| match p {
                    murmel_engine::blocking::Pick::Block(k) => Some(*k),
                    _ => None,
                })
                .collect();
            (!blocks.is_empty()).then(|| json!({"blocks": blocks}))
        }),
    ));
    v.push(cmd(
        "block.add_block",
        "cmd-block-add-block",
        EDITOR,
        &[],
        Dynamic("block.add_block", |s| {
            (s.blocking.as_ref()?.ring.len() == 8).then(|| json!({}))
        }),
    ));
    v.push(cmd(
        "block.ring",
        "cmd-block-ring-clear",
        EDITOR,
        &[],
        Dynamic("block.ring", |s| {
            (!s.blocking.as_ref()?.ring.is_empty()).then(|| json!({"corners": []}))
        }),
    ));
    v.push(cmd(
        "block.split_block",
        "cmd-block-split-block",
        EDITOR,
        &[],
        Dynamic("block.split_block", |s| {
            selected_edge(s).map(|e| json!({"edge": e, "at": 0.5}))
        }),
    ));
    // Stage M4 "Connect": two selected outside faces connected or the
    // first welded onto the second, the closed gap behind the selected
    // face filled.
    v.push(cmd(
        "block.connect",
        "cmd-block-connect",
        EDITOR,
        &[],
        Dynamic("block.connect", |s| {
            (selected_outside_faces(s)? == 2).then(|| json!({}))
        }),
    ));
    v.push(cmd(
        "block.weld_faces",
        "cmd-block-weld-faces",
        EDITOR,
        &[],
        Dynamic("block.weld_faces", |s| {
            (selected_outside_faces(s)? == 2).then(|| json!({}))
        }),
    ));
    v.push(cmd(
        "block.fill_gap",
        "cmd-block-fill-gap",
        EDITOR,
        &[],
        Dynamic("block.fill_gap", |s| {
            let b = s.blocking.as_ref()?;
            let face = b.first_face()?;
            b.gap_behind(face).map(|_| json!({"face": face}))
        }),
    ));
    v.push(cmd(
        "block.set_count:more",
        "cmd-block-set-count-more",
        EDITOR,
        &[],
        Dynamic("block.set_count", |s| {
            selected_edge(s).map(|e| json!({"edge": e, "by": 1}))
        }),
    ));
    v.push(cmd(
        "block.set_count:fewer",
        "cmd-block-set-count-fewer",
        EDITOR,
        &[],
        Dynamic("block.set_count", |s| {
            selected_edge(s).map(|e| json!({"edge": e, "by": -1}))
        }),
    ));
    v.push(cmd(
        "block.weld_vertices",
        "cmd-block-weld-vertices",
        EDITOR,
        &[],
        Dynamic("block.weld_vertices", |s| {
            selected_corners(s)
                .filter(|v| v.len() == 2)
                .map(|v| json!({"pairs": [[v[0], v[1]]]}))
        }),
    ));
    v.push(cmd(
        "block.set_tie:free",
        "cmd-block-set-tie-free",
        EDITOR,
        &[],
        Dynamic("block.set_tie", |s| {
            let b = s.blocking.as_ref()?;
            let tied: Vec<usize> = selected_corners(s)?
                .into_iter()
                .filter(|v| b.file.ties.contains_key(v))
                .collect();
            (tied.len() == 1).then(|| json!({"vertex": tied[0]}))
        }),
    ));
    // The Heal step: the safe repairs, and all the checks propose.
    v.push(cmd(
        "heal.repair:safe",
        "cmd-heal-safe",
        "patch",
        &[],
        Dynamic("heal.repair", |s| {
            healable(s).then(|| json!({"repairs": "safe"}))
        }),
    ));
    v.push(cmd(
        "heal.repair:all",
        "cmd-heal-all",
        "patch",
        &[],
        Dynamic("heal.repair", |s| {
            healable(s).then(|| json!({"repairs": "all"}))
        }),
    ));
    // What the solver takes as solid, on a plane through the surface.
    v.push(cmd(
        "solid.set:inside",
        "cmd-solid-inside",
        "patch",
        &[],
        Dynamic("solid.set", |s| {
            surface_open(s).then(|| json!({"show": "inside"}))
        }),
    ));
    v.push(cmd(
        "solid.set:distance",
        "cmd-solid-distance",
        "patch",
        &[],
        Dynamic("solid.set", |s| {
            surface_open(s).then(|| json!({"show": "distance"}))
        }),
    ));
    v.push(cmd(
        "solid.clear",
        "cmd-solid-clear",
        "patch",
        &[],
        Dynamic("solid.clear", |s| {
            s.display.solid.is_some().then(|| json!({}))
        }),
    ));
    // The Edges and Small features steps (the feature lines, on the
    // crate shared with KoflCraft): find the lines, propose for the cell
    // size given once, mark the lines selected (K, R, U while lines are
    // selected; the maintainer's card 4 of 2026-12-10), and step through
    // the small features (J, Shift + J).
    v.push(cmd(
        "edge.detect",
        "cmd-edge-detect",
        "patch",
        &[],
        Dynamic("edge.detect", |s| surface_open(s).then(|| json!({}))),
    ));
    v.push(cmd(
        "edge.propose",
        "cmd-edge-propose",
        "patch",
        &[],
        Dynamic("edge.propose", |s| {
            (surface_open(s)
                && murmel_engine::prepare::status(s)
                    .edges
                    .is_some_and(|e| e.cell_size.is_some()))
            .then(|| json!({}))
        }),
    ));
    fn lines_selected(s: &Session) -> bool {
        surface_open(s) && !s.display.edge_lines.selected.is_empty()
    }
    v.push(cmd(
        "edge.set:keep",
        "cmd-edge-set-keep",
        "patch",
        &["K"],
        Dynamic("edge.set", |s| {
            lines_selected(s).then(|| json!({"class": "keep", "selected": true}))
        }),
    ));
    v.push(cmd(
        "edge.set:relax",
        "cmd-edge-set-relax",
        "patch",
        &["Shift+K"],
        Dynamic("edge.set", |s| {
            lines_selected(s).then(|| json!({"class": "relax", "selected": true}))
        }),
    ));
    v.push(cmd(
        "edge.set:auto",
        "cmd-edge-set-auto",
        "patch",
        &["U"],
        Dynamic("edge.set", |s| {
            lines_selected(s).then(|| json!({"class": "auto", "selected": true}))
        }),
    ));
    v.push(cmd(
        "feature.small",
        "cmd-feature-small",
        "patch",
        &[],
        Window(Some("feature.small")),
    ));
    v.push(cmd(
        "window.feature_next",
        "cmd-feature-next",
        "patch",
        &["J"],
        Window(Some("feature.go")),
    ));
    v.push(cmd(
        "window.feature_previous",
        "cmd-feature-previous",
        "patch",
        &["Shift+J"],
        Window(Some("feature.go")),
    ));
    v.push(cmd(
        "zone.show",
        "cmd-zone-show",
        "patch",
        &[],
        Dynamic("zone.show", |s| {
            murmel_engine::prepare::status(s)
                .surface
                .then(|| json!({"on": !s.display.zones.shown}))
        }),
    ));
    // The patch editor of a surface model (the Patches step): the pick
    // mode, whose click ends in the name popup and patch.select_plane;
    // its own undo, the rest of the facets to walls, every patch
    // cleared, and the files.
    v.push(cmd(
        "window.define_patches",
        "cmd-define-patches",
        "patch",
        &[],
        Window(Some("patch.select_plane")),
    ));
    // What a click (or a drag) in the pick mode does; the patch panel's
    // tool buttons and Boundaries ▸ Pick tool (the maintainer's card of
    // 2026-11-29). Each starts the pick mode when it is off.
    for (key, tool) in [
        ("flat", "patch.select_plane"),
        ("smooth", "patch.grow"),
        ("normal", "patch.select_normal"),
        ("box", "patch.select_box"),
        ("brush", "patch.brush"),
    ] {
        v.push(cmd(
            format!("window.patch_tool:{key}"),
            format!("cmd-patch-tool-{key}"),
            "patch",
            &[],
            Window(Some(tool)),
        ));
    }
    v.push(cmd(
        "window.patch_load",
        "cmd-patch-load",
        "patch",
        &[],
        Window(Some("patch.load")),
    ));
    v.push(cmd(
        "window.patch_save",
        "cmd-patch-save",
        "patch",
        &[],
        Window(Some("patch.save")),
    ));
    v.push(cmd(
        "window.patch_export_stl",
        "cmd-patch-export-stl",
        "patch",
        &[],
        Window(Some("patch.export_stl")),
    ));
    v.push(cmd(
        "patch.undo",
        "cmd-patch-undo",
        "patch",
        &[],
        Dynamic("patch.undo", |s| {
            s.patches
                .as_ref()
                .is_some_and(|e| !e.undo_steps().is_empty())
                .then(|| json!({}))
        }),
    ));
    v.push(cmd(
        "patch.rest:walls",
        "cmd-patch-rest-walls",
        "patch",
        &[],
        Dynamic("patch.rest", |s| {
            surface_open(s).then(|| json!({"name": "walls", "role": "wall"}))
        }),
    ));
    v.push(cmd(
        "patch.clear:all",
        "cmd-patch-clear-all",
        "patch",
        &[],
        Dynamic("patch.clear", |s| {
            surface_open(s).then(|| json!({"all": true}))
        }),
    ));
    // The steps to undo and redo; a click on one walks there.
    v.push(cmd(
        "window.undo_history",
        "cmd-undo-history",
        "edit",
        &[],
        Window(Some("journal.list")),
    ));
    // The view as a picture on the clipboard, as the viewport shows it.
    v.push(cmd(
        "window.copy_image",
        "cmd-copy-image",
        "edit",
        &["Ctrl+Shift+C"],
        Window(None),
    ));
    // The view with the export window's look (background, overlays,
    // texts, logo) on the clipboard.
    v.push(cmd(
        "window.copy_export_look",
        "cmd-copy-export-look",
        "edit",
        &["Ctrl+Alt+C"],
        Window(Some("export.preview")),
    ));
    for t in ["dark", "light", "system"] {
        v.push(cmd(
            format!("settings.set_theme:{t}"),
            format!("cmd-theme-{t}"),
            "settings",
            &[],
            Tool("settings.set_theme", json!({ "theme": t })),
        ));
    }
    for p in murmel_engine::navigation::PRESETS {
        v.push(cmd(
            format!("settings.set_bindings:{p}"),
            format!("preset-{p}"),
            "settings",
            &[],
            Tool("settings.set_bindings", json!({ "preset": p })),
        ));
    }
    for p in murmel_engine::Placement::ALL {
        v.push(cmd(
            format!("settings.set_view_cube:{}", p.key()),
            format!("cube-placement-{}", p.key()),
            "settings",
            &[],
            Tool("settings.set_view_cube", json!({ "placement": p })),
        ));
    }
    v.push(cmd(
        "settings.set_view_cube:auto_hide",
        "cmd-cube-auto-hide",
        "settings",
        &[],
        Dynamic("settings.set_view_cube", |s| {
            Some(json!({"auto_hide": !s.view_cube.auto_hide}))
        }),
    ));
    v.push(cmd(
        "settings.set_agents",
        "cmd-agents",
        "settings",
        &[],
        Dynamic("settings.set_agents", |s| {
            Some(json!({"enabled": !s.agents}))
        }),
    ));
    v.push(cmd(
        "settings.set_colors:reset",
        "settings-reset-colors",
        "settings",
        &[],
        Tool("settings.set_colors", json!({"reset": true})),
    ));
    // Your defaults: the selected item's settings, the view's look, the
    // colouring of the field shown; or forget them all.
    v.push(cmd(
        "settings.set_default:selected",
        "cmd-defaults-selected",
        "settings",
        &[],
        Dynamic("settings.set_default", |s| {
            let m = s.mesh.as_ref()?;
            let item = s
                .display
                .selection
                .iter()
                .rev()
                .copied()
                .find(|&i| murmel_engine::defaults::Kind::of_item(i).is_some())?;
            Some(json!({"item": item.id(&m.mesh)}))
        }),
    ));
    v.push(cmd(
        "settings.set_default:view",
        "cmd-defaults-view",
        "settings",
        &[],
        Tool("settings.set_default", json!({"kind": "view"})),
    ));
    v.push(cmd(
        "settings.set_default:field_style",
        "cmd-defaults-field-style",
        "settings",
        &[],
        Dynamic("settings.set_default", |s| {
            let f = s.display.field.as_ref()?;
            s.mesh.as_ref()?.fields.get(&f.name)?;
            Some(json!({"kind": "field_style", "field": f.name}))
        }),
    ));
    v.push(cmd(
        "settings.reset_default",
        "cmd-defaults-reset",
        "settings",
        &[],
        Tool("settings.reset_default", json!({})),
    ));
    // Help: the manual in its panel, pages of the repository opened in
    // the browser, and About.
    // Print and PDF (the maintainer's card of 2026-11-25).
    v.push(cmd(
        "window.export_pdf",
        "cmd-export-pdf",
        "file",
        &[],
        Window(Some("export.pdf")),
    ));
    v.push(cmd(
        "window.print",
        "cmd-print",
        "file",
        &["Ctrl+P"],
        Window(None),
    ));
    v.push(cmd(
        "window.page_setup",
        "cmd-page-setup",
        "file",
        &[],
        Window(Some("settings.set_page")),
    ));
    v.push(cmd(
        "window.manual",
        "cmd-manual",
        "help",
        &["F1"],
        Window(None),
    ));
    v.push(cmd(
        "window.tricks",
        "cmd-tricks",
        "help",
        &[],
        Window(Some("settings.set_help")),
    ));
    for id in [
        "window.help_tools",
        "window.help_agents",
        "window.report_issue",
        "window.about",
    ] {
        let label = format!("cmd-{}", id.trim_start_matches("window.").replace('_', "-"));
        v.push(cmd(id, label, "help", &[], Window(None)));
    }
    v
}

/// A new streamline set seeded on `kind`, when the open mesh has a
/// vector field and room for another set.
fn new_stream(s: &Session, kind: &str) -> Option<Value> {
    let m = s.mesh.as_ref()?;
    let vector = m
        .fields
        .names()
        .iter()
        .any(|n| m.fields.get(n).is_some_and(|f| f.is_vector()));
    (vector
        && s.display.streams.len() < murmel_engine::stream::MAX_STREAMS
        && murmel_engine::Seed::default_for(kind, &m.mesh).is_some())
    .then(|| json!({"new": true, "seed": kind}))
}

/// Tools no command calls, and why: they answer questions whose answers
/// the window already shows, or need an input only a panel can give.
/// A command's input read from the session.
type InputOf = fn(&Session) -> Option<Value>;

/// Set what the current cutout cuts to `t`.
fn cutout_targets(s: &Session, t: &str) -> Option<Value> {
    let k = s.display.current_cutout()?;
    Some(json!({"cutout": k + 1, "targets": t}))
}

pub const NOT_IN_PALETTE: &[(&str, &str)] = &[
    (
        "settings.carry_over",
        "the question at the first start of another version",
    ),
    (
        "render.status",
        "the Render settings panel shows them; agents ask for it",
    ),
    (
        "porous.status",
        "the Porous structure window shows the structure; agents ask for it",
    ),
    ("block.check", "the Blocking panel's check list"),
    ("block.pick", "a click in the view while a blocking is open"),
    (
        "block.change",
        "the Blocking panel's counts and coordinates of 2D blocks, a drag of a corner, and a right click on a block (split, delete)",
    ),
    (
        "block.add_vertex",
        "a click of the Corners tool (Q), or the Blocking panel's typed corner",
    ),
    (
        "block.move_vertex",
        "a drag of the Move tool (V), or the Blocking panel's typed coordinates",
    ),
    (
        "block.hover",
        "the pointer over the view while a blocking is open",
    ),
    (
        "block.grow",
        "a drag of the Corners tool (Q) on a ring of four, or of the Section tool (X)",
    ),
    ("block.section", "a click of the Section tool (X)"),
    (
        "block.extrude",
        "a drag of the Extrude tool (E) from an outside face",
    ),
    ("chat.select", "the chat panel's list of chats picks one"),
    (
        "chat.answer",
        "the chat panel's question card answers (Enter, Esc)",
    ),
    ("chat.list", "the chat panel shows the chats"),
    ("chat.show", "the chat panel shows the chat"),
    ("chat.models", "the chat panel's model list"),
    (
        "chat.set_key",
        "the chat panel's key field (a key typed in the palette would show)",
    ),
    ("chat.forget_key", "the chat panel's key field"),
    (
        "chat.allow_read",
        "the chat panel's Add folder and Add file buttons (a path chosen in a dialog)",
    ),
    (
        "chat.set_project",
        "the chat panel's project row (a folder chosen in a dialog)",
    ),
    ("chat.forget_read", "the chat panel's Remove buttons"),
    (
        "settings.set_chat",
        "the chat panel chooses the assistant and the pictures switch",
    ),
    (
        "edge.list",
        "the Edges step lists the lines; agents read them with this tool",
    ),
    (
        "edge.preview",
        "the Edges step's angle slider draws its lines while it moves",
    ),
    (
        "edge.hover",
        "the pointer over a line in the Edges step outlines it",
    ),
    (
        "edge.select",
        "a click or a drag in the Edges step selects lines",
    ),
    ("edge.show", "the eyes of the Edges step's line classes"),
    (
        "step.status",
        "the Flow space step shows the STEP file's facts; agents read them with this tool",
    ),
    (
        "heal.check",
        "the Heal step shows its checks; agents read them with this tool",
    ),
    ("heal.go", "a click on an item of the Heal step frames it"),
    (
        "zone.list",
        "the Check step lists the problem zones; agents read them with this tool",
    ),
    (
        "zone.set",
        "the buttons of a zone in the Check step take its options",
    ),
    ("zone.go", "a click on a zone in the Check step frames it"),
    (
        "cutout.list",
        "the model tree's Geometry group shows the cutouts",
    ),
    (
        "datum.list",
        "the model tree's Results group shows the datum surfaces",
    ),
    (
        "geometry.list",
        "the model tree's Geometry group shows the geometries",
    ),
    (
        "display.opacity",
        "an opacity is a number: the slider in each result's context menu and in the geometry's look menu sets it",
    ),
    (
        "flow.status",
        "the Flow space step of Prepare for meshing shows it (window.prepare)",
    ),
    (
        "flow.find",
        "the Flow space step lists the other holes of the part",
    ),
    (
        "flow.at",
        "the Mark openings mode's hover draws the opening under the pointer",
    ),
    (
        "flow.edit",
        "needs an opening: its name, role and length in the Flow space step",
    ),
    (
        "flow.remove",
        "needs an opening: its Remove button in the Flow space step",
    ),
    (
        "flow.parts",
        "the part list of the Flow space step has a switch per part",
    ),
    (
        "flow.space",
        "needs a space: its name box and its switch in the Flow space step",
    ),
    (
        "flow.solid",
        "needs a kind or a material: the part list of the Flow space step",
    ),
    (
        "patch.at",
        "the pick mode's hover outlines the facet under the pointer",
    ),
    (
        "view.move6",
        "the SpaceMouse itself calls it, every frame the cap moves",
    ),
    (
        "spacemouse.status",
        "the SpaceMouse page of Settings shows it",
    ),
    ("patch.preview", "the pick mode's hover draws it"),
    (
        "patch.list",
        "the Patches step of Prepare for meshing shows it (window.prepare)",
    ),
    ("patch.rename", "needs a name: the patch panel's rename"),
    (
        "patch.set_role",
        "needs a role: the patch panel's role list and the name popup",
    ),
    (
        "patch.merge",
        "needs the patches: the patch panel's Merge selected into this",
    ),
    ("recent.list", "File ▸ Open recent shows it"),
    (
        "search.history",
        "the search shows it: arrow up brings the lines back, the choices come first",
    ),
    ("help.get", "the tips show it"),
    (
        "series.range",
        "the window reads it by itself while range mode steps colours a series",
    ),
    (
        "field.foehn_derive",
        "the Derived fields window runs foehn in the background, with Cancel",
    ),
    ("charts.data", "the chart panel draws it"),
    ("runs.data", "the Run monitor draws it"),
    (
        "runs.set",
        "the Run monitor's list of runs labels, hides and styles them",
    ),
    ("stats.at", "the statistics beside the chart show it"),
    (
        "slice.rotate",
        "the slice handle's tilt arcs call it, as for clip planes",
    ),
    (
        "system.info",
        "the status bar shows the GPU, the CLI the version",
    ),
    (
        "system.commands",
        "the catalogue is for scripts; the palette is the window's",
    ),
    (
        "diag.codes",
        "the status bar shows a diagnostic with its fix",
    ),
    ("mesh.info", "the Properties panel shows it"),
    (
        "region.list",
        "the model tree and the Properties panel show the regions",
    ),
    (
        "blocks.make",
        "a conversion for the command line and agents; the window offers it when a mesh too large for memory opens",
    ),
    (
        "field.list",
        "the colour-by menu and the legend show the fields",
    ),
    ("field.catalogue", "the Derived fields window shows it"),
    (
        "export.preset_save",
        "the Export image window keeps its look as a preset",
    ),
    (
        "export.preset_list",
        "the Export image window lists the presets",
    ),
    (
        "export.preset_delete",
        "the Export image window deletes a preset",
    ),
    (
        "settings.keep_formula",
        "the Derived fields window keeps a formula among yours",
    ),
    (
        "settings.forget_formula",
        "the Derived fields window forgets one of your formulas",
    ),
    ("views.list", "the model tree shows the saved views"),
    (
        "views.rename",
        "needs a new name: the model tree renames (double-click or the context menu)",
    ),
    (
        "views.delete",
        "needs a view: the model tree's context menu deletes one",
    ),
    ("view.get_camera", "the view note and the cube show it"),
    ("inspect.item", "the Properties panel shows it"),
    ("settings.get", "the Settings window shows it"),
    (
        "settings.set_memory",
        "needs a size: the Settings window sets the budget, or gives it back to half the memory",
    ),
    (
        "journal.group",
        "the window groups each mouse gesture and run of wheel steps itself",
    ),
    (
        "select.pick",
        "needs a screen point: a click in the viewport picks",
    ),
    (
        "inspect.at",
        "needs a screen point: the hover tooltip and the status bar ask",
    ),
    (
        "display.set_color",
        "needs a colour: the tree's context menu picks it",
    ),
    (
        "inspect.quality",
        "the quality legend shows the range and the histogram",
    ),
    (
        "measure.snap",
        "needs a screen point: the measure mode asks while the pointer moves",
    ),
    (
        "measure.list",
        "the model tree lists measurements and probes",
    ),
    (
        "measure.rename",
        "needs a new name: the model tree renames (double-click or the context menu)",
    ),
    (
        "probe.at",
        "needs a point: a probe placed with Shift + P shows the same rows",
    ),
    (
        "probe.export",
        "needs a file name: the Probe history window exports CSV",
    ),
];

/// The command table with your keys (`[keys]` in settings.toml) laid
/// over the built-in ones; ids that are no command are left out (they
/// are reported by [`key_problems`]).
/// Commands renamed since an earlier version: (old id, new id). Keys
/// set for the old id in `[keys]` still reach the command.
pub const RENAMED: &[(&str, &str)] = &[
    ("window.open_folder", "window.import_openfoam"),
    // The patch panel became the Patches step of Prepare for meshing
    // (2026-12-10); a key set for it opens the panel.
    ("window.patch_panel", "window.prepare"),
];

/// Built-in keys that commands got after shortcuts could be saved, for
/// a `[keys]` saved before `[keys_defaults]` recorded them.
pub const LATER_KEYS: &[(&str, &str)] =
    &[("view.standard:home", "R"), ("edge.set:relax", "Shift+K")];

/// Add to your saved keys the built-in keys their commands got since
/// they were saved (the maintainer's card of 2026-12-22): a saved list
/// replaces the built-in one, so a new key never arrived. `seen` is
/// `[keys_defaults]`; a key in it that your list lacks you took away. A
/// key another command has is left with it.
pub fn adopt_new_keys(map: &mut KeyMap, seen: &KeyMap) {
    let builtin = commands();
    let ids: Vec<String> = map.keys().cloned().collect();
    for id in ids {
        let now = RENAMED
            .iter()
            .find(|(old, _)| *old == id)
            .map_or(id.as_str(), |(_, new)| new);
        let Some(command) = builtin.iter().find(|c| c.id == now) else {
            continue;
        };
        for k in &command.keys {
            let new = match seen.get(&id) {
                Some(seen) => !seen.contains(k),
                None => LATER_KEYS.contains(&(command.id.as_str(), k.as_str())),
            };
            if new
                && holders(&with_keys(map), k, &command.id).is_empty()
                && let Some(keys) = map.get_mut(&id)
                && !keys.contains(k)
            {
                keys.push(k.clone());
            }
        }
    }
}

/// `[keys_defaults]` for `map`: the built-in keys of each of its
/// commands now.
pub fn built_in_keys(map: &KeyMap) -> KeyMap {
    commands()
        .into_iter()
        .filter(|c| map.contains_key(&c.id))
        .map(|c| (c.id, c.keys))
        .collect()
}

pub fn with_keys(map: &KeyMap) -> Vec<Command> {
    let mut all = commands();
    for c in &mut all {
        let old = RENAMED
            .iter()
            .find(|(_, new)| *new == c.id)
            .and_then(|(old, _)| map.get(*old));
        if let Some(k) = map.get(&c.id).or(old) {
            c.keys = k.clone();
        }
    }
    all
}

/// The commands other than `except` that `key` (canonical) runs now, in
/// `except`'s scope: the Blocking editor's own keys ([`EDITOR`]) clash
/// only with each other, so do the ride's ([`RIDING`]) and the others. An `except`
/// that is no command looks at every command.
pub fn holders<'a>(all: &'a [Command], key: &str, except: &str) -> Vec<&'a Command> {
    let scope = all.iter().find(|c| c.id == except).map(Command::scope);
    all.iter()
        .filter(|c| c.id != except && c.keys.iter().any(|k| k == key))
        .filter(|c| scope.is_none_or(|e| c.scope() == e))
        .collect()
}

/// Every key that runs more than one command, with their ids (a clash
/// only a hand-edited settings.toml can make; the window and
/// `settings.set_keys` refuse one).
pub fn clashes(all: &[Command]) -> Vec<(String, Vec<String>)> {
    // A key of the editor's or the ride's group and the same key elsewhere
    // is no clash: theirs wins while the panel is open or the ride on.
    let mut by: std::collections::BTreeMap<(Scope, &str), Vec<String>> = Default::default();
    for c in all {
        for k in &c.keys {
            by.entry((c.scope(), k.as_str()))
                .or_default()
                .push(c.id.clone());
        }
    }
    by.into_iter()
        .filter(|(_, ids)| ids.len() > 1)
        .map(|((_, k), ids)| (k.to_string(), ids))
        .collect()
}

/// What is wrong with a `[keys]` table, one line each, for the warning
/// at start: ids that are no command, keys that are not keys (or not in
/// their one form, or reserved), and keys that run two commands.
pub fn key_problems(map: &KeyMap) -> Vec<String> {
    let all = with_keys(map);
    let mut out = Vec::new();
    for (id, keys) in map {
        if !all.iter().any(|c| &c.id == id) {
            out.push(format!("settings.toml [keys]: {id} is no command"));
            continue;
        }
        for k in keys {
            match murmel_engine::keys::canonical(k) {
                Err(e) => out.push(format!("settings.toml [keys] {id}: {e}")),
                Ok(c) if c != *k => out.push(format!(
                    "settings.toml [keys] {id}: write {k:?} as {c:?}"
                )),
                Ok(c) if murmel_engine::keys::reserved(&c) => out.push(format!(
                    "settings.toml [keys] {id}: {c} moves the keyboard focus and cannot run a command"
                )),
                Ok(_) => {}
            }
        }
    }
    for (k, ids) in clashes(&all) {
        out.push(format!(
            "settings.toml [keys]: {k} runs {}; only the first acts",
            ids.join(" and ")
        ));
    }
    out
}

/// Normalise a key for comparison: modifiers in a fixed order.
pub fn normalise(key: &str) -> String {
    let mut parts: Vec<&str> = key.split('+').collect();
    let k = parts.pop().unwrap_or_default();
    let mut mods: Vec<&str> = parts;
    mods.sort_unstable();
    mods.push(k);
    mods.join("+")
}

/// The English text of a translation key without arguments, read from
/// the Fluent file (for `docs/keys.md` and the CLI; the window formats
/// with Fluent itself).
pub fn english(key: &str) -> String {
    const FTL: &str = include_str!("../../../assets/i18n/en/murmel.ftl");
    FTL.lines()
        .find_map(|l| {
            let (k, v) = l.split_once(" = ")?;
            (k.trim() == key).then(|| {
                v.trim()
                    .replace("{ $ctrl }", "Ctrl")
                    .replace("{ $alt }", "Alt")
            })
        })
        .unwrap_or_else(|| key.to_string())
}

/// `docs/keys.md`: the keyboard map, generated from the table.
pub fn keys_markdown() -> String {
    let label = english;
    let mut out = String::from(
        "# Keyboard map\n\nGenerated by `cargo run -p murmel-cli -- keys --markdown > docs/keys.md`\n\
         from `crates/murmel-tools/src/commands.rs`; a test fails when it is out of date.\n\
         On macOS `Ctrl` is the Command key (⌘ Cmd) and `Alt` the Option key (⌥ Option); the\n\
         window names them so. The views match the digit's place on the keyboard, so\n\
         Option + 7 works on layouts where it types a character. Every command is also in the command palette\n\
         (Ctrl + K), with the palette-only commands below the keyed ones. The Blocking editor's keys\n\
         (Blocking: …) act only while the Blocking panel shows a blocking, and there they win over the\n\
         same keys elsewhere (Ctrl + Z steps the blocking back, not the view).\n\n\
         | Keys | Command | Calls |\n|---|---|---|\n",
    );
    let all = commands();
    let (keyed, rest): (Vec<_>, Vec<_>) = all.iter().partition(|c| !c.keys.is_empty());
    for c in keyed.into_iter().chain(rest) {
        let keys = if c.keys.is_empty() {
            "palette".to_string()
        } else {
            c.keys
                .iter()
                .map(|k| format!("`{}`", k.replace('+', " + ")))
                .collect::<Vec<_>>()
                .join(", ")
        };
        let calls = match &c.run {
            Run::Tool(t, v) => format!("`{t}` `{v}`"),
            Run::Dynamic(t, _) => format!("`{t}` (input from the session)"),
            Run::Window(Some(t)) => format!("window, then `{t}`"),
            Run::Window(None) => "window".to_string(),
        };
        out.push_str(&format!("| {keys} | {} | {calls} |\n", label(&c.label_key)));
    }
    out
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use murmel_engine::Tokens;

    use super::*;

    fn root() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    /// Invariant (AGENTS.md: every command has a key or a palette entry):
    /// every tool is called by some command, or is listed in
    /// NOT_IN_PALETTE with the reason; command ids are unique; every
    /// command's label is translated.
    #[test]
    fn every_tool_is_reachable() {
        let all = commands();
        for t in crate::tools() {
            let called = all.iter().any(|c| c.tool() == Some(t.id));
            let exempt = NOT_IN_PALETTE.iter().any(|(id, _)| *id == t.id);
            assert!(
                called ^ exempt,
                "{}: called {called}, exempt {exempt}",
                t.id
            );
        }
        for (id, _) in NOT_IN_PALETTE {
            assert!(crate::find(id).is_some(), "{id} is no tool");
        }
        let mut ids: Vec<&str> = all.iter().map(|c| c.id.as_str()).collect();
        ids.sort_unstable();
        let n = ids.len();
        ids.dedup();
        assert_eq!(ids.len(), n, "duplicate command id");
        for c in &all {
            assert!(GROUPS.contains(&c.group), "{}: group {}", c.id, c.group);
            assert_ne!(
                english(&c.label_key),
                c.label_key,
                "{} untranslated",
                c.label_key
            );
        }
    }

    /// Invariant: no key runs two commands (modifiers in any order) in
    /// one scope (the Blocking editor's keys act only while its panel is
    /// open and win there), and the spec's keys are where it puts them.
    #[test]
    fn keys_are_unique() {
        let all = commands();
        let mut keys: Vec<String> = all
            .iter()
            .flat_map(|c| {
                c.keys
                    .iter()
                    .map(move |k| format!("{:?}|{}", c.scope(), normalise(k)))
            })
            .collect();
        keys.sort();
        let n = keys.len();
        keys.dedup();
        assert_eq!(keys.len(), n, "a key is bound twice");
        let key_of = |id: &str| all.iter().find(|c| c.id == id).map(|c| c.keys.clone());
        // The Blocking editor's own keys (the maintainer's card of
        // 2026-12-14, "Own keys while the editor is open").
        assert_eq!(key_of("block.tool:corners"), Some(vec!["Q".to_string()]));
        assert_eq!(key_of("block.tool:move"), Some(vec!["V".to_string()]));
        assert_eq!(key_of("block.undo"), Some(vec!["Ctrl+Z".to_string()]));
        assert_eq!(
            key_of("window.palette"),
            Some(vec!["S".to_string(), "Ctrl+K".to_string()])
        );
        // The SpaceMouse's side buttons: left Home, right Fit (the
        // maintainer's card of 2026-11-29).
        assert_eq!(
            key_of("view.fit"),
            Some(vec!["F".to_string(), "SpaceMouse2".to_string()])
        );
        assert_eq!(
            key_of("view.standard:home"),
            Some(vec![
                "Home".to_string(),
                "R".to_string(),
                "SpaceMouse1".to_string()
            ])
        );
        assert_eq!(key_of("view.projection:next"), Some(vec!["5".to_string()]));
        assert_eq!(
            key_of("view.standard:front"),
            Some(vec!["Alt+1".to_string()])
        );
        assert_eq!(
            key_of("view.standard:bottom"),
            Some(vec!["Ctrl+Alt+7".to_string()])
        );
        assert_eq!(
            key_of("display.render_mode:feature_edges"),
            Some(vec!["4".to_string()])
        );
    }

    /// Invariant: every built-in key is in the one form of
    /// `murmel_engine::keys::canonical` and is not reserved, so a key you
    /// type in the editor or settings.toml compares equal to the table's
    /// and the clash check sees it. Breaks if a key is added as
    /// `Shift+Ctrl+X` or with a name the editor cannot record.
    #[test]
    fn builtin_keys_are_canonical() {
        for c in commands() {
            for k in &c.keys {
                assert_eq!(
                    murmel_engine::keys::canonical(k).as_deref(),
                    Ok(k.as_str()),
                    "{}",
                    c.id
                );
                assert!(!murmel_engine::keys::reserved(k), "{}", c.id);
            }
        }
    }

    /// Invariant: every command with a fixed input runs on a session with
    /// the channel open (its FoehnCraft result, so the field commands
    /// apply), and the selection commands run once something is
    /// selected; so no key or palette entry fails with a bad input.
    #[test]
    fn every_command_runs() {
        let mut s = Session::new(Tokens::builtin().unwrap());
        s.config_dir =
            Some(std::env::temp_dir().join(format!("murmel-commands-{}", std::process::id())));
        let channel = root().join("test-fixtures/vtkhdf/channel_fields.vtkhdf");
        let open = |s: &mut Session| {
            assert!(crate::call("mesh.open", json!({"path": channel}), s).ok());
            assert!(crate::call("select.item", json!({"item": "patch:inlet"}), s).ok());
            // A cell and a zone too, for the region commands that take
            // the picked cells and the selected zone.
            let zone = format!("zone:{}", s.mesh.as_ref().unwrap().mesh.zones[0]);
            for item in ["cell:0".to_string(), zone] {
                let e = crate::call("select.item", json!({"item": item, "add": true}), s);
                assert!(e.ok(), "{item}: {:?}", e.diagnostics);
            }
            // A whole-number cell field, as KoflCraft's BlockId, for
            // colour by category and the exploded view.
            let e = crate::call(
                "field.calculate",
                json!({"name": "BlockId", "formula": "(x > 0.5) + 0 * pressure"}),
                s,
            );
            assert!(e.ok(), "{:?}", e.diagnostics);
            // A saved view, so the commands that step through them apply.
            assert!(crate::call("views.save", json!({}), s).ok());
            // Two clip planes, so removing the current one leaves one for
            // "remove all".
            for _ in 0..2 {
                assert!(crate::call("clip.set", json!({"new": true}), s).ok());
            }
            // Two slices and two iso-surfaces, for the same reason.
            for _ in 0..2 {
                assert!(crate::call("slice.set", json!({"new": true}), s).ok());
                assert!(crate::call("iso.set", json!({"new": true}), s).ok());
            }
            // A measurement (selected too) and a probe, so deleting the
            // selected ones and then all of them applies.
            let at = |n: u32| json!({ "node": n });
            let d = json!({"kind": "distance", "points": [at(0), at(1)]});
            assert!(crate::call("measure.add", d, s).ok());
            assert!(crate::call("probe.add", json!({"at": {"cell": 0}}), s).ok());
            // Spray parcels, for their commands.
            let parcels = std::env::temp_dir().join(format!(
                "murmel-commands-{}/parcels_000001.vtkhdf",
                std::process::id()
            ));
            std::fs::create_dir_all(parcels.parent().unwrap()).unwrap();
            let d = murmel_mesh::Field {
                name: "diameter".into(),
                unit: None,
                location: murmel_mesh::Location::Point,
                components: 1,
                values: vec![1e-4],
            };
            let at = s.mesh.as_ref().unwrap().mesh.bounds().center();
            murmel_mesh::parcels::write_parcels(
                &parcels,
                &[at],
                std::slice::from_ref(&d),
                0.1,
                1,
                "c",
            )
            .unwrap();
            let second = parcels.with_file_name("parcels_000002.vtkhdf");
            murmel_mesh::parcels::write_parcels(&second, &[at], &[d], 0.2, 2, "c").unwrap();
            // A time series of the two (the channel stays the mesh), for
            // the player's commands; it opens the first file's parcels.
            let dir = parcels.parent().unwrap();
            let e = crate::call("series.open", json!({"path": dir}), s);
            assert!(e.ok(), "{:?}", e.diagnostics);
            assert!(s.display.parcels.is_some());
            // SPH particles, for their commands.
            let sph = dir.join("particles_000001.vtkhdf");
            let made = murmel_mesh::particles::splash(500, 0.1);
            murmel_mesh::particles::write_particles(&sph, &made).unwrap();
            assert!(crate::call("particles.open", json!({"path": sph}), s).ok());
            // FoehnCraft's devices of a nozzle, for the device commands.
            let devices = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../test-fixtures/spray-device/devices.vtu");
            assert!(crate::call("devices.open", json!({"path": devices}), s).ok());
            // A run's tables, for the chart commands.
            let run = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../test-fixtures/spray-run");
            assert!(crate::call("charts.open", json!({"path": run}), s).ok());
            // Two surface values, so removing the current one leaves one
            // for removing all.
            while s.display.surfaces.len() < 2 {
                let e = crate::call("surface.set", json!({"new": true}), s);
                assert!(e.ok(), "{:?}", e.diagnostics);
            }
            // Two added geometries, so removing one leaves one for
            // removing all.
            let stl = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../test-fixtures/stl/cylinder.stl");
            while s.display.added.len() < 2 {
                let e = crate::call("geometry.add", json!({"path": stl}), s);
                assert!(e.ok(), "{:?}", e.diagnostics);
            }
            // A run in the Run monitor, for its commands.
            let run = root().join("test-fixtures/runs/cavity-transient");
            assert!(crate::call("runs.open", json!({"path": run}), s).ok());
            // A schlieren image of the pressure (the channel has no
            // density), hidden, for the schlieren commands.
            let e = crate::call(
                "schlieren.set",
                json!({"source": "pressure", "enabled": false}),
                s,
            );
            assert!(e.ok(), "{:?}", e.diagnostics);
            // The share of a liquid (the channel has none), for the
            // liquid's commands.
            let e = crate::call(
                "field.calculate",
                json!({"name": "volume_fraction", "formula": "0.5 + 0 * pressure"}),
                s,
            );
            assert!(e.ok(), "{:?}", e.diagnostics);
            assert!(crate::call("liquid.set", json!({"enabled": false}), s).ok());
            // A hidden gas, for its commands.
            let hidden = json!({"part": "glow", "field": "pressure", "enabled": false});
            assert!(crate::call("gas.set", hidden, s).ok());
            // A slice selected, so its settings can become the defaults.
            assert!(crate::call("select.item", json!({"item": "slice:1", "add": true}), s).ok());
            assert!(crate::call("select.item", json!({"item": "measure:1", "add": true}), s).ok());
        };
        open(&mut s);
        for c in commands() {
            if c.id == "mesh.close" || c.id.starts_with("display.visibility") {
                continue;
            }
            if c.id == "porous.grade:none" {
                // Something to take away.
                let twice = json!({"thickness": {"z": {"kind": "constant", "value": 2}}});
                assert!(crate::call("porous.grade", twice, &mut s).ok());
            }
            if c.id.starts_with("route.") {
                // A path to change.
                let e = crate::call("route.set", json!({"new": true}), &mut s);
                assert!(e.ok(), "{}: {:?}", c.id, e.diagnostics);
            }
            if c.id == "route.shape:free" {
                let e = crate::call("route.shape", json!({"shape": "circle"}), &mut s);
                assert!(e.ok(), "{}: {:?}", c.id, e.diagnostics);
            }
            if c.id.starts_with("ride.") {
                // A ride under way, standing at a stop.
                for (tool, input) in [
                    ("ride.set", json!({})),
                    ("ride.go", json!({"share": 0.5})),
                    ("ride.stop", json!({})),
                ] {
                    let e = crate::call(tool, input, &mut s);
                    assert!(e.ok(), "{}: {:?}", c.id, e.diagnostics);
                }
            }
            match c.input(&s) {
                Some((tool, input)) => {
                    // The channel has no statistics (statistics.vtkhdf)
                    // and no density: those quantities say which input
                    // they need; the tests statistics_quantities_from_a_file
                    // and schlieren_set_changes_hides_and_clears run them.
                    let statistics = input["quantity"]
                        .as_str()
                        .and_then(murmel_engine::derive::Quantity::parse)
                        .is_some_and(|q| {
                            use murmel_engine::derive::Group;
                            matches!(q.group(), Group::Statistics | Group::Density)
                        });
                    let e = crate::call(tool, input, &mut s);
                    if statistics && tool == "field.derive" {
                        assert_eq!(e.diagnostics[0].code, "FIELD005", "{}", c.id);
                        continue;
                    }
                    assert!(e.ok(), "{}: {:?}", c.id, e.diagnostics);
                }
                // Undo and redo apply only with a step to walk; the
                // journal tests run them. The patch, line, zone, heal,
                // solid, flow space and prepare commands need a surface model, the
                // block commands an open blocking; their tools' tests run
                // them.
                None => assert!(
                    matches!(c.run, Run::Window(_))
                        || c.id == "select.clear"
                        || c.id.starts_with("journal.")
                        || c.id.starts_with("patch.")
                        || c.id.starts_with("heal.")
                        || c.id.starts_with("solid.")
                        || c.id.starts_with("edge.")
                        || c.id.starts_with("zone.")
                        || c.id.starts_with("step.")
                        || c.id.starts_with("flow.")
                        || c.id.starts_with("prepare.")
                        || (c.id.starts_with("block.") && s.blocking.is_none()),
                    "{} has no input with a selection",
                    c.id
                ),
            }
            if s.display.selection.is_empty() {
                open(&mut s);
            }
        }
        for id in [
            "display.visibility:hide",
            "display.visibility:isolate",
            "display.visibility:show_all",
            "mesh.close",
        ] {
            open(&mut s);
            let c = commands().into_iter().find(|c| c.id == id).unwrap();
            let (tool, input) = c.input(&s).unwrap();
            assert!(crate::call(tool, input, &mut s).ok(), "{id}");
        }
        let clear = commands()
            .into_iter()
            .find(|c| c.id == "select.clear")
            .unwrap();
        assert!(clear.input(&s).is_none(), "nothing selected after close");
        let _ = std::fs::remove_dir_all(s.config_dir.unwrap());
    }

    /// Invariant: docs/keys.md is what `murmel keys --markdown` prints.
    #[test]
    fn keys_md_is_up_to_date() {
        let doc = std::fs::read_to_string(root().join("docs/keys.md")).unwrap_or_default();
        assert!(
            doc == keys_markdown(),
            "docs/keys.md is out of date; run `cargo run -p murmel-cli -- keys --markdown > docs/keys.md`"
        );
    }
}

#[cfg(test)]
mod help_tests {
    use super::*;

    /// Invariant: every command of the window has a help page, so every
    /// tip and menu item can show more and F1 can open the manual; and
    /// every page has its name and one-line tip in the Fluent file.
    /// Breaks when a command is added without a page (its tip would show
    /// only its name). The engine's test checks the pages themselves.
    #[test]
    fn every_command_has_a_help_page() {
        for c in commands() {
            assert!(
                murmel_engine::help::page_for(&c.id).is_some(),
                "{} has no help page (assets/help/en)",
                c.id
            );
        }
        for p in murmel_engine::help::pages() {
            for key in [p.title_key(), p.line_key()] {
                assert_ne!(english(&key), key, "{key} untranslated");
            }
        }
    }
}
