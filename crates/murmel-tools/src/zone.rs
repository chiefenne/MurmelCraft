//! The problem-zone tools of Prepare for meshing (requirements PM-14 to
//! PM-16, `docs/heal-and-problem-zones.md`): `zone.list`, `zone.go`,
//! `zone.set` and `zone.show`. A zone is a small feature the shared
//! crate found where KoflCraft stops the mesh or where poor cells are
//! likely, under the small feature's number; the computing is the
//! crate's ([`murmel_engine::zones`]).

use murmel_engine::Session;
use murmel_engine::zones::Choice;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::tools::{need_mesh, object, parse};
use crate::{Diagnostic, Run};

fn diag(e: murmel_mesh::MeshError) -> Diagnostic {
    Diagnostic::new(e.code, e.message)
}

fn surface(s: &Session) -> Result<(), Diagnostic> {
    need_mesh(s)?;
    if murmel_engine::prepare::status(s).surface {
        Ok(())
    } else {
        Err(Diagnostic::new(
            "PATCH005",
            "problem zones need an open surface model (an STL, a STEP file or a surface file)",
        ))
    }
}

pub(crate) fn list_schema() -> Value {
    object(json!({}), &[])
}

pub(crate) fn zone_list(input: Value, s: &mut Session) -> Run {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {}
    let _: In = parse(input)?;
    surface(s)?;
    s.zone_listing().map_err(diag)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SetIn {
    number: usize,
    option: String,
}

pub(crate) fn set_schema() -> Value {
    object(
        json!({
            "number": {"type": "integer", "minimum": 0, "description": "the zone's number (its small feature's, zone.list)"},
            "option": {"enum": ["cap", "resolve", "relax", "smaller_cells", "cad", "auto"], "description": "cap: close a dead-end gap at its mouth (the crate decides whether it can); relax: let the mesh go over it; smaller_cells: lower the min size of the whole surface to what resolves a gap that stops the mesh; cad: mark a place that stops the mesh to be closed in the CAD (listed by prepare.save in <stem>.cad-todo.toml); auto: back to the rule; resolve is not available yet"},
        }),
        &["number", "option"],
    )
}

pub(crate) fn zone_set(input: Value, s: &mut Session) -> Run {
    let i: SetIn = parse(input)?;
    surface(s)?;
    let Some(choice) = Choice::from_key(&i.option) else {
        return Err(Diagnostic::new(
            "TOOL002",
            format!(
                "option {:?} is none of cap, resolve, relax, smaller_cells, cad, auto",
                i.option
            ),
        ));
    };
    let done = s.zone_set(i.number, choice).map_err(diag)?;
    let l = s.zone_listing().map_err(diag)?;
    Ok(json!({
        "done": done,
        "summary": l["summary"],
        "zones": l["zones"],
        "status": serde_json::to_value(murmel_engine::prepare::status(s)).unwrap_or(Value::Null),
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ShowIn {
    on: bool,
}

pub(crate) fn show_schema() -> Value {
    object(json!({"on": {"type": "boolean"}}), &["on"])
}

pub(crate) fn zone_show(input: Value, s: &mut Session) -> Run {
    let i: ShowIn = parse(input)?;
    surface(s)?;
    s.zone_show(i.on);
    Ok(json!({"shown": s.display.zones.shown}))
}

pub(crate) fn go_schema() -> Value {
    object(
        json!({"number": {"type": "integer", "minimum": 0, "description": "the zone's number (zone.list)"}}),
        &["number"],
    )
}

pub(crate) fn zone_go(input: Value, s: &mut Session) -> Run {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        number: usize,
    }
    let i: In = parse(input)?;
    surface(s)?;
    let f = s.feature_go(i.number).map_err(diag)?;
    Ok(json!({
        "zone": murmel_engine::features::small_value(&f),
        "camera": s.camera,
    }))
}
