//! The `patch.*` tools: the boundary patches of a surface model (an STL
//! or a MurmelCraft surface file), on the engine's patch editor
//! (`murmel_engine::patches`). The selections take a seed as
//! `{"facet": n}`, `{"point": [x, y, z]}` or `{"ndc": [x, y]}`, so a
//! script and a click in the window call the same tool. The field names
//! are KoflCraft's where the operation is the same (`patch.*` of `kofl`),
//! so an agent that knows one knows the other.

use std::path::{Path, PathBuf};

use murmel_engine::patches::{
    self, Editor, PatchMap, PlaneRule, REST_NAME, Seed, Table, next_name, plane_fill,
};
use murmel_engine::{Item, Rgb, Session};
use murmel_mesh::flow_space::PART_KEY;
use murmel_mesh::step::Resolution;
use murmel_mesh::units::Units;
use murmel_mesh::{FileHash, Mesh, MeshError, PatchRole};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::tools::{need_mesh, object, parse};
use crate::{Diagnostic, Run};

fn diag(e: MeshError) -> Diagnostic {
    Diagnostic::new(e.code, e.message)
}

/// The role named, as `PatchRole` reads it, but refusing a name that is
/// no role (TOOL002).
fn role(name: &str) -> Result<PatchRole, Diagnostic> {
    PatchRole::ALL
        .into_iter()
        .find(|r| r.name() == name)
        .ok_or_else(|| {
            Diagnostic::new(
                "TOOL002",
                format!(
                    "role {name:?} is none of wall, inlet, outlet, symmetry, interface, unspecified"
                ),
            )
        })
}

fn role_opt(name: &Option<String>) -> Result<Option<PatchRole>, Diagnostic> {
    name.as_deref().map(role).transpose()
}

fn role_schema() -> Value {
    json!({"type": "string", "enum": PatchRole::ALL.map(PatchRole::name)})
}

fn seed_schema() -> Value {
    json!({
        "description": "where the selection starts: a facet by its index in the file, the facet nearest a point, or the facet under a screen point (-1..1, y up, as inspect.at)",
        "oneOf": [
            object(json!({"facet": {"type": "integer", "minimum": 0}}), &["facet"]),
            object(json!({"point": {"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3}}), &["point"]),
            object(json!({"ndc": {"type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2}}), &["ndc"]),
        ]
    })
}

fn names_schema() -> Value {
    json!({"type": "array", "items": {"type": "string"}})
}

/// The patches now, short: name, role and facets.
fn table_json(t: &Table) -> Value {
    let counts = t.counts();
    json!(
        t.patches
            .iter()
            .zip(counts)
            .map(|(p, n)| json!({"name": p.name, "role": p.role, "facets": n}))
            .collect::<Vec<_>>()
    )
}

/// What an edit did, the patches after it and the steps to undo.
fn edit_json(s: &Session, c: &patches::Change) -> Value {
    let e = s.patches.as_ref();
    json!({
        "change": c,
        "patches": e.map(|e| table_json(&e.table)),
        "undo": e.map_or(0, |e| e.undo_steps().len()),
    })
}

/// Run an edit on the editor, then show its table.
fn edit(s: &mut Session, f: impl FnOnce(&mut Editor) -> Result<patches::Change, MeshError>) -> Run {
    need_mesh(s)?;
    let e = s.patch_editor().map_err(diag)?;
    let before = e.table.clone();
    let c = f(e).map_err(diag)?;
    s.show_patches(&before);
    Ok(edit_json(s, &c))
}

// ---- patch.list -----------------------------------------------------------

pub(crate) fn patch_list(_: Value, s: &mut Session) -> Run {
    need_mesh(s)?;
    let Some((table, facets)) = s.patch_table() else {
        return Err(Diagnostic::new("VIEW001", "no mesh is open"));
    };
    let Some(m) = &s.mesh else {
        return Err(Diagnostic::new("VIEW001", "no mesh is open"));
    };
    let stats = patches::stats(&m.mesh, &facets, &table);
    let unassigned = stats
        .iter()
        .filter(|p| p.role == PatchRole::Unspecified)
        .map(|p| p.facets)
        .sum::<usize>();
    Ok(json!({
        "editable": patches::editable(m),
        "facets": table.facet_patch.len(),
        "area": facets.areas.iter().sum::<f64>(),
        "extent": facets.extent,
        "every_facet_in_one_patch": true,
        "without_role": unassigned,
        "source_sha256": source_mark(&m.mesh),
        "undo": s.patches.as_ref().map_or(0, |e| e.undo_steps().len()),
        "patches": stats,
    }))
}

// ---- patch.at --------------------------------------------------------------

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AtInput {
    seed: Seed,
}

pub(crate) fn at_schema() -> Value {
    object(json!({"seed": seed_schema()}), &["seed"])
}

/// The facet a seed names: its index, corners, normal, area and patch
/// (the window's hover outline, before the plane preview).
pub(crate) fn patch_at(input: Value, s: &mut Session) -> Run {
    let i: AtInput = parse(input)?;
    need_mesh(s)?;
    let f = s.seed_facet(i.seed).map_err(diag)?;
    let Some((table, facets)) = s.patch_table() else {
        return Err(Diagnostic::new("VIEW001", "no mesh is open"));
    };
    let Some(m) = &s.mesh else {
        return Err(Diagnostic::new("VIEW001", "no mesh is open"));
    };
    let corners: Vec<[f64; 3]> = m
        .mesh
        .boundary
        .get(f)
        .iter()
        .map(|&p| m.mesh.points[p as usize])
        .collect();
    let p = &table.patches[table.facet_patch[f] as usize];
    Ok(json!({
        "facet": f,
        "corners": corners,
        "normal": facets.normals[f].to_array(),
        "area": facets.areas[f],
        "patch": p.name,
        "role": p.role,
        "editable": patches::editable(m),
    }))
}

// ---- selections ---------------------------------------------------------------
//
// Each selection is a picker: its own input (without name and role),
// parsed strictly, giving the facets it takes, the seed facet if any and
// the rule it used. patch.preview runs any of them by name; the edit
// tools move what they take into a patch.

type Picked = (Vec<usize>, Option<usize>, Value);
type Picker = fn(&Session, Value, &Table, &patches::Facets) -> Result<Picked, Diagnostic>;

/// A selection's name in `patch.preview`, its picker and its schema.
type PickerEntry = (&'static str, Picker, fn() -> Value);

/// The selection tools by the name patch.preview takes (`tool`).
const PICKERS: &[PickerEntry] = &[
    ("select_plane", plane_pick, plane_props),
    ("grow", grow_pick, grow_props),
    ("select_normal", normal_pick, normal_props),
    ("select_box", box_pick, box_props),
    ("brush", brush_pick, brush_props),
];

fn picker(tool: &str) -> Result<Picker, Diagnostic> {
    PICKERS
        .iter()
        .find(|(n, _, _)| *n == tool)
        .map(|(_, p, _)| *p)
        .ok_or_else(|| {
            Diagnostic::new(
                "TOOL002",
                format!(
                    "tool {tool:?} is none of select_plane, grow, select_normal, select_box, brush"
                ),
            )
        })
}

fn vec3_schema() -> Value {
    json!({"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3})
}

fn vec2_schema() -> Value {
    json!({"type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2})
}

fn mesh_of(s: &Session) -> Result<&murmel_engine::OpenMesh, Diagnostic> {
    s.mesh
        .as_ref()
        .ok_or_else(|| Diagnostic::new("VIEW001", "no mesh is open"))
}

// -- plane --

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PlaneGiven {
    point: [f64; 3],
    normal: [f64; 3],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PlaneInput {
    seed: Option<Seed>,
    plane: Option<PlaneGiven>,
    angle_deg: Option<f64>,
    tolerance: Option<f64>,
    connected: Option<bool>,
    within: Option<Vec<String>>,
}

fn plane_props() -> Value {
    json!({
        "seed": seed_schema(),
        "plane": object(json!({"point": vec3_schema(), "normal": vec3_schema()}), &["point", "normal"]),
        "angle_deg": {"type": "number", "minimum": 0, "maximum": patches::MAX_PLANE_ANGLE_DEG, "description": "largest angle between a facet's normal and the seed's (default 1)"},
        "tolerance": {"type": "number", "minimum": 0, "description": "largest distance of a corner from the plane, model units (default 1e-5 of the model's longest side from a seed, 1e-6 for a plane given)"},
        "connected": {"type": "boolean", "description": "only facets reached from the seed across shared edges (default true; a plane given takes every facet on it)"},
        "within": names_schema(),
    })
}

/// The facets a plane pick takes, the seed facet (none for a plane
/// given) and the rule.
fn plane_pick(
    s: &Session,
    input: Value,
    table: &Table,
    facets: &patches::Facets,
) -> Result<Picked, Diagnostic> {
    let i: PlaneInput = parse(input)?;
    let m = mesh_of(s)?;
    let allowed = table.allowed(i.within.as_deref()).map_err(diag)?;
    match (&i.seed, &i.plane) {
        (Some(seed), None) => {
            let f = s.seed_facet(*seed).map_err(diag)?;
            let rule =
                PlaneRule::new(facets, i.angle_deg, i.tolerance, i.connected).map_err(diag)?;
            let picked = plane_fill(&m.mesh, facets, f, &rule, &allowed);
            Ok((picked, Some(f), json!(rule)))
        }
        (None, Some(p)) => {
            if i.angle_deg.is_some() || i.connected.is_some() {
                return Err(Diagnostic::new(
                    "PATCH007",
                    "a plane given takes every facet on it: angle_deg and connected go with a seed",
                ));
            }
            let picked =
                patches::on_plane(&m.mesh, facets, p.point, p.normal, i.tolerance, &allowed)
                    .map_err(diag)?;
            let tol = i
                .tolerance
                .unwrap_or(patches::RELATIVE_PLANE_TOLERANCE * facets.extent);
            Ok((picked, None, json!({"tolerance": tol})))
        }
        _ => Err(Diagnostic::new(
            "PATCH007",
            "give either seed (a plane pick from a facet) or plane (a point and a normal)",
        )),
    }
}

// -- smooth grow --

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GrowInput {
    seed: Seed,
    feature_angle_deg: Option<f64>,
    keep_named: Option<bool>,
    within: Option<Vec<String>>,
}

fn grow_props() -> Value {
    json!({
        "seed": seed_schema(),
        "feature_angle_deg": {"type": "number", "minimum": 0, "maximum": patches::MAX_GROW_ANGLE_DEG, "description": "largest angle between the normals of two facets sharing an edge: the grow crosses gentler edges and stops at sharper ones (default 30)"},
        "keep_named": {"type": "boolean", "description": "leave the facets of patches with a role (inlet, outlet, wall, symmetry, interface) alone, except the seed's own patch (default true)"},
        "within": names_schema(),
    })
}

/// The smooth grow from the seed: across edges gentler than the feature
/// angle, keeping out of the patches already named (the maintainer's
/// card of 2026-11-29).
fn grow_pick(
    s: &Session,
    input: Value,
    table: &Table,
    facets: &patches::Facets,
) -> Result<Picked, Diagnostic> {
    let i: GrowInput = parse(input)?;
    let f = s.seed_facet(i.seed).map_err(diag)?;
    let rule = patches::GrowRule::new(i.feature_angle_deg).map_err(diag)?;
    let mut allowed = table.allowed(i.within.as_deref()).map_err(diag)?;
    let keep = i.keep_named.unwrap_or(true);
    if keep {
        let own = table.facet_patch[f];
        for (k, a) in allowed.iter_mut().enumerate() {
            let p = table.facet_patch[k];
            if p != own && table.patches[p as usize].role != PatchRole::Unspecified {
                *a = false;
            }
        }
    }
    let picked = patches::grow(facets, f, &rule, &allowed);
    Ok((
        picked,
        Some(f),
        json!({"feature_angle_deg": rule.feature_angle_deg, "keep_named": keep}),
    ))
}

// -- by normal --

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NormalInput {
    seed: Option<Seed>,
    direction: Option<[f64; 3]>,
    max_angle_deg: Option<f64>,
    connected: Option<bool>,
    within: Option<Vec<String>>,
}

fn normal_props() -> Value {
    json!({
        "seed": seed_schema(),
        "direction": vec3_schema(),
        "max_angle_deg": {"type": "number", "minimum": 0, "maximum": 180, "description": "largest angle between a facet's normal and the direction (default 10)"},
        "connected": {"type": "boolean", "description": "only facets connected to the seed across shared edges (default true with a seed; needs a seed)"},
        "within": names_schema(),
    })
}

/// The facets facing a direction: the one given, else the seed's normal;
/// connected to the seed unless `connected` is false.
fn normal_pick(
    s: &Session,
    input: Value,
    table: &Table,
    facets: &patches::Facets,
) -> Result<Picked, Diagnostic> {
    let i: NormalInput = parse(input)?;
    let allowed = table.allowed(i.within.as_deref()).map_err(diag)?;
    let seed = i.seed.map(|x| s.seed_facet(x)).transpose().map_err(diag)?;
    let direction = match (i.direction, seed) {
        (Some(d), _) => d,
        (None, Some(f)) => facets.normals[f].to_array(),
        (None, None) => {
            return Err(Diagnostic::new(
                "PATCH007",
                "give a direction, a seed (its normal is the direction), or both",
            ));
        }
    };
    let connected = i.connected.unwrap_or(seed.is_some());
    if connected && seed.is_none() {
        return Err(Diagnostic::new(
            "PATCH007",
            "connected needs a seed to start from",
        ));
    }
    let from = if connected { seed } else { None };
    let picked =
        patches::by_normal(facets, direction, i.max_angle_deg, from, &allowed).map_err(diag)?;
    Ok((
        picked,
        seed,
        json!({
            "direction": direction,
            "max_angle_deg": i.max_angle_deg.unwrap_or(patches::NORMAL_ANGLE_DEG),
            "connected": connected,
        }),
    ))
}

// -- box --

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BoxInput {
    min: Option<[f64; 3]>,
    max: Option<[f64; 3]>,
    all_corners: Option<bool>,
    from_ndc: Option<[f64; 2]>,
    to_ndc: Option<[f64; 2]>,
    visible_only: Option<bool>,
    within: Option<Vec<String>>,
}

fn box_props() -> Value {
    json!({
        "min": vec3_schema(),
        "max": vec3_schema(),
        "all_corners": {"type": "boolean", "description": "a facet needs every corner in the box, not only its centroid (default false)"},
        "from_ndc": vec2_schema(),
        "to_ndc": vec2_schema(),
        "visible_only": {"type": "boolean", "description": "on screen: only facets seen, not those behind another face (default true)"},
        "within": names_schema(),
    })
}

/// The facets in a box of the model (`min`, `max`), or in a rectangle of
/// the screen (`from_ndc`, `to_ndc`: corners, -1..1, y up) facing the
/// camera.
fn box_pick(
    s: &Session,
    input: Value,
    table: &Table,
    facets: &patches::Facets,
) -> Result<Picked, Diagnostic> {
    let i: BoxInput = parse(input)?;
    let allowed = table.allowed(i.within.as_deref()).map_err(diag)?;
    match (i.min, i.max, i.from_ndc, i.to_ndc) {
        (Some(lo), Some(hi), None, None) => {
            if i.visible_only.is_some() {
                return Err(Diagnostic::new(
                    "PATCH007",
                    "visible_only goes with a screen rectangle (from_ndc, to_ndc)",
                ));
            }
            let m = mesh_of(s)?;
            let all = i.all_corners.unwrap_or(false);
            let picked = patches::in_box(&m.mesh, facets, lo, hi, all, &allowed).map_err(diag)?;
            Ok((
                picked,
                None,
                json!({"min": lo, "max": hi, "all_corners": all}),
            ))
        }
        (None, None, Some(a), Some(b)) => {
            if i.all_corners.is_some() {
                return Err(Diagnostic::new(
                    "PATCH007",
                    "all_corners goes with a box of the model (min, max)",
                ));
            }
            if !a.iter().chain(&b).all(|v| v.is_finite()) {
                return Err(Diagnostic::new("PATCH007", "the corners must be finite"));
            }
            let (lo, hi) = (
                [a[0].min(b[0]), a[1].min(b[1])],
                [a[0].max(b[0]), a[1].max(b[1])],
            );
            let visible = i.visible_only.unwrap_or(true);
            let picked = s
                .on_screen(
                    |p| p[0] >= lo[0] && p[0] <= hi[0] && p[1] >= lo[1] && p[1] <= hi[1],
                    visible,
                )
                .map_err(diag)?
                .into_iter()
                .filter(|&f| allowed[f])
                .collect();
            Ok((
                picked,
                None,
                json!({"from_ndc": a, "to_ndc": b, "visible_only": visible}),
            ))
        }
        _ => Err(Diagnostic::new(
            "PATCH007",
            "give either min and max (a box of the model) or from_ndc and to_ndc (a rectangle of the screen)",
        )),
    }
}

// -- brush --

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BrushInput {
    stroke: Vec<[f64; 2]>,
    radius_px: Option<f64>,
    visible_only: Option<bool>,
    within: Option<Vec<String>>,
}

fn brush_props() -> Value {
    json!({
        "stroke": {"type": "array", "items": vec2_schema(), "minItems": 1, "description": "the screen points of the stroke, -1..1, y up"},
        "radius_px": {"type": "number", "exclusiveMinimum": 0, "description": "the brush radius in screen pixels (default 12)"},
        "visible_only": {"type": "boolean", "description": "only facets seen, not those behind another face (default true)"},
        "within": names_schema(),
    })
}

/// The facets facing the camera whose centroid is on screen within the
/// brush radius of a point of the stroke.
fn brush_pick(
    s: &Session,
    input: Value,
    table: &Table,
    _: &patches::Facets,
) -> Result<Picked, Diagnostic> {
    let i: BrushInput = parse(input)?;
    let r = i.radius_px.unwrap_or(patches::BRUSH_PX);
    if !r.is_finite() || r <= 0.0 || i.stroke.is_empty() {
        return Err(Diagnostic::new(
            "PATCH007",
            "the brush needs a stroke of at least one point and a radius above 0",
        ));
    }
    if !i.stroke.iter().flatten().all(|v| v.is_finite()) {
        return Err(Diagnostic::new(
            "PATCH007",
            "the stroke's points must be finite",
        ));
    }
    let allowed = table.allowed(i.within.as_deref()).map_err(diag)?;
    let [w, h] = s.viewport;
    let (hx, hy) = (w.max(1.0) / 2.0, h.max(1.0) / 2.0);
    let stroke = i.stroke.clone();
    let near = |p: [f64; 2]| {
        stroke.iter().any(|q| {
            let (dx, dy) = ((p[0] - q[0]) * hx, (p[1] - q[1]) * hy);
            dx * dx + dy * dy <= r * r
        })
    };
    let visible = i.visible_only.unwrap_or(true);
    let picked = s
        .on_screen(near, visible)
        .map_err(diag)?
        .into_iter()
        .filter(|&f| allowed[f])
        .collect();
    Ok((
        picked,
        None,
        json!({"points": i.stroke.len(), "radius_px": r, "visible_only": visible}),
    ))
}

// -- the tools --

/// The input without `keys`, which go to the caller.
fn split(mut input: Value, keys: &[&str]) -> (Value, Vec<Option<Value>>) {
    let taken = keys
        .iter()
        .map(|k| input.as_object_mut().and_then(|o| o.remove(*k)))
        .collect();
    (input, taken)
}

fn with_edit_fields(mut props: Value) -> Value {
    props["name"] = json!({"type": "string", "description": "the patch the facets go to, made when new (default: the next free name of the role: inlet, inlet_2, ...)"});
    props["role"] = role_schema();
    props
}

pub(crate) fn preview_schema() -> Value {
    let mut props = json!({
        "tool": {"type": "string", "enum": PICKERS.iter().map(|(n, _, _)| *n).collect::<Vec<_>>(), "description": "the selection previewed (default select_plane); the other fields are its own"},
        "limit": {"type": "integer", "minimum": 0, "description": "the most facet indices listed (default 100000)"},
    });
    for (_, _, p) in PICKERS {
        if let (Some(all), Value::Object(more)) = (props.as_object_mut(), p()) {
            for (k, v) in more {
                all.entry(k).or_insert(v);
            }
        }
    }
    object(props, &[])
}

pub(crate) fn select_plane_schema() -> Value {
    object(with_edit_fields(plane_props()), &[])
}

pub(crate) fn grow_schema() -> Value {
    object(with_edit_fields(grow_props()), &["seed"])
}

pub(crate) fn select_normal_schema() -> Value {
    object(with_edit_fields(normal_props()), &[])
}

pub(crate) fn select_box_schema() -> Value {
    object(with_edit_fields(box_props()), &[])
}

pub(crate) fn brush_schema() -> Value {
    object(with_edit_fields(brush_props()), &["stroke"])
}

pub(crate) fn patch_preview(input: Value, s: &mut Session) -> Run {
    let (rest, taken) = split(input, &["tool", "limit", "name", "role"]);
    if taken[2].is_some() || taken[3].is_some() {
        return Err(Diagnostic::new(
            "TOOL002",
            "patch.preview changes nothing: name and role go to the selection tools",
        ));
    }
    let tool = match &taken[0] {
        Some(t) => t
            .as_str()
            .ok_or_else(|| Diagnostic::new("TOOL002", "tool must be a string"))?
            .to_string(),
        None => "select_plane".to_string(),
    };
    let limit = match &taken[1] {
        Some(l) => l
            .as_u64()
            .ok_or_else(|| Diagnostic::new("TOOL002", "limit must be a whole number"))?
            as usize,
        None => 100_000,
    };
    let pick = picker(&tool)?;
    need_mesh(s)?;
    let Some((table, facets)) = s.patch_table() else {
        return Err(Diagnostic::new("VIEW001", "no mesh is open"));
    };
    let (picked, seed, rule) = pick(s, rest, &table, &facets)?;
    let area: f64 = picked.iter().map(|&f| facets.areas[f]).sum();
    let normal = seed.map(|f| facets.normals[f].to_array());
    // Where the facets come from.
    let mut from = vec![0usize; table.patches.len()];
    for &f in &picked {
        from[table.facet_patch[f] as usize] += 1;
    }
    Ok(json!({
        "tool": tool,
        "seed_facet": seed,
        "rule": rule,
        "count": picked.len(),
        "area": area,
        "normal": normal,
        "from": table.patches.iter().zip(from).filter(|(_, n)| *n > 0)
            .map(|(p, n)| json!({"name": p.name, "facets": n})).collect::<Vec<_>>(),
        "facets": &picked[..picked.len().min(limit)],
        "truncated": picked.len() > limit,
    }))
}

/// A selection tool: what `pick` takes goes to the patch `name` (made
/// when new, with `role`).
fn select(id: &'static str, pick: Picker, input: Value, s: &mut Session) -> Run {
    let (rest, taken) = split(input, &["name", "role", "limit"]);
    if taken[2].is_some() {
        return Err(Diagnostic::new("TOOL002", "limit goes with patch.preview"));
    }
    let name: Option<String> = taken[0].clone().map(parse).transpose()?;
    let role_name: Option<String> = taken[1].clone().map(parse).transpose()?;
    need_mesh(s)?;
    let role = role_opt(&role_name)?;
    s.patch_editor().map_err(diag)?;
    let Some((table, facets)) = s.patch_table() else {
        return Err(Diagnostic::new("VIEW001", "no mesh is open"));
    };
    let (picked, seed, _) = pick(s, rest, &table, &facets)?;
    let name = match name {
        Some(n) => n,
        None => next_name(&table.patches, role.unwrap_or(PatchRole::Unspecified)),
    };
    let mut out = edit(s, |e| e.select(id, &picked, &name, role))?;
    out["name"] = json!(name);
    out["seed_facet"] = json!(seed);
    out["area"] = json!(picked.iter().map(|&f| facets.areas[f]).sum::<f64>());
    Ok(out)
}

pub(crate) fn patch_select_plane(input: Value, s: &mut Session) -> Run {
    select("patch.select_plane", plane_pick, input, s)
}

pub(crate) fn patch_grow(input: Value, s: &mut Session) -> Run {
    select("patch.grow", grow_pick, input, s)
}

pub(crate) fn patch_select_normal(input: Value, s: &mut Session) -> Run {
    select("patch.select_normal", normal_pick, input, s)
}

pub(crate) fn patch_select_box(input: Value, s: &mut Session) -> Run {
    select("patch.select_box", box_pick, input, s)
}

pub(crate) fn patch_brush(input: Value, s: &mut Session) -> Run {
    select("patch.brush", brush_pick, input, s)
}

// ---- table edits ------------------------------------------------------------

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rename {
    from: String,
    to: String,
}

pub(crate) fn rename_schema() -> Value {
    object(
        json!({"from": {"type": "string"}, "to": {"type": "string"}}),
        &["from", "to"],
    )
}

pub(crate) fn patch_rename(input: Value, s: &mut Session) -> Run {
    let i: Rename = parse(input)?;
    edit(s, |e| e.rename(&i.from, &i.to))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SetRole {
    name: String,
    role: String,
}

pub(crate) fn set_role_schema() -> Value {
    object(
        json!({"name": {"type": "string"}, "role": role_schema()}),
        &["name", "role"],
    )
}

pub(crate) fn patch_set_role(input: Value, s: &mut Session) -> Run {
    let i: SetRole = parse(input)?;
    let r = role(&i.role)?;
    edit(s, |e| e.set_role(&i.name, r))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Merge {
    patches: Vec<String>,
    name: Option<String>,
    role: Option<String>,
}

pub(crate) fn merge_schema() -> Value {
    object(
        json!({
            "patches": names_schema(),
            "name": {"type": "string", "description": "the merged patch's name (default: the first's)"},
            "role": role_schema(),
        }),
        &["patches"],
    )
}

pub(crate) fn patch_merge(input: Value, s: &mut Session) -> Run {
    let i: Merge = parse(input)?;
    let r = role_opt(&i.role)?;
    edit(s, |e| e.merge(&i.patches, i.name.as_deref(), r))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Clear {
    name: Option<String>,
    #[serde(default)]
    all: bool,
}

pub(crate) fn clear_schema() -> Value {
    object(
        json!({
            "name": {"type": "string", "description": "the patch whose facets go back to the patch unassigned"},
            "all": {"type": "boolean", "description": "every patch: all facets go back to unassigned"},
        }),
        &[],
    )
}

pub(crate) fn patch_clear(input: Value, s: &mut Session) -> Run {
    let i: Clear = parse(input)?;
    let names = match (i.name, i.all) {
        (Some(n), false) => Some(vec![n]),
        (None, true) => None,
        _ => {
            return Err(Diagnostic::new(
                "PATCH007",
                "give either name (one patch) or all: true",
            ));
        }
    };
    edit(s, |e| e.clear(names.as_deref()))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rest {
    name: Option<String>,
    role: Option<String>,
    from: Option<Vec<String>>,
}

pub(crate) fn rest_schema() -> Value {
    object(
        json!({
            "name": {"type": "string", "description": "default walls"},
            "role": role_schema(),
            "from": names_schema(),
        }),
        &[],
    )
}

pub(crate) fn patch_rest(input: Value, s: &mut Session) -> Run {
    let i: Rest = parse(input)?;
    let name = i.name.unwrap_or_else(|| REST_NAME.to_string());
    let r = match role_opt(&i.role)? {
        Some(r) => r,
        None => match patches::role_from_name(&name) {
            PatchRole::Unspecified => PatchRole::Wall,
            r => r,
        },
    };
    edit(s, |e| e.rest(&name, r, i.from.as_deref()))
}

pub(crate) fn patch_undo(_: Value, s: &mut Session) -> Run {
    need_mesh(s)?;
    let e = s.patch_editor().map_err(diag)?;
    let before = e.table.clone();
    let tool = e.undo().map_err(diag)?;
    s.show_patches(&before);
    let e = s.patches.as_ref();
    Ok(json!({
        "undone": tool,
        "patches": e.map(|e| table_json(&e.table)),
        "undo": e.map_or(0, |e| e.undo_steps().len()),
    }))
}

// ---- files --------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PathIn {
    path: PathBuf,
}

pub(crate) fn path_schema() -> Value {
    object(json!({"path": {"type": "string"}}), &["path"])
}

/// The SHA-256 (hex) of the STL or STEP file the open model was read
/// from: the reader's record of it, else the digest of the `.stl` file itself.
fn source_sha256(path: &Path, mesh: &Mesh) -> Result<String, Diagnostic> {
    if mesh.metadata.contains_key(PART_KEY) {
        return Err(Diagnostic::new(
            "PATCH001",
            "a patch map names the triangles of the STEP file, and this is the flow space taken out of it: its patches go into the flow space file (flow.save, .flow.toml), which kofl mesh reads",
        ));
    }
    if let Some(d) = source_mark(mesh) {
        return Ok(d.clone());
    }
    if mesh
        .metadata
        .contains_key(murmel_mesh::surface_file::HEAL_LOG_KEY)
    {
        return Err(Diagnostic::new(
            "PATCH001",
            "the surface was healed, so its triangles are no longer those of the file a patch map would number: save it as a surface file (.vtkhdf), which kofl mesh reads",
        ));
    }
    let stl = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("stl"));
    if stl {
        let stop = std::sync::atomic::AtomicBool::new(false);
        if let Ok(Some(d)) = FileHash::Sha256.of_file(path, &stop) {
            return Ok(d);
        }
    }
    Err(Diagnostic::new(
        "PATCH001",
        "the open model names no source STL or STEP file (stl_sha256, step_sha256), so no patch map can belong to it",
    ))
}

/// The SHA-256 the reader recorded of the source file.
fn source_mark(mesh: &Mesh) -> Option<&String> {
    let m = &mesh.metadata;
    m.get("stl_sha256").or_else(|| m.get("step_sha256"))
}

/// The resolution a model's facets were cut at, as its patch map names
/// it: a STEP file's, or a surface file's made from one; `None` when it
/// is the normal one (or the model is an STL).
fn resolution_of(mesh: &Mesh) -> Option<Resolution> {
    match &mesh.step {
        Some(m) => m.resolution.unusual(),
        None => mesh
            .metadata
            .get("step_resolution")
            .and_then(|r| serde_json::from_str::<Resolution>(r).ok())
            .and_then(Resolution::unusual),
    }
}

pub(crate) fn patch_load(input: Value, s: &mut Session) -> Run {
    let i: PathIn = parse(input)?;
    need_mesh(s)?;
    s.patch_editor().map_err(diag)?;
    let Some(m) = &s.mesh else {
        return Err(Diagnostic::new("VIEW001", "no mesh is open"));
    };
    let facets = m.mesh.boundary.len();
    let json_file = i
        .path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("json"));
    let (table, kind) = if json_file {
        let sha = source_sha256(&m.path, &m.mesh)?;
        let text = std::fs::read_to_string(&i.path)
            .map_err(|e| Diagnostic::new("PATCH008", format!("{}: {e}", i.path.display())))?;
        (
            PatchMap::parse(&text, &sha, facets, resolution_of(&m.mesh)).map_err(diag)?,
            "koflcraft.patch-map",
        )
    } else {
        // A surface file of the same STL or STEP file: its patches, when its facets
        // are this model's.
        let other = murmel_mesh::read(&i.path).map_err(diag)?;
        let same_source = match (source_mark(&m.mesh), source_mark(&other)) {
            (Some(a), Some(b)) => a.eq_ignore_ascii_case(b),
            _ => false,
        } && resolution_of(&m.mesh) == resolution_of(&other)
            && m.mesh.metadata.get(PART_KEY) == other.metadata.get(PART_KEY);
        if other.cell_count() > 0 || other.boundary.len() != facets || !same_source {
            return Err(Diagnostic::new(
                "PATCH001",
                format!(
                    "{} is not a surface file of the open model's STL or STEP file (another source or resolution, or {} facets for {facets})",
                    i.path.display(),
                    other.boundary.len()
                ),
            ));
        }
        // Its patches' colours, by name, start the patches loaded.
        for (p, c) in other
            .patches
            .iter()
            .zip(murmel_engine::patch_colors::file_colors(&other))
        {
            if let Some(c) = c {
                s.patch_memory.set(&p.name, c);
            }
        }
        (
            (other.patches.clone(), other.boundary_patch.clone()),
            "murmelcraft surface file",
        )
    };
    let path = i.path.clone();
    let names: Vec<String> = table.0.iter().map(|p| p.name.clone()).collect();
    // The patches loaded take the colours their names have, not those of
    // the patches that had their numbers before.
    let mut out = edit(s, move |e| e.load(table.0, table.1))?;
    let d = &mut s.display;
    for (k, name) in names.iter().enumerate() {
        if let Some(c) = s.patch_memory.get(name) {
            d.patch_colors.insert(Item::Patch(k as u32), c);
        }
    }
    s.redraw();
    out["read"] = json!({"path": path, "format": kind});
    Ok(out)
}

fn editable_model(s: &Session) -> Result<(), Diagnostic> {
    need_mesh(s)?;
    match &s.mesh {
        Some(m) if patches::editable(m) => Ok(()),
        _ => Err(Diagnostic::new(
            "PATCH005",
            "the open mesh is not a surface model (an STL, a STEP file or a surface file)",
        )),
    }
}

/// Write the patch map of the open STL or STEP file: what KoflCraft reads
/// with that file. Of a STEP file it names the resolution, so KoflCraft
/// cuts the faces into the same triangles (FS-06).
fn save_map(path: &Path, s: &Session) -> Run {
    let Some((table, _)) = s.patch_table() else {
        return Err(Diagnostic::new("VIEW001", "no mesh is open"));
    };
    let Some(m) = &s.mesh else {
        return Err(Diagnostic::new("VIEW001", "no mesh is open"));
    };
    let sha = source_sha256(&m.path, &m.mesh)?;
    let order: Vec<usize> = (0..table.facet_patch.len()).collect();
    let map = PatchMap::of(&table, &sha, &order, resolution_of(&m.mesh));
    let text = serde_json::to_string_pretty(&map)
        .map_err(|e| Diagnostic::new("PATCH008", e.to_string()))?;
    std::fs::write(path, text + "\n")
        .map_err(|e| Diagnostic::new("PATCH008", format!("{}: {e}", path.display())))?;
    Ok(json!({
        "files": [path],
        "facets": order.len(),
        "patches": table.patches.len(),
        "format": format!("{} {}", map.format, map.format_version),
        "source_sha256": sha,
    }))
}

pub(crate) fn patch_save(input: Value, s: &mut Session) -> Run {
    let i: PathIn = parse(input)?;
    editable_model(s)?;
    let map = i
        .path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("json"));
    if map {
        return save_map(&i.path, s);
    }
    let Some(m) = &s.mesh else {
        return Err(Diagnostic::new("VIEW001", "no mesh is open"));
    };
    // The patches' colours go with them, for the volume mesh made of
    // the model (they are remembered by name as well).
    let colors: Vec<Rgb> = (0..m.mesh.patches.len() as u32)
        .map(|p| s.display.patch_color(&s.tokens, p))
        .collect();
    let colors = murmel_engine::patch_colors::metadata_value(&colors);
    // The feature lines are the editor's (Prepare for meshing): format
    // 1.1 with them, 1.0 without.
    let lines = match &s.patches {
        Some(e) => e.table.features.clone(),
        None => m.mesh.features.clone().map(std::sync::Arc::new),
    };
    let unit = m.unit();
    murmel_mesh::surface_file::write_full(
        &i.path,
        &m.mesh,
        None,
        Some(&colors),
        lines.as_deref(),
        unit,
    )
    .map_err(diag)?;
    let format = if lines.is_some() {
        murmel_mesh::surface_file::VERSION_LINES
    } else {
        murmel_mesh::surface_file::VERSION
    };
    let (facets, count) = (m.mesh.boundary.len(), m.mesh.patches.len());
    // The panel's Save and its unsaved-changes dot follow the file.
    s.patch_editor().map_err(diag)?.mark_saved(&i.path);
    Ok(json!({
        "files": [i.path],
        "facets": facets,
        "patches": count,
        "format": format,
        "unit": unit.name(),
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ExportStl {
    path: PathBuf,
    map_path: Option<PathBuf>,
}

pub(crate) fn export_stl_schema() -> Value {
    object(
        json!({
            "path": {"type": "string", "description": "the STL written"},
            "map_path": {"type": "string", "description": "the KoflCraft patch map written (default: beside the STL, <name>.patches.json)"},
        }),
        &["path"],
    )
}

/// `model.stl` → `model.patches.json`, beside it.
fn map_beside(stl: &Path) -> PathBuf {
    let stem = stl
        .file_stem()
        .map_or_else(|| "surface".into(), |s| s.to_string_lossy().into_owned());
    stl.with_file_name(format!("{stem}.patches.json"))
}

pub(crate) fn patch_export_stl(input: Value, s: &mut Session) -> Run {
    let i: ExportStl = parse(input)?;
    editable_model(s)?;
    let Some((table, facets)) = s.patch_table() else {
        return Err(Diagnostic::new("VIEW001", "no mesh is open"));
    };
    let Some(m) = &s.mesh else {
        return Err(Diagnostic::new("VIEW001", "no mesh is open"));
    };
    let map_path = i.map_path.clone().unwrap_or_else(|| map_beside(&i.path));
    if map_path == i.path {
        return Err(Diagnostic::new(
            "PATCH008",
            "the STL and the patch map must be two files",
        ));
    }
    // An STL says no unit and is taken as millimetres everywhere.
    let unit = m.unit();
    let factor = unit.metres() / Units::Millimetres.metres();
    let (stl, order) = patches::named_solids_stl(&m.mesh, &facets, &table, factor);
    let sha = FileHash::Sha256.of_bytes(stl.as_bytes());
    let map = PatchMap::of(&table, &sha, &order, None);
    let map_text = serde_json::to_string_pretty(&map)
        .map_err(|e| Diagnostic::new("PATCH008", e.to_string()))?;
    let write = |p: &Path, text: &str| {
        std::fs::write(p, text)
            .map_err(|e| Diagnostic::new("PATCH008", format!("{}: {e}", p.display())))
    };
    write(&i.path, &stl)?;
    write(&map_path, &(map_text + "\n"))?;
    Ok(json!({
        "files": [i.path, map_path],
        "stl_sha256": sha,
        "facets": order.len(),
        "solids": table.patches.iter().map(|p| &p.name).collect::<Vec<_>>(),
        "unit": "mm",
        "scaled": factor,
        "note": "the STL is in millimetres (scaled: the factor on the model's numbers) and holds one solid per patch, its facets grouped by patch (so in another order than the model's); the patch map belongs to this STL and gives the roles, for kofl mesh --patches",
    }))
}
