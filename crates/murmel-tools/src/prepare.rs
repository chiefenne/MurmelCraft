//! The `prepare.*` tools: the Prepare for meshing panel
//! (`docs/prepare-for-meshing.md`, requirements PM-01 to PM-13). Its
//! Patches step is the patch editor (`patch.*`); Edges and Small
//! features are the feature-line tools (`edge.*`, `feature.small`,
//! [`crate::edge`]) on the crate shared with KoflCraft.

use std::path::PathBuf;

use murmel_engine::Session;
use murmel_engine::heal::Repairs;
use murmel_engine::prepare::{self, Step};
use murmel_mesh::units::Units;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::tools::{need_mesh, object, parse};
use crate::{Diagnostic, Run};

fn diag(e: murmel_mesh::MeshError) -> Diagnostic {
    Diagnostic::new(e.code, e.message)
}

fn status_json(s: &Session) -> Value {
    serde_json::to_value(prepare::status(s)).unwrap_or(Value::Null)
}

fn surface(s: &Session) -> Result<(), Diagnostic> {
    need_mesh(s)?;
    if prepare::status(s).surface {
        Ok(())
    } else {
        Err(Diagnostic::new(
            "PATCH005",
            "Prepare for meshing needs an open surface model (an STL, a STEP file or a surface file)",
        ))
    }
}

/// Auto of the Edges step (Small features is the same proposal): the
/// proposal again with the stored cell size and angles, keeping every
/// mark set by hand (PREP001 before a cell size was given).
fn auto_edges(s: &mut Session, step: Step) -> Result<Value, Diagnostic> {
    let has_cell = prepare::status(s)
        .edges
        .is_some_and(|e| e.cell_size.is_some());
    if !has_cell {
        return Err(Diagnostic::new(
            "PREP001",
            "Auto needs the cell size the mesh will have: give it once with edge.propose (cell_size)",
        ));
    }
    crate::edge::edge_propose(json!({}), s)?;
    Ok(json!({"step": step.key(), "changed": true}))
}

// ---- prepare.status ----------------------------------------------------------

pub(crate) fn prepare_status(_: Value, s: &mut Session) -> Run {
    Ok(status_json(s))
}

// ---- prepare.set_unit --------------------------------------------------------

pub(crate) fn unit_schema() -> Value {
    let names = Units::ALL.map(Units::name);
    object(
        json!({"unit": {"type": "string", "enum": names, "description": "millimetres, centimetres, metres or inches"}}),
        &["unit"],
    )
}

pub(crate) fn prepare_set_unit(input: Value, s: &mut Session) -> Run {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        unit: Units,
    }
    let i: In = parse(input)?;
    surface(s)?;
    let changed = s.set_unit(i.unit).map_err(diag)?;
    let bounds = s.mesh.as_ref().map(|m| m.mesh.bounds());
    let size = bounds.map(|b| [0, 1, 2].map(|k| (b.max[k] - b.min[k]) * i.unit.metres()));
    Ok(json!({"unit": i.unit, "changed": changed, "size": size}))
}

// ---- prepare.auto ----------------------------------------------------------------

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AutoIn {
    step: String,
}

pub(crate) fn auto_schema() -> Value {
    object(
        json!({"step": {
            "type": "string",
            "enum": ["flow_space", "heal", "patches", "edges", "small_features", "check", "all"],
            "description": "the step whose Auto runs; flow_space marks the likely openings of a STEP file's part (flow.propose); check and all run every step that is not done, in order ; heal does the safe repairs (heal.repair)",
        }}),
        &["step"],
    )
}

/// Auto of the Patches step: every facet without a role goes to the
/// patch walls (`patch.rest`; the maintainer's card 11 of 2026-12-10),
/// until KoflCraft's patch proposal is shared. Nothing to do is no
/// error: the step is already done.
fn auto_patches(s: &mut Session) -> Result<Value, Diagnostic> {
    let without = prepare::status(s).patches.map_or(0, |p| p.without_role);
    if without == 0 {
        return Ok(json!({"step": "patches", "changed": false}));
    }
    let r = crate::patch::patch_rest(json!({"name": "walls", "role": "wall"}), s)?;
    Ok(json!({"step": "patches", "changed": true, "facets": without, "edit": r["change"]}))
}

/// Auto of the Heal step: the repairs that cannot change the shape (the
/// maintainer's card 2 of 2026-12-11). What is left is a person's choice.
fn auto_heal(s: &mut Session) -> Result<Value, Diagnostic> {
    let done = s.heal_repair(&Repairs::Safe).map_err(diag)?;
    Ok(json!({"step": Step::Heal.key(), "changed": done.changed, "repairs": done.repairs}))
}

pub(crate) fn prepare_auto(input: Value, s: &mut Session) -> Run {
    let i: AutoIn = parse(input)?;
    surface(s)?;
    let done = match i.step.as_str() {
        "check" | "all" => {
            let mut waiting = Vec::new();
            let mut ran = Vec::new();
            let heal = |s: &Session| prepare::status(s).state(Step::Heal);
            if heal(s) != prepare::State::Done && s.step_model().is_none() {
                ran.push(auto_heal(s)?);
            }
            if heal(s) != prepare::State::Done {
                waiting.push(json!({"step": Step::Heal.key(), "needs": "a choice for the items left (heal.check)"}));
            }
            ran.push(auto_patches(s)?);
            let st = prepare::status(s);
            let has_cell = st.edges.as_ref().is_some_and(|e| e.cell_size.is_some());
            if has_cell {
                if st.state(Step::Edges) != prepare::State::Done
                    || st.state(Step::SmallFeatures) == prepare::State::Open
                {
                    ran.push(auto_edges(s, Step::Edges)?);
                }
            } else {
                waiting.push(json!({"step": Step::Edges.key(), "needs": "cell_size"}));
            }
            json!({"ran": ran, "waiting": waiting})
        }
        k => match Step::from_key(k) {
            Some(Step::Heal) => json!({"ran": [auto_heal(s)?], "waiting": []}),
            Some(Step::Patches) => json!({"ran": [auto_patches(s)?], "waiting": []}),
            Some(step @ (Step::Edges | Step::SmallFeatures)) => {
                json!({"ran": [auto_edges(s, step)?], "waiting": []})
            }
            Some(Step::FlowSpace) => {
                s.flow_propose(None).map_err(diag)?;
                json!({"ran": [{"step": k, "changed": true}], "waiting": []})
            }
            Some(Step::Check) => unreachable_step()?,
            None => {
                return Err(Diagnostic::new(
                    "TOOL002",
                    format!(
                        "step {k:?} is none of flow_space, heal, patches, edges, small_features, check, all"
                    ),
                ));
            }
        },
    };
    Ok(json!({"auto": done, "status": status_json(s)}))
}

// ---- prepare.undo, prepare.redo --------------------------------------------------

/// Undo or redo one edit of the panel: one history for all its steps
/// (the maintainer's card 7 of 2026-12-10): patch edits, line marks,
/// detections, proposals and small-feature actions. Gives the step the
/// edit belongs to (the step bar goes there).
fn step_history(s: &mut Session, back: bool) -> Run {
    surface(s)?;
    let e = s.patch_editor().map_err(diag)?;
    let before = e.table.clone();
    let tool = if back { e.undo() } else { e.redo() }.map_err(diag)?;
    s.display.edge_lines.selected.clear();
    s.show_patches(&before);
    let key = if back { "undone" } else { "redone" };
    Ok(json!({key: tool, "step": Step::of_tool(&tool).key(), "status": status_json(s)}))
}

/// Check is no step of its own for Auto: `check` runs every step.
fn unreachable_step() -> Result<Value, Diagnostic> {
    Err(Diagnostic::new(
        "TOOL002",
        "step check runs Auto of every step: give step all",
    ))
}

pub(crate) fn prepare_undo(_: Value, s: &mut Session) -> Run {
    step_history(s, true)
}

pub(crate) fn prepare_redo(_: Value, s: &mut Session) -> Run {
    step_history(s, false)
}

// ---- prepare.save -------------------------------------------------------------------

/// The CAD to-do list beside surface file `path`: `<stem>.cad-todo.toml`.
fn cad_todo_path(path: &std::path::Path) -> PathBuf {
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "surface".into());
    path.with_file_name(format!("{stem}.cad-todo.toml"))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SaveIn {
    path: Option<PathBuf>,
}

pub(crate) fn save_schema() -> Value {
    object(
        json!({"path": {
            "type": "string",
            "description": "the surface file written (.vtkhdf), or the flow space file (.flow.toml) once openings are marked on a CAD part; default the one written last or opened",
        }}),
        &[],
    )
}

/// Write the surface file: the work of every step (PM-04). Format 1.1
/// with the feature lines, 1.0 without (`patch.save` writes both).
pub(crate) fn prepare_save(input: Value, s: &mut Session) -> Run {
    let i: SaveIn = parse(input)?;
    surface(s)?;
    let st = prepare::status(s);
    let marked = st.flow.is_some_and(|f| !f.openings.is_empty());
    let flow = match &i.path {
        Some(p) => murmel_mesh::flow_space::is_flow_space(p),
        None => marked,
    };
    if flow {
        let mut r = crate::flow::flow_save(json!({"path": i.path}), s)?;
        r["format"] = json!(murmel_mesh::flow_space::FORMAT);
        r["status"] = status_json(s);
        return Ok(r);
    }
    let path = match i.path.or(st.file.path) {
        Some(p) => p,
        None => {
            return Err(Diagnostic::new(
                "PREP002",
                "the model has no surface file yet: give path",
            ));
        }
    };
    let r = crate::patch::patch_save(json!({"path": path}), s)?;
    // the CAD to-do list beside it, when places are marked (card of
    // 2026-12-11); an old list goes when none is marked any more
    let mut files = r["files"].as_array().cloned().unwrap_or_default();
    let todo = cad_todo_path(&path);
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let features = s.patches.as_ref().and_then(|e| e.features());
    match murmel_engine::features::cad_todo(features, &name)
        .map_err(|e| Diagnostic::new(e.code, e.message))?
    {
        Some(text) => {
            std::fs::write(&todo, text).map_err(|e| {
                Diagnostic::new(
                    "MESH028",
                    format!(
                        "the CAD to-do list {} cannot be written: {e}",
                        todo.display()
                    ),
                )
            })?;
            files.push(json!(todo));
        }
        None => {
            if todo.is_file() {
                let _ = std::fs::remove_file(&todo);
            }
        }
    }
    Ok(json!({
        "files": files,
        "format": r["format"],
        "unit": r["unit"],
        "status": status_json(s),
    }))
}
