//! The tool of the inside colour ([`murmel_engine::sides`], the
//! maintainer's cards of 2026-12-30): `display.sides`.

use murmel_engine::sides::Sides;
use murmel_engine::{Item, Rgb, Session};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::tools::{object, parse};
use crate::{Diagnostic, Run};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SidesInput {
    #[serde(default)]
    on: Option<bool>,
    #[serde(default)]
    volume_mesh: Option<bool>,
    #[serde(default)]
    item: Option<String>,
    /// `#RRGGBB`; null goes back to the colour of every inside.
    #[serde(default)]
    inside: Option<Rgb>,
    #[serde(default)]
    swap: Option<bool>,
}

/// Which surfaces show an inside colour, that colour, and what single
/// items have of their own.
pub(crate) fn sides_json(s: &Session) -> Value {
    let d = &s.display;
    let mesh = s.mesh_or_empty();
    let items: std::collections::BTreeSet<Item> = d
        .sides
        .inside
        .keys()
        .chain(&d.sides.swapped)
        .copied()
        .collect();
    let items: serde_json::Map<String, Value> = items
        .into_iter()
        .map(|i| {
            let own = json!({
                "inside": d.inside_color(&s.tokens, i).hex(),
                "swapped": d.sides.swapped.contains(&i),
            });
            (i.id(mesh), own)
        })
        .collect();
    json!({
        "on": d.sides.on,
        "volume_mesh": d.sides.mesh,
        "outside": s.tokens.mesh.field.geometry.hex(),
        "inside": s.tokens.mesh.field.geometry_inside.hex(),
        "mesh_two_sided": s.mesh.is_some() && d.mesh_two_sided(),
        "geometries_two_sided": (0..d.added.len())
            .filter(|&k| d.geometry_two_sided(k))
            .map(|k| Item::Geometry(k as u32).id(mesh))
            .collect::<Vec<_>>(),
        "items": items,
    })
}

pub(crate) fn sides(input: Value, s: &mut Session) -> Run {
    // null and left out differ, which the parsed input does not tell
    let colour_given = input.get("inside").is_some();
    let i: SidesInput = parse(input)?;
    if i.item.is_none() && (colour_given || i.swap.is_some()) {
        return Err(Diagnostic::new(
            "TOOL002",
            "inside and swap are of one item: name it (the inside colour of all is settings.set_colors, field, geometry_inside)",
        ));
    }
    let item = i
        .item
        .as_deref()
        .map(|id| {
            // the case's geometry goes by two names, as in geometry.set
            let id = if id == "geometry:case" { "mesh" } else { id };
            let it = crate::tools::item(s, id)?;
            Sides::takes(it).then_some(it).ok_or_else(|| {
                Diagnostic::new(
                    "VIEW002",
                    format!("{id} has no inside: only the mesh, its patches and geometries do"),
                )
            })
        })
        .transpose()?;
    let d = &mut s.display.sides;
    if let Some(on) = i.on {
        d.on = on;
    }
    if let Some(on) = i.volume_mesh {
        d.mesh = on;
    }
    if let Some(it) = item {
        match i.inside {
            Some(c) => {
                d.inside.insert(it, c);
            }
            None if colour_given => {
                d.inside.remove(&it);
            }
            None => {}
        }
        match i.swap {
            Some(true) => {
                d.swapped.insert(it);
            }
            Some(false) => {
                d.swapped.remove(&it);
            }
            None => {}
        }
    }
    s.redraw();
    Ok(sides_json(s))
}

pub(crate) fn sides_schema() -> Value {
    object(
        json!({
            "on": {"type": "boolean"},
            "volume_mesh": {"type": "boolean"},
            "item": {"type": "string"},
            "inside": {"oneOf": [{"type": "string", "pattern": "^#[0-9A-Fa-f]{6}$"}, {"type": "null"}]},
            "swap": {"type": "boolean"}
        }),
        &[],
    )
}
