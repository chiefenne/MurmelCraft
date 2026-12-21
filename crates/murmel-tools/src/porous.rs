//! The tools of the porous structure shown ([`murmel_engine::porous`];
//! plan "Porous structures in a housing", stage 2): `porous.new`,
//! `porous.open`, `porous.set`, `porous.status`, `porous.save`,
//! `porous.surface` and `porous.close`. The file and its check are
//! KoflCraft's (`koflcraft.porous` 1.0); what they show is the preview of
//! the field on the GPU, and the exact surface on demand.

use std::path::PathBuf;

use murmel_engine::Session;
use murmel_engine::porous::{Change, Porous, Refused};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::tools::{object, parse};
use crate::{Diagnostic, Run};

/// Grid cubes along the shortest period of the exact surface, unless
/// given (KoflCraft's `porous.cell` default).
const RESOLUTION: usize = 32;

fn refused(r: Refused) -> Diagnostic {
    Diagnostic::new("PORO001", r.to_string())
}

fn need(s: &Session) -> Result<&Porous, Diagnostic> {
    s.porous
        .as_ref()
        .ok_or_else(|| Diagnostic::new("PORO002", "no porous structure is open"))
}

/// What the result says of the structure shown.
pub(crate) fn status_json(s: &Session) -> Value {
    let Some(p) = &s.porous else {
        return json!({ "open": false });
    };
    let zone = p.file.zones.get(p.zone);
    let bounds = p.bounds().map(|b| json!({ "min": b.min, "max": b.max }));
    json!({
        "open": true,
        "path": p.path,
        "changed": p.changed,
        "units": p.structure.units.name(),
        "zone": zone.map(|z| z.name.clone()),
        "family": p.family(),
        "generator": zone.map(|z| serde_json::to_value(&z.generator).unwrap_or(Value::Null)),
        "cells": p.cells,
        "shown": p.shown,
        "bounds": bounds,
    })
}

/// A new or opened structure takes the place of the one shown; without
/// a mesh the view frames it.
fn shown(s: &mut Session, p: Porous) -> Run {
    s.porous = Some(p);
    if s.mesh.is_none() {
        s.fit();
    }
    Ok(json!({ "porous": status_json(s) }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct New {
    #[serde(default = "tpms")]
    family: String,
}

fn tpms() -> String {
    "tpms".into()
}

pub(crate) fn porous_new(input: Value, s: &mut Session) -> Run {
    let i: New = parse(input)?;
    let p = Porous::starter(&i.family).ok_or_else(|| {
        Diagnostic::new(
            "PORO001",
            format!("family: is \"{}\", use \"tpms\" or \"honeycomb\"", i.family),
        )
    })?;
    shown(s, p)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Open {
    path: PathBuf,
}

pub(crate) fn porous_open(input: Value, s: &mut Session) -> Run {
    let i: Open = parse(input)?;
    let text = std::fs::read_to_string(&i.path)
        .map_err(|e| Diagnostic::new("PORO004", format!("{}: {e}", i.path.display())))?;
    let p = Porous::from_text(&text, Some(i.path)).map_err(refused)?;
    shown(s, p)
}

pub(crate) fn porous_set(input: Value, s: &mut Session) -> Run {
    let change: Change = parse(input)?;
    need(s)?;
    if let Some(p) = &mut s.porous {
        p.apply(&change).map_err(refused)?;
    }
    Ok(json!({ "porous": status_json(s) }))
}

pub(crate) fn porous_status(input: Value, s: &mut Session) -> Run {
    let _: Empty = parse(input)?;
    Ok(json!({ "porous": status_json(s) }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Save {
    path: PathBuf,
}

pub(crate) fn porous_save(input: Value, s: &mut Session) -> Run {
    let i: Save = parse(input)?;
    let text = need(s)?
        .text()
        .map_err(|e| Diagnostic::new("PORO004", e.to_string()))?;
    std::fs::write(&i.path, text)
        .map_err(|e| Diagnostic::new("PORO004", format!("{}: {e}", i.path.display())))?;
    if let Some(p) = &mut s.porous {
        p.path = Some(i.path.clone());
        p.changed = false;
    }
    Ok(json!({ "porous": status_json(s), "written": [i.path] }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SurfaceIn {
    path: PathBuf,
    #[serde(default)]
    resolution: Option<usize>,
    #[serde(default = "yes")]
    show: bool,
}

fn yes() -> bool {
    true
}

pub(crate) fn porous_surface(input: Value, s: &mut Session) -> Run {
    let i: SurfaceIn = parse(input)?;
    let cell = need(s)?
        .surface(i.resolution.unwrap_or(RESOLUTION))
        .map_err(|e| Diagnostic::new("PORO003", e))?;
    let header = format!("murmelcraft porous {}", cell.report.zone);
    std::fs::write(&i.path, cell.surface.stl(&header, 1.0))
        .map_err(|e| Diagnostic::new("PORO004", format!("{}: {e}", i.path.display())))?;
    let report = serde_json::to_value(&cell.report).unwrap_or(Value::Null);
    let mut shown_as = Value::Null;
    if i.show {
        // Beside an open mesh as a geometry; else it opens as the mesh.
        let (tool, input) = if s.mesh.is_some() {
            ("geometry.add", json!({ "path": i.path }))
        } else {
            ("mesh.open", json!({ "path": i.path }))
        };
        let e = crate::call(tool, input, s);
        if let Some(d) = e
            .diagnostics
            .into_iter()
            .next()
            .filter(|_| e.exit_code != 0)
        {
            return Err(d);
        }
        // The exact surface stands in for the preview.
        if let Some(p) = &mut s.porous {
            p.shown = false;
        }
        shown_as = json!(tool);
    }
    Ok(json!({
        "porous": status_json(s),
        "written": [i.path],
        "report": report,
        "shown_by": shown_as,
    }))
}

pub(crate) fn porous_close(input: Value, s: &mut Session) -> Run {
    let _: Empty = parse(input)?;
    s.porous = None;
    Ok(json!({ "porous": status_json(s) }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Empty {}

pub(crate) fn new_schema() -> Value {
    object(json!({ "family": {"enum": ["tpms", "honeycomb"]} }), &[])
}

pub(crate) fn open_schema() -> Value {
    object(json!({ "path": {"type": "string"} }), &["path"])
}

pub(crate) fn set_schema() -> Value {
    let size = json!({"oneOf": [
        {"type": "number", "exclusiveMinimum": 0},
        {"type": "array", "items": {"type": "number", "exclusiveMinimum": 0}, "minItems": 3, "maxItems": 3},
    ]});
    let pitch = json!({"oneOf": [
        {"type": "number", "exclusiveMinimum": 0},
        {"type": "array", "items": {"type": "number", "exclusiveMinimum": 0}, "minItems": 2, "maxItems": 2},
    ]});
    object(
        json!({
            "family": {"enum": ["tpms", "honeycomb"]},
            "type": {"enum": [
                "gyroid", "schwarz_p", "schwarz_d", "iwp", "neovius",
                "fischer_koch_s", "frd", "lidinoid", "split_p", "formula"
            ]},
            "formula": {"type": "string"},
            "form": {"enum": ["sheet", "network", "surface"]},
            "cell": size,
            "wall": {"type": "number", "exclusiveMinimum": 0},
            "level": {"type": "number"},
            "shape": {"enum": ["square", "rectangle", "hexagon", "triangle"]},
            "cpsi": {"type": "number", "exclusiveMinimum": 0},
            "pitch": pitch,
            "aspect": {"type": "number", "exclusiveMinimum": 0},
            "wall_mil": {"type": "number", "exclusiveMinimum": 0},
            "fillet": {"type": "number", "minimum": 0},
            "cells": {
                "type": "array",
                "items": {"type": "integer", "minimum": 1, "maximum": murmel_engine::porous::MAX_CELLS},
                "minItems": 3, "maxItems": 3
            },
            "shown": {"type": "boolean"},
        }),
        &[],
    )
}

pub(crate) fn empty_schema() -> Value {
    object(json!({}), &[])
}

pub(crate) fn save_schema() -> Value {
    object(json!({ "path": {"type": "string"} }), &["path"])
}

pub(crate) fn surface_schema() -> Value {
    object(
        json!({
            "path": {"type": "string"},
            "resolution": {"type": "integer", "minimum": 4, "maximum": 512},
            "show": {"type": "boolean"},
        }),
        &["path"],
    )
}
