//! The tools of the Blocking editor, stage M1 "See"
//! ([`murmel_engine::blocking`]): open, save and close a block topology
//! of KoflCraft's block mesher, read its check, pick and select its
//! corners, edges, faces and blocks, and set its look. Ids as
//! KoflCraft's where the action is the same (`block.check`).

use std::path::PathBuf;

use murmel_engine::Session;
use murmel_engine::blocking::{
    Corner, Filter, Grow, Hidden, Look, MAX_CELLS, Pick, SnapMode, Target, Tool,
};
use murmel_engine::flat::{Change, FlatPick};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::tools::{finite, object, parse};
use crate::{Diagnostic, Run};

fn mesh_err(e: murmel_mesh::MeshError) -> Diagnostic {
    Diagnostic::new(e.code, e.message)
}

/// Why a tool of the 3D blocking has none to work on.
fn none_open(flat: bool) -> Diagnostic {
    if flat {
        Diagnostic::new(
            "BLOCKING010",
            "the open blocks are 2D: this tool works on a 3D blocking",
        )
    } else {
        Diagnostic::new("BLOCKING002", "no blocking is open (block.open)")
    }
}

fn need_blocking(s: &Session) -> Result<&murmel_engine::blocking::Blocking, Diagnostic> {
    let flat = s.flat.is_some();
    s.blocking.as_ref().ok_or_else(|| none_open(flat))
}

fn need_blocking_mut(
    s: &mut Session,
) -> Result<&mut murmel_engine::blocking::Blocking, Diagnostic> {
    let flat = s.flat.is_some();
    s.blocking.as_mut().ok_or_else(|| none_open(flat))
}

/// What the tools answer: the blocking as it stands.
pub(crate) fn blocking_json(s: &Session) -> Value {
    match (&s.flat, &s.blocking) {
        (Some(f), _) => f.json(),
        (None, Some(b)) => b.json(),
        (None, None) => Value::Null,
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PathInput {
    path: PathBuf,
}

pub(crate) fn open_schema() -> Value {
    object(
        json!({"path": {"type": "string", "description": "A block topology of KoflCraft's block mesher (koflcraft.block-topology 1.0, the topo.json that kofl mesh reads), or the 2D blocks of a section (koflcraft.section-blocks 2, the blocks.json that kofl mesh --plan writes, its settings.json beside it)"}}),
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
    if let Some(f) = &mut s.flat {
        let path = i.path.unwrap_or_else(|| f.path.clone());
        let files = f.save(&path).map_err(mesh_err)?;
        let mut out = f.json();
        out["files"] = json!(files);
        return Ok(out);
    }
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
    let was = match s.close_flat() {
        Some(f) => Some(f.path),
        None => s.blocking.take().map(|b| b.path),
    };
    Ok(json!({"closed": was}))
}

pub(crate) fn block_info(_: Value, s: &mut Session) -> Run {
    if let Some(f) = &s.flat {
        let mut out = f.json();
        out["block_list"] = (1..=f.blocks.len())
            .map(|n| f.item_json(FlatPick::Block(n)))
            .collect();
        out["corner_list"] = (1..=f.corners.len())
            .map(|n| f.item_json(FlatPick::Corner(n)))
            .collect();
        return Ok(out);
    }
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
            "items": {"type": "array", "items": {"type": "string"}, "description": "Ids: corner:<n>, edge:<a>-<b>, face:<a>-<b>-<c>-<d> (corners in any order) or block:<n>; numbers as in the file, from 0. Of 2D blocks: corner:<n> or block:<n>, numbers as in KoflCraft's picture, from 1"},
            "add": {"type": "boolean", "description": "Add to the selection (an item already in it is taken out); else the items replace it"},
            "clear": {"type": "boolean", "description": "Clear the selection first"}
        }),
        &[],
    )
}

pub(crate) fn block_select(input: Value, s: &mut Session) -> Run {
    let i: SelectInput = parse(input)?;
    if let Some(f) = &mut s.flat {
        let picks: Vec<FlatPick> = i
            .items
            .iter()
            .map(|id| {
                f.parse(id).ok_or_else(|| {
                    Diagnostic::new(
                        "BLOCKING004",
                        format!(
                            "{id} is no item of the 2D blocks ({} corners, {} blocks; ids corner:<n>, block:<n>, numbered from 1)",
                            f.corners.len(),
                            f.blocks.len()
                        ),
                    )
                })
            })
            .collect::<Result<_, _>>()?;
        if i.clear || !i.add {
            f.select(None, false);
        }
        for p in picks {
            f.select(Some(p), true);
        }
        return Ok(blocking_json(s));
    }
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
    if let Some(f) = &mut s.flat {
        let p = f.pick(&s.camera, i.ndc, s.viewport);
        if p.is_some() || !i.add {
            f.select(p, i.add);
        }
        let mut out = blocking_json(s);
        out["picked"] = json!(p.map(|p| p.id()));
        return Ok(out);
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
    #[serde(default)]
    cells: Option<usize>,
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
            "inset": {"type": "number", "minimum": 0, "description": "How far inside the wall a corner clicked on it lands (BE-38), in the model's units; it is free there. 0: on the wall, tied to what it snapped to"},
            "cells": {"type": "integer", "minimum": 1, "maximum": MAX_CELLS, "description": "The cells along each edge of a new block that no neighbouring block gives a count"}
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
    if let Some(x) = i.cells {
        l.cells = x;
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

// ---- 2D blocks: their changes ---------------------------------------------

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ChangeInput {
    changes: Vec<Change>,
}

pub(crate) fn change_schema() -> Value {
    let number = |what: &str| json!({"type": "integer", "minimum": 1, "description": what});
    let one = |key: &str, fields: Value, required: &[&str]| json!({"type": "object", "properties": {key: object(fields, required)}, "required": [key], "additionalProperties": false});
    let block = number("The number of the block");
    object(
        json!({"changes": {"type": "array", "minItems": 1, "description": "The changes, made together as one step; every number is that of the blocks before them. The same as KoflCraft's section.set_blocks takes", "items": {"oneOf": [
            one("cells", json!({"block": block, "cells": {"type": "array", "items": {"type": "integer", "minimum": 1}, "minItems": 2, "maxItems": 2, "description": "The cells from the block's first corner to its second, and from its second to its third; the numbers become even"}}), &["block", "cells"]),
            one("move", json!({"corner": number("The number of the corner"), "by": {"type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2, "description": "How far, in the section's x and y and the file's unit; a corner on a wall slides along it"}}), &["corner", "by"]),
            one("split", json!({"block": block, "line": {"type": "string", "enum": ["across", "along"], "description": "How the new line runs: across cuts the first count of the block's cells in two, along the second"}, "at": {"type": "number", "exclusiveMinimum": 0, "exclusiveMaximum": 1, "description": "Where, as a share of the length (0.5)"}, "row": {"type": "boolean", "description": "Through all blocks of the row"}}), &["block", "line"]),
            one("delete", json!({"block": block}), &["block"]),
        ]}}}),
        &["changes"],
    )
}

/// Change the open 2D blocks; the cells are made again at once.
pub(crate) fn block_change(input: Value, s: &mut Session) -> Run {
    let i: ChangeInput = parse(input)?;
    if i.changes.is_empty() {
        return Err(Diagnostic::new("TOOL002", "give one change at least"));
    }
    let Some(f) = &mut s.flat else {
        return Err(Diagnostic::new(
            "BLOCKING002",
            "no 2D blocks are open (block.open with a blocks.json)",
        ));
    };
    let done = f.change(&i.changes).map_err(mesh_err)?;
    let mut out = f.json();
    out["notes"] = json!(done.applied.notes);
    out["cells_changed"] = done
        .cells
        .iter()
        .map(|(block, from, to)| json!({"block": block, "from": from, "to": to}))
        .collect();
    out["moved"] = done
        .applied
        .moves
        .iter()
        .map(|m| json!({"corner": m.corner + 1, "from": m.from, "to": m.to}))
        .collect();
    out["split"] = done.applied.cut.iter().map(|b| b + 1).collect();
    out["deleted"] = done.applied.deleted.iter().map(|b| b + 1).collect();
    Ok(out)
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
    // A click of the Corners tool puts the corner in the ring of the
    // next block; the eighth builds it (stage M3).
    let ring = i.ndc.is_some() && b.tool == Tool::Corners;
    let (at, tie, landed) = match target {
        Placed::Typed(p) => (p, None, json!({"kind": "typed", "at": p})),
        Placed::Landed(t) => {
            if let Some(v) = t.corner() {
                b.select(Some(Pick::Corner(v)), i.add);
                let built = if ring { ring_grows(b, v)? } else { None };
                return edited(s, json!({"added": null, "target": t, "built": built}));
            }
            (t.at(), t.tie().cloned(), json!(t))
        }
    };
    let n = b.add_corner(at, tie).map_err(mesh_err)?;
    b.select(Some(Pick::Corner(n)), i.add);
    let built = if ring { ring_grows(b, n)? } else { None };
    edited(s, json!({"added": n, "target": landed, "built": built}))
}

/// Corner `v` joins the ring of the next block; at the eighth the block
/// is built (its own step), and what was built is answered.
fn ring_grows(
    b: &mut murmel_engine::blocking::Blocking,
    v: usize,
) -> Result<Option<Grow>, Diagnostic> {
    if b.ring_add(v).len() < 8 {
        return Ok(None);
    }
    let corners: [Corner; 8] = std::array::from_fn(|k| Corner::Old { corner: b.ring[k] });
    b.add_block(&corners).map(Some).map_err(mesh_err)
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
            ], "description": "What the corner is tied to (file format 1.3); left out: free"}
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
    if let Some(f) = &mut s.flat {
        f.undo().map_err(mesh_err)?;
        return Ok(f.json());
    }
    let t = need_blocking_mut(s)?.undo().map_err(mesh_err)?;
    edited(s, json!({"undone": t}))
}

pub(crate) fn block_redo(_: Value, s: &mut Session) -> Run {
    if let Some(f) = &mut s.flat {
        f.redo().map_err(mesh_err)?;
        return Ok(f.json());
    }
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
        json!({"tool": {"type": "string", "enum": Tool::ALL.map(|t| t.key()), "description": "select: a click picks; corners: a click places a corner where it lands (or picks the corner there) and puts it in the ring of the next block, built at the eighth, and a drag pulls a ring of four into a block; section: a click places the four corners of the duct's section under the pointer, a drag sweeps it into a block; extrude: a drag grows an outside face into a block (Shift its front, Alt straight); connect: a click picks an outside face, a click on a second face builds the block that connects them (a bridge, or a block in their corner), a second click on the same face fills the closed gap behind it, Shift + click welds the first face onto the second; split: a click cuts the chain of the edge under the pointer at the nearest cell border; move: a drag moves a corner, dropped on another corner it is welded"}}),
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
    #[serde(default)]
    front: bool,
}

pub(crate) fn hover_schema() -> Value {
    object(
        json!({
            "ndc": {"type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2, "description": "The pointer, -1..1 each way, y up; left out: the pointer left the view"},
            "except": {"type": "integer", "minimum": 0, "description": "A corner left out (the one being dragged)"},
            "snap": snap_schema(),
            "front": {"type": "boolean", "description": "Shift held: the Extrude tool's preview takes the whole front of the face, the Connect tool's shows the weld onto the face"}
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
    let preview = match i.ndc {
        Some(n) => s.block_preview(n, i.front),
        None => None,
    };
    let b = need_blocking_mut(s)?;
    if b.hover.as_ref().and_then(Target::corner) != target.as_ref().and_then(Target::corner)
        || b.preview != preview
    {
        b.touch();
    }
    let out =
        json!({"target": target, "snap": target.as_ref().map(Target::key), "preview": preview});
    b.hover = target;
    b.preview = preview;
    Ok(out)
}

// ---- stage M3 "Build": the ways of building ---------------------------------

/// A corner of a block to be built, as the tools take it: a corner's
/// number, or a new corner `{"at": [x, y, z], "tie": …}`.
#[derive(Deserialize)]
#[serde(untagged)]
enum CornerIn {
    Old(usize),
    New {
        at: [f64; 3],
        #[serde(default)]
        tie: Option<murmel_engine::blocking::Tie>,
    },
}

impl CornerIn {
    fn corner(self) -> Result<Corner, Diagnostic> {
        Ok(match self {
            CornerIn::Old(corner) => Corner::Old { corner },
            CornerIn::New { at, tie } => Corner::New {
                at: point_of(at, "at")?,
                tie,
            },
        })
    }
}

fn corners_in<const N: usize>(v: Vec<CornerIn>, what: &str) -> Result<[Corner; N], Diagnostic> {
    if v.len() != N {
        return Err(Diagnostic::new(
            "TOOL002",
            format!("{what} takes {N} corners, not {}", v.len()),
        ));
    }
    let v: Vec<Corner> = v
        .into_iter()
        .map(CornerIn::corner)
        .collect::<Result<_, _>>()?;
    v.try_into()
        .map_err(|_| Diagnostic::new("TOOL002", format!("{what} takes {N} corners")))
}

fn corner_schema() -> Value {
    json!({"oneOf": [
        {"type": "integer", "minimum": 0, "description": "A corner of the blocking, by its number"},
        object(json!({"at": {"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3},
                      "tie": {"type": "object", "description": "Its tie, as block.set_tie takes it; left out: free"}}), &["tie"])
    ]})
}

fn ndc_schema(what: &str) -> Value {
    json!({"type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2, "description": what})
}

/// The answer of a way of building: the blocking, and what was built.
fn built(s: &Session, g: &Grow) -> Run {
    edited(s, json!({"built": g}))
}

/// How far a face grows: typed, or read from a drag.
enum Reach {
    Typed(f64),
    /// A drag from the first point of the view to the second.
    Drag([f64; 2], [f64; 2]),
}

/// How far a drag grows: `distance` typed, or a drag from `from` to `ndc`.
fn drag_of(
    distance: Option<f64>,
    from: Option<[f64; 2]>,
    to: Option<[f64; 2]>,
) -> Result<Reach, Diagnostic> {
    match (distance, from, to) {
        (Some(d), None, None) => Ok(Reach::Typed(finite(d, "distance")?)),
        (None, Some(f), Some(t)) => Ok(Reach::Drag(ndc_of(f)?, ndc_of(t)?)),
        _ => Err(Diagnostic::new(
            "TOOL002",
            "give distance (typed), or from and ndc (a drag)",
        )),
    }
}

fn no_reading() -> Diagnostic {
    Diagnostic::new(
        "BLOCKING009",
        "the pointer cannot be read along the face's way there: the view looks along it",
    )
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RingInput {
    #[serde(default)]
    corners: Vec<usize>,
}

pub(crate) fn ring_schema() -> Value {
    object(
        json!({"corners": {"type": "array", "items": {"type": "integer", "minimum": 0}, "maxItems": 8,
                           "description": "The corners picked for the next block, in order (the Corners tool fills it click by click); left out or empty: clear it (Esc)"}}),
        &["corners"],
    )
}

/// Set or clear the ring of the next block.
pub(crate) fn block_ring(input: Value, s: &mut Session) -> Run {
    let i: RingInput = parse(input)?;
    need_blocking_mut(s)?
        .ring_set(&i.corners)
        .map_err(mesh_err)?;
    Ok(blocking_json(s))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AddBlockInput {
    #[serde(default)]
    corners: Option<Vec<CornerIn>>,
}

pub(crate) fn add_block_schema() -> Value {
    object(
        json!({"corners": {"type": "array", "items": corner_schema(), "minItems": 8, "maxItems": 8,
                           "description": "Eight corners: the four of one face in any order, then the four across in any order; old ones by number, new ones by point and tie. Left out: the ring of the Corners tool"}}),
        &["corners"],
    )
}

/// A block on eight corners (KoflCraft's block_of_corners).
pub(crate) fn block_add_block(input: Value, s: &mut Session) -> Run {
    let i: AddBlockInput = parse(input)?;
    let b = need_blocking_mut(s)?;
    let corners: [Corner; 8] = match i.corners {
        Some(c) => corners_in(c, "a block")?,
        None => corners_in(
            b.ring.iter().map(|v| CornerIn::Old(*v)).collect(),
            "the ring of the next block",
        )?,
    };
    let g = b.add_block(&corners).map_err(mesh_err)?;
    built(s, &g)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GrowInput {
    #[serde(default)]
    face: Option<Vec<CornerIn>>,
    #[serde(default)]
    section: Option<[f64; 3]>,
    #[serde(default)]
    distance: Option<f64>,
    #[serde(default)]
    from: Option<[f64; 2]>,
    #[serde(default)]
    ndc: Option<[f64; 2]>,
    #[serde(default)]
    straight: bool,
}

pub(crate) fn grow_schema() -> Value {
    object(
        json!({
            "face": {"type": "array", "items": corner_schema(), "minItems": 4, "maxItems": 4,
                     "description": "The face to grow, four corners round it (old by number, new by point and tie); its normal by their order (counter-clockwise seen from where it points). Left out: the ring of the Corners tool, which holds four"},
            "section": {"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3,
                        "description": "Instead of face: a point of the wall; the face is the squared section of the duct there (four new corners tied to its lines or the wall)"},
            "distance": {"type": "number", "description": "How far the face grows along its normal, or along the duct for a sweep (negative: the other way)"},
            "from": ndc_schema("A drag: where it started in the view (-1..1, y up)"),
            "ndc": ndc_schema("A drag: where the pointer is now; the distance is the pointer read along the face's normal in space, or along the duct's line for a sweep"),
            "straight": {"type": "boolean", "description": "Alt: the face moves as it is, straight along its normal"}
        }),
        &["face", "section", "distance", "from", "ndc", "straight"],
    )
}

/// A block on a face of four corners: pulled off the wall, swept along
/// its duct or straight (KoflCraft's block_on_face). Inside a gesture
/// each call builds again from where the gesture began.
pub(crate) fn block_grow(input: Value, s: &mut Session) -> Run {
    let i: GrowInput = parse(input)?;
    let face: [Corner; 4] = match (i.face, i.section) {
        (Some(f), None) => corners_in(f, "a face")?,
        (None, Some(p)) => {
            need_blocking(s)?;
            s.block_section_at(point_of(p, "section")?).ok_or_else(|| {
                Diagnostic::new(
                    "BLOCKING009",
                    "no duct's section there: give a point of the wall of a duct",
                )
            })?
        }
        (None, None) => {
            let b = need_blocking(s)?;
            corners_in(
                b.ring.iter().map(|v| CornerIn::Old(*v)).collect(),
                "the ring of the next block",
            )?
        }
        _ => return Err(Diagnostic::new("TOOL002", "give face or section, not both")),
    };
    let distance = match drag_of(i.distance, i.from, i.ndc)? {
        Reach::Typed(d) => d,
        Reach::Drag(from, to) => s
            .block_grow_distance(&face, i.straight, from, to)
            .ok_or_else(no_reading)?,
    };
    let g = need_blocking_mut(s)?
        .grow_face(&face, distance, i.straight)
        .map_err(mesh_err)?;
    built(s, &g)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SectionInput {
    #[serde(default)]
    point: Option<[f64; 3]>,
    #[serde(default)]
    ndc: Option<[f64; 2]>,
}

pub(crate) fn section_schema() -> Value {
    object(
        json!({
            "point": {"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3, "description": "A point of the wall of a duct"},
            "ndc": ndc_schema("A click in the view (-1..1, y up): the wall under it")
        }),
        &["point", "ndc"],
    )
}

/// Place the four corners of the squared section of the duct under a
/// click or at a point, tied, as one step; they become the ring of the
/// next block (a drag of the Corners tool, or block.grow, sweeps it).
pub(crate) fn block_section(input: Value, s: &mut Session) -> Run {
    let i: SectionInput = parse(input)?;
    need_blocking(s)?;
    let corners = match (i.point, i.ndc) {
        (Some(p), None) => s.block_section_at(point_of(p, "point")?),
        (None, Some(n)) => s.block_section_under(ndc_of(n)?).map(|f| {
            f.corners.map(|(p, tie)| Corner::New {
                at: [p.x, p.y, p.z],
                tie: Some(tie),
            })
        }),
        _ => return Err(Diagnostic::new("TOOL002", "give point or ndc, one of them")),
    }
    .ok_or_else(|| {
        Diagnostic::new(
            "BLOCKING009",
            "no duct's section there: point at the wall of a duct",
        )
    })?;
    let placed = need_blocking_mut(s)?
        .place_section(&corners)
        .map_err(mesh_err)?;
    edited(s, json!({"added": placed}))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ExtrudeInput {
    #[serde(default)]
    faces: Option<Vec<[usize; 4]>>,
    #[serde(default)]
    front: bool,
    #[serde(default)]
    straight: bool,
    #[serde(default)]
    distance: Option<f64>,
    #[serde(default)]
    from: Option<[f64; 2]>,
    #[serde(default)]
    ndc: Option<[f64; 2]>,
}

pub(crate) fn extrude_schema() -> Value {
    object(
        json!({
            "faces": {"type": "array", "minItems": 1, "items": {"type": "array", "items": {"type": "integer", "minimum": 0}, "minItems": 4, "maxItems": 4},
                      "description": "Outside faces of blocks by their corners; left out: the outside face under from (a drag), else the selected faces"},
            "front": {"type": "boolean", "description": "Shift: the whole front of the (one) face: the outside faces joined to it that look the same way"},
            "straight": {"type": "boolean", "description": "Alt: the faces move straight along their normal (no sweep along a duct)"},
            "distance": {"type": "number", "description": "How far the faces grow outwards (negative: into their blocks is refused by the check)"},
            "from": ndc_schema("A drag: where it started in the view (-1..1, y up)"),
            "ndc": ndc_schema("A drag: where the pointer is now; read along the faces' mean outward normal in space, or along the duct for a sweep")
        }),
        &["faces", "front", "straight", "distance", "from", "ndc"],
    )
}

/// Outside faces grown together into blocks (KoflCraft's extrude);
/// inside a gesture each call builds again from where it began.
pub(crate) fn block_extrude(input: Value, s: &mut Session) -> Run {
    let i: ExtrudeInput = parse(input)?;
    let b = need_blocking(s)?;
    let mut faces = match (i.faces, i.from) {
        (Some(f), _) => f,
        (None, Some(n)) => s.block_outside_face(ndc_of(n)?).into_iter().collect(),
        (None, None) => selected_faces(b),
    };
    if faces.is_empty() {
        return Err(Diagnostic::new(
            "TOOL002",
            "no face to extrude: give faces, select outside faces, or drag from one",
        ));
    }
    if i.front && faces.len() == 1 {
        faces = b.front_of(faces[0]);
    }
    let distance = match drag_of(i.distance, i.from, i.ndc)? {
        Reach::Typed(d) => d,
        Reach::Drag(from, to) => s
            .block_extrude_distance(&faces, i.straight, from, to)
            .ok_or_else(no_reading)?,
    };
    let g = need_blocking_mut(s)?
        .extrude_faces(&faces, distance, i.straight)
        .map_err(mesh_err)?;
    built(s, &g)
}

/// The selected faces that are outside faces, wound as their blocks
/// have them.
fn selected_faces(b: &murmel_engine::blocking::Blocking) -> Vec<[usize; 4]> {
    b.selection
        .iter()
        .filter_map(|p| match p {
            Pick::Face(k) => b.outside_face(*k),
            _ => None,
        })
        .collect()
}

/// The selected edge, if one is.
fn selected_edge(b: &murmel_engine::blocking::Blocking) -> Option<[usize; 2]> {
    b.selection.iter().find_map(|p| match p {
        Pick::Edge(e) => Some(*e),
        _ => None,
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SplitInput {
    #[serde(default)]
    edge: Option<[usize; 2]>,
    #[serde(default)]
    at: Option<f64>,
    #[serde(default)]
    ndc: Option<[f64; 2]>,
}

pub(crate) fn split_schema() -> Value {
    object(
        json!({
            "edge": {"type": "array", "items": {"type": "integer", "minimum": 0}, "minItems": 2, "maxItems": 2, "description": "A block edge by its two corners; left out: the selected edge, else the edge under ndc"},
            "at": {"type": "number", "minimum": 0, "maximum": 1, "description": "Where along the edge from its first corner (0..1, default 0.5); the cut goes to the nearest cell border"},
            "ndc": ndc_schema("A click in the view (-1..1, y up): the edge under it and the place along it")
        }),
        &["edge", "at", "ndc"],
    )
}

/// Split the chain through an edge at its nearest cell border (KoflCraft's
/// split; new corners on the wall stay on it, tied).
pub(crate) fn block_split_block(input: Value, s: &mut Session) -> Run {
    let i: SplitInput = parse(input)?;
    let b = need_blocking(s)?;
    let (edge, at) = match (i.edge, i.ndc) {
        (Some(e), None) => (e, i.at.unwrap_or(0.5)),
        (None, Some(n)) => s
            .block_edge_under(ndc_of(n)?)
            .ok_or_else(|| Diagnostic::new("BLOCKING009", "no block edge under the pointer"))?,
        (None, None) => (
            selected_edge(b).ok_or_else(|| {
                Diagnostic::new(
                    "TOOL002",
                    "no edge to split: give edge, select one or click one",
                )
            })?,
            i.at.unwrap_or(0.5),
        ),
        _ => return Err(Diagnostic::new("TOOL002", "give edge or ndc, not both")),
    };
    let at = finite(at, "at")?;
    let g = need_blocking_mut(s)?
        .split_edge(edge, at)
        .map_err(mesh_err)?;
    built(s, &g)
}

// ---- stage M4 "Connect": bridge, corner fill, closed gap, face weld -------

fn face_schema(what: &str) -> Value {
    json!({"type": "array", "items": {"type": "integer", "minimum": 0}, "minItems": 4, "maxItems": 4, "description": what})
}

/// An outside face of a block given by its corners (any order), wound
/// as its block has it.
fn outside_of(
    b: &murmel_engine::blocking::Blocking,
    f: [usize; 4],
) -> Result<[usize; 4], Diagnostic> {
    b.outside_face(murmel_engine::blocking::face_key(f))
        .ok_or_else(|| {
            Diagnostic::new(
                "BLOCKING004",
                format!(
                    "face:{}-{}-{}-{} is no outside face of a block",
                    f[0], f[1], f[2], f[3]
                ),
            )
        })
}

/// The outside face of a block under a click in the view.
fn face_under(s: &Session, ndc: [f64; 2]) -> Result<[usize; 4], Diagnostic> {
    s.block_outside_face(ndc_of(ndc)?).ok_or_else(|| {
        Diagnostic::new(
            "BLOCKING009",
            "no outside face of a block under the pointer",
        )
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ConnectInput {
    #[serde(default)]
    faces: Option<[[usize; 4]; 2]>,
    #[serde(default)]
    ndc: Option<[f64; 2]>,
    #[serde(default)]
    weld: bool,
}

pub(crate) fn connect_schema() -> Value {
    object(
        json!({
            "faces": {"type": "array", "items": face_schema("An outside face of a block by its four corners, any order"), "minItems": 2, "maxItems": 2,
                      "description": "The two faces to connect, first then second; left out: a click (ndc), else the two selected faces in the order picked"},
            "ndc": ndc_schema("A click of the Connect tool in the view (-1..1, y up): with no face picked it picks the face under it; on the picked face again it fills the closed gap behind it; on another face it connects the two (weld: welds the picked face onto it)"),
            "weld": {"type": "boolean", "description": "Shift held: weld the first face onto the second instead (block.weld_faces)"}
        }),
        &["faces", "ndc", "weld"],
    )
}

/// The Connect tool (KoflCraft's connect, fill_gap, weld_faces): two
/// faces apart get a bridge, two that share an edge a block in their
/// corner; a click picks the first face, a click on it again fills the
/// closed gap behind it, Shift welds.
pub(crate) fn block_connect(input: Value, s: &mut Session) -> Run {
    let i: ConnectInput = parse(input)?;
    let b = need_blocking(s)?;
    let done = match (i.faces, i.ndc) {
        (Some([a, c]), None) => {
            let (a, c) = (outside_of(b, a)?, outside_of(b, c)?);
            let b = need_blocking_mut(s)?;
            b.pick_first(a);
            b.connect_click(c, i.weld).map_err(mesh_err)?
        }
        (None, Some(n)) => {
            let face = face_under(s, n)?;
            need_blocking_mut(s)?
                .connect_click(face, i.weld)
                .map_err(mesh_err)?
        }
        (None, None) => {
            let faces = selected_faces(b);
            let [a, c] = faces[..] else {
                return Err(Diagnostic::new(
                    "TOOL002",
                    "give faces or a click (ndc), or select two outside faces",
                ));
            };
            let b = need_blocking_mut(s)?;
            b.pick_first(a);
            b.connect_click(c, i.weld).map_err(mesh_err)?
        }
        _ => return Err(Diagnostic::new("TOOL002", "give faces or ndc, not both")),
    };
    edited(s, json!({"connect": done}))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FillGapInput {
    #[serde(default)]
    face: Option<[usize; 4]>,
}

pub(crate) fn fill_gap_schema() -> Value {
    object(
        json!({"face": face_schema("An outside face of a block at the gap, by its four corners; left out: the selected face")}),
        &["face"],
    )
}

/// Fill the closed gap behind an outside face with one block (KoflCraft's
/// fill_gap): the gap's twelve edges must all be block edges already.
pub(crate) fn block_fill_gap(input: Value, s: &mut Session) -> Run {
    let i: FillGapInput = parse(input)?;
    let b = need_blocking(s)?;
    let face = match i.face {
        Some(f) => outside_of(b, f)?,
        None => b.first_face().ok_or_else(|| {
            Diagnostic::new("TOOL002", "no face: give face or select an outside face")
        })?,
    };
    let g = need_blocking_mut(s)?.fill_gap(face).map_err(mesh_err)?;
    built(s, &g)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WeldFacesInput {
    #[serde(default)]
    from: Option<[usize; 4]>,
    #[serde(default)]
    onto: Option<[usize; 4]>,
}

pub(crate) fn weld_faces_schema() -> Value {
    object(
        json!({
            "from": face_schema("The outside face whose corners go, by its four corners; left out with onto: the first of two selected faces"),
            "onto": face_schema("The outside face it is welded onto, which keeps its corners, places, ties and counts; left out with from: the second selected face")
        }),
        &["from", "onto"],
    )
}

/// Weld one outside face onto another in one edit (KoflCraft's
/// weld_faces): the four corners of `from` go onto those across on
/// `onto`, the two blocks share the face, the corners after them are
/// numbered down.
pub(crate) fn block_weld_faces(input: Value, s: &mut Session) -> Run {
    let i: WeldFacesInput = parse(input)?;
    let b = need_blocking(s)?;
    let (from, onto) = match (i.from, i.onto) {
        (Some(f), Some(o)) => (outside_of(b, f)?, outside_of(b, o)?),
        (None, None) => match selected_faces(b)[..] {
            [f, o] => (f, o),
            _ => {
                return Err(Diagnostic::new(
                    "TOOL002",
                    "give from and onto, or select two outside faces (the first is welded onto the second)",
                ));
            }
        },
        _ => {
            return Err(Diagnostic::new(
                "TOOL002",
                "give both from and onto, or neither",
            ));
        }
    };
    let gone = need_blocking_mut(s)?
        .weld_faces(from, onto)
        .map_err(mesh_err)?;
    edited(s, json!({"welded": gone}))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RemoveBlockInput {
    #[serde(default)]
    blocks: Option<Vec<usize>>,
}

pub(crate) fn remove_block_schema() -> Value {
    object(
        json!({"blocks": {"type": "array", "items": {"type": "integer", "minimum": 0}, "description": "The blocks to remove; left out: the selected blocks. Their faces left outside go to the patch open; the last block may go too"}}),
        &["blocks"],
    )
}

/// Remove blocks together, as one step.
pub(crate) fn block_remove_block(input: Value, s: &mut Session) -> Run {
    let i: RemoveBlockInput = parse(input)?;
    let b = need_blocking_mut(s)?;
    let blocks = i.blocks.unwrap_or_else(|| {
        b.selection
            .iter()
            .filter_map(|p| match p {
                Pick::Block(k) => Some(*k),
                _ => None,
            })
            .collect()
    });
    if blocks.is_empty() {
        return Err(Diagnostic::new(
            "TOOL002",
            "no block to remove: select blocks or give blocks",
        ));
    }
    let removed = b.remove_blocks(&blocks).map_err(mesh_err)?;
    edited(s, json!({"removed": removed}))
}

/// Delete what is selected: the selected blocks together, else the
/// selected corners (nothing may use them), as one step.
pub(crate) fn block_delete(input: Value, s: &mut Session) -> Run {
    let _: Empty = parse(input)?;
    if let Some(f) = &s.flat {
        let blocks: Vec<Value> = f
            .selection
            .iter()
            .filter_map(|p| match p {
                FlatPick::Block(n) => Some(json!({"delete": {"block": n}})),
                FlatPick::Corner(_) => None,
            })
            .collect();
        if blocks.is_empty() {
            return Err(Diagnostic::new(
                "TOOL002",
                "nothing to delete: select 2D blocks; their corners go with them",
            ));
        }
        return block_change(json!({ "changes": blocks }), s);
    }
    let b = need_blocking(s)?;
    let blocks: Vec<usize> = b
        .selection
        .iter()
        .filter_map(|p| match p {
            Pick::Block(k) => Some(*k),
            _ => None,
        })
        .collect();
    if !blocks.is_empty() {
        return block_remove_block(json!({ "blocks": blocks }), s);
    }
    let corners: Vec<usize> = b
        .selection
        .iter()
        .filter_map(|p| match p {
            Pick::Corner(v) => Some(*v),
            _ => None,
        })
        .collect();
    if corners.is_empty() {
        return Err(Diagnostic::new(
            "TOOL002",
            "nothing to delete: select blocks or corners",
        ));
    }
    block_remove_vertex(json!({ "vertices": corners }), s)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Empty {}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CountInput {
    #[serde(default)]
    edge: Option<[usize; 2]>,
    #[serde(default)]
    cells: Option<usize>,
    #[serde(default)]
    by: Option<i64>,
}

pub(crate) fn set_count_schema() -> Value {
    object(
        json!({
            "edge": {"type": "array", "items": {"type": "integer", "minimum": 0}, "minItems": 2, "maxItems": 2, "description": "A block edge by its two corners; left out: the selected edge"},
            "cells": {"type": "integer", "minimum": 1, "maximum": MAX_CELLS, "description": "The cells along the chain through the edge (every block on it)"},
            "by": {"type": "integer", "description": "Instead of cells: this many more (negative: fewer), at least 1"}
        }),
        &["edge", "cells", "by"],
    )
}

/// Set the cells along the chain through an edge (KoflCraft's
/// block.set_count).
pub(crate) fn block_set_count(input: Value, s: &mut Session) -> Run {
    let i: CountInput = parse(input)?;
    let b = need_blocking_mut(s)?;
    let edge = match i.edge.or_else(|| selected_edge(b)) {
        Some(e) => e,
        None => {
            return Err(Diagnostic::new(
                "TOOL002",
                "no edge: give edge or select one",
            ));
        }
    };
    let now = b.chain_cells(edge).ok_or_else(|| {
        Diagnostic::new(
            "BLOCKING004",
            format!("edge:{}-{} is no block edge", edge[0], edge[1]),
        )
    })?;
    let cells = match (i.cells, i.by) {
        (Some(c), None) => c,
        (None, Some(d)) => (now as i64 + d).max(1) as usize,
        _ => return Err(Diagnostic::new("TOOL002", "give cells or by, one of them")),
    };
    if !(1..=MAX_CELLS).contains(&cells) {
        return Err(Diagnostic::new(
            "TOOL002",
            format!("cells = {cells} is outside 1 to {MAX_CELLS}"),
        ));
    }
    b.set_count(edge, cells).map_err(mesh_err)?;
    edited(s, json!({"edge": edge, "cells": cells, "was": now}))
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
        // The build commands need blocks, an edge or a ring:
        // build_commands_follow_the_selection runs them; the connect
        // commands need outside faces: connect_commands_follow_the_selection.
        let needs = [
            "block.connect",
            "block.weld_faces",
            "block.fill_gap",
            "block.remove_vertex",
            "block.weld_vertices",
            "block.set_tie:free",
            "block.undo",
            "block.redo",
            "block.delete",
            "block.remove_block",
            "block.add_block",
            "block.ring",
            "block.split_block",
            "block.set_count:more",
            "block.set_count:fewer",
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
    /// on, as a click snaps them) is saved as 1.3, and kofl of the pinned
    /// KoflCraft commit checks it with every tie on its target and grids
    /// it as before (the grid reads no tie). Breaks when MurmelCraft
    /// writes ties KoflCraft reads differently, numbers lines otherwise
    /// than KoflCraft's check, or a 1.3 file is refused. Needs the kofl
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
    /// `wall`, written at once, in millimetres as the STL, so as 1.4); a typed point and an Alt click
    /// (snap none) place free corners, a weld of the two keeps the wall
    /// the crate would drop with its last use, a plain click places a
    /// corner tied to what it snapped to; the save keeps the unit and opens again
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
        assert!(
            text.contains("\"format_version\": \"1.4\"") && text.contains("\"units\": \"mm\""),
            "{text}"
        );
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
        assert!(text.contains("\"format_version\": \"1.4\""), "{text}");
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

    /// The duct of the tee from the squared section at x = -0.6 to its
    /// open end at x = -1, swept in one gesture as a drag does; the ring
    /// of the section (the swept face's corners).
    fn sweep_the_duct(s: &mut Session) -> Vec<usize> {
        let e = call("block.section", json!({"point": [-0.6, -0.25, 0.0]}), s);
        assert!(e.ok(), "{:?}", e.diagnostics);
        let b = s.blocking.as_ref().expect("b");
        let ring = b.ring.clone();
        assert_eq!(ring.len(), 4, "the section's corners are the ring");
        // the face's normal by its corners' order (the x part of twice
        // its area): the open end lies along -x
        let p: Vec<[f64; 3]> = ring.iter().map(|v| b.file.vertices[*v]).collect();
        let n: f64 = (0..4)
            .map(|k| {
                let (p, q) = (p[k], p[(k + 1) % 4]);
                p[1] * q[2] - p[2] * q[1]
            })
            .sum();
        let sign = if n < 0.0 { 1.0 } else { -1.0 };
        assert!(call("journal.group", json!({"open": true}), s).ok());
        for d in [0.1, 0.25, 0.4] {
            let e = call("block.grow", json!({"face": ring, "distance": d * sign}), s);
            assert!(e.ok(), "{:?}", e.diagnostics);
            assert_eq!(e.result["built"]["way"], "sweep", "{}", e.result);
            assert_eq!(e.result["built"]["blocks"], json!([0]), "from the start");
        }
        assert!(call("journal.group", json!({"open": false}), s).ok());
        ring
    }

    /// Invariant (BE-21 to BE-27, the Final design's M3 row): the build
    /// commands follow the selection and the ring (Esc clears the ring, a
    /// block of the ring needs eight corners, split and cells need an
    /// edge, Delete takes the selected blocks before corners), and the
    /// tools build the tee's duct the editor's ways: a section placed and
    /// swept to the open end in one gesture with its sides on the wall,
    /// its end face extruded, the chain split across and counted, blocks
    /// deleted to the last; each is one step of the editor's history and
    /// none lands in the view's journal. Breaks when a command runs
    /// without its selection, a drag leaves more than one step, or new
    /// faces on the wall go to the open patch.
    #[test]
    fn build_commands_follow_the_selection() {
        let (mut s, path) = wall_session("build");
        assert!(call("block.new", json!({"path": path}), &mut s).ok());
        let journal = s.journal.undo.len();
        let input = |s: &Session, id: &str| {
            crate::commands::commands()
                .into_iter()
                .find(|c| c.id == id)
                .and_then(|c| c.input(s))
        };
        for id in [
            "block.delete",
            "block.remove_block",
            "block.add_block",
            "block.ring",
            "block.split_block",
            "block.set_count:more",
            "block.set_count:fewer",
        ] {
            assert!(input(&s, id).is_none(), "{id} without its selection");
        }
        let e = call("block.section", json!({"point": [9.0, 9.0, 9.0]}), &mut s);
        assert_eq!(e.diagnostics[0].code, "BLOCKING009", "no duct there");
        let ring = sweep_the_duct(&mut s);
        let b = s.blocking.as_ref().expect("b");
        assert_eq!(b.history.undo_steps(), vec!["block.section", "block.grow"]);
        assert!(b.ring.is_empty(), "the built ring is cleared");
        assert!(b.check.passed, "{:?}", b.check.issues);
        let wall = b.file.surfaces.iter().find(|x| x.name == "wall");
        assert_eq!(
            wall.map(|x| x.faces.len()),
            Some(4),
            "the sides on the wall"
        );
        // the end face at x = -0.6 (the section's) extruded inwards by 0.2
        let face = format!("face:{}-{}-{}-{}", ring[0], ring[1], ring[2], ring[3]);
        assert!(call("block.select", json!({"items": [face]}), &mut s).ok());
        let e = call("block.extrude", json!({"distance": 0.2}), &mut s);
        assert!(e.ok(), "{:?}", e.diagnostics);
        assert_eq!(e.result["built"]["blocks"], json!([1]));
        // split the first block across the duct at an edge along it
        let b = s.blocking.as_ref().expect("b");
        let v = &b.file.vertices;
        let along = (0..v.len())
            .flat_map(|a| (0..v.len()).map(move |c| [a, c]))
            .find(|[a, c]| {
                let (p, q) = (v[*a], v[*c]);
                p[0] < -0.99
                    && (q[0] + 0.6).abs() < 1e-4
                    && (p[1] - q[1]).abs() < 1e-4
                    && (p[2] - q[2]).abs() < 1e-4
            })
            .expect("an edge along the duct");
        let edge = format!("edge:{}-{}", along[0], along[1]);
        assert!(call("block.select", json!({"items": [edge]}), &mut s).ok());
        let (tool, i) = input(&s, "block.split_block").expect("an edge");
        let e = call(tool, i, &mut s);
        assert!(e.ok(), "{:?}", e.diagnostics);
        let b = s.blocking.as_ref().expect("b");
        assert_eq!(b.file.blocks.len(), 3);
        assert!(b.check.passed, "{:?}", b.check.issues);
        // the cells of the chain across the duct, one more
        let across = [b.file.blocks[0].vertices[0], b.file.blocks[0].vertices[1]];
        let edge = format!("edge:{}-{}", across[0], across[1]);
        assert!(call("block.select", json!({"items": [edge]}), &mut s).ok());
        let (tool, i) = input(&s, "block.set_count:more").expect("an edge");
        let e = call(tool, i, &mut s);
        assert!(e.ok(), "{:?}", e.diagnostics);
        assert_eq!(e.result["cells"], 9, "{}", e.result);
        let (tool, i) = input(&s, "block.set_count:fewer").expect("an edge");
        assert_eq!(call(tool, i, &mut s).result["cells"], 8);
        // Delete: two blocks, then the last; the wall stays
        assert!(
            call(
                "block.select",
                json!({"items": ["block:0", "block:1", "corner:0"]}),
                &mut s
            )
            .ok()
        );
        let (tool, i) = input(&s, "block.delete").expect("blocks");
        let e = call(tool, i, &mut s);
        assert_eq!(e.result["removed"], json!([0, 1]), "{}", e.result);
        assert!(call("block.select", json!({"items": ["block:0"]}), &mut s).ok());
        let (tool, i) = input(&s, "block.remove_block").expect("a block");
        assert!(call(tool, i, &mut s).ok());
        let b = s.blocking.as_ref().expect("b");
        assert!(b.file.blocks.is_empty(), "the last block goes too");
        assert!(
            b.file.surfaces.iter().any(|x| x.name == "wall"),
            "the wall stays"
        );
        assert!(call("block.undo", json!({}), &mut s).ok());
        assert_eq!(s.blocking.as_ref().expect("b").file.blocks.len(), 1);
        // a ring of eight is a block's; Esc clears it
        let corners = s.blocking.as_ref().expect("b").file.blocks[0].vertices;
        assert!(call("block.ring", json!({"corners": corners}), &mut s).ok());
        assert!(input(&s, "block.add_block").is_some(), "eight corners");
        let e = call("block.ring", json!({"corners": [0, 0]}), &mut s);
        assert_eq!(e.diagnostics[0].code, "BLOCKING007", "twice");
        let (tool, i) = input(&s, "block.ring").expect("a ring");
        assert!(call(tool, i, &mut s).ok());
        assert!(s.blocking.as_ref().expect("b").ring.is_empty());
        assert_eq!(
            s.journal.undo.len(),
            journal,
            "the view's journal is untouched"
        );
    }

    /// Invariant (BE-26, the Final design's M4 row, KoflCraft BS-41): the
    /// Connect commands follow the selection (Connect and Weld need two
    /// selected outside faces, Fill gap one with a closed gap behind it),
    /// and the tools connect the tee's arms the editor's ways with its
    /// junction removed: two faces given are bridged, two selected faces
    /// that share an edge get the block in their corner, a weld that
    /// would flatten the branch and a gap fill with no closed gap are
    /// refused; each build is one step of the editor's history and none
    /// lands in the view's journal. Breaks when a command runs without its
    /// selection, a refusal leaves a step, or a tool's answer does not say
    /// what it built.
    #[test]
    fn connect_commands_follow_the_selection() {
        let path = tee("connect");
        let mut s = session();
        assert!(call("block.open", json!({"path": path}), &mut s).ok());
        let journal = s.journal.undo.len();
        let e = call("block.remove_block", json!({"blocks": [2]}), &mut s);
        assert!(e.ok(), "{:?}", e.diagnostics);
        let input = |s: &Session, id: &str| {
            crate::commands::commands()
                .into_iter()
                .find(|c| c.id == id)
                .and_then(|c| c.input(s))
        };
        for id in ["block.connect", "block.weld_faces", "block.fill_gap"] {
            assert!(input(&s, id).is_none(), "{id} without its selection");
        }
        // two faces apart, given: a bridge
        let e = call(
            "block.connect",
            json!({"faces": [[1, 3, 5, 7], [9, 11, 13, 15]]}),
            &mut s,
        );
        assert!(e.ok(), "{:?}", e.diagnostics);
        assert_eq!(e.result["connect"]["action"], "bridge", "{}", e.result);
        assert_eq!(e.result["connect"]["built"]["blocks"], json!([4]));
        let b = s.blocking.as_ref().expect("b");
        assert!(b.check.passed, "{:?}", b.check.issues);
        assert_eq!(
            b.history.undo_steps().last().copied(),
            Some("block.connect")
        );
        assert!(call("block.undo", json!({}), &mut s).ok());
        // two selected faces that share an edge: the block in their corner
        assert!(
            call(
                "block.select",
                json!({"items": ["face:1-3-5-7", "face:7-5-13-15"]}),
                &mut s
            )
            .ok()
        );
        assert!(input(&s, "block.weld_faces").is_some(), "two faces");
        let (tool, i) = input(&s, "block.connect").expect("two faces");
        let e = call(tool, i, &mut s);
        assert!(e.ok(), "{:?}", e.diagnostics);
        assert_eq!(e.result["connect"]["action"], "corner", "{}", e.result);
        assert_eq!(
            e.result["connect"]["built"]["corners"],
            json!([]),
            "settled"
        );
        let b = s.blocking.as_ref().expect("b");
        assert_eq!(b.file.vertices.len(), 24);
        assert!(b.check.passed, "{:?}", b.check.issues);
        assert!(call("block.undo", json!({}), &mut s).ok());
        // refusals: a weld that flattens the branch, a gap that is open
        let steps = s.blocking.as_ref().expect("b").history.undo_steps().len();
        let e = call(
            "block.weld_faces",
            json!({"from": [9, 11, 13, 15], "onto": [1, 3, 5, 7]}),
            &mut s,
        );
        assert_eq!(e.diagnostics[0].code, "BLOCKING007", "{:?}", e.diagnostics);
        let e = call("block.fill_gap", json!({"face": [1, 3, 5, 7]}), &mut s);
        assert_eq!(e.diagnostics[0].code, "BLOCKING007", "{:?}", e.diagnostics);
        let e = call("block.fill_gap", json!({"face": [0, 1, 20, 21]}), &mut s);
        assert_eq!(e.diagnostics[0].code, "BLOCKING004", "no face of a block");
        let e = call(
            "block.connect",
            json!({"faces": [[1, 3, 5, 7], [99, 3, 5, 7]]}),
            &mut s,
        );
        assert_eq!(e.diagnostics[0].code, "BLOCKING004");
        assert_eq!(
            s.blocking.as_ref().expect("b").history.undo_steps().len(),
            steps,
            "a refusal is no step"
        );
        // a click on nothing
        assert!(call("block.tool", json!({"tool": "connect"}), &mut s).ok());
        let e = call("block.connect", json!({"ndc": [0.99, 0.99]}), &mut s);
        assert_eq!(e.diagnostics[0].code, "BLOCKING009");
        assert_eq!(
            s.journal.undo.len(),
            journal,
            "the view's journal is untouched"
        );
    }

    /// Invariant (contract with KoflCraft, the plan's M3 row): a blocking
    /// built by the editor's ways (a section swept along the duct, its
    /// end face extruded, the chain split and counted) is saved as 1.3
    /// and gridded by `kofl mesh` of the pinned KoflCraft commit with no
    /// tangled cells, settled smoothing and a smallest scaled Jacobian
    /// above 0.2. Breaks when the build leaves a topology KoflCraft grids
    /// otherwise than the editor's check passed it. Needs the kofl
    /// program, so it runs in the check script (tools/checks/blocking-m3.sh),
    /// not in CI.
    #[test]
    #[ignore = "contract: needs kofl of the pinned KoflCraft commit; KOFL=/path/to/kofl cargo test -p murmel-tools kofl_grids_a_built -- --ignored"]
    fn kofl_grids_a_built_blocking() {
        let kofl = std::env::var_os("KOFL").expect("KOFL names the kofl program");
        let (mut s, path) = wall_session("kofl-built");
        assert!(call("block.new", json!({"path": path}), &mut s).ok());
        let ring = sweep_the_duct(&mut s);
        assert!(
            call(
                "block.extrude",
                json!({"faces": [[ring[0], ring[1], ring[2], ring[3]]], "distance": 0.2}),
                &mut s
            )
            .ok()
        );
        let b = s.blocking.as_ref().expect("b");
        let across = [b.file.blocks[0].vertices[0], b.file.blocks[0].vertices[1]];
        let e = call(
            "block.set_count",
            json!({"edge": across, "cells": 6}),
            &mut s,
        );
        assert!(e.ok(), "{:?}", e.diagnostics);
        assert!(call("block.save", json!({}), &mut s).ok());
        let input = path.with_file_name("check-input.json");
        std::fs::write(&input, json!({"topology": path}).to_string()).expect("input");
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
        let out = path.with_file_name("mesh");
        let run = std::process::Command::new(&kofl)
            .arg("mesh")
            .arg(&path)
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

    /// Invariant (contract with KoflCraft, the plan's M4 row): the tee
    /// with its junction removed and filled again by the Connect tool's
    /// corner fill (the left arm's end face, then the branch's bottom
    /// face) is saved and gridded by `kofl mesh` of the pinned KoflCraft
    /// commit with no tangled cells, settled smoothing and a smallest
    /// scaled Jacobian above 0.2; so is the bridge between the two arms
    /// under the branch. Breaks when a connecting block leaves a
    /// topology KoflCraft grids otherwise than the editor's check passed
    /// it. Needs the kofl program, so it runs in the check script
    /// (tools/checks/blocking-m4.sh), not in CI.
    #[test]
    #[ignore = "contract: needs kofl of the pinned KoflCraft commit; KOFL=/path/to/kofl cargo test -p murmel-tools kofl_grids_a_connected -- --ignored"]
    fn kofl_grids_a_connected_blocking() {
        let kofl = std::env::var_os("KOFL").expect("KOFL names the kofl program");
        for (name, second) in [("corner", [7, 5, 13, 15]), ("bridge", [9, 11, 13, 15])] {
            let path = tee(&format!("kofl-connect-{name}"));
            let mut s = session();
            assert!(call("block.open", json!({"path": path}), &mut s).ok());
            assert!(call("block.remove_block", json!({"blocks": [2]}), &mut s).ok());
            let e = call(
                "block.connect",
                json!({"faces": [[1, 3, 5, 7], second]}),
                &mut s,
            );
            assert!(e.ok(), "{:?}", e.diagnostics);
            assert_eq!(e.result["connect"]["action"], name, "{}", e.result);
            assert!(call("block.save", json!({}), &mut s).ok());
            let out = path.with_file_name("mesh");
            let run = std::process::Command::new(&kofl)
                .arg("mesh")
                .arg(&path)
                .arg(&out)
                .output()
                .expect("kofl runs");
            assert!(
                run.status.success(),
                "kofl mesh ({name}): {}",
                String::from_utf8_lossy(&run.stderr)
            );
            let text = std::fs::read_to_string(out.join("report.json")).expect("report.json");
            let r: serde_json::Value = serde_json::from_str(&text).expect("report");
            let least = r["min_scaled_jacobian"]
                .as_f64()
                .expect("min_scaled_jacobian");
            assert!(least > 0.2, "{name}: min scaled Jacobian {least}");
            assert_eq!(
                r["summary"]["tangled_cells"].as_u64(),
                Some(0),
                "{name}: {text}"
            );
            assert_eq!(
                r["smoothing"]["converged"].as_bool(),
                Some(true),
                "{name}: {text}"
            );
        }
    }

    /// Invariant (2D blocks in the flat view): block.open takes the
    /// blocks.json of KoflCraft's 2D mesher with its settings.json, turns
    /// the view straight to the section and fits it; a click on a corner's
    /// or a block's place picks it under the number of KoflCraft's picture
    /// (from 1); a session file brings the 2D blocks back; a tool of the
    /// 3D blocking says why it does not work; closing gives the view its
    /// projection back, and a file without its settings is refused by
    /// name. Breaks when the numbers shift by one, a click lands beside
    /// what is drawn, or a session with 2D blocks opens without them; the
    /// tests of the 3D blocking never open such a file.
    #[test]
    fn blocks_of_a_section_open_flat_and_are_picked() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let path = root.join("test-fixtures/blocking/duct2d/blocks.json");
        let mut s = Session::new(murmel_engine::Tokens::builtin().unwrap());
        s.viewport = [900.0, 600.0];
        let before = s.camera.projection;
        let e = crate::call("block.open", json!({"path": path}), &mut s);
        assert!(e.ok(), "{e:?}");
        assert_eq!(e.result["kind"], "2d");
        let file: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        let blocks = file["blocks"].as_array().unwrap();
        let corners = file["corners"].as_array().unwrap();
        assert_eq!(e.result["blocks"], json!(blocks.len()));
        assert_eq!(e.result["corners"], json!(corners.len()));
        assert!(s.camera.is_orthographic());
        assert!(s.camera.to_eye().z > 1.0 - 1e-12);

        // every corner and every block is picked where it is drawn
        let list = crate::call("block.info", json!({}), &mut s).result;
        let f = s.flat.clone().unwrap();
        let project = |p| s.camera.projector([0.0; 3], 1.0, 1.5)(p).unwrap();
        let corner_at: Vec<_> = f.corners.iter().map(|c| project(c.at)).collect();
        let block_at: Vec<_> = f.blocks.iter().map(|b| project(b.middle)).collect();
        for (k, at) in corner_at.iter().enumerate() {
            assert!(at.iter().all(|x| x.abs() < 1.0), "fitted: {at:?}");
            let e = crate::call("block.pick", json!({"ndc": at}), &mut s);
            assert_eq!(e.result["picked"], format!("corner:{}", k + 1));
            let shown = &e.result["selection"][0]["at"];
            for c in 0..2 {
                let there = corners[k]["at"][c].as_f64().unwrap();
                let off = (shown[c].as_f64().unwrap() - there).abs();
                // laid again on opening, a corner ends up a little beside:
                // 0.002 mm here, on a part of 120 mm
                assert!(off < 0.01, "corner {}: {off} mm", k + 1);
            }
        }
        for (k, at) in block_at.iter().enumerate() {
            let e = crate::call("block.pick", json!({"ndc": at}), &mut s);
            assert_eq!(e.result["picked"], format!("block:{}", k + 1));
            assert_eq!(list["block_list"][k]["cells"], blocks[k]["cells"]);
            assert_eq!(e.result["selection"][0], list["block_list"][k]);
        }
        let e = crate::call("block.select", json!({"items": ["block:0"]}), &mut s);
        assert_eq!(e.diagnostics[0].code, "BLOCKING004");
        let e = crate::call("block.check", json!({}), &mut s);
        assert_eq!(e.diagnostics[0].code, "BLOCKING010");

        // a session file keeps them
        let dir = std::env::temp_dir().join(format!("murmel-flat-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let session = dir.join("flat.json");
        let e = crate::call("session.save", json!({"path": session}), &mut s);
        assert!(e.ok(), "{e:?}");
        let mut again = Session::new(murmel_engine::Tokens::builtin().unwrap());
        let e = crate::call("session.load", json!({"path": session}), &mut again);
        assert!(e.ok(), "{e:?}");
        assert_eq!(e.result["blocking"]["kind"], "2d");
        assert_eq!(again.flat.map(|f| f.blocks.len()), Some(blocks.len()));

        let e = crate::call("block.close", json!({}), &mut s);
        assert!(e.ok() && s.flat.is_none());
        assert_eq!(s.camera.projection, before);
        let alone = dir.join("blocks.json");
        std::fs::copy(&path, &alone).unwrap();
        let e = crate::call("block.open", json!({"path": alone}), &mut s);
        assert_eq!(e.diagnostics[0].code, "BLOCKING001");
        assert!(e.diagnostics[0].message.contains("settings.json"));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Invariant (2D blocks changed by hand): block.change sets a block's
    /// cells and moves a corner, tells the blocks that change along, and
    /// is one step that undo and redo walk; what is refused changes
    /// nothing; block.save writes the blocks with their picture, into
    /// another folder with their settings, never over the settings of
    /// other blocks, and the file opens again as it was shown. Breaks
    /// when a refused change leaves a step, the undo forgets a corner, or
    /// a saved plan lacks what kofl mesh needs; no other test changes 2D
    /// blocks.
    #[test]
    fn blocks_of_a_section_change_and_are_saved() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let path = root.join("test-fixtures/blocking/duct2d/blocks.json");
        let mut s = Session::new(murmel_engine::Tokens::builtin().unwrap());
        assert!(crate::call("block.open", json!({"path": path}), &mut s).ok());
        let start = s.flat.clone().unwrap();
        let e = crate::call("block.undo", json!({}), &mut s);
        assert_eq!(e.diagnostics[0].code, "BLOCKING008");

        // the cells of block 1: its neighbours take the count along
        let [a, b] = start.blocks[0].cells;
        let input = json!({"changes": [{"cells": {"block": 1, "cells": [a, b + 4]}}]});
        let e = crate::call("block.change", input, &mut s);
        assert!(e.ok(), "{e:?}");
        assert_eq!(s.flat.as_ref().unwrap().blocks[0].cells, [a, b + 4]);
        let changed = e.result["cells_changed"].as_array().unwrap();
        assert_eq!(
            changed[0],
            json!({"block": 1, "from": [a, b], "to": [a, b + 4]})
        );
        let along = &s.flat.as_ref().unwrap().along;
        let told: Vec<_> = changed[1..].iter().map(|c| c["block"].clone()).collect();
        assert!(
            !along.is_empty() && json!(along) == json!(told),
            "{along:?}"
        );
        assert_eq!(e.result["unsaved"], true);
        let cells = s.flat.clone().unwrap();

        // an inner corner goes where it is moved
        let n = 1 + start.corners.iter().position(|c| !c.on_wall).unwrap();
        let at = cells.corners[n - 1].local;
        let input = json!({"changes": [{"move": {"corner": n, "by": [1.0, 0.5]}}]});
        let e = crate::call("block.change", input, &mut s);
        assert!(e.ok(), "{e:?}");
        let moved = s.flat.clone().unwrap();
        let to = moved.corners[n - 1];
        let off = (to.local[0] - at[0] - 1.0).hypot(to.local[1] - at[1] - 0.5);
        assert!(off < 0.01 && to.held, "{off} mm off");

        // refused whole: no step, the blocks as they were
        let input = json!({"changes": [
            {"cells": {"block": 1, "cells": [a, b]}},
            {"move": {"corner": n, "by": [500.0, 0.0]}}
        ]});
        let e = crate::call("block.change", input, &mut s);
        assert_eq!(e.diagnostics[0].code, "BLOCKING011");
        let f = s.flat.as_ref().unwrap();
        assert_eq!(
            (f.blocks.clone(), f.steps()),
            (moved.blocks.clone(), (2, 0))
        );

        assert!(crate::call("block.undo", json!({}), &mut s).ok());
        assert_eq!(s.flat.as_ref().unwrap().corners, cells.corners);
        assert!(crate::call("block.undo", json!({}), &mut s).ok());
        let f = s.flat.as_ref().unwrap();
        assert_eq!((&f.blocks, f.unsaved()), (&start.blocks, false));
        assert!(crate::call("block.redo", json!({}), &mut s).ok());
        assert!(crate::call("block.redo", json!({}), &mut s).ok());
        assert_eq!(s.flat.as_ref().unwrap().corners, moved.corners);

        let dir = std::env::temp_dir().join(format!("murmel-flat-save-{}", std::process::id()));
        let to = dir.join("blocks.json");
        let e = crate::call("block.save", json!({"path": to}), &mut s);
        assert!(e.ok(), "{e:?}");
        assert_eq!(e.result["files"].as_array().unwrap().len(), 3);
        assert_eq!(e.result["unsaved"], false);
        assert!(dir.join("blocks.svg").is_file());
        let mut again = Session::new(murmel_engine::Tokens::builtin().unwrap());
        assert!(crate::call("block.open", json!({"path": to}), &mut again).ok());
        let f = again.flat.as_ref().unwrap();
        assert_eq!(f.cells(), moved.cells());
        for (a, b) in f.corners.iter().zip(&moved.corners) {
            let off = (a.local[0] - b.local[0]).hypot(a.local[1] - b.local[1]);
            assert!(off < 0.01, "{off} mm");
        }
        std::fs::write(dir.join("settings.json"), "{}").unwrap();
        let e = crate::call("block.save", json!({}), &mut s);
        assert_eq!(e.diagnostics[0].code, "BLOCKING005");
        let _ = std::fs::remove_dir_all(dir);
    }
}
