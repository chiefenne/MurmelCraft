//! The slice that shows what the solver takes as solid (`solid.set`,
//! `solid.clear`; [`murmel_engine::solid`]): a plane through the open
//! surface model, in the Heal step of Prepare for meshing.

use murmel_engine::Session;
use murmel_engine::solid::Show;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::tools::{need_mesh, object, parse};
use crate::{Diagnostic, Run};

const AXES: [&str; 3] = ["x", "y", "z"];

pub(crate) fn set_schema() -> Value {
    object(
        json!({
            "axis": {"type": "string", "enum": AXES, "description": "the plane is square to this axis; left out, as it is, at first z"},
            "at": {"type": "number", "description": "its coordinate along the axis, in the units of the model; left out, as it is, at first and for another axis the middle of the model"},
            "show": {"type": "string", "enum": ["inside", "distance"], "description": "inside: solid, open and doubtful places; distance: the signed distance to the surface, negative inside, with contour lines; left out, as it is, at first inside"},
        }),
        &[],
    )
}

pub(crate) fn solid_set(input: Value, s: &mut Session) -> Run {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        axis: Option<String>,
        at: Option<f64>,
        show: Option<Show>,
    }
    let i: In = parse(input)?;
    need_mesh(s)?;
    let now = s.display.solid.as_ref().map(|d| d.plane);
    let axis = match i.axis.as_deref() {
        None => now.map_or(2, |p| p.axis),
        Some(a) => AXES.iter().position(|x| *x == a).ok_or_else(|| {
            Diagnostic::new("TOOL002", format!("axis {a:?} is none of x, y and z"))
        })?,
    };
    let at = i.at.or(now.filter(|p| p.axis == axis).map(|p| p.at));
    let show = i.show.or(now.map(|p| p.show)).unwrap_or_default();
    let d = s
        .solid_set(axis, at, show)
        .map_err(|e| Diagnostic::new(e.code, e.message))?;
    let f = &d.figures;
    Ok(json!({
        "axis": AXES[d.plane.axis],
        "at": d.plane.at,
        "show": d.plane.show,
        "solid_area": f.solid_area,
        "doubtful": f.doubtful,
        "deepest": f.deepest,
        "range": [-f.range, f.range],
        "contour_step": f.step,
    }))
}

pub(crate) fn solid_clear(input: Value, s: &mut Session) -> Run {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {}
    let _: In = parse(input)?;
    need_mesh(s)?;
    Ok(json!({"cleared": s.solid_clear()}))
}
