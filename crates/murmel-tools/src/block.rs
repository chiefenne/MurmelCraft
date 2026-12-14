//! The tools of the Blocking editor, stage M1 "See"
//! ([`murmel_engine::blocking`]): open, save and close a block topology
//! of KoflCraft's block mesher, read its check, pick and select its
//! corners, edges, faces and blocks, and set its look. Ids as
//! KoflCraft's where the action is the same (`block.check`).

use std::path::PathBuf;

use murmel_engine::Session;
use murmel_engine::blocking::{Filter, Hidden, Look, Pick, SnapMode, Target, Tool};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::tools::{finite, object, parse};
use crate::{Diagnostic, Run};

fn mesh_err(e: murmel_mesh::MeshError) -> Diagnostic {
    Diagnostic::new(e.code, e.message)
}

fn need_blocking(s: &Session) -> Result<&murmel_engine::blocking::Blocking, Diagnostic> {
    s.blocking
        .as_ref()
        .ok_or_else(|| Diagnostic::new("BLOCKING002", "no blocking is open (block.open)"))
}

fn need_blocking_mut(
    s: &mut Session,
) -> Result<&mut murmel_engine::blocking::Blocking, Diagnostic> {
    s.blocking
        .as_mut()
        .ok_or_else(|| Diagnostic::new("BLOCKING002", "no blocking is open (block.open)"))
}

/// What the tools answer: the blocking as it stands.
fn blocking_json(s: &Session) -> Value {
    s.blocking.as_ref().map_or(Value::Null, |b| b.json())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PathInput {
    path: PathBuf,
}

pub(crate) fn open_schema() -> Value {
    object(
        json!({"path": {"type": "string", "description": "A block topology of KoflCraft's block mesher (koflcraft.block-topology 1.0, the topo.json that kofl mesh reads)"}}),
        &["path"],
    )
}

pub(crate) fn block_open(input: Value, s: &mut Session) -> Run {
    let i: PathInput = parse(input)?;
    let notes = s.open_blocking(&i.path).map_err(mesh_err)?;
    let mut out = blocking_json(s);
    out["warnings"] = json!(
        notes
            .iter()
            .map(|n| Diagnostic::new("BLOCKING003", n.clone()))
            .collect::<Vec<_>>()
    );
    out["wall"] = json!(s.mesh.as_ref().map(|m| &m.path));
    Ok(out)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SaveInput {
    #[serde(default)]
    path: Option<PathBuf>,
}

pub(crate) fn save_schema() -> Value {
    object(
        json!({"path": {"type": "string", "description": "Where to write the topology (.json); left out: the file it was opened from or saved to last"}}),
        &[],
    )
}

pub(crate) fn block_save(input: Value, s: &mut Session) -> Run {
    let i: SaveInput = parse(input)?;
    let b = need_blocking_mut(s)?;
    let path = i.path.unwrap_or_else(|| b.path.clone());
    b.save(&path).map_err(mesh_err)?;
    let mut out = b.json();
    out["files"] = json!([path]);
    Ok(out)
}

pub(crate) fn no_input() -> Value {
    object(json!({}), &[])
}

pub(crate) fn block_close(_: Value, s: &mut Session) -> Run {
    let was = s.blocking.take().map(|b| b.path);
    Ok(json!({"closed": was}))
}

pub(crate) fn block_info(_: Value, s: &mut Session) -> Run {
    let b = need_blocking(s)?;
    let list = b.corner_list();
    let mut out = blocking_json(s);
    out["corner_list"] = json!(list);
    Ok(out)
}

/// The check: KoflCraft's own answer (counts, chains, faces, the class
/// of the surfaces' edges) when it passes, and the list the panel shows.
pub(crate) fn block_check(_: Value, s: &mut Session) -> Run {
    let b = need_blocking(s)?;
    let kofl = b.koflcraft_check();
    Ok(json!({"passed": b.check.passed, "list": b.check, "koflcraft": kofl}))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SelectInput {
    #[serde(default)]
    items: Vec<String>,
    #[serde(default)]
    add: bool,
    #[serde(default)]
    clear: bool,
}

pub(crate) fn select_schema() -> Value {
    object(
        json!({
            "items": {"type": "array", "items": {"type": "string"}, "description": "Ids: corner:<n>, edge:<a>-<b>, face:<a>-<b>-<c>-<d> (corners in any order) or block:<n>; numbers as in the file, from 0"},
            "add": {"type": "boolean", "description": "Add to the selection (an item already in it is taken out); else the items replace it"},
            "clear": {"type": "boolean", "description": "Clear the selection first"}
        }),
        &[],
    )
}

pub(crate) fn block_select(input: Value, s: &mut Session) -> Run {
    let i: SelectInput = parse(input)?;
    let b = need_blocking_mut(s)?;
    let picks: Vec<Pick> = i
        .items
        .iter()
        .map(|id| {
            Pick::parse(id, b).ok_or_else(|| {
                Diagnostic::new(
                    "BLOCKING004",
                    format!(
                        "{id} is no item of the blocking ({} corners, {} blocks; ids corner:<n>, edge:<a>-<b>, face:<a>-<b>-<c>-<d>, block:<n>)",
                        b.file.vertices.len(),
                        b.file.blocks.len()
                    ),
                )
            })
        })
        .collect::<Result<_, _>>()?;
    if i.clear || !i.add {
        b.selection.clear();
    }
    for p in picks {
        b.select(Some(p), true);
    }
    b.touch();
    Ok(blocking_json(s))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PickInput {
    ndc: [f64; 2],
    #[serde(default)]
    add: bool,
}

pub(crate) fn pick_schema() -> Value {
    object(
        json!({
            "ndc": {"type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2, "description": "The point in the view, -1..1 each way, y up"},
            "add": {"type": "boolean", "description": "Add to the selection (Shift + click); else the item replaces it, and nothing there clears it"}
        }),
        &["ndc"],
    )
}

/// A click: the item under the point, what is in front first, within
/// the filter (block.filter).
pub(crate) fn block_pick(input: Value, s: &mut Session) -> Run {
    let i: PickInput = parse(input)?;
    for v in i.ndc {
        finite(v, "ndc")?;
    }
    let (origin, radius) = s
        .mesh
        .as_ref()
        .map_or(([0.0; 3], 1.0), |m| (m.surface.origin, m.surface.radius));
    let px = s.viewport;
    let cam = s.camera.clone();
    let b = need_blocking_mut(s)?;
    let p = b.pick(&cam, i.ndc, px, origin, radius);
    b.select(p, i.add);
    let mut out = blocking_json(s);
    out["picked"] = json!(p.map(|p| p.id()));
    Ok(out)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FilterInput {
    filter: Filter,
}

pub(crate) fn filter_schema() -> Value {
    object(
        json!({"filter": {"type": "string", "enum": Filter::ALL.map(|f| f.key()), "description": "What a click picks: any (corners before edges before faces at one place), corners, edges, faces or blocks (through their faces)"}}),
        &["filter"],
    )
}

pub(crate) fn block_filter(input: Value, s: &mut Session) -> Run {
    let i: FilterInput = parse(input)?;
    need_blocking_mut(s)?.filter = i.filter;
    Ok(blocking_json(s))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LookInput {
    #[serde(default)]
    hidden: Option<Hidden>,
    #[serde(default)]
    dim: Option<f32>,
    #[serde(default)]
    fade: Option<f32>,
    #[serde(default)]
    halos: Option<bool>,
    #[serde(default)]
    rock: Option<bool>,
    #[serde(default)]
    wall_opacity: Option<f32>,
    #[serde(default)]
    line_px: Option<f32>,
    #[serde(default)]
    corner_px: Option<f32>,
    #[serde(default)]
    inset: Option<f64>,
}

pub(crate) fn look_schema() -> Value {
    object(
        json!({
            "hidden": {"type": "string", "enum": Hidden::ALL.map(|h| h.key()), "description": "Block edges behind the wall: dimmed (dimmed and dashed), shown (as those in front) or off"},
            "dim": {"type": "number", "minimum": 0, "maximum": 1, "description": "How much of the background a hidden edge takes on"},
            "fade": {"type": "number", "minimum": 0, "maximum": 1, "description": "Depth fade: how much of the background the farthest edges take on (0 off)"},
            "halos": {"type": "boolean", "description": "A gap in the background's colour about each edge, so edges in front break those behind"},
            "rock": {"type": "boolean", "description": "The window rocks the view a few degrees while the pointer rests in it (after 2.5 s)"},
            "wall_opacity": {"type": "number", "minimum": murmel_engine::geometry::MIN_OPACITY, "maximum": 1, "description": "The see-through wall's opacity while the blocking is open"},
            "line_px": {"type": "number", "minimum": murmel_engine::blocking::MIN_LINE_PX, "maximum": murmel_engine::blocking::MAX_LINE_PX, "description": "Width of block edges, pixels"},
            "corner_px": {"type": "number", "minimum": murmel_engine::blocking::MIN_CORNER_PX, "maximum": murmel_engine::blocking::MAX_CORNER_PX, "description": "Size of corner marks, pixels"},
            "inset": {"type": "number", "minimum": 0, "description": "How far inside the wall a corner clicked on it lands (BE-38), in the model's units; it is free there. 0: on the wall, tied to what it snapped to"}
        }),
        &[],
    )
}

pub(crate) fn block_look(input: Value, s: &mut Session) -> Run {
    let i: LookInput = parse(input)?;
    let b = need_blocking_mut(s)?;
    let mut l: Look = b.look;
    if let Some(h) = i.hidden {
        l.hidden = h;
    }
    if let Some(x) = i.dim {
        l.dim = x;
    }
    if let Some(x) = i.fade {
        l.fade = x;
    }
    if let Some(x) = i.halos {
        l.halos = x;
    }
    if let Some(x) = i.rock {
        l.rock = x;
    }
    if let Some(x) = i.wall_opacity {
        l.wall_opacity = x;
    }
    if let Some(x) = i.line_px {
        l.line_px = x;
    }
    if let Some(x) = i.corner_px {
        l.corner_px = x;
    }
    if let Some(x) = i.inset {
        l.inset = x;
    }
    l.check().map_err(|e| Diagnostic::new("TOOL002", e))?;
    let wall = l.wall_opacity != b.look.wall_opacity;
    b.look = l;
    b.touch();
    if wall {
        s.blocking_wall_look();
    }
    Ok(blocking_json(s))
}

// ---- stage M2 "Corners": the edits and the editor's history ----------------

/// A point of the view (-1..1 each way, y up), checked.
fn ndc_of(v: [f64; 2]) -> Result<[f64; 2], Diagnostic> {
    finite(v[0], "ndc")?;
    finite(v[1], "ndc")?;
    Ok(v)
}

fn point_of(v: [f64; 3], name: &str) -> Result<[f64; 3], Diagnostic> {
    for x in v {
        finite(x, name)?;
    }
    Ok(v)
}

/// The answer of an edit: the blocking as it stands, with the history.
fn edited(s: &Session, extra: Value) -> Run {
    let mut out = blocking_json(s);
    if let (Some(o), Value::Object(e)) = (out.as_object_mut(), extra) {
        o.extend(e);
    }
    Ok(out)
}

pub(crate) fn new_schema() -> Value {
    object(
        json!({"path": {"type": "string", "description": "Where the new blocking is written (.json), at once and with every Save"}}),
        &["path"],
    )
}

/// A new, empty blocking on the open mesh, written to its file at once.
pub(crate) fn block_new(input: Value, s: &mut Session) -> Run {
    let i: PathInput = parse(input)?;
    s.new_blocking(&i.path).map_err(mesh_err)?;
    let mut out = blocking_json(s);
    out["files"] = json!([i.path]);
    Ok(out)
}

const NDC_DESC: &str = "The point in the view, -1..1 each way, y up: where a click lands (the front corner within 8 pixels, else the work plane, else the wall under it, snapped by snap)";

const SNAP_DESC: &str = "What a click snaps to: all (a corner, else on the wall a corner of sharp lines, a triangle corner or a sharp line within 8 pixels, else the wall; the new corner is tied to it), wall (Ctrl: the wall only, tied to it), none (Alt: a free corner where the pointer meets the wall). With an inset set (block.look), a click on the wall lands that far inside it, free";

fn snap_schema() -> Value {
    json!({"type": "string", "enum": ["all", "wall", "none"], "default": "all", "description": SNAP_DESC})
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AddInput {
    #[serde(default)]
    point: Option<[f64; 3]>,
    #[serde(default)]
    ndc: Option<[f64; 2]>,
    #[serde(default)]
    snap: SnapMode,
    #[serde(default)]
    add: bool,
}

pub(crate) fn add_vertex_schema() -> Value {
    object(
        json!({
            "point": {"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3, "description": "The new corner's coordinates (typed)"},
            "ndc": {"type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2, "description": NDC_DESC},
            "snap": snap_schema(),
            "add": {"type": "boolean", "description": "Add the corner to the selection (Shift + click); else it replaces the selection"}
        }),
        &[],
    )
}

/// Place a corner: at the typed point (free), or where a click at `ndc`
/// lands, tied to what it snapped to on the wall. A click on a corner
/// picks it and places none.
pub(crate) fn block_add_vertex(input: Value, s: &mut Session) -> Run {
    let i: AddInput = parse(input)?;
    let target = match (i.point, i.ndc) {
        (Some(p), None) => Placed::Typed(point_of(p, "point")?),
        (None, Some(n)) => {
            let n = ndc_of(n)?;
            need_blocking(s)?;
            match s.block_target(n, None, i.snap) {
                Some(t) => Placed::Landed(t),
                None => {
                    return Err(Diagnostic::new(
                        "BLOCKING009",
                        "nothing to place a corner on there: point at the wall, a corner or the work plane, or type the point",
                    ));
                }
            }
        }
        _ => {
            return Err(Diagnostic::new(
                "TOOL002",
                "give point (typed) or ndc (a click), one of them",
            ));
        }
    };
    let b = need_blocking_mut(s)?;
    let (at, tie, landed) = match target {
        Placed::Typed(p) => (p, None, json!({"kind": "typed", "at": p})),
        Placed::Landed(t) => {
            if let Some(v) = t.corner() {
                b.select(Some(Pick::Corner(v)), i.add);
                return edited(s, json!({"added": null, "target": t}));
            }
            (t.at(), t.tie().cloned(), json!(t))
        }
    };
    let n = b.add_corner(at, tie).map_err(mesh_err)?;
    b.select(Some(Pick::Corner(n)), i.add);
    edited(s, json!({"added": n, "target": landed}))
}

/// What a corner is placed by.
enum Placed {
    Typed([f64; 3]),
    Landed(murmel_engine::blocking::Target),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MoveInput {
    vertex: usize,
    #[serde(default)]
    to: Option<[f64; 3]>,
    #[serde(default)]
    by: Option<[f64; 3]>,
    #[serde(default)]
    ndc: Option<[f64; 2]>,
    #[serde(default)]
    lift: bool,
}

pub(crate) fn move_vertex_schema() -> Value {
    object(
        json!({
            "vertex": {"type": "integer", "minimum": 0, "description": "The corner, numbered as in the file from 0"},
            "to": {"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3, "description": "Its new coordinates (typed)"},
            "by": {"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3, "description": "A move by this vector"},
            "ndc": {"type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2, "description": "A drag to this point of the view (-1..1, y up): a tied corner slides on what it is tied to (the wall under the pointer, along its line, to the nearest fixed point of its kind); a free one moves in the work plane when it lies on it, else in the plane through it across the view"},
            "lift": {"type": "boolean", "description": "Alt: lift the corner off what it is tied to; it moves as a free corner and is freed in the same step"}
        }),
        &["vertex"],
    )
}

/// Move a corner: to typed coordinates, by a vector, or dragged to a
/// point of the view; a tied corner keeps its tie (the tie check warns
/// when it is off it) unless lifted. Inside a gesture (journal.group) the
/// moves are one step.
pub(crate) fn block_move_vertex(input: Value, s: &mut Session) -> Run {
    let i: MoveInput = parse(input)?;
    let (to, by) = match (i.to, i.by, i.ndc) {
        (Some(t), None, None) => (Some(point_of(t, "to")?), None),
        (None, Some(b), None) => (None, Some(point_of(b, "by")?)),
        (None, None, Some(n)) => {
            let n = ndc_of(n)?;
            let b = need_blocking(s)?;
            if i.vertex >= b.file.vertices.len() {
                return Err(no_corner(i.vertex, b));
            }
            let p = s.block_drag_point(i.vertex, n, i.lift).ok_or_else(|| {
                Diagnostic::new(
                    "BLOCKING009",
                    "the corner cannot be moved to that point: the view looks along its plane",
                )
            })?;
            (Some(p), None)
        }
        _ => {
            return Err(Diagnostic::new("TOOL002", "give one of to, by or ndc"));
        }
    };
    let b = need_blocking_mut(s)?;
    b.move_corner(i.vertex, to, by, i.lift).map_err(mesh_err)?;
    let at = b.file.vertices.get(i.vertex).copied();
    let tie = b.file.ties.get(&i.vertex).cloned();
    edited(s, json!({"moved": i.vertex, "at": at, "tie": tie}))
}

fn no_corner(v: usize, b: &murmel_engine::blocking::Blocking) -> Diagnostic {
    Diagnostic::new(
        "BLOCKING004",
        format!(
            "corner:{v} is no corner of the blocking (it has {})",
            b.file.vertices.len()
        ),
    )
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RemoveInput {
    #[serde(default)]
    vertices: Option<Vec<usize>>,
}

pub(crate) fn remove_vertex_schema() -> Value {
    object(
        json!({"vertices": {"type": "array", "items": {"type": "integer", "minimum": 0}, "description": "The corners to remove; left out: the selected corners. A corner a block, an edge or a face uses is refused (BLOCKING007); higher numbers move down"}}),
        &[],
    )
}

/// Remove corners nothing uses, as one step.
pub(crate) fn block_remove_vertex(input: Value, s: &mut Session) -> Run {
    let i: RemoveInput = parse(input)?;
    let b = need_blocking_mut(s)?;
    let mut vs: Vec<usize> = i.vertices.unwrap_or_else(|| {
        b.selection
            .iter()
            .filter_map(|p| match p {
                Pick::Corner(v) => Some(*v),
                _ => None,
            })
            .collect()
    });
    if vs.is_empty() {
        return Err(Diagnostic::new(
            "TOOL002",
            "no corner to remove: select corners or give vertices",
        ));
    }
    vs = b.remove_corners(&vs).map_err(mesh_err)?;
    edited(s, json!({"removed": vs}))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WeldInput {
    pairs: Vec<[usize; 2]>,
}

pub(crate) fn weld_vertices_schema() -> Value {
    object(
        json!({"pairs": {"type": "array", "minItems": 1, "items": {"type": "array", "items": {"type": "integer", "minimum": 0}, "minItems": 2, "maxItems": 2}, "description": "Pairs [corner, onto]: the first corner is put onto the second, which takes its place in every block, edge and face; the first goes and higher numbers move down. Faces brought together become shared (BE-26). Refused when a weld would put two corners of one block on one point"}}),
        &["pairs"],
    )
}

/// Weld corners (a corner dropped on another, the Connect tool's face
/// weld later), as one edit of the shared crate.
pub(crate) fn block_weld_vertices(input: Value, s: &mut Session) -> Run {
    let i: WeldInput = parse(input)?;
    let b = need_blocking_mut(s)?;
    let kept = b.weld_corners(&i.pairs).map_err(mesh_err)?;
    edited(s, json!({"kept": kept}))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TieInput {
    vertex: usize,
    #[serde(default)]
    tie: Option<murmel_engine::blocking::Tie>,
}

pub(crate) fn set_tie_schema() -> Value {
    let surface = json!({"type": "string", "description": "A surface of the file (its name)"});
    object(
        json!({
            "vertex": {"type": "integer", "minimum": 0, "description": "The corner, numbered as in the file from 0"},
            "tie": {"oneOf": [
                object(json!({"on": {"const": "fixed"}, "surface": surface, "at": {"type": "string", "enum": ["line_corner", "triangle_corner"], "description": "line_corner: where kept lines end or meet; triangle_corner: a corner of the STL's triangles"}}), &["on", "surface", "at"]),
                object(json!({"on": {"const": "line"}, "surface": surface, "line": {"type": "integer", "minimum": 0, "description": "The line, numbered as block.check lists the surface's edges"}}), &["on", "surface", "line"]),
                object(json!({"on": {"const": "wall"}, "surface": surface}), &["on", "surface"]),
            ], "description": "What the corner is tied to (file format 1.1); left out: free"}
        }),
        &["vertex"],
    )
}

/// Tie a corner to a point, a line or the wall of a surface, or free it
/// (BE-31); its mark takes the tie's shape.
pub(crate) fn block_set_tie(input: Value, s: &mut Session) -> Run {
    let i: TieInput = parse(input)?;
    let b = need_blocking_mut(s)?;
    b.set_tie(i.vertex, i.tie).map_err(mesh_err)?;
    edited(s, json!({"tied": i.vertex}))
}

pub(crate) fn block_undo(_: Value, s: &mut Session) -> Run {
    let t = need_blocking_mut(s)?.undo().map_err(mesh_err)?;
    edited(s, json!({"undone": t}))
}

pub(crate) fn block_redo(_: Value, s: &mut Session) -> Run {
    let t = need_blocking_mut(s)?.redo().map_err(mesh_err)?;
    edited(s, json!({"redone": t}))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ToolInput {
    tool: Tool,
}

pub(crate) fn tool_schema() -> Value {
    object(
        json!({"tool": {"type": "string", "enum": Tool::ALL.map(|t| t.key()), "description": "select: a click picks; corners: a click places a corner where it lands (or picks the corner there); move: a drag moves a corner, dropped on another corner it is welded"}}),
        &["tool"],
    )
}

pub(crate) fn block_tool(input: Value, s: &mut Session) -> Run {
    let i: ToolInput = parse(input)?;
    let b = need_blocking_mut(s)?;
    b.tool = i.tool;
    b.hover = None;
    b.touch();
    Ok(blocking_json(s))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HoverInput {
    #[serde(default)]
    ndc: Option<[f64; 2]>,
    #[serde(default)]
    except: Option<usize>,
    #[serde(default)]
    snap: SnapMode,
}

pub(crate) fn hover_schema() -> Value {
    object(
        json!({
            "ndc": {"type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2, "description": "The pointer, -1..1 each way, y up; left out: the pointer left the view"},
            "except": {"type": "integer", "minimum": 0, "description": "A corner left out (the one being dragged)"},
            "snap": snap_schema()
        }),
        &[],
    )
}

/// What the pointer is over: the target a click would land on (the
/// snap marker names it), the corner there drawn larger.
pub(crate) fn block_hover(input: Value, s: &mut Session) -> Run {
    let i: HoverInput = parse(input)?;
    need_blocking(s)?;
    let target = match i.ndc {
        Some(n) => s.block_target(ndc_of(n)?, i.except, i.snap),
        None => None,
    };
    let b = need_blocking_mut(s)?;
    if b.hover.as_ref().and_then(Target::corner) != target.as_ref().and_then(Target::corner) {
        b.touch();
    }
    let out = json!({"target": target, "snap": target.as_ref().map(Target::key)});
    b.hover = target;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use murmel_engine::{Session, Tokens};
    use serde_json::json;

    use crate::call;

    fn session() -> Session {
        let mut s = Session::new(Tokens::builtin().expect("tokens"));
        s.config_dir = None;
        s
    }

    /// The made-up tee of the prototype rounds (5 blocks, its STL wall),
    /// copied into a folder of its own so saving does not touch the
    /// fixture.
    fn tee(name: &str) -> PathBuf {
        let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-fixtures/blocking/tee");
        let dir = std::env::temp_dir().join(format!("murmel-block-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("folder");
        for f in ["topo.json", "tee.stl"] {
            std::fs::copy(from.join(f), dir.join(f)).expect("copy");
        }
        dir.join("topo.json")
    }

    /// Invariant: block.open reads a topology with its STL wall (opened
    /// as the model, see-through as card 13 has it), block.check passes
    /// with KoflCraft's own answer beside the list, block.select takes
    /// ids and refuses others, block.filter and block.look change only
    /// what they name, bad looks are refused, block.save writes a file
    /// that opens again, block.close forgets it; none is an undo step.
    /// Breaks when a tool skips the wall, the check is not KoflCraft's,
    /// a selection id is parsed wrongly or a save loses the topology.
    /// The engine's tests check the same pieces without the registry.
    #[test]
    fn the_block_tools_open_check_select_and_save() {
        let path = tee("tools");
        let mut s = session();
        let e = call("block.open", json!({"path": path}), &mut s);
        assert!(e.ok(), "{:?}", e.diagnostics);
        assert_eq!(e.result["blocks"], 5);
        assert!(
            e.result["wall"]
                .as_str()
                .is_some_and(|w| w.ends_with("tee.stl"))
        );
        assert!(s.mesh.is_some(), "the wall opens as the model");
        assert_eq!(
            s.display.geometry.look,
            murmel_engine::extract::MeshLook::SeeThrough
        );
        let steps = s.journal.undo.len();
        let e = call("block.check", json!({}), &mut s);
        assert!(e.ok(), "{:?}", e.diagnostics);
        assert_eq!(e.result["passed"], true);
        assert!(
            e.result["koflcraft"]["cells"]
                .as_u64()
                .is_some_and(|c| c > 0),
            "{}",
            e.result["koflcraft"]
        );
        let e = call(
            "block.select",
            json!({"items": ["block:1", "corner:0", "edge:0-1"]}),
            &mut s,
        );
        assert!(e.ok(), "{:?}", e.diagnostics);
        assert_eq!(e.result["selection"].as_array().map(Vec::len), Some(3));
        let e = call("block.select", json!({"items": ["block:99"]}), &mut s);
        assert_eq!(e.diagnostics[0].code, "BLOCKING004");
        let e = call("block.select", json!({"clear": true}), &mut s);
        assert_eq!(e.result["selection"].as_array().map(Vec::len), Some(0));
        assert!(call("block.filter", json!({"filter": "edges"}), &mut s).ok());
        let e = call(
            "block.look",
            json!({"hidden": "off", "line_px": 3.0}),
            &mut s,
        );
        assert!(e.ok(), "{:?}", e.diagnostics);
        assert_eq!(e.result["look"]["hidden"], "off");
        assert_eq!(e.result["look"]["line_px"], 3.0);
        assert_eq!(e.result["look"]["halos"], true, "the rest stays");
        let e = call("block.look", json!({"dim": 2.0}), &mut s);
        assert_eq!(e.diagnostics[0].code, "TOOL002");
        assert_eq!(s.journal.undo.len(), steps, "no undo steps");
        let out = path.with_file_name("saved.json");
        let e = call("block.save", json!({"path": out}), &mut s);
        assert!(e.ok(), "{:?}", e.diagnostics);
        let e = call("block.open", json!({"path": out}), &mut s);
        assert!(e.ok(), "{:?}", e.diagnostics);
        assert_eq!(e.result["blocks"], 5);
        assert!(call("block.close", json!({}), &mut s).ok());
        assert!(s.blocking.is_none());
        assert_eq!(
            call("block.info", json!({}), &mut s).diagnostics[0].code,
            "BLOCKING002"
        );
    }

    /// Invariant: a click in the middle of the tee seen from the front
    /// picks an item of the blocking, and a click far outside it clears
    /// the selection (Shift keeps it). Breaks when block.pick reads the
    /// wrong frame or camera; the engine's test checks which item wins.
    #[test]
    fn a_click_picks_and_empty_space_clears() {
        let mut s = session();
        assert!(call("block.open", json!({"path": tee("pick")}), &mut s).ok());
        s.viewport = [800.0, 600.0];
        assert!(call("view.standard", json!({"view": "front"}), &mut s).ok());
        assert!(call("view.fit", json!({}), &mut s).ok());
        let e = call("block.pick", json!({"ndc": [0.0, 0.0]}), &mut s);
        assert!(e.ok(), "{:?}", e.diagnostics);
        assert!(e.result["picked"].is_string(), "{}", e.result);
        let e = call(
            "block.pick",
            json!({"ndc": [0.99, 0.99], "add": true}),
            &mut s,
        );
        assert_eq!(
            e.result["selection"].as_array().map(Vec::len),
            Some(1),
            "Shift keeps"
        );
        let e = call("block.pick", json!({"ndc": [0.99, 0.99]}), &mut s);
        assert_eq!(e.result["selection"].as_array().map(Vec::len), Some(0));
    }

    /// Invariant: every block command runs with a blocking open, and a
    /// session file keeps the blocking with its look and filter (1.32),
    /// and loading it opens the topology again. Breaks when a command's
    /// input does not fit its tool, or the session forgets the blocking.
    #[test]
    fn block_commands_run_and_sessions_keep_the_blocking() {
        let path = tee("session");
        let mut s = session();
        assert!(call("block.open", json!({"path": path}), &mut s).ok());
        // Clear needs something selected.
        assert!(call("block.select", json!({"items": ["block:0"]}), &mut s).ok());
        // The corner commands need corners selected or a step to take
        // back: corner_commands_follow_the_selection runs them.
        let needs = [
            "block.remove_vertex",
            "block.weld_vertices",
            "block.set_tie:free",
            "block.undo",
            "block.redo",
        ];
        for c in crate::commands::commands() {
            if !c.id.starts_with("block.")
                || c.id == "block.close"
                || needs.contains(&c.id.as_str())
            {
                continue;
            }
            let (tool, input) = c
                .input(&s)
                .unwrap_or_else(|| panic!("{} has no input", c.id));
            let e = call(tool, input, &mut s);
            assert!(e.ok(), "{}: {:?}", c.id, e.diagnostics);
        }
        assert!(call("block.filter", json!({"filter": "faces"}), &mut s).ok());
        assert!(call("block.look", json!({"fade": 0.2}), &mut s).ok());
        let file = path.with_file_name("s.murmel");
        assert!(call("session.save", json!({"path": file}), &mut s).ok());
        let mut t = session();
        let e = call("session.load", json!({"path": file}), &mut t);
        assert!(e.ok(), "{:?}", e.diagnostics);
        let b = t.blocking.as_ref().expect("the blocking comes back");
        assert_eq!(b.filter, murmel_engine::blocking::Filter::Faces);
        assert!((b.look.fade - 0.2).abs() < 1e-6);
        assert_eq!(e.result["blocking"]["blocks"], 5);
    }

    /// Invariant: the look can be kept as your default (kind blocking)
    /// and the next blocking opens with it. Breaks when the kind does
    /// not read the open blocking's look or open ignores the defaults.
    #[test]
    fn the_look_can_be_your_default() {
        let dir =
            std::env::temp_dir().join(format!("murmel-block-defaults-{}", std::process::id()));
        let mut s = session();
        s.config_dir = Some(dir);
        assert!(call("block.open", json!({"path": tee("defaults")}), &mut s).ok());
        assert!(call("block.look", json!({"halos": false}), &mut s).ok());
        let e = call(
            "settings.set_default",
            json!({"kind": "blocking", "keys": ["halos"]}),
            &mut s,
        );
        assert!(e.ok(), "{:?}", e.diagnostics);
        assert!(call("block.close", json!({}), &mut s).ok());
        assert!(call("block.open", json!({"path": tee("defaults2")}), &mut s).ok());
        assert!(!s.blocking.as_ref().expect("open").look.halos);
    }

    /// Invariant (contract with KoflCraft, the plan's M1 row): a
    /// blocking saved by block.save is gridded by `kofl mesh` of the
    /// pinned KoflCraft commit, and its report shows no tangled cells,
    /// settled smoothing and a smallest scaled Jacobian above 0.2. Breaks
    /// when MurmelCraft writes a topology KoflCraft reads differently or
    /// refuses. Needs the kofl program, so it runs in the check script
    /// (tools/checks/blocking_m1.sh), not in CI.
    #[test]
    #[ignore = "contract: needs kofl of the pinned KoflCraft commit; KOFL=/path/to/kofl cargo test -p murmel-tools kofl_grids -- --ignored"]
    fn kofl_grids_a_saved_blocking() {
        let kofl = std::env::var_os("KOFL").expect("KOFL names the kofl program");
        let path = tee("kofl");
        let mut s = session();
        assert!(call("block.open", json!({"path": path}), &mut s).ok());
        assert!(call("block.select", json!({"items": ["block:0"]}), &mut s).ok());
        let saved = path.with_file_name("saved.json");
        assert!(call("block.save", json!({"path": saved}), &mut s).ok());
        let out = path.with_file_name("mesh");
        let run = std::process::Command::new(kofl)
            .arg("mesh")
            .arg(&saved)
            .arg(&out)
            .output()
            .expect("kofl runs");
        assert!(
            run.status.success(),
            "kofl mesh: {}",
            String::from_utf8_lossy(&run.stderr)
        );
        let text = std::fs::read_to_string(out.join("report.json")).expect("report.json");
        let r: serde_json::Value = serde_json::from_str(&text).expect("report");
        let least = r["min_scaled_jacobian"]
            .as_f64()
            .expect("min_scaled_jacobian");
        assert!(least > 0.2, "min scaled Jacobian {least}");
        assert_eq!(r["summary"]["tangled_cells"].as_u64(), Some(0), "{text}");
        assert_eq!(r["smoothing"]["converged"].as_bool(), Some(true), "{text}");
    }

    /// Invariant (contract with KoflCraft, the plan's M2 row): a blocking
    /// whose corners the editor tied (to the lines and the wall they lie
    /// on, as a click snaps them) is saved as 1.1, and kofl of the pinned
    /// KoflCraft commit checks it with every tie on its target and grids
    /// it as before (the grid reads no tie). Breaks when MurmelCraft
    /// writes ties KoflCraft reads differently, numbers lines otherwise
    /// than KoflCraft's check, or a 1.1 file is refused. Needs the kofl
    /// program, so it runs in the check script (tools/checks/blocking-m2.sh),
    /// not in CI.
    #[test]
    #[ignore = "contract: needs kofl of the pinned KoflCraft commit; KOFL=/path/to/kofl cargo test -p murmel-tools kofl_reads -- --ignored"]
    fn kofl_reads_the_editors_ties() {
        let kofl = std::env::var_os("KOFL").expect("KOFL names the kofl program");
        let path = tee("kofl-ties");
        let mut s = session();
        assert!(call("block.open", json!({"path": path}), &mut s).ok());
        let b = s.blocking.as_ref().expect("open");
        let wall = b.walls.get("wall").expect("the wall is read");
        let mut ties = Vec::new();
        for (v, p) in b.file.vertices.iter().enumerate() {
            let q = mesh_blocking_vec(*p);
            let tie = match wall.line_at(q) {
                Some(line) => json!({"on": "line", "surface": "wall", "line": line}),
                None if wall
                    .closest(q)
                    .is_some_and(|c| c.distance <= wall.tolerance()) =>
                {
                    json!({"on": "wall", "surface": "wall"})
                }
                None => continue,
            };
            ties.push((v, tie));
        }
        assert!(ties.len() > 4, "the tee's corners lie on its lines");
        for (v, tie) in &ties {
            let e = call("block.set_tie", json!({"vertex": v, "tie": tie}), &mut s);
            assert!(e.ok(), "{:?}", e.diagnostics);
        }
        let b = s.blocking.as_ref().expect("open");
        assert!(
            b.check.ties.iter().all(|i| i.kind != "tie"),
            "{:?}",
            b.check.ties
        );
        let saved = path.with_file_name("tied.json");
        assert!(call("block.save", json!({"path": saved}), &mut s).ok());
        let input = path.with_file_name("check-input.json");
        std::fs::write(&input, json!({"topology": saved}).to_string()).expect("input");
        let run = std::process::Command::new(&kofl)
            .args(["call", "block.check", "--input"])
            .arg(&input)
            .output()
            .expect("kofl runs");
        let text = String::from_utf8_lossy(&run.stdout);
        assert!(
            run.status.success(),
            "kofl block.check: {text} {}",
            String::from_utf8_lossy(&run.stderr)
        );
        let r: serde_json::Value = serde_json::from_str(&text).expect("json");
        let found = find_key(&r, "ties").unwrap_or_else(|| panic!("no ties in {text}"));
        assert_eq!(
            found["checked"].as_u64(),
            Some(ties.len() as u64),
            "{found}"
        );
        assert_eq!(found["off"].as_u64(), Some(0), "{found}");
        let out = path.with_file_name("mesh");
        let run = std::process::Command::new(&kofl)
            .arg("mesh")
            .arg(&saved)
            .arg(&out)
            .output()
            .expect("kofl runs");
        assert!(
            run.status.success(),
            "kofl mesh: {}",
            String::from_utf8_lossy(&run.stderr)
        );
        let text = std::fs::read_to_string(out.join("report.json")).expect("report.json");
        let r: serde_json::Value = serde_json::from_str(&text).expect("report");
        assert_eq!(r["summary"]["tangled_cells"].as_u64(), Some(0), "{text}");
    }

    fn mesh_blocking_vec(p: [f64; 3]) -> murmel_engine::blocking::WallVec {
        murmel_engine::blocking::WallVec::new(p[0], p[1], p[2])
    }

    /// The first value under `key` anywhere in `v`.
    fn find_key<'a>(v: &'a serde_json::Value, key: &str) -> Option<&'a serde_json::Value> {
        match v {
            serde_json::Value::Object(m) => m
                .get(key)
                .or_else(|| m.values().find_map(|x| find_key(x, key))),
            serde_json::Value::Array(a) => a.iter().find_map(|x| find_key(x, key)),
            _ => None,
        }
    }

    /// A session with the tee's STL wall open (no blocking), seen from
    /// the iso corner in 800 x 600 pixels, and the path for a new
    /// blocking beside the wall.
    fn wall_session(name: &str) -> (Session, PathBuf) {
        let topo = tee(name);
        let mut s = session();
        s.viewport = [800.0, 600.0];
        let e = call(
            "mesh.open",
            json!({"path": topo.with_file_name("tee.stl")}),
            &mut s,
        );
        assert!(e.ok(), "{:?}", e.diagnostics);
        s.camera.set_standard(murmel_engine::StandardView::ISO);
        s.fit();
        (s, topo.with_file_name("new.json"))
    }

    /// The first point of a grid over the view where a click snapped by
    /// `snap` lands on the wall.
    fn on_wall(s: &mut Session, snap: &str) -> [f64; 2] {
        for i in -8..=8 {
            for j in -8..=8 {
                let n = [f64::from(i) / 10.0, f64::from(j) / 10.0];
                let e = call("block.hover", json!({"ndc": n, "snap": snap}), s);
                if e.result["target"]["kind"] == "wall" {
                    return n;
                }
            }
        }
        panic!("no wall in view")
    }

    /// Invariant (BE-20, BE-30, BE-31, BE-62): block.new refuses without
    /// a mesh and starts an empty blocking on the open STL (surface
    /// `wall`, written at once as 1.0); a typed point and an Alt click
    /// (snap none) place free corners, a weld of the two keeps the wall
    /// the crate would drop with its last use, a plain click places a
    /// corner tied to what it snapped to; the save is 1.1 and opens again
    /// with the wall read and no tie off its target. Breaks when a new
    /// blocking forgets its wall (nothing to snap to once reopened), a
    /// snapped corner is left free, or a weld loses the surface. The
    /// engine's tests check the snap order; this one the tools.
    #[test]
    fn a_new_blocking_is_built_on_the_open_wall() {
        let mut s = session();
        let e = call("block.new", json!({"path": "/tmp/none.json"}), &mut s);
        assert_eq!(e.diagnostics[0].code, "BLOCKING006");
        let (mut s, path) = wall_session("new");
        let e = call("block.new", json!({"path": path}), &mut s);
        assert!(e.ok(), "{:?}", e.diagnostics);
        let text = std::fs::read_to_string(&path).expect("written at once");
        assert!(text.contains("\"format_version\": \"1.0\""), "{text}");
        assert!(text.contains("\"file\": \"tee.stl\""), "{text}");
        let n = on_wall(&mut s, "none");
        let e = call(
            "block.add_vertex",
            json!({"ndc": n, "snap": "none"}),
            &mut s,
        );
        assert_eq!(e.result["added"], 0, "{:?}", e.diagnostics);
        assert!(e.result["target"]["tie"].is_null(), "Alt: free");
        let e = call(
            "block.add_vertex",
            json!({"point": [9.0, 9.0, 9.0]}),
            &mut s,
        );
        assert_eq!(e.result["added"], 1);
        let e = call("block.weld_vertices", json!({"pairs": [[1, 0]]}), &mut s);
        assert_eq!(e.result["kept"], json!([0]), "{:?}", e.diagnostics);
        let wall_kept = |s: &Session| {
            s.blocking
                .as_ref()
                .is_some_and(|b| b.file.surfaces.iter().any(|w| w.name == "wall"))
        };
        assert!(wall_kept(&s), "the weld keeps the wall");
        let n = on_wall(&mut s, "all");
        let e = call("block.add_vertex", json!({"ndc": n}), &mut s);
        assert_eq!(e.result["added"], 1, "{:?}", e.diagnostics);
        let on = e.result["target"]["tie"]["on"].as_str().unwrap_or("");
        assert!(
            ["fixed", "line", "wall"].contains(&on),
            "tied: {}",
            e.result
        );
        let e = call("block.info", json!({}), &mut s);
        assert!(
            e.result["corner_list"][1]["tie"].is_object(),
            "{}",
            e.result
        );
        assert!(call("block.save", json!({}), &mut s).ok());
        let text = std::fs::read_to_string(&path).expect("saved");
        assert!(text.contains("\"format_version\": \"1.1\""), "{text}");
        assert!(call("block.close", json!({}), &mut s).ok());
        assert!(call("block.open", json!({"path": path}), &mut s).ok());
        let b = s.blocking.as_ref().expect("opens again");
        assert_eq!(b.walls.len(), 1, "the wall is read");
        assert_eq!(b.file.ties.len(), 1);
        assert!(
            b.check.ties.iter().all(|i| i.kind != "tie"),
            "{:?}",
            b.check.ties
        );
    }

    /// Invariant (BE-07, BE-31, BE-38): the corner commands follow the
    /// selection (Delete removes the selected corners, the weld needs two,
    /// Untie one tied corner), undo and redo walk the editor's history
    /// while the view's journal stays as it was; a drag of a corner tied
    /// to the wall slides on it, with lift it is freed in the same step;
    /// the inset puts a clicked corner inside the wall, free. Breaks when
    /// a command runs without its selection, an edit lands in the view's
    /// journal, or a drag pulls a tied corner off its wall.
    #[test]
    fn corner_commands_follow_the_selection() {
        let (mut s, path) = wall_session("commands");
        assert!(call("block.new", json!({"path": path}), &mut s).ok());
        let journal = s.journal.undo.len();
        let input = |s: &Session, id: &str| {
            crate::commands::commands()
                .into_iter()
                .find(|c| c.id == id)
                .and_then(|c| c.input(s))
        };
        for id in [
            "block.remove_vertex",
            "block.weld_vertices",
            "block.set_tie:free",
            "block.undo",
            "block.redo",
        ] {
            assert!(input(&s, id).is_none(), "{id} without its selection");
        }
        let n = on_wall(&mut s, "wall");
        let e = call(
            "block.add_vertex",
            json!({"ndc": n, "snap": "wall"}),
            &mut s,
        );
        assert_eq!(
            e.result["target"]["tie"]["on"], "wall",
            "Ctrl: the wall only"
        );
        let at0 = s.blocking.as_ref().expect("b").file.vertices[0];
        // a drag slides it on the wall; the gesture is one step
        assert!(call("journal.group", json!({"open": true}), &mut s).ok());
        for d in [0.02, 0.04, 0.06] {
            let e = call(
                "block.move_vertex",
                json!({"vertex": 0, "ndc": [n[0] + d, n[1] + d]}),
                &mut s,
            );
            assert!(e.ok(), "{:?}", e.diagnostics);
            assert_eq!(e.result["tie"]["on"], "wall");
        }
        assert!(call("journal.group", json!({"open": false}), &mut s).ok());
        let b = s.blocking.as_ref().expect("b");
        assert_ne!(b.file.vertices[0], at0, "it moved");
        assert!(b.check.ties.iter().all(|i| i.kind != "tie"), "on its wall");
        assert_eq!(
            b.history.undo_steps(),
            vec!["block.add_vertex", "block.move_vertex"]
        );
        // Untie needs it selected
        assert!(call("block.select", json!({"items": ["corner:0"]}), &mut s).ok());
        let (tool, i) = input(&s, "block.set_tie:free").expect("one tied corner");
        assert!(call(tool, i, &mut s).ok());
        assert!(s.blocking.as_ref().expect("b").file.ties.is_empty());
        let (tool, i) = input(&s, "block.undo").expect("a step");
        assert_eq!(call(tool, i, &mut s).result["undone"], "block.set_tie");
        let (tool, i) = input(&s, "block.redo").expect("a step undone");
        assert_eq!(call(tool, i, &mut s).result["redone"], "block.set_tie");
        assert!(call("block.undo", json!({}), &mut s).ok());
        // lift: the drag frees it in the same step
        let e = call(
            "block.move_vertex",
            json!({"vertex": 0, "ndc": [n[0], n[1] + 0.05], "lift": true}),
            &mut s,
        );
        assert!(e.result["tie"].is_null(), "{}", e.result);
        // the inset: inside the wall, free
        assert!(call("block.look", json!({"inset": 0.05}), &mut s).ok());
        let e = call("block.add_vertex", json!({"ndc": n}), &mut s);
        assert_eq!(e.result["target"]["kind"], "inside", "{}", e.result);
        assert!(
            e.result["target"]["by"]
                .as_f64()
                .is_some_and(|b| (b - 0.05).abs() < 1e-12)
        );
        assert!(
            call("block.look", json!({"inset": -1.0}), &mut s).diagnostics[0].code == "TOOL002"
        );
        // two corners selected: the weld; then Delete
        assert!(
            call(
                "block.select",
                json!({"items": ["corner:0", "corner:1"]}),
                &mut s
            )
            .ok()
        );
        let (tool, i) = input(&s, "block.weld_vertices").expect("two corners");
        assert_eq!(call(tool, i, &mut s).result["kept"], json!([0]));
        let (tool, i) = input(&s, "block.remove_vertex").expect("one corner");
        assert_eq!(call(tool, i, &mut s).result["removed"], json!([0]));
        assert!(s.blocking.as_ref().expect("b").file.vertices.is_empty());
        assert_eq!(
            s.journal.undo.len(),
            journal,
            "the view's journal is untouched"
        );
    }
}
