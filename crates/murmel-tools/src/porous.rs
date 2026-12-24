//! The tools of the porous structure shown ([`murmel_engine::porous`];
//! plan "Porous structures in a housing", stages 2 to 4): `porous.new`,
//! `porous.open`, `porous.set`, `porous.grade`, `porous.house`,
//! `porous.unhouse`, `porous.status`, `porous.save`, `porous.surface` and
//! `porous.close`.
//! The file and its check are KoflCraft's (`koflcraft.porous`); what they
//! show is the preview of the field on the GPU, and the exact surface on
//! demand.

use std::path::{Path, PathBuf};

use murmel_engine::Session;
use murmel_engine::extract::MeshLook;
use murmel_engine::porous::mesh_porous::grade::{
    GradeChange, MAX_AROUND, MAX_DATUMS, MAX_POINTS, variables,
};
use murmel_engine::porous::mesh_porous::wgsl::Shown;
use murmel_engine::porous::mesh_porous::{
    self,
    housing::{HouseOptions, Kind},
};
use murmel_engine::porous::{Change, Porous, Refused, same_file};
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

/// The housing as the result lists it: what the file says, the openings
/// found in its surface, and what keeps the structure out of it.
fn housing_json(p: &Porous) -> Value {
    let Some(h) = &p.file.housing else {
        return Value::Null;
    };
    let mut out = serde_json::to_value(h).unwrap_or(Value::Null);
    let shown = p.housing.as_ref();
    out["path"] = json!(shown.map(|x| &x.path));
    out["problem"] = json!(p.problem());
    out["show"] = json!(match p.show {
        Shown::Structure => "structure",
        Shown::Fused => "solid",
    });
    out["openings"] = json!(shown.map(|x| {
        x.openings
            .iter()
            .map(|o| json!({"at": o.at, "out": o.out, "radius": o.radius, "likely": o.likely}))
            .collect::<Vec<_>>()
    }));
    out
}

/// What the result says of the structure shown.
pub(crate) fn status_json(s: &Session) -> Value {
    let Some(p) = &s.porous else {
        return json!({ "open": false });
    };
    let zone = p.file.zones.get(p.zone);
    let bounds = s
        .porous_bounds()
        .map(|b| json!({ "min": b.min, "max": b.max }));
    json!({
        "open": true,
        "path": p.path,
        "changed": p.changed,
        "units": p.structure.units.name(),
        "zone": zone.map(|z| z.name.clone()),
        "family": p.family(),
        "generator": zone.map(|z| serde_json::to_value(&z.generator).unwrap_or(Value::Null)),
        "frame": zone.map(|z| serde_json::to_value(&z.frame).unwrap_or(Value::Null)),
        "join": zone.map(|z| serde_json::to_value(&z.join).unwrap_or(Value::Null)),
        "grade": zone.map(|z| serde_json::to_value(&z.grade).unwrap_or(Value::Null)),
        "datums": p.file.datums,
        "names": variables(p.structure.housing.as_ref(), &p.file.datums),
        "extent": p.extent().map(|[x, y, z, r]| json!({"x": x, "y": y, "z": z, "r": r})),
        "graded": p.graded(),
        "housing": housing_json(p),
        "cells": p.cells,
        "shown": p.shown,
        "bounds": bounds,
    })
}

/// A new or opened structure takes the place of the one shown; without
/// a mesh the view frames it.
fn shown(s: &mut Session, p: Porous) -> Run {
    s.porous = Some(p);
    housing_in_view(s)?;
    if s.mesh.is_none() {
        s.fit();
    }
    Ok(json!({ "porous": status_json(s) }))
}

/// Call another tool as a step of this one.
fn step(tool: &str, input: Value, s: &mut Session) -> Result<(), Diagnostic> {
    let e = crate::call(tool, input, s);
    let failed = e.exit_code != 0;
    match e.diagnostics.into_iter().next().filter(|_| failed) {
        Some(d) => Err(d),
        None => Ok(()),
    }
}

/// Show the housing round the structure, see-through and in its place:
/// the open mesh where that is the housing, else an added geometry in
/// the structure file's units. While the solid is drawn, which has the
/// housing in it, its own surface is hidden.
fn housing_in_view(s: &mut Session) -> Result<(), Diagnostic> {
    let Some(p) = &s.porous else {
        return Ok(());
    };
    let Some(h) = &p.housing else {
        return Ok(());
    };
    let (path, scale) = (h.path.clone(), h.scale());
    let on = !(p.shown && p.show == Shown::Fused && h.shell.is_some());
    if s.mesh.as_ref().is_some_and(|m| same_file(&m.path, &path)) {
        let g = &s.display.geometry;
        if g.look == MeshLook::SeeThrough && g.shown == on {
            return Ok(());
        }
        return step(
            "geometry.set",
            json!({"look": "see_through", "shown": on}),
            s,
        );
    }
    let added = s
        .display
        .added
        .iter()
        .position(|g| same_file(&g.path, &path));
    match added {
        Some(k) => {
            let g = &s.display.added[k];
            if g.shown == on && g.scale == scale {
                return Ok(());
            }
            let id = format!("geometry:{}", k + 1);
            step(
                "geometry.set",
                json!({"geometry": id, "scale": scale, "shown": on}),
                s,
            )
        }
        None => step(
            "geometry.add",
            json!({"path": path, "look": "see_through", "scale": scale}),
            s,
        ),
    }
}

/// Whether a file can be a housing.
fn is_surface(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("stl"))
        || murmel_engine::geometry::is_step(path)
}

/// The surface in view a structure can go into: the open mesh, else the
/// last geometry added, where it is an STL or STEP file.
pub fn surface_in_view(s: &Session) -> Option<PathBuf> {
    let mesh = s.mesh.as_ref().map(|m| &m.path);
    let added = s.display.added.iter().rev().filter(|g| !g.scenery);
    mesh.into_iter()
        .chain(added.map(|g| &g.path))
        .find(|p| is_surface(p))
        .cloned()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct House {
    #[serde(default)]
    path: Option<PathBuf>,
    #[serde(default)]
    units: Option<String>,
    #[serde(default)]
    kind: Option<Kind>,
    #[serde(default)]
    wall: Option<f64>,
}

pub(crate) fn porous_house(input: Value, s: &mut Session) -> Run {
    let i: House = parse(input)?;
    need(s)?;
    let path = i.path.or_else(|| surface_in_view(s)).ok_or_else(|| {
        Diagnostic::new(
            "PORO005",
            "no STL or STEP surface is open to take as the housing",
        )
    })?;
    let options = HouseOptions {
        units: i.units,
        kind: i.kind,
        wall: i.wall,
    };
    if let Some(p) = &mut s.porous {
        p.house(&path, &options).map_err(refused)?;
        p.shown = true;
    }
    housing_in_view(s)?;
    Ok(json!({ "porous": status_json(s) }))
}

pub(crate) fn porous_unhouse(input: Value, s: &mut Session) -> Run {
    let _: Empty = parse(input)?;
    need(s)?;
    // The housing's own surface comes back if the solid stood for it.
    if let Some(p) = &mut s.porous {
        p.show = Shown::Structure;
    }
    housing_in_view(s)?;
    if let Some(p) = &mut s.porous {
        p.unhouse().map_err(refused)?;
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
    if change.show.is_some() || change.shown.is_some() || change.housing_units.is_some() {
        housing_in_view(s)?;
    }
    Ok(json!({ "porous": status_json(s) }))
}

pub(crate) fn porous_grade(input: Value, s: &mut Session) -> Run {
    let grade: GradeChange = parse(input)?;
    need(s)?;
    if let Some(p) = &mut s.porous {
        p.apply(&Change {
            grade: Some(grade),
            ..Change::default()
        })
        .map_err(refused)?;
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
        .text_at(&i.path)
        .map_err(|e| Diagnostic::new("PORO004", e.to_string()))?;
    std::fs::write(&i.path, text)
        .map_err(|e| Diagnostic::new("PORO004", format!("{}: {e}", i.path.display())))?;
    if let Some(p) = &mut s.porous {
        p.saved(i.path.clone()).map_err(refused)?;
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
    let p = need(s)?;
    let housed = p.file.housing.is_some();
    let made = if housed {
        p.body(i.resolution)
            .map(|b| (b.surface, serde_json::to_value(&b.report)))
    } else {
        p.surface(i.resolution.unwrap_or(RESOLUTION))
            .map(|c| (c.surface, serde_json::to_value(&c.report)))
    };
    let (surface, report) = made.map_err(|e| Diagnostic::new("PORO003", e))?;
    let report = report.unwrap_or(Value::Null);
    let zone = report["zone"].as_str().unwrap_or_default();
    std::fs::write(
        &i.path,
        surface.stl(&format!("murmelcraft porous {zone}"), 1.0),
    )
    .map_err(|e| Diagnostic::new("PORO004", format!("{}: {e}", i.path.display())))?;
    drop(surface);
    let mut shown_as = Value::Null;
    if i.show {
        // Beside an open mesh as a geometry, in its units; else it opens
        // as the mesh.
        let view = s
            .mesh
            .as_ref()
            .zip(s.porous.as_ref())
            .map(|(m, p)| p.view_in(Some(&m.path)));
        let (tool, input) = match view {
            Some(view) => (
                "geometry.add",
                json!({ "path": i.path, "scale": 1.0 / view }),
            ),
            None => ("mesh.open", json!({ "path": i.path })),
        };
        // It stands in for the preview, and has the housing in it.
        if let Some(p) = &mut s.porous
            && p.housing.is_some()
        {
            (p.shown, p.show) = (true, Shown::Fused);
        }
        housing_in_view(s)?;
        step(tool, input, s)?;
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
    if let Some(p) = &mut s.porous {
        p.show = Shown::Structure;
        housing_in_view(s)?;
    }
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
            "show": {"enum": ["structure", "solid"]},
            "housing_kind": {"enum": ["solid", "flow"]},
            "housing_units": {"enum": ["mm", "cm", "m", "in"]},
            "housing_wall": {"type": "number", "minimum": 0},
            "ports": {"type": "array", "maxItems": mesh_porous::housing::MAX_PORTS, "items": port_schema()},
            "port": object(json!({
                "name": {"type": "string"},
                "rename": {"type": "string"},
                "role": {"enum": ["inlet", "outlet"]},
                "passage": {"enum": ["both", "a", "b"]},
                "clear": {"type": "number", "minimum": 0},
                "across": {"enum": ["housing", "port"]},
                "seal": {"type": "number", "exclusiveMinimum": 0},
            }), &["name"]),
            "join": object(json!({
                "fillet": {"type": "number", "minimum": 0},
                "ramp": {"type": "number", "minimum": 0},
                "ramp_to": {"type": "number", "exclusiveMinimum": 0},
                "ramp_add": {"type": "number", "exclusiveMinimum": 0},
                "skin": {"type": "number", "minimum": 0},
                "fill_below": {"type": "number", "minimum": 0, "maximum": 1},
            }), &[]),
            "usual_join": {"type": "boolean"},
            "origin": point(),
            "along": point(),
        }),
        &[],
    )
}

/// How walls and cells change, as `koflcraft.porous` writes it, each part
/// `null` to take it away.
pub(crate) fn grade_schema() -> Value {
    let number = || json!({"type": "number"});
    let over = json!({"type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2});
    let ramp = |kinds: Value, more: Value, needs: &[&str]| {
        let mut fields = json!({"kind": kinds, "over": over, "from": number(), "to": number()});
        if let (Some(f), Some(m)) = (fields.as_object_mut(), more.as_object()) {
            f.extend(m.clone());
        }
        object(fields, needs)
    };
    let profile = json!({"oneOf": [
        object(json!({"kind": {"const": "constant"}, "value": number()}), &["kind", "value"]),
        ramp(json!({"enum": ["linear", "smooth"]}), json!({}), &["kind", "over", "from", "to"]),
        ramp(
            json!({"const": "power"}),
            json!({"exponent": {"type": "number", "exclusiveMinimum": 0}}),
            &["kind", "over", "from", "to", "exponent"],
        ),
        object(
            json!({"kind": {"const": "table"}, "points": {
                "type": "array", "items": over, "minItems": 1, "maxItems": MAX_POINTS
            }}),
            &["kind", "points"],
        ),
    ]});
    let text = json!({"type": "string"});
    let each = object(json!({"x": text, "y": text, "z": text, "r": text}), &[]);
    let along = json!({"$ref": "#/$defs/profile"});
    let curves = object(
        json!({
            "combine": {"enum": ["product", "sum"]},
            "formula": {
                "oneOf": [text, each],
                "description": "one for each axis for cell only",
            },
            "x": along, "y": along, "z": along, "r": along,
        }),
        &[],
    );
    let the_curves = json!({"$ref": "#/$defs/curves"});
    let or_null = |v: Value| json!({"oneOf": [v, {"type": "null"}]});
    let mut out = object(
        json!({
            "thickness": or_null(the_curves.clone()),
            "cell": or_null(the_curves.clone()),
            "blend": or_null(object(
                json!({
                    "type": {"enum": [
                        "gyroid", "schwarz_p", "schwarz_d", "iwp", "neovius",
                        "fischer_koch_s", "frd", "lidinoid", "split_p", "formula"
                    ]},
                    "formula": text,
                    "level": number(),
                    "weight": the_curves,
                }),
                &["type", "weight"],
            )),
            "around": or_null(json!({
                "type": "integer", "minimum": 3, "maximum": MAX_AROUND
            })),
            "datums": {"type": "array", "maxItems": MAX_DATUMS, "items": object(
                json!({
                    "name": text,
                    "point": point(),
                    "axis": object(json!({"through": point(), "along": point()}), &["through", "along"]),
                    "plane": object(json!({"through": point(), "normal": point()}), &["through", "normal"]),
                }),
                &["name"],
            )},
        }),
        &[],
    );
    out["$defs"] = json!({"profile": profile, "curves": curves});
    out
}

fn point() -> Value {
    json!({"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3})
}

/// A port as `koflcraft.porous` writes it.
fn port_schema() -> Value {
    object(
        json!({
            "name": {"type": "string"},
            "role": {"enum": ["inlet", "outlet"]},
            "at": point(),
            "out": point(),
            "radius": {"type": "number", "exclusiveMinimum": 0},
            "passage": {"enum": ["both", "a", "b"]},
            "clear": {"type": "number", "minimum": 0},
            "across": {"enum": ["housing", "port"]},
            "seal": {"type": "number", "exclusiveMinimum": 0},
        }),
        &["name", "at", "out", "radius"],
    )
}

pub(crate) fn house_schema() -> Value {
    object(
        json!({
            "path": {"type": "string"},
            "units": {"enum": ["mm", "cm", "m", "in"]},
            "kind": {"enum": ["solid", "flow"]},
            "wall": {"type": "number", "exclusiveMinimum": 0},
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
