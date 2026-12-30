//! The tools of the geometries drawn with the results
//! ([`murmel_engine::geometry`], plan "Geometries, transparency and
//! surface values", 2026-12-01): `geometry.set`, `geometry.list`,
//! `geometry.add` and `geometry.remove`. The case's geometry is
//! `geometry:case` (also `mesh`); geometries added beside it (stage 4,
//! display only) are `geometry:1` on.

use std::path::PathBuf;

use murmel_engine::extract::MeshLook;
use murmel_engine::geometry::{Added, CASE, MAX_ADDED};
use murmel_engine::mesh_surface::{SURFACE, SurfaceLines, SurfacePaint};
use murmel_engine::{Item, Session};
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
    let mut all = vec![json!({
        "id": format!("geometry:{CASE}"),
        "name": m.path.file_name().map(|n| n.to_string_lossy().into_owned()),
        "case": true,
        "shown": g.shown,
        "look": d.geometry.look_now(d.extracts_shown(), d.mesh_look),
        "look_set": g.switched,
        "look_on_results": d.mesh_look,
        "opacity": g.opacity,
        "cells": m.mesh.cell_count(),
        "faces": m.mesh.boundary.len(),
    })];
    all.extend((0..d.added.len()).map(|k| added_json(s, k)));
    if !d.surface_model {
        all.push(surface_json(s));
    }
    json!(all)
}

/// The surface of the volume mesh as the result lists it.
pub(crate) fn surface_json(s: &Session) -> Value {
    let d = &s.display;
    let g = &d.mesh_surface;
    json!({
        "id": format!("geometry:{SURFACE}"),
        "case": true,
        "shown": d.mesh_surface_on(),
        "look": g.look,
        "look_set": g.switched,
        "opacity": g.opacity,
        "lines": g.lines,
        "outer_only": g.outer_only,
        "color": g.color,
        "outside": d.mesh_surface_color(&s.tokens).hex(),
        "inside": d.inside_color(&s.tokens, Item::MeshSurface).hex(),
        "faces": s.mesh.as_ref().filter(|_| d.mesh_surface_on()).map(|m| m.surface.faces),
    })
}

/// Added geometry `k` as the result lists it.
pub(crate) fn added_json(s: &Session, k: usize) -> Value {
    let Some(g) = s.display.added.get(k) else {
        return Value::Null;
    };
    let shape = g.shape.as_ref().map(|x| &x.0);
    json!({
        "id": format!("geometry:{}", k + 1),
        "name": g.name(),
        "file": g.path,
        "case": false,
        "shown": g.shown,
        "look": g.look,
        "opacity": g.opacity,
        "scenery": g.scenery,
        "scale": g.scale,
        "cells": shape.map(|x| x.cells),
        "faces": shape.map(|x| x.faces),
        "triangles": shape.map(|x| x.triangles.len()),
        "feature_edges": shape.map(|x| x.features.len()),
        "bounds": shape.filter(|x| !x.bounds.is_empty()).map(|x| [x.bounds.min, x.bounds.max]),
    })
}

/// Which geometry an input names.
#[derive(Clone, Copy, PartialEq)]
enum Which {
    Case,
    Surface,
    Added(usize),
}

/// The geometry an input names: `case`, `geometry:case` or `mesh` for
/// the case's, `geometry:<n>` (or `<n>`) for an added one (left out:
/// the case's).
fn named(s: &Session, id: Option<&str>) -> Result<Which, Diagnostic> {
    let Some(i) = id else {
        return Ok(Which::Case);
    };
    if i == CASE || i == "mesh" || i == format!("geometry:{CASE}") {
        return Ok(Which::Case);
    }
    if i == SURFACE || i == format!("geometry:{SURFACE}") {
        return Ok(Which::Surface);
    }
    let n = i
        .strip_prefix("geometry:")
        .unwrap_or(i)
        .parse::<usize>()
        .ok();
    match n {
        Some(n) if n >= 1 && n <= s.display.added.len() => Ok(Which::Added(n - 1)),
        _ => Err(Diagnostic::new(
            "GEOM001",
            format!(
                "no geometry {i}; geometry.list names them (the case's is geometry:case, its surface geometry:surface, {} added: geometry:1 on)",
                s.display.added.len()
            ),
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
    #[serde(default)]
    scenery: Option<bool>,
    #[serde(default)]
    scale: Option<f64>,
}

pub(crate) fn geometry_set(input: Value, s: &mut Session) -> Run {
    let i: GeometrySet = parse(input)?;
    let which = named(s, i.geometry.as_deref())?;
    // Only the case's own geometry is the mesh's.
    if which == Which::Case {
        need_mesh(s)?;
    }
    if which == Which::Surface {
        if i.scale.is_some() || i.scenery.is_some() {
            return Err(Diagnostic::new(
                "GEOM004",
                "the mesh's surface is the model: it keeps its size and is no scenery",
            ));
        }
        return set_surface(
            s,
            SurfaceInput {
                shown: i.shown,
                look: i.look,
                opacity: i.opacity,
                ..Default::default()
            },
        );
    }
    let scale = scale_of(i.scale)?;
    let d = &mut s.display;
    if let Which::Added(k) = which {
        let g = &mut d.added[k];
        if let Some(on) = i.shown {
            g.shown = on;
        }
        if let Some(x) = i.opacity {
            g.opacity = murmel_engine::geometry::opacity(x);
        }
        if let Some(look) = i.look {
            g.look = look;
        }
        if let Some(on) = i.scenery {
            g.scenery = on;
        }
        if let Some(x) = scale {
            g.set_scale(x);
        }
        return done(s);
    }
    if scale.is_some() {
        return Err(Diagnostic::new(
            "GEOM004",
            "the case's geometry keeps the size of its mesh",
        ));
    }
    if i.scenery == Some(true) {
        return Err(Diagnostic::new(
            "GEOM004",
            "the case's geometry is the model, not scenery",
        ));
    }
    if let Some(on) = i.shown {
        d.show_mesh(on);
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
    done(s)
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct SurfaceInput {
    /// The surface for the mesh, or the mesh for the surface.
    #[serde(default)]
    toggle: bool,
    #[serde(default)]
    shown: Option<bool>,
    #[serde(default)]
    look: Option<MeshLook>,
    #[serde(default)]
    opacity: Option<f32>,
    #[serde(default)]
    lines: Option<SurfaceLines>,
    #[serde(default)]
    outer_only: Option<bool>,
    #[serde(default)]
    color: Option<SurfacePaint>,
}

/// `geometry.surface`: the surface of the volume mesh.
pub(crate) fn geometry_surface(input: Value, s: &mut Session) -> Run {
    let i: SurfaceInput = parse(input)?;
    set_surface(s, i)
}

fn set_surface(s: &mut Session, i: SurfaceInput) -> Run {
    need_mesh(s)?;
    let d = &mut s.display;
    if d.surface_model {
        return Err(Diagnostic::new(
            "GEOM008",
            "the open model is a surface already (an STL or STEP file): only a volume mesh has another",
        ));
    }
    if i.toggle {
        if d.mesh_surface_on() {
            d.show_mesh(true);
        } else {
            d.show_mesh_surface(true);
        }
    }
    if let Some(on) = i.shown {
        d.show_mesh_surface(on);
    }
    let g = &mut d.mesh_surface;
    if let Some(x) = i.opacity {
        g.opacity = murmel_engine::geometry::opacity(x);
    }
    if let Some(look) = i.look {
        g.look = look;
        // Chosen by you: the first results no longer change it.
        g.switched = true;
    }
    if let Some(x) = i.lines {
        g.lines = x;
    }
    if let Some(x) = i.outer_only {
        g.outer_only = x;
    }
    if let Some(x) = i.color {
        g.color = x;
    }
    done(s)
}

/// The scale asked for, checked (GEOM007).
fn scale_of(scale: Option<f64>) -> Result<Option<f64>, Diagnostic> {
    match scale {
        Some(x) if !murmel_engine::geometry::scale_ok(x) => Err(Diagnostic::new(
            "GEOM007",
            format!("a scale of {x} is not between 1e-9 and 1e9"),
        )),
        x => Ok(x),
    }
}

fn done(s: &mut Session) -> Run {
    s.redraw();
    let mut out = display_json(s);
    out["geometries"] = geometries_json(s);
    Ok(out)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GeometryAdd {
    path: PathBuf,
    #[serde(default)]
    look: Option<MeshLook>,
    #[serde(default)]
    opacity: Option<f32>,
    #[serde(default)]
    scenery: bool,
    #[serde(default)]
    scale: Option<f64>,
    #[serde(default)]
    resolution: Option<crate::step::ResolutionIn>,
    #[serde(default)]
    fit: bool,
}

pub(crate) fn geometry_add(input: Value, s: &mut Session) -> Run {
    let i: GeometryAdd = parse(input)?;
    if s.display.added.len() >= MAX_ADDED {
        return Err(Diagnostic::new(
            "GEOM002",
            format!("{MAX_ADDED} added geometries are the most; geometry.remove takes one away"),
        ));
    }
    let scale = scale_of(i.scale)?;
    let resolution = i
        .resolution
        .map_or_else(|| s.default_resolution(), Into::into);
    let shape = murmel_engine::geometry::read_shape_at(&i.path, resolution)
        .map_err(|e| Diagnostic::new(e.code, format!("{}: {}", i.path.display(), e.message)))?;
    if shape.triangles.is_empty() {
        return Err(Diagnostic::new(
            "GEOM003",
            format!("{} has no boundary faces to draw", i.path.display()),
        ));
    }
    let missing = shape.missing.clone();
    let mut g = Added::new(i.path, shape);
    let Some(shape) = g.shape.as_ref().map(|x| x.0.clone()) else {
        return Err(Diagnostic::new("GEOM003", "nothing to draw"));
    };
    g.scenery = i.scenery;
    if murmel_engine::geometry::is_step(&g.path) {
        g.resolution = resolution;
    }
    // Left out, the factor follows from the units: an STL in millimetres
    // beside a mesh in metres gets 0.001.
    let own = s.own_scale(&shape);
    g.set_scale(scale.unwrap_or(own.scale));
    if let Some(look) = i.look {
        g.look = look;
    }
    if let Some(x) = i.opacity {
        g.opacity = murmel_engine::geometry::opacity(x);
    }
    let first = !s.has_scene();
    s.display.added.push(g);
    let k = s.display.added.len() - 1;
    let mut out = done(s)?;
    // The first thing there is comes into view.
    if first || i.fit {
        s.fit();
    }
    out["added"] = added_json(s, k);
    out["warnings"] = match missing {
        Some(m) => {
            json!([Diagnostic::new(
                "GEOM006",
                format!("{}: {m}", s.display.added[k].name())
            )])
        }
        None => json!([]),
    };
    Ok(out)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GeometryRemove {
    #[serde(default)]
    geometry: Option<String>,
    #[serde(default)]
    all: bool,
}

pub(crate) fn geometry_remove(input: Value, s: &mut Session) -> Run {
    let i: GeometryRemove = parse(input)?;
    if i.all {
        while !s.display.added.is_empty() {
            s.display.remove_added(s.display.added.len() - 1);
        }
        return done(s);
    }
    // Left out: the one selected last, else the one added last.
    let which = match i.geometry.as_deref() {
        Some(id) => named(s, Some(id))?,
        None => match current(s) {
            Some(k) => Which::Added(k),
            None => {
                return Err(Diagnostic::new("GEOM001", "no added geometry to remove"));
            }
        },
    };
    match which {
        Which::Added(k) => {
            s.display.remove_added(k);
            done(s)
        }
        Which::Case | Which::Surface => Err(Diagnostic::new(
            "GEOM004",
            "the case's geometry stays with its mesh; hide it with geometry.set shown false",
        )),
    }
}

/// The added geometry selected last, else the one added last.
pub(crate) fn current(s: &Session) -> Option<usize> {
    let d = &s.display;
    d.selection
        .iter()
        .rev()
        .find_map(|&i| match i {
            Item::Geometry(k) if (k as usize) < d.added.len() => Some(k as usize),
            _ => None,
        })
        .or_else(|| d.added.len().checked_sub(1))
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
            "scenery": {"type": "boolean"},
            "scale": {"type": "number", "exclusiveMinimum": 0},
        }),
        &[],
    )
}

pub(crate) fn geometry_surface_schema() -> Value {
    object(
        json!({
            "toggle": {"type": "boolean"},
            "shown": {"type": "boolean"},
            "look": {"enum": ["see_through", "outline", "faces"]},
            "opacity": {"type": "number", "minimum": 0.05, "maximum": 1.0},
            "lines": {"enum": ["none", "features", "mesh"]},
            "outer_only": {"type": "boolean"},
            "color": {"enum": ["solid", "patch"]},
        }),
        &[],
    )
}

pub(crate) fn geometry_add_schema() -> Value {
    object(
        json!({
            "path": {"type": "string"},
            "look": {"enum": ["see_through", "outline", "faces"]},
            "opacity": {"type": "number", "minimum": 0.05, "maximum": 1.0},
            "scenery": {"type": "boolean"},
            "scale": {"type": "number", "exclusiveMinimum": 0},
            "resolution": crate::step::resolution_schema("how finely the faces of a STEP file are cut into triangles, as in mesh.open"),
            "fit": {"type": "boolean"},
        }),
        &["path"],
    )
}

pub(crate) fn geometry_remove_schema() -> Value {
    object(
        json!({
            "geometry": {"type": "string"},
            "all": {"type": "boolean"},
        }),
        &[],
    )
}

pub(crate) fn geometry_list_schema() -> Value {
    object(json!({}), &[])
}
