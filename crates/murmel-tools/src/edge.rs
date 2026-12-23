//! The feature-line tools of Prepare for meshing (requirements PM-03 to
//! PM-11, `docs/prepare-for-meshing.md`): `edge.detect`, `edge.propose`,
//! `edge.set`, `edge.list` and `feature.small` carry KoflCraft's names and
//! inputs, but work on the open surface model (KoflCraft's read and write
//! a file: here `prepare.save` writes it). The window's own steps beside
//! them: `edge.preview` (the live slider), `edge.hover`, `edge.select`,
//! `edge.show` and `feature.go`. The computing is the shared crate's
//! ([`murmel_engine::features`]).

use murmel_engine::Session;
use murmel_engine::features::{self, SelectMode, Selection, SetClass};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::tools::{need_mesh, object, parse};
use crate::{Diagnostic, Run};

fn diag(e: murmel_mesh::MeshError) -> Diagnostic {
    Diagnostic::new(e.code, e.message)
}

fn status_json(s: &Session) -> Value {
    serde_json::to_value(murmel_engine::prepare::status(s)).unwrap_or(Value::Null)
}

fn surface(s: &Session) -> Result<(), Diagnostic> {
    need_mesh(s)?;
    if murmel_engine::prepare::status(s).surface {
        Ok(())
    } else {
        Err(Diagnostic::new(
            "PATCH005",
            "feature lines need an open surface model (an STL, a STEP file or a surface file)",
        ))
    }
}

fn angle(description: &str) -> Value {
    json!({"type": "number", "exclusiveMinimum": 0, "exclusiveMaximum": 180, "description": description})
}

/// The summary of the lines now, as `edge.list` gives it.
fn summary(s: &mut Session) -> Result<Value, Diagnostic> {
    let l = s.edge_listing().map_err(diag)?;
    Ok(l["summary"].clone())
}

/// The detection options: the stored ones with the angles given.
fn options(
    s: &mut Session,
    strong: Option<f64>,
    weak: Option<f64>,
) -> Result<features::Angles, Diagnostic> {
    let stored = s.patches.as_ref().and_then(|e| e.features());
    let mut o = features::settings_of(stored).map_err(diag)?.detect;
    if let Some(v) = strong {
        o.strong_deg = v;
        // the weak angle follows a strong one given alone (40 and 20)
        if weak.is_none() {
            o.weak_deg = o.weak_deg.min(v / 2.0);
        }
    }
    if let Some(v) = weak {
        o.weak_deg = v;
    }
    Ok(o)
}

// ---- edge.detect -------------------------------------------------------------

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DetectIn {
    strong_deg: Option<f64>,
    weak_deg: Option<f64>,
}

pub(crate) fn detect_schema() -> Value {
    object(
        json!({
            "strong_deg": angle("an edge the surface turns this much across is a feature on its own (default 40, or the angle stored)"),
            "weak_deg": angle("an edge from this angle may continue a strong line (default 20, or half of strong_deg given alone)"),
        }),
        &[],
    )
}

pub(crate) fn edge_detect(input: Value, s: &mut Session) -> Run {
    let i: DetectIn = parse(input)?;
    surface(s)?;
    let o = options(s, i.strong_deg, i.weak_deg)?;
    s.edge_detect(o).map_err(diag)?;
    Ok(json!({
        "summary": summary(s)?,
        "detect": o,
        "status": status_json(s),
        "next": "edge.propose with the cell size of the mesh proposes keep or relax for every line",
    }))
}

// ---- edge.propose ------------------------------------------------------------

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ProposeIn {
    cell_size: Option<f64>,
    min_size: Option<f64>,
    strong_deg: Option<f64>,
    weak_deg: Option<f64>,
}

pub(crate) fn propose_schema() -> Value {
    object(
        json!({
            "cell_size": {"type": "number", "exclusiveMinimum": 0, "description": "the cell size the mesh will have (stored; default the one stored)"},
            "min_size": {"type": "number", "exclusiveMinimum": 0, "description": "the smallest cell allowed in thin gaps (default the one stored, else a sixth of cell_size)"},
            "strong_deg": angle("detect the lines with this strong angle first (the slider; default the stored detection)"),
            "weak_deg": angle("and with this weak angle"),
        }),
        &[],
    )
}

pub(crate) fn edge_propose(input: Value, s: &mut Session) -> Run {
    let i: ProposeIn = parse(input)?;
    surface(s)?;
    let detect = if i.strong_deg.is_some() || i.weak_deg.is_some() {
        Some(options(s, i.strong_deg, i.weak_deg)?)
    } else {
        None
    };
    s.edge_propose(i.cell_size, i.min_size, detect)
        .map_err(diag)?;
    Ok(json!({
        "summary": summary(s)?,
        "status": status_json(s),
        "next": "edge.list shows every line; edge.set marks lines by hand; feature.small lists the small features; prepare.save writes the surface file KoflCraft meshes",
    }))
}

// ---- edge.set ----------------------------------------------------------------

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SetIn {
    class: SetClass,
    #[serde(default)]
    lines: Vec<usize>,
    inside: Option<[[f64; 3]; 2]>,
    reason: Option<i16>,
    /// The lines selected in the window.
    #[serde(default)]
    selected: bool,
}

pub(crate) fn set_schema() -> Value {
    let point = json!({"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3});
    object(
        json!({
            "class": {"enum": ["keep", "relax", "auto"], "description": "keep or relax by hand, or auto: back to the proposal"},
            "lines": {"type": "array", "items": {"type": "integer", "minimum": 0}, "description": "line numbers from edge.list"},
            "inside": {"type": "array", "items": point, "minItems": 2, "maxItems": 2, "description": "every line wholly inside this box (min, max)"},
            "reason": {"type": "integer", "description": "every line with this reason code"},
            "selected": {"type": "boolean", "description": "the lines selected (edge.select; the window's K, R and U)"},
        }),
        &["class"],
    )
}

pub(crate) fn edge_set(input: Value, s: &mut Session) -> Run {
    let i: SetIn = parse(input)?;
    surface(s)?;
    let mut lines = i.lines;
    if i.selected {
        lines.extend(s.display.edge_lines.selected.iter().copied());
    }
    let sel = Selection {
        lines,
        inside: i.inside,
        reason: i.reason,
    };
    let done = s.edge_set(&sel, i.class).map_err(diag)?;
    Ok(json!({
        "marked": done.marked,
        "class": i.class,
        "summary": summary(s)?,
        "status": status_json(s),
        "note": "Line numbers can change after a mark, because lines that depend on it are proposed again: read them from edge.list.",
    }))
}

// ---- edge.list ---------------------------------------------------------------

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ListIn {
    class: Option<String>,
}

pub(crate) fn list_schema() -> Value {
    object(
        json!({"class": {"enum": ["keep", "relax", "unmarked"], "description": "only the lines of this class"}}),
        &[],
    )
}

pub(crate) fn edge_list(input: Value, s: &mut Session) -> Run {
    let i: ListIn = parse(input)?;
    surface(s)?;
    let mut l = s.edge_listing().map_err(diag)?;
    if let Some(c) = &i.class
        && let Some(lines) = l["lines"].as_array_mut()
    {
        lines.retain(|x| x["class"] == c.as_str());
    }
    Ok(l)
}

// ---- feature.small -----------------------------------------------------------

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SmallIn {
    #[serde(default)]
    relax: Vec<usize>,
    #[serde(default)]
    auto: Vec<usize>,
}

pub(crate) fn small_schema() -> Value {
    object(
        json!({
            "relax": {"type": "array", "items": {"type": "integer", "minimum": 0}, "description": "let the mesh go over these small features (by number); a thin gap then no longer stops the mesh"},
            "auto": {"type": "array", "items": {"type": "integer", "minimum": 0}, "description": "hand these back to the rule"},
        }),
        &[],
    )
}

pub(crate) fn feature_small(input: Value, s: &mut Session) -> Run {
    let i: SmallIn = parse(input)?;
    surface(s)?;
    if !i.relax.is_empty() {
        s.feature_small(&i.relax, true).map_err(diag)?;
    }
    if !i.auto.is_empty() {
        s.feature_small(&i.auto, false).map_err(diag)?;
    }
    let l = s.edge_listing().map_err(diag)?;
    Ok(json!({
        "small_features": l["small_features"],
        "summary": l["summary"],
        "status": status_json(s),
    }))
}

// ---- the window's steps ------------------------------------------------------

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PreviewIn {
    strong_deg: Option<f64>,
    #[serde(default)]
    clear: bool,
}

pub(crate) fn preview_schema() -> Value {
    object(
        json!({
            "strong_deg": angle("draw the lines a detection at this angle finds (the weak angle half of it), unmarked, in place of the stored ones"),
            "clear": {"type": "boolean", "description": "draw the stored lines again"},
        }),
        &[],
    )
}

pub(crate) fn edge_preview(input: Value, s: &mut Session) -> Run {
    let i: PreviewIn = parse(input)?;
    surface(s)?;
    let o = match (i.clear, i.strong_deg) {
        (true, _) | (false, None) => None,
        (false, Some(d)) => Some(features::options_at(d)),
    };
    let n = s.edge_preview(o).map_err(diag)?;
    Ok(json!({"preview_lines": n, "shown": o.is_some()}))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HoverIn {
    ndc: Option<[f64; 2]>,
    tolerance: Option<f64>,
}

pub(crate) fn hover_schema() -> Value {
    object(
        json!({
            "ndc": {"type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2, "description": "the screen point (-1..1, y up); without it no line is outlined"},
            "tolerance": {"type": "number", "minimum": 0, "description": "how near a line must be, in units of the screen's height (-1..1 spans 2; default 0.02)"},
        }),
        &[],
    )
}

/// One line as the tip and the selection box show it.
fn line_json(s: &mut Session, n: usize) -> Result<Value, Diagnostic> {
    let l = s.edge_listing().map_err(diag)?;
    Ok(l["lines"][n].clone())
}

pub(crate) fn edge_hover(input: Value, s: &mut Session) -> Run {
    let i: HoverIn = parse(input)?;
    surface(s)?;
    let line = i
        .ndc
        .and_then(|p| s.edge_at(p, i.tolerance.unwrap_or(0.02)));
    s.edge_hover(line);
    Ok(match line {
        Some(n) => json!({"line": line_json(s, n)?}),
        None => json!({"line": null}),
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SelectIn {
    #[serde(default)]
    lines: Vec<usize>,
    ndc: Option<[f64; 2]>,
    #[serde(rename = "box")]
    rect: Option<[[f64; 2]; 2]>,
    tolerance: Option<f64>,
    #[serde(default)]
    mode: SelectMode,
}

pub(crate) fn select_schema() -> Value {
    let p = json!({"type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2});
    object(
        json!({
            "lines": {"type": "array", "items": {"type": "integer", "minimum": 0}, "description": "line numbers from edge.list"},
            "ndc": {"description": "the line under this screen point (-1..1, y up), as a click picks it", "type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2},
            "box": {"type": "array", "items": p, "minItems": 2, "maxItems": 2, "description": "every line with a point seen inside this screen box (two corners, -1..1, y up)"},
            "tolerance": {"type": "number", "minimum": 0, "description": "for ndc: in units of the screen's height (default 0.02)"},
            "mode": {"enum": ["set", "add", "remove"], "description": "the picked lines become the selection (default), join it (Shift) or leave it (Ctrl, Cmd)"},
        }),
        &[],
    )
}

pub(crate) fn edge_select(input: Value, s: &mut Session) -> Run {
    let i: SelectIn = parse(input)?;
    surface(s)?;
    let mut picked = i.lines;
    if let Some(p) = i.ndc {
        picked.extend(s.edge_at(p, i.tolerance.unwrap_or(0.02)));
    }
    if let Some([a, b]) = i.rect {
        let lo = [a[0].min(b[0]), a[1].min(b[1])];
        let hi = [a[0].max(b[0]), a[1].max(b[1])];
        picked.extend(s.edges_in_box(lo, hi));
    }
    s.edge_select(&picked, i.mode).map_err(diag)?;
    let sel = s.display.edge_lines.selected.clone();
    let l = s.edge_listing().map_err(diag)?;
    let length: f64 = sel
        .iter()
        .filter_map(|&n| l["lines"][n]["length"].as_f64())
        .sum();
    let mut reasons: Vec<i64> = sel
        .iter()
        .filter_map(|&n| l["lines"][n]["reason_code"].as_i64())
        .collect();
    reasons.sort_unstable();
    reasons.dedup();
    Ok(json!({
        "selected": sel,
        "length": length,
        "reason_codes": reasons,
        "picked": picked,
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ShowIn {
    class: String,
    on: bool,
}

pub(crate) fn show_schema() -> Value {
    object(
        json!({
            "class": {"enum": ["keep", "relax", "unmarked", "loose_ends"], "description": "the lines of a class, or the rings at loose ends"},
            "on": {"type": "boolean"},
        }),
        &["class", "on"],
    )
}

pub(crate) fn edge_show(input: Value, s: &mut Session) -> Run {
    let i: ShowIn = parse(input)?;
    surface(s)?;
    let class = match i.class.as_str() {
        "unmarked" => Some(0),
        "keep" => Some(1),
        "relax" => Some(2),
        "loose_ends" => None,
        c => {
            return Err(Diagnostic::new(
                "TOOL002",
                format!("class {c:?} is none of keep, relax, unmarked, loose_ends"),
            ));
        }
    };
    s.edge_show(class, i.on);
    let d = &s.display.edge_lines;
    Ok(json!({
        "shown": {"unmarked": d.shown[0], "keep": d.shown[1], "relax": d.shown[2], "loose_ends": d.loose_shown},
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GoIn {
    number: usize,
}

pub(crate) fn go_schema() -> Value {
    object(
        json!({"number": {"type": "integer", "minimum": 0, "description": "the small feature's number (feature.small)"}}),
        &["number"],
    )
}

pub(crate) fn feature_go(input: Value, s: &mut Session) -> Run {
    let i: GoIn = parse(input)?;
    surface(s)?;
    let f = s.feature_go(i.number).map_err(diag)?;
    Ok(json!({
        "feature": features::small_value(&f),
        "camera": s.camera,
    }))
}
