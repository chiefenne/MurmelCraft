//! The tools. Inputs are typed structs (unknown fields refused);
//! each tool has a JSON Schema of its input for the catalogue.

use std::path::PathBuf;

use murmel_engine::display::{SavedView, VIEW_NAME_MAX, all_items, view_name};
use murmel_engine::field::{
    self, Component, FieldChoice, FieldMode, FieldSet, FieldStyle, RangeMode,
};
use murmel_engine::inspect::{in_unit, probe_rows};
use murmel_engine::measure::{self, SNAP_RADIUS_PX};
use murmel_engine::navigation::{Binding, Navigation, OrbitPivot, OrbitStyle, PRESETS};
use murmel_engine::session_file::{SessionFile, absolute};
use murmel_engine::settings::{Agents, Settings, save_navigation, save_settings};
use murmel_engine::{
    Anchor, Clip, ClipMode, ColorBy, CubeSettings, Item, MeasureKind, Measurement, MeshColors,
    Metric, PickTarget, Placement, Probe, Projection, Quality, RenderMode, Rgb, ScreenAxis,
    Session, SnapKind, StandardView, Theme, Visibility,
};
use murmel_mesh::PatchRole;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::{Action, Diagnostic, Run, Tool};

pub(crate) fn parse<T: DeserializeOwned>(input: Value) -> Result<T, Diagnostic> {
    serde_json::from_value(input).map_err(|e| Diagnostic::new("TOOL002", e.to_string()))
}

fn mesh_err(e: murmel_mesh::MeshError) -> Diagnostic {
    Diagnostic::new(e.code, e.message)
}

pub(crate) fn object(props: Value, required: &[&str]) -> Value {
    json!({"type": "object", "properties": props, "required": required, "additionalProperties": false})
}

fn no_input() -> Value {
    object(json!({}), &[])
}

pub(crate) fn camera_json(s: &Session) -> Value {
    let c = &s.camera;
    json!({
        "target": c.target,
        "distance": c.distance,
        "yaw_deg": c.yaw_deg,
        "pitch_deg": c.pitch_deg,
        "roll_deg": c.roll_deg,
        "view": c.standard().map(|v| v.name()),
        "projection": c.projection,
        "orthographic": c.is_orthographic(),
        "fov_deg": c.fov_deg,
        "eye": c.eye().to_array(),
        "viewport": s.viewport,
    })
}

pub(crate) fn need_mesh(s: &Session) -> Result<(), Diagnostic> {
    if s.mesh.is_none() {
        return Err(Diagnostic::new("VIEW001", "no mesh is open"));
    }
    Ok(())
}

/// Something to look at: a mesh, or a porous structure, particles, an
/// added geometry or a spray file without one (fitting the view, clip
/// planes, cutouts and pictures work on it alone).
pub(crate) fn need_view(s: &Session) -> Result<(), Diagnostic> {
    if !s.has_scene() {
        return Err(Diagnostic::new(
            "VIEW001",
            "no mesh is open (nor a porous structure, particles or an added geometry)",
        ));
    }
    Ok(())
}

// ---- system -------------------------------------------------------------

fn system_info(_: Value, _: &mut Session) -> Run {
    Ok(json!({
        "format": "murmelcraft.info",
        "format_version": crate::FORMAT_VERSION,
        "version": env!("CARGO_PKG_VERSION"),
        "platform": format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH),
        "debug_assertions": cfg!(debug_assertions),
    }))
}

fn diag_codes(_: Value, _: &mut Session) -> Run {
    Ok(json!({
        "format": "murmelcraft.codes",
        "format_version": crate::FORMAT_VERSION,
        "codes": crate::diag::codes(),
    }))
}

// ---- mesh ---------------------------------------------------------------

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OpenInput {
    path: PathBuf,
    #[serde(default)]
    mode: murmel_engine::OpenMode,
    #[serde(default)]
    resolution: Option<crate::step::ResolutionIn>,
}

/// What an overview says of the volume it did not read.
fn overview_json(s: &Session, o: &murmel_mesh::vtkhdf::Overview) -> Value {
    use murmel_engine::memory::gib;
    let (on, off): (Vec<_>, Vec<_>) = o.fields.iter().partition(|f| f.on_surface);
    json!({
        "cells": o.cells,
        "blocks": o.blocks.len(),
        "needs_gib": gib(o.size.open_bytes()),
        "budget_gib": gib(s.budget_bytes()),
        "fields_on_boundary": on.iter().map(|f| &f.name).collect::<Vec<_>>(),
        "fields_not_shown": off.iter().map(|f| &f.name).collect::<Vec<_>>(),
        "note": "the volume cells are not read: the mesh is its boundary, and each cell field shows on it as the value of the cell behind each face; slices, iso-surfaces and arrows draw on a preview grid of the cell fields (preview), and the exact faces of the slices and iso-surfaces, cut through the blocks of the file before the tool returns, take its place (the arrows stay on the grid), until a box, sphere or slab region (region.set) reads the cells of the blocks it touches; open it with mode \"whole\" or raise the memory budget (settings.set_memory) to read all cells",
        "regions": crate::region::blocks_json(s),
        "preview": preview_json(s),
        "block_boxes": block_boxes_json(s),
    })
}

/// The boxes of the open overview's blocks: whether they show (the item
/// `blocks`, display.visibility) and how many the regions read.
fn block_boxes_json(s: &Session) -> Value {
    let Some(b) = s.display.block_boxes.as_deref() else {
        return Value::Null;
    };
    json!({
        "shown": s.display.show_blocks,
        "boxes": b.count(),
        "read": b.read.len(),
        "drawn": s.mesh.as_ref().map_or(0, |m| m.surface.block_boxes),
        "note": "show or hide them with display.visibility on the item \"blocks\"; the blocks the regions read take their own colour (field colour block_read), the others the item's colour (display.set_color on \"blocks\", field colour block)",
    })
}

/// The preview grid of the open overview: its shape and cells once read,
/// whether it is read now, and why it is not.
fn preview_json(s: &Session) -> Value {
    let Some(m) = &s.mesh else {
        return Value::Null;
    };
    let fields = match &m.blocks {
        Some(b) => &b.overview.1,
        None => &m.fields,
    };
    let problem = s.preview_problem.as_ref().map(|(_, e)| match e {
        Some(e) => json!(Diagnostic::new(e.code, e.message.clone())),
        None => json!("stopped"),
    });
    json!({
        "grid": fields.preview().map(|p| p.grid.shape),
        "cells": fields.preview().map(|p| p.mesh.cell_count()),
        "reading": s.preview_job.is_some(),
        "not_read": problem,
        "note": "read the first time a slice, an iso-surface or the arrows show on the overview: each grid cell has the values of the cell its centre lies in; fields made on the overview need a region's cells; streamlines are traced through the blocks of the file",
    })
}

fn mesh_summary(s: &Session) -> Value {
    let Some(m) = &s.mesh else {
        return Value::Null;
    };
    let source = m.source();
    let mut warnings = Vec::new();
    if let Some(e) = &m.evidence_problem {
        warnings.push(json!(Diagnostic::new(e.code, e.message.clone())));
    }
    // what the reader found wrong but showed: an STL surface's checks
    for e in &m.mesh.warnings {
        warnings.push(json!(Diagnostic::new(e.code, e.message.clone())));
    }
    json!({
        "path": m.path,
        "format": source.format.key(),
        "origin": source.origin.key(),
        "imported": source.imported(),
        "fields": m.fields.names(),
        "hash": m.hash.key(),
        "files": m.files.iter().map(|(n, d)| json!({"name": n, m.hash.key(): d})).collect::<Vec<_>>(),
        "summary": m.mesh.summary(),
        "metadata": m.mesh.metadata,
        "unit": m.unit().name(),
        "evidence": m.evidence,
        "validity": m.validity.key(),
        "digest": m.digest,
        "items": std::iter::once(Item::Mesh).chain(all_items(&m.mesh)).map(|i| i.id(&m.mesh)).collect::<Vec<_>>(),
        "surface": {"triangles": m.surface.triangles(), "edges": m.surface.edges()},
        "step": crate::step::facts(s),
        "overview": m.overview.as_deref().map(|o| overview_json(s, o)),
        "warnings": warnings,
    })
}

fn mesh_open(input: Value, s: &mut Session) -> Run {
    let i: OpenInput = parse(input)?;
    let fit = s.fit_for(i.mode);
    // Beyond the budget a mesh that is not blocked opens whole: say so,
    // and how to open it as an overview (card 4 of 2026-11-24).
    let offer = (i.mode == murmel_engine::OpenMode::Fit)
        .then(|| s.convert_offer(&i.path))
        .flatten();
    s.open_at(&i.path, fit, i.resolution.map(Into::into))
        .map_err(mesh_err)?;
    let mut out = mesh_summary(s);
    if let Some(o) = offer
        && let Some(w) = out["warnings"].as_array_mut()
    {
        w.push(json!(Diagnostic::new("BLOCK007", convert_note(&o))));
    }
    Ok(out)
}

/// What the warning on a mesh beyond the budget that is not blocked says.
pub(crate) fn convert_note(o: &murmel_engine::convert::Offer) -> String {
    use murmel_engine::memory::gib;
    let copy = if o.fresh {
        format!(
            "its blocked copy {} is up to date: open that",
            o.out.display()
        )
    } else {
        format!(
            "blocks.make converts it once to {} (about {} GB), which opens as an overview",
            o.out.display(),
            gib(o.disk)
        )
    };
    format!(
        "{} needs about {} GB to open whole, more than the memory budget of {} GB, and is not blocked, so it opened whole; {copy}",
        o.path.display(),
        gib(o.needs),
        gib(o.budget)
    )
}

fn mesh_close(_: Value, s: &mut Session) -> Run {
    let was = s.mesh.as_ref().map(|m| m.path.clone());
    s.close();
    Ok(json!({"closed": was}))
}

fn mesh_info(_: Value, s: &mut Session) -> Run {
    need_mesh(s)?;
    Ok(mesh_summary(s))
}

// ---- view ---------------------------------------------------------------

fn view_get(_: Value, s: &mut Session) -> Run {
    Ok(camera_json(s))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SetCamera {
    target: Option<[f64; 3]>,
    distance: Option<f64>,
    yaw_deg: Option<f64>,
    pitch_deg: Option<f64>,
    roll_deg: Option<f64>,
    projection: Option<Projection>,
    fov_deg: Option<f64>,
    viewport: Option<[f64; 2]>,
}

pub(crate) fn finite(v: f64, name: &str) -> Result<f64, Diagnostic> {
    if v.is_finite() {
        Ok(v)
    } else {
        Err(Diagnostic::new("TOOL002", format!("{name} must be finite")))
    }
}

pub(crate) fn view_set(input: Value, s: &mut Session) -> Run {
    let i: SetCamera = parse(input)?;
    // The schlieren image along the line of sight is made with parallel
    // light (the maintainer's card 7 of 2026-12-09).
    if i.projection.is_some_and(|p| p != Projection::Orthographic) && s.sight_shown() {
        return Err(Diagnostic::new(
            "SCHL004",
            "the schlieren image along the line of sight needs the orthographic view; turn its line of sight off (schlieren.set line_of_sight false) for a perspective view",
        ));
    }
    let c = &mut s.camera;
    if let Some(t) = i.target {
        for v in t {
            finite(v, "target")?;
        }
        c.target = t;
    }
    if let Some(d) = i.distance {
        if finite(d, "distance")? <= 0.0 {
            return Err(Diagnostic::new("TOOL002", "distance must be positive"));
        }
        c.distance = d;
    }
    if let Some(y) = i.yaw_deg {
        c.yaw_deg = finite(y, "yaw_deg")?;
        c.snapped = false;
    }
    if let Some(p) = i.pitch_deg {
        c.pitch_deg = finite(p, "pitch_deg")?.clamp(-90.0, 90.0);
        c.snapped = false;
    }
    if let Some(r) = i.roll_deg {
        c.roll_deg = finite(r, "roll_deg")?.rem_euclid(360.0);
        if c.roll_deg > 180.0 {
            c.roll_deg -= 360.0;
        }
    }
    if let Some(p) = i.projection {
        c.projection = p;
    }
    if let Some(f) = i.fov_deg {
        c.fov_deg = finite(f, "fov_deg")?.clamp(1.0, 120.0);
    }
    if let Some([w, h]) = i.viewport {
        if finite(w, "viewport")? < 1.0 || finite(h, "viewport")? < 1.0 {
            return Err(Diagnostic::new(
                "TOOL002",
                "viewport must be at least 1 x 1",
            ));
        }
        s.viewport = [w, h];
    }
    Ok(camera_json(s))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Orbit {
    #[serde(default)]
    yaw_deg: f64,
    #[serde(default)]
    pitch_deg: f64,
    /// Turn about this world point instead of the target.
    #[serde(default)]
    pivot: Option<[f64; 3]>,
    /// The axes to turn about; when left out, turntable if the mouse is
    /// set to it, else free.
    #[serde(default)]
    style: Option<OrbitStyle>,
    /// screen_at_press and nearest_axis: the axis of the turn, as the
    /// window took it from the screen at the start of a drag.
    #[serde(default)]
    axis: Option<[f64; 3]>,
    /// Free orbit: turn as for a view that is (true) or is not upside
    /// down; the window passes the state at the start of a drag.
    #[serde(default)]
    upside_down: Option<bool>,
}

fn view_orbit(input: Value, s: &mut Session) -> Run {
    let i: Orbit = parse(input)?;
    let (dyaw, dpitch) = (
        finite(i.yaw_deg, "yaw_deg")?,
        finite(i.pitch_deg, "pitch_deg")?,
    );
    // A turn by given angles (a script, an assistant, the arrow keys) is
    // about the up axis whatever the mouse's style: the styles that follow
    // the screen would lean the horizon, and a script's result would hang
    // on the settings. The window names the style of its drags.
    let style = i.style.unwrap_or(match s.navigation.orbit {
        OrbitStyle::Turntable => OrbitStyle::Turntable,
        _ => OrbitStyle::Free,
    });
    // The free orbit reverses the turn while upside down; a drag keeps
    // the direction it started with, even after it crosses a pole.
    let dyaw = match i.upside_down {
        Some(u) if style == OrbitStyle::Free && u != s.camera.upside_down() => -dyaw,
        _ => dyaw,
    };
    if let Some(a) = i.axis {
        for v in a {
            finite(v, "axis")?;
        }
        if a == [0.0; 3] {
            return Err(Diagnostic::new("TOOL002", "axis has no direction"));
        }
    }
    match i.pivot {
        Some(p) => {
            for v in p {
                finite(v, "pivot")?;
            }
            s.camera.orbit_about(style, i.axis, dyaw, dpitch, p);
        }
        None => s.camera.orbit_with(style, i.axis, dyaw, dpitch),
    }
    Ok(camera_json(s))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Pan {
    #[serde(default)]
    dx_px: f64,
    #[serde(default)]
    dy_px: f64,
}

fn view_pan(input: Value, s: &mut Session) -> Run {
    let i: Pan = parse(input)?;
    let h = s.viewport[1];
    s.camera
        .pan(finite(i.dx_px, "dx_px")?, finite(i.dy_px, "dy_px")?, h);
    Ok(camera_json(s))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Zoom {
    factor: f64,
    cursor_ndc: Option<[f64; 2]>,
}

fn view_zoom(input: Value, s: &mut Session) -> Run {
    let i: Zoom = parse(input)?;
    if finite(i.factor, "factor")? <= 0.0 {
        return Err(Diagnostic::new("TOOL002", "factor must be positive"));
    }
    let aspect = s.aspect();
    s.camera.zoom(i.factor, i.cursor_ndc, aspect);
    Ok(camera_json(s))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ZoomBox {
    from_ndc: [f64; 2],
    to_ndc: [f64; 2],
}

/// The rubber-band zoom: the box between two corners fills the view. In
/// perspective it zooms at the depth of the mesh in the box: the point
/// under the box centre, else under the first of four points halfway to
/// its corners that hits (at most five picks, each a walk of the
/// surface); without a hit, at the target's depth.
fn view_zoom_box(input: Value, s: &mut Session) -> Run {
    let i: ZoomBox = parse(input)?;
    for v in i.from_ndc.iter().chain(&i.to_ndc) {
        finite(*v, "from_ndc and to_ndc")?;
    }
    let (a, b) = (i.from_ndc, i.to_ndc);
    if (a[0] - b[0]).abs() < 1e-6 || (a[1] - b[1]).abs() < 1e-6 {
        return Err(Diagnostic::new(
            "TOOL002",
            "the box has no area: from_ndc and to_ndc must differ in x and in y",
        ));
    }
    let aspect = s.aspect();
    let c = [0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1])];
    let (hw, hh) = (0.25 * (b[0] - a[0]), 0.25 * (b[1] - a[1]));
    let probes = [
        c,
        [c[0] - hw, c[1] - hh],
        [c[0] + hw, c[1] - hh],
        [c[0] - hw, c[1] + hh],
        [c[0] + hw, c[1] + hh],
    ];
    let surface = s.surface().and_then(|f| {
        probes
            .iter()
            .find_map(|&p| murmel_engine::pick::pick(f, &s.camera, p, aspect))
            .map(|h| h.point)
    });
    let factor = s.camera.zoom_box(a, b, aspect, surface);
    let mut out = camera_json(s);
    out["factor"] = json!(factor);
    out["surface_point"] = json!(surface);
    Ok(out)
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Fit {
    item: Option<String>,
}

fn view_fit(input: Value, s: &mut Session) -> Run {
    let i: Fit = parse(input)?;
    need_view(s)?;
    match i.item {
        Some(id) => {
            let item = item(s, &id)?;
            if !s.fit_item(item) {
                s.fit();
            }
        }
        None => {
            s.fit();
        }
    }
    Ok(camera_json(s))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Standard {
    view: StandardView,
}

fn view_standard(input: Value, s: &mut Session) -> Run {
    let i: Standard = parse(input)?;
    s.camera.set_standard(i.view);
    if i.view == StandardView::Home || s.has_scene() {
        s.fit();
    }
    Ok(camera_json(s))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rotate {
    axis: ScreenAxis,
    deg: f64,
}

fn view_rotate(input: Value, s: &mut Session) -> Run {
    let i: Rotate = parse(input)?;
    s.camera.rotate(i.axis, finite(i.deg, "deg")?);
    Ok(camera_json(s))
}

// ---- saved views --------------------------------------------------------

fn views_json(s: &Session) -> Value {
    json!(
        s.display
            .views
            .iter()
            .map(|v| v.name.as_str())
            .collect::<Vec<_>>()
    )
}

fn view_index(s: &Session, name: &str) -> Result<usize, Diagnostic> {
    s.display
        .views
        .iter()
        .position(|v| v.name == name.trim())
        .ok_or_else(|| Diagnostic::new("VIEW003", format!("no saved view is called {name:?}")))
}

fn new_view_name(name: &str) -> Result<String, Diagnostic> {
    view_name(name).ok_or_else(|| {
        Diagnostic::new(
            "VIEW004",
            format!("{name:?} is empty, longer than {VIEW_NAME_MAX} characters or holds control characters"),
        )
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ViewSave {
    /// Left out: the first free "View N".
    name: Option<String>,
}

fn views_save(input: Value, s: &mut Session) -> Run {
    let i: ViewSave = parse(input)?;
    let name = match i.name {
        Some(n) => new_view_name(&n)?,
        None => s.display.next_view_name("View"),
    };
    let camera = s.camera.clone();
    let updated = match s.display.views.iter_mut().find(|v| v.name == name) {
        Some(v) => {
            v.camera = camera;
            true
        }
        None => {
            s.display.views.push(SavedView {
                name: name.clone(),
                camera,
            });
            false
        }
    };
    Ok(json!({"name": name, "updated": updated, "views": views_json(s)}))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ViewName {
    name: String,
}

fn views_go(input: Value, s: &mut Session) -> Run {
    let i: ViewName = parse(input)?;
    let k = view_index(s, &i.name)?;
    s.camera = s.display.views[k].camera.clone();
    Ok(json!({"name": s.display.views[k].name, "camera": camera_json(s)}))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ViewRename {
    name: String,
    to: String,
}

fn views_rename(input: Value, s: &mut Session) -> Run {
    let i: ViewRename = parse(input)?;
    let k = view_index(s, &i.name)?;
    let to = new_view_name(&i.to)?;
    if s.display
        .views
        .iter()
        .enumerate()
        .any(|(j, v)| j != k && v.name == to)
    {
        return Err(Diagnostic::new(
            "VIEW004",
            format!("another saved view is called {to:?}"),
        ));
    }
    s.display.views[k].name = to.clone();
    Ok(json!({"name": to, "views": views_json(s)}))
}

fn views_delete(input: Value, s: &mut Session) -> Run {
    let i: ViewName = parse(input)?;
    let k = view_index(s, &i.name)?;
    let gone = s.display.views.remove(k);
    Ok(json!({"deleted": gone.name, "views": views_json(s)}))
}

fn views_list(_: Value, s: &mut Session) -> Run {
    let views: Vec<Value> = s
        .display
        .views
        .iter()
        .map(|v| {
            let c = &v.camera;
            json!({
                "name": v.name,
                "target": c.target,
                "distance": c.distance,
                "yaw_deg": c.yaw_deg,
                "pitch_deg": c.pitch_deg,
                "roll_deg": c.roll_deg,
                "projection": c.projection,
                "view": c.standard().map(|v| v.name()),
            })
        })
        .collect();
    Ok(json!({"views": views}))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Screenshot {
    path: PathBuf,
    #[serde(default = "default_w")]
    width: u32,
    #[serde(default = "default_h")]
    height: u32,
    /// Open this mesh first (one-shot use from the command line).
    mesh: Option<PathBuf>,
    /// Go to this standard view (and fit) first.
    view: Option<StandardView>,
    theme: Option<Theme>,
}

fn default_w() -> u32 {
    1280
}
fn default_h() -> u32 {
    800
}

fn view_screenshot(input: Value, s: &mut Session) -> Run {
    let i: Screenshot = parse(input)?;
    if let Some(m) = &i.mesh {
        s.open(m).map_err(mesh_err)?;
    }
    need_view(s)?;
    crate::series::ensure_steps_range(s)?;
    s.viewport = [i.width as f64, i.height as f64];
    if let Some(v) = i.view {
        s.camera.set_standard(v);
        s.fit();
    } else if i.mesh.is_some() {
        s.fit();
    }
    let keep = s.theme;
    if let Some(t) = i.theme {
        s.theme = t;
    }
    let shot = murmel_render::render_session(s, i.width, i.height);
    s.theme = keep;
    let shot = shot.map_err(|e| Diagnostic::new(e.code, e.message))?;
    murmel_render::write_png(&i.path, shot.width, shot.height, &shot.rgba)
        .map_err(|e| Diagnostic::new(e.code, e.message))?;
    Ok(json!({
        "files": [i.path],
        "width": shot.width,
        "height": shot.height,
        "adapter": shot.adapter,
        "camera": camera_json(s),
    }))
}

// ---- display, selection and properties ----------------------------------

pub(crate) fn item(s: &Session, id: &str) -> Result<Item, Diagnostic> {
    let found = Item::parse(id, s.mesh_or_empty());
    // Without a mesh only what stands alone has an id: clip planes,
    // cutouts, added geometries and the spray's files.
    if s.mesh.is_none() && found.is_none_or(|i| i == Item::Mesh || !s.display.has(i)) {
        return Err(Diagnostic::new("VIEW001", "no mesh is open"));
    }
    found
        .filter(|&i| s.display.has(i))
        .ok_or_else(|| Diagnostic::new("VIEW002", format!("no item {id} in the open mesh")))
}

pub(crate) fn display_json(s: &Session) -> Value {
    let d = &s.display;
    let mesh = s.mesh_or_empty();
    let colors: serde_json::Map<String, Value> = d
        .colors
        .iter()
        .map(|(i, c)| (i.id(mesh), json!(c.hex())))
        .collect();
    let (cells, faces) = d.visible_counts(mesh);
    let patch_colors: serde_json::Map<String, Value> = (0..mesh.patches.len() as u32)
        .map(|p| {
            (
                Item::Patch(p).id(mesh),
                json!(d.patch_color(&s.tokens, p).hex()),
            )
        })
        .collect();
    json!({
        "color_by": d.color_by,
        "patch_colors": patch_colors,
        "color_off": d.color_off.iter().map(|i| i.id(mesh)).collect::<Vec<_>>(),
        "render_mode": d.render_mode,
        "category": d.category,
        "explode": d.explode,
        "clip": clip_json(s),
        "clips": (0..d.clips.len()).map(|k| plane_json(s, k)).collect::<Vec<_>>(),
        "hidden": d.hidden.iter().map(|i| i.id(mesh)).collect::<Vec<_>>(),
        "selection": d.selection.iter().map(|i| i.id(mesh)).collect::<Vec<_>>(),
        "isolated": d.isolated.iter().map(|i| i.id(mesh)).collect::<Vec<_>>(),
        "pick": d.pick,
        "visible_cells": cells,
        "visible_faces": faces,
        "colors": colors,
        "quality": quality_json(s),
        "field": field_shown_json(s),
        "slices": (0..d.slices.len()).map(|k| crate::extract::slice_json(s, k)).collect::<Vec<_>>(),
        "isos": (0..d.isos.len()).map(|k| crate::extract::iso_json(s, k)).collect::<Vec<_>>(),
        "mesh_look": d.mesh_look,
        "geometry": {
            "shown": d.geometry.shown,
            "look": d.geometry.look_now(d.extracts_shown(), d.mesh_look),
            "opacity": d.geometry.opacity,
        },
        "mesh_surface": crate::geometry::surface_json(s),
        "sides": crate::sides::sides_json(s),
        "opacity": d.opacity.iter().map(|(i, a)| (i.id(mesh), json!(a))).collect::<serde_json::Map<String, Value>>(),
        "arrows": crate::extract::arrows_json(s),
        "regions": crate::region::regions_json(s),
        "streams": (0..d.streams.len()).map(|k| crate::stream::stream_json(s, k)).collect::<Vec<_>>(),
        "ride": d.ride,
        "routes": d.routes,
        "liquid": crate::liquid::liquid_json(s),
        "gas": crate::gas::gas_json(s),
        "surfaces": (0..d.surfaces.len()).map(|k| crate::surface_values::surface_json(s, k)).collect::<Vec<_>>(),
    })
}

/// The metric, its range over the cells (in colour mode quality) and the
/// threshold.
fn quality_json(s: &Session) -> Value {
    let d = &s.display;
    json!({
        "metric": d.metric,
        "range": d.quality_range().map(|(a, b)| [a, b]),
        "threshold": d.threshold,
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ColorByInput {
    by: ColorBy,
    /// The metric of colour mode quality; left out keeps the current one.
    #[serde(default)]
    metric: Option<Metric>,
    /// The field of colour mode field; left out keeps the current one
    /// (the first field of the file when none was chosen).
    #[serde(default)]
    field: Option<String>,
    /// The scalar of a vector field; left out keeps the current one.
    #[serde(default)]
    component: Option<Component>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RenderModeInput {
    mode: RenderMode,
}

fn display_render_mode(input: Value, s: &mut Session) -> Run {
    let i: RenderModeInput = parse(input)?;
    s.display.render_mode = i.mode;
    s.redraw();
    Ok(display_json(s))
}

fn display_color_by(input: Value, s: &mut Session) -> Run {
    let i: ColorByInput = parse(input)?;
    if i.by == ColorBy::Field {
        let choice = field_choice(s, i.field.as_deref(), i.component)?;
        crate::defaults::adopt_style(s, &choice.name);
        s.display.field = Some(choice);
    } else if i.by == ColorBy::Category {
        if i.component.is_some() {
            return Err(Diagnostic::new("TOOL002", "component goes with by: field"));
        }
        let name = category_field(s, i.field.as_deref())?;
        s.display.category = Some(name);
    } else if i.field.is_some() || i.component.is_some() {
        return Err(Diagnostic::new(
            "TOOL002",
            "field goes with by: field or category, component with by: field",
        ));
    }
    s.display.color_by = i.by;
    if let Some(m) = i.metric {
        if m != s.display.metric {
            // A threshold is a value of one metric; it means nothing in
            // another.
            s.display.threshold = None;
        }
        s.display.metric = m;
    }
    s.redraw();
    Ok(display_json(s))
}

/// The cell field of colour mode category or of an exploded view:
/// `name`, else the one chosen before, else `BlockId`, else the first
/// scalar cell field whose values are all whole numbers.
fn category_field(s: &Session, name: Option<&str>) -> Result<String, Diagnostic> {
    let set = need_fields(s)?;
    let Some(m) = &s.mesh else {
        return Err(Diagnostic::new("VIEW001", "no mesh is open"));
    };
    let whole = |n: &str| {
        set.at(n, murmel_mesh::Location::Cell).is_some_and(|f| {
            f.components == 1
                && murmel_engine::field::FieldSet::fits(f, &m.mesh)
                && f.values
                    .iter()
                    .all(|v| v.is_finite() && *v >= 0.0 && v.fract() == 0.0)
        })
    };
    let found = match name {
        Some(n) => Some(n.to_string()),
        None => s
            .display
            .category
            .clone()
            .filter(|n| whole(n))
            .or_else(|| whole("BlockId").then(|| "BlockId".to_string()))
            .or_else(|| {
                set.names()
                    .into_iter()
                    .find(|n| whole(n))
                    .map(str::to_string)
            }),
    };
    match found {
        Some(n) if whole(&n) => Ok(n),
        Some(n) => Err(Diagnostic::new(
            "FIELD002",
            format!("{n} is not a cell field of whole numbers 0 or above (such as BlockId)"),
        )),
        None => Err(Diagnostic::new(
            "FIELD002",
            "the open mesh has no cell field of whole numbers (such as BlockId)",
        )),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ExplodeInput {
    /// How far each part moves, times the way from the centre of all
    /// cells to its own; 0 draws the cells in place again.
    factor: f64,
    /// The cell field whose values give the parts; left out: the one
    /// chosen before, else the cell zones.
    #[serde(default)]
    field: Option<String>,
    /// Group by the cell zones even when a field was chosen before.
    #[serde(default)]
    by_zone: bool,
}

/// The largest explode factor.
const EXPLODE_MAX: f64 = 4.0;

fn display_explode(input: Value, s: &mut Session) -> Run {
    let i: ExplodeInput = parse(input)?;
    need_mesh(s)?;
    if !i.factor.is_finite() || !(0.0..=EXPLODE_MAX).contains(&i.factor) {
        return Err(Diagnostic::new(
            "TOOL002",
            format!("factor must be between 0 and {EXPLODE_MAX}"),
        ));
    }
    if i.by_zone && i.field.is_some() {
        return Err(Diagnostic::new(
            "TOOL002",
            "give field or by_zone, not both",
        ));
    }
    if i.factor == 0.0 {
        s.display.explode = None;
    } else {
        let field = if i.by_zone {
            None
        } else {
            match i.field.as_deref() {
                Some(n) => Some(category_field(s, Some(n))?),
                None => s
                    .display
                    .explode
                    .as_ref()
                    .and_then(|e| e.field.clone())
                    .or_else(|| category_field(s, None).ok()),
            }
        };
        s.display.explode = Some(murmel_engine::display::Explode {
            factor: i.factor,
            field,
        });
    }
    s.redraw();
    Ok(display_json(s))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ThresholdInput {
    /// Hide cells whose metric is below this value; null shows them again.
    value: Option<f64>,
    #[serde(default)]
    metric: Option<Metric>,
}

fn display_threshold(input: Value, s: &mut Session) -> Run {
    let i: ThresholdInput = parse(input)?;
    need_mesh(s)?;
    if let Some(v) = i.value
        && !v.is_finite()
    {
        return Err(Diagnostic::new("TOOL002", "value must be a finite number"));
    }
    s.display.color_by = ColorBy::Quality;
    if let Some(m) = i.metric {
        s.display.metric = m;
    }
    s.display.threshold = i.value;
    s.redraw();
    Ok(display_json(s))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct QualityInput {
    #[serde(default)]
    metric: Option<Metric>,
    #[serde(default = "default_bins")]
    bins: usize,
    /// Also count the cells at or above this value.
    #[serde(default)]
    above: Option<f64>,
}

fn default_bins() -> usize {
    20
}

fn inspect_quality(input: Value, s: &mut Session) -> Run {
    let i: QualityInput = parse(input)?;
    if !(1..=200).contains(&i.bins) {
        return Err(Diagnostic::new("TOOL002", "bins must be between 1 and 200"));
    }
    let Some(m) = &s.mesh else {
        return Err(Diagnostic::new("VIEW001", "no mesh is open"));
    };
    if s.display.quality.is_none() {
        s.display.quality = Some(std::sync::Arc::new(Quality::compute(&m.mesh)));
    }
    let Some(q) = &s.display.quality else {
        return Err(Diagnostic::new("VIEW001", "no mesh is open"));
    };
    let metric = i.metric.unwrap_or(s.display.metric);
    let stats = q.stats(metric, i.bins);
    let above = i
        .above
        .map(|a| q.values(metric).iter().filter(|&&x| x as f64 >= a).count());
    Ok(json!({
        "metric": metric,
        "unit": metric.unit(),
        "cells": stats.cells,
        "min": stats.min,
        "max": stats.max,
        "mean": stats.mean,
        "histogram": stats.histogram,
        "above": i.above.map(|a| json!({"value": a, "cells": above})),
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SetColorInput {
    item: String,
    /// `#RRGGBB`; null (or left out) goes back to the colour mode's own.
    #[serde(default)]
    color: Option<Rgb>,
}

fn display_set_color(input: Value, s: &mut Session) -> Run {
    let i: SetColorInput = parse(input)?;
    let it = item(s, &i.item)?;
    if matches!(it, Item::Clip(_)) {
        return Err(Diagnostic::new(
            "VIEW002",
            "a clip plane has no colour; it cuts the mesh",
        ));
    }
    if matches!(it, Item::Slice(_)) {
        return Err(Diagnostic::new(
            "VIEW002",
            "a slice takes the colours of the cells it cuts",
        ));
    }
    if matches!(it, Item::Measure(_) | Item::Probe(_)) {
        return Err(Diagnostic::new(
            "VIEW002",
            "measurements and probes take the measure colour of the theme",
        ));
    }
    match i.color {
        Some(c) => s.display.colors.insert(it, c),
        None => s.display.colors.remove(&it),
    };
    // A patch's colour is remembered by its name, for the next mesh with
    // a patch of that name (the one it shows once a colour is reset).
    if let Item::Patch(p) = it {
        s.remember_patch_colors(Some(&[p]));
    }
    s.redraw();
    Ok(display_json(s))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OpacityInput {
    item: String,
    opacity: f32,
}

fn display_opacity(input: Value, s: &mut Session) -> Run {
    let i: OpacityInput = parse(input)?;
    let it = item(s, &i.item)?;
    match it {
        Item::Mesh => s.display.geometry.opacity = murmel_engine::geometry::opacity(i.opacity),
        Item::MeshSurface => {
            s.display.mesh_surface.opacity = murmel_engine::geometry::opacity(i.opacity);
        }
        Item::Slice(_)
        | Item::Iso(_)
        | Item::Arrows
        | Item::Stream(_)
        | Item::Surface(_)
        | Item::Datum(_)
        | Item::Liquid
        | Item::Parcels
        | Item::Devices => s.display.set_opacity(it, i.opacity),
        Item::Geometry(k) => {
            if let Some(g) = s.display.added.get_mut(k as usize) {
                g.opacity = murmel_engine::geometry::opacity(i.opacity);
            }
        }
        _ => {
            return Err(Diagnostic::new(
                "VIEW002",
                "only results (slices, iso-surfaces, arrows, streamlines, surface values, datum surfaces, the liquid, parcels, devices) and the geometries take an opacity",
            ));
        }
    }
    s.redraw();
    Ok(display_json(s))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ColorSwitchInput {
    #[serde(default)]
    items: Vec<String>,
    #[serde(default)]
    role: Option<String>,
    #[serde(default)]
    all: bool,
    /// Left out: each patch named switches to the other state.
    #[serde(default)]
    on: Option<bool>,
}

fn display_color_switch(input: Value, s: &mut Session) -> Run {
    let i: ColorSwitchInput = parse(input)?;
    need_mesh(s)?;
    let ways =
        usize::from(!i.items.is_empty()) + usize::from(i.role.is_some()) + usize::from(i.all);
    if ways != 1 {
        return Err(Diagnostic::new(
            "TOOL002",
            "name the patches one way: items, role or all",
        ));
    }
    let Some(m) = &s.mesh else {
        return Err(Diagnostic::new("VIEW001", "no mesh is open"));
    };
    let patches: Vec<Item> = if i.all {
        (0..m.mesh.patches.len() as u32).map(Item::Patch).collect()
    } else if let Some(r) = &i.role {
        let Some(role) = PatchRole::ALL.into_iter().find(|x| x.name() == r) else {
            return Err(Diagnostic::new(
                "TOOL002",
                format!(
                    "role {r} is none of {}",
                    PatchRole::ALL.map(|x| x.name()).join(", ")
                ),
            ));
        };
        (0..m.mesh.patches.len() as u32)
            .filter(|&p| m.mesh.patches[p as usize].role == role)
            .map(Item::Patch)
            .collect()
    } else {
        let mut out = Vec::new();
        for id in &i.items {
            match item(s, id)? {
                p @ Item::Patch(_) => out.push(p),
                _ => {
                    return Err(Diagnostic::new(
                        "VIEW002",
                        format!("{id} is not a patch; only patch colours switch off"),
                    ));
                }
            }
        }
        out
    };
    let d = &mut s.display;
    for p in &patches {
        let on = i.on.unwrap_or_else(|| d.color_off.contains(p));
        if on {
            d.color_off.remove(p);
        } else {
            d.color_off.insert(*p);
        }
    }
    s.redraw();
    let mut out = display_json(s);
    out["switched"] = json!(patches.len());
    Ok(out)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VisibilityInput {
    action: Visibility,
    #[serde(default)]
    items: Vec<String>,
}

fn display_visibility(input: Value, s: &mut Session) -> Run {
    let i: VisibilityInput = parse(input)?;
    let items = i
        .items
        .iter()
        .map(|id| item(s, id))
        .collect::<Result<Vec<_>, _>>()?;
    if items.is_empty() && i.action != Visibility::ShowAll {
        return Err(Diagnostic::new(
            "TOOL002",
            "items is empty; name at least one item, or use show_all",
        ));
    }
    let mesh = s.mesh.as_ref().map(|m| m.mesh.clone()).unwrap_or_default();
    s.display.set_visibility(i.action, &items, &mesh);
    s.redraw();
    Ok(display_json(s))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SelectInput {
    item: String,
    /// Add to the selection (Shift); an item already selected leaves it.
    #[serde(default)]
    add: bool,
}

fn select_item(input: Value, s: &mut Session) -> Run {
    let i: SelectInput = parse(input)?;
    let it = item(s, &i.item)?;
    s.display.select(it, i.add);
    s.redraw();
    Ok(display_json(s))
}

fn select_clear(_: Value, s: &mut Session) -> Run {
    s.display.selection.clear();
    s.redraw();
    Ok(display_json(s))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AtInput {
    ndc: [f64; 2],
    /// Look past what is drawn see-through to the first opaque thing.
    #[serde(default)]
    opaque: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PickInput {
    ndc: [f64; 2],
    #[serde(default)]
    add: bool,
    target: Option<PickTarget>,
}

/// What lies under `ndc`, as JSON: the cell, its type and zone, the face,
/// its patch and role, the point.
fn hit_json(
    s: &Session,
    ndc: [f64; 2],
    opaque: bool,
) -> Result<Option<(murmel_engine::pick::Hit, Value)>, Diagnostic> {
    for v in ndc {
        finite(v, "ndc")?;
    }
    need_view(s)?;
    // Porous structures and particles are drawn on the GPU alone: a ray
    // passes them.
    let Some(surface) = s.surface() else {
        return Ok(None);
    };
    let hit = if opaque {
        murmel_engine::pick::pick_opaque(surface, &s.display, &s.camera, ndc, s.aspect())
    } else {
        murmel_engine::pick::pick(surface, &s.camera, ndc, s.aspect())
    };
    let Some(hit) = hit else {
        return Ok(None);
    };
    let mesh = s.mesh_or_empty();
    let none = murmel_mesh::NO_CELL;
    let cell = (hit.cell != none).then_some(hit.cell as usize);
    let face = (hit.face != none).then_some(hit.face as usize);
    let patch = face
        .and_then(|u| mesh.face_boundary.get(u).copied())
        .filter(|&b| b != none)
        .and_then(|b| mesh.boundary_patch.get(b as usize))
        .and_then(|&p| mesh.patches.get(p as usize));
    let geometry = surface.geometry_at(hit.triangle).map(|i| i.id(mesh));
    let v = json!({
        "point": hit.point,
        "geometry": geometry,
        "cell": cell.map(|c| format!("cell:{c}")),
        "kind": cell.and_then(|c| mesh.cell_kind.get(c)).map(|k| k.name()),
        "zone": cell.and_then(|c| mesh.cell_zone.get(c)).and_then(|&z| mesh.zones.get(z as usize)),
        "face": face.map(|u| format!("face:{u}")),
        "patch": patch.map(|p| p.name.clone()),
        "role": patch.map(|p| p.role.name()),
        "section": face.is_none(),
    });
    Ok(Some((hit, v)))
}

fn inspect_at(input: Value, s: &mut Session) -> Run {
    let i: AtInput = parse(input)?;
    let hit = hit_json(s, i.ndc, i.opaque)?;
    Ok(json!({"hit": hit.map(|h| h.1)}))
}

fn select_pick(input: Value, s: &mut Session) -> Run {
    let i: PickInput = parse(input)?;
    let target = i.target.unwrap_or(s.display.pick);
    let hit = hit_json(s, i.ndc, false)?;
    let none = murmel_mesh::NO_CELL;
    let picked = hit.as_ref().and_then(|(h, _)| match target {
        PickTarget::Cell if h.cell != none => Some(Item::Cell(h.cell)),
        // A section belongs to its cell: a face pick there takes the cell.
        PickTarget::Face if h.face != none => Some(Item::Face(h.face)),
        _ if h.cell != none => Some(Item::Cell(h.cell)),
        // A surface without cells: the face.
        _ if h.face != none => Some(Item::Face(h.face)),
        // An added geometry: itself.
        _ => s.surface().and_then(|f| f.geometry_at(h.triangle)),
    });
    match picked {
        Some(it) => s.display.select(it, i.add),
        // A click on empty space clears, as in CAD tools; Shift keeps.
        None if !i.add => s.display.selection.clear(),
        None => {}
    }
    s.redraw();
    let mut out = display_json(s);
    out["hit"] = hit.map_or(Value::Null, |h| h.1);
    out["picked"] = json!(picked.map(|it| it.id(s.mesh_or_empty())));
    Ok(out)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FilterInput {
    target: PickTarget,
}

fn select_filter(input: Value, s: &mut Session) -> Run {
    let i: FilterInput = parse(input)?;
    s.display.pick = i.target;
    Ok(display_json(s))
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct InspectInput {
    item: Option<String>,
}

fn inspect_item(input: Value, s: &mut Session) -> Run {
    let i: InspectInput = parse(input)?;
    need_mesh(s)?;
    let it = match &i.item {
        Some(id) => item(s, id)?,
        None => s.display.current().unwrap_or(Item::Mesh),
    };
    let Some(m) = &s.mesh else {
        return Err(Diagnostic::new("VIEW001", "no mesh is open"));
    };
    Ok(json!({
        "item": it.id(&m.mesh),
        "rows": murmel_engine::inspect::rows(m, &s.display, it),
        "fields": murmel_engine::inspect::field_values(m, &s.display, it),
    }))
}

// ---- clip plane ---------------------------------------------------------

/// The current clip plane, or null.
fn clip_json(s: &Session) -> Value {
    s.display
        .current_clip()
        .map_or(Value::Null, |k| plane_json(s, k))
}

/// Clip plane `k` (0-based) with its id and the counts of the cut.
fn plane_json(s: &Session, k: usize) -> Value {
    let Some(c) = s.display.clips.get(k) else {
        return Value::Null;
    };
    let (offset, range) = c.offset(&s.scene_bounds());
    let surface = s.surface();
    json!({
        "id": Item::Clip(k as u32).id(s.mesh_or_empty()),
        "plane": k + 1,
        "enabled": c.enabled,
        "mode": c.mode,
        "origin": c.origin,
        "normal": c.normal,
        "offset": offset,
        "range": range,
        "cells_shown": surface.map_or(0, |f| f.cells),
        "open_faces": surface.map_or(0, |f| f.open_faces),
    })
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "snake_case")]
enum ClipAxis {
    X,
    Y,
    Z,
    View,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ClipSet {
    axis: Option<ClipAxis>,
    normal: Option<[f64; 3]>,
    origin: Option<[f64; 3]>,
    offset: Option<f64>,
    mode: Option<ClipMode>,
    #[serde(default)]
    flip: bool,
    enabled: Option<bool>,
    /// The plane to change, counted from 1; the current one when left out.
    plane: Option<u32>,
    /// Add a plane instead of changing one.
    #[serde(default)]
    new: bool,
    /// What it cuts (all, geometry, results or a list of ids).
    #[serde(default)]
    targets: Option<Value>,
}

/// The index of plane `n` (counted from 1), or of the current plane.
pub(crate) fn plane_index(s: &Session, n: Option<u32>) -> Result<Option<usize>, Diagnostic> {
    match n {
        None => Ok(s.display.current_clip()),
        Some(n) if n >= 1 && (n as usize) <= s.display.clips.len() => Ok(Some(n as usize - 1)),
        Some(n) => Err(Diagnostic::new(
            "CLIP001",
            format!(
                "no clip plane {n}; there are {} (clip:1 is the first)",
                s.display.clips.len()
            ),
        )),
    }
}

fn clip_set(input: Value, s: &mut Session) -> Run {
    let i: ClipSet = parse(input)?;
    need_view(s)?;
    if i.axis.is_some() && i.normal.is_some() {
        return Err(Diagnostic::new(
            "TOOL002",
            "give either axis or normal, not both",
        ));
    }
    if i.origin.is_some() && i.offset.is_some() {
        return Err(Diagnostic::new(
            "TOOL002",
            "give either origin or offset, not both",
        ));
    }
    let bounds = s.scene_bounds();
    if i.new && i.plane.is_some() {
        return Err(Diagnostic::new(
            "TOOL002",
            "give either new or plane, not both",
        ));
    }
    if i.new && s.display.clips.len() >= MAX_CLIPS {
        return Err(Diagnostic::new(
            "CLIP002",
            format!("{MAX_CLIPS} clip planes are the most"),
        ));
    }
    let at = if i.new {
        None
    } else {
        plane_index(s, i.plane)?
    };
    let mut c = at.map(|k| s.display.clips[k]).unwrap_or_else(|| {
        crate::defaults::fresh(
            s,
            murmel_engine::defaults::Kind::Clip,
            Clip {
                targets: Default::default(),
                origin: bounds.center(),
                normal: [1.0, 0.0, 0.0],
                mode: ClipMode::Crinkle,
                enabled: true,
            },
        )
    });
    if let Some(a) = i.axis {
        // The half nearer the eye is cut away, so the cut faces the
        // camera.
        let to_eye = s.camera.to_eye().to_array();
        let toward = |k: usize| {
            let mut n = [0.0; 3];
            n[k] = if to_eye[k] < -1e-9 { -1.0 } else { 1.0 };
            n
        };
        c.normal = match a {
            ClipAxis::X => toward(0),
            ClipAxis::Y => toward(1),
            ClipAxis::Z => toward(2),
            ClipAxis::View => to_eye,
        };
        c.enabled = true;
    }
    if let Some(n) = i.normal {
        for v in n {
            finite(v, "normal")?;
        }
        c.normal = murmel_engine::clip::unit(n)
            .ok_or_else(|| Diagnostic::new("TOOL002", "normal must not be zero"))?;
        c.enabled = true;
    }
    if i.flip {
        c.normal = c.normal.map(|v| -v);
    }
    if let Some(o) = i.origin {
        for v in o {
            finite(v, "origin")?;
        }
        c.origin = o;
    }
    if let Some(off) = i.offset {
        c.set_offset(&bounds, finite(off, "offset")?);
    }
    if let Some(m) = i.mode {
        c.mode = m;
    }
    if let Some(e) = i.enabled {
        c.enabled = e;
    }
    if let Some(t) = &i.targets {
        c.targets = crate::cutout::targets_input(t)?;
    }
    match at {
        Some(k) => s.display.clips[k] = c,
        None => {
            // The new plane becomes the current one: a clip plane
            // selected before would stay current otherwise.
            s.display.selection.retain(|i| !matches!(i, Item::Clip(_)));
            s.display.clips.push(c);
        }
    }
    s.redraw();
    Ok(display_json(s))
}

/// The axis of `clip.rotate`: a screen axis (x right, y up, z towards
/// the viewer, as in `view.rotate`) or a world vector.
#[derive(Deserialize)]
#[serde(untagged)]
enum TiltAxis {
    Screen(ScreenAxis),
    World([f64; 3]),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ClipRotate {
    axis: TiltAxis,
    deg: f64,
    pivot: Option<[f64; 3]>,
    /// The plane to tilt, counted from 1; the current one when left out.
    plane: Option<u32>,
}

fn clip_rotate(input: Value, s: &mut Session) -> Run {
    let i: ClipRotate = parse(input)?;
    need_view(s)?;
    let Some(k) = plane_index(s, i.plane)? else {
        return Err(Diagnostic::new(
            "TOOL002",
            "there is no clip plane to tilt; set one with clip.set first",
        ));
    };
    let mut c = s.display.clips[k];
    let deg = finite(i.deg, "deg")?;
    let axis = match i.axis {
        TiltAxis::Screen(a) => {
            let (right, up) = s.camera.basis();
            match a {
                ScreenAxis::X => right,
                ScreenAxis::Y => up,
                ScreenAxis::Z => s.camera.to_eye(),
            }
            .to_array()
        }
        TiltAxis::World(v) => {
            for x in v {
                finite(x, "axis")?;
            }
            v
        }
    };
    let bounds = s.scene_bounds();
    let pivot = match i.pivot {
        Some(p) => {
            for x in p {
                finite(x, "pivot")?;
            }
            p
        }
        None => c.pivot(&bounds),
    };
    c.rotate(axis, deg, pivot)
        .ok_or_else(|| Diagnostic::new("TOOL002", "axis must not be zero"))?;
    s.display.clips[k] = c;
    s.redraw();
    Ok(display_json(s))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ClipClear {
    plane: Option<u32>,
    #[serde(default)]
    all: bool,
}

fn clip_clear(input: Value, s: &mut Session) -> Run {
    let i: ClipClear = parse(input)?;
    if i.all {
        if i.plane.is_some() {
            return Err(Diagnostic::new(
                "TOOL002",
                "give either all or plane, not both",
            ));
        }
        s.display.clips.clear();
        s.display.selection.retain(|i| !matches!(i, Item::Clip(_)));
    } else if let Some(k) = plane_index(s, i.plane)? {
        s.display.remove_clip(k);
    }
    s.redraw();
    Ok(display_json(s))
}

/// The most clip planes a display holds (each one walks the mesh).
pub const MAX_CLIPS: usize = 8;

// ---- settings -----------------------------------------------------------

pub(crate) fn config_dir(s: &Session) -> Result<PathBuf, Diagnostic> {
    s.config_dir.clone().ok_or_else(|| {
        Diagnostic::new(
            "SET001",
            "applied for this session, not saved: no config folder (set MURMEL_CONFIG_DIR)",
        )
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SetTheme {
    theme: Theme,
}

fn settings_set_theme(input: Value, s: &mut Session) -> Run {
    let i: SetTheme = parse(input)?;
    // Applied live first; see settings.set_bindings.
    s.theme = i.theme;
    let path = save_session_settings(s)?;
    Ok(json!({"theme": i.theme, "files": [path]}))
}

/// Write settings.toml from the session (theme, mesh colours, view cube), so one
/// setting never drops another.
pub(crate) fn save_session_settings(s: &Session) -> Result<PathBuf, Diagnostic> {
    let dir = config_dir(s)?;
    save_settings(
        &dir,
        &Settings {
            theme: s.theme,
            colors: s.colors.clone(),
            view_cube: s.view_cube.clone(),
            agents: Agents { enabled: s.agents },
            defaults: s.defaults.clone(),
            formulas: s.formulas.clone(),
            export_presets: s.export_presets.clone(),
            units: s.units.defaults.clone(),
            version: s.settings_version.clone(),
            memory: murmel_engine::memory::Memory {
                budget_gib: s.memory_budget,
                convert_large: s.convert_large,
            },
            keys: s.keys.clone(),
            keys_defaults: crate::commands::built_in_keys(&s.keys),
            help: s.help,
            page: s.page,
            spacemouse: s.spacemouse.clone(),
            tree: s.tree,
            busy: s.busy,
            chat: murmel_engine::settings::ChatSettings {
                provider: s.chat.provider.clone(),
                pictures: s.chat.pictures,
                web: s.chat.web,
                python: s.chat.python.clone(),
                models: s.chat.models.clone(),
                local_url: s.chat.local_url.clone(),
                cost_cap_usd: s.chat.cost_cap_usd,
                text_size: s.chat.text_size,
            },
            ..Settings::default()
        },
    )
    .map_err(|e| {
        Diagnostic::new(
            "SET001",
            format!("applied for this session, not saved: {e}"),
        )
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PatchColorsInput {
    #[serde(default)]
    forget: Vec<String>,
    #[serde(default)]
    forget_all: bool,
}

fn settings_patch_colors(input: Value, s: &mut Session) -> Run {
    let i: PatchColorsInput = parse(input)?;
    let before = s.patch_memory.len();
    if i.forget_all {
        s.patch_memory.clear();
    }
    for name in &i.forget {
        s.patch_memory.forget(name);
    }
    let forgotten = before - s.patch_memory.len();
    let file = if forgotten > 0 {
        s.save_patch_colors()
    } else {
        s.colors_dir()
            .map(|d| d.join(murmel_engine::patch_colors::FILE))
    };
    Ok(json!({
        "colors": s.patch_memory.colors,
        "forgotten": forgotten,
        "file": file,
    }))
}

fn settings_set_colors(mut input: Value, s: &mut Session) -> Run {
    // `reset` (back to the built-in colours first) is taken out; the rest
    // are the colours, unknown fields refused.
    let reset = match input.as_object_mut().and_then(|o| o.remove("reset")) {
        None => false,
        Some(Value::Bool(b)) => b,
        Some(_) => return Err(Diagnostic::new("TOOL002", "reset must be true or false")),
    };
    let new: MeshColors = parse(input)?;
    let mut colors = if reset {
        MeshColors::default()
    } else {
        s.colors.clone()
    };
    colors.merge(new);
    s.set_colors(colors)
        .map_err(|e| Diagnostic::new("TOOL002", e))?;
    let path = save_session_settings(s)?;
    Ok(json!({"colors": s.colors, "files": [path]}))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SetAgents {
    enabled: bool,
}

fn settings_set_agents(input: Value, s: &mut Session) -> Run {
    let i: SetAgents = parse(input)?;
    // Applied live first: the window opens or closes its socket on the
    // next frame (crate murmel-tools, module live).
    s.agents = i.enabled;
    let path = save_session_settings(s)?;
    Ok(json!({"agents": {"enabled": s.agents}, "files": [path]}))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SetViewCube {
    placement: Option<Placement>,
    auto_hide: Option<bool>,
    distance_px: Option<f64>,
    position: Option<[f64; 2]>,
}

fn settings_set_view_cube(input: Value, s: &mut Session) -> Run {
    let i: SetViewCube = parse(input)?;
    let mut c: CubeSettings = s.view_cube.clone();
    if let Some(p) = i.placement {
        c.placement = p;
    }
    if let Some(a) = i.auto_hide {
        c.auto_hide = a;
    }
    if let Some(d) = i.distance_px {
        let d = finite(d, "distance_px")?;
        if !(0.0..=murmel_engine::cube::MAX_DISTANCE).contains(&d) {
            return Err(Diagnostic::new(
                "TOOL002",
                format!(
                    "distance_px must be 0 to {} pixels",
                    murmel_engine::cube::MAX_DISTANCE
                ),
            ));
        }
        c.distance_px = d;
    }
    if let Some([x, y]) = i.position {
        c.position = Some([finite(x, "position")?, finite(y, "position")?]);
    }
    // Applied live first; see settings.set_bindings.
    s.view_cube = c;
    let path = save_session_settings(s)?;
    Ok(json!({"view_cube": s.view_cube, "files": [path]}))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SetBindings {
    preset: Option<String>,
    bindings: Option<Vec<Binding>>,
    zoom_to_cursor: Option<bool>,
    invert_zoom: Option<bool>,
    orbit_speed: Option<f64>,
    orbit: Option<OrbitStyle>,
    orbit_pivot: Option<OrbitPivot>,
    zoom_speed: Option<f64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SetKeys {
    command: Option<String>,
    keys: Option<Vec<String>>,
    #[serde(default)]
    replace: bool,
    #[serde(default)]
    reset: bool,
}

/// Your keyboard shortcuts: give a command its keys (all of them; `[]`
/// for none), put one back to its built-in keys (`reset` with the
/// command), or all of them (`reset` alone). A key another command has
/// is refused (SET004, naming it) unless `replace` moves it (the
/// maintainer's card of 2026-11-25: warn, then Replace or Cancel).
/// Only the commands that differ from the built-in table are written to
/// `[keys]` in settings.toml.
fn settings_set_keys(input: Value, s: &mut Session) -> Run {
    use crate::commands::{commands, holders, with_keys};
    let i: SetKeys = parse(input)?;
    let builtin = commands();
    let mut moved: Vec<String> = Vec::new();
    let mut notes: Vec<Value> = Vec::new();
    let mut map = s.keys.clone();
    match (&i.command, i.keys, i.reset) {
        (None, None, true) => map.clear(),
        (Some(id), None, true) => {
            if !builtin.iter().any(|c| &c.id == id) {
                return Err(no_command(id));
            }
            map.remove(id);
            // Its built-in keys come back only where no other command
            // took them meanwhile.
            let now = with_keys(&map);
            let taken: Vec<String> = builtin
                .iter()
                .find(|c| &c.id == id)
                .map(|c| c.keys.clone())
                .unwrap_or_default()
                .into_iter()
                .filter(|k| !holders(&now, k, id).is_empty())
                .collect();
            if !taken.is_empty() {
                let keep: Vec<String> = now
                    .iter()
                    .find(|c| &c.id == id)
                    .map(|c| {
                        c.keys
                            .iter()
                            .filter(|k| !taken.contains(k))
                            .cloned()
                            .collect()
                    })
                    .unwrap_or_default();
                map.insert(id.clone(), keep);
                notes.push(json!({"kept_by_others": taken}));
            }
        }
        (Some(id), Some(keys), false) => {
            if !builtin.iter().any(|c| &c.id == id) {
                return Err(no_command(id));
            }
            let mut want: Vec<String> = Vec::new();
            for k in &keys {
                let c =
                    murmel_engine::keys::canonical(k).map_err(|e| Diagnostic::new("TOOL002", e))?;
                if murmel_engine::keys::reserved(&c) {
                    return Err(Diagnostic::new(
                        "SET004",
                        format!("{c} moves the keyboard focus and cannot run a command"),
                    ));
                }
                if !want.contains(&c) {
                    want.push(c);
                }
            }
            let now = with_keys(&map);
            for k in &want {
                let others = holders(&now, k, id);
                if others.is_empty() {
                    continue;
                }
                if !i.replace {
                    let names: Vec<String> = others
                        .iter()
                        .map(|c| format!("{} ({})", c.id, crate::commands::english(&c.label_key)))
                        .collect();
                    return Err(Diagnostic::new(
                        "SET004",
                        format!(
                            "{k} is already the key of {}; pass replace: true to move it to {id}",
                            names.join(" and ")
                        ),
                    ));
                }
                for o in others {
                    let rest: Vec<String> = o.keys.iter().filter(|x| *x != k).cloned().collect();
                    map.insert(o.id.clone(), rest);
                    moved.push(o.id.clone());
                }
            }
            for k in &want {
                if let Some(why) = murmel_engine::keys::macos_note(k) {
                    notes.push(json!({"key": k, "macos": why}));
                }
            }
            map.insert(id.clone(), want);
        }
        _ => {
            return Err(Diagnostic::new(
                "TOOL002",
                "give command and keys, command and reset, or reset alone",
            ));
        }
    }
    // Keep only what differs from the built-in table.
    map.retain(|id, keys| builtin.iter().any(|c| &c.id == id && &c.keys != keys));
    s.keys = map;
    let path = save_session_settings(s)?;
    let keys = i
        .command
        .as_ref()
        .and_then(|id| with_keys(&s.keys).into_iter().find(|c| &c.id == id))
        .map(|c| c.keys);
    Ok(json!({
        "command": i.command,
        "keys": keys,
        "moved_from": moved,
        "notes": notes,
        "changed": s.keys,
        "files": [path],
    }))
}

fn no_command(id: &str) -> Diagnostic {
    Diagnostic::new(
        "TOOL002",
        format!("{id} is no command; `murmel keys` lists them"),
    )
}

fn settings_set_bindings(input: Value, s: &mut Session) -> Run {
    let i: SetBindings = parse(input)?;
    let mut nav = match (&i.preset, i.bindings) {
        (Some(_), Some(_)) => {
            return Err(Diagnostic::new(
                "TOOL002",
                "give either preset or bindings, not both",
            ));
        }
        (Some(p), None) => Navigation::preset(p).ok_or_else(|| {
            Diagnostic::new(
                "TOOL002",
                format!("unknown preset {p}; presets: {}", PRESETS.join(", ")),
            )
        })?,
        (None, Some(b)) => Navigation {
            bindings: b,
            preset: "custom".into(),
            ..s.navigation.clone()
        },
        (None, None) => s.navigation.clone(),
    };
    if let Some(v) = i.zoom_to_cursor {
        nav.zoom_to_cursor = v;
    }
    if let Some(v) = i.invert_zoom {
        nav.invert_zoom = v;
    }
    if let Some(v) = i.orbit_speed {
        nav.orbit_speed = finite(v, "orbit_speed")?.clamp(0.01, 5.0);
    }
    // The orbit's axes and turning point are no bindings: a preset keeps
    // them.
    nav.orbit = i.orbit.unwrap_or(s.navigation.orbit);
    nav.orbit_pivot = i.orbit_pivot.unwrap_or(s.navigation.orbit_pivot);
    if let Some(v) = i.zoom_speed {
        nav.zoom_speed = finite(v, "zoom_speed")?.clamp(1e-4, 0.1);
    }
    if let Some((a, b)) = nav.conflicts().first() {
        return Err(Diagnostic::new(
            "SET002",
            format!("{:?} and {:?} share one input", a.action, b.action),
        ));
    }
    // Applied live first; a file that cannot be written fails the call
    // but the session keeps the bindings (as the theme does).
    s.navigation = nav;
    let dir = config_dir(s)?;
    let path = save_navigation(&dir, &s.navigation).map_err(|e| {
        Diagnostic::new(
            "SET001",
            format!("applied for this session, not saved: {e}"),
        )
    })?;
    Ok(json!({"navigation": s.navigation, "files": [path]}))
}

fn settings_get(_: Value, s: &mut Session) -> Run {
    Ok(json!({
        "theme": s.theme,
        "colors": s.colors,
        "navigation": s.navigation,
        "view_cube": s.view_cube,
        "agents": {"enabled": s.agents},
        "presets": PRESETS,
        "defaults": s.defaults,
        "defaultable": crate::defaults::defaultable(),
        "formulas": s.formulas,
        "units": crate::units::units_json(&s.units),
        "version": s.settings_version,
        "memory": memory_json(s),
        "keys": s.keys,
        "help": s.help,
        "page": s.page,
        "config_dir": s.config_dir,
    }))
}

fn memory_json(s: &Session) -> Value {
    use murmel_engine::memory::{gib, system_bytes};
    json!({
        "budget_gib": gib(s.budget_bytes()),
        "automatic": s.memory_budget.is_none(),
        "system_gib": system_bytes().map(gib),
        "convert_large": s.convert_large,
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SetMemory {
    budget_gib: Option<f64>,
    automatic: Option<bool>,
    convert_large: Option<bool>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SetHelp {
    tip_ms: Option<u32>,
    rich_ms: Option<u32>,
    tricks: Option<bool>,
    next_trick: Option<u32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SetTree {
    rows: murmel_engine::settings::TreeRows,
}

/// `settings.set_tree`: how tall the model tree's rows are.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SetChat {
    provider: Option<String>,
    pictures: Option<bool>,
    web: Option<bool>,
    python: Option<String>,
    model: Option<String>,
    local_url: Option<String>,
    cost_cap_usd: Option<f64>,
    text_size: Option<murmel_chat::TextSize>,
}

fn settings_set_chat(input: Value, s: &mut Session) -> Run {
    let i: SetChat = parse(input)?;
    if let Some(p) = &i.provider
        && let Some(m) = crate::chat::choice_problem(p)
    {
        return Err(Diagnostic::new("CHAT001", m));
    }
    // Applied live first; see settings.set_bindings.
    if let Some(p) = i.provider {
        s.chat.provider = p;
    }
    if let Some(p) = i.pictures {
        s.chat.pictures = p;
    }
    if let Some(w) = i.web {
        s.chat.web = w;
    }
    if let Some(p) = i.python {
        if !p.is_empty() && !std::path::Path::new(&p).is_file() {
            return Err(Diagnostic::new(
                "TOOL002",
                format!("python {p} is no program on this computer"),
            ));
        }
        s.chat.python = p;
    }
    // the model of the assistant chosen (after a provider given with it)
    if let Some(m) = i.model {
        let p = s.chat.provider.clone();
        if m.is_empty() {
            s.chat.models.remove(&p);
        } else {
            s.chat.models.insert(p, m);
        }
    }
    if let Some(u) = i.local_url {
        let u = u.trim().trim_end_matches('/').to_string();
        if !u.is_empty() && !u.starts_with("http://") && !u.starts_with("https://") {
            return Err(Diagnostic::new(
                "TOOL002",
                format!("local_url {u} is no http:// or https:// address"),
            ));
        }
        s.chat.local_url = u;
    }
    if let Some(c) = i.cost_cap_usd {
        if !c.is_finite() || c < 0.0 {
            return Err(Diagnostic::new(
                "TOOL002",
                format!("cost_cap_usd {c} is no amount of dollars (0 for no cap)"),
            ));
        }
        s.chat.cost_cap_usd = c;
    }
    if let Some(t) = i.text_size {
        s.chat.text_size = t;
    }
    let path = save_session_settings(s)?;
    Ok(json!({
        "chat": {
            "provider": s.chat.provider,
            "pictures": s.chat.pictures,
            "web": s.chat.web,
            "python": s.chat.python,
            "models": s.chat.models,
            "local_url": s.chat.local_url,
            "cost_cap_usd": s.chat.cost_cap_usd,
            "text_size": s.chat.text_size,
        },
        "files": [path],
    }))
}

fn settings_set_tree(input: Value, s: &mut Session) -> Run {
    let i: SetTree = parse(input)?;
    // Applied live first; see settings.set_bindings.
    s.tree.rows = i.rows;
    let path = save_session_settings(s)?;
    Ok(json!({"tree": s.tree, "files": [path]}))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SetBusy {
    indicator: Option<murmel_engine::settings::Indicator>,
    motion: Option<bool>,
}

/// `settings.set_busy`: what the window shows while work goes on.
fn settings_set_busy(input: Value, s: &mut Session) -> Run {
    let i: SetBusy = parse(input)?;
    // Applied live first; see settings.set_bindings.
    if let Some(v) = i.indicator {
        s.busy.indicator = v;
    }
    if let Some(v) = i.motion {
        s.busy.motion = v;
    }
    let path = save_session_settings(s)?;
    Ok(json!({"busy": s.busy, "files": [path]}))
}

fn settings_set_help(input: Value, s: &mut Session) -> Run {
    use murmel_engine::settings::MAX_TIP_MS;
    let i: SetHelp = parse(input)?;
    for v in [i.tip_ms, i.rich_ms].into_iter().flatten() {
        if v > MAX_TIP_MS {
            return Err(Diagnostic::new(
                "TOOL002",
                format!("{v} ms is longer than {MAX_TIP_MS} ms"),
            ));
        }
    }
    // Applied live first; see settings.set_bindings.
    if let Some(v) = i.tip_ms {
        s.help.tip_ms = v;
    }
    if let Some(v) = i.rich_ms {
        s.help.rich_ms = v;
    }
    if let Some(v) = i.tricks {
        s.help.tricks = v;
    }
    if let Some(v) = i.next_trick {
        s.help.next_trick = v;
    }
    let path = save_session_settings(s)?;
    Ok(json!({"help": s.help, "files": [path]}))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HelpGet {
    id: String,
}

/// `help.get`: the help of a command, a tool or a topic, in English.
fn help_get(input: Value, s: &mut Session) -> Run {
    use crate::commands::{english, with_keys};
    let i: HelpGet = parse(input)?;
    let page = murmel_engine::help::page_for(&i.id)
        .or_else(|| murmel_engine::help::page(&i.id))
        .ok_or_else(|| Diagnostic::new("HELP001", format!("no help page explains {}", i.id)))?;
    let command = with_keys(&s.keys).into_iter().find(|c| c.id == i.id);
    let title = command
        .as_ref()
        .map(|c| english(&c.label_key))
        .or_else(|| crate::find(&i.id).map(|t| english(t.label_key)))
        .unwrap_or_else(|| english(&page.title_key()));
    Ok(json!({
        "id": i.id,
        "page": page.name,
        "title": title,
        "line": english(&page.line_key()),
        "keys": command.map(|c| c.keys).unwrap_or_default(),
        "tip": page.tip,
        "text": page.text,
        "related": page.related,
        "chapter": page.chapter,
        "picture": page.picture,
    }))
}

fn settings_set_memory(input: Value, s: &mut Session) -> Run {
    use murmel_engine::memory::{MAX_GIB, MIN_GIB};
    let i: SetMemory = parse(input)?;
    let budget = match (i.budget_gib, i.automatic) {
        // the conversion setting alone
        (None, None) if i.convert_large.is_some() => s.memory_budget,
        (Some(g), None | Some(false)) => {
            let g = finite(g, "budget_gib")?;
            if !(MIN_GIB..=MAX_GIB).contains(&g) {
                return Err(Diagnostic::new(
                    "TOOL002",
                    format!("budget_gib must be {MIN_GIB} to {MAX_GIB}"),
                ));
            }
            Some(g)
        }
        (None, Some(true)) => None,
        _ => {
            return Err(Diagnostic::new(
                "TOOL002",
                "give budget_gib, or automatic: true for half the computer's memory (or convert_large alone)",
            ));
        }
    };
    s.memory_budget = budget;
    if let Some(c) = i.convert_large {
        s.convert_large = c;
    }
    let path = save_session_settings(s)?;
    Ok(json!({"memory": memory_json(s), "files": [path]}))
}

// ---- session files ------------------------------------------------------

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SessionPath {
    path: PathBuf,
}

fn session_save(input: Value, s: &mut Session) -> Run {
    let i: SessionPath = parse(input)?;
    // The file names the mesh by its digest.
    s.wait_digest();
    let f = SessionFile::of(s, &i.path);
    std::fs::write(&i.path, f.to_json())
        .map_err(|e| Diagnostic::new("SESS002", format!("{}: {e}", i.path.display())))?;
    s.session_path = Some(absolute(&i.path));
    Ok(json!({"files": [i.path], "session": f}))
}

/// The same file or folder, links followed where both exist.
fn same_path(a: &std::path::Path, b: &std::path::Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => absolute(a) == absolute(b),
    }
}

fn session_load(input: Value, s: &mut Session) -> Run {
    let i: SessionPath = parse(input)?;
    let text = std::fs::read_to_string(&i.path)
        .map_err(|e| Diagnostic::new("SESS001", format!("{}: {e}", i.path.display())))?;
    let f = SessionFile::parse(&text)
        .map_err(|r| Diagnostic::new("SESS001", format!("{}: {}", i.path.display(), r.0)))?;
    let mut warnings = Vec::new();
    match (f.mesh_path(&i.path), &f.mesh) {
        (Some(p), Some(saved)) => {
            // A session names the resolution of a STEP file when it is not
            // the normal one.
            let resolution = saved.resolution.unwrap_or_default();
            let flow_space = saved.flow_space.as_ref();
            let unit = saved.unit;
            // The open mesh is recognised by its digest, taken with the
            // hash the session saved it with (SHA-256 before 1.15).
            let saved = saved.digest();
            let same = |s: &mut Session| match saved {
                Some((hash, d)) => s.digest_as(hash).eq_ignore_ascii_case(d),
                None => true,
            };
            let open = s.mesh.as_ref().is_some_and(|m| same_path(&m.path, &p))
                && s.step_model().is_none_or(|m| m.resolution == resolution)
                && s.flow_kept().as_ref() == flow_space
                && same(s);
            if !open {
                let fit = s.fit_for(Default::default());
                s.open_at(&p, fit, Some(resolution)).map_err(|e| {
                    Diagnostic::new(e.code, format!("the session's mesh: {}", e.message))
                })?;
            }
            if let Some(m) = &mut s.mesh {
                m.unit_set = unit;
            }
            let unchanged = same(s);
            // The openings marked name CAD edges of the file as it was.
            if let Some(kept) = flow_space.filter(|_| unchanged)
                && s.flow_kept().as_ref() != Some(kept)
                && let Err(e) = s.flow_restore(kept)
            {
                warnings.push(json!(Diagnostic::new(e.code, e.message)));
            }
            if s.mesh.is_some() && !unchanged {
                warnings.push(json!(Diagnostic::new(
                    "SESS003",
                    format!(
                        "{} changed since the session was saved; items it no longer has are skipped",
                        p.display()
                    ),
                )));
            }
        }
        _ => s.close(),
    }
    let mut f = f;
    if let Some(p) = f.parcels_path(&i.path)
        && let Some(v) = f.display.parcels.as_mut()
    {
        v.path = p;
    }
    if let Some(p) = f.sky_path(&i.path) {
        f.sky = Some(p);
    }
    if let Some(p) = f.particles_path(&i.path)
        && let Some(v) = f.particles.as_mut()
    {
        v.path = p;
    }
    if let Some(p) = f.devices_path(&i.path)
        && let Some(v) = f.display.devices.as_mut()
    {
        v.path = p;
    }
    if let Some(p) = f.ride_object_path(&i.path)
        && let Some(o) = f.display.ride.as_mut().and_then(|r| r.object.own.as_mut())
    {
        o.path = p;
    }
    let added = f.added_paths(&i.path);
    for (g, p) in f.display.added.iter_mut().zip(added) {
        g.path = p;
    }
    let series = f.series.clone().zip(f.series_path(&i.path));
    let chats = std::mem::take(&mut f.chats);
    let blocking_at = f.blocking_path(&i.path);
    let blocking = f.blocking.take().zip(blocking_at);
    let mut missing = s.restore(f);
    // The blocking of the Blocking editor, with its look (the wall's look
    // came back with the display).
    s.blocking = None;
    s.flat = None;
    if let Some((r, p)) = blocking {
        let flat = std::fs::read(&p).is_ok_and(|b| murmel_engine::flat::is_flat(&b));
        let opened = if flat {
            murmel_engine::flat::Flat::open(&p, r.look, s.camera.projection)
                .map(|f| s.flat = Some(f))
        } else {
            murmel_engine::blocking::Blocking::open(&p, r.look).map(|mut b| {
                b.filter = r.filter;
                s.blocking = Some(b);
            })
        };
        match opened {
            Ok(()) => {}
            Err(_) => missing.push(format!("blocking:{}", p.display())),
        }
    }
    s.session_path = Some(absolute(&i.path));
    // The session's chats; one under way keeps going in its own.
    if !s.chat.active() {
        s.chat.restore(chats);
    }
    // The series walked, at the step shown (its files are open already).
    if let Some((r, p)) = series {
        match murmel_engine::series::Series::read(&p) {
            Ok(mut walked) => {
                walked.current = walked.index_of_step(r.step).unwrap_or(0);
                walked.playback.rate = r.rate;
                walked.playback.looping = r.looping;
                s.series = Some(walked);
            }
            Err(_) => missing.push(format!("series:{}", p.display())),
        }
    }
    if !missing.is_empty() {
        warnings.push(json!(Diagnostic::new(
            "SESS004",
            format!("not in the mesh, skipped: {}", missing.join(", ")),
        )));
    }
    Ok(json!({
        "files": [i.path],
        "mesh": s.mesh.as_ref().map(|m| &m.path),
        "camera": camera_json(s),
        "display": display_json(s),
        "series": crate::series::series_json(s),
        "blocking": crate::block::blocking_json(s),
        "view_cube": s.view_cube,
        "skipped": missing,
        "warnings": warnings,
    }))
}

// ---- measuring and probing ---------------------------------------------

/// A point given to a measuring tool: exactly one of a screen point
/// (`ndc`, snapped), an anchor as `measure.snap` returned it (the window
/// snaps while the pointer moves, so a later click keeps what it showed
/// even after the view turned), typed coordinates, a node, the midpoint
/// of two nodes, a face centre or a cell centre.
#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct AnchorInput {
    ndc: Option<[f64; 2]>,
    anchor: Option<Anchor>,
    /// What `ndc` may snap to, in any order (they are tried in a fixed
    /// priority); left out: all but cell centres.
    snap: Option<Vec<SnapKind>>,
    radius_px: Option<f64>,
    point: Option<[f64; 3]>,
    node: Option<u32>,
    edge: Option<[u32; 2]>,
    face: Option<u32>,
    cell: Option<u32>,
}

fn anchor_schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "description": "Exactly one of: ndc (a screen point, -1..1 with y up, snapped), anchor (as measure.snap returns it), point (typed x y z), node, edge (the midpoint of two nodes), face (a face centre), cell (a cell centre).",
        "properties": {
            "ndc": {"type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2},
            "anchor": {
                "type": "object",
                "properties": {
                    "point": {"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3},
                    "snap": {"enum": ["node", "edge_midpoint", "face_centre", "cell_centre", "edge", "surface", "typed"]},
                    "node": {"type": "integer", "minimum": 0},
                    "edge": {"type": "array", "items": {"type": "integer", "minimum": 0}, "minItems": 2, "maxItems": 2},
                    "face": {"type": "integer", "minimum": 0},
                    "cell": {"type": "integer", "minimum": 0}
                },
                "required": ["point"],
                "additionalProperties": false
            },
            "snap": {"type": "array", "items": {"enum": ["node", "edge_midpoint", "face_centre", "cell_centre", "edge", "surface"]}},
            "radius_px": {"type": "number", "minimum": 0, "maximum": 200},
            "point": {"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3},
            "node": {"type": "integer", "minimum": 0},
            "edge": {"type": "array", "items": {"type": "integer", "minimum": 0}, "minItems": 2, "maxItems": 2},
            "face": {"type": "integer", "minimum": 0},
            "cell": {"type": "integer", "minimum": 0}
        }
    })
}

/// The anchor `i` names in the open mesh. `locate` finds the cell
/// holding typed coordinates (for probes).
fn anchor(s: &Session, i: AnchorInput, locate: bool) -> Result<Anchor, Diagnostic> {
    let m = s
        .mesh
        .as_ref()
        .ok_or_else(|| Diagnostic::new("VIEW001", "no mesh is open"))?;
    let mesh = &m.mesh;
    let given = [
        i.ndc.is_some(),
        i.anchor.is_some(),
        i.point.is_some(),
        i.node.is_some(),
        i.edge.is_some(),
        i.face.is_some(),
        i.cell.is_some(),
    ]
    .iter()
    .filter(|&&b| b)
    .count();
    if given != 1 {
        return Err(Diagnostic::new(
            "TOOL002",
            "give exactly one of ndc, anchor, point, node, edge, face, cell",
        ));
    }
    if (i.snap.is_some() || i.radius_px.is_some()) && i.ndc.is_none() {
        return Err(Diagnostic::new("TOOL002", "snap and radius_px go with ndc"));
    }
    let none = |what: &str, n: String| {
        Diagnostic::new("MEAS002", format!("the open mesh has no {what} {n}"))
    };
    if let Some(ndc) = i.ndc {
        for v in ndc {
            finite(v, "ndc")?;
        }
        let r = finite(i.radius_px.unwrap_or(SNAP_RADIUS_PX), "radius_px")?.clamp(0.0, 200.0);
        let kinds = i.snap.unwrap_or_else(|| SnapKind::DEFAULT.to_vec());
        return measure::snap(mesh, &m.surface, &s.camera, ndc, s.viewport, &kinds, r).ok_or_else(
            || {
                Diagnostic::new(
                    "MEAS001",
                    format!("nothing of the mesh to snap to under ndc {ndc:?}"),
                )
            },
        );
    }
    if let Some(mut a) = i.anchor {
        for v in a.point {
            finite(v, "anchor point")?;
        }
        // References the mesh does not have are dropped; a probe's cell
        // is found again.
        let cells = mesh.cell_count();
        a.node = a.node.filter(|&n| (n as usize) < mesh.points.len());
        a.edge = a
            .edge
            .filter(|e| e.iter().all(|&n| (n as usize) < mesh.points.len()));
        a.face = a.face.filter(|&u| !mesh.face_nodes(u as usize).is_empty());
        a.cell = a.cell.filter(|&c| (c as usize) < cells);
        if locate && a.cell.is_none() {
            a.cell = m.locate(a.point);
        }
        return Ok(a);
    }
    if let Some(p) = i.point {
        for v in p {
            finite(v, "point")?;
        }
        let mut a = Anchor::typed(p);
        if locate {
            a.cell = m.locate(p);
        }
        return Ok(a);
    }
    if let Some(n) = i.node {
        return Anchor::node(mesh, n).ok_or_else(|| none("node", n.to_string()));
    }
    if let Some([a, b]) = i.edge {
        return Anchor::edge_midpoint(mesh, a, b)
            .ok_or_else(|| none("nodes", format!("{a} and {b}")));
    }
    if let Some(u) = i.face {
        return Anchor::face_centre(mesh, u).ok_or_else(|| none("face", u.to_string()));
    }
    let c = i.cell.unwrap_or_default();
    Anchor::cell_centre(mesh, c).ok_or_else(|| none("cell", c.to_string()))
}

fn measure_json(m: &Measurement, unit: &str) -> Value {
    json!({
        "id": format!("measure:{}", m.n),
        "kind": m.kind,
        "name": m.name,
        "value": m.value(),
        "unit": match m.kind {
            MeasureKind::Distance => unit,
            MeasureKind::Angle => "°",
        },
        "delta": m.delta(),
        "points": m.points,
        "visible": m.visible,
    })
}

fn probe_json(s: &Session, p: &Probe) -> Value {
    json!({
        "id": format!("probe:{}", p.n),
        "name": p.name,
        "at": p.at,
        "visible": p.visible,
        "rows": s.mesh.as_ref().map(|m| in_unit(probe_rows(&m.mesh, &s.display, &p.at), m.unit())),
        "fields": probe_fields(s, &p.at),
        "shown": s.mesh.as_ref().and_then(|m| murmel_engine::inspect::probe_shown(m, &s.display, p)),
    })
}

/// The field values at an anchor inside a cell, or on an overview inside
/// a block read for it (none outside the mesh).
fn probe_fields(s: &Session, at: &Anchor) -> Vec<field::FieldValue> {
    s.mesh
        .as_ref()
        .map(|m| murmel_engine::inspect::probe_values(m, &s.display, at))
        .unwrap_or_default()
}

fn measures_json(s: &Session) -> Value {
    let unit = s.unit().name();
    json!({
        "measurements": s.display.measurements.iter().map(|m| measure_json(m, unit)).collect::<Vec<_>>(),
        "probes": s.display.probes.iter().map(|p| probe_json(s, p)).collect::<Vec<_>>(),
    })
}

/// A name for a measurement or a probe, as for saved views.
fn measure_name(name: Option<String>) -> Result<Option<String>, Diagnostic> {
    match name {
        None => Ok(None),
        Some(n) => view_name(&n).map(Some).ok_or_else(|| {
            Diagnostic::new(
                "MEAS003",
                format!("name {n:?} is empty, longer than {VIEW_NAME_MAX} characters or holds control characters"),
            )
        }),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SnapInput {
    ndc: [f64; 2],
    snap: Option<Vec<SnapKind>>,
    radius_px: Option<f64>,
}

fn measure_snap(input: Value, s: &mut Session) -> Run {
    let i: SnapInput = parse(input)?;
    need_mesh(s)?;
    let a = anchor(
        s,
        AnchorInput {
            ndc: Some(i.ndc),
            snap: i.snap,
            radius_px: i.radius_px,
            ..AnchorInput::default()
        },
        false,
    );
    match a {
        Ok(a) => Ok(json!({"anchor": a})),
        Err(d) if d.code == "MEAS001" => Ok(json!({"anchor": null})),
        Err(d) => Err(d),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MeasureAdd {
    kind: MeasureKind,
    points: Vec<AnchorInput>,
    name: Option<String>,
}

fn measure_add(input: Value, s: &mut Session) -> Run {
    let i: MeasureAdd = parse(input)?;
    need_mesh(s)?;
    if i.points.len() != i.kind.points() {
        return Err(Diagnostic::new(
            "TOOL002",
            format!(
                "a {} takes {} points, not {}",
                i.kind.key(),
                i.kind.points(),
                i.points.len()
            ),
        ));
    }
    let name = measure_name(i.name)?;
    let points = i
        .points
        .into_iter()
        .map(|p| anchor(s, p, false))
        .collect::<Result<Vec<_>, _>>()?;
    let m = Measurement {
        n: s.display.next_measure(),
        kind: i.kind,
        name,
        points,
        visible: true,
    };
    let out = measure_json(&m, s.unit().name());
    s.display.measurements.push(m);
    Ok(out)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ProbeAdd {
    at: AnchorInput,
    name: Option<String>,
}

fn probe_add(input: Value, s: &mut Session) -> Run {
    let i: ProbeAdd = parse(input)?;
    need_mesh(s)?;
    let name = measure_name(i.name)?;
    let p = Probe {
        n: s.display.next_probe(),
        name,
        at: anchor(s, i.at, true)?,
        visible: true,
    };
    s.display.probes.push(p.clone());
    // On an overview: the block holding it is read now.
    s.sync_probes();
    Ok(probe_json(s, &p))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ProbeAt {
    at: AnchorInput,
}

fn probe_at(input: Value, s: &mut Session) -> Run {
    let i: ProbeAt = parse(input)?;
    need_mesh(s)?;
    let at = anchor(s, i.at, true)?;
    // On an overview, a point outside the cells shown reads the block
    // holding it, as a probe there would; the view stays as it is.
    let (probes, findings) = (s.display.probes.clone(), s.display.probe_findings.clone());
    if at.cell.is_none() && s.display.probe_found(&at).is_none() {
        s.display.probes.push(Probe {
            n: u32::MAX,
            name: None,
            at: at.clone(),
            visible: false,
        });
        s.sync_probes();
        s.display.probes.clone_from(&probes);
    }
    let rows = s
        .mesh
        .as_ref()
        .map(|m| in_unit(probe_rows(&m.mesh, &s.display, &at), m.unit()));
    let fields = probe_fields(s, &at);
    s.display.probe_findings = findings;
    Ok(json!({"at": at, "rows": rows, "fields": fields}))
}

/// A measurement or probe of the open mesh named by `id`.
fn measure_item(s: &Session, id: &str) -> Result<Item, Diagnostic> {
    match item(s, id)? {
        it @ (Item::Measure(_) | Item::Probe(_)) => Ok(it),
        _ => Err(Diagnostic::new(
            "VIEW002",
            format!("{id} is not a measurement (measure:<n>) or a probe (probe:<n>)"),
        )),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MeasureRename {
    item: String,
    /// Null or left out goes back to "Distance n", "Angle n", "Probe n".
    #[serde(default)]
    name: Option<String>,
}

fn measure_rename(input: Value, s: &mut Session) -> Run {
    let i: MeasureRename = parse(input)?;
    let it = measure_item(s, &i.item)?;
    let name = measure_name(i.name)?;
    let d = &mut s.display;
    match it {
        Item::Measure(n) => {
            for m in d.measurements.iter_mut().filter(|m| m.n == n) {
                m.name.clone_from(&name);
            }
        }
        Item::Probe(n) => {
            for p in d.probes.iter_mut().filter(|p| p.n == n) {
                p.name.clone_from(&name);
            }
        }
        _ => {}
    }
    Ok(json!({"item": i.item, "name": name}))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MeasureRemove {
    #[serde(default)]
    items: Vec<String>,
    #[serde(default)]
    all: bool,
}

fn measure_remove(input: Value, s: &mut Session) -> Run {
    let i: MeasureRemove = parse(input)?;
    need_mesh(s)?;
    if i.all == !i.items.is_empty() {
        return Err(Diagnostic::new("TOOL002", "give either items or all: true"));
    }
    let items: Vec<Item> = if i.all {
        let d = &s.display;
        d.measurements
            .iter()
            .map(|m| Item::Measure(m.n))
            .chain(d.probes.iter().map(|p| Item::Probe(p.n)))
            .collect()
    } else {
        i.items
            .iter()
            .map(|id| measure_item(s, id))
            .collect::<Result<_, _>>()?
    };
    let removed = s.display.remove_measures(&items);
    let mut out = measures_json(s);
    out["removed"] = json!(removed);
    Ok(out)
}

fn measure_list(_: Value, s: &mut Session) -> Run {
    need_mesh(s)?;
    Ok(measures_json(s))
}

// ---- fields -------------------------------------------------------------

/// The fields of the open mesh; FIELD001 when it has none.
pub(crate) fn need_fields(s: &Session) -> Result<&FieldSet, Diagnostic> {
    need_mesh(s)?;
    match s.fields() {
        Some(f) if !f.is_empty() => Ok(f),
        _ => Err(Diagnostic::new(
            "FIELD001",
            "the open mesh has no fields: it was read without results",
        )),
    }
}

/// The field `name` (or the one chosen now, or the first of the file)
/// with `component` (or the one chosen now for the same field).
pub(crate) fn field_choice(
    s: &Session,
    name: Option<&str>,
    component: Option<Component>,
) -> Result<FieldChoice, Diagnostic> {
    let set = need_fields(s)?;
    let current = s.display.field.as_ref();
    let name = match name {
        Some(n) => n.to_string(),
        None => current
            .map(|c| c.name.clone())
            .filter(|n| set.get(n).is_some())
            .or_else(|| set.names().first().map(|n| n.to_string()))
            .unwrap_or_default(),
    };
    let Some(f) = set.get(&name) else {
        return Err(Diagnostic::new(
            "FIELD002",
            format!(
                "no field {name}; the open mesh has {}",
                set.names().join(", ")
            ),
        ));
    };
    let component = match component {
        Some(c) if !f.is_vector() && c != Component::Magnitude => {
            return Err(Diagnostic::new(
                "FIELD003",
                format!("{name} is a scalar; it has no component {}", c.name()),
            ));
        }
        Some(c) => c,
        None => current
            .filter(|c| c.name == name && f.is_vector())
            .map_or(Component::Magnitude, |c| c.component),
    };
    Ok(FieldChoice { name, component })
}

/// The field colouring shown now: the field, its colour range and map,
/// and its style (null when the view is not coloured by a field).
fn field_shown_json(s: &Session) -> Value {
    let Some(v) = s.field_values() else {
        return Value::Null;
    };
    json!({
        "field": v.choice.name,
        "component": v.choice.component,
        "title": v.choice.title(v.vector),
        "unit": v.unit,
        "location": v.location,
        "range": s.field_range().map(|(a, b)| [a, b]),
        "field_range": v.range.map(|(a, b)| [a, b]),
        "steps_range": crate::series::steps_range_json(s),
        "map": s.field_map().map(|(m, _)| m.id.clone()),
        "style": s.field_style(),
    })
}

fn field_list(_: Value, s: &mut Session) -> Run {
    need_mesh(s)?;
    let Some(set) = s.fields() else {
        return Ok(json!({"fields": []}));
    };
    let fields: Vec<Value> = set
        .fields()
        .iter()
        .map(|f| {
            let comps: Vec<Component> = if f.is_vector() {
                Component::ALL.to_vec()
            } else {
                vec![Component::Magnitude]
            };
            let ranges: serde_json::Map<String, Value> = comps
                .iter()
                .map(|&c| (c.name().to_string(), json!(f.range(c).map(|(a, b)| [a, b]))))
                .collect();
            json!({
                "name": f.name,
                "location": f.location,
                "components": f.components,
                "unit": f.unit,
                "count": f.len(),
                "range": f.range(Component::Magnitude).map(|(a, b)| [a, b]),
                "ranges": if f.is_vector() { Value::Object(ranges) } else { Value::Null },
                "style": s.display.field_styles.get(&f.name),
            })
        })
        .collect();
    let r = &set.results;
    Ok(json!({
        "fields": fields,
        "time": r.time,
        "step": r.step,
        "iteration": r.iteration,
        "attributes": r.attrs,
        "colormaps": murmel_engine::colormap::all().iter().map(|m| json!({"id": m.id, "kind": m.kind})).collect::<Vec<_>>(),
        "shown": field_shown_json(s),
    }))
}

/// What the colour range of `field.style` spans.
#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum RangeKey {
    Field,
    Shown,
    Symmetric,
    Fixed,
    Steps,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FieldStyleInput {
    /// The field to style; left out, the field chosen now.
    #[serde(default)]
    field: Option<String>,
    /// Start again from the default style.
    #[serde(default)]
    reset: bool,
    #[serde(default)]
    mode: Option<FieldMode>,
    #[serde(default)]
    bands: Option<u32>,
    #[serde(default)]
    lines: Option<bool>,
    #[serde(default)]
    line_count: Option<u32>,
    /// A colour map id, or `auto`.
    #[serde(default)]
    map: Option<String>,
    #[serde(default)]
    reverse: Option<bool>,
    #[serde(default)]
    range: Option<RangeKey>,
    #[serde(default)]
    min: Option<f64>,
    #[serde(default)]
    max: Option<f64>,
}

fn field_style(input: Value, s: &mut Session) -> Run {
    let i: FieldStyleInput = parse(input)?;
    let set = need_fields(s)?;
    let name = match i
        .field
        .clone()
        .or_else(|| s.display.field.as_ref().map(|c| c.name.clone()))
    {
        Some(n) => n,
        None => {
            return Err(Diagnostic::new(
                "FIELD002",
                "no field is chosen; pass field, or colour by one first",
            ));
        }
    };
    if set.get(&name).is_none() {
        return Err(Diagnostic::new(
            "FIELD002",
            format!(
                "no field {name}; the open mesh has {}",
                set.names().join(", ")
            ),
        ));
    }
    let bad = |m: String| Err(Diagnostic::new("FIELD004", m));
    // Reset goes back to your default style.
    let mut st = if i.reset {
        crate::defaults::fresh(
            s,
            murmel_engine::defaults::Kind::FieldStyle,
            FieldStyle::default(),
        )
    } else {
        s.display
            .field_styles
            .get(&name)
            .cloned()
            .unwrap_or_default()
    };
    if let Some(m) = i.mode {
        st.mode = m;
    }
    if let Some(b) = i.bands {
        if !(field::MIN_BANDS..=field::MAX_BANDS).contains(&b) {
            return bad(format!(
                "bands {b} is not between {} and {}",
                field::MIN_BANDS,
                field::MAX_BANDS
            ));
        }
        st.bands = b;
    }
    if let Some(l) = i.lines {
        st.lines = l;
    }
    if let Some(n) = i.line_count {
        if !(1..=field::MAX_LINES).contains(&n) {
            return bad(format!(
                "line_count {n} is not between 1 and {}",
                field::MAX_LINES
            ));
        }
        st.line_count = n;
    }
    if let Some(m) = &i.map {
        if m == "auto" {
            st.map = None;
        } else if murmel_engine::colormap::get(m).is_some() {
            st.map = Some(m.clone());
        } else {
            return bad(format!(
                "no colour map {m}; there are auto, {}",
                murmel_engine::colormap::ids().join(", ")
            ));
        }
    }
    if let Some(r) = i.reverse {
        st.reverse = r;
    }
    let range = match (i.range, i.min.is_some() || i.max.is_some()) {
        (Some(r), _) => Some(r),
        (None, true) => Some(RangeKey::Fixed),
        (None, false) => None,
    };
    match range {
        Some(RangeKey::Field) => st.range = RangeMode::Field,
        Some(RangeKey::Shown) => st.range = RangeMode::Shown,
        Some(RangeKey::Symmetric) => st.range = RangeMode::Symmetric,
        Some(RangeKey::Steps) => st.range = RangeMode::Steps,
        Some(RangeKey::Fixed) => {
            // A bound left out keeps the range shown now (or the field's).
            let now = if s.display.field.as_ref().is_some_and(|c| c.name == name) {
                s.field_range()
            } else {
                None
            }
            .or_else(|| set.get(&name).and_then(|f| f.range(Component::Magnitude)));
            let (min, max) = match (i.min.or(now.map(|r| r.0)), i.max.or(now.map(|r| r.1))) {
                (Some(a), Some(b)) => (a, b),
                _ => return bad("give min and max of the fixed range".into()),
            };
            if !(min.is_finite() && max.is_finite() && min < max) {
                return bad(format!(
                    "the fixed range {min} to {max} needs finite min < max"
                ));
            }
            st.range = RangeMode::Fixed { min, max };
        }
        None => {}
    }
    s.display.field_styles.insert(name.clone(), st);
    // The style is drawn by the GPU from uniforms; the surface stays.
    // Only range mode shown needs the drawn range, which every build
    // keeps.
    let mut out = field_shown_json(s);
    if out.is_null() {
        out = json!({"field": name, "style": s.display.field_styles.get(&name), "shown": false});
    }
    Ok(out)
}

// ---- journal ------------------------------------------------------------

/// The tools whose calls are steps of the journal: they change the camera
/// or the display (UI spec: "Ctrl + Z, Ctrl + Shift + Z: undo, redo
/// (camera and display)"). Every other tool is in `NOT_JOURNALED` with
/// the reason (a test checks).
pub const JOURNALED: &[&str] = &[
    "view.set_camera",
    "export.restore_view",
    "view.orbit",
    "view.move6",
    "view.pan",
    "view.zoom",
    "view.zoom_box",
    "view.fit",
    "view.standard",
    "view.rotate",
    "views.save",
    "views.go",
    "feature.go",
    "zone.go",
    "heal.go",
    "solid.set",
    "solid.clear",
    "views.rename",
    "views.delete",
    "display.render_mode",
    "display.color_by",
    "display.explode",
    "display.threshold",
    "field.style",
    "display.set_unit",
    "slice.set",
    "slice.rotate",
    "slice.clear",
    "iso.set",
    "iso.clear",
    "arrows.set",
    "arrows.clear",
    "stream.set",
    "stream.clear",
    "ride.set",
    "ride.stop",
    "ride.keep",
    "ride.object",
    "ride.clear",
    "route.set",
    "route.point",
    "route.shape",
    "route.load",
    "route.record",
    "route.clear",
    "surface.set",
    "surface.clear",
    "parcels.open",
    "parcels.set",
    "parcels.clear",
    "particles.set",
    "devices.open",
    "devices.set",
    "devices.clear",
    "region.set",
    "region.clear",
    "display.mesh_look",
    "display.handles",
    "geometry.set",
    "geometry.surface",
    "geometry.add",
    "geometry.remove",
    "cutout.set",
    "cutout.clear",
    "datum.set",
    "datum.clear",
    "liquid.set",
    "liquid.clear",
    "gas.set",
    "gas.clear",
    "display.set_color",
    "display.opacity",
    "render.set",
    "render.material",
    "display.color_switch",
    "display.sides",
    "display.visibility",
    "clip.set",
    "clip.rotate",
    "clip.clear",
    "measure.add",
    "measure.rename",
    "measure.remove",
    "probe.add",
];

/// Tools that make no step, and why.
pub const NOT_JOURNALED: &[(&str, &str)] = &[
    ("system.info", READS_ONLY),
    ("geometry.list", READS_ONLY),
    ("porous.status", READS_ONLY),
    (
        "particles.open",
        "the particles are a file's content, not the display; particles.set is undone",
    ),
    (
        "particles.clear",
        "the particles are a file's content, not the display; open the file again",
    ),
    ("render.status", READS_ONLY),
    (
        "porous.new",
        "the structure is a file's content, not the display; porous.save keeps a version",
    ),
    (
        "porous.open",
        "the structure is a file's content, not the display; porous.save keeps a version",
    ),
    (
        "porous.set",
        "the structure is a file's content, not the display; porous.save keeps a version",
    ),
    (
        "porous.grade",
        "the structure is a file's content, not the display; porous.save keeps a version",
    ),
    (
        "porous.house",
        "the structure is a file's content, not the display; porous.unhouse takes it out again",
    ),
    (
        "porous.unhouse",
        "the structure is a file's content, not the display; porous.save keeps a version",
    ),
    ("porous.save", "writes a file; the view stays as it is"),
    (
        "porous.surface",
        "writes a file; the geometry or mesh it shows is undone by its own tool",
    ),
    (
        "porous.close",
        "the structure is a file's content, not the display; porous.save keeps a version",
    ),
    ("cutout.list", READS_ONLY),
    ("datum.list", READS_ONLY),
    ("system.commands", READS_ONLY),
    ("diag.codes", READS_ONLY),
    ("mesh.open", "a new mesh starts a new journal"),
    ("mesh.close", "closing the mesh ends its journal"),
    ("mesh.info", READS_ONLY),
    ("view.get_camera", READS_ONLY),
    ("views.list", READS_ONLY),
    (
        "view.screenshot",
        "writes a file; a mesh or view it is given is for the picture",
    ),
    ("export.image", "writes a file; the view stays as it is"),
    ("export.pdf", "writes a file; the view stays as it is"),
    ("export.preset_save", "settings are files, not undone"),
    ("export.preset_list", READS_ONLY),
    ("export.preview", READS_ONLY),
    ("export.preset_delete", "settings are files, not undone"),
    ("settings.set_page", "settings are files, not undone"),
    (
        "export.movie",
        "writes files; the camera and the clip planes go back as they were",
    ),
    (
        "select.item",
        "the selection is not undone, as in CAD tools",
    ),
    (
        "select.pick",
        "the selection is not undone, as in CAD tools",
    ),
    (
        "select.clear",
        "the selection is not undone, as in CAD tools",
    ),
    (
        "select.filter",
        "a mode of picking, not a change of the view",
    ),
    ("field.list", READS_ONLY),
    (
        "field.derive",
        "adds or removes a field of the result; the view stays as it is",
    ),
    ("field.catalogue", READS_ONLY),
    (
        "field.foehn_derive",
        "adds fields of the result from FoehnCraft's file; the view stays as it is",
    ),
    (
        "field.calculate",
        "adds or removes a field of the result; the view stays as it is",
    ),
    (
        "schlieren.set",
        "adds a field of the result, as field.derive does, and colours by it",
    ),
    (
        "schlieren.clear",
        "removes a field of the result, as field.derive does",
    ),
    ("inspect.at", READS_ONLY),
    ("inspect.quality", READS_ONLY),
    ("inspect.item", READS_ONLY),
    ("settings.get", READS_ONLY),
    ("settings.set_theme", "settings are files, not undone"),
    ("settings.set_colors", "settings are files, not undone"),
    (
        "settings.patch_colors",
        "the memory of patch colours is a file, not undone",
    ),
    ("settings.set_view_cube", "settings are files, not undone"),
    ("settings.set_spacemouse", "settings are files, not undone"),
    ("spacemouse.status", READS_ONLY),
    (
        "spacemouse.reconnect",
        "connects the device again; the view stays as it is",
    ),
    ("settings.set_agents", "settings are files, not undone"),
    ("settings.set_memory", "settings are files, not undone"),
    ("settings.set_bindings", "settings are files, not undone"),
    ("settings.set_keys", "settings are files, not undone"),
    ("settings.set_default", "settings are files, not undone"),
    ("settings.reset_default", "settings are files, not undone"),
    ("settings.keep_formula", "settings are files, not undone"),
    ("settings.forget_formula", "settings are files, not undone"),
    ("journal.undo", "walks the journal"),
    ("journal.redo", "walks the journal"),
    ("journal.group", "groups the steps"),
    ("journal.list", READS_ONLY),
    ("recent.list", READS_ONLY),
    ("search.history", READS_ONLY),
    (
        "search.clear_history",
        "the palette's history is a file, not undone",
    ),
    ("help.get", READS_ONLY),
    ("settings.set_help", "settings are files, not undone"),
    ("settings.set_tree", "settings are files, not undone"),
    ("settings.set_units", "settings are files, not undone"),
    ("settings.carry_over", "settings are files, not undone"),
    ("settings.set_busy", "settings are files, not undone"),
    ("settings.set_chat", "settings are files, not undone"),
    (
        "chat.send",
        "a chat is not undone; each call of the assistant is a step of its own",
    ),
    ("chat.stop", "a chat is not undone"),
    ("chat.new", "a chat is not undone"),
    ("chat.select", "a chat is not undone"),
    (
        "chat.answer",
        "a chat is not undone; the call it allows is a step of its own",
    ),
    ("chat.list", READS_ONLY),
    ("chat.show", READS_ONLY),
    ("chat.models", READS_ONLY),
    (
        "chat.set_key",
        "keys live in the system's keychain, not undone",
    ),
    (
        "chat.forget_key",
        "keys live in the system's keychain, not undone",
    ),
    (
        "chat.allow_read",
        "the list of folders the chat may read is a file, not undone",
    ),
    (
        "chat.set_project",
        "where the chat works, not the model or the view",
    ),
    (
        "chat.forget_read",
        "the list of folders the chat may read is a file, not undone",
    ),
    (
        "recent.clear",
        "the list of recent files is a file, not undone",
    ),
    ("session.save", "writes a file; the view stays as it is"),
    ("session.load", "a loaded session starts a new journal"),
    ("measure.snap", READS_ONLY),
    ("measure.list", READS_ONLY),
    ("probe.at", READS_ONLY),
    ("probe.history", READS_ONLY),
    ("probe.export", "writes a file; the view stays as it is"),
    ("slice.export", "writes a file; the view stays as it is"),
    ("route.save", "writes a file; the view stays as it is"),
    ("region.list", READS_ONLY),
    ("blocks.make", "writes a file; the view stays as it is"),
    (
        "series.open",
        "opens files of a run; the view stays as it is",
    ),
    (
        "series.go",
        "shows another time step of the run; the view stays as it is",
    ),
    ("series.play", "how the window plays the series, not a view"),
    (
        "ride.go",
        "flies the view along the ride; ride.end puts the view before it back",
    ),
    (
        "ride.play",
        "flies the view along the ride; ride.end puts the view before it back",
    ),
    (
        "ride.look",
        "turns the head during the ride; ride.end puts the view before it back",
    ),
    ("ride.end", "puts the view before the ride back"),
    ("series.range", READS_ONLY),
    (
        "charts.open",
        "opens the tables of a run; the view stays as it is",
    ),
    (
        "charts.show",
        "how the window's chart panel shows, not a view",
    ),
    ("charts.data", READS_ONLY),
    ("charts.export", "writes a file; the view stays as it is"),
    ("stats.at", READS_ONLY),
    (
        "runs.open",
        "opens the tables of a run; the view stays as it is",
    ),
    ("runs.close", "the runs of the monitor are not a view"),
    ("runs.set", "the runs of the monitor are not a view"),
    ("runs.plot", "how the Run monitor plots, not a view"),
    (
        "runs.refresh",
        "reads what the runs appended; the view stays as it is",
    ),
    ("runs.data", READS_ONLY),
    ("runs.export", "writes a file; the view stays as it is"),
    ("patch.list", READS_ONLY),
    ("patch.at", READS_ONLY),
    ("patch.preview", READS_ONLY),
    ("patch.select_plane", PATCH_EDIT),
    ("patch.grow", PATCH_EDIT),
    ("patch.select_normal", PATCH_EDIT),
    ("patch.select_box", PATCH_EDIT),
    ("patch.brush", PATCH_EDIT),
    ("patch.rename", PATCH_EDIT),
    ("patch.set_role", PATCH_EDIT),
    ("patch.merge", PATCH_EDIT),
    ("patch.clear", PATCH_EDIT),
    ("patch.rest", PATCH_EDIT),
    ("patch.load", PATCH_EDIT),
    ("patch.undo", "walks the patch editor's own history"),
    ("patch.save", "writes a file; the view stays as it is"),
    ("patch.export_stl", "writes files; the view stays as it is"),
    ("prepare.status", READS_ONLY),
    ("heal.check", READS_ONLY),
    ("heal.repair", PATCH_EDIT),
    ("prepare.auto", PATCH_EDIT),
    (
        "prepare.undo",
        "walks the Prepare for meshing panel's own history",
    ),
    (
        "prepare.redo",
        "walks the Prepare for meshing panel's own history",
    ),
    ("prepare.save", "writes a file; the view stays as it is"),
    (
        "prepare.set_unit",
        "names the unit of the numbers; the model stays as it is",
    ),
    ("step.status", READS_ONLY),
    (
        "step.set_resolution",
        "cuts the CAD faces again: the Prepare for meshing panel's own history steps it back (prepare.undo)",
    ),
    ("flow.status", READS_ONLY),
    ("flow.find", READS_ONLY),
    ("flow.at", READS_ONLY),
    ("flow.propose", FLOW_EDIT),
    ("flow.mark", FLOW_EDIT),
    ("flow.edit", FLOW_EDIT),
    ("flow.remove", FLOW_EDIT),
    ("flow.inside", FLOW_EDIT),
    ("flow.parts", FLOW_EDIT),
    ("flow.gap", FLOW_EDIT),
    ("flow.space", FLOW_EDIT),
    ("flow.solid", FLOW_EDIT),
    ("flow.use", FLOW_EDIT),
    ("flow.load", FLOW_EDIT),
    ("flow.save", "writes a file; the view stays as it is"),
    ("edge.detect", LINES_EDIT),
    ("edge.propose", LINES_EDIT),
    ("edge.set", LINES_EDIT),
    ("edge.list", READS_ONLY),
    ("feature.small", LINES_EDIT),
    (
        "edge.preview",
        "a preview while the slider moves: edge.detect or edge.propose stores the lines",
    ),
    ("edge.hover", "the line under the pointer: never undone"),
    ("edge.select", "the selection of lines is never undone"),
    (
        "edge.show",
        "shows or hides a class of lines while the panel works; not a step of the picture",
    ),
    ("block.open", BLOCKING),
    ("block.save", "writes a file; the view stays as it is"),
    ("block.close", BLOCKING),
    ("block.info", READS_ONLY),
    ("block.check", READS_ONLY),
    ("block.select", "the selection is never undone"),
    ("block.pick", "the selection is never undone"),
    (
        "block.filter",
        "what a click picks: a setting of the editor, not a step of the picture",
    ),
    ("block.look", BLOCKING),
    ("block.new", BLOCKING),
    ("block.add_vertex", BLOCK_EDIT),
    ("block.move_vertex", BLOCK_EDIT),
    ("block.remove_vertex", BLOCK_EDIT),
    ("block.weld_vertices", BLOCK_EDIT),
    ("block.set_tie", BLOCK_EDIT),
    ("block.undo", "walks the Blocking editor's own history"),
    ("block.redo", "walks the Blocking editor's own history"),
    (
        "block.tool",
        "the tool the pointer works with: a setting of the editor, not a step of the picture",
    ),
    ("block.hover", "the item under the pointer: never undone"),
    ("block.add_block", BLOCK_EDIT),
    ("block.grow", BLOCK_EDIT),
    ("block.section", BLOCK_EDIT),
    ("block.extrude", BLOCK_EDIT),
    ("block.split_block", BLOCK_EDIT),
    ("block.connect", BLOCK_EDIT),
    ("block.fill_gap", BLOCK_EDIT),
    ("block.weld_faces", BLOCK_EDIT),
    ("block.remove_block", BLOCK_EDIT),
    ("block.delete", BLOCK_EDIT),
    ("block.set_count", BLOCK_EDIT),
    ("block.change", BLOCK_EDIT),
    (
        "block.ring",
        "the corners picked for the next block: a setting of the editor, not a step of the picture",
    ),
    ("zone.list", READS_ONLY),
    ("zone.set", LINES_EDIT),
    (
        "zone.show",
        "shows or hides the problem zones while the panel works; not a step of the picture",
    ),
];

/// The reason in `NOT_JOURNALED` of the Blocking editor's opening and
/// look: the blocking is a document with its own file, not a step of the
/// view.
const BLOCKING: &str = "the blocking is a document of the Blocking editor, not a step of the view";

/// The reason in `NOT_JOURNALED` of an edit of the blocking: the Blocking
/// editor keeps its own history (BE-07, stage M2).
const BLOCK_EDIT: &str =
    "an edit of the blocking: the Blocking editor's own history steps it back (block.undo)";

/// The reason in `NOT_JOURNALED` of an edit of the feature lines: they
/// share the Prepare for meshing panel's own history (prepare.undo).
const LINES_EDIT: &str = "an edit of the feature lines: the Prepare for meshing panel's own history steps it back (prepare.undo)";

/// The reason in `NOT_JOURNALED` of a choice for the flow space: the same
/// history.
const FLOW_EDIT: &str = "a choice for the flow space: the Prepare for meshing panel's own history steps it back (prepare.undo)";

/// The reason in `NOT_JOURNALED` of a patch edit: the patch editor
/// keeps its own history (the maintainer's card 4 of 2026-11-29).
const PATCH_EDIT: &str = "a patch edit: the patch editor's own history steps it back (patch.undo)";

/// The reason in `NOT_JOURNALED` of a tool that changes nothing: no file,
/// no camera, no display, no selection.
pub const READS_ONLY: &str = "reads only";

/// The tool only reads (the MCP server marks it read-only and idempotent).
pub fn reads_only(id: &str) -> bool {
    NOT_JOURNALED
        .iter()
        .any(|(t, why)| *t == id && *why == READS_ONLY)
}

pub(crate) fn journaled(id: &str) -> bool {
    JOURNALED.contains(&id)
}

fn journal_json(s: &Session) -> Value {
    json!({"undo": s.journal.undo.len(), "redo": s.journal.redo.len()})
}

fn journal_undo(_: Value, s: &mut Session) -> Run {
    let undone = s.undo();
    let mut out = journal_json(s);
    out["undone"] = json!(undone);
    out["camera"] = camera_json(s);
    Ok(out)
}

fn journal_redo(_: Value, s: &mut Session) -> Run {
    let redone = s.redo();
    let mut out = journal_json(s);
    out["redone"] = json!(redone);
    out["camera"] = camera_json(s);
    Ok(out)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Group {
    open: bool,
}

fn journal_group(input: Value, s: &mut Session) -> Run {
    let i: Group = parse(input)?;
    s.journal.group(i.open);
    // The Blocking editor's own history groups the same gesture: one
    // drag is one step there too (BE-07).
    if let Some(b) = s.blocking.as_mut() {
        b.history.group(i.open);
    }
    Ok(json!({"open": s.journal.group_open()}))
}

fn recent_list(_: Value, s: &mut Session) -> Run {
    let files = s
        .config_dir
        .as_deref()
        .map(murmel_engine::recent::load)
        .unwrap_or_default();
    let files: Vec<Value> = files
        .iter()
        .map(|e| {
            json!({
                "path": e.path,
                "kind": e.kind,
                "origin": e.origin,
                "imported": e.imported,
                "exists": e.path.exists(),
            })
        })
        .collect();
    Ok(json!({ "files": files }))
}

fn recent_clear(_: Value, s: &mut Session) -> Run {
    let dir = config_dir(s)?;
    let path = murmel_engine::recent::save(&dir, &[]).map_err(|e| Diagnostic::new("SET001", e))?;
    Ok(json!({ "files": [path] }))
}

fn search_history(_: Value, s: &mut Session) -> Run {
    let h = s
        .config_dir
        .as_deref()
        .map(murmel_engine::search_history::load)
        .unwrap_or_default();
    Ok(json!({ "lines": h.lines, "used": h.used }))
}

fn search_clear_history(_: Value, s: &mut Session) -> Run {
    let dir = config_dir(s)?;
    let path = murmel_engine::search_history::save(&dir, &Default::default())
        .map_err(|e| Diagnostic::new("SET001", e))?;
    Ok(json!({ "files": [path] }))
}

fn journal_list(_: Value, s: &mut Session) -> Run {
    let tools = |v: &[murmel_engine::journal::Step]| -> Vec<String> {
        v.iter().map(|st| st.tool.clone()).collect()
    };
    Ok(json!({
        "undo": tools(&s.journal.undo),
        "redo": tools(&s.journal.redo),
        "group_open": s.journal.group_open(),
        "max_steps": murmel_engine::journal::MAX_STEPS,
    }))
}

// ---- the catalogue ------------------------------------------------------

pub static TOOLS: &[Tool] = &[
    Tool {
        id: "system.info",
        version: 1,
        action: Action::Read,
        label_key: "tool-system-info",
        summary: "Version and platform of this build.",
        outputs: &[],
        reads: &[],
        input_schema: no_input,
        run: system_info,
    },
    Tool {
        id: "system.commands",
        version: 1,
        action: Action::Read,
        label_key: "tool-system-commands",
        summary: "The catalogue of every tool with its input schema.",
        outputs: &[],
        reads: &[],
        input_schema: no_input,
        run: |_, _| Ok(crate::catalogue()),
    },
    Tool {
        id: "diag.codes",
        version: 1,
        action: Action::Read,
        label_key: "tool-diag-codes",
        summary: "The diagnostic codes with their severity, meaning and fix.",
        outputs: &[],
        reads: &[],
        input_schema: no_input,
        run: diag_codes,
    },
    Tool {
        id: "mesh.open",
        version: 9,
        action: Action::Read,
        label_key: "tool-mesh-open",
        summary: "Load a mesh and the mesh-evidence.json beside it, replace the open mesh and fit the view; returns counts, zones, patches, the fields read with it and the files read. `path` is a KoflCraft mesh (foehncraft.vtu with its cell and point data as fields, or foehncraft.vtkhdf), a FoehnCraft result (.vtkhdf: mesh and fields in one HDF5 file) or a blocked .vtkhdf of MurmelCraft; it also imports the files of other tools: an OpenFOAM mesh (a case, constant or polyMesh folder, a .foam file in the case or a polyMesh file; ascii, binary, gzip) a Fluent .msh (ASCII or binary, 3D, any cells including polyhedra: each face zone that is not interior a patch, its role from its zone type or name, the cell zones as zones; `metadata` has fluent_format and fluent_zone_type.<patch>; baffles and periodic zones open with the warning MESH030, a 2D or Gmsh .msh is refused with MESH029), a VTK .vtu or .vtkhdf, a STEP file (.step, .stp: AP203, AP214 or AP242; its CAD faces cut into triangles at `resolution`, in metres, one patch per body with its CAD name and colour; `step` has the facts step.status gives, `metadata` step_name, step_sha256, step_unit, step_system and step_resolution; parts that could not be read or cut open with the warning MESH031, faces coarser than asked with MESH032, a file that is no STEP file or gives no face is refused with MESH033 and a resolution that cannot be used with MESH034), a flow space file (.flow.toml, KoflCraft's and MurmelCraft's: the choices of the flow.* tools; the STEP file it names must lie in the same folder and be unchanged, else MESH035; opens as the flow space with its openings and walls as patches, or as the part with the warning MESH036 when its openings do not close a space; `resolution` is the file's own), or an STL surface (.stl, ASCII or binary: corners at the same point welded, each named solid a patch, a binary file the patch surface; the facets keep the file's order, and `metadata` has stl_format, stl_name and stl_sha256). MurmelCraft's surface file (a .vtkhdf PolyData with a patch per facet, docs/surface-file.md) opens as the same surface with its patches. A surface that is not closed, not manifold, wound both ways, of no positive volume, in several pieces or with degenerate facets opens anyway, with warnings MESH022 to MESH027. The result says `format` (vtu, vtkhdf, openfoam, stl, step, fluent), `origin` (the tool that wrote it, from the marks in the file: koflcraft, foehncraft, murmelcraft, openfoam, vtk, stl, step, fluent) and `imported` (true for a polyMesh, KoflCraft's export too, an STL, a STEP file, a Fluent mesh, and a VTK file none of our tools wrote). The files are checked with BLAKE3 (`hash`, the key of each file's digest), or with SHA-256 when the evidence beside them is KoflCraft's format 1.0. In the window the digests are taken after the mesh opens: until they are, `validity` is `checking` and `digest` and the files' digests are empty. `mode` fit (the default) opens the mesh whole when it fits the memory budget (settings.set_memory) and a blocked VTKHDF file (murmel blocks make) that does not as an overview: its boundary only, each cell field on it as the value of the cell behind each face, and `overview` (cells, blocks, memory a whole read needs); whole reads it whole whatever it needs; overview asks for the overview.",
        outputs: &[],
        reads: &["path"],
        input_schema: || {
            object(
                json!({
                    "path": {"type": "string", "description": "A KoflCraft mesh or FoehnCraft result (.vtu, .vtkhdf), or a MurmelCraft surface file (.vtkhdf); also imports an OpenFOAM case, constant or polyMesh folder (or a .foam file in the case), VTK files of other tools, CAD models (.step, .stp) and STL surfaces (.stl)"},
                    "mode": {"type": "string", "enum": ["fit", "whole", "overview"], "description": "fit (default): whole within the memory budget, else an overview of a blocked VTKHDF file; whole; overview"},
                    "resolution": crate::step::resolution_schema("how finely the faces of a STEP file are cut into triangles: a preset, or own values in metres and degrees; default the one saved as your default (settings.set_default, kind step), else normal. Other files take no notice of it")
                }),
                &["path"],
            )
        },
        run: mesh_open,
    },
    Tool {
        id: "mesh.close",
        version: 1,
        action: Action::Read,
        label_key: "tool-mesh-close",
        summary: "Drop the open mesh from the session.",
        outputs: &[],
        reads: &[],
        input_schema: no_input,
        run: mesh_close,
    },
    Tool {
        id: "mesh.info",
        version: 1,
        action: Action::Read,
        label_key: "tool-mesh-info",
        summary: "Counts, zones, patches, metadata and evidence of the open mesh.",
        outputs: &[],
        reads: &[],
        input_schema: no_input,
        run: mesh_info,
    },
    Tool {
        id: "view.get_camera",
        version: 1,
        action: Action::Read,
        label_key: "tool-view-get-camera",
        summary: "The camera: target, distance, yaw, pitch, roll, the cube view it looks along, projection, eye and viewport.",
        outputs: &[],
        reads: &[],
        input_schema: no_input,
        run: view_get,
    },
    Tool {
        id: "view.set_camera",
        version: 1,
        action: Action::Read,
        label_key: "tool-view-set-camera",
        summary: "Set any of target, distance, yaw, pitch, roll, projection, field of view and viewport size.",
        outputs: &[],
        reads: &[],
        input_schema: || {
            object(
                json!({
                    "target": {"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3},
                    "distance": {"type": "number", "exclusiveMinimum": 0},
                    "yaw_deg": {"type": "number"},
                    "pitch_deg": {"type": "number", "minimum": -90, "maximum": 90},
                    "roll_deg": {"type": "number"},
                    "projection": {"enum": ["orthographic", "perspective", "perspective_ortho_faces"]},
                    "fov_deg": {"type": "number", "minimum": 1, "maximum": 120},
                    "viewport": {"type": "array", "items": {"type": "number", "minimum": 1}, "minItems": 2, "maxItems": 2}
                }),
                &[],
            )
        },
        run: view_set,
    },
    Tool {
        id: "view.orbit",
        version: 3,
        action: Action::Read,
        label_key: "tool-view-orbit",
        summary: "Turn the camera (yaw) and tilt it (pitch), in degrees, about the target or about a world point pivot (the window passes the point under the cursor, or the centre of the shown faces over empty space). The tilt is about the screen right axis; style says what the turn is about: free (when left out, unless the mouse is set to turntable) the up axis, with no stop at the poles (upside down, the turn is reversed); screen_at_press the screen's up axis as it was when the drag began; nearest_axis the model axis (X, Y or Z) nearest to the screen's up at that moment; trackball the screen's up axis as it is at every step; turntable the up axis, the tilt stopping at the poles. axis (screen_at_press, nearest_axis) gives the axis of a drag under way, left out it is taken from the view now; upside_down (free) keeps the turn direction a drag started with.",
        outputs: &[],
        reads: &[],
        input_schema: || {
            object(
                json!({
                    "yaw_deg": {"type": "number"},
                    "pitch_deg": {"type": "number"},
                    "pivot": {"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3},
                    "style": {"enum": OrbitStyle::ALL.map(OrbitStyle::key)},
                    "axis": {"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3},
                    "upside_down": {"type": "boolean"}
                }),
                &[],
            )
        },
        run: view_orbit,
    },
    Tool {
        id: "view.pan",
        version: 1,
        action: Action::Read,
        label_key: "tool-view-pan",
        summary: "Move the view by a drag in pixels (x right, y down); the scene follows the pointer.",
        outputs: &[],
        reads: &[],
        input_schema: || {
            object(
                json!({"dx_px": {"type": "number"}, "dy_px": {"type": "number"}}),
                &[],
            )
        },
        run: view_pan,
    },
    Tool {
        id: "view.zoom",
        version: 1,
        action: Action::Read,
        label_key: "tool-view-zoom",
        summary: "Scale the camera distance by factor (below 1 zooms in), keeping the point under cursor_ndc (-1..1, y up) in place.",
        outputs: &[],
        reads: &[],
        input_schema: || {
            object(
                json!({
                    "factor": {"type": "number", "exclusiveMinimum": 0},
                    "cursor_ndc": {"type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2}
                }),
                &["factor"],
            )
        },
        run: view_zoom,
    },
    Tool {
        id: "view.zoom_box",
        version: 1,
        action: Action::Read,
        label_key: "tool-view-zoom-box",
        summary: "Rubber-band zoom: the box between the corners from_ndc and to_ndc (-1..1, y up, in either order) moves to the centre and fills the view, kept whole. In perspective it zooms at the depth of the mesh inside the box (returned as surface_point), else at the target's depth. Returns the camera and the distance factor.",
        outputs: &[],
        reads: &[],
        input_schema: || {
            let corner =
                json!({"type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2});
            object(
                json!({ "from_ndc": corner.clone(), "to_ndc": corner }),
                &["from_ndc", "to_ndc"],
            )
        },
        run: view_zoom_box,
    },
    Tool {
        id: "view.fit",
        version: 1,
        action: Action::Read,
        label_key: "tool-view-fit",
        summary: "Frame the faces shown, or the shown faces of one item (mesh, zone:<name>, kind:<cell type>, patch:<name>), from the current direction; without a mesh, the porous structure shown (porous.new).",
        outputs: &[],
        reads: &[],
        input_schema: || object(json!({"item": {"type": "string"}}), &[]),
        run: view_fit,
    },
    Tool {
        id: "view.standard",
        version: 1,
        action: Action::Read,
        label_key: "tool-view-standard",
        summary: "Go to one of the 26 view-cube views (faces like front, edges like front_top, corners like front_right_top; parts in any order), iso or home, and fit; the roll is reset, and face views snap to orthographic in perspective_ortho_faces.",
        outputs: &[],
        reads: &[],
        input_schema: || object(json!({"view": {"enum": StandardView::names()}}), &["view"]),
        run: view_standard,
    },
    Tool {
        id: "view.rotate",
        version: 1,
        action: Action::Read,
        label_key: "tool-view-rotate",
        summary: "Rotate the scene by deg degrees about a screen axis (x right, y up, z towards the viewer; right-hand rule, so +90 about z turns it counter-clockwise on screen). The view cube's roll arrows send z ±90.",
        outputs: &[],
        reads: &[],
        input_schema: || {
            object(
                json!({"axis": {"enum": ["x", "y", "z"]}, "deg": {"type": "number"}}),
                &["axis", "deg"],
            )
        },
        run: view_rotate,
    },
    Tool {
        id: "views.save",
        version: 1,
        action: Action::Read,
        label_key: "tool-views-save",
        summary: "Save the camera as a named view (a bookmark in the model tree); name left out takes the first free \"View N\", a name that exists gets the current camera. Saved views go into session files; opening another mesh drops them.",
        outputs: &[],
        reads: &[],
        input_schema: || {
            object(
                json!({"name": {"type": "string", "minLength": 1, "maxLength": VIEW_NAME_MAX}}),
                &[],
            )
        },
        run: views_save,
    },
    Tool {
        id: "views.go",
        version: 1,
        action: Action::Read,
        label_key: "tool-views-go",
        summary: "Go to a saved view: its target, distance, angles, roll and projection (the window flies there).",
        outputs: &[],
        reads: &[],
        input_schema: || object(json!({"name": {"type": "string"}}), &["name"]),
        run: views_go,
    },
    Tool {
        id: "views.rename",
        version: 1,
        action: Action::Read,
        label_key: "tool-views-rename",
        summary: "Rename a saved view; the new name must be free.",
        outputs: &[],
        reads: &[],
        input_schema: || {
            object(
                json!({"name": {"type": "string"}, "to": {"type": "string", "minLength": 1, "maxLength": VIEW_NAME_MAX}}),
                &["name", "to"],
            )
        },
        run: views_rename,
    },
    Tool {
        id: "views.delete",
        version: 1,
        action: Action::Read,
        label_key: "tool-views-delete",
        summary: "Delete a saved view (undo brings it back).",
        outputs: &[],
        reads: &[],
        input_schema: || object(json!({"name": {"type": "string"}}), &["name"]),
        run: views_delete,
    },
    Tool {
        id: "views.list",
        version: 1,
        action: Action::Read,
        label_key: "tool-views-list",
        summary: "The saved views, in the order they were saved, with their cameras.",
        outputs: &[],
        reads: &[],
        input_schema: no_input,
        run: views_list,
    },
    Tool {
        id: "view.screenshot",
        version: 1,
        action: Action::WriteFiles,
        label_key: "tool-view-screenshot",
        summary: "Render the current view offscreen (wgpu) to a PNG at path; mesh and view set up the session first for one-shot use.",
        outputs: &["path"],
        reads: &["mesh"],
        input_schema: || {
            object(
                json!({
                    "path": {"type": "string"},
                    "width": {"type": "integer", "minimum": 1, "maximum": 8192, "default": 1280},
                    "height": {"type": "integer", "minimum": 1, "maximum": 8192, "default": 800},
                    "mesh": {"type": "string"},
                    "view": {"enum": StandardView::names()},
                    "theme": {"enum": ["dark", "light", "system"]}
                }),
                &["path"],
            )
        },
        run: view_screenshot,
    },
    Tool {
        id: "export.image",
        version: 1,
        action: Action::WriteFiles,
        label_key: "tool-export-image",
        summary: "Export the view as a picture at path (PNG, JPEG, TIFF or WebP by its extension, the recipe kept in the file) for reports and posters: the viewport's size times scale (or width and height in pixels), lines, legend and text grown with the scale so the picture looks like the window, the colour legend (top left) and the axis triad (bottom left) each optional, the background transparent if asked, the resolution (dpi) stored for print.",
        outputs: &["path"],
        reads: &["logo"],
        input_schema: crate::export::export_image_schema,
        run: crate::export::export_image,
    },
    Tool {
        id: "export.preset_save",
        version: 1,
        action: Action::WriteFiles,
        label_key: "tool-export-preset-save",
        summary: "Keep a named export look (name, values: export.image's size, background, colours, overlays, theme, dpi, line width) in settings.toml as [export_presets.<name>]; export.image and export.movie take it with preset, laid over your defaults and under the call's own values. A preset of the same name is replaced; at most 64.",
        outputs: &[],
        reads: &[],
        input_schema: crate::export::preset_save_schema,
        run: crate::export::export_preset_save,
    },
    Tool {
        id: "export.preset_list",
        version: 1,
        action: Action::Read,
        label_key: "tool-export-preset-list",
        summary: "List your export presets with the values each sets.",
        outputs: &[],
        reads: &[],
        input_schema: crate::export::preset_list_schema,
        run: crate::export::export_preset_list,
    },
    Tool {
        id: "export.preset_delete",
        version: 1,
        action: Action::WriteFiles,
        label_key: "tool-export-preset-delete",
        summary: "Delete one of your export presets, by name (EXPORT009 when there is none). Writes settings.toml.",
        outputs: &[],
        reads: &[],
        input_schema: crate::export::preset_delete_schema,
        run: crate::export::export_preset_delete,
    },
    Tool {
        id: "export.preview",
        version: 1,
        action: Action::Read,
        label_key: "tool-export-preview",
        summary: "A small picture (max_side pixels, 320 by default) of what export.image would write with the same look: the view, background, legend, texts, logo and watermark scaled down with the picture, as a PNG in base64 (png_base64), with the full picture's size. Print size and supersampling are left out. Writes nothing.",
        outputs: &[],
        reads: &["logo"],
        input_schema: crate::export::preview_schema,
        run: crate::export::export_preview,
    },
    Tool {
        id: "export.restore_view",
        version: 1,
        action: Action::Read,
        label_key: "tool-export-restore-view",
        summary: "Bring back the view a picture was exported with (camera target, distance, angles, roll, projection, field of view) from the recipe MurmelCraft keeps in its PNG, JPEG, TIFF or WebP file, and give the picture's look (export.image's values; the logo by file name only, pick it again), the mesh's file name and whether it is the mesh open now. EXPORT011 when the file holds no recipe.",
        outputs: &[],
        reads: &["path"],
        input_schema: crate::export::restore_view_schema,
        run: crate::export::export_restore_view,
    },
    Tool {
        id: "export.pdf",
        version: 1,
        action: Action::WriteFiles,
        label_key: "tool-export-pdf",
        summary: "Export the view as a one-page PDF at path for reports and for print: the view rendered to fill the page inside its margins (with the legend and axes of export.image, and the time of an open series), and above it a title (the mesh's file name unless given) and a line naming MurmelCraft, the date and the file. paper, orientation, margin_mm, header, dpi and theme come from [page] in settings.toml (settings.set_page: A4 landscape, 12 mm, header, 200 dpi, light) unless given. A page that would need more than the renderer's largest picture gets a lower resolution (dpi in the result). The text is Helvetica; characters outside Latin-1 print as ?.",
        outputs: &["path"],
        reads: &[],
        input_schema: crate::pdf::export_pdf_schema,
        run: crate::pdf::export_pdf,
    },
    Tool {
        id: "export.movie",
        version: 1,
        action: Action::WriteFiles,
        label_key: "tool-export-movie",
        summary: "Export a movie at path (.mp4, .gif, or a folder of PNG frames) with the look of export.image (size, scale, legend, axes, lines): the camera turning about its target (orbit; a whole turn loops), a clip plane sweeping through the mesh (clip), or a flight through saved views that eases into each and holds there (views). MP4 is H.264 made by the ffmpeg installed on the machine (EXPORT002 without one); GIF and PNG are written by MurmelCraft. The view stays as it was.",
        outputs: &["path"],
        reads: &["logo"],
        input_schema: crate::movie::export_movie_schema,
        run: crate::movie::export_movie,
    },
    Tool {
        id: "display.render_mode",
        version: 1,
        action: Action::Read,
        label_key: "tool-display-render-mode",
        summary: "Draw the mesh shaded with edges (the default), shaded, as a wireframe of every edge, or as feature edges only (creases over 30 degrees, patch borders, open borders).",
        outputs: &[],
        reads: &[],
        input_schema: || {
            object(
                json!({"mode": {"enum": ["shaded_edges", "shaded", "wireframe", "feature_edges"]}}),
                &["mode"],
            )
        },
        run: display_render_mode,
    },
    Tool {
        id: "display.color_by",
        version: 3,
        action: Action::Read,
        label_key: "tool-display-color-by",
        summary: "Colour the boundary faces in one colour (solid, the default), by patch, by patch role, by the type of their cell, by the cell zone of their cell (zone; on the patch palette, zone colours set with display.set_color win), by the quality of their cell (metric: non_orthogonality in degrees, skewness, volume_ratio or face_count; worst over the cell's faces, interior faces only for non_orthogonality and skewness, on a ramp over the metric's range), or by a field of the results (field: its name, default the one chosen before or the file's first; component of a vector: magnitude, x, y or z), or by category: the whole-number values of a cell field, one patch-palette colour each (field: its name, default the one chosen before, else BlockId, else the first such field; KoflCraft's block meshes carry BlockId in volume.vtu). Changing the metric clears the threshold. A field is drawn in its style (field.style).",
        outputs: &[],
        reads: &[],
        input_schema: || {
            object(
                json!({
                    "by": {"enum": ["solid", "patch", "role", "cell_type", "zone", "quality", "field", "category"]},
                    "metric": {"enum": ["non_orthogonality", "skewness", "volume_ratio", "face_count"]},
                    "field": {"type": "string", "description": "A field name (field.list); with by: field or category"},
                    "component": {"enum": ["magnitude", "x", "y", "z"], "description": "The scalar of a vector field; with by: field"}
                }),
                &["by"],
            )
        },
        run: display_color_by,
    },
    Tool {
        id: "display.explode",
        version: 1,
        action: Action::Read,
        label_key: "tool-display-explode",
        summary: "Draw the mesh exploded: the cells fall into parts by the whole-number values of a cell field (field, such as KoflCraft's BlockId; left out: the one chosen before, else BlockId or the first such field, else the cell zones; by_zone: true takes the zones) and each part moves away from the centre of all cells by factor (0 to 4) times the way from that centre to its own, with its faces to the other parts drawn, so every block or zone shows as a closed piece. A 2-D mesh extruded one cell deep stays in its plane. factor 0 draws the cells in place again. Clip planes, colours and render modes apply as usual.",
        outputs: &[],
        reads: &[],
        input_schema: || {
            object(
                json!({
                    "factor": {"type": "number", "minimum": 0, "maximum": 4},
                    "field": {"type": "string", "description": "A cell field of whole numbers (field.list), such as BlockId"},
                    "by_zone": {"type": "boolean"}
                }),
                &["factor"],
            )
        },
        run: display_explode,
    },
    Tool {
        id: "field.list",
        version: 1,
        action: Action::Read,
        label_key: "tool-field-list",
        summary: "The fields of the open mesh (name, location cell, point or boundary, components, unit, count, range per component, style), the result's time, step or iteration and file attributes, the colour maps, and the field colouring shown now (colour range, map, style).",
        outputs: &[],
        reads: &[],
        input_schema: no_input,
        run: field_list,
    },
    Tool {
        id: "field.derive",
        version: 1,
        action: Action::Read,
        label_key: "tool-field-derive",
        summary: "Compute a derived field from the open result's fields and add it to them, as if the file had it (colour by it, slice it, iso-surfaces, arrows and streamlines of it; saved in sessions as its recipe and computed again on loading). The quantities and fields are FoehnCraft's names and units; field.catalogue lists each with its formula, unit and inputs. Vortices: vorticity (vector, 1/s), q-criterion, lambda2, enstrophy (½ ω·ω), strain-rate (√(2 S:S)). Pressure: total-pressure (p + ½ ρ u·u), pressure-coefficient ((p − p_ref) / (½ ρ_ref U_ref²)), taken wherever the pressure is. Turbomachinery, in the cells, from the turning zones of rotation (zones: zone, origin, axis, rpm; frame): relative-velocity and frame-velocity (vectors w = c − u, u = Ω × (x − x0)), velocity-radial, velocity-circumferential, velocity-axial, velocity-meridional, relative-velocity-circumferential, flow-angle and relative-flow-angle (°), relative-total-pressure (p + ½ ρ w·w), rothalpy (p/ρ + ½ w·w − ½ u·u); each cell is seen in the frame of the first zone that holds it (the fixed frame outside them), or of frame in every cell. Turbulence, in the cells: dissipation-rate, specific-dissipation-rate, time-scale, length-scale (from k and ω or ε, with C_mu), viscosity-ratio (nu_t / ν), reynolds-stress-xx … -xz (Boussinesq). Wall: wall-distance (exact, from each cell centroid to the nearest face of walls). velocity, pressure, k, dissipation (ω or ε) and nu_t name the input fields; left out, they are found by name. A pressure in m²/s² is kinematic and takes no density; a density field (density, rho) wins over the reference density. reference: density, pressure, velocity, viscosity (kinematic, m²/s) and c_mu; rotation and walls: each left out is the field's own when it is made again, else FoehnCraft's (case.resolved.toml beside the result: [output.reference], [fluid], [turbulence.constants], [[mrf]], [[sliding]], [output] frame, boundaries of type wall), else your defaults (settings.set_default kinds reference and rotation), else built in (air at sea level, 0, the largest speed, C_mu 0.09; every cell about z at 0 rpm; the patches whose role is wall); reference_from and rotation_from say where they came from. Computing a field again replaces it. remove: true removes the derived field (refused while an iso-surface, the arrows or a streamline set is made from it). A field the file already has is not computed again.",
        outputs: &[],
        reads: &[],
        input_schema: crate::derive::field_derive_schema,
        run: crate::derive::field_derive,
    },
    Tool {
        id: "field.foehn_derive",
        version: 1,
        action: Action::WriteFiles,
        label_key: "tool-field-foehn-derive",
        summary: "Add FoehnCraft's own fields of the open result, the ones only its models give (y-plus, wall-shear-stress, turbulence-wall: friction_velocity, y_star, blending; turbulence-features: the 12 feature_* fields; wall-normal; curvature-correction: rotation_function), by running the foehn installed on the machine (MURMEL_FOEHN, else PATH, ~/.cargo/bin, /opt/homebrew/bin, /usr/local/bin; FIELD018 without one) as `foehn post derive <case> --restart <restart.h5> --fields … --file <output> --write-root <its folder>`, then reading the file in as the next step of the same mesh (the view, the derived fields and the items stay). The case is the one run.jsonl beside the result records (with its --set overrides), else case.resolved.toml there; the restart is restart.h5 (restart_<N>.h5 for fields_<N>.vtkhdf); FIELD019 when any is missing. output: the .vtkhdf foehn writes, left out derived.vtkhdf (derived_<N>.vtkhdf) beside the result (the MCP server needs output or file). file: a file foehn post derive already wrote, read in without running anything. Fields the result has already are not asked for again (ran false). added names the fields read in, not_written those FoehnCraft leaves out because the case has no model for them (the features without a turbulence model, the wall normal without elliptic blending). FIELD020 when foehn fails (with the last lines it printed), writes no file, or writes one of another mesh.",
        outputs: &["output"],
        reads: &["file"],
        input_schema: crate::foehn::foehn_derive_schema,
        run: crate::foehn::field_foehn_derive,
    },
    Tool {
        id: "field.catalogue",
        version: 1,
        action: Action::Read,
        label_key: "tool-field-catalogue",
        summary: "What can be derived from the open result (field.derive): for each quantity its group (vortices, pressure), field name, formula, unit, inputs (the field each reads now and the fields that could be it), the reference values it uses, the inputs missing, whether the file has the field already and the recipe of the field when it is derived; the reference values a new field starts from, with where each came from (case, defaults or built_in); your formulas (formulas, each with whether its field is computed now), the fields computed from formulas (calculated, with the fields each reads and whether it is kept among your formulas) and the calculator's functions (field.calculate).",
        outputs: &[],
        reads: &[],
        input_schema: no_input,
        run: crate::derive::field_catalogue,
    },
    Tool {
        id: "field.calculate",
        version: 1,
        action: Action::Read,
        label_key: "tool-field-calculate",
        summary: "Compute the field of a formula of your own from the open result's fields and add it to them, as field.derive does (saved in sessions as its formula and computed again on loading). name: the field it makes (a letter or _ first, then letters, digits and _; not a field of the file or of a derived quantity). formula: numbers, pi, the coordinates x, y, z and the position vector pos (of each cell centroid, node or face centre), field names bare or quoted (\"p rgh\"; a field wins over a built-in name), + - * / ^, the comparisons < <= > >= (1 or 0), components U.x U.y U.z, vectors [a, b, c], and the functions sqrt abs exp log log10 sin cos tan asin acos atan atan2 sinh cosh tanh sign floor ceil min max if(c, a, b) mag dot cross grad curl div (field.catalogue lists them with their arguments). The result is a scalar or a vector; it sits wherever every field it reads is (cells, nodes, boundary faces), in the cells when it takes a derivative (grad, curl and div are least-squares gradients, exact for linear fields) or when no one place has every field (node fields then as each cell's mean). Values that are not finite are no value (no_value counts them). formula left out: your formula of that name (settings.keep_formula). Computing a field again replaces it and computes every field made from it again (made_again); a formula reading its own field, or one made from it, is refused. remove: true removes it (refused while an item or another field is made from it). Errors say the column.",
        outputs: &[],
        reads: &[],
        input_schema: crate::derive::field_calculate_schema,
        run: crate::derive::field_calculate,
    },
    Tool {
        id: "field.style",
        version: 1,
        action: Action::Read,
        label_key: "tool-field-style",
        summary: "Set how a field is drawn (the one chosen now, or `field`): mode flat (one colour per cell, the solver's values), smooth (node values rebuilt from the cells' least-squares gradients, the default) or banded (bands steps, 2 to 64, default 12); contour lines on or off (lines) and how many (line_count, 1 to 64, default 12, splitting the range into line_count + 1 even steps); the colour map (map: an id of field.list or auto, which takes rainbow_desaturated, or rainbow_uniform for a range centred on zero) and reverse; the colour range (range: field, the whole field's min to max, the default; shown, what is drawn now; symmetric, -max|v| to +max|v|; fixed, min to max, a bound left out keeping the range shown now). reset starts from the default style. Each field keeps its own style.",
        outputs: &[],
        reads: &[],
        input_schema: || {
            object(
                json!({
                    "field": {"type": "string"},
                    "reset": {"type": "boolean"},
                    "mode": {"enum": ["flat", "smooth", "banded"]},
                    "bands": {"type": "integer", "minimum": 2, "maximum": 64},
                    "lines": {"type": "boolean"},
                    "line_count": {"type": "integer", "minimum": 1, "maximum": 64},
                    "map": {"type": "string", "description": "auto, or a colour map id (field.list)"},
                    "reverse": {"type": "boolean"},
                    "range": {"enum": ["field", "shown", "symmetric", "fixed", "steps"], "description": "field: the whole field at the step shown; shown: what is drawn; symmetric: about zero; fixed: min to max; steps: the whole field over every step of the open time series (series.range reads it; the window reads it by itself)"},
                    "min": {"type": "number"},
                    "max": {"type": "number"}
                }),
                &[],
            )
        },
        run: field_style,
    },
    Tool {
        id: "display.set_unit",
        version: 1,
        action: Action::Read,
        label_key: "tool-display-set-unit",
        summary: "Show the values of a quantity (temperature, pressure, velocity, …, or that of a field) in another unit for now: on every colour bar, in exported pictures and movies, in Min and Max, the iso-surfaces' labels, probes, Properties and plots of the window; null goes back to your default (settings.set_units). A temperature shows in °C unless you choose otherwise, everything else as the file has it. Numbers in tool calls and results stay in the file's unit (SI). A field whose file states no unit is never converted.",
        outputs: &[],
        reads: &[],
        input_schema: crate::units::set_unit_schema,
        run: crate::units::display_set_unit,
    },
    Tool {
        id: "display.threshold",
        version: 1,
        action: Action::Read,
        label_key: "tool-display-threshold",
        summary: "Hide the cells whose quality metric is below value, so only the bad cells and the faces around them show; null shows them again. Switches the colouring to quality (and to metric, if given).",
        outputs: &[],
        reads: &[],
        input_schema: || {
            object(
                json!({
                    "value": {"oneOf": [{"type": "number"}, {"type": "null"}]},
                    "metric": {"enum": ["non_orthogonality", "skewness", "volume_ratio", "face_count"]}
                }),
                &["value"],
            )
        },
        run: display_threshold,
    },
    Tool {
        id: "display.set_color",
        version: 1,
        action: Action::Read,
        label_key: "tool-display-set-color",
        summary: "Set the colour (#RRGGBB) of an item of the open mesh (mesh, zone:<name>, kind:<cell type>, patch:<name>, iso:<n>, arrows, stream:<n>, an added geometry:<n>), or null to go back to the colour mode's own; the mesh and zone colours show in solid, a zone colour also in zone, a patch colour in solid and patch, a cell-type colour in cell_type, an iso-surface's, the arrows' and a streamline set's colours when they are solid, an added geometry's always.",
        outputs: &[],
        reads: &[],
        input_schema: || {
            object(
                json!({
                    "item": {"type": "string"},
                    "color": {"oneOf": [{"type": "string", "pattern": "^#[0-9A-Fa-f]{6}$"}, {"type": "null"}]}
                }),
                &["item"],
            )
        },
        run: display_set_color,
    },
    Tool {
        id: "display.opacity",
        version: 1,
        action: Action::Read,
        label_key: "tool-display-opacity",
        summary: "Set how opaque a result is drawn, 0.05 to 1 (1 opaque, the default): slice:<n>, iso:<n>, surface:<n>, arrows, stream:<n> (its tubes and arrowheads; lines stay opaque), parcels or devices; geometry:case (or mesh) sets the geometry's see-through opacity (geometry.set). See-through results and the see-through geometry are blended without sorting (weighted blended order-independent transparency), so any number of them overlap.",
        outputs: &[],
        reads: &[],
        input_schema: || {
            object(
                json!({
                    "item": {"type": "string"},
                    "opacity": {"type": "number", "minimum": 0.05, "maximum": 1.0}
                }),
                &["item", "opacity"],
            )
        },
        run: display_opacity,
    },
    Tool {
        id: "display.color_switch",
        version: 1,
        action: Action::Read,
        label_key: "tool-display-color-switch",
        summary: "Switch the colours of patches off or on, so large patches such as the walls do not hide the small ones: a patch whose colour is off is drawn in the plain mesh colour (the mesh's own colour, else the solid colour) in colour modes patch and solid, and leaves the legend. Name the patches one way: items (patch:<name> ids), role (wall, inlet, outlet, symmetry, interface, unspecified: every patch of that role) or all; on true switches them on, false off, left out each one flips. Returns the display with color_off (the patches switched off) and patch_colors (each patch's colour in colour mode patch: its own, else the one it started from, by name from the surface or remembered, else the palette's).",
        outputs: &[],
        reads: &[],
        input_schema: || {
            object(
                json!({
                    "items": {"type": "array", "items": {"type": "string"}},
                    "role": {"enum": ["wall", "inlet", "outlet", "symmetry", "interface", "unspecified"]},
                    "all": {"type": "boolean"},
                    "on": {"type": "boolean"}
                }),
                &[],
            )
        },
        run: display_color_switch,
    },
    Tool {
        id: "display.sides",
        version: 1,
        action: Action::Read,
        label_key: "tool-display-sides",
        summary: "The inside colour of surfaces: a geometry (an STL or STEP file, opened or added) is drawn in its own colour from outside and in another from inside, so an open or cut one reads at a glance and faces wound the wrong way stand out. on switches it for everything (on unless changed); volume switches it for the outside faces of a volume mesh too (off unless changed), where inside is the side the cells are on. item (mesh, patch:<name> or geometry:<n>) with inside (#RRGGBB, null for the common colour) gives one item an inside colour of its own, with swap true exchanges its two colours, for a file wound the other way round. Scenery has one colour unless given an inside or swapped. Coloured by a field both sides show the field. The common colours are settings.set_colors, field, geometry and geometry_inside. Returns the switches, the colours, what shows an inside now and the items with choices of their own. View defaults (settings.set_default kind view): two_sided, two_sided_mesh.",
        outputs: &[],
        reads: &[],
        input_schema: crate::sides::sides_schema,
        run: crate::sides::sides,
    },
    Tool {
        id: "display.visibility",
        version: 1,
        action: Action::Read,
        label_key: "tool-display-visibility",
        summary: "Show, hide or isolate items by id (mesh, zone:<name>, kind:<cell type>, patch:<name>, cell:<n>, face:<n>; on an overview, blocks: the boxes of its blocks), or show all; isolating cells or faces shows only them, and isolating results (slice:<n>, iso:<n>, stream:<n>, surface:<n>, datum:<n>, liquid, arrows, parcels, devices) switches the other results off while the geometry stays. Returns the hidden and isolated items and the visible counts.",
        outputs: &[],
        reads: &[],
        input_schema: || {
            object(
                json!({
                    "action": {"enum": ["show", "hide", "isolate", "show_all"]},
                    "items": {"type": "array", "items": {"type": "string"}}
                }),
                &["action"],
            )
        },
        run: display_visibility,
    },
    Tool {
        id: "clip.set",
        version: 2,
        action: Action::Read,
        label_key: "tool-clip-set",
        summary: "Set a clip plane (plane: its number, clip:1 is the first; left out: the current plane, the one selected last or else added last; new: add one, up to 8): its normal by axis (x, y, z or view; the half nearer the eye is cut away, so the cut faces the camera) or as a vector, its place by origin or by offset along the normal from the centre of the mesh (without one, of what is shown), the mode (crinkle keeps whole cells, flat slices them), flip (swap the side cut away) and enabled, and what it cuts (targets: all, the default; geometry, the case's and the added geometries; results, slices, iso-surfaces, surface values, arrows, streamlines, parcels and devices; or a list of ids such as [\"geometry:case\", \"slice:2\"]; arrows on a slice are cut as the slice). The side the normal points to is cut away; fields left out keep their value (a new plane: x through the centre, crinkle). A cell shows when every enabled plane keeps it; flat planes slice in the order they were added.",
        outputs: &[],
        reads: &[],
        input_schema: || {
            object(
                json!({
                    "axis": {"enum": ["x", "y", "z", "view"]},
                    "normal": {"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3},
                    "origin": {"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3},
                    "offset": {"type": "number"},
                    "mode": {"enum": ["crinkle", "flat"]},
                    "flip": {"type": "boolean"},
                    "enabled": {"type": "boolean"},
                    "plane": {"type": "integer", "minimum": 1},
                    "new": {"type": "boolean"},
                    "targets": crate::cutout::targets_schema()
                }),
                &[],
            )
        },
        run: clip_set,
    },
    Tool {
        id: "clip.rotate",
        version: 1,
        action: Action::Read,
        label_key: "tool-clip-rotate",
        summary: "Tilt a clip plane (plane: its number; left out: the current plane) by deg degrees about an axis through pivot (right-hand rule). The axis is a screen axis (x right, y up, z towards the viewer, as in view.rotate) or a world vector; the pivot defaults to the centre of the plane inside the box of the mesh (without one, of what is shown), so the plane stays in it. The window's tilt arcs and Alt + arrow keys call it.",
        outputs: &[],
        reads: &[],
        input_schema: || {
            object(
                json!({
                    "axis": {"oneOf": [
                        {"enum": ["x", "y", "z"]},
                        {"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3}
                    ]},
                    "deg": {"type": "number"},
                    "pivot": {"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3},
                    "plane": {"type": "integer", "minimum": 1}
                }),
                &["axis", "deg"],
            )
        },
        run: clip_rotate,
    },
    Tool {
        id: "clip.clear",
        version: 2,
        action: Action::Read,
        label_key: "tool-clip-clear",
        summary: "Remove a clip plane (plane: its number; left out: the current plane), or all of them (all); the planes after it move up one.",
        outputs: &[],
        reads: &[],
        input_schema: || {
            object(
                json!({"plane": {"type": "integer", "minimum": 1}, "all": {"type": "boolean"}}),
                &[],
            )
        },
        run: clip_clear,
    },
    Tool {
        id: "slice.set",
        version: 1,
        action: Action::Read,
        label_key: "tool-slice-set",
        summary: "Add or change a slice (slice: its number, slice:1 is the first; left out: the current slice, the one selected last or else added last; new: add one, up to 8): a plane through the cells shown that cuts nothing away and draws their sections in the colours of the mesh (the field shown in its style, or the colour mode's cell colours). Its normal by axis (x, y, z or view) or as a vector, its place by origin or by offset along the normal from the centre of the mesh, flip and enabled, as for clip.set; arrows false keeps the vector arrows off this slice (true puts them back, adding or switching on arrows.set's arrows when none show). A series: count planes (1 to 64) spacing apart along the normal, the middle one at the origin; a count without spacing spreads them evenly through the mesh. The first results turn the geometry see-through once (display.mesh_look; geometry.set changes it). Clip planes cut slices too.",
        outputs: &[],
        reads: &[],
        input_schema: crate::extract::slice_set_schema,
        run: crate::extract::slice_set,
    },
    Tool {
        id: "slice.rotate",
        version: 1,
        action: Action::Read,
        label_key: "tool-slice-rotate",
        summary: "Tilt a slice (slice: its number; left out: the current slice) by deg degrees about an axis through pivot, as clip.rotate tilts a clip plane: a screen axis (x right, y up, z towards the viewer) or a world vector; the pivot defaults to the centre of the plane inside the mesh's box. The window's tilt arcs call it.",
        outputs: &[],
        reads: &[],
        input_schema: crate::extract::slice_rotate_schema,
        run: crate::extract::slice_rotate,
    },
    Tool {
        id: "slice.clear",
        version: 1,
        action: Action::Read,
        label_key: "tool-slice-clear",
        summary: "Remove a slice (slice: its number; left out: the current slice), or all of them (all); the slices after it move up one.",
        outputs: &[],
        reads: &[],
        input_schema: crate::extract::slice_clear_schema,
        run: crate::extract::slice_clear,
    },
    Tool {
        id: "iso.set",
        version: 1,
        action: Action::Read,
        label_key: "tool-iso-set",
        summary: "Add or change an iso-surface (iso: its number, iso:1 is the first; left out: the current one; new: add one, up to 8): the surface where field (with component for a vector; left out: its own field, else the field shown, else the file's first) takes value (left out: its own value, or the middle of the field's range for a new one or a new field). color solid gives it a colour of its own (the patch hues in turn, or display.set_color on iso:<n>); field colours it by the field on the colour bar in that field's style. Made by marching tetrahedra in every cell shown (cell centroid, face centres and nodes), so it closes across cells; clip planes cut it.",
        outputs: &[],
        reads: &[],
        input_schema: crate::extract::iso_set_schema,
        run: crate::extract::iso_set,
    },
    Tool {
        id: "iso.clear",
        version: 1,
        action: Action::Read,
        label_key: "tool-iso-clear",
        summary: "Remove an iso-surface (iso: its number; left out: the current one), or all of them (all); those after it move up one.",
        outputs: &[],
        reads: &[],
        input_schema: crate::extract::iso_clear_schema,
        run: crate::extract::iso_clear,
    },
    Tool {
        id: "arrows.set",
        version: 1,
        action: Action::Read,
        label_key: "tool-arrows-set",
        summary: "Show or change the vector arrows: shaded 3D arrows of a vector field (field: left out, their own, else the field shown if it is a vector, else the file's first vector) on every slice shown, on an even square grid anchored at the mesh's centre, and on the mesh surface shown when surface is true (one boundary face per cube of the grid). density is the arrows across the mesh's largest extent (4 to 200, 25 by default); the length follows the magnitude, the field's largest being 0.9 of a spacing times scale (above 0, up to 100). in_plane draws only the part of the vector in each slice's plane, the longest of those then 0.9 of a spacing. color solid gives them a colour of their own (display.set_color on arrows), field the colour of the field on the colour bar there. enabled false keeps the settings and draws none. At most 10 000 are drawn (capped in the result).",
        outputs: &[],
        reads: &[],
        input_schema: crate::extract::arrows_set_schema,
        run: crate::extract::arrows_set,
    },
    Tool {
        id: "arrows.clear",
        version: 1,
        action: Action::Read,
        label_key: "tool-arrows-clear",
        summary: "Remove the vector arrows and their settings.",
        outputs: &[],
        reads: &[],
        input_schema: crate::extract::arrows_clear_schema,
        run: crate::extract::arrows_clear,
    },
    Tool {
        id: "stream.set",
        version: 1,
        action: Action::Read,
        label_key: "tool-stream-set",
        summary: "Add or change a set of streamlines (stream: its number, stream:1 is the first; left out: the current set, the one selected last or else added last; new: add one, up to 8). The lines follow a vector field (field: left out, the set's own, else the field shown if it is a vector, else the file's first vector) through the cells' tetrahedra (the field slices show) by fourth-order Runge-Kutta in arc length, a quarter of a cell per step, forward, backward or both ways from each seed (direction, both by default), and stop where they leave the mesh (or the regions shown), where the speed falls below 0.1 % of the field's largest, at max_length (a length, or null for three mesh diagonals) or after 10 000 steps. seed: line (from, to: count seeds evenly, ends included; a new line lies across the mesh near the low end of its longest side), sphere (centre, radius: its centre and Halton points through the ball), patch (patch: a boundary patch's name, its faces thinned evenly to about count; a new one takes the first inlet), plane (origin, normal: an even grid of about count points inside the mesh). Values of another shape than the set's are refused unless seed names that shape. count: seeds wanted, 1 to 1000 (50 by default); seeds outside the mesh are left out. look: lines (thin lines, the default) or tubes (shaded, tube_radius a length or null for 1/400 of the mesh diagonal); arrowheads: cones pointing downstream along the lines. color: field (the default: color_field and component, left out the traced field's magnitude, with a colour bar of its own in that field's style, field.style) or solid (display.set_color on stream:<n>). enabled false keeps the settings and draws none. The first results turn the geometry see-through once (display.mesh_look; geometry.set changes it). On a mesh open as an overview (no region's cells shown) the lines are traced through the blocks of the file, each read with its halo the first time a line reaches it, at most as many as a quarter of the memory budget holds (a line reaching another ends there, ended.unread, BLOCK006); the blocks gone through stay for the next trace (traced.blocks), and in the window the lines are traced on a thread of their own (tracing true meanwhile). The result's stream says how many seeds were placed and how the lines ended.",
        outputs: &[],
        reads: &[],
        input_schema: crate::stream::stream_set_schema,
        run: crate::stream::stream_set,
    },
    Tool {
        id: "ride.set",
        version: 1,
        action: Action::Read,
        label_key: "tool-ride-set",
        summary: "Set the ride along a streamline or a path of your own, or change it: the view flies through the mesh along a line the flow takes, or along the points you set (ride.go, ride.play). The line: one of a streamline set (stream, line; left out, the longest of the current set; without a set your flight path, else one is added on a seed line), the one through a point (point, field), traced both ways, or a flight path (route; route.point sets its points), which is taken as it is, through a wall too, and goes round without an end when it is closed. Another line takes the stops away with the one before. view: behind (the view follows the place it has come to, along the same line) or nose (from that place, looking ahead). horizon: level, or bank (leans into the bends); in a vertical passage the view keeps the frame it came with. pace: flow (the flow's speed, at least 30 % of its mean along the line, stretched to seconds) or constant; where the view would turn faster than 90 degrees a second it slows down. follow, fov_deg, wait and hold as described. New rides start from your defaults (settings.set_default kind ride). The view stays off the walls: the line is smoothed and the view lifted by no more than the room to the nearest wall. The result gives the line's length, the passage width found, the seconds it moves and in all, and the stops with their times. On an overview a line of a set or a flight path can be ridden, a line through a point cannot. Along a flight path the flow's speed and values are those at its places, none outside the mesh; it also works without results and without a mesh. Refused with RIDE002 (a value out of range) or RIDE003 (the line cannot be ridden, and why).",
        outputs: &[],
        reads: &[],
        input_schema: crate::ride::ride_set_schema,
        run: crate::ride::ride_set,
    },
    Tool {
        id: "ride.go",
        version: 1,
        action: Action::Read,
        label_key: "tool-ride-go",
        summary: "Go to a place of the ride, or on by some seconds, and show the view there; gets on the ride if it is not under way. Give at most one of seconds (after the start, stops included), share (of the line's length), by (seconds on, negative back), stop (its begin) and to (start, end, next or previous stop); none: where it is, or the start. The result's riding gives the time, the place, the flow's speed there, the stop it stands at and where the head looks. Another tool that moves the view (view.*, views.go) ends the ride and keeps its own view. While the ride is under way the line ridden is not drawn and tubes are thin.",
        outputs: &[],
        reads: &[],
        input_schema: crate::ride::ride_go_schema,
        run: crate::ride::ride_go,
    },
    Tool {
        id: "ride.play",
        version: 1,
        action: Action::Read,
        label_key: "tool-ride-play",
        summary: "Fly the ride in the window (playing true) or stand (false); at the end it starts again from the beginning. It stands at each stop for its seconds and goes on by itself, or, with the ride's wait, once you play it again. On the command line nothing moves by itself: go on with ride.go.",
        outputs: &[],
        reads: &[],
        input_schema: crate::ride::ride_play_schema,
        run: crate::ride::ride_play,
    },
    Tool {
        id: "ride.look",
        version: 1,
        action: Action::Read,
        label_key: "tool-ride-look",
        summary: "Turn the head during the ride: yaw_deg to the left and pitch_deg up from the way ahead, or on by [yaw, pitch]; the place stays. held: whether it stays turned while the ride goes on; let go, it turns back within a second. While the ride stands it stays as it is. ride.keep keeps the view at a stop.",
        outputs: &[],
        reads: &[],
        input_schema: crate::ride::ride_look_schema,
        run: crate::ride::ride_look,
    },
    Tool {
        id: "ride.stop",
        version: 1,
        action: Action::Read,
        label_key: "tool-ride-stop",
        summary: "Add, change or remove a stop of the ride, up to 64: at (a share of the line's length; a new stop without it stands where the ride is, and the ride stands there), hold (its seconds while it has no views), circle (the view goes round the place, coming nearer where the walls are close, instead of turning on the spot). remove: the stop, the one the ride stands at, or all. The stops count in the order of the way. ride.keep gives a stop its views.",
        outputs: &[],
        reads: &[],
        input_schema: crate::ride::ride_stop_schema,
        run: crate::ride::ride_stop,
    },
    Tool {
        id: "ride.keep",
        version: 1,
        action: Action::Read,
        label_key: "tool-ride-keep",
        summary: "Keep a view at a stop of the ride, up to 32: where the head looks now, or yaw_deg and pitch_deg from the way ahead, held for seconds; turn: all the way round once in seconds instead. Between stops a new one is made where the ride is. view changes one of the stop's views (or with remove takes it away; remove alone takes all). The ride turns from view to view at most 90 degrees a second and back to the way ahead before it goes on.",
        outputs: &[],
        reads: &[],
        input_schema: crate::ride::ride_keep_schema,
        run: crate::ride::ride_keep,
    },
    Tool {
        id: "ride.object",
        version: 1,
        action: Action::Read,
        label_key: "tool-ride-object",
        summary: "The object that flies in front of the ride, at the place it has come to, its nose along the way: shape (jet, propeller_plane, paper_plane, dart or submarine), or a file of your own by path (STL or STEP, up to 500,000 triangles) with nose and top, the directions of the file's coordinates its nose and its top point in; left out they are as said before for this file, else guessed (guessed in the result: check the picture). It leans into the bends, also while the horizon stays level, is drawn from behind only (ride.set view), and is only for show: never picked, measured, cut or part of Fit; it throws no shadow. size: a factor on the size that suits the passage, 0.2 to 4; where the passage is narrow it gets smaller, so that it reaches no wall. color and material (as render.material; null: as the object comes; a metal shows with lights other than the head light, render.set). shown false flies without it. New rides start from your defaults (settings.set_default kind ride_object). files lists the files offered: those in the folder riders of the settings folder and those used before. Saved with the ride in session files. A file that cannot be read or drawn is RIDE004; one gone later leaves the shape flying, and problem says so.",
        outputs: &[],
        reads: &["path"],
        input_schema: crate::ride::ride_object_schema,
        run: crate::ride::ride_object,
    },
    Tool {
        id: "ride.end",
        version: 1,
        action: Action::Read,
        label_key: "tool-ride-end",
        summary: "Leave the ride under way: the view before it comes back, or with stay the one it has come to stays. The ride and its stops are kept (ride.clear removes them).",
        outputs: &[],
        reads: &[],
        input_schema: crate::ride::ride_end_schema,
        run: crate::ride::ride_end,
    },
    Tool {
        id: "ride.clear",
        version: 1,
        action: Action::Read,
        label_key: "tool-ride-clear",
        summary: "Remove the ride and its stops; one under way ends and the view before it comes back.",
        outputs: &[],
        reads: &[],
        input_schema: crate::ride::ride_clear_schema,
        run: crate::ride::ride_clear,
    },
    Tool {
        id: "route.set",
        version: 1,
        action: Action::Read,
        label_key: "tool-route-set",
        summary: "Make a flight path of your own, or change one: a smooth curve (centripetal Catmull-Rom) through points in order, which ride.set with route flies along. points: all of them at once; route.point adds, moves and removes single ones, route.record takes over a flight flown by hand. closed joins the last to the first, for a flight that goes round without a seam. look: where the ride along it looks all the way: ahead, center, a place, or flown (as it was recorded). name, shown and height (how far off a wall a click on it puts a point) as described. Up to 16 paths of 10,000 points. A path may lead through a wall: that is allowed, and through_walls in the result lists the places (from and to as shares of its length, at the point), so that points can be moved or added there; inlets and outlets are no walls. The window's Flight path window sets the points by clicking and dragging. Paths are saved in session files, not in the mesh; another mesh starts without them. ROUTE001: no such path or point; ROUTE002: a value out of range.",
        outputs: &[],
        reads: &[],
        input_schema: crate::route::route_set_schema,
        run: crate::route::route_set,
    },
    Tool {
        id: "route.point",
        version: 1,
        action: Action::Read,
        label_key: "tool-route-point",
        summary: "Add a point to a flight path, at its end or after another one, or move or remove one. The place: at (coordinates), ndc (what is drawn there in the view: on a slice, a cut, an inlet or an outlet exactly where it lands; on a wall or an added geometry a little off it, towards the eye, by the path's height, less in a narrow passage; what lies behind a see-through wall counts first, and with nothing there the point goes just inside that wall) or eye (where the view is looked at from now: fly there with view.*, then add it). Without a path one is made. A ride under way along the path follows the change. The result gives the path with its length and through_walls (route.set), and the point's number. ROUTE003: nothing is drawn at ndc.",
        outputs: &[],
        reads: &[],
        input_schema: crate::route::route_point_schema,
        run: crate::route::route_point,
    },
    Tool {
        id: "route.shape",
        version: 1,
        action: Action::Read,
        label_key: "tool-route-shape",
        summary: "Give a flight path a ready-made shape, or change the values of the one it has: a straight line (from and to: places, or patches by name such as an inlet and an outlet; or axis: right through the model along it; left out: from the first inlet to the first outlet, else along the longest side), a circle round center in the plane square to axis, or a spiral round axis (length, turns, end_radius). A new circle or spiral goes round everything that is there, far enough off to see all of it (settings.set_default kind route_shape: round, its radius in radii of the ball round the model, and turns), and the ride along it looks at its centre all the way; route.set look changes that. The points follow from the values, so route.point refuses such a path until free turns it into points. A path whose points were set by hand is not overwritten unless route names it. A straight line may lead through a wall: through_walls in the result lists the places. ROUTE001: no such path; ROUTE002: a value out of range, or one the shape does not have.",
        outputs: &[],
        reads: &[],
        input_schema: crate::route::route_shape_schema,
        run: crate::route::route_shape,
    },
    Tool {
        id: "route.load",
        version: 1,
        action: Action::Read,
        label_key: "tool-route-load",
        summary: "Read a flight path from a file, exact and repeatable: the same flight through one design after another. A list of points (.csv, .txt, .dat): a row with x, y and z for each point, separated by commas, semicolons, tabs or blanks, with a decimal point or comma; a row of names may come first (x, y, z, X [mm], x-coordinate, Points:0, among other columns), lines that begin with # are comments; a file route.save wrote says its name, unit, closed and look itself. Its numbers are in unit, else in the unit it says, else in the mesh's; a last point equal to the first closes the path; of more than 10,000 points as many are kept as keep the path within 0.02 % of its length. A STEP file (.step, .stp): a curve that belongs to no face (a sketch, a wire, a wireframe edge: lines, arcs, splines, those whose ends meet joined), the longest or curve, which becomes points that keep the path within 0.02 % of its length; where an assembly places it is not followed. file in the result: unit, scale (the factor taken), as_they_are (a STEP file whose numbers fit the model though the units differ), points read, curve, curves (the length of each), skipped (curves not read); through_walls lists where it leads through a wall. Points set by hand and shapes are not overwritten unless route names the path. ROUTE004: not a path; the warning ROUTE005: far from the model or of another order of size.",
        outputs: &[],
        reads: &["path"],
        input_schema: crate::route::route_load_schema,
        run: crate::route::route_load,
    },
    Tool {
        id: "route.record",
        version: 1,
        action: Action::Read,
        label_key: "tool-route-record",
        summary: "Make a flight path of a flight that was flown by hand: the places the view was looked at from one after another (places), the direction looked in at each (aims) and when (seconds). The unsteady hand is taken out of places and directions by a Gaussian over smooth_s seconds, the first and the last place stay, and of the places as many are kept as keep the path within 0.1 % of its length and the direction within 3 degrees. The path is then like any other: route.point moves its points, ride.set with route flies it at the ride's pace (not that of the recording) and, with aims, looks where you looked (look flown; route.set look changes that). Turning on the spot leaves one place: a stop (ride.stop) looks around there. Points set by hand and shapes are not overwritten unless route names the path. The window records with window.route_record (Shift+R starts and ends it) and calls this tool once at the end. The result gives the path as route.set does (aims: the direction at each point) and recording (places, smooth_s). ROUTE002: fewer than two places, a direction of length 0, seconds that do not grow, or no movement.",
        outputs: &[],
        reads: &[],
        input_schema: crate::route::route_record_schema,
        run: crate::route::route_record,
    },
    Tool {
        id: "route.save",
        version: 1,
        action: Action::WriteFiles,
        label_key: "tool-route-save",
        summary: "Write a flight path's points as CSV at path, in full precision, for route.load and for other programs: a TOML header behind # (format, version, name, unit, closed, look), a row of names and a row x,y,z for each point. A shape is written as the points it has; stops belong to the ride, not to the path.",
        outputs: &["path"],
        reads: &[],
        input_schema: crate::route::route_save_schema,
        run: crate::route::route_save,
    },
    Tool {
        id: "route.clear",
        version: 1,
        action: Action::Read,
        label_key: "tool-route-clear",
        summary: "Remove a flight path of your own (route; left out: the one the ride goes along, else the last), or all of them (all); those after it move up one. The ride along it goes with it, its stops too.",
        outputs: &[],
        reads: &[],
        input_schema: crate::route::route_clear_schema,
        run: crate::route::route_clear,
    },
    Tool {
        id: "stream.clear",
        version: 1,
        action: Action::Read,
        label_key: "tool-stream-clear",
        summary: "Remove a set of streamlines (stream: its number; left out: the current set), or all of them (all); those after it move up one.",
        outputs: &[],
        reads: &[],
        input_schema: crate::stream::stream_clear_schema,
        run: crate::stream::stream_clear,
    },
    Tool {
        id: "surface.set",
        version: 1,
        action: Action::Read,
        label_key: "tool-surface-set",
        summary: "Add or change surface values (surface: its number, surface:1 is the first; left out: the current one, the one selected last or else added last; new: add one, up to 8): the field shown painted on the boundary patches named (patches: patch names; [] or left out on a new one: every patch), drawn whatever the geometry's eye and look, a hair outside its faces. Each face takes the file's own boundary value where it has one (wall temperature, y+, wall shear, heat flux) and the wall cell's value elsewhere, in the field's style and on its colour bar; field and component switch the field shown (colour mode field; left out while another colour mode shows, the field shown last or the file's first). Flat clip planes and regions cut it as they cut slices. enabled false keeps it and draws none. On a mesh open as an overview it draws from the boundary the overview holds. The result's surface gives its id, patches, faces and opacity (display.opacity).",
        outputs: &[],
        reads: &[],
        input_schema: crate::surface_values::surface_set_schema,
        run: crate::surface_values::surface_set,
    },
    Tool {
        id: "surface.clear",
        version: 1,
        action: Action::Read,
        label_key: "tool-surface-clear",
        summary: "Remove surface values (surface: its number; left out: the current one), or all of them (all); those after it move up one. The colour mode they took the place of comes back once nothing else shows the field.",
        outputs: &[],
        reads: &[],
        input_schema: crate::surface_values::surface_clear_schema,
        run: crate::surface_values::surface_clear,
    },
    Tool {
        id: "parcels.open",
        version: 1,
        action: Action::Read,
        label_key: "tool-parcels-open",
        summary: "Show the spray parcels of a parcel file, with the open mesh or alone: FoehnCraft's spray/parcels_<step>.vtkhdf (VTKHDF PolyData: points with velocity, diameter, droplets, age, parcel_id and later temperature and injector as point data; time and step as attributes) or any VTKHDF PolyData of points. Each parcel is a small shaded sphere. A file opened while parcels show keeps their settings (the next file of a run looks the same); the first one is coloured by diameter (else its first field) with a colour bar of its own. The first results turn the geometry see-through once (display.mesh_look; geometry.set changes it). The result's parcels lists the file's time, step, count, the parcels drawn and each field's range.",
        outputs: &[],
        reads: &["path"],
        input_schema: crate::parcel::parcels_open_schema,
        run: crate::parcel::parcels_open,
    },
    Tool {
        id: "parcels.set",
        version: 1,
        action: Action::Read,
        label_key: "tool-parcels-set",
        summary: "Change how the parcels show. color: a parcel field (component: magnitude, x, y or z of a vector) or solid (display.set_color on parcels); its colour bar keeps its own map (map: a colour map id or auto), reverse and range (field: all parcels of the file, the default; shown: the parcels drawn; symmetric; fixed with min and max), apart from the gas field of the same name. size: fixed (every parcel 1/400 of the mesh diagonal times scale) or diameter (the largest droplet diameter that size, the others in proportion); scale above 0 up to 100. Filters: diameter [min, max] in metres and injector (a number, needs the file's injector field), null for all. Parcels on the cut-away side of a clip plane are left out. At most 200 000 are drawn, thinned evenly beyond (capped in the result). enabled false keeps the settings and draws none. A field the file lacks is refused with the list of its fields.",
        outputs: &[],
        reads: &[],
        input_schema: crate::parcel::parcels_set_schema,
        run: crate::parcel::parcels_set,
    },
    Tool {
        id: "parcels.clear",
        version: 1,
        action: Action::Read,
        label_key: "tool-parcels-clear",
        summary: "Remove the parcels and their settings.",
        outputs: &[],
        reads: &[],
        input_schema: crate::parcel::parcels_clear_schema,
        run: crate::parcel::parcels_clear,
    },
    Tool {
        id: "particles.open",
        version: 1,
        action: Action::Read,
        label_key: "tool-particles-open",
        summary: "Show the particles of an SPH run, alone or with the open mesh of a coupled run: FoehnCraft's sph/particles_<step>.vtkhdf (format foehncraft.particles 1, VTKHDF PolyData: points with velocity, pressure, density, volume, kind 0 fluid or 1 wall, fluid of a run with several, body and surface as point data; step, time, spacing and smoothing_length as root attributes). Any VTKHDF PolyData of points without a format attribute opens too, its spacing estimated from the box. Millions of particles are drawn as spheres on the GPU, none left out. A file opened while particles show keeps their settings; the first one shows the fluid coloured by speed with a colour bar of its own and, without a mesh, frames the view. The result's particles gives the file's time, step, count, spacing, box and fields, the number drawn (clip planes and cutouts aside) and the settings.",
        outputs: &[],
        reads: &["path"],
        input_schema: crate::particles::open_schema,
        run: crate::particles::particles_open,
    },
    Tool {
        id: "particles.set",
        version: 1,
        action: Action::Read,
        label_key: "tool-particles-set",
        summary: "Change how the SPH particles show. show: fluid (the default), wall or all; fluid: of a run with several fluids only this one, counted from 0, null for all; body: only this body's, null for all. color: a particle field (component: magnitude, x, y or z of a vector) or solid (settings.set_colors field particle); map (a colour map id or auto), reverse and range (field: every particle of the file, the default; shown: those drawn; symmetric; fixed with min and max, which holds the colours still over a time series). scale: the size, 1 being half the particle spacing as radius, above 0 up to 100. form: spheres, or surface: one closed surface of the liquid that keeps the particles' volume, in threads and sheets too; the result's liquid gives the volume of the particles and the volume drawn (m³), the pieces, the bubbles and the share thinner than two particles, which thin true gives a colour of its own (settings.set_colors field liquid_thin); detail: 1, 2 (the default) or 4 grid cells along a particle. slab: a slice of particles, with or without a mesh: axis x, y or z, or normal; at, the distance of its middle along it from the origin (the middle of the particles unless given); thickness (two spacings unless given); null for none. The open mesh's clip planes that cut all or the results and its cutouts take particles away too. enabled false keeps the settings and draws none.",
        outputs: &[],
        reads: &[],
        input_schema: crate::particles::set_schema,
        run: crate::particles::particles_set,
    },
    Tool {
        id: "particles.clear",
        version: 1,
        action: Action::Read,
        label_key: "tool-particles-clear",
        summary: "Remove the SPH particles and their settings.",
        outputs: &[],
        reads: &[],
        input_schema: crate::particles::clear_schema,
        run: crate::particles::particles_clear,
    },
    Tool {
        id: "devices.open",
        version: 1,
        action: Action::Read,
        label_key: "tool-devices-open",
        summary: "Show the injector and nozzle devices of a spray run, with the open mesh or alone: FoehnCraft's spray/devices.vtu (ASCII VTK XML UnstructuredGrid, D343 to D345: the placed surface of each device as triangles, one line per hole from its exit along its axis, the outline of each injector's cone; cell fields device, part 0 surface, 1 hole axis, 2 cone, hole and injector). The surface is shaded and lit like the mesh (corners within 35 degrees share their normal), the axes and cones draw as lines; the parcels draw over them. A series whose series.json lists static.devices opens them itself (series.open) and keeps them at every step. The first results turn the geometry see-through once (display.mesh_look; geometry.set changes it). The result's devices gives the file, the number of devices, triangles, holes and cones, their box and what was drawn.",
        outputs: &[],
        reads: &["path"],
        input_schema: crate::device::devices_open_schema,
        run: crate::device::devices_open,
    },
    Tool {
        id: "devices.set",
        version: 1,
        action: Action::Read,
        label_key: "tool-devices-set",
        summary: "Change which parts of the devices show: surface (the placed tip), axes (the hole axes) and cones (the injectors' cone outlines), each true or false; enabled false keeps the settings and draws nothing. Their colours: display.set_color on devices (the surface), settings.set_colors field device and device_line. Faces and line pieces on the cut-away side of a clip plane are left out, so a clip through the tip shows its holes.",
        outputs: &[],
        reads: &[],
        input_schema: crate::device::devices_set_schema,
        run: crate::device::devices_set,
    },
    Tool {
        id: "devices.clear",
        version: 1,
        action: Action::Read,
        label_key: "tool-devices-clear",
        summary: "Remove the devices and their settings.",
        outputs: &[],
        reads: &[],
        input_schema: crate::device::devices_clear_schema,
        run: crate::device::devices_clear,
    },
    Tool {
        id: "series.open",
        version: 1,
        action: Action::Read,
        label_key: "tool-series-open",
        summary: "Open a time series of one run and show its first step (or step): FoehnCraft's series.json (format foehncraft.series 1: entries of step, time and files fields, parcels and particles, relative to its folder; other keys ignored) or an output folder (its series.json, else its fields_<step>.vtkhdf, spray/parcels_<step>.vtkhdf and sph/particles_<step>.vtkhdf, matched by step). Each step opens its fields file as the next time step of the open mesh (same cells: the display, derived fields, camera and journal stay, only the values change) and its parcel and particle files with their settings kept (a series of particles alone needs no mesh); the run's injector devices (static.devices of series.json, else the folder's spray/devices.vtu) open with the series and stay at every step (devices.open; a file that cannot be read is reported as devices_problem); a step without a fields file keeps the mesh shown, one without parcels or particles draws none. The result's series gives the count, the index, step and time shown, its files, the first and last step and time, and the playback. Opening another mesh ends the series.",
        outputs: &[],
        reads: &["path"],
        input_schema: crate::series::series_open_schema,
        run: crate::series::series_open,
    },
    Tool {
        id: "series.go",
        version: 1,
        action: Action::Read,
        label_key: "tool-series-go",
        summary: "Show another step of the open series: index (from 0), step, time (the nearest entry with a time), by (entries on, negative back; wraps round while the player loops, else holds at the ends) or to first or last; exactly one. A step the series lacks is refused with the steps it has.",
        outputs: &[],
        reads: &[],
        input_schema: crate::series::series_go_schema,
        run: crate::series::series_go,
    },
    Tool {
        id: "series.range",
        version: 1,
        action: Action::Read,
        label_key: "tool-series-range",
        summary: "Read the colour range of a field (field and component; left out: the field shown) over every step of the open series, as range mode steps of field.style colours with: each step's fields file is read (the step shown is not read again), the derived and calculated fields are made again of its values, and the smallest and largest value over the cells (points, boundary faces) is taken. Steps without a fields file or with another mesh add nothing. The range is kept until the series or the derived fields change, so playing and movies read nothing again. The result gives field, component, range [lo, hi], read and total steps. Changes nothing.",
        outputs: &[],
        reads: &[],
        input_schema: crate::series::series_range_schema,
        run: crate::series::series_range,
    },
    Tool {
        id: "series.play",
        version: 1,
        action: Action::Read,
        label_key: "tool-series-play",
        summary: "Play or pause the open series in the window (playing), at rate steps a second (0.1 to 60, default 4), looping or stopping at the last step (loop, default on). The window's player bar and the status bar show it; on the command line and for scripts the setting is kept and steps are made with series.go, and export.movie with motion series writes a movie of the steps.",
        outputs: &[],
        reads: &[],
        input_schema: crate::series::series_play_schema,
        run: crate::series::series_play,
    },
    Tool {
        id: "runs.open",
        version: 1,
        action: Action::Read,
        label_key: "tool-runs-open",
        summary: "Open a FoehnCraft run in the Run monitor (the maintainer's cards of 2026-12-07): an output folder, a table in it or its flow.log; no solver and no mesh needed. Reads every table over iterations or steps: CSV with a TOML header in its # lines (format, version, case, [columns] with unit, label, group, role, scale), version-1 CSV (# format foehncraft-<kind> 1 and the units line) and, when there is no residuals or history table yet, the tables of flow.log (a header row of names, units in brackets, then rows of numbers). The run gets an id (r1, r2, …) and a label (its case, else the folder's name). A first run starts from your saved plots (settings.set_default kind monitor), else its residuals on a log axis and its monitors below. The result lists the runs, their tables with every column (name, unit, label, group, role) and the plots.",
        outputs: &[],
        reads: &["path"],
        input_schema: crate::runs::runs_open_schema,
        run: crate::runs::runs_open,
    },
    Tool {
        id: "runs.close",
        version: 1,
        action: Action::Read,
        label_key: "tool-runs-close",
        summary: "Take a run (id or label) out of the Run monitor, or every run when none is named; the files stay.",
        outputs: &[],
        reads: &[],
        input_schema: crate::runs::runs_close_schema,
        run: crate::runs::runs_close,
    },
    Tool {
        id: "runs.set",
        version: 1,
        action: Action::Read,
        label_key: "tool-runs-set",
        summary: "Set a run's label in the legends (1 to 80 characters, unique), hide or show it (at most six shown: one hue or dash each), or its own look (style: hue 0 to 5, dash solid, dash, dot, dash_dot, long_dash or dash_dot_dot, width 0.5 to 6 points), which wins over the automatic look where it tells runs apart.",
        outputs: &[],
        reads: &[],
        input_schema: crate::runs::runs_set_schema,
        run: crate::runs::runs_set,
    },
    Tool {
        id: "runs.plot",
        version: 1,
        action: Action::Read,
        label_key: "tool-runs-plot",
        summary: "Choose what the Run monitor plots: up to four plots stacked on one x axis, each with up to six traces (a column, optionally its table, on the left or right y axis, with its own look), each axis linear or log with an optional range; x is the iteration or step (index) or simulated time (time), linear or log, with an optional range (null: the data's); follow makes the window read what the runs append once a second. A trace is drawn for every run shown that has the column. Runs are told apart automatically: one trace colours each run, several colour each trace and dash each run, one run colours its traces. Fields left out keep what is shown.",
        outputs: &[],
        reads: &[],
        input_schema: crate::runs::runs_plot_schema,
        run: crate::runs::runs_plot,
    },
    Tool {
        id: "runs.refresh",
        version: 1,
        action: Action::Read,
        label_key: "tool-runs-refresh",
        summary: "Read what the open runs appended to their tables since the last read (a cut last line waits for the next read; a table that became shorter is read again; residuals.csv written at the end of a steady run replaces the tables of flow.log). The window does this once a second while follow is on.",
        outputs: &[],
        reads: &[],
        input_schema: no_input,
        run: crate::runs::runs_refresh,
    },
    Tool {
        id: "runs.data",
        version: 1,
        action: Action::Read,
        label_key: "tool-runs-data",
        summary: "The data the Run monitor plots: the x axis and per plot the left and right axes (title, unit, range, ticks, log) and the lines (legend name, run, column, table, unit, side, hue, dash, width, points as x and y in the table's units), and notes on what is left out (no time column, values at or below zero on a log axis).",
        outputs: &[],
        reads: &[],
        input_schema: no_input,
        run: crate::runs::runs_data,
    },
    Tool {
        id: "runs.export",
        version: 1,
        action: Action::WriteFiles,
        label_key: "tool-runs-export",
        summary: "Write the Run monitor's plots to path: .png (scale pixels a point, default 2) or .svg, width x height points (default 960 x 540), in the session's theme or theme dark or light, the same layout as the window; or .csv, one block per plot and line with its name, table and unit and x,y rows.",
        outputs: &["path"],
        reads: &[],
        input_schema: crate::runs::runs_export_schema,
        run: crate::runs::runs_export,
    },
    Tool {
        id: "charts.open",
        version: 1,
        action: Action::Read,
        label_key: "tool-charts-open",
        summary: "Open the tables of a FoehnCraft run for charts and statistics (D268): an output folder, or a table or series.json in it. Reads datums.csv (foehncraft-datums 1), spray.csv (foehncraft-spray 1), every spray_hist_<datum>.csv (foehncraft-spray-histogram 1) and the end-of-run statistics of result.json; no solver needed. The result lists the tables, the datums (surface or volume, with or without liquid), the injectors, the first and last step and time, and the charts: mass_flow, cumulative, penetration, diameters, histogram, columns. The charts stay open when another mesh opens; series.open opens the charts of its folder too.",
        outputs: &[],
        reads: &["path"],
        input_schema: crate::charts::charts_open_schema,
        run: crate::charts::charts_open,
    },
    Tool {
        id: "charts.show",
        version: 1,
        action: Action::Read,
        label_key: "tool-charts-show",
        summary: "Choose the chart of the window's chart panel and show or hide it (visible). chart: mass_flow (net liquid rate through the surface datums, per report interval), cumulative (net liquid through them so far), penetration (per injector), diameters (D32 of the liquid through each datum and in the flow), histogram (the droplet sizes of one datum: weight mass or droplets, cumulative up to the step or the step's interval alone, as a share in percent over log diameter) or columns (datums:<column> or spray:<column>, all of one unit: one chart has one axis). datums and injectors pick the series (left out: the first six; a seventh is refused, the six hues are never cycled). Fields left out keep the panel's; a new chart starts from its defaults. The time series' step is the cursor.",
        outputs: &[],
        reads: &[],
        input_schema: crate::charts::charts_show_schema,
        run: crate::charts::charts_show,
    },
    Tool {
        id: "charts.data",
        version: 1,
        action: Action::Read,
        label_key: "tool-charts-data",
        summary: "The data of a chart, as charts.show describes it (fields left out: the panel's chart): its title, axes (title, unit shown, factor from SI, range, ticks, log), lines (name, time and value in SI), bars (diameter range, share in percent), the cursor's time and notes on what is left out. step (left out: the player's step) places the cursor and picks the histogram's interval.",
        outputs: &[],
        reads: &[],
        input_schema: crate::charts::charts_data_schema,
        run: crate::charts::charts_data,
    },
    Tool {
        id: "charts.export",
        version: 1,
        action: Action::WriteFiles,
        label_key: "tool-charts-export",
        summary: "Write a chart (fields as charts.show; left out: the panel's chart) to path as PNG (scale pixels per point, default 2) or SVG, width x height points (default 720 x 405), in the session's theme or theme dark or light, with the cursor at step (left out: the player's step). The same layout as the window's panel: title, legend for two or more series, the y axis' title and unit on top, the series hues of the tokens in order.",
        outputs: &["path"],
        reads: &[],
        input_schema: crate::charts::charts_export_schema,
        run: crate::charts::charts_export,
    },
    Tool {
        id: "stats.at",
        version: 1,
        action: Action::Read,
        label_key: "tool-stats-at",
        summary: "The statistics of the charted run at step (left out: the player's step, else the last): from spray.csv the mass book (parcels, injected, in the flow, deposited, escaped, lost), D32 in the flow, centre of mass and per injector parcels, liquid, penetration and farthest parcel; per datum from datums.csv the gas mass flow, the liquid through it each way and net, its rate, crossings, D10, D32 and Dv50 (volumes: liquid, parcels, D32); from its histogram the droplets and mass so far and Dv10, Dv50, Dv90 from the bins; at the last step the end-of-run statistics of result.json (D10 to D43, Dv10/50/90, span, Rosin-Rammler fit, mean rate and its error). Each table names the row it took (the last at or before the step).",
        outputs: &[],
        reads: &[],
        input_schema: crate::charts::stats_at_schema,
        run: crate::charts::stats_at,
    },
    Tool {
        id: "region.set",
        version: 1,
        action: Action::Read,
        label_key: "tool-region-set",
        summary: "Add or change a region of interest (region: its number, region:1 is the first; left out: the current region, the one selected last or else added last; new: add one, up to 16). While a region is enabled, only the cells of the enabled regions show and slices, iso-surfaces, arrows and quality are computed only there; several enabled regions show their union. shape: box (center, size: full lengths along x, y, z; a new one is half the mesh's box), sphere (center, radius), slab (the cells between two planes thickness apart, the middle one through origin with normal), zone (zone: a cell zone's name), patch (patch: its name, layers: the cells along it and layers - 1 rings further in, 1 to 64), cells (cells: ids, left out: the cells picked now; rings: rings of face neighbours added, 0 to 64). A cell belongs to a box, sphere or slab when its bounding box touches the shape, so the shape is fully covered (also when it is thinner than a cell) and the border shows whole cells. cut: crinkle (the default, whole cells) or flat (box, sphere and slab only: the border cells are clipped to the shape and closed by their sections, as a flat clip plane cuts; a box's and a slab's cut is exact, a sphere's follows it to within a cell, and a sphere with no mesh node inside shows whole cells, with a note; a cell a whole-cell region takes stays whole, and where flat regions overlap a cell is cut by the one its centre lies deepest in). Changing shape replaces the region's shape; fields of another shape are refused. enabled false keeps the region but shows the whole mesh. The result lists each region with the cells it takes, its halo (the cells around it a mesh read in pieces also loads) and the size of that part of the mesh model.",
        outputs: &[],
        reads: &[],
        input_schema: crate::region::region_set_schema,
        run: crate::region::region_set,
    },
    Tool {
        id: "region.clear",
        version: 1,
        action: Action::Read,
        label_key: "tool-region-clear",
        summary: "Remove a region (region: its number; left out: the current region), or all of them (all); the regions after it move up one. With no region enabled the whole mesh shows.",
        outputs: &[],
        reads: &[],
        input_schema: crate::region::region_clear_schema,
        run: crate::region::region_clear,
    },
    Tool {
        id: "region.list",
        version: 1,
        action: Action::Read,
        label_key: "tool-region-list",
        summary: "The regions of interest: each with its shape, whether it is enabled, and what it takes (cells, halo cells, points and the size of that part of the mesh model in MiB); shown is what the enabled regions take together (null while none is enabled and the whole mesh shows).",
        outputs: &[],
        reads: &[],
        input_schema: no_input,
        run: crate::region::region_list,
    },
    Tool {
        id: "blocks.make",
        version: 1,
        action: Action::WriteFiles,
        label_key: "tool-blocks-make",
        summary: "Write a mesh and its fields as a blocked VTKHDF file (docs/blocked-vtkhdf.md, layout 1), the layout from which MurmelCraft reads a region of a large mesh without reading it all: the cells sorted along a 3-D Hilbert curve and cut into blocks of block_cells owned cells (default 65536, 16384 to 1048576), each block a partition with its own points and one layer of ghost cells (the point neighbours), global point and cell ids, the bounds and field ranges of every block, and the boundary patches as PolyData with their owner cells. mesh: the mesh to convert (a .vtu, an OpenFOAM case or polyMesh folder, or a VTKHDF file; it is read, not opened); left out, the open mesh and its fields. The file is an ordinary VTKHDF 2.4 file that VTK 9.6 and later open (9.4 and 9.5, as in ParaView 6.0 and earlier, crash on its polyhedra); it opens whole with mesh.open. The result counts the blocks, ghost cells, linear cells and polyhedra written.",
        outputs: &["out"],
        reads: &["mesh"],
        input_schema: crate::blocks::blocks_make_schema,
        run: crate::blocks::blocks_make,
    },
    Tool {
        id: "display.mesh_look",
        version: 2,
        action: Action::Read,
        label_key: "tool-display-mesh-look",
        summary: "The look the case's geometry takes the first time results (slices, iso-surfaces, streamlines, parcels, devices, block boxes) show: see_through (the default: its faces at the geometry's opacity, 25 % unless changed, with its feature edges, blended without sorting), outline (its feature edges only, faint; a click then picks the results) or faces (as the render mode says). It switches the geometry once; after that only geometry.set changes it, also when the results go away. While results show, the geometry takes this look at once too. A view default (settings.set_default kind view).",
        outputs: &[],
        reads: &[],
        input_schema: crate::extract::mesh_look_schema,
        run: crate::extract::mesh_look,
    },
    Tool {
        id: "slice.export",
        version: 1,
        action: Action::WriteFiles,
        label_key: "tool-slice-export",
        summary: "Write a slice's values as CSV at path (slice: its number, the current slice when left out): a line per section of a cell shown (not hidden, kept by the clip planes) by each plane of the slice, with plane (1 to the series' count), cell, x, y, z (the section's centroid) and area, then a column per field and component (velocity_x, velocity_y, velocity_z) named \"<field> [unit]\" with the cell's value (node fields: the mean of its nodes); fields picks the columns. Values in full precision. Returns the rows and fields written.",
        outputs: &["path"],
        reads: &[],
        input_schema: crate::extract::slice_export_schema,
        run: crate::extract::slice_export,
    },
    Tool {
        id: "display.handles",
        version: 1,
        action: Action::Read,
        label_key: "tool-display-handles",
        summary: "Show or hide the dashed outline and the drag handles (slide arrow, tilt arcs) of the clip plane or slice that carries them: the one selected last, else the slice added last, else the current clip plane. plane (a slice or clip plane id, with show true) selects that plane first, so the handles move to it. One switch for all planes; the window's Shift + H and the lit handle icon in the model tree call it. Nothing in the picture changes (exports never show them). Returns whether they show and the plane (null when none is on). A view default (settings.set_default kind view, key hide_handles).",
        outputs: &[],
        reads: &[],
        input_schema: crate::extract::handles_schema,
        run: crate::extract::handles,
    },
    Tool {
        id: "geometry.set",
        version: 1,
        action: Action::Read,
        label_key: "tool-geometry-set",
        summary: "Show, hide or restyle a geometry: the case's mesh (geometry: case, geometry:case or mesh; left out, the case's), its surface (geometry:surface, geometry.surface) or one added beside it (geometry:1 on, geometry.add). shown: its eye; hidden, it draws no faces and no edges, but its cells still give the results, so slices, iso-surfaces and streamlines stay (hiding a zone or a cell type still leaves its cells out of the results). look: see_through (its faces at its opacity with its feature edges, so the results inside show), faces (as the render mode says) or outline (its feature edges, faint). opacity: how opaque its faces are while see-through, 0.05 to 1 (0.25 unless changed). scenery (an added geometry only): surroundings, drawn with its material, casting and taking shadows, but not picked, not cut by clip planes or cutouts and not part of Fit. scale (an added geometry only): a factor on its file's coordinates. A look you set stays: the first results no longer switch it (display.mesh_look). The result's geometries lists each with its eye, look and opacity.",
        outputs: &[],
        reads: &[],
        input_schema: crate::geometry::geometry_set_schema,
        run: crate::geometry::geometry_set,
    },
    Tool {
        id: "geometry.surface",
        version: 1,
        action: Action::Read,
        label_key: "tool-geometry-surface",
        summary: "Show the surface of the open volume mesh as a geometry of its own (geometry:surface), as an STL file of the case would look: the faces only one cell has, one colour outside and another inside, hollow where a clip plane cuts it. It takes the mesh's place: shown true hides the mesh, and geometry.set shown true on the mesh hides the surface; toggle true shows the other of the two. look: faces, see_through or outline; opacity: while see-through, 0.05 to 1. lines: none (unless changed), features (creases, patch borders and open borders) or mesh (every edge). outer_only: leave out the walls of holes and of bodies inside the mesh that do not touch its outside. color: solid (one colour: display.set_color on geometry:surface, else field colour geometry) or patch (the patches' colours). The inside colour and swapped sides are display.sides, its material render.material, both with item geometry:surface; hidden patches stay hidden. Its colours do not follow display.color_by, so a slice can show a field inside a plain shell. Works on the overview of a large mesh. An STL or STEP model is its own surface: GEOM008. Returns the display with geometries. View defaults (settings.set_default kind view): mesh_surface (open meshes as their surface), mesh_surface_lines, mesh_surface_outer_only, mesh_surface_color.",
        outputs: &[],
        reads: &[],
        input_schema: crate::geometry::geometry_surface_schema,
        run: crate::geometry::geometry_surface,
    },
    Tool {
        id: "geometry.list",
        version: 1,
        action: Action::Read,
        label_key: "tool-geometry-list",
        summary: "List the geometries drawn with the results: the case's mesh (geometry:case) with its file name, eye (shown), look now, whether its look is set (look_set: by the first results or by geometry.set), the look results ask for (look_on_results), and its cells and boundary faces; then each geometry added beside it (geometry:1 on) with its name, file, eye, look, opacity, cells, boundary faces, triangles, feature edges and box; last the surface of a volume mesh (geometry:surface, geometry.surface).",
        outputs: &[],
        reads: &[],
        input_schema: crate::geometry::geometry_list_schema,
        run: crate::geometry::geometry_list,
    },
    Tool {
        id: "geometry.add",
        version: 1,
        action: Action::Read,
        label_key: "tool-geometry-add",
        summary: "Add a geometry beside the case's, for display only: any mesh MurmelCraft reads (an STL, a surface .vtkhdf, a .vtu or .vtkhdf volume mesh, an OpenFOAM case), drawn by its boundary faces, lit, in its own colour (field colour geometry unless display.set_color gives it one), with its feature edges (faces meeting at more than 35 degrees, and open borders) while it is see-through or an outline or the render mode draws edges. Needs no open mesh; up to 16 geometries, one file a call. look: faces (the default), see_through or outline; opacity: while see-through, 0.05 to 1 (0.25 unless given). It gives no results and no cells, but clicks and measurements land on it, and the clip planes cut it as they cut the case. Its id is geometry:<n> in the order added; the result's added lists it. Saved in session files (1.25) and read again on loading. A STEP file (.step, .stp) is read in metres and tessellated by KoflCraft's shared crate; CAD faces it cannot triangulate are warned about (GEOM006), an unreadable file is GEOM005. scale: a factor on the file's coordinates (1 unless given; 1000 puts a STEP file beside a model in millimetres, 0.001 a millimetre STL beside a model in metres; out of 1e-9 to 1e9 is GEOM007). scenery: true adds it as surroundings of the model (a room, a table or a duct round a part): drawn with its material and in the shadows, but not picked, not cut and not part of Fit. fit: true frames all that is shown afterwards (the last of several files); the first thing in an empty view is framed anyway.",
        outputs: &[],
        reads: &["path"],
        input_schema: crate::geometry::geometry_add_schema,
        run: crate::geometry::geometry_add,
    },
    Tool {
        id: "porous.new",
        version: 1,
        action: Action::Read,
        label_key: "tool-porous-new",
        summary: "Start a porous structure from KoflCraft's starter file (koflcraft.porous 1.0, docs/porous.md of KoflCraft) and show it: family tpms (a gyroid sheet, 5 mm cells, 0.4 mm wall; two cells each way) or honeycomb (square channels, 400 cpsi, 4 mil wall; four pitches across, one long). It is drawn live by a ray cast of its solid field on the GPU, from the WGSL KoflCraft's crate mesh-porous writes for it, so the picture is the field KoflCraft meshes; in the numbers of the file (a 5 mm cell spans 5 units), with or without a mesh (without one the view frames it). It replaces the structure shown; porous.save keeps it. The result's porous says what is shown (as porous.status).",
        outputs: &[],
        reads: &[],
        input_schema: crate::porous::new_schema,
        run: crate::porous::porous_new,
    },
    Tool {
        id: "porous.open",
        version: 1,
        action: Action::Read,
        label_key: "tool-porous-open",
        summary: "Open a porous structure file (koflcraft.porous 1.0 to 1.2: TOML with [[zone]] entries, each a TPMS lattice or a honeycomb in its frame, from 1.1 a [housing] and from 1.2 gradings) and show its first zone as porous.new does, in its housing if it names one (beside the file); without the housing's file, or with one that has no inside, the plain cells show and porous.housing.problem says why. The file is checked as KoflCraft checks it; a file it refuses opens nothing, and PORO001 lists each problem with where it is (zone[0].generator.wall, say).",
        outputs: &[],
        reads: &["path"],
        input_schema: crate::porous::open_schema,
        run: crate::porous::porous_open,
    },
    Tool {
        id: "porous.set",
        version: 1,
        action: Action::Read,
        label_key: "tool-porous-set",
        summary: "Change the porous structure shown; what is left out stays. family: tpms or honeycomb (another family starts from its starter). TPMS: type (gyroid, schwarz_p, schwarz_d, iwp, neovius, fischer_koch_s, frd, lidinoid, split_p, or formula), formula (your own f(X, Y, Z), periodic in 2 pi; sets the type to formula), form (sheet: a wall of thickness wall between two fluids; network: the solid where f < level; surface: the zero set alone, no walls; switching keeps the wall and level aside), cell (one size or three), wall, level. Honeycomb: shape (square, rectangle, hexagon, triangle), cpsi or pitch (each replaces the other; a rectangle gets the second number it needs), aspect, wall or wall_mil (each replaces the other), fillet. cells: the unit cells shown along each lattice axis, 1 to 16 (honeycomb z: lengths of the longer pitch); in a housing the structure fills the housing and cells are not used. shown: draw it or not. In a housing (porous.house) also: show (structure: the structure alone with its fillets, the housing's own surface see-through round it; solid: housing and structure as the one solid porous.surface writes); housing_kind (solid: the file is the housing's metal; flow: the space inside it) and housing_units (mm, cm, m or in for an STL), each finding the ports again; housing_wall (the wall round a flow space, 0 for none); port {name, then what changes: rename, role inlet or outlet, passage both, a or b (the two sides of a TPMS sheet or the two sets of channels; a or b closes the other with a seal), clear (free space before the structure), across housing or port, seal (that layer's thickness)}; ports (the whole list); join {fillet (the radius where the walls meet), ramp (the band over which walls thicken towards the housing), ramp_to (a wall's thickness there) or ramp_add (a network's), skin (a closed layer on the housing's wall), fill_below (channels of which less than this share stays open are filled)}, 0 taking each away; usual_join (true: back to the join porous.house gives); origin (where the cells start) and along (the way the structure's z axis, a honeycomb's channels, runs). A join or a place never changed follows a new type or size. How walls and cells change across the part is porous.grade; another family starts without it, and another form keeps the wall's grading aside with the wall. The changed file is checked as KoflCraft checks it: a change it refuses leaves the structure as it was (PORO001 says why). A new type or formula builds the preview's shader again; sizes and walls are uniforms, drawn the next frame.",
        outputs: &[],
        reads: &[],
        input_schema: crate::porous::set_schema,
        run: crate::porous::porous_set,
    },
    Tool {
        id: "render.set",
        version: 1,
        action: Action::Read,
        label_key: "tool-render-set",
        summary: "Set how surfaces are lit (render settings): environment head_light (one light at the eye with a fixed ambient part, the flat look for reading meshes and results; materials show only their colour and opacity), studio (a dark studio with key, fill and rim soft boxes and a strip light), soft_box (one large soft box above a light surround), outdoor (sky, ground and sun) or sky (a sky of your own, opened with sky); sky: the file of a panorama of all directions, twice as wide as high, in the Radiance format (.hdr), which lights the model and shows in what mirrors; it is brought to the brightness of the other lights, takes the environment sky and stays with the model (follow_view false) unless they are given too; its brightest spot, its sun if it is small, lies at azimuth and keeps its own height (elevation does not count); sky_behind: the sky shows behind the model (false unless changed); exposure in stops, -3 to 3 (0 unless changed); follow_view: the lights turn with the view (true, the default) or stay with the model as it turns. The main light (the studio's key, the soft box, the sun outdoors) is the sun: azimuth (degrees round the up axis from the viewer, or from -Y when the lights stay with the model and Z is up; negative to the left, -180 to 180, -45 unless changed) and elevation (degrees above the horizon, 5 to 90, 35 unless changed); sun: it casts shadows between the parts (true unless changed); ground: a shadow on a ground under the model's lowest point (true unless changed); occlusion: how much the surround darkens where it is hidden (ambient occlusion, 0 to 1, 0.6 unless changed). Shadows and occlusion show in every environment but the head light. smooth: shade surfaces smoothly with every light, a normal blended from the faces meeting at each point (Phong shading; true unless changed); crease_deg: faces meeting at more than this many degrees keep a sharp edge (0 to 180, 30 unless changed). Surfaces are shaded physically (metal and roughness, GGX, Karis 2013) in every environment but the head light; results coloured by a field always stay matte, so their colours read as the colour bar says. up: the model's up direction (x, y, z, -x, -y or -z; z unless changed), for the sun's height, the ground and the floor; floor: a visible floor under the model (false unless changed; its material: render.material item floor); floor_height: how far it lies above the model's lowest point, in model units (0 unless changed, negative below). What is left out stays. A view default (settings.set_default kind view: environment, exposure, follow_view, material, shadows, smooth, crease_deg, up, floor, sky, sky_behind).",
        outputs: &[],
        reads: &["sky"],
        input_schema: crate::look::set_schema,
        run: crate::look::render_set,
    },
    Tool {
        id: "render.material",
        version: 1,
        action: Action::Read,
        label_key: "tool-render-material",
        summary: "Set what surfaces are made of. item: all (left out: the material of every surface without one of its own), porous (the porous structure), floor (the floor under the model, render.set floor), or an item with faces: mesh (geometry:case), geometry:<n>, slice:<n>, iso:<n>, stream:<n>, surface:<n>, datum:<n>, liquid, arrows, parcels, devices, or particles (the surface of SPH particles, particles.set form surface); up to 15 items have their own (LOOK002). preset first (matte, satin, plastic, rubber, ceramic, chrome, steel, brushed_steel, aluminium, titanium, gold, copper, brass, glass, water, oil, fuel, syrup, milk, liquid_metal; metals and liquids bring their colour, the others take the item's), then each value given over it: color (#rrggbb, or item for the item's own colour), metallic, roughness, clearcoat, clearcoat_roughness (0 to 1 each), opacity (0.05 to 1; below 1 the faces are blended as see-through results are), refraction (the index of refraction of a clear body, 1 to 2.5: water 1.333, oil 1.47, glass 1.52; 0: none), which bends what lies behind it in every environment but the head light, where the opacity is used instead, and tint_depth (how far light goes through a clear body until white has become its colour, in model units; 0: a tenth of the size of what is shown). Four clear bodies behind one another are told apart; a metal bends nothing. reset: an item back to the look of every surface, all back to matte. Metal, roughness and the clear coat show in every environment but the head light (render.set); a result coloured by a field stays matte. The result lists the look and the items' own materials.",
        outputs: &[],
        reads: &[],
        input_schema: crate::look::material_schema,
        run: crate::look::render_material,
    },
    Tool {
        id: "render.status",
        version: 1,
        action: Action::Read,
        label_key: "tool-render-status",
        summary: "The render settings: environment, exposure, follow_view, physical (whether materials show their metal, roughness and clear coat: any environment but the head light), the material of every surface (preset when it is one unchanged, color or item, metallic, roughness, clearcoat, clearcoat_roughness, opacity), the items' own materials by item id, and the presets and environments there are.",
        outputs: &[],
        reads: &[],
        input_schema: crate::look::empty_schema,
        run: crate::look::render_status,
    },
    Tool {
        id: "porous.house",
        version: 1,
        action: Action::Read,
        label_key: "tool-porous-house",
        summary: "Put the porous structure shown into a housing: a closed surface in an STL or STEP file. path left out takes the surface open in the view (the mesh, else the last geometry added). units: mm (unless given), cm, m or in for an STL; a STEP file brings its own. kind: solid (the file is the housing's metal, its bores open at the ports) or flow (the file is the space inside, closed at the ports); left out it is found from the surface. wall: put a wall this thick round a flow space. The openings become ports (two are named inlet and outlet, more of them port_1, port_2, ...), a honeycomb's channels run from the first to the last, and the usual join is set: a TPMS lattice gets a fillet and a ramp, a honeycomb a skin. The structure then fills the housing's inside, cut to its wall, and is drawn live inside the see-through housing; porous.set changes the ports and the join, porous.surface writes the one closed solid, porous.unhouse takes it out. A surface that is not closed, or whose inside leaks, is refused with the place (PORO001).",
        outputs: &[],
        reads: &["path"],
        input_schema: crate::porous::house_schema,
        run: crate::porous::porous_house,
    },
    Tool {
        id: "porous.grade",
        version: 1,
        action: Action::Read,
        label_key: "tool-porous-grade",
        summary: "Let walls and cells of the porous structure shown change in size across the part (KoflCraft's grading, koflcraft.porous 1.2), drawn live. What is left out stays, null takes it away. thickness (the wall of a sheet or a honeycomb; a network's struts) and cell (the cell sizes) each hold profiles along x, y, z and r (the distance from the structure's z axis), in the structure's own frame and units: {kind: constant, value}, {kind: linear or smooth, over: [start, end], from, to}, {kind: power, over, from, to, exponent} or {kind: table, points: [[place, value], ...]} (up to 16, straight between them), each constant beyond its ends; a formula of the names in porous.names (x, y, z, r, d_housing: the distance to the housing's wall, d_<port>, d_<datum>) with + - * / ^, sin, cos, exp, sqrt, abs, min, max, clamp(v, lo, hi), mix(a, b, t) and smoothstep(lo, hi, v), for the cells also one per axis {x, y, z}; and combine: product (factors on the wall or cell set by porous.set, the default) or sum (lengths added to it; the only way for a network). A profile of cell changes the size along its own axis and is met exactly; a formula of cell changes it anywhere, and the cells come as near to it as they can without tearing. blend {type, formula, level, weight}: the TPMS turns into a second type where weight (profiles and a formula, held to 0 to 1) goes from 0 to 1. around: a whole number of cells round the z axis, cell x then being the size along r. datums: named places formulas measure from, {name, point} or {name, axis: {through, along}} or {name, plane: {through, normal}} in the file's coordinates, the whole list. The result's porous.graded says what came of it: the thinnest and thickest wall and the smallest and largest cell along each axis, each with its place, where a cell is farthest from the size asked (farthest_from_asked), and problems (a wall that is gone or fills its cell, with the place): nothing is limited silently. What cannot be drawn (a cell size of 0, an unknown name) is refused (PORO001) and leaves the structure as it was.",
        outputs: &[],
        reads: &[],
        input_schema: crate::porous::grade_schema,
        run: crate::porous::porous_grade,
    },
    Tool {
        id: "porous.unhouse",
        version: 1,
        action: Action::Read,
        label_key: "tool-porous-unhouse",
        summary: "Take the porous structure out of its housing: ports, join and the place found for it go, and the plain cells show again. The housing's surface stays in the view.",
        outputs: &[],
        reads: &[],
        input_schema: crate::porous::empty_schema,
        run: crate::porous::porous_unhouse,
    },
    Tool {
        id: "porous.status",
        version: 1,
        action: Action::Read,
        label_key: "tool-porous-status",
        summary: "What porous structure is shown: open (false without one), path, changed (since read or saved), units, zone, family, generator (the zone's definition as in the file), frame, join and grade (as in the file), datums, names (what the formulas of porous.grade may use), extent (from where to where x, y, z and r run in what is shown, in the structure's frame), graded (null for even walls and cells; else the thinnest and thickest wall and the smallest and largest cell along each axis with their places, farthest_from_asked and problems), housing (null without one; else as in the file, with path, problem (why the structure is not in it, or null), show and the openings found in its surface: middle, outward direction, radius and whether it is likely a port), cells, shown, and bounds (the box shown, as the view shows it).",
        outputs: &[],
        reads: &[],
        input_schema: crate::porous::empty_schema,
        run: crate::porous::porous_status,
    },
    Tool {
        id: "porous.save",
        version: 1,
        action: Action::WriteFiles,
        label_key: "tool-porous-save",
        summary: "Write the porous structure shown to path as a koflcraft.porous file (1.1 with a housing, named as seen from path, 1.2 with a grading), which KoflCraft reads (kofl porous inspect, cell and body) and porous.open opens again; the comments of a starter are not kept.",
        outputs: &["path"],
        reads: &[],
        input_schema: crate::porous::save_schema,
        run: crate::porous::porous_save,
    },
    Tool {
        id: "porous.surface",
        version: 1,
        action: Action::WriteFiles,
        label_key: "tool-porous-surface",
        summary: "Make the exact surface of the cells shown, with KoflCraft's code (the unit cell of kofl porous cell: marching tetrahedra on a grid of resolution cubes along the shortest period, 32 unless given, closed at the box for a sheet, a network and a honeycomb; graded walls and cells give the piece shown), or in a housing the one closed solid that housing and structure make (KoflCraft's kofl porous body; resolution left out takes the grid the walls need, seconds to a minute), and write it to path as a binary STL in the file's coordinates. show (true unless false) adds it beside an open mesh as a geometry (geometry.add), or opens it as the mesh without one (mesh.open), and hides the preview. The result's report is KoflCraft's (solid fraction, porosity, wetted area, hydraulic diameter; a sheet's measured wall, a honeycomb's numbers beside their closed forms; in a housing also the passages with the ports each reaches, loose parts and closed pockets, ok and problems). A grid too large is refused (PORO003).",
        outputs: &["path"],
        reads: &[],
        input_schema: crate::porous::surface_schema,
        run: crate::porous::porous_surface,
    },
    Tool {
        id: "porous.close",
        version: 1,
        action: Action::Read,
        label_key: "tool-porous-close",
        summary: "Close the porous structure shown, saved or not (porous.save first keeps it).",
        outputs: &[],
        reads: &[],
        input_schema: crate::porous::empty_schema,
        run: crate::porous::porous_close,
    },
    Tool {
        id: "cutout.set",
        version: 1,
        action: Action::Read,
        label_key: "tool-cutout-set",
        summary: "Add or change a cutout (cutout: its number, cutout:1 is the first; left out: the one selected last, else added last; new: add one, up to 8): a box, sphere or cylinder that takes away what lies inside it, so you look into the domain onto the results. shape: box (the default), sphere or cylinder; centre; size: one number or three (a box's lengths across its axis and along it; a sphere's diameter; a cylinder's diameter and, third, its length), or radius and length; axis: a box's or cylinder's main axis (z unless given); invert: keep only the inside; targets: what it cuts, geometry (the default: the case's and the added geometries), results, all, or a list of ids (a list cuts the kinds it names); enabled: its eye. A new one is a box half the mesh's size about its centre. The cut is open and made on the GPU: moving it builds nothing again, clicks pass through its hole. The result's cutout lists it.",
        outputs: &[],
        reads: &[],
        input_schema: crate::cutout::cutout_set_schema,
        run: crate::cutout::cutout_set,
    },
    Tool {
        id: "cutout.clear",
        version: 1,
        action: Action::Read,
        label_key: "tool-cutout-clear",
        summary: "Remove a cutout (cutout: its number; left out, the one selected last, else added last) or all of them (all); the ones after it move up one.",
        outputs: &[],
        reads: &[],
        input_schema: crate::cutout::cutout_clear_schema,
        run: crate::cutout::cutout_clear,
    },
    Tool {
        id: "datum.set",
        version: 1,
        action: Action::Read,
        label_key: "tool-datum-set",
        summary: "Add or change a datum surface (datum: its number, datum:1 is the first; left out: the one selected last, else added last; new: add one, up to 8): the field shown drawn on a shape, the way a slice draws it on a plane, or on a geometry added beside the case. shape: sphere (a new one's default), box or cylinder, with centre, size (one number or three: a box's lengths across its axis and along it; a sphere's diameter; a cylinder's diameter and, third, its length), or radius and length, and axis (z unless given): cut through the cells' tetrahedra where the shape's signed distance is zero, by the marching tetrahedra slices use, so its values match theirs. geometry: an added geometry's id (geometry:<n>) to draw the field on its faces instead, each point with the field of the case's cell holding it (inverse distance weighted node values, as a probe reads them; points outside the case have none), or null for the shape again; giving a shape, centre or size goes back to the shape too. A new one is a sphere a quarter of the mesh's smallest side across, about its centre. Flat clip planes cut it as they cut slices; it is a result for the clip planes' and cutouts' targets. Coloured by the field shown on its colour bar, else in its own colour (display.set_color on datum:<n>, field colour datum); display.opacity sees through it. enabled: its eye. Not drawn on a mesh open as an overview yet. The result's datum lists it with its triangles.",
        outputs: &[],
        reads: &[],
        input_schema: crate::datum::datum_set_schema,
        run: crate::datum::datum_set,
    },
    Tool {
        id: "datum.clear",
        version: 1,
        action: Action::Read,
        label_key: "tool-datum-clear",
        summary: "Remove a datum surface (datum: its number; left out, the one selected last, else added last) or all of them (all); the ones after it move up one.",
        outputs: &[],
        reads: &[],
        input_schema: crate::datum::datum_clear_schema,
        run: crate::datum::datum_clear,
    },
    Tool {
        id: "liquid.set",
        version: 1,
        action: Action::Read,
        label_key: "tool-liquid-set",
        summary: "Show the liquid of a two-phase (volume-of-fluid) result as one closed surface that keeps its volume, or change it. field: the liquid's share of each cell, 0 to 1 (left out: volume_fraction, alpha.water and the like, found by name; LIQUID001 when none is). Unlike an iso-surface at one half, which loses threads, sheets and drops thinner than about three cells, the surface is placed so that every stretch of it encloses the volume its cells hold, on any cell shapes; liquid joined in the result stays joined, pieces apart in it stay apart; it is closed with lids where the liquid touches the boundary of the mesh, and the bumps of the cells' size are evened out without changing the volume. color: solid (display.set_color on liquid, else field colour liquid) or field (the field shown, on its colour bar). thin: liquid thinner than the cells, whose shape the cells do not resolve, in a colour of its own (field colour liquid_thin). enabled: its eye; left out, it shows. Flat clip planes cut it, hidden cells take their part of it away, display.opacity sees through it. It is made again at each step of a series. The result's liquid gives volume (the sum over the cells), volume_drawn (what the surface encloses), volume_mist (spread too thinly to be drawn), pieces, bubbles (gas enclosed in it), thin_share (the share of the volume thinner than the cells: no cell within two of it is filled to nine tenths) and triangles. A new one starts from your defaults (settings.set_default kind liquid); view default liquid opens two-phase results with it. Not on the overview of a large mesh: LIQUID002.",
        outputs: &[],
        reads: &[],
        input_schema: crate::liquid::liquid_set_schema,
        run: crate::liquid::liquid_set,
    },
    Tool {
        id: "liquid.clear",
        version: 1,
        action: Action::Read,
        label_key: "tool-liquid-clear",
        summary: "Take the liquid's surface away, with its colour and opacity (LIQUID003 when none is there).",
        outputs: &[],
        reads: &[],
        input_schema: crate::liquid::liquid_clear_schema,
        run: crate::liquid::liquid_clear,
    },
    Tool {
        id: "gas.set",
        version: 1,
        action: Action::Read,
        label_key: "tool-gas-set",
        summary: "Show flames, smoke and fog from the result's fields, or change them. part: fire (gives light in the colour of a glowing body at its temperature, by Planck's law), glow (gives light in a colour of your own: a reaction rate, a flame front, a pressure wave), smoke (takes light away) or fog (sends light on, mostly ahead); all four can show at once, each from one field. field: what it is made from (left out: temperature for fire, heat_release_rate for glow, soot for smoke, fog for fog, found by name; GAS001 when none is); component of a vector. The part is absent where the field is at from, full at to, and between grows by power (to below from: the other way round); left out, fire goes from 1300 K to the highest temperature, the others over all values of the step shown. Give both for a series, so that its steps compare. brightness (fire, glow): 1 is the light of white paper from a tenth of the model's longest side; density (smoke, fog): 1 lets 37 % of the light through a tenth of the longest side, depth in the result says how far that is. color: glow, smoke and fog. temperature: the field (K) fire is coloured by when field is another. enabled: the eye of the part, or of all when part is left out; left out, it shows. detail: normal (2 million grid cells over the mesh's box) or fine (12 million). Nothing is added that the fields do not hold: no flicker, no smoke that was not computed. Clip planes and cutouts cut it. In a ray-traced picture (export.image ray_traced) the flames light what stands round them and light is sent on as often as it is; the live picture follows light sent on once. New parts start from your defaults (settings.set_default kind gas). Not on the overview of a large mesh: GAS002.",
        outputs: &[],
        reads: &[],
        input_schema: crate::gas::gas_set_schema,
        run: crate::gas::gas_set,
    },
    Tool {
        id: "gas.clear",
        version: 1,
        action: Action::Read,
        label_key: "tool-gas-clear",
        summary: "Take flames, smoke and fog away, or only one part (GAS003 when it is not there).",
        outputs: &[],
        reads: &[],
        input_schema: crate::gas::gas_clear_schema,
        run: crate::gas::gas_clear,
    },
    Tool {
        id: "schlieren.set",
        version: 1,
        action: Action::Read,
        label_key: "tool-schlieren-set",
        summary: "Make or change the schlieren image of the result and show it on the slices, the walls and a 2-D result (the field schlieren, coloured grey from black 0 to white 1; the colour look colours by hue). look: exponential (exp(-k |g| / g_ref), Quirk and Karni 1996: every density gradient dark), knife_edge (1/2 + 1/2 tanh(k g.d / g_ref), the gradient's component along angle in the image), colour (hue the gradient's direction in the image, brightness 1 - exp(-k |g| / g_ref)) or shadowgraph (1/2 - 1/2 tanh(k lap / s_ref), the Laplacian across the light). g is the gradient of n - 1 across the light (its part along the light left out), g_ref and s_ref the 99th percentile over the cells (at least a thousandth of the largest). n - 1 is K rho by Gladstone-Dale (air's K, or the mixture's from the Y_ species), else from the temperature at 1 atm (rho = p0 / (R T)), else the field named in source as it is. sensitivity: k (0.001 to 1000, a new image's from your defaults, else 3). angle: the knife edge's angle (degrees; 0 the image's right, 90 its up). light: view (the view's direction now; on a 2-D mesh its thin axis from the side the view looks from), an axis (x, -y, +z) or a vector; up: the image's up. Fields left out keep the image's; a new one starts from your defaults and the view. enabled: its eye (colouring by it, or back to the colouring before); left out, a new one shows and a hidden one stays hidden. The field is made again at each step of a series and kept in session files. The result's schlieren lists it and what n was made from.",
        outputs: &[],
        reads: &[],
        input_schema: crate::schlieren::schlieren_set_schema,
        run: crate::schlieren::schlieren_set,
    },
    Tool {
        id: "schlieren.clear",
        version: 1,
        action: Action::Read,
        label_key: "tool-schlieren-clear",
        summary: "Take the schlieren image away: the colouring goes back to what it was before, the field schlieren goes. Refused while an iso-surface, the arrows or a streamline set is made from it.",
        outputs: &[],
        reads: &[],
        input_schema: crate::schlieren::schlieren_clear_schema,
        run: crate::schlieren::schlieren_clear,
    },
    Tool {
        id: "block.open",
        version: 1,
        action: Action::Read,
        label_key: "tool-block-open",
        summary: "Open a block topology of KoflCraft's block mesher (koflcraft.block-topology 1.0 or 1.1, the topo.json kofl mesh grids), or the 2D blocks of a section (koflcraft.section-blocks, the blocks.json that kofl mesh PART PLAN --cells quads --plan writes, with its settings.json beside it), in the Blocking editor. 2D blocks show flat: an open mesh closes, the view turns straight to the section in parallel projection, and the cells they give are drawn thin under the block edges; the result has kind 2d, the counts, KoflCraft's summary and the selection. A topology: its blocks drawn over the wall with the depth cues of its look (block.look), its check listed. Its first STL or surface file (beside it, under the name it gives) opens as the mesh unless open already, see-through at the look's wall opacity; without one, a mesh must be open (BLOCKING006). Walls named by a patch map or STEP faces are not read yet (warning BLOCKING003). Replaces an open blocking; stays open when another mesh opens. The result lists corners, edges, faces, blocks, patches, the walls read, the check, the selection and the look.",
        outputs: &[],
        reads: &["path"],
        input_schema: crate::block::open_schema,
        run: crate::block::block_open,
    },
    Tool {
        id: "block.save",
        version: 1,
        action: Action::WriteFiles,
        label_key: "tool-block-save",
        summary: "Write the open blocking as KoflCraft's topology file (JSON, koflcraft.block-topology 1.1 when a corner is tied, else 1.0, written by the shared crate) to path, else to the file it was opened from or saved to last; kofl mesh grids it. The walls keep the names the file gives them, relative to its folder. 2D blocks are written as their blocks.json with the picture blocks.svg beside it, and into another folder (made if it is not there) with their settings.json; files names all of them, and kofl mesh PLAN/blocks.json makes the mesh.",
        outputs: &["path"],
        reads: &[],
        input_schema: crate::block::save_schema,
        run: crate::block::block_save,
    },
    Tool {
        id: "block.close",
        version: 1,
        action: Action::Read,
        label_key: "tool-block-close",
        summary: "Close the open blocking or 2D blocks; the mesh stays.",
        outputs: &[],
        reads: &[],
        input_schema: crate::block::no_input,
        run: crate::block::block_close,
    },
    Tool {
        id: "block.info",
        version: 1,
        action: Action::Read,
        label_key: "tool-block-info",
        summary: "The open blocking: path, corners, edges, faces, blocks, patches, surfaces, the walls read (points, triangles), notes, the check, the selection with each item's details (a corner's place and blocks, an edge's curve, distribution, cells and length, a face's blocks, patch and surface, a block's corners, cells and issues), the click filter and the look. Of 2D blocks: every block with its cells, corners, least scaled Jacobian and grade, and every corner with its place in the section, whether it lies on the wall and whether it is held where it was moved to.",
        outputs: &[],
        reads: &[],
        input_schema: crate::block::no_input,
        run: crate::block::block_info,
    },
    Tool {
        id: "block.check",
        version: 1,
        action: Action::Read,
        label_key: "tool-block-check",
        summary: "The live check of the open blocking by the crate MurmelCraft shares with KoflCraft (mesh-blocking): passed, the list the Blocking panel shows (blocks, cells, points, chains, each issue with its kind, message and the blocks it names), and KoflCraft's own block.check answer (counts, chains, faces, the keep-or-relax class of the walls' edges) or why it refuses. The check warns and never takes an edit back.",
        outputs: &[],
        reads: &[],
        input_schema: crate::block::no_input,
        run: crate::block::block_check,
    },
    Tool {
        id: "block.select",
        version: 1,
        action: Action::Read,
        label_key: "tool-block-select",
        summary: "Select corners, edges, faces and blocks of the open blocking by id: corner:<n>, edge:<a>-<b>, face:<a>-<b>-<c>-<d> (corners in any order: a face two blocks share has one id) or block:<n>, numbered as in the file from 0; of 2D blocks corner:<n> or block:<n>, numbered as in KoflCraft's picture from 1. add adds (an item already selected is taken out); else the items replace the selection; clear clears it first. The selection is drawn in the selection colour over everything.",
        outputs: &[],
        reads: &[],
        input_schema: crate::block::select_schema,
        run: crate::block::block_select,
    },
    Tool {
        id: "block.pick",
        version: 1,
        action: Action::Read,
        label_key: "tool-block-pick",
        summary: "Pick the item of the open blocking under a point of the view (ndc, -1..1 each way, y up), as a click does: corners and edges within 8 pixels of it, faces under it; what is in front wins, and of items at one place corners before edges before faces (block.filter limits it to one kind; blocks are picked through their faces). Of 2D blocks: a corner within 8 pixels, else the block under the point. add adds it (Shift + click); else it replaces the selection, and a click on nothing clears it. The result's picked names it.",
        outputs: &[],
        reads: &[],
        input_schema: crate::block::pick_schema,
        run: crate::block::block_pick,
    },
    Tool {
        id: "block.filter",
        version: 1,
        action: Action::Read,
        label_key: "tool-block-filter",
        summary: "What a click in the view picks in the Blocking editor: any (corners before edges before faces at one place), corners, edges, faces or blocks.",
        outputs: &[],
        reads: &[],
        input_schema: crate::block::filter_schema,
        run: crate::block::block_filter,
    },
    Tool {
        id: "block.look",
        version: 1,
        action: Action::Read,
        label_key: "tool-block-look",
        summary: "The look of the open blocking (its depth cues, the maintainer's cards 13 and 14): hidden (block edges behind the wall dimmed and dashed, shown, or off), dim (how much background a hidden edge takes on), fade (depth fade of the farthest edges, 0 off), halos (a gap about each edge in front), rock (the window rocks the view while the pointer rests), wall_opacity (the see-through wall), line_px and corner_px. Fields left out keep theirs; a new blocking starts from your defaults (settings.set_default kind blocking).",
        outputs: &[],
        reads: &[],
        input_schema: crate::block::look_schema,
        run: crate::block::block_look,
    },
    Tool {
        id: "block.new",
        version: 1,
        action: Action::WriteFiles,
        label_key: "tool-block-new",
        summary: "Start a new, empty blocking on the open mesh (its wall) and write it to path at once (koflcraft.block-topology 1.0 while no corner is tied); corners are then placed with block.add_vertex. A mesh must be open (BLOCKING006). Replaces an open blocking.",
        outputs: &["path"],
        reads: &[],
        input_schema: crate::block::new_schema,
        run: crate::block::block_new,
    },
    Tool {
        id: "block.add_vertex",
        version: 1,
        action: Action::Read,
        label_key: "tool-block-add-vertex",
        summary: "Place a corner of the open blocking (an edit of the shared crate, one step of block.undo): at typed coordinates (point), or where a click at ndc lands: on the front corner within 8 pixels (then that corner is picked and none placed), else on the work plane (the clip plane that cuts), else on the wall drawn there (BLOCKING009 over empty space). The new corner is selected (add: added to the selection). The result's added is its number, target what the click landed on. The snap to sharp lines and triangle corners comes with KoflCraft stage K3.",
        outputs: &[],
        reads: &[],
        input_schema: crate::block::add_vertex_schema,
        run: crate::block::block_add_vertex,
    },
    Tool {
        id: "block.move_vertex",
        version: 1,
        action: Action::Read,
        label_key: "tool-block-move-vertex",
        summary: "Move a corner of the open blocking: to typed coordinates (to), by a vector (by), or dragged to a point of the view (ndc): in the work plane when it lies on it, else in the plane through it across the view. Inside a gesture (journal.group, a held pointer) all moves are one step of block.undo. The check runs again and never takes the move back.",
        outputs: &[],
        reads: &[],
        input_schema: crate::block::move_vertex_schema,
        run: crate::block::block_move_vertex,
    },
    Tool {
        id: "block.remove_vertex",
        version: 1,
        action: Action::Read,
        label_key: "tool-block-remove-vertex",
        summary: "Remove corners of the open blocking that nothing uses (vertices, else the selected corners), as one step; a corner of a block, an edge or a face is refused (BLOCKING007). Higher numbers move down.",
        outputs: &[],
        reads: &[],
        input_schema: crate::block::remove_vertex_schema,
        run: crate::block::block_remove_vertex,
    },
    Tool {
        id: "block.weld_vertices",
        version: 1,
        action: Action::Read,
        label_key: "tool-block-weld-vertices",
        summary: "Weld corners of the open blocking: each pair's first corner is put onto its second, which takes its place in every block, edge and face (KoflCraft's block.weld_vertices, one edit and one step). Faces brought together become shared. Refused when a weld would put two corners of one block on one point (BLOCKING007). The corners kept are selected.",
        outputs: &[],
        reads: &[],
        input_schema: crate::block::weld_vertices_schema,
        run: crate::block::block_weld_vertices,
    },
    Tool {
        id: "block.set_tie",
        version: 1,
        action: Action::Read,
        label_key: "tool-block-set-tie",
        summary: "Tie a corner of the open blocking to a fixed point, a line or the wall of one of its surfaces, or free it (tie left out); file format 1.3 is written while a corner is tied. Its mark takes the tie's shape: free a square, wall a dot, line a diamond, fixed point a triangle. One step of block.undo.",
        outputs: &[],
        reads: &[],
        input_schema: crate::block::set_tie_schema,
        run: crate::block::block_set_tie,
    },
    Tool {
        id: "block.undo",
        version: 1,
        action: Action::Read,
        label_key: "tool-block-undo",
        summary: "Step back the last edit of the open blocking (the Blocking editor's own history: placed, moved, welded, removed and tied corners; one drag is one step). BLOCKING008 when there is none.",
        outputs: &[],
        reads: &[],
        input_schema: crate::block::no_input,
        run: crate::block::block_undo,
    },
    Tool {
        id: "block.redo",
        version: 1,
        action: Action::Read,
        label_key: "tool-block-redo",
        summary: "Take the last undone edit of the open blocking again. BLOCKING008 when there is none.",
        outputs: &[],
        reads: &[],
        input_schema: crate::block::no_input,
        run: crate::block::block_redo,
    },
    Tool {
        id: "block.tool",
        version: 1,
        action: Action::Read,
        label_key: "tool-block-tool",
        summary: "The tool the pointer works with in the Blocking editor: select (a click picks), corners (a click places a corner where it lands, or picks the corner there), move (a drag moves a corner; dropped on another corner it is welded).",
        outputs: &[],
        reads: &[],
        input_schema: crate::block::tool_schema,
        run: crate::block::block_tool,
    },
    Tool {
        id: "block.hover",
        version: 1,
        action: Action::Read,
        label_key: "tool-block-hover",
        summary: "What the pointer is over in the Blocking editor (ndc; left out: nothing): the target a click would land on (a corner, the work plane, the wall) for the snap marker, the corner there drawn larger; except leaves out the corner being dragged. With the Section tool the preview is the squared section of the duct under the pointer and its four corners, with Extrude the outside face under it (front: its whole front), with Split the cut through the edge under it at the nearest cell border, with Connect what a click on the outside face under it would do (pick, fill, bridge, corner, gap, weld with front = Shift, or refused with the reason) and the block it would build.",
        outputs: &[],
        reads: &[],
        input_schema: crate::block::hover_schema,
        run: crate::block::block_hover,
    },
    Tool {
        id: "block.ring",
        version: 1,
        action: Action::Read,
        label_key: "tool-block-ring",
        summary: "Set the ring of the next block of the open blocking: up to eight corners in the order picked (the Corners tool fills it click by click and builds the block at the eighth); empty or left out: clear it (Esc). Not an edit of the blocking.",
        outputs: &[],
        reads: &[],
        input_schema: crate::block::ring_schema,
        run: crate::block::block_ring,
    },
    Tool {
        id: "block.add_block",
        version: 1,
        action: Action::Read,
        label_key: "tool-block-add-block",
        summary: "Build a block of the open blocking on eight corners (KoflCraft's block_of_corners, shared crate): the four of one face in any order, then the four across in any order; old corners by number, new ones by point and tie; left out: the ring of the Corners tool. The rings are ordered and paired and the block turned right-handed; it takes the cells of the chains it joins and the look's cells for the rest; its faces on a wall go to the patch named as the surface, the others to open. One step of block.undo; the new block is selected.",
        outputs: &[],
        reads: &[],
        input_schema: crate::block::add_block_schema,
        run: crate::block::block_add_block,
    },
    Tool {
        id: "block.grow",
        version: 1,
        action: Action::Read,
        label_key: "tool-block-grow",
        summary: "Grow a face of four corners that is no block's yet into a block (KoflCraft's block_on_face): pulled off the wall along its inset normal when it lies on the wall (wall quad and pull), swept along its duct when a section surrounds it (it stops where the duct ends or branches; built.stop says so), else or with straight (Alt) moved as it is. The face: face, else the squared section at the wall point section, else the ring of the Corners tool. How far: distance, or a drag from from to ndc read along the face's normal in space or along the duct. Inside a gesture (journal.group) every call builds again from where it began: one drag, one step.",
        outputs: &[],
        reads: &[],
        input_schema: crate::block::grow_schema,
        run: crate::block::block_grow,
    },
    Tool {
        id: "block.section",
        version: 1,
        action: Action::Read,
        label_key: "tool-block-section",
        summary: "Place the four corners of the squared section of the duct under a click (ndc) or at a wall point (point), tied to its lines or the wall, as one step (KoflCraft's section_under); they become the ring of the next block, which block.grow sweeps along the duct.",
        outputs: &[],
        reads: &[],
        input_schema: crate::block::section_schema,
        run: crate::block::block_section,
    },
    Tool {
        id: "block.extrude",
        version: 1,
        action: Action::Read,
        label_key: "tool-block-extrude",
        summary: "Grow outside faces of blocks into blocks, together, along their mean outward normal (KoflCraft's extrude): faces, else the outside face under from, else the selected faces; front (Shift) takes the whole front of one face; a face across a duct is swept along it unless straight (Alt). How far: distance, or a drag from from to ndc. The new blocks share the faces' corners and counts. Inside a gesture every call builds again from where it began.",
        outputs: &[],
        reads: &[],
        input_schema: crate::block::extrude_schema,
        run: crate::block::block_extrude,
    },
    Tool {
        id: "block.split_block",
        version: 1,
        action: Action::Read,
        label_key: "tool-block-split-block",
        summary: "Split the chain of blocks through an edge of the open blocking at the cell border nearest at (0..1 along the edge from its first corner; default 0.5), or at the edge and place under a click (ndc); KoflCraft's split: every block on the chain is cut, new corners on a wall face's edge go onto the wall or its line, tied. A chain of one cell is refused (BLOCKING007). One step.",
        outputs: &[],
        reads: &[],
        input_schema: crate::block::split_schema,
        run: crate::block::block_split_block,
    },
    Tool {
        id: "block.connect",
        version: 1,
        action: Action::Read,
        label_key: "tool-block-connect",
        summary: "The Connect tool of the Blocking editor (KoflCraft's connect): the block that connects two outside faces of blocks, a bridge on the eight corners of two faces apart or a block in the corner between two faces that share an edge (its two far corners complete the parallelograms and settle on a corner, a line or the wall, tied). faces names both; a click (ndc) with no face picked picks the face under it (the answer names the closed gap behind it, if one), on the picked face again fills that gap (block.fill_gap), on another face connects the two; weld (Shift) welds the picked face onto the second (block.weld_faces). Answers what it did: pick, fill, bridge, corner, gap or weld. One step.",
        outputs: &[],
        reads: &[],
        input_schema: crate::block::connect_schema,
        run: crate::block::block_connect,
    },
    Tool {
        id: "block.fill_gap",
        version: 1,
        action: Action::Read,
        label_key: "tool-block-fill-gap",
        summary: "Fill the closed gap behind an outside face of a block (face, else the selected face) with one block on its eight corners (KoflCraft's fill_gap): the gap's twelve edges must all be block edges already, else BLOCKING007 says so. The block's faces against blocks become shared, its counts come from its neighbours. One step.",
        outputs: &[],
        reads: &[],
        input_schema: crate::block::fill_gap_schema,
        run: crate::block::block_fill_gap,
    },
    Tool {
        id: "block.weld_faces",
        version: 1,
        action: Action::Read,
        label_key: "tool-block-weld-faces",
        summary: "Weld the outside face from onto the outside face onto in one edit (KoflCraft's weld_faces; left out: the first of two selected faces onto the second): each corner of from goes onto the corner across, paired with the least twist, so the two blocks share the face; onto keeps its corners, places, ties and counts, from's corners go and the corners after them are numbered down. A face onto itself, two faces of one block or a face already shared are refused (BLOCKING007). One step.",
        outputs: &[],
        reads: &[],
        input_schema: crate::block::weld_faces_schema,
        run: crate::block::block_weld_faces,
    },
    Tool {
        id: "block.remove_block",
        version: 1,
        action: Action::Read,
        label_key: "tool-block-remove-block",
        summary: "Remove blocks of the open blocking together (blocks, else the selected blocks; KoflCraft's remove_blocks): their faces left outside go to the patch open; the corners stay. The last block may go too. One step.",
        outputs: &[],
        reads: &[],
        input_schema: crate::block::remove_block_schema,
        run: crate::block::block_remove_block,
    },
    Tool {
        id: "block.delete",
        version: 1,
        action: Action::Read,
        label_key: "tool-block-delete",
        summary: "Delete what is selected in the open blocking (Delete): the selected blocks together (as block.remove_block), else the selected corners that nothing uses (as block.remove_vertex); of 2D blocks the selected blocks, and free quads take their place. One step.",
        outputs: &[],
        reads: &[],
        input_schema: crate::block::no_input,
        run: crate::block::block_delete,
    },
    Tool {
        id: "block.set_count",
        version: 1,
        action: Action::Read,
        label_key: "tool-block-set-count",
        summary: "Set the cells along the chain of an edge of the open blocking (edge, else the selected edge): cells, or by this many more or fewer (at least 1). Every block on the chain takes the count (KoflCraft's block.set_count). One step.",
        outputs: &[],
        reads: &[],
        input_schema: crate::block::set_count_schema,
        run: crate::block::block_set_count,
    },
    Tool {
        id: "block.change",
        version: 1,
        action: Action::Read,
        label_key: "tool-block-change",
        summary: "Change the open 2D blocks (block.open with a blocks.json) and mesh them again: set the cells of a block, move a corner by a distance, split a block or its whole row across or along, delete one (free quads take its place). KoflCraft's own code makes the changes (mesh-blocking, as kofl section set-blocks): together, as one step block.undo takes back, or none of them (BLOCKING011: a block would fold or the cells do not go together). Blocks that share an edge share its cells, so others can change along: cells_changed lists them; notes says what else came of it. After a split or a deletion blocks and corners have new numbers. The file changes with block.save.",
        outputs: &[],
        reads: &[],
        input_schema: crate::block::change_schema,
        run: crate::block::block_change,
    },
    Tool {
        id: "datum.list",
        version: 1,
        action: Action::Read,
        label_key: "tool-datum-list",
        summary: "List the datum surfaces: id, shape, centre, size and axis (or the geometry it lies on), enabled, opacity and triangles drawn.",
        outputs: &[],
        reads: &[],
        input_schema: crate::datum::datum_list_schema,
        run: crate::datum::datum_list,
    },
    Tool {
        id: "cutout.list",
        version: 1,
        action: Action::Read,
        label_key: "tool-cutout-list",
        summary: "List the cutouts: id, shape, centre, size, axis, invert, targets and enabled.",
        outputs: &[],
        reads: &[],
        input_schema: crate::cutout::cutout_list_schema,
        run: crate::cutout::cutout_list,
    },
    Tool {
        id: "geometry.remove",
        version: 1,
        action: Action::Read,
        label_key: "tool-geometry-remove",
        summary: "Remove an added geometry (geometry: geometry:<n>; left out, the one selected last, else the one added last), or all of them (all). The ones after it move up one, their ids with them. The case's geometry stays with its mesh (hide it with geometry.set).",
        outputs: &[],
        reads: &[],
        input_schema: crate::geometry::geometry_remove_schema,
        run: crate::geometry::geometry_remove,
    },
    Tool {
        id: "select.item",
        version: 2,
        action: Action::Read,
        label_key: "tool-select-item",
        summary: "Select an item by id (mesh, zone:<name>, kind:<cell type>, patch:<name>, cell:<n>, face:<n>); add puts it beside the selection (Shift; again takes it out). Its faces are tinted, a cell or face is outlined, and inspect.item shows the last one selected.",
        outputs: &[],
        reads: &[],
        input_schema: || {
            object(
                json!({"item": {"type": "string"}, "add": {"type": "boolean"}}),
                &["item"],
            )
        },
        run: select_item,
    },
    Tool {
        id: "select.pick",
        version: 1,
        action: Action::Read,
        label_key: "tool-select-pick",
        summary: "Select the cell (or, with target face, the face) under a screen point ndc (-1..1, y up), as drawn now (clip and hidden items included); add keeps the selection (Shift). A section of a flat cut picks its cell. Nothing under the point clears the selection unless add. Returns hit and picked.",
        outputs: &[],
        reads: &[],
        input_schema: || {
            object(
                json!({
                    "ndc": {"type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2},
                    "add": {"type": "boolean"},
                    "target": {"enum": ["cell", "face"]}
                }),
                &["ndc"],
            )
        },
        run: select_pick,
    },
    Tool {
        id: "select.filter",
        version: 1,
        action: Action::Read,
        label_key: "tool-select-filter",
        summary: "Choose what a click in the viewport picks: cell (the default) or face.",
        outputs: &[],
        reads: &[],
        input_schema: || object(json!({"target": {"enum": ["cell", "face"]}}), &["target"]),
        run: select_filter,
    },
    Tool {
        id: "inspect.at",
        version: 2,
        action: Action::Read,
        label_key: "tool-inspect-at",
        summary: "What lies under a screen point ndc (-1..1, y up), without selecting: the point, the cell with its type and zone, the face with its patch and role (null when nothing is there). opaque looks past see-through faces to the first opaque thing (a slice inside the faded geometry), which an orbit turns about; with nothing opaque there, the nearest. The hover tooltip and the cursor coordinates use it.",
        outputs: &[],
        reads: &[],
        input_schema: || {
            object(
                json!({
                    "ndc": {"type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2},
                    "opaque": {"type": "boolean"}
                }),
                &["ndc"],
            )
        },
        run: inspect_at,
    },
    Tool {
        id: "inspect.quality",
        version: 1,
        action: Action::Read,
        label_key: "tool-inspect-quality",
        summary: "Statistics of a cell quality metric over all cells (the current one when left out): min, max, mean and a histogram of bins equal-width bins (default 20); with above, the number of cells at or above that value.",
        outputs: &[],
        reads: &[],
        input_schema: || {
            object(
                json!({
                    "metric": {"enum": ["non_orthogonality", "skewness", "volume_ratio", "face_count"]},
                    "bins": {"type": "integer", "minimum": 1, "maximum": 200},
                    "above": {"type": "number"}
                }),
                &[],
            )
        },
        run: inspect_quality,
    },
    Tool {
        id: "select.clear",
        version: 1,
        action: Action::Read,
        label_key: "tool-select-clear",
        summary: "Clear the selection.",
        outputs: &[],
        reads: &[],
        input_schema: no_input,
        run: select_clear,
    },
    Tool {
        id: "inspect.item",
        version: 1,
        action: Action::Read,
        label_key: "tool-inspect-item",
        summary: "The property rows of an item (the selection, or the mesh when nothing is selected): the same data as the Properties panel; with results, the field values of a cell, a boundary face (its boundary values and its cell's) or a probe (interpolated at its point).",
        outputs: &[],
        reads: &[],
        input_schema: || object(json!({"item": {"type": "string"}}), &[]),
        run: inspect_item,
    },
    Tool {
        id: "journal.undo",
        version: 1,
        action: Action::Read,
        label_key: "tool-journal-undo",
        summary: "Undo the last step of the camera or the display (a call of a journalled tool, or one group of calls such as a mouse drag); the selection stays. undone is the tool of the step, null when there was none.",
        outputs: &[],
        reads: &[],
        input_schema: no_input,
        run: journal_undo,
    },
    Tool {
        id: "journal.redo",
        version: 1,
        action: Action::Read,
        label_key: "tool-journal-redo",
        summary: "Redo the last undone step; a new step after an undo drops the steps to redo. redone is the tool of the step, null when there was none.",
        outputs: &[],
        reads: &[],
        input_schema: no_input,
        run: journal_redo,
    },
    Tool {
        id: "journal.group",
        version: 1,
        action: Action::Read,
        label_key: "tool-journal-group",
        summary: "Open or close a group: the calls inside one group undo as one step (the window groups each mouse gesture and each run of wheel steps).",
        outputs: &[],
        reads: &[],
        input_schema: || object(json!({"open": {"type": "boolean"}}), &["open"]),
        run: journal_group,
    },
    Tool {
        id: "journal.list",
        version: 1,
        action: Action::Read,
        label_key: "tool-journal-list",
        summary: "The steps to undo and to redo (oldest first, by tool), whether a group is open, and how many steps are kept.",
        outputs: &[],
        reads: &[],
        input_schema: no_input,
        run: journal_list,
    },
    Tool {
        id: "help.get",
        version: 1,
        action: Action::Read,
        label_key: "tool-help-get",
        summary: "The help of a command, a tool or a topic (`id`, as in system.commands, the keys table, or a page name such as clip): its title, one-line tip, keys, the rich tip shown after a moment, the whole manual text (Markdown), related pages and the manual's chapter. In English.",
        outputs: &[],
        reads: &[],
        input_schema: || object(json!({"id": {"type": "string"}}), &["id"]),
        run: help_get,
    },
    Tool {
        id: "settings.set_help",
        version: 1,
        action: Action::WriteFiles,
        label_key: "tool-settings-set-help",
        summary: "When tips appear: tip_ms, how long the pointer rests on a control before its tip shows (250 by default), and rich_ms, how much longer before the tip shows more (1000); 0 to 10000 each. tricks: whether Tips and tricks shows a trick when the window starts empty (true by default); next_trick: which one the next start shows, counted from 0. Writes settings.toml in the config folder.",
        outputs: &[],
        reads: &[],
        input_schema: || {
            object(
                json!({
                    "tip_ms": {"type": "integer", "minimum": 0, "maximum": 10000},
                    "rich_ms": {"type": "integer", "minimum": 0, "maximum": 10000},
                    "tricks": {"type": "boolean"},
                    "next_trick": {"type": "integer", "minimum": 0}
                }),
                &[],
            )
        },
        run: settings_set_help,
    },
    Tool {
        id: "chat.send",
        version: 1,
        action: Action::WriteFiles,
        label_key: "tool-chat-send",
        summary: "Send a line to the chat's assistant (provider: commands, the offline reader of typed commands, unless settings.set_chat chose another). The assistant answers and calls MurmelCraft's tools; what looks and writes new files in the project's exports/, meshes/ or runs/ runs, what overwrites, closes, takes long or reads a path outside the project folder and its readable list asks first, and what would write outside the project is refused (rules in murmel-agents.toml beside the session). Without a window nobody can answer a question, so those calls are refused. Returns the new entries of the chat.",
        outputs: &[],
        reads: &[],
        input_schema: || {
            object(
                json!({
                    "text": {"type": "string", "minLength": 1},
                    "provider": {"type": "string", "description": "The assistant for this line (commands, …); left out: the one chosen"}
                }),
                &["text"],
            )
        },
        run: crate::chat::chat_send,
    },
    Tool {
        id: "chat.stop",
        version: 1,
        action: Action::Read,
        label_key: "tool-chat-stop",
        summary: "Stop the assistant's answer: a call waiting for your answer is refused, a call under way is ended and the assistant is told to end. Jobs in the background run on; with job (its id, from chat.list) only that job is ended.",
        outputs: &[],
        reads: &[],
        input_schema: || object(json!({"job": {"type": "string"}}), &[]),
        run: crate::chat::chat_stop,
    },
    Tool {
        id: "chat.new",
        version: 1,
        action: Action::Read,
        label_key: "tool-chat-new",
        summary: "Start a new chat (an empty one is reused); the others stay in the session.",
        outputs: &[],
        reads: &[],
        input_schema: || object(json!({}), &[]),
        run: crate::chat::chat_new,
    },
    Tool {
        id: "chat.select",
        version: 1,
        action: Action::Read,
        label_key: "tool-chat-select",
        summary: "Show the chat with this id (chat.list names them).",
        outputs: &[],
        reads: &[],
        input_schema: || object(json!({"id": {"type": "integer", "minimum": 1}}), &["id"]),
        run: crate::chat::chat_select,
    },
    Tool {
        id: "chat.answer",
        version: 1,
        action: Action::WriteFiles,
        label_key: "tool-chat-answer",
        summary: "Answer the question the assistant asked before a call: once runs it, always runs it and every later call of its kind in this project (written to murmel-agents.toml beside the session), refuse tells the assistant no.",
        outputs: &[],
        reads: &[],
        input_schema: || {
            object(
                json!({
                    "call": {"type": "string", "description": "The id of the call asked about (chat.list, state.waiting)"},
                    "answer": {"enum": ["once", "always", "refuse"]}
                }),
                &["call", "answer"],
            )
        },
        run: crate::chat::chat_answer,
    },
    Tool {
        id: "chat.list",
        version: 1,
        action: Action::Read,
        label_key: "tool-chat-list",
        summary: "The session's chats, the one shown, whether the assistant is answering or waits for your answer, the assistants to choose from, the project folder and the rules of each kind of call.",
        outputs: &[],
        reads: &[],
        input_schema: || object(json!({}), &[]),
        run: crate::chat::chat_list,
    },
    Tool {
        id: "chat.models",
        version: 1,
        action: Action::Read,
        label_key: "tool-chat-models",
        summary: "The models to choose from for an assistant (the one chosen unless provider names another): Claude Code's model names, or the models of the local servers that answer (Ollama, LM Studio, yours), with the one chosen.",
        outputs: &[],
        reads: &[],
        input_schema: || object(json!({"provider": {"type": "string"}}), &[]),
        run: crate::chat::chat_models,
    },
    Tool {
        id: "chat.set_key",
        version: 1,
        action: Action::Read,
        label_key: "tool-chat-set-key",
        summary: "Keep the API key of a service that takes one (provider: anthropic or openai) in the system's keychain: Keychain on macOS, Credential Manager on Windows, the Secret Service on Linux. The environment variable (ANTHROPIC_API_KEY, OPENAI_API_KEY) wins when it is set. The key never goes into a settings or session file, a chat or a result: results show its last four characters.",
        outputs: &[],
        reads: &[],
        input_schema: || {
            object(
                json!({
                    "provider": {"type": "string", "enum": ["anthropic", "openai"]},
                    "key": {"type": "string"}
                }),
                &["provider", "key"],
            )
        },
        run: crate::chat::chat_set_key,
    },
    Tool {
        id: "chat.forget_key",
        version: 1,
        action: Action::Read,
        label_key: "tool-chat-forget-key",
        summary: "Take the API key of a service (provider: anthropic or openai) out of the system's keychain. An environment variable stays: unset it yourself.",
        outputs: &[],
        reads: &[],
        input_schema: || {
            object(
                json!({"provider": {"type": "string", "enum": ["anthropic", "openai"]}}),
                &["provider"],
            )
        },
        run: crate::chat::chat_forget_key,
    },
    Tool {
        id: "chat.set_project",
        version: 1,
        action: Action::Read,
        label_key: "tool-chat-set-project",
        summary: "Choose the project folder of the chat (path, an existing folder): the assistant reads there and writes in its exports, meshes, runs, scripts and cases folders, and the folder's murmel-agents.toml holds the rules. Without a path the chat works in the folder of the session file, or of the open mesh, again. It holds until the window closes. Meant for you: an assistant cannot call it from the chat, and over the MCP server the path must lie in the server's own read roots.",
        outputs: &[],
        reads: &["path"],
        input_schema: || object(json!({"path": {"type": "string"}}), &[]),
        run: crate::chat::chat_set_project,
    },
    Tool {
        id: "chat.allow_read",
        version: 1,
        action: Action::Read,
        label_key: "tool-chat-allow-read",
        summary: "Let the programs of the chat (MurmelCraft, KoflCraft, FoehnCraft) read a folder (with all below it) or a single file beside the project folder, read only: the chat sends them only names, never the bytes. The path is kept in the project's murmel-agents.toml ([read]) and counts in MurmelCraft's window and in Ratsch; the programs' servers restart with the new list. Meant for you: an assistant cannot call it from the chat, and over the MCP server the path must lie in the server's own read roots.",
        outputs: &[],
        reads: &["path"],
        input_schema: || object(json!({"path": {"type": "string"}}), &["path"]),
        run: crate::chat::chat_allow_read,
    },
    Tool {
        id: "chat.forget_read",
        version: 1,
        action: Action::Read,
        label_key: "tool-chat-forget-read",
        summary: "Take a folder or file out of the list of what the programs of the chat may read beside the project folder (path as listed by chat.list).",
        outputs: &[],
        reads: &["path"],
        input_schema: || object(json!({"path": {"type": "string"}}), &["path"]),
        run: crate::chat::chat_forget_read,
    },
    Tool {
        id: "chat.show",
        version: 1,
        action: Action::Read,
        label_key: "tool-chat-show",
        summary: "The entries of a chat (the one shown unless id names another), from entry from on: your lines, the answers, each call with its state and result, the questions and notes.",
        outputs: &[],
        reads: &[],
        input_schema: || {
            object(
                json!({
                    "id": {"type": "integer", "minimum": 1},
                    "from": {"type": "integer", "minimum": 0}
                }),
                &[],
            )
        },
        run: crate::chat::chat_show,
    },
    Tool {
        id: "settings.set_chat",
        version: 1,
        action: Action::WriteFiles,
        label_key: "tool-settings-set-chat",
        summary: "Choose the chat's assistant (provider: commands, claude-code, local, anthropic, openai, codex), the model of that assistant (model; empty for its default; chat.models lists them), a local server of your own (local_url, its base URL up to /v1; empty: Ollama or LM Studio, found by themselves), whether pictures of the view go to it (pictures, on by default), whether it may search the web with its own search (web, on by default; Claude Code, Codex, the Claude API and the OpenAI API have one), the Python that runs its scripts (python, the full path of the program; empty: the project's .venv, else the first found), the most one chat may cost with an API key (cost_cap_usd, US dollars at list prices; 0: no cap) and how large the conversation's text is in the window (text_size: small, normal, large). Applied live; writes settings.toml in the config folder.",
        outputs: &[],
        reads: &[],
        input_schema: || {
            object(
                json!({
                    "provider": {"type": "string"},
                    "pictures": {"type": "boolean"},
                    "web": {"type": "boolean"},
                    "python": {"type": "string"},
                    "model": {"type": "string"},
                    "local_url": {"type": "string"},
                    "cost_cap_usd": {"type": "number", "minimum": 0},
                    "text_size": {"type": "string", "enum": ["small", "normal", "large"]}
                }),
                &[],
            )
        },
        run: settings_set_chat,
    },
    Tool {
        id: "settings.set_units",
        version: 1,
        action: Action::WriteFiles,
        label_key: "tool-settings-set-units",
        summary: "Your default units, by quantity ({\"units\": {\"temperature\": \"°F\", \"pressure\": \"bar\"}}): null forgets one (°C for a temperature, else as the file has it), reset forgets them all. A default shows at once, in place of a unit chosen with display.set_unit. Writes [units] of settings.toml in the config folder.",
        outputs: &[],
        reads: &[],
        input_schema: crate::units::set_units_schema,
        run: crate::units::settings_set_units,
    },
    Tool {
        id: "settings.carry_over",
        version: 1,
        action: Action::WriteFiles,
        label_key: "tool-settings-carry-over",
        summary: "What becomes of the settings another MurmelCraft version saved, which the window asks at its first start: reuse true keeps them, false starts from the built-in settings and mouse bindings. Either way copies of settings.toml and navigation.toml stay beside them (settings-<version>.toml). Chats, recent files and remembered patch colours are not touched. Writes settings.toml (and navigation.toml) in the config folder.",
        outputs: &[],
        reads: &[],
        input_schema: crate::units::carry_over_schema,
        run: crate::units::settings_carry_over,
    },
    Tool {
        id: "settings.set_tree",
        version: 1,
        action: Action::WriteFiles,
        label_key: "tool-settings-set-tree",
        summary: "How tall the model tree's rows are: rows compact (22 points), normal (26, the default) or roomy (32). Writes settings.toml in the config folder.",
        outputs: &[],
        reads: &[],
        input_schema: || {
            object(
                json!({"rows": {"enum": ["compact", "normal", "roomy"]}}),
                &["rows"],
            )
        },
        run: settings_set_tree,
    },
    Tool {
        id: "settings.set_busy",
        version: 1,
        action: Action::WriteFiles,
        label_key: "tool-settings-set-busy",
        summary: "What the window shows while work goes on beside it: indicator ring (a plain ring, the default) or beer (a German Maß that fills); motion false keeps it still while the progress is not known (true by default). Writes settings.toml in the config folder.",
        outputs: &[],
        reads: &[],
        input_schema: || {
            object(
                json!({
                    "indicator": {"enum": ["ring", "beer"]},
                    "motion": {"type": "boolean"}
                }),
                &[],
            )
        },
        run: settings_set_busy,
    },
    Tool {
        id: "settings.set_page",
        version: 1,
        action: Action::WriteFiles,
        label_key: "tool-settings-set-page",
        summary: "The page of export.pdf and of Print (File > Page setup): paper (a4, a3, letter), orientation (landscape, portrait), margin_mm (0 to 50), header (title and a line above the view), dpi (72 to 600) and theme (light by default: dark backgrounds print badly); reset starts from the built-in page. Writes [page] in settings.toml.",
        outputs: &[],
        reads: &[],
        input_schema: crate::pdf::settings_set_page_schema,
        run: crate::pdf::settings_set_page,
    },
    Tool {
        id: "recent.list",
        version: 2,
        action: Action::Read,
        label_key: "tool-recent-list",
        summary: "The files opened lately in the window (File > Open recent), the latest first: path, kind (mesh, session, series, parcels, charts; the tool that opens it again is mesh.open, session.load, series.open, parcels.open or charts.open), for a mesh its origin (koflcraft, foehncraft, murmelcraft, openfoam, vtk) and whether it was imported, and whether it still exists. Empty without a config folder, and over the agent bridge.",
        outputs: &[],
        reads: &[],
        input_schema: no_input,
        run: recent_list,
    },
    Tool {
        id: "recent.clear",
        version: 1,
        action: Action::WriteFiles,
        label_key: "tool-recent-clear",
        summary: "Forget the files opened lately: writes an empty recent.toml in the config folder.",
        outputs: &[],
        reads: &[],
        input_schema: no_input,
        run: recent_clear,
    },
    Tool {
        id: "search.history",
        version: 1,
        action: Action::Read,
        label_key: "tool-search-history",
        summary: "What the window's search remembers (search-history.toml in the config folder): `lines`, the typed commands that ran (slice z 0.3), and `used`, the ids of the entries chosen (commands, items, help pages), the latest first, up to 200 each. Empty without a config folder, and over the agent bridge.",
        outputs: &[],
        reads: &[],
        input_schema: no_input,
        run: search_history,
    },
    Tool {
        id: "search.clear_history",
        version: 1,
        action: Action::WriteFiles,
        label_key: "tool-search-clear-history",
        summary: "Forget what the window's search remembers: writes an empty search-history.toml in the config folder.",
        outputs: &[],
        reads: &[],
        input_schema: no_input,
        run: search_clear_history,
    },
    Tool {
        id: "settings.get",
        version: 1,
        action: Action::Read,
        label_key: "tool-settings-get",
        summary: "The theme, the mesh colours, the navigation bindings, the view cube placement, whether agents may drive the window, the presets, your defaults for new items (and which values of each kind can be defaults), your formulas and the config folder.",
        outputs: &[],
        reads: &[],
        input_schema: no_input,
        run: settings_get,
    },
    Tool {
        id: "settings.set_theme",
        version: 1,
        action: Action::WriteFiles,
        label_key: "tool-settings-set-theme",
        summary: "Switch the theme live (dark, light, system) and write settings.toml in the config folder.",
        outputs: &[],
        reads: &[],
        input_schema: || {
            object(
                json!({"theme": {"enum": ["dark", "light", "system"]}}),
                &["theme"],
            )
        },
        run: settings_set_theme,
    },
    Tool {
        id: "settings.set_colors",
        version: 1,
        action: Action::WriteFiles,
        label_key: "tool-settings-set-colors",
        summary: "Set the user's mesh colours (#RRGGBB) that replace the built-in ones for every mesh: solid (the default mesh colour), the patch palette, role and cell-type colours, edge darkening, the quality ramp (good to bad), field (the colours of what is drawn beside the mesh, among them geometry and geometry_inside: an STL or STEP geometry from outside and from inside), the clip handles per theme (gizmo.dark and gizmo.light: slide arrow, first and second tilt arc), the measurements per theme (measure.dark and measure.light: line, probe, halo); reset goes back to the built-in colours first. Writes settings.toml in the config folder.",
        outputs: &[],
        reads: &[],
        input_schema: || {
            object(
                json!({
                    "solid": {"type": "string", "pattern": "^#[0-9A-Fa-f]{6}$"},
                    "patch": {"type": "array", "items": {"type": "string", "pattern": "^#[0-9A-Fa-f]{6}$"}, "minItems": 1},
                    "role": {"type": "object", "propertyNames": {"enum": ["wall", "inlet", "outlet", "symmetry", "interface", "unspecified"]}, "additionalProperties": {"type": "string", "pattern": "^#[0-9A-Fa-f]{6}$"}},
                    "kind": {"type": "object", "propertyNames": {"enum": ["polyhedron", "prism", "hexahedron", "tetrahedron", "pyramid"]}, "additionalProperties": {"type": "string", "pattern": "^#[0-9A-Fa-f]{6}$"}},
                    "edge_darken": {"type": "number", "minimum": 0, "maximum": 1},
                    "quality": {"type": "array", "items": {"type": "string", "pattern": "^#[0-9A-Fa-f]{6}$"}, "minItems": 2},
                    "gizmo": {"type": "object", "additionalProperties": false, "properties": {
                        "dark": {"type": "object", "propertyNames": {"enum": ["slide", "tilt", "tilt2"]}, "additionalProperties": {"type": "string", "pattern": "^#[0-9A-Fa-f]{6}$"}},
                        "light": {"type": "object", "propertyNames": {"enum": ["slide", "tilt", "tilt2"]}, "additionalProperties": {"type": "string", "pattern": "^#[0-9A-Fa-f]{6}$"}}
                    }},
                    "measure": {"type": "object", "additionalProperties": false, "properties": {
                        "dark": {"type": "object", "propertyNames": {"enum": ["line", "probe", "halo"]}, "additionalProperties": {"type": "string", "pattern": "^#[0-9A-Fa-f]{6}$"}},
                        "light": {"type": "object", "propertyNames": {"enum": ["line", "probe", "halo"]}, "additionalProperties": {"type": "string", "pattern": "^#[0-9A-Fa-f]{6}$"}}
                    }},
                    "reset": {"type": "boolean"}
                }),
                &[],
            )
        },
        run: settings_set_colors,
    },
    Tool {
        id: "settings.patch_colors",
        version: 1,
        action: Action::WriteFiles,
        label_key: "tool-settings-patch-colors",
        summary: "List the patch colours remembered by patch name, which the patches of every mesh opened start from in colour mode patch (a surface model's patches and every colour set on a patch with display.set_color are remembered; a surface file carries its own and wins), and forget some (forget: names) or all (forget_all). The window keeps them in patch-colors.toml in the config folder; scripts and agents for the session only. Patches already open keep their colours.",
        outputs: &[],
        reads: &[],
        input_schema: || {
            object(
                json!({
                    "forget": {"type": "array", "items": {"type": "string"}},
                    "forget_all": {"type": "boolean"}
                }),
                &[],
            )
        },
        run: settings_patch_colors,
    },
    Tool {
        id: "settings.set_view_cube",
        version: 1,
        action: Action::WriteFiles,
        label_key: "tool-settings-set-view-cube",
        summary: "Place the view cube: a corner of the viewport (top_right, top_left, bottom_left, bottom_right), a floating panel dragged anywhere over it (position: top left in pixels from the viewport's top left), or hidden; auto_hide hides it while the pointer is farther than distance_px (0 to 2000) from it. Applied live; writes settings.toml in the config folder.",
        outputs: &[],
        reads: &[],
        input_schema: || {
            object(
                json!({
                    "placement": {"enum": ["top_right", "top_left", "bottom_left", "bottom_right", "floating", "hidden"]},
                    "auto_hide": {"type": "boolean"},
                    "distance_px": {"type": "number", "minimum": 0, "maximum": 2000},
                    "position": {"type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2}
                }),
                &[],
            )
        },
        run: settings_set_view_cube,
    },
    Tool {
        id: "settings.set_agents",
        version: 1,
        action: Action::WriteFiles,
        label_key: "tool-settings-set-agents",
        summary: "Let agents drive the open window (murmel mcp --live) or stop them: off closes the window's socket and every agent's connection. Applied live; writes settings.toml in the config folder.",
        outputs: &[],
        reads: &[],
        input_schema: || object(json!({"enabled": {"type": "boolean"}}), &["enabled"]),
        run: settings_set_agents,
    },
    Tool {
        id: "settings.set_memory",
        version: 1,
        action: Action::WriteFiles,
        label_key: "tool-settings-set-memory",
        summary: "Set the memory budget: a mesh whose whole read needs more (estimated from the file before reading) opens as an overview when it is a blocked VTKHDF file; others open whole, and the window offers to convert them once to a blocked copy beside them (NAME.blocked.vtkhdf, as blocks.make writes) that opens as an overview. budget_gib (0.25 to 4096), or automatic: true for half the computer's memory (the default); convert_large true converts without asking (alone or with either). Applies to the next mesh opened; writes settings.toml in the config folder.",
        outputs: &[],
        reads: &[],
        input_schema: || {
            object(
                json!({
                    "budget_gib": {"type": "number", "minimum": 0.25, "maximum": 4096},
                    "automatic": {"type": "boolean"},
                    "convert_large": {"type": "boolean", "description": "Convert a mesh that is not a blocked VTKHDF file and needs more than the budget to a blocked copy beside it without asking (the window asks otherwise)"}
                }),
                &[],
            )
        },
        run: settings_set_memory,
    },
    Tool {
        id: "settings.set_default",
        version: 1,
        action: Action::WriteFiles,
        label_key: "tool-settings-set-default",
        summary: "Keep values as your defaults: new items of their kind start from them (arrows, slice, iso, stream, clip, region), a field shown for the first time takes the default field style (field_style), and the window starts with the default view (view: render_mode, mesh_look, projection); items already open keep theirs. Either kind with values ({\"density\": 60}), or item (an item's id, such as arrows or slice:1) with keys to take from it (left out: every value its kind can keep), or kind view or field_style (with field, else the field shown) to take the values now. Only an item's look, density, count and modes can be defaults, never where it is or its field (settings.get lists them per kind); a value at its built-in default forgets the default. Writes settings.toml in the config folder.",
        outputs: &[],
        reads: &[],
        input_schema: crate::defaults::set_default_schema,
        run: crate::defaults::settings_set_default,
    },
    Tool {
        id: "settings.reset_default",
        version: 1,
        action: Action::WriteFiles,
        label_key: "tool-settings-reset-default",
        summary: "Forget your defaults: one value (kind and key), every value of a kind (kind), or all (no input), so new items start from the built-in values again. Items already open keep theirs. Writes settings.toml in the config folder.",
        outputs: &[],
        reads: &[],
        input_schema: crate::defaults::reset_default_schema,
        run: crate::defaults::settings_reset_default,
    },
    Tool {
        id: "settings.keep_formula",
        version: 1,
        action: Action::WriteFiles,
        label_key: "tool-settings-keep-formula",
        summary: "Keep a formula among your formulas (name, formula, unit; as field.calculate takes them), offered for every result: the Derived fields window lists them and field.calculate computes one by its name alone. A formula of the same name is replaced. The formula is checked for its grammar, not for the fields it names (a result without them refuses it when computed). Writes settings.toml in the config folder.",
        outputs: &[],
        reads: &[],
        input_schema: crate::derive::keep_formula_schema,
        run: crate::derive::settings_keep_formula,
    },
    Tool {
        id: "settings.forget_formula",
        version: 1,
        action: Action::WriteFiles,
        label_key: "tool-settings-forget-formula",
        summary: "Forget one of your formulas, by name. A field already computed from it stays. Writes settings.toml in the config folder.",
        outputs: &[],
        reads: &[],
        input_schema: crate::derive::forget_formula_schema,
        run: crate::derive::settings_forget_formula,
    },
    Tool {
        id: "settings.set_keys",
        version: 1,
        action: Action::WriteFiles,
        label_key: "tool-settings-set-keys",
        summary: "Set the keyboard shortcuts of a command (command id as `murmel keys` lists them, keys like Ctrl+Shift+S, W or Alt+7, all of them, [] for none), put one command back to its built-in keys (command and reset), or all (reset alone). A key another command has is refused (SET004) unless replace is true, which moves it. Writes the commands that differ from the built-in keys to [keys] in settings.toml.",
        outputs: &[],
        reads: &[],
        input_schema: || {
            object(
                json!({
                    "command": {"type": "string"},
                    "keys": {"type": "array", "items": {"type": "string"}},
                    "replace": {"type": "boolean"},
                    "reset": {"type": "boolean"}
                }),
                &[],
            )
        },
        run: settings_set_keys,
    },
    Tool {
        id: "settings.set_bindings",
        version: 1,
        action: Action::WriteFiles,
        label_key: "tool-settings-set-bindings",
        summary: "Choose a navigation preset (three_button, apple, fusion, paraview) or a custom binding table, the speeds, and how a mouse orbit turns (orbit: the axes, see view.orbit; orbit_pivot: about the point under the cursor, the middle of the model shown or the middle of the view), and write navigation.toml in the config folder.",
        outputs: &[],
        reads: &[],
        input_schema: || {
            object(
                json!({
                    "preset": {"enum": PRESETS},
                    "bindings": {"type": "array", "items": {
                        "type": "object",
                        "properties": {
                            "action": {"enum": ["orbit", "pan", "zoom", "roll", "pick", "context_menu", "fit", "zoom_box"]},
                            "gesture": {"enum": ["drag", "click", "double_click", "scroll", "pinch"]},
                            "button": {"enum": ["primary", "secondary", "middle"]},
                            "mods": {"type": "object", "properties": {
                                "cmd": {"type": "boolean"}, "shift": {"type": "boolean"},
                                "ctrl": {"type": "boolean"}, "alt": {"type": "boolean"}
                            }}
                        },
                        "required": ["action", "gesture"]
                    }},
                    "zoom_to_cursor": {"type": "boolean"},
                    "invert_zoom": {"type": "boolean"},
                    "orbit_speed": {"type": "number"},
                    "orbit": {"enum": OrbitStyle::ALL.map(OrbitStyle::key)},
                    "orbit_pivot": {"enum": OrbitPivot::ALL.map(OrbitPivot::key)},
                    "zoom_speed": {"type": "number"}
                }),
                &[],
            )
        },
        run: settings_set_bindings,
    },
    Tool {
        id: "session.save",
        version: 1,
        action: Action::WriteFiles,
        label_key: "tool-session-save",
        summary: "Write the session to a .murmel file (JSON, format murmelcraft.session): the mesh (path relative to the file and absolute, its digest as `blake3`, or `sha256` when its evidence recorded SHA-256), the camera, the colour and render mode, the quality metric and threshold, the pick target, the hidden, isolated and selected items and item colours by id, the clip plane, the saved views, the field shown and each field's style, the mesh colours and the view cube placement.",
        outputs: &["path"],
        reads: &[],
        input_schema: || {
            object(
                json!({"path": {"type": "string", "description": "The session file to write, usually *.murmel"}}),
                &["path"],
            )
        },
        run: session_save,
    },
    Tool {
        id: "session.load",
        version: 1,
        action: Action::Read,
        label_key: "tool-session-load",
        summary: "Load a .murmel session file: open its mesh unless that mesh is already open (tried relative to the file first, then at its absolute path), then restore the camera, the display, the selection and the clip plane; the mesh colours and the view cube placement apply to this session and are not written to settings.toml. A mesh changed since the save (SESS003) or items it no longer has (SESS004) give warnings. A new journal starts.",
        outputs: &[],
        reads: &["path"],
        input_schema: || {
            object(
                json!({"path": {"type": "string", "description": "A session file (*.murmel)"}}),
                &["path"],
            )
        },
        run: session_load,
    },
    Tool {
        id: "measure.snap",
        version: 1,
        action: Action::Read,
        label_key: "tool-measure-snap",
        summary: "The point a click at a screen point would measure from: the face under it gives its nodes, edge midpoints, centre (and its cell's centre), projected to the screen; the first kind in the order node, edge_midpoint, face_centre, cell_centre, edge, surface with a candidate within radius_px (default 12) wins; snap lists the kinds allowed (default all but cell_centre). Null over empty space. Changes nothing.",
        outputs: &[],
        reads: &[],
        input_schema: || {
            let a = anchor_schema();
            object(
                json!({
                    "ndc": a["properties"]["ndc"],
                    "snap": a["properties"]["snap"],
                    "radius_px": a["properties"]["radius_px"],
                }),
                &["ndc"],
            )
        },
        run: measure_snap,
    },
    Tool {
        id: "measure.add",
        version: 1,
        action: Action::Read,
        label_key: "tool-measure-add",
        summary: "Measure in the open mesh and keep the result as a tree item measure:<n>: a distance between two points (with dx, dy, dz) or the angle at the second of three points (degrees). Each point is a screen point snapped as measure.snap does, typed coordinates, a node, the midpoint of two nodes, a face centre or a cell centre. Kept in session files; undo removes it.",
        outputs: &[],
        reads: &[],
        input_schema: || {
            object(
                json!({
                    "kind": {"enum": ["distance", "angle"]},
                    "points": {"type": "array", "items": anchor_schema(), "minItems": 2, "maxItems": 3},
                    "name": {"type": "string", "minLength": 1, "maxLength": VIEW_NAME_MAX},
                }),
                &["kind", "points"],
            )
        },
        run: measure_add,
    },
    Tool {
        id: "measure.rename",
        version: 1,
        action: Action::Read,
        label_key: "tool-measure-rename",
        summary: "Name a measurement or a probe (measure:<n>, probe:<n>); a null name goes back to \"Distance n\", \"Angle n\" or \"Probe n\".",
        outputs: &[],
        reads: &[],
        input_schema: || {
            object(
                json!({
                    "item": {"type": "string"},
                    "name": {"type": ["string", "null"], "minLength": 1, "maxLength": VIEW_NAME_MAX},
                }),
                &["item"],
            )
        },
        run: measure_rename,
    },
    Tool {
        id: "measure.remove",
        version: 1,
        action: Action::Read,
        label_key: "tool-measure-remove",
        summary: "Remove measurements and probes: the items named (measure:<n>, probe:<n>), or all of them. Undo brings them back.",
        outputs: &[],
        reads: &[],
        input_schema: || {
            object(
                json!({
                    "items": {"type": "array", "items": {"type": "string"}},
                    "all": {"type": "boolean"},
                }),
                &[],
            )
        },
        run: measure_remove,
    },
    Tool {
        id: "measure.list",
        version: 1,
        action: Action::Read,
        label_key: "tool-measure-list",
        summary: "The measurements (value, unit, points and what they snapped to) and the probes (point, cell and what it reads) of the open mesh.",
        outputs: &[],
        reads: &[],
        input_schema: no_input,
        run: measure_list,
    },
    Tool {
        id: "probe.add",
        version: 1,
        action: Action::Read,
        label_key: "tool-probe-add",
        summary: "Place a probe (tree item probe:<n>) that reads the cell holding a point: the point, the cell, its type, zone, centroid and the distance to it, its volume and worst non-orthogonality and skewness, and with results every field's value at the point (derived and calculated fields too: a cell field's value is the cell's own plus its least-squares gradient times the way from the centroid, as a finite-volume solver reconstructs it; a node field's the cell's linear fit to its nodes; on a boundary face also the boundary fields there) and shown, the value of the field colouring the mesh (title, unit, value). The point is given as for measure.add; typed coordinates are located in the mesh (generalised winding number). On an overview, a probe outside the cells shown reads the block of the file holding its point (with its halo, so the values are the whole mesh's; rows block and file_cell say where), and keeps it for the next probes. Kept in session files; undo removes it.",
        outputs: &[],
        reads: &[],
        input_schema: || {
            object(
                json!({
                    "at": anchor_schema(),
                    "name": {"type": "string", "minLength": 1, "maxLength": VIEW_NAME_MAX},
                }),
                &["at"],
            )
        },
        run: probe_add,
    },
    Tool {
        id: "probe.at",
        version: 1,
        action: Action::Read,
        label_key: "tool-probe-at",
        summary: "What a probe at a point would read, without keeping it: the point given as for measure.add, the cell holding it and that cell's values (on an overview, read in the block of the file holding it, as probe.add does). Changes nothing.",
        outputs: &[],
        reads: &[],
        input_schema: || object(json!({"at": anchor_schema()}), &["at"]),
        run: probe_at,
    },
    Tool {
        id: "probe.history",
        version: 1,
        action: Action::Read,
        label_key: "tool-probe-history",
        summary: "Every probe's field values over the time steps of the open series (just the step shown without one): each step's fields file is read (the step shown is not read again), the derived and calculated fields are made again of its values, and each probe reads its cell as probe.add does (the cell's value plus its least-squares gradient to the point). probes (probe:<n> ids) and fields (names) narrow it; left out, every probe inside the mesh and every cell and node field. The result gives the probes (id, name), the columns (name, unit, components) and a row per step (index, step, time, values by probe then column, null where the step has none, and a note when a step has no fields file or another mesh). The history read last is kept until the probes, the series or the derived fields change, so probe.export after it reads nothing again. Changes nothing.",
        outputs: &[],
        reads: &[],
        input_schema: crate::probe::probe_history_schema,
        run: crate::probe::probe_history,
    },
    Tool {
        id: "probe.export",
        version: 1,
        action: Action::WriteFiles,
        label_key: "tool-probe-export",
        summary: "Write the probe history (probe.history, the same probes and fields filters) as CSV at path: a line per step with step and time, then a column per probe, field and component (velocity_x, velocity_y, velocity_z), named \"<probe>: <field> [unit]\"; values in full precision, an empty cell where a step has none.",
        outputs: &["path"],
        reads: &[],
        input_schema: crate::probe::probe_export_schema,
        run: crate::probe::probe_export,
    },
    Tool {
        id: "patch.list",
        version: 1,
        action: Action::Read,
        label_key: "tool-patch-list",
        summary: "The boundary patches of the open model (a surface model's editor, else the mesh's own): each with its name, role, FoehnCraft boundary type, facets, area, area-weighted mean normal and largest deviation from it, whether it is planar, bounds, pieces connected across edges and neighbouring patches; the facet count, the facets left without a role, the source STL's SHA-256 and the undo steps of the patch editor. Every facet is in exactly one patch. Changes nothing.",
        outputs: &[],
        reads: &[],
        input_schema: no_input,
        run: crate::patch::patch_list,
    },
    Tool {
        id: "patch.at",
        version: 1,
        action: Action::Read,
        label_key: "tool-patch-at",
        summary: "The facet a seed names ({\"facet\": n}, {\"point\": [x, y, z]} for the nearest facet, {\"ndc\": [x, y]} for the facet under a screen point): its index in the file, its corners, unit normal and area, and the patch and role it is in now (the window's hover outline). Works on any open mesh. Changes nothing.",
        outputs: &[],
        reads: &[],
        input_schema: crate::patch::at_schema,
        run: crate::patch::patch_at,
    },
    Tool {
        id: "patch.preview",
        version: 1,
        action: Action::Read,
        label_key: "tool-patch-preview",
        summary: "Which facets a plane pick would take, without taking them (the window's hover): from a seed ({\"facet\": n}, {\"point\": [x, y, z]} for the nearest facet, {\"ndc\": [x, y]} for the facet under a screen point), the facets connected across shared edges whose normal is within angle_deg (default 1) of the seed's and whose corners lie within tolerance (default 1e-5 of the model's longest side) of the seed's plane, as KoflCraft's detect_ports (connected false: every such facet of the plane); or with plane {point, normal} every facet on that plane (KoflCraft's patch.select_plane). within names the patches the pick may take from. tool names another selection to preview instead (grow, select_normal, select_box, brush), with that tool's fields. Gives the count, area, seed normal, the patches the facets are in now and the facet indices (up to limit, default 100000). Works on any open mesh. Changes nothing.",
        outputs: &[],
        reads: &[],
        input_schema: crate::patch::preview_schema,
        run: crate::patch::patch_preview,
    },
    Tool {
        id: "patch.select_plane",
        version: 1,
        action: Action::Read,
        label_key: "tool-patch-select-plane",
        summary: "Move the facets of a plane pick (as patch.preview: a seed or a plane given, angle_deg, tolerance, connected, within) into the patch name, made when new with role (else the role its name suggests: inlet, outlet, wall, symmetry or interface in the name); left out, the name is the next free one of the role (inlet, inlet_2, outlet, symmetry, walls, patch). Patches left without facets are removed. A pick that takes nothing or changes nothing is refused (PATCH004) and changes nothing. Needs a surface model (an STL or a surface file); an undo step of patch.undo.",
        outputs: &[],
        reads: &[],
        input_schema: crate::patch::select_plane_schema,
        run: crate::patch::patch_select_plane,
    },
    Tool {
        id: "patch.grow",
        version: 1,
        action: Action::Read,
        label_key: "tool-patch-grow",
        summary: "Smooth grow from a seed ({\"facet\": n}, {\"point\": [x, y, z]}, {\"ndc\": [x, y]}): across every shared edge whose two facets' normals differ by at most feature_angle_deg (default 30), neighbour against neighbour, so one click takes a whole curved wall or pipe and stops at sharp rims such as an inlet's or a symmetry plane's (KoflCraft patch.grow). keep_named (default true) leaves the facets of patches with a role alone, except the seed's own patch; within limits the patches it takes from. The facets go to the patch name, made when new with role (else the role its name suggests); left out, the name is the next free one of the role. Patches left without facets are removed. A pick that takes nothing or changes nothing is refused (PATCH004) and changes nothing. Needs a surface model (an STL or a surface file); an undo step of patch.undo.",
        outputs: &[],
        reads: &[],
        input_schema: crate::patch::grow_schema,
        run: crate::patch::patch_grow,
    },
    Tool {
        id: "patch.select_normal",
        version: 1,
        action: Action::Read,
        label_key: "tool-patch-select-normal",
        summary: "Pick by normal (KoflCraft patch.select_normal): the facets whose normal is within max_angle_deg (default 10) of direction, or of the seed's normal when no direction is given; with a seed, only those connected to it across shared edges unless connected is false. within limits the patches it takes from. The facets go to the patch name, made when new with role (else the role its name suggests); left out, the name is the next free one of the role. Patches left without facets are removed. A pick that takes nothing or changes nothing is refused (PATCH004) and changes nothing. Needs a surface model (an STL or a surface file); an undo step of patch.undo.",
        outputs: &[],
        reads: &[],
        input_schema: crate::patch::select_normal_schema,
        run: crate::patch::patch_select_normal,
    },
    Tool {
        id: "patch.select_box",
        version: 1,
        action: Action::Read,
        label_key: "tool-patch-select-box",
        summary: "Pick in a box: with min and max, the facets whose centroid (all_corners: every corner) lies in that box of the model (KoflCraft patch.select_box); with from_ndc and to_ndc, the facets facing the camera whose centroid falls in that rectangle of the screen (-1..1, y up), and with visible_only (default true) only those not hidden behind another face. within limits the patches it takes from. The facets go to the patch name, made when new with role (else the role its name suggests); left out, the name is the next free one of the role. Patches left without facets are removed. A pick that takes nothing or changes nothing is refused (PATCH004) and changes nothing. Needs a surface model (an STL or a surface file); an undo step of patch.undo.",
        outputs: &[],
        reads: &[],
        input_schema: crate::patch::select_box_schema,
        run: crate::patch::patch_select_box,
    },
    Tool {
        id: "patch.brush",
        version: 1,
        action: Action::Read,
        label_key: "tool-patch-brush",
        summary: "Paint facets: those facing the camera whose centroid lies on screen within radius_px (default 12) of a point of stroke (screen points, -1..1, y up), and with visible_only (default true) only those not hidden behind another face. within limits the patches it takes from. The facets go to the patch name, made when new with role (else the role its name suggests); left out, the name is the next free one of the role. Patches left without facets are removed. A pick that takes nothing or changes nothing is refused (PATCH004) and changes nothing. Needs a surface model (an STL or a surface file); an undo step of patch.undo.",
        outputs: &[],
        reads: &[],
        input_schema: crate::patch::brush_schema,
        run: crate::patch::patch_brush,
    },
    Tool {
        id: "patch.rename",
        version: 1,
        action: Action::Read,
        label_key: "tool-patch-rename",
        summary: "Rename the patch from to the free name to (1 to 64 ASCII letters, digits, _ or -, a FoehnCraft boundary name); its colour, visibility and selection stay with it. An undo step of patch.undo.",
        outputs: &[],
        reads: &[],
        input_schema: crate::patch::rename_schema,
        run: crate::patch::patch_rename,
    },
    Tool {
        id: "patch.set_role",
        version: 1,
        action: Action::Read,
        label_key: "tool-patch-set-role",
        summary: "Set the role of the patch name: wall, inlet, outlet, symmetry, interface or unspecified (KoflCraft's roles; FoehnCraft's case sets the boundary type by name). An undo step of patch.undo.",
        outputs: &[],
        reads: &[],
        input_schema: crate::patch::set_role_schema,
        run: crate::patch::patch_set_role,
    },
    Tool {
        id: "patch.merge",
        version: 1,
        action: Action::Read,
        label_key: "tool-patch-merge",
        summary: "Merge the patches into one at the place of the first, called name (one of them or a free name; default the first's) with role (default the first's). An undo step of patch.undo.",
        outputs: &[],
        reads: &[],
        input_schema: crate::patch::merge_schema,
        run: crate::patch::patch_merge,
    },
    Tool {
        id: "patch.clear",
        version: 1,
        action: Action::Read,
        label_key: "tool-patch-clear",
        summary: "Clear a boundary definition: the facets of the patch name (or of every patch, all true) go back to the patch unassigned (role unspecified), which is made when it is not there; the patch is removed. An undo step of patch.undo.",
        outputs: &[],
        reads: &[],
        input_schema: crate::patch::clear_schema,
        run: crate::patch::patch_clear,
    },
    Tool {
        id: "patch.rest",
        version: 1,
        action: Action::Read,
        label_key: "tool-patch-rest",
        summary: "All the rest becomes walls: every facet of a patch with no role yet (role unspecified, the STL's own solids and unassigned among them), or of the patches from, goes to the patch name (default walls) with role (default the role the name suggests, else wall). An undo step of patch.undo.",
        outputs: &[],
        reads: &[],
        input_schema: crate::patch::rest_schema,
        run: crate::patch::patch_rest,
    },
    Tool {
        id: "patch.undo",
        version: 1,
        action: Action::Read,
        label_key: "tool-patch-undo",
        summary: "Step back the last patch edit (select_plane, rename, set_role, merge, clear, rest, load): the patch editor's own history, up to 200 steps; the session's journal (journal.undo) undoes the camera and the display, never the patches.",
        outputs: &[],
        reads: &[],
        input_schema: no_input,
        run: crate::patch::patch_undo,
    },
    Tool {
        id: "patch.load",
        version: 1,
        action: Action::Read,
        label_key: "tool-patch-load",
        summary: "Read the patches of the open surface model from path: a KoflCraft patch map (koflcraft.patch-map 1.0, or 1.2 with the resolution of a STEP file, .json) whose source_sha256 is the model's STL or STEP file and whose facet_count is its facets, or a MurmelCraft surface file (.vtkhdf) of the same file (a STEP file at the same resolution); every facet one patch, names FoehnCraft boundary names (PATCH001 otherwise, and nothing changes). An undo step of patch.undo.",
        outputs: &[],
        reads: &["path"],
        input_schema: crate::patch::path_schema,
        run: crate::patch::patch_load,
    },
    Tool {
        id: "patch.save",
        version: 1,
        action: Action::WriteFiles,
        label_key: "tool-patch-save",
        summary: "Write the open surface model with its patches to path as a MurmelCraft surface file (VTKHDF PolyData, .vtkhdf, docs/surface-file.md): points, triangles, a patch per facet, the patch names and roles and the SHA-256 of the STL or STEP file; mesh.open reads it back as it was. A path ending in .json gets the KoflCraft patch map of the open STL or STEP file instead (kofl mesh --patches): what to give KoflCraft with the STEP file, so it meshes on the exact CAD faces.",
        outputs: &["path"],
        reads: &[],
        input_schema: crate::patch::path_schema,
        run: crate::patch::patch_save,
    },
    Tool {
        id: "patch.export_stl",
        version: 1,
        action: Action::WriteFiles,
        label_key: "tool-patch-export-stl",
        summary: "Write the open surface model to path as an ASCII STL with one named solid per patch (its facets grouped by patch), and beside it (map_path, default <name>.patches.json) the KoflCraft patch map 1.0 of that STL: its SHA-256, the facet count, the patches with their roles and the patch of each facet; what kofl generate-stl --patches and generate-duct read.",
        outputs: &["path", "map_path"],
        reads: &[],
        input_schema: crate::patch::export_stl_schema,
        run: crate::patch::patch_export_stl,
    },
    Tool {
        id: "prepare.status",
        version: 1,
        action: Action::Read,
        label_key: "tool-prepare-status",
        summary: "The state of Prepare for meshing on the open surface model (docs/prepare-for-meshing.md): each step (flow_space, of a STEP file only, heal, patches, edges, small_features, check) done, look, stop, waits (for the feature-edge crate shared with KoflCraft) or none; the patches (count, facets, facets without a role); the surface file (path, format, unsaved changes); the undo and redo steps left.",
        outputs: &[],
        reads: &[],
        input_schema: no_input,
        run: crate::prepare::prepare_status,
    },
    Tool {
        id: "prepare.auto",
        version: 1,
        action: Action::Read,
        label_key: "tool-prepare-auto",
        summary: "The Auto button of a Prepare for meshing step: flow_space marks the likely openings of the part in a STEP file (flow.propose; check and all leave them alone); heal does the safe repairs (heal.repair); patches puts every facet without a role into the patch walls (patch.rest; nothing to do when every facet has a role); check and all run Auto of every step not done, in order. Edges and small_features propose again with the stored cell size (PREP001 before one was given); what needs a choice is listed in waiting. Each an undo step of prepare.undo.",
        outputs: &[],
        reads: &[],
        input_schema: crate::prepare::auto_schema,
        run: crate::prepare::prepare_auto,
    },
    Tool {
        id: "prepare.undo",
        version: 1,
        action: Action::Read,
        label_key: "tool-prepare-undo",
        summary: "Step back the last edit of Prepare for meshing, whatever step made it: one history for the whole panel (today the patch edits, as patch.undo). Gives the edit undone, its step and the status.",
        outputs: &[],
        reads: &[],
        input_schema: no_input,
        run: crate::prepare::prepare_undo,
    },
    Tool {
        id: "prepare.redo",
        version: 1,
        action: Action::Read,
        label_key: "tool-prepare-redo",
        summary: "Take the last undone edit of Prepare for meshing again (PATCH009 when there is none; a new edit drops the undone ones). Gives the edit redone, its step and the status.",
        outputs: &[],
        reads: &[],
        input_schema: no_input,
        run: crate::prepare::prepare_redo,
    },
    Tool {
        id: "prepare.set_unit",
        version: 1,
        action: Action::Read,
        label_key: "tool-prepare-set-unit",
        summary: "Say the unit of the numbers of the open surface model: mm, cm, m or in. An STL says none, so it counts as millimetres until this is called; a surface file says its own (length_unit). The numbers stay as they are: lengths are named in the unit, prepare.save and patch.save write it into the surface file, from which KoflCraft makes its mesh in metres, and patch.export_stl writes millimetres. An open blocking in the old unit takes the new one. Returns unit, changed and size (of the model, metres). Refused with PREP013 for a model cut from a STEP file, which is in metres.",
        outputs: &[],
        reads: &[],
        input_schema: crate::prepare::unit_schema,
        run: crate::prepare::prepare_set_unit,
    },
    Tool {
        id: "prepare.save",
        version: 1,
        action: Action::WriteFiles,
        label_key: "tool-prepare-save",
        summary: "Write the work of Prepare for meshing to the surface file (VTKHDF PolyData, docs/surface-file.md): path, else the file written last or opened (PREP002 when there is none). Format 1.1 with the feature lines and small features when the surface has them, else 1.0 (the patches, as patch.save). When places are marked to be closed in the CAD (zone.set cad), also writes the CAD to-do list <stem>.cad-todo.toml beside it (number, kind, size, cell, place; TOML), and removes an old one when none is marked. Clears the unsaved-changes mark.",
        outputs: &["path"],
        reads: &[],
        input_schema: crate::prepare::save_schema,
        run: crate::prepare::prepare_save,
    },
    Tool {
        id: "edge.detect",
        version: 1,
        action: Action::Read,
        label_key: "tool-edge-detect",
        summary: "Prepare for meshing, Edges step 1 (KoflCraft's tool of the same name, on the open surface model): find the feature lines, chains of sharp edges open or closed, with the crate shared with KoflCraft, and keep them unmarked; borders between patches are lines. strong_deg (default 40) and weak_deg (default 20, or half a strong angle given alone) replace the stored angles. Marks set by hand stay; an earlier proposal is dropped (run edge.propose). An undo step of prepare.undo; prepare.save writes the surface file 1.1.",
        outputs: &[],
        reads: &[],
        input_schema: crate::edge::detect_schema,
        run: crate::edge::edge_detect,
    },
    Tool {
        id: "edge.propose",
        version: 1,
        action: Action::Read,
        label_key: "tool-edge-propose",
        summary: "Prepare for meshing, Edges step 2 (KoflCraft's tool): propose keep or relax for every feature line for the cell size of the mesh (kept: sharp, long and connected; borders always) and find the small features, as KoflCraft does; detects first with strong_deg and weak_deg when given (the slider), else with the stored angles. cell_size is stored; min_size defaults to a sixth of it. Marks and small-feature actions set by hand stay. An undo step of prepare.undo.",
        outputs: &[],
        reads: &[],
        input_schema: crate::edge::propose_schema,
        run: crate::edge::edge_propose,
    },
    Tool {
        id: "edge.set",
        version: 1,
        action: Action::Read,
        label_key: "tool-edge-set",
        summary: "Mark feature lines by hand (KoflCraft's tool): class keep, relax or auto (back to the proposal), for lines (numbers from edge.list), every line inside a box, every line with a reason code, or the lines selected (selected true; the window's K, R, U). Borders are always kept (PREP006). A mark by hand is never changed by the proposal; the lines that depend on it are proposed again, so line numbers can change. An undo step of prepare.undo.",
        outputs: &[],
        reads: &[],
        input_schema: crate::edge::set_schema,
        run: crate::edge::edge_set,
    },
    Tool {
        id: "edge.list",
        version: 1,
        action: Action::Read,
        label_key: "tool-edge-list",
        summary: "List the feature lines of the open surface model (KoflCraft's tool and fields): class (keep, relax, unmarked), set automatically or by hand, the reason in words and its code, length, mean turn, closed, middle point and loose ends; a summary, the settings used and the small features.",
        outputs: &[],
        reads: &[],
        input_schema: crate::edge::list_schema,
        run: crate::edge::edge_list,
    },
    Tool {
        id: "feature.small",
        version: 1,
        action: Action::Read,
        label_key: "tool-feature-small",
        summary: "The small features of the open surface model (KoflCraft's tool): short lines, sharp lines with a loose end, narrow faces, thin gaps and thin walls, each with size, local cell, place and what the mesh does (relax, resolve with a cell size, or stop: the mesh stops there; resolve_cell_size, a third of its size, would resolve it). relax lets the mesh go over features (by number), so a thin gap no longer stops it; auto hands them back to the rule. An undo step of prepare.undo.",
        outputs: &[],
        reads: &[],
        input_schema: crate::edge::small_schema,
        run: crate::edge::feature_small,
    },
    Tool {
        id: "edge.preview",
        version: 1,
        action: Action::Read,
        label_key: "tool-edge-preview",
        summary: "Draw the lines a detection at strong_deg finds (weak angle half of it), unmarked, in place of the stored ones: the Edges step's slider while it moves (detection only, fast). clear true draws the stored lines again. Stores nothing.",
        outputs: &[],
        reads: &[],
        input_schema: crate::edge::preview_schema,
        run: crate::edge::edge_preview,
    },
    Tool {
        id: "edge.hover",
        version: 1,
        action: Action::Read,
        label_key: "tool-edge-hover",
        summary: "Outline the feature line under a screen point (ndc, -1..1, y up; the line seen nearest within tolerance) and give it with class, who set it, reason, length and mean turn, as the window's tip shows it; without ndc no line is outlined.",
        outputs: &[],
        reads: &[],
        input_schema: crate::edge::hover_schema,
        run: crate::edge::edge_hover,
    },
    Tool {
        id: "edge.select",
        version: 1,
        action: Action::Read,
        label_key: "tool-edge-select",
        summary: "Select feature lines: by number, the line under a screen point (ndc, a click) or every line with a point seen inside a screen box (box, a drag); mode set (default), add (Shift) or remove (Ctrl, Cmd). Gives the selection, its length and its reason codes; edge.set with selected true marks it.",
        outputs: &[],
        reads: &[],
        input_schema: crate::edge::select_schema,
        run: crate::edge::edge_select,
    },
    Tool {
        id: "edge.show",
        version: 1,
        action: Action::Read,
        label_key: "tool-edge-show",
        summary: "Show or hide the feature lines of a class (keep, relax, unmarked) or the rings at loose ends: the eyes of the Edges step.",
        outputs: &[],
        reads: &[],
        input_schema: crate::edge::show_schema,
        run: crate::edge::edge_show,
    },
    Tool {
        id: "feature.go",
        version: 1,
        action: Action::Read,
        label_key: "tool-feature-go",
        summary: "Frame a small feature (by number, feature.small): the view centres on it and shows a box of six times its size or cell around it. A camera step of journal.undo.",
        outputs: &[],
        reads: &[],
        input_schema: crate::edge::go_schema,
        run: crate::edge::feature_go,
    },
    Tool {
        id: "step.status",
        version: 1,
        action: Action::Read,
        label_key: "tool-step-status",
        summary: "What the open STEP file holds and how finely its CAD faces are cut into triangles (step null when no STEP file is open): bodies, solids, faces by kind of surface, edges, the file's length unit (the model is in metres), the CAD system that wrote it, its materials with their bodies, the bodies it hides (shown all the same); the resolution (preset and own values, in words, and as chord, angle_deg and max_edge), the triangles and largest_distance, the largest distance of a triangle from its CAD face; what is missing or coarser than asked: skipped (parts not read, with the reason), refused (faces without triangles) and coarser (face numbers). default is the resolution a STEP file opens at. Changes nothing.",
        outputs: &[],
        reads: &[],
        input_schema: no_input,
        run: crate::step::step_status,
    },
    Tool {
        id: "step.set_resolution",
        version: 1,
        action: Action::Read,
        label_key: "tool-step-set-resolution",
        summary: "Cut the CAD faces of the open STEP file into triangles again, at the resolution given whole: a preset (coarse, normal, fine: distances of the model's size and angles) and own values where given (chord and max_edge in metres, angle_deg 1 to 15); nothing given is normal. KoflCraft gives the same triangles for the same file and resolution. Patch names, roles and colours stay on their CAD faces (a face split between patches goes whole to the one with most of it: split_faces), the feature lines are found again and marks set by hand stay where the line still is (lost_marks). One undo step of prepare.undo. Refused with MESH034 without a STEP file or for a value out of range.",
        outputs: &[],
        reads: &[],
        input_schema: crate::step::set_resolution_schema,
        run: crate::step::step_set_resolution,
    },
    Tool {
        id: "flow.status",
        version: 1,
        action: Action::Read,
        label_key: "tool-flow-status",
        summary: "The flow space of the open STEP file (flow null when none is open): its solid parts, each with whether it is one of those chosen, its kind and its material; gaps, the gaps between them wider than the file's tolerance, each with the two parts, their CAD faces, its smallest and largest width (metres), the area, a place, state (ask, close, keep), wet (whether the fluid gets to it) and cannot_close; gap_limit; wall_per_part; the openings marked, each with name, role, extend (the straight duct in front of it, metres), the space it leads into, the CAD edges round it, centre, out (the direction out of the part), diameter and why it was proposed; inside, the CAD faces named as touched by the fluid; closed and spaces, each closed space with its name, whether it is taken, its openings, the CAD faces it touches and its volume (cubic metres, on the exact faces); or problem: why there is none, with the holes still open (each can be marked by its edges), where one gets outside, the CAD faces on the way and the gap it runs through; used: whether the model shown is the flow space or the part; the flow space file and whether the choices changed since. saves_to is where flow.save writes. The open window works out a volume beside its own work: other flow tools give null for it until it is there, this one waits. Changes nothing.",
        outputs: &[],
        reads: &[],
        input_schema: no_input,
        run: crate::flow::flow_status,
    },
    Tool {
        id: "flow.find",
        version: 1,
        action: Action::Read,
        label_key: "tool-flow-find",
        summary: "Every opening of the solid parts of the open STEP file, taken together, the likely ends of the flow space first: the holes one can look into from outside, each with its CAD edges, centre, direction, diameter, rank (likely, possible, unlikely), the reason in words, the CAD file's own name for it, the space behind it (openings of one number share it) and the name it is marked with; and the gaps between the parts as flow.status lists them. KoflCraft's flow.find gives the same. Changes nothing (FLOW001 without a STEP file or a solid part).",
        outputs: &[],
        reads: &[],
        input_schema: crate::flow::parts_schema,
        run: crate::flow::flow_find,
    },
    Tool {
        id: "flow.at",
        version: 1,
        action: Action::Read,
        label_key: "tool-flow-at",
        summary: "Which opening one means by pointing at a CAD edge or an end face, without marking it (the window's hover): the hole the edge runs round, or the hole in the face nearest the point, with its CAD edges, centre, direction, diameter, the name it is marked with, the rank and reason of the search, and problem when it cannot be an opening. FLOW002 where there is none. Changes nothing.",
        outputs: &[],
        reads: &[],
        input_schema: crate::flow::at_input,
        run: crate::flow::flow_at,
    },
    Tool {
        id: "flow.propose",
        version: 1,
        action: Action::Read,
        label_key: "tool-flow-propose",
        summary: "Auto of the Flow space step: mark the openings the parts most likely have, each with a name, a role (the widest is the inlet, the others outlets, unless the CAD file names them) and the reason; small holes in the same walls are closed, bolt and screw holes left out; of several parts each space behind them gets a name, which the openings carry. Marks made before are replaced. FLOW002 when no opening is likely. An undo step of prepare.undo.",
        outputs: &[],
        reads: &[],
        input_schema: crate::flow::parts_schema,
        run: crate::flow::flow_propose,
    },
    Tool {
        id: "flow.mark",
        version: 1,
        action: Action::Read,
        label_key: "tool-flow-mark",
        summary: "Mark one opening of the flow space by pointing at it: one CAD edge of its rim is enough, or the face with the hole. Without a name and a role the first is the inlet and the others are outlets. The role wall closes a hole that is no end of the flow. FLOW002 where no opening is, FLOW003 when it is marked already or its cap or duct cannot be. An undo step of prepare.undo.",
        outputs: &[],
        reads: &[],
        input_schema: crate::flow::mark_schema,
        run: crate::flow::flow_mark,
    },
    Tool {
        id: "flow.edit",
        version: 1,
        action: Action::Read,
        label_key: "tool-flow-edit",
        summary: "Change an opening: its name, its role, the length of the straight duct in front of it (extend, metres) its direction (flip) or the space it leads into (space). While the flow space is shown it is made again. FLOW003 when the result can be no opening (the part passes through the duct, a name twice) and nothing changes. An undo step of prepare.undo.",
        outputs: &[],
        reads: &[],
        input_schema: crate::flow::edit_schema,
        run: crate::flow::flow_edit,
    },
    Tool {
        id: "flow.remove",
        version: 1,
        action: Action::Read,
        label_key: "tool-flow-remove",
        summary: "Take marks of openings away, by name, or all of them. When the space is no longer closed the part is shown again. An undo step of prepare.undo.",
        outputs: &[],
        reads: &[],
        input_schema: crate::flow::remove_schema,
        run: crate::flow::flow_remove,
    },
    Tool {
        id: "flow.inside",
        version: 1,
        action: Action::Read,
        label_key: "tool-flow-inside",
        summary: "Say on which side the fluid is by CAD faces it touches: with faces named only the spaces with one of them on their wall are made, and an opening whose outside holds one is turned round. flow.space leaves one of several spaces out by its name. at names one face, or takes it back. Needed only when a part has several separate spaces or an opening looks the wrong way. An undo step of prepare.undo.",
        outputs: &[],
        reads: &[],
        input_schema: crate::flow::inside_schema,
        run: crate::flow::flow_inside,
    },
    Tool {
        id: "flow.parts",
        version: 1,
        action: Action::Read,
        label_key: "tool-flow-parts",
        summary: "Choose the solid parts the flow space is taken out of. Parts that touch are one from there on, so the space inside a pipe through a tank and the space round it stay apart, each a space of its own. Openings and gaps already decided stay where these parts still have them (removed counts the openings that went). wall_per_part gives the walls of each part a patch of their own (PART_wall), as they start with several parts. FLOW001 for a name that is no solid part, TOOL002 without parts and wall_per_part. An undo step of prepare.undo.",
        outputs: &[],
        reads: &[],
        input_schema: crate::flow::chosen_schema,
        run: crate::flow::flow_parts,
    },
    Tool {
        id: "flow.gap",
        version: 1,
        action: Action::Read,
        label_key: "tool-flow-gap",
        summary: "Decide what happens with the gaps between the parts, one, several or all of them (requirement FS-15): close takes the two parts as touching there, keep lets the fluid into the gap. A gap nobody decided on is taken as closed until then, and KoflCraft refuses the file while the fluid gets to one. Without gaps, close leaves out those that cannot be closed (cannot_close says why). limit is the widest gap that is listed. to_decide counts those the fluid gets to without an answer. FLOW006 for a gap that is not there or cannot be closed. An undo step of prepare.undo.",
        outputs: &[],
        reads: &[],
        input_schema: crate::flow::gap_schema,
        run: crate::flow::flow_gap,
    },
    Tool {
        id: "flow.space",
        version: 1,
        action: Action::Read,
        label_key: "tool-flow-space",
        summary: "Name a closed space, such as water or air, or take it into the model and the file or leave it out (take). Openings named after the space follow its name (water_inlet). KoflCraft meshes one space at a time: kofl mesh NAME.flow.toml OUT --space water. FLOW002 for a space that is not there, FLOW003 for a name that is taken or cannot be a patch name, or when no space would stay. An undo step of prepare.undo.",
        outputs: &[],
        reads: &[],
        input_schema: crate::flow::space_schema,
        run: crate::flow::flow_space,
    },
    Tool {
        id: "flow.solid",
        version: 1,
        action: Action::Read,
        label_key: "tool-flow-solid",
        summary: "Say what the parts are for a solver (kind: solid, porous or fluid) and what they are made of (material), one, several or all of them (requirement FS-16). Both start from the STEP file and are kept in the flow space file; meshing the parts themselves is a later stage. FLOW002 for a part that is not chosen. An undo step of prepare.undo.",
        outputs: &[],
        reads: &[],
        input_schema: crate::flow::solid_schema,
        run: crate::flow::flow_solid,
    },
    Tool {
        id: "flow.use",
        version: 1,
        action: Action::Read,
        label_key: "tool-flow-use",
        summary: "Show the flow space the openings make and work on it from now on (on true), or the part again (on false). The flow space is a surface model on the CAD faces the fluid touches, one patch per opening, per duct (NAME_duct) and per wall patch, the rest the patch wall, or PART_wall for each part with wall_per_part; every later step of Prepare for meshing works on it, and names and roles given there go into the flow space file. FLOW004 while the openings make no closed space. An undo step of prepare.undo.",
        outputs: &[],
        reads: &[],
        input_schema: crate::flow::use_schema,
        run: crate::flow::flow_use,
    },
    Tool {
        id: "flow.save",
        version: 1,
        action: Action::WriteFiles,
        label_key: "tool-flow-save",
        summary: "Write the flow space file (NAME.flow.toml, readable TOML) beside the STEP file: the openings with names, roles, ducts and CAD edges, the wall patches as lists of CAD faces, the parts with their kinds and materials, the gaps with what was decided, the resolution and the BLAKE3 of the STEP file. kofl mesh NAME.flow.toml OUT meshes the flow space from it on the exact CAD faces (with several spaces one of them, --space NAME), and mesh.open opens it. FLOW005 when it cannot be written, the STEP file changed, or a file is there that was not read or written here (overwrite true replaces it).",
        outputs: &["path"],
        reads: &[],
        input_schema: crate::flow::save_schema,
        run: crate::flow::flow_save,
    },
    Tool {
        id: "flow.load",
        version: 1,
        action: Action::Read,
        label_key: "tool-flow-load",
        summary: "Read the openings, wall patches and resolution of a flow space file (.flow.toml) for the open STEP file and show the flow space it makes. FLOW005 for a file that cannot be read or belongs to another STEP file. An undo step of prepare.undo.",
        outputs: &[],
        reads: &["path"],
        input_schema: crate::flow::load_schema,
        run: crate::flow::flow_load,
    },
    Tool {
        id: "heal.check",
        version: 2,
        action: Action::Read,
        label_key: "tool-heal-check",
        summary: "What keeps KoflCraft from meshing the open surface model (Prepare for meshing, the Heal step), found by the code kofl heal runs: near-equal points, duplicate, zero-area and needle triangles, winding and inward shells, holes and open borders, non-manifold edges and fins, loose pieces, crossing triangles, patches that are almost flat. heal has a count per check, how many items stop the mesh, how many are safe to repair, the weld tolerance and the repairs done so far (log); items lists the first 200, each with number, code, what (in words), place (at, bounds), size, triangles, stops_mesh and repairs, the ones to choose from with the default first (none for the triangles of a STEP file: mend the CAD model). A surface up to 100,000 facets is checked by itself, a larger one by this tool. Changes nothing.",
        outputs: &[],
        reads: &[],
        input_schema: crate::tools::no_input,
        run: crate::heal::heal_check,
    },
    Tool {
        id: "heal.go",
        version: 1,
        action: Action::Read,
        label_key: "tool-heal-go",
        summary: "Frame an item of the Heal step (by number, heal.check) and outline it in the selection colour; one on the far side is seen from the standard view that faces it. A camera step of journal.undo.",
        outputs: &[],
        reads: &[],
        input_schema: crate::heal::go_schema,
        run: crate::heal::heal_go,
    },
    Tool {
        id: "heal.repair",
        version: 1,
        action: Action::Read,
        label_key: "tool-heal-repair",
        summary: "Repair the open surface model with KoflCraft's code (the input of kofl's heal.repair without the files): repairs safe (what cannot change the shape: near points joined, duplicate and zero-area triangles taken out, every shell wound outward) or all (also fins and small loose pieces removed, holes filled, crossings cut, as the checks propose), or items (numbers of one kind) with one repair, default each item's own. Every facet keeps its patch; a hole filled flat becomes a patch of its own without a role (opening, opening_2, ...), one filled smooth joins the wall around it. The STL is not touched: prepare.save writes the healed surface with the list of repairs. Gives what was done (healed: changed, repairs in words, facets, openings, removed patches) and the check of the new surface; item numbers are new after it. An undo step of prepare.undo. PREP011 for an unknown number, a repair that does not mend the item or a STEP file.",
        outputs: &[],
        reads: &[],
        input_schema: crate::heal::repair_schema,
        run: crate::heal::heal_repair,
    },
    Tool {
        id: "solid.set",
        version: 1,
        action: Action::Read,
        label_key: "tool-solid-set",
        summary: "Show on a plane through the open surface model what FoehnCraft takes as solid, sound or broken, computed with the code it cuts its meshes with (Prepare for meshing, the Heal step). show inside: solid where the winding number is above one half, open elsewhere, and doubtful where it is more than 0.2 away from 1 or 0, as beside a hole, in overlapping shells or in a cavity wound the wrong way; show distance: the signed distance to the surface, negative inside, with contour lines. The wall is a thick line and the model is see-through meanwhile. Gives the solid area of the plane, the doubtful share of its points, the deepest place inside, the colour range and the contour step, in the units of the model. A repair makes it again. One plane at a time; it is not saved with a session. A display step of journal.undo. PREP012 when it cannot be made.",
        outputs: &[],
        reads: &[],
        input_schema: crate::solid::set_schema,
        run: crate::solid::solid_set,
    },
    Tool {
        id: "solid.clear",
        version: 1,
        action: Action::Read,
        label_key: "tool-solid-clear",
        summary: "Take the slice of solid.set away. A display step of journal.undo.",
        outputs: &[],
        reads: &[],
        input_schema: crate::tools::no_input,
        run: crate::solid::solid_clear,
    },
    Tool {
        id: "zone.list",
        version: 1,
        action: Action::Read,
        label_key: "tool-zone-list",
        summary: "The problem zones of the open surface model (Prepare for meshing): the small features where KoflCraft stops the mesh (level stop, red), where poor cells are likely (poor, yellow: resolved rings whose wall layers thin out, gaps narrower than a cell) and those a decision changed (decided: caps, features let go by hand), red first. Each zone has its small feature's number, kind, size, cell, place, a line of why, its options (cap, resolve, relax, smaller_cells, cad, auto: available or not, with a note) and for a cap the crate's preview (cap and removed area) or why the crate could not cap it. Changes nothing.",
        outputs: &[],
        reads: &[],
        input_schema: crate::zone::list_schema,
        run: crate::zone::zone_list,
    },
    Tool {
        id: "zone.set",
        version: 1,
        action: Action::Read,
        label_key: "tool-zone-set",
        summary: "Take an option for a problem zone (by number, zone.list): cap (a dead-end gap narrower than a cell is closed at its mouth; the crate decides whether it can, and the file keeps only the action, kofl mesh caps again), relax (the mesh goes over it, as feature.small), smaller_cells (the min size of the whole surface becomes what resolves a gap that stops the mesh, and the proposal runs again; set the same min size for kofl mesh), cad (a place that stops the mesh is marked to be closed in the CAD: the run still stops there, and prepare.save lists it in the CAD to-do list beside the surface file), auto (back to the rule, the CAD mark too). resolve with a size of your own is refused with PREP009 until kofl mesh reads one. An undo step of prepare.undo; numbers can change after it.",
        outputs: &[],
        reads: &[],
        input_schema: crate::zone::set_schema,
        run: crate::zone::zone_set,
    },
    Tool {
        id: "zone.show",
        version: 1,
        action: Action::Read,
        label_key: "tool-zone-show",
        summary: "The switch Problem zones: on colours the surface red where KoflCraft stops the mesh and yellow where poor cells are likely, and draws the caps' preview (the cap in teal, an outline where the cap removes the gap); off draws the surface as it is.",
        outputs: &[],
        reads: &[],
        input_schema: crate::zone::show_schema,
        run: crate::zone::zone_show,
    },
    Tool {
        id: "zone.go",
        version: 1,
        action: Action::Read,
        label_key: "tool-zone-go",
        summary: "Frame a problem zone (by number, zone.list), as feature.go frames its small feature. A camera step of journal.undo.",
        outputs: &[],
        reads: &[],
        input_schema: crate::zone::go_schema,
        run: crate::zone::zone_go,
    },
    Tool {
        id: "view.move6",
        version: 1,
        action: Action::Read,
        label_key: "tool-view-move6",
        summary: "One step of a SpaceMouse (the window calls it each frame the cap is moved): axes [tx, ty, tz, rx, ry, rz] from -1 to 1 in the puck frame (x right, y up, z towards you; turns by the right-hand rule about them), held for dt_s seconds (default 1/60, at most 0.1). With the SpaceMouse settings (settings.set_spacemouse): in object mode the model follows the cap (slide, pull closer, twist and tilt about pivot, default the target; a pull or push zooms towards cursor_ndc, -1..1 y up, when given), in camera mode the eye does. The window passes the point of the model under the cursor as the gesture starts (pivot cursor, the default) or the centre of the shown faces, and the cursor while Zoom to cursor is on. Speeds are per second, so the frame rate does not matter. Gives the camera and whether it moved.",
        outputs: &[],
        reads: &[],
        input_schema: crate::spacemouse::move6_schema,
        run: crate::spacemouse::view_move6,
    },
    Tool {
        id: "spacemouse.status",
        version: 1,
        action: Action::Read,
        label_key: "tool-spacemouse-status",
        summary: "The SpaceMouse: the device the window reads now (source driver or hid, and its name; null in the CLI or with none), its settings, the buttons bound to commands (button n is the key SpaceMouse<n> of the command table, set with settings.set_keys), and link: how the window's connection went (attempts, source, heard: whether the device answered since the last one, problem). Changes nothing.",
        outputs: &[],
        reads: &[],
        input_schema: no_input,
        run: crate::spacemouse::spacemouse_status,
    },
    Tool {
        id: "spacemouse.reconnect",
        version: 1,
        action: Action::Read,
        label_key: "tool-spacemouse-reconnect",
        summary: "Connect to the SpaceMouse again, as switching it off and on in its settings does: the window unregisters from the 3Dconnexion driver and registers anew (or restarts the direct read) on its next frame. For a puck that does not answer, for example after another program took the driver. Gives requested (false, with the reason, while the SpaceMouse is off). The window also retries by itself when the driver names no device after a connection; spacemouse.status shows how the link went.",
        outputs: &[],
        reads: &[],
        input_schema: no_input,
        run: crate::spacemouse::spacemouse_reconnect,
    },
    Tool {
        id: "settings.set_spacemouse",
        version: 1,
        action: Action::WriteFiles,
        label_key: "tool-settings-set-spacemouse",
        summary: "Set up the SpaceMouse: enabled (off: the window ignores it), mode object (the model follows the cap, the default) or camera (the eye does), pivot cursor (turn about the point under the cursor as a gesture starts, the centre over empty space, and zoom towards the cursor while Zoom to cursor is on; the default) or centre (always the centre of the shown faces), speed and pan_speed, zoom_speed, turn_speed (each 0.1 to 10, all multiplied), dead_zone (0 to 0.5 of full deflection counts as rest), dominant (only the strongest axis moves), and per axis (tx, ty, tz, rx, ry, rz) enabled, invert and speed (0.1 to 10, times the speed of its kind: so tilting can be slower than twisting). reset puts every value back first. Applied live; writes [spacemouse] in settings.toml. The buttons are keys: settings.set_keys with SpaceMouse1, SpaceMouse2, ….",
        outputs: &[],
        reads: &[],
        input_schema: crate::spacemouse::set_schema,
        run: crate::spacemouse::settings_set_spacemouse,
    },
];
