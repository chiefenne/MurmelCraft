//! The tools of cutouts ([`murmel_engine::cutout`], plan "Geometries,
//! transparency and surface values", stage 5): `cutout.set`,
//! `cutout.clear` and `cutout.list`; and what a clip plane or a cutout
//! cuts (`targets`, [`murmel_engine::targets`]), read the same way for
//! both.

use murmel_engine::cutout::{Cutout, MAX_CUTOUTS, Shape};
use murmel_engine::targets::{ItemSet, Targets};
use murmel_engine::{Item, Session};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::tools::{display_json, finite, need_mesh, object, parse};
use crate::{Diagnostic, Run};

/// What `v` names as targets: `all`, `geometry`, `results`, or a list of
/// item ids (geometry:case, geometry:<n>, slice:<n>, iso:<n>,
/// surface:<n>, stream:<n>, arrows, parcels, devices).
pub(crate) fn targets_input(v: &Value) -> Result<Targets, Diagnostic> {
    let bad = |what: String| {
        Diagnostic::new(
            "CUT003",
            format!(
                "targets: {what}; give all, geometry, results or a list of ids (geometry:case, geometry:<n>, slice:<n>, iso:<n>, surface:<n>, stream:<n>, arrows, parcels, devices)"
            ),
        )
    };
    match v {
        Value::String(s) => match s.as_str() {
            "all" => Ok(Targets::All),
            "geometry" => Ok(Targets::Geometry),
            "results" => Ok(Targets::Results),
            other => Err(bad(format!("{other} is none of all, geometry, results"))),
        },
        Value::Array(ids) => {
            let mut set = ItemSet::default();
            for id in ids {
                let s = id
                    .as_str()
                    .ok_or_else(|| bad(format!("{id} is not an id")))?;
                let item = murmel_engine::targets::parse(s)
                    .ok_or_else(|| bad(format!("{s} cannot be cut")))?;
                set.insert(item);
            }
            if set.is_empty() {
                return Err(bad("the list is empty".into()));
            }
            Ok(Targets::Items(set))
        }
        other => Err(bad(format!("{other} is neither a word nor a list"))),
    }
}

/// The schema of a targets input.
pub(crate) fn targets_schema() -> Value {
    json!({
        "oneOf": [
            {"enum": ["all", "geometry", "results"]},
            {"type": "array", "items": {"type": "string"}, "minItems": 1},
        ]
    })
}

/// Targets as a result lists them.
pub(crate) fn targets_json(t: &Targets) -> Value {
    match t {
        Targets::Items(set) => json!(
            set.items()
                .into_iter()
                .map(murmel_engine::targets::id)
                .collect::<Vec<_>>()
        ),
        other => json!(other.key()),
    }
}

/// Cutout `k` as the result lists it.
pub(crate) fn cutout_json(s: &Session, k: usize) -> Value {
    let Some(c) = s.display.cutouts.get(k) else {
        return Value::Null;
    };
    json!({
        "id": format!("cutout:{}", k + 1),
        "shape": c.shape,
        "centre": c.centre,
        "size": c.size,
        "axis": c.axis,
        "invert": c.invert,
        "targets": targets_json(&c.targets),
        "enabled": c.enabled,
    })
}

fn cutouts_json(s: &Session) -> Value {
    json!(
        (0..s.display.cutouts.len())
            .map(|k| cutout_json(s, k))
            .collect::<Vec<_>>()
    )
}

/// The cutout `n` names (counted from 1), else the current one.
fn index(s: &Session, n: Option<usize>) -> Result<Option<usize>, Diagnostic> {
    match n {
        Some(n) if n >= 1 && n <= s.display.cutouts.len() => Ok(Some(n - 1)),
        Some(n) => Err(Diagnostic::new(
            "CUT001",
            format!(
                "no cutout {n}; there are {} (cutout:1 is the first)",
                s.display.cutouts.len()
            ),
        )),
        None => Ok(s.display.current_cutout()),
    }
}

/// A size given as one number (every side) or three.
#[derive(Deserialize)]
#[serde(untagged)]
enum Size {
    One(f64),
    Three([f64; 3]),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CutoutSet {
    #[serde(default)]
    cutout: Option<usize>,
    #[serde(default)]
    new: bool,
    #[serde(default)]
    shape: Option<Shape>,
    #[serde(default)]
    centre: Option<[f64; 3]>,
    #[serde(default)]
    size: Option<Size>,
    #[serde(default)]
    radius: Option<f64>,
    #[serde(default)]
    length: Option<f64>,
    #[serde(default)]
    axis: Option<[f64; 3]>,
    #[serde(default)]
    invert: Option<bool>,
    #[serde(default)]
    targets: Option<Value>,
    #[serde(default)]
    enabled: Option<bool>,
}

pub(crate) fn cutout_set(input: Value, s: &mut Session) -> Run {
    let i: CutoutSet = parse(input)?;
    need_mesh(s)?;
    if i.new && i.cutout.is_some() {
        return Err(Diagnostic::new(
            "TOOL002",
            "give either new or cutout, not both",
        ));
    }
    let at = if i.new { None } else { index(s, i.cutout)? };
    if at.is_none() && s.display.cutouts.len() >= MAX_CUTOUTS {
        return Err(Diagnostic::new(
            "CUT002",
            format!("{MAX_CUTOUTS} cutouts are the most"),
        ));
    }
    let mut c = match at {
        Some(k) => s.display.cutouts[k],
        None => {
            // A new one: a quarter of the mesh's box about its centre,
            // the near corner's quarter taken away where it shows most.
            let b = s
                .mesh
                .as_ref()
                .map(|m| m.mesh.bounds())
                .unwrap_or_else(murmel_mesh::Bounds::empty);
            let (centre, side) = if b.is_empty() {
                ([0.0; 3], [1.0; 3])
            } else {
                (
                    b.center(),
                    [0, 1, 2].map(|k| 0.5 * (b.max[k] - b.min[k]).max(1e-9)),
                )
            };
            let shape = i.shape.unwrap_or_default();
            let side = match shape {
                Shape::Box => side,
                Shape::Sphere => [side.iter().copied().fold(f64::INFINITY, f64::min).max(1e-9); 3],
                Shape::Cylinder => {
                    let d = side[0].min(side[1]);
                    [d, d, 2.0 * side[2]]
                }
            };
            Cutout::new(shape, centre, side)
        }
    };
    if let Some(sh) = i.shape
        && sh != c.shape
    {
        c.shape = sh;
    }
    if let Some(p) = i.centre {
        for v in p {
            finite(v, "centre")?;
        }
        c.centre = p;
    }
    match i.size {
        Some(Size::One(x)) => c.size = [finite(x, "size")?; 3],
        Some(Size::Three(x)) => {
            for v in x {
                finite(v, "size")?;
            }
            c.size = x;
        }
        None => {}
    }
    if let Some(r) = i.radius {
        let d = 2.0 * finite(r, "radius")?;
        c.size[0] = d;
        c.size[1] = d;
        if c.shape == Shape::Sphere {
            c.size[2] = d;
        }
    }
    if let Some(l) = i.length {
        c.size[2] = finite(l, "length")?;
    }
    if let Some(a) = i.axis {
        for v in a {
            finite(v, "axis")?;
        }
        c.axis = a;
    }
    if let Some(inv) = i.invert {
        c.invert = inv;
    }
    if let Some(t) = &i.targets {
        c.targets = targets_input(t)?;
    }
    if let Some(e) = i.enabled {
        c.enabled = e;
    }
    if let Some(p) = c.problem() {
        return Err(Diagnostic::new("CUT004", format!("the cutout: {p}")));
    }
    let k = match at {
        Some(k) => {
            s.display.cutouts[k] = c;
            k
        }
        None => {
            s.display
                .selection
                .retain(|i| !matches!(i, Item::Cutout(_)));
            s.display.cutouts.push(c);
            s.display.cutouts.len() - 1
        }
    };
    s.redraw();
    let mut out = display_json(s);
    out["cutout"] = cutout_json(s, k);
    Ok(out)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CutoutClear {
    #[serde(default)]
    cutout: Option<usize>,
    #[serde(default)]
    all: bool,
}

pub(crate) fn cutout_clear(input: Value, s: &mut Session) -> Run {
    let i: CutoutClear = parse(input)?;
    need_mesh(s)?;
    if i.all {
        while !s.display.cutouts.is_empty() {
            s.display.remove_cutout(s.display.cutouts.len() - 1);
        }
    } else {
        match index(s, i.cutout)? {
            Some(k) => {
                s.display.remove_cutout(k);
            }
            None => return Err(Diagnostic::new("CUT001", "no cutout to remove")),
        }
    }
    s.redraw();
    Ok(display_json(s))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Empty {}

pub(crate) fn cutout_list(input: Value, s: &mut Session) -> Run {
    let _: Empty = parse(input)?;
    Ok(json!({ "cutouts": cutouts_json(s) }))
}

pub(crate) fn cutout_set_schema() -> Value {
    let v3 = json!({"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3});
    object(
        json!({
            "cutout": {"type": "integer", "minimum": 1},
            "new": {"type": "boolean"},
            "shape": {"enum": ["box", "sphere", "cylinder"]},
            "centre": v3,
            "size": {"oneOf": [{"type": "number", "exclusiveMinimum": 0}, v3]},
            "radius": {"type": "number", "exclusiveMinimum": 0},
            "length": {"type": "number", "exclusiveMinimum": 0},
            "axis": v3,
            "invert": {"type": "boolean"},
            "targets": targets_schema(),
            "enabled": {"type": "boolean"},
        }),
        &[],
    )
}

pub(crate) fn cutout_clear_schema() -> Value {
    object(
        json!({
            "cutout": {"type": "integer", "minimum": 1},
            "all": {"type": "boolean"},
        }),
        &[],
    )
}

pub(crate) fn cutout_list_schema() -> Value {
    object(json!({}), &[])
}
