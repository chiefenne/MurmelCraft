//! The tools of datum surfaces ([`murmel_engine::datum`], plan
//! "Geometries, transparency and surface values", stage 6): `datum.set`,
//! `datum.clear` and `datum.list`.

use murmel_engine::cutout::Shape;
use murmel_engine::datum::{Datum, MAX_DATUMS};
use murmel_engine::{Item, Session};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::tools::{display_json, finite, need_mesh, object, parse};
use crate::{Diagnostic, Run};

/// Datum surface `k` as the result lists it.
pub(crate) fn datum_json(s: &Session, k: usize) -> Value {
    let Some(d) = s.display.datums.get(k) else {
        return Value::Null;
    };
    let faces = s.mesh.as_ref().map_or(0, |m| {
        m.surface
            .item_faces
            .iter()
            .filter(|(i, _)| *i == Item::Datum(k as u32))
            .map(|(_, r)| r.len() / 3)
            .sum::<usize>()
    });
    let mut v = json!({
        "id": format!("datum:{}", k + 1),
        "enabled": d.enabled,
        "triangles": faces,
        "opacity": s.display.opacity_of(Item::Datum(k as u32)),
    });
    match d.geometry {
        Some(n) => v["geometry"] = json!(format!("geometry:{n}")),
        None => {
            v["shape"] = json!(d.shape);
            v["centre"] = json!(d.centre);
            v["size"] = json!(d.size);
            v["axis"] = json!(d.axis);
        }
    }
    v
}

/// The datum surface `n` names (counted from 1), else the current one.
fn index(s: &Session, n: Option<usize>) -> Result<Option<usize>, Diagnostic> {
    match n {
        Some(n) if n >= 1 && n <= s.display.datums.len() => Ok(Some(n - 1)),
        Some(n) => Err(Diagnostic::new(
            "DATUM001",
            format!(
                "no datum surface {n}; there are {} (datum:1 is the first)",
                s.display.datums.len()
            ),
        )),
        None => Ok(s.display.current_datum()),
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
struct DatumSet {
    #[serde(default)]
    datum: Option<usize>,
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
    /// An added geometry's id, or null for the shape again.
    #[serde(default, deserialize_with = "some")]
    geometry: Option<Option<String>>,
    #[serde(default)]
    enabled: Option<bool>,
}

/// A field given (even as null) is `Some`.
fn some<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Option<String>>, D::Error> {
    Option::<String>::deserialize(d).map(Some)
}

pub(crate) fn datum_set(input: Value, s: &mut Session) -> Run {
    let i: DatumSet = parse(input)?;
    need_mesh(s)?;
    if i.new && i.datum.is_some() {
        return Err(Diagnostic::new(
            "TOOL002",
            "give either new or datum, not both",
        ));
    }
    let at = if i.new { None } else { index(s, i.datum)? };
    if at.is_none() && s.display.datums.len() >= MAX_DATUMS {
        return Err(Diagnostic::new(
            "DATUM002",
            format!("{MAX_DATUMS} datum surfaces are the most"),
        ));
    }
    let mut d = match at {
        Some(k) => s.display.datums[k],
        None => {
            // A new one: a sphere (else the shape given) a quarter of the
            // mesh's smallest side across, about its centre.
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
                    [0, 1, 2].map(|k| (b.max[k] - b.min[k]).max(1e-9)),
                )
            };
            let small = side.iter().copied().fold(f64::INFINITY, f64::min);
            let shape = i.shape.unwrap_or(Shape::Sphere);
            let size = match shape {
                Shape::Sphere => [0.5 * small; 3],
                Shape::Box => side.map(|x| 0.5 * x),
                Shape::Cylinder => [0.5 * small, 0.5 * small, 0.5 * side[2]],
            };
            Datum::new(shape, centre, size)
        }
    };
    if let Some(sh) = i.shape {
        d.shape = sh;
    }
    if let Some(p) = i.centre {
        for v in p {
            finite(v, "centre")?;
        }
        d.centre = p;
    }
    match i.size {
        Some(Size::One(x)) => d.size = [finite(x, "size")?; 3],
        Some(Size::Three(x)) => {
            for v in x {
                finite(v, "size")?;
            }
            d.size = x;
        }
        None => {}
    }
    if let Some(r) = i.radius {
        let w = 2.0 * finite(r, "radius")?;
        d.size[0] = w;
        d.size[1] = w;
        if d.shape == Shape::Sphere {
            d.size[2] = w;
        }
    }
    if let Some(l) = i.length {
        d.size[2] = finite(l, "length")?;
    }
    if let Some(a) = i.axis {
        for v in a {
            finite(v, "axis")?;
        }
        d.axis = a;
    }
    // A shape given without a geometry goes back to the shape.
    if i.geometry.is_none()
        && (i.shape.is_some() || i.centre.is_some() || i.size.is_some() || i.radius.is_some())
    {
        d.geometry = None;
    }
    if let Some(g) = &i.geometry {
        d.geometry = match g.as_deref() {
            None => None,
            Some(id) => {
                let m = s.mesh.as_ref().map(|m| &m.mesh);
                let n = m
                    .and_then(|m| Item::parse(id, m))
                    .and_then(|it| match it {
                        Item::Geometry(k) if (k as usize) < s.display.added.len() => Some(k + 1),
                        _ => None,
                    })
                    .ok_or_else(|| {
                        Diagnostic::new(
                            "DATUM003",
                            format!(
                                "{id} is no added geometry; there are {} (geometry:1 is the first)",
                                s.display.added.len()
                            ),
                        )
                    })?;
                Some(n)
            }
        };
    }
    if let Some(e) = i.enabled {
        d.enabled = e;
    }
    if let Some(p) = d.problem() {
        return Err(Diagnostic::new(
            "DATUM004",
            format!("the datum surface: {p}"),
        ));
    }
    let k = match at {
        Some(k) => {
            s.display.datums[k] = d;
            k
        }
        None => {
            s.display.datums.push(d);
            s.display.datums.len() - 1
        }
    };
    s.redraw();
    let mut out = display_json(s);
    out["datum"] = datum_json(s, k);
    Ok(out)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DatumClear {
    #[serde(default)]
    datum: Option<usize>,
    #[serde(default)]
    all: bool,
}

pub(crate) fn datum_clear(input: Value, s: &mut Session) -> Run {
    let i: DatumClear = parse(input)?;
    need_mesh(s)?;
    if i.all {
        while !s.display.datums.is_empty() {
            s.display.remove_datum(s.display.datums.len() - 1);
        }
    } else {
        match index(s, i.datum)? {
            Some(k) => {
                s.display.remove_datum(k);
            }
            None => return Err(Diagnostic::new("DATUM001", "no datum surface to remove")),
        }
    }
    s.redraw();
    Ok(display_json(s))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Empty {}

pub(crate) fn datum_list(input: Value, s: &mut Session) -> Run {
    let _: Empty = parse(input)?;
    Ok(json!({
        "datums": (0..s.display.datums.len()).map(|k| datum_json(s, k)).collect::<Vec<_>>()
    }))
}

pub(crate) fn datum_set_schema() -> Value {
    let v3 = json!({"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3});
    object(
        json!({
            "datum": {"type": "integer", "minimum": 1},
            "new": {"type": "boolean"},
            "shape": {"enum": ["box", "sphere", "cylinder"]},
            "centre": v3,
            "size": {"oneOf": [{"type": "number", "exclusiveMinimum": 0}, v3]},
            "radius": {"type": "number", "exclusiveMinimum": 0},
            "length": {"type": "number", "exclusiveMinimum": 0},
            "axis": v3,
            "geometry": {"type": ["string", "null"]},
            "enabled": {"type": "boolean"},
        }),
        &[],
    )
}

pub(crate) fn datum_clear_schema() -> Value {
    object(
        json!({
            "datum": {"type": "integer", "minimum": 1},
            "all": {"type": "boolean"},
        }),
        &[],
    )
}

pub(crate) fn datum_list_schema() -> Value {
    object(json!({}), &[])
}
