//! The tools of the liquid of a two-phase result
//! ([`murmel_engine::liquid`], the maintainer's cards of 2027-01-01):
//! `liquid.set` shows or changes it, `liquid.clear` takes it away.

use murmel_engine::defaults::Kind;
use murmel_engine::liquid::{self, LIQUID, Liquid, Problem};
use murmel_engine::{IsoColor, Item, Session};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::tools::{display_json, need_mesh, object, parse};
use crate::{Diagnostic, Run};

/// The liquid as results give it, with its volume and pieces while it is
/// drawn.
pub(crate) fn liquid_json(s: &Session) -> Value {
    let (Some(l), Some(m)) = (&s.display.liquid, &s.mesh) else {
        return Value::Null;
    };
    let mut v = json!({
        "id": LIQUID,
        "field": l.field,
        "enabled": l.enabled,
        "color": l.color,
        "thin": l.thin,
        "solid": murmel_engine::extract::liquid_color(&s.display, &s.tokens).hex(),
        "opacity": s.display.opacity_of(Item::Liquid),
    });
    if l.enabled
        && let Some(b) = liquid::body(&m.mesh, &m.fields, l)
    {
        let f = b.facts;
        v["volume"] = json!(f.volume);
        v["volume_drawn"] = json!(f.drawn);
        v["volume_mist"] = json!(f.mist);
        v["pieces"] = json!(f.pieces);
        v["bubbles"] = json!(f.bubbles);
        v["thin_share"] = json!(f.thin);
        v["triangles"] = json!(b.triangle_count());
    }
    v
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LiquidSet {
    #[serde(default)]
    field: Option<String>,
    #[serde(default)]
    enabled: Option<bool>,
    #[serde(default)]
    color: Option<IsoColor>,
    #[serde(default)]
    thin: Option<bool>,
}

pub(crate) fn liquid_set(input: Value, s: &mut Session) -> Run {
    let i: LiquidSet = parse(input)?;
    need_mesh(s)?;
    let Some(m) = &s.mesh else {
        return Ok(Value::Null);
    };
    if m.mesh.cell_count() == 0 {
        return Err(Diagnostic::new(
            "LIQUID002",
            "the liquid needs a mesh with cells: this one is a surface, or the overview of a large mesh",
        ));
    }
    if let Some(name) = &i.field {
        let why = match liquid::check(&m.mesh, &m.fields, name) {
            Ok(()) => None,
            Err(Problem::None) => Some("the result has no field of this name"),
            Err(Problem::Vector) => Some("it has several components"),
            Err(Problem::Range) => Some("its values are not all between 0 and 1"),
        };
        if let Some(why) = why {
            return Err(Diagnostic::new(
                "LIQUID002",
                format!("{name} is not the liquid's share of the cells: {why}"),
            ));
        }
    }
    let mut l = match (&s.display.liquid, i.field) {
        (Some(l), None) => l.clone(),
        (Some(l), Some(field)) => Liquid { field, ..l.clone() },
        (None, field) => {
            let field = field
                .or_else(|| liquid::find_field(&m.mesh, &m.fields))
                .ok_or_else(|| {
                    Diagnostic::new(
                        "LIQUID001",
                        "no field of this result is named as the liquid's share of the cells (volume_fraction, alpha.water): name it with field",
                    )
                })?;
            crate::defaults::fresh(s, Kind::Liquid, Liquid::new(field))
        }
    };
    // (something else to change shows a hidden one again)
    l.enabled = i.enabled.unwrap_or(true);
    if let Some(c) = i.color {
        l.color = c;
    }
    if let Some(t) = i.thin {
        l.thin = t;
    }
    s.display.liquid = Some(l);
    s.redraw();
    Ok(display_json(s))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Empty {}

pub(crate) fn liquid_clear(input: Value, s: &mut Session) -> Run {
    let _: Empty = parse(input)?;
    need_mesh(s)?;
    if s.display.liquid.take().is_none() {
        return Err(Diagnostic::new("LIQUID003", "no liquid is shown"));
    }
    s.display.selection.retain(|&i| i != Item::Liquid);
    s.display.isolated.retain(|&i| i != Item::Liquid);
    s.display.colors.remove(&Item::Liquid);
    s.display.opacity.remove(&Item::Liquid);
    s.redraw();
    Ok(display_json(s))
}

pub(crate) fn liquid_set_schema() -> Value {
    object(
        json!({
            "field": {"type": "string", "description": "the liquid's share of each cell, 0 to 1; left out: volume_fraction, alpha.water and the like, found by name"},
            "enabled": {"type": "boolean"},
            "color": {"enum": IsoColor::ALL.map(IsoColor::key).to_vec()},
            "thin": {"type": "boolean", "description": "liquid thinner than the cells in a colour of its own"},
        }),
        &[],
    )
}

pub(crate) fn liquid_clear_schema() -> Value {
    object(json!({}), &[])
}
