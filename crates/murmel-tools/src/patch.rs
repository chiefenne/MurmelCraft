//! The `patch.*` tools: the boundary patches of a surface model (an STL
//! or a MurmelCraft surface file), on the engine's patch editor
//! (`murmel_engine::patches`). The selections take a seed as
//! `{"facet": n}`, `{"point": [x, y, z]}` or `{"ndc": [x, y]}`, so a
//! script and a click in the window call the same tool. The field names
//! are KoflCraft's where the operation is the same (`patch.*` of `kofl`),
//! so an agent that knows one knows the other.

use std::path::{Path, PathBuf};

use murmel_engine::Session;
use murmel_engine::patches::{
    self, Editor, PatchMap, PlaneRule, REST_NAME, Seed, Table, next_name, plane_fill,
};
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
        "source_sha256": m.mesh.metadata.get("stl_sha256"),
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

// ---- plane picks ------------------------------------------------------------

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
    /// patch.select_plane only.
    name: Option<String>,
    role: Option<String>,
    /// patch.preview only: the most facet indices listed.
    limit: Option<usize>,
}

fn plane_props(edits: bool) -> Value {
    let mut p = json!({
        "seed": seed_schema(),
        "plane": object(json!({
            "point": {"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3},
            "normal": {"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3},
        }), &["point", "normal"]),
        "angle_deg": {"type": "number", "minimum": 0, "maximum": patches::MAX_PLANE_ANGLE_DEG, "description": "largest angle between a facet's normal and the seed's (default 1)"},
        "tolerance": {"type": "number", "minimum": 0, "description": "largest distance of a corner from the plane, model units (default 1e-5 of the model's longest side from a seed, 1e-6 for a plane given)"},
        "connected": {"type": "boolean", "description": "only facets reached from the seed across shared edges (default true; a plane given takes every facet on it)"},
        "within": names_schema(),
    });
    if edits {
        p["name"] = json!({"type": "string", "description": "the patch the facets go to, made when new (default: the next free name of the role: inlet, inlet_2, ...)"});
        p["role"] = role_schema();
    } else {
        p["limit"] = json!({"type": "integer", "minimum": 0, "description": "the most facet indices listed (default 100000)"});
    }
    p
}

pub(crate) fn preview_schema() -> Value {
    object(plane_props(false), &[])
}

pub(crate) fn select_plane_schema() -> Value {
    object(plane_props(true), &[])
}

/// The facets a plane pick takes, the seed facet (none for a plane
/// given) and the rule.
fn plane_pick(
    s: &Session,
    i: &PlaneInput,
    table: &Table,
    facets: &patches::Facets,
) -> Result<(Vec<usize>, Option<usize>, Value), Diagnostic> {
    let Some(m) = &s.mesh else {
        return Err(Diagnostic::new("VIEW001", "no mesh is open"));
    };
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

pub(crate) fn patch_preview(input: Value, s: &mut Session) -> Run {
    let i: PlaneInput = parse(input)?;
    if i.name.is_some() || i.role.is_some() {
        return Err(Diagnostic::new(
            "TOOL002",
            "patch.preview changes nothing: name and role go to patch.select_plane",
        ));
    }
    need_mesh(s)?;
    let Some((table, facets)) = s.patch_table() else {
        return Err(Diagnostic::new("VIEW001", "no mesh is open"));
    };
    let (picked, seed, rule) = plane_pick(s, &i, &table, &facets)?;
    let area: f64 = picked.iter().map(|&f| facets.areas[f]).sum();
    let normal = seed.map(|f| facets.normals[f].to_array());
    // Where the facets come from.
    let mut from = vec![0usize; table.patches.len()];
    for &f in &picked {
        from[table.facet_patch[f] as usize] += 1;
    }
    let limit = i.limit.unwrap_or(100_000);
    Ok(json!({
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

pub(crate) fn patch_select_plane(input: Value, s: &mut Session) -> Run {
    let i: PlaneInput = parse(input)?;
    if i.limit.is_some() {
        return Err(Diagnostic::new("TOOL002", "limit goes with patch.preview"));
    }
    need_mesh(s)?;
    let role = role_opt(&i.role)?;
    s.patch_editor().map_err(diag)?;
    let Some((table, facets)) = s.patch_table() else {
        return Err(Diagnostic::new("VIEW001", "no mesh is open"));
    };
    let (picked, seed, _) = plane_pick(s, &i, &table, &facets)?;
    let name = match &i.name {
        Some(n) => n.clone(),
        None => next_name(&table.patches, role.unwrap_or(PatchRole::Unspecified)),
    };
    let mut out = edit(s, |e| e.select("patch.select_plane", &picked, &name, role))?;
    out["name"] = json!(name);
    out["seed_facet"] = json!(seed);
    out["area"] = json!(picked.iter().map(|&f| facets.areas[f]).sum::<f64>());
    Ok(out)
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

/// The SHA-256 (hex) of the STL the open model was read from: the
/// reader's record of it, else the digest of the `.stl` file itself.
fn source_sha256(path: &Path, mesh: &Mesh) -> Result<String, Diagnostic> {
    if let Some(d) = mesh.metadata.get("stl_sha256") {
        return Ok(d.clone());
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
        "the open model names no source STL (stl_sha256), so no patch map can belong to it",
    ))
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
            PatchMap::parse(&text, &sha, facets).map_err(diag)?,
            "koflcraft.patch-map",
        )
    } else {
        // A surface file of the same STL: its patches, when its facets
        // are this model's.
        let other = murmel_mesh::read(&i.path).map_err(diag)?;
        let same_source = match (
            m.mesh.metadata.get("stl_sha256"),
            other.metadata.get("stl_sha256"),
        ) {
            (Some(a), Some(b)) => a.eq_ignore_ascii_case(b),
            _ => false,
        };
        if other.cell_count() > 0 || other.boundary.len() != facets || !same_source {
            return Err(Diagnostic::new(
                "PATCH001",
                format!(
                    "{} is not a surface file of the open model's STL (another stl_sha256, or {} facets for {facets})",
                    i.path.display(),
                    other.boundary.len()
                ),
            ));
        }
        (
            (other.patches.clone(), other.boundary_patch.clone()),
            "murmelcraft surface file",
        )
    };
    let path = i.path.clone();
    let mut out = edit(s, move |e| e.load(table.0, table.1))?;
    out["read"] = json!({"path": path, "format": kind});
    Ok(out)
}

fn editable_model(s: &Session) -> Result<(), Diagnostic> {
    need_mesh(s)?;
    match &s.mesh {
        Some(m) if patches::editable(m) => Ok(()),
        _ => Err(Diagnostic::new(
            "PATCH005",
            "the open mesh is not a surface model (an STL or a surface file)",
        )),
    }
}

pub(crate) fn patch_save(input: Value, s: &mut Session) -> Run {
    let i: PathIn = parse(input)?;
    editable_model(s)?;
    let Some(m) = &s.mesh else {
        return Err(Diagnostic::new("VIEW001", "no mesh is open"));
    };
    murmel_mesh::surface_file::write(&i.path, &m.mesh, None).map_err(diag)?;
    Ok(json!({
        "files": [i.path],
        "facets": m.mesh.boundary.len(),
        "patches": m.mesh.patches.len(),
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
    let (stl, order) = patches::named_solids_stl(&m.mesh, &facets, &table);
    let sha = FileHash::Sha256.of_bytes(stl.as_bytes());
    let map = PatchMap::of(&table, &sha, &order);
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
        "note": "the STL holds one solid per patch, its facets grouped by patch (so in another order than the model's); the patch map belongs to this STL and gives the roles, for kofl generate-stl --patches and generate-duct",
    }))
}
