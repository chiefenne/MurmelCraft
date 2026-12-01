//! The tools of the geometries drawn with the results
//! ([`murmel_engine::geometry`], plan "Geometries, transparency and
//! surface values", 2026-12-01): `geometry.set` and `geometry.list`.
//! Stage 1 has the case's geometry (`geometry:case`, also `mesh`) only.

use murmel_engine::Session;
use murmel_engine::extract::MeshLook;
use murmel_engine::geometry::CASE;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::tools::{display_json, need_mesh, object, parse};
use crate::{Diagnostic, Run};

/// The geometries with their ids, eyes and looks.
pub(crate) fn geometries_json(s: &Session) -> Value {
    let Some(m) = &s.mesh else {
        return json!([]);
    };
    let d = &s.display;
    let g = &d.geometry;
    json!([{
        "id": format!("geometry:{CASE}"),
        "name": m.path.file_name().map(|n| n.to_string_lossy().into_owned()),
        "case": true,
        "shown": g.shown,
        "look": d.geometry_look(),
        "look_set": g.switched,
        "look_on_results": d.mesh_look,
        "opacity": g.opacity,
        "cells": m.mesh.cell_count(),
        "faces": m.mesh.boundary.len(),
    }])
}

/// The geometry an input names: `case`, `geometry:case` or `mesh`
/// (left out: the case's).
fn named(id: Option<&str>) -> Result<(), Diagnostic> {
    match id {
        None => Ok(()),
        Some(i) if i == CASE || i == "mesh" || i == format!("geometry:{CASE}") => Ok(()),
        Some(i) => Err(Diagnostic::new(
            "GEOM001",
            format!("no geometry {i}; geometry.list names them (the case's is geometry:case)"),
        )),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GeometrySet {
    #[serde(default)]
    geometry: Option<String>,
    #[serde(default)]
    shown: Option<bool>,
    #[serde(default)]
    look: Option<MeshLook>,
    #[serde(default)]
    opacity: Option<f32>,
}

pub(crate) fn geometry_set(input: Value, s: &mut Session) -> Run {
    let i: GeometrySet = parse(input)?;
    need_mesh(s)?;
    named(i.geometry.as_deref())?;
    let d = &mut s.display;
    if let Some(on) = i.shown {
        d.geometry.shown = on;
    }
    if let Some(x) = i.opacity {
        d.geometry.opacity = murmel_engine::geometry::opacity(x);
    }
    if let Some(look) = i.look {
        d.geometry.look = look;
        // Chosen by you: the first results no longer change it.
        d.geometry.switched = true;
        // While results show, it is also the look results ask for, so
        // saving the view as default keeps it.
        if d.extracts_shown() {
            d.mesh_look = look;
        }
    }
    s.redraw();
    let mut out = display_json(s);
    out["geometries"] = geometries_json(s);
    Ok(out)
}

pub(crate) fn geometry_list(input: Value, s: &mut Session) -> Run {
    let _: Empty = parse(input)?;
    Ok(json!({ "geometries": geometries_json(s) }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Empty {}

pub(crate) fn geometry_set_schema() -> Value {
    object(
        json!({
            "geometry": {"type": "string"},
            "shown": {"type": "boolean"},
            "look": {"enum": ["see_through", "outline", "faces"]},
            "opacity": {"type": "number", "minimum": 0.05, "maximum": 1.0},
        }),
        &[],
    )
}

pub(crate) fn geometry_list_schema() -> Value {
    object(json!({}), &[])
}
