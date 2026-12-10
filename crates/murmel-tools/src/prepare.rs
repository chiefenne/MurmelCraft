//! The `prepare.*` tools: the Prepare for meshing panel
//! (`docs/prepare-for-meshing.md`, requirements PM-01 to PM-13). Its
//! Patches step is the patch editor (`patch.*`); Edges and Small
//! features arrive with the feature-edge crate shared with KoflCraft, so
//! their Auto is refused (PREP001) until then. The edge and
//! small-feature tools (`edge.*`, `small_feature.*`) are not registered
//! before the crate is there.

use std::path::PathBuf;

use murmel_engine::Session;
use murmel_engine::prepare::{self, Step};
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
            "Prepare for meshing needs an open surface model (an STL or a surface file)",
        ))
    }
}

/// The refusal of a step that waits for the shared crate.
fn waits(step: Step) -> Diagnostic {
    Diagnostic::new(
        "PREP001",
        format!(
            "the {} step {}; it is not built yet",
            step.key(),
            prepare::WAITS
        ),
    )
}

// ---- prepare.status ----------------------------------------------------------

pub(crate) fn prepare_status(_: Value, s: &mut Session) -> Run {
    Ok(status_json(s))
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
            "enum": ["patches", "edges", "small_features", "check", "all"],
            "description": "the step whose Auto runs; check and all run every step that is not done, in order",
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

pub(crate) fn prepare_auto(input: Value, s: &mut Session) -> Run {
    let i: AutoIn = parse(input)?;
    surface(s)?;
    let done = match i.step.as_str() {
        "check" | "all" => {
            let p = auto_patches(s)?;
            json!({"ran": [p], "waiting": [Step::Edges.key(), Step::SmallFeatures.key()]})
        }
        k => match Step::from_key(k) {
            Some(Step::Patches) => json!({"ran": [auto_patches(s)?], "waiting": []}),
            Some(step) => return Err(waits(step)),
            None => {
                return Err(Diagnostic::new(
                    "TOOL002",
                    format!("step {k:?} is none of patches, edges, small_features, check, all"),
                ));
            }
        },
    };
    Ok(json!({"auto": done, "status": status_json(s)}))
}

// ---- prepare.undo, prepare.redo --------------------------------------------------

/// Undo or redo one edit of the panel: one history for all its steps
/// (the maintainer's card 7 of 2026-12-10). Before the shared crate the
/// panel's edits are the patch edits.
fn step_history(s: &mut Session, back: bool) -> Run {
    surface(s)?;
    let e = s.patch_editor().map_err(diag)?;
    let before = e.table.clone();
    let tool = if back { e.undo() } else { e.redo() }.map_err(diag)?;
    s.show_patches(&before);
    let key = if back { "undone" } else { "redone" };
    Ok(json!({key: tool, "step": Step::Patches.key(), "status": status_json(s)}))
}

pub(crate) fn prepare_undo(_: Value, s: &mut Session) -> Run {
    step_history(s, true)
}

pub(crate) fn prepare_redo(_: Value, s: &mut Session) -> Run {
    step_history(s, false)
}

// ---- prepare.save -------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SaveIn {
    path: Option<PathBuf>,
}

pub(crate) fn save_schema() -> Value {
    object(
        json!({"path": {
            "type": "string",
            "description": "the surface file written (.vtkhdf); default the one written last or opened",
        }}),
        &[],
    )
}

/// Write the surface file: the work of every step (PM-04). Format 1.0
/// (the patches) until the shared crate writes 1.1.
pub(crate) fn prepare_save(input: Value, s: &mut Session) -> Run {
    let i: SaveIn = parse(input)?;
    surface(s)?;
    let path = match i.path.or_else(|| prepare::status(s).file.path) {
        Some(p) => p,
        None => {
            return Err(Diagnostic::new(
                "PREP002",
                "the model has no surface file yet: give path",
            ));
        }
    };
    let r = crate::patch::patch_save(json!({"path": path}), s)?;
    Ok(json!({
        "files": r["files"],
        "format": prepare::FORMAT,
        "status": status_json(s),
    }))
}
