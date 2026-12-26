//! The Heal step's tools (requirements PM-17, PM-18,
//! `docs/heal-and-problem-zones.md` section 3): `heal.check`, `heal.go`
//! and `heal.repair`. The checks and the repairs are KoflCraft's
//! ([`murmel_engine::heal`]); `kofl heal` lists the same items and makes
//! the same surface.

use murmel_engine::Session;
use murmel_engine::heal::Repairs;
use murmel_engine::prepare::{self, Step};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::tools::{need_mesh, object, parse};
use crate::{Diagnostic, Run};

fn diag(e: murmel_mesh::MeshError) -> Diagnostic {
    Diagnostic::new(e.code, e.message)
}

/// The step's status with the items of the check.
fn listing(s: &Session, again: bool) -> Run {
    let (items, count) = s.heal_items(again).map_err(diag)?;
    let st = prepare::status(s);
    let left_out = count - items.len();
    Ok(json!({
        "heal": s.heal_status(),
        "state": st.state(Step::Heal),
        "items": items,
        "items_left_out": left_out,
    }))
}

// ---- heal.check -----------------------------------------------------------------

pub(crate) fn heal_check(input: Value, s: &mut Session) -> Run {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {}
    let _: In = parse(input)?;
    need_mesh(s)?;
    listing(s, true)
}

// ---- heal.go --------------------------------------------------------------------

pub(crate) fn go_schema() -> Value {
    object(
        json!({"number": {"type": "integer", "minimum": 1, "description": "the item's number (heal.check)"}}),
        &["number"],
    )
}

pub(crate) fn heal_go(input: Value, s: &mut Session) -> Run {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        number: u32,
    }
    let i: In = parse(input)?;
    need_mesh(s)?;
    let item = s.heal_go(i.number).map_err(diag)?;
    Ok(json!({"item": item, "camera": s.camera}))
}

// ---- heal.repair ----------------------------------------------------------------

/// The input of `kofl`'s `heal.repair`, without the files.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RepairIn {
    repairs: Option<String>,
    items: Option<Vec<u32>>,
    repair: Option<Value>,
}

pub(crate) fn repair_schema() -> Value {
    object(
        json!({
            "repairs": {
                "type": "string",
                "enum": ["safe", "all"],
                "description": "safe: what cannot change the shape (near points joined, duplicate and zero-area triangles out, wound outward); all: also fins and small loose pieces out, holes filled, crossings cut, as heal.check proposes",
            },
            "items": {
                "type": "array",
                "items": {"type": "integer", "minimum": 1},
                "minItems": 1,
                "description": "in place of repairs: the numbers of items of one kind (heal.check)",
            },
            "repair": {
                "type": "object",
                "description": "with items: one of the item's repairs as heal.check gives them; default the first",
                "properties": {
                    "repair": {"type": "string", "enum": ["weld", "remove", "flip", "orient_outward", "fill_hole", "remove_fin", "remove_pieces", "flatten", "repair_intersections"]},
                    "tol": {"type": "number", "exclusiveMinimum": 0, "description": "weld: join points closer than this"},
                    "fill": {"type": "string", "enum": ["flat", "smooth"], "description": "fill_hole: flat closes the hole as a patch of its own (opening), smooth continues the wall around it"},
                },
                "required": ["repair"],
                "additionalProperties": false,
            },
        }),
        &[],
    )
}

pub(crate) fn heal_repair(input: Value, s: &mut Session) -> Run {
    let i: RepairIn = parse(input)?;
    need_mesh(s)?;
    let bad = |m: &str| Diagnostic::new("TOOL002", m);
    let repairs = match (i.repairs.as_deref(), i.items) {
        (Some("safe"), None) => Repairs::Safe,
        (Some("all"), None) => Repairs::All,
        (Some(k), None) => return Err(bad(&format!("repairs {k:?} is neither safe nor all"))),
        (None, Some(items)) if !items.is_empty() => {
            let repair = match i.repair {
                None => None,
                Some(v) => Some(
                    serde_json::from_value(v)
                        .map_err(|e| bad(&format!("the repair cannot be read: {e}")))?,
                ),
            };
            let healed = s
                .heal_repair(&Repairs::Items(items, repair))
                .map_err(diag)?;
            return answer(s, &healed);
        }
        _ => return Err(bad("give repairs (safe or all) or items")),
    };
    if i.repair.is_some() {
        return Err(bad("repair goes with items"));
    }
    let healed = s.heal_repair(&repairs).map_err(diag)?;
    answer(s, &healed)
}

fn answer(s: &Session, healed: &murmel_engine::heal::Healed) -> Run {
    let mut out = listing(s, false)?;
    out["healed"] = json!(healed);
    Ok(out)
}
