//! The tools of the schlieren image ([`murmel_engine::schlieren`], the
//! maintainer's cards of 2026-12-09; stage 1 on planes, stage 2 along the
//! line of sight, [`murmel_engine::sight`]): `schlieren.set` makes or
//! changes it, `schlieren.clear` takes it away. Its eye is the item
//! `schlieren` of `display.visibility`.

use murmel_engine::Session;
use murmel_engine::derive::Refusal;
use murmel_engine::schlieren::{self, Look, MAX_SENSITIVITY, MIN_SENSITIVITY};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::tools::{display_json, finite, need_fields, object, parse};
use crate::{Diagnostic, Run};

fn refused(r: Refusal) -> Diagnostic {
    Diagnostic::new(r.code(), r.message())
}

/// The schlieren image as results give it.
pub(crate) fn schlieren_json(s: &Session) -> Value {
    let Some(x) = &s.display.schlieren else {
        return Value::Null;
    };
    let i = &x.image;
    let mut v = json!({
        "id": "schlieren",
        "field": schlieren::FIELD,
        "look": i.look,
        "sensitivity": i.sensitivity,
        "angle": i.angle,
        "light": i.light,
        "up": i.up,
        "source": i.source,
        "line_of_sight": i.line_of_sight,
        "shown": s.display.schlieren_shown(),
    });
    if i.line_of_sight
        && let Some(e) = s.sight_problem()
    {
        v["line_of_sight_problem"] = json!(e.message());
    }
    if let Some(set) = s.fields() {
        match schlieren::source(set, i) {
            Ok(src) => v["made_from"] = json!(src),
            Err(e) => v["problem"] = json!(e.message()),
        }
    }
    v
}

/// The light given by name (`view`, `x`, `-z`) or as a vector.
#[derive(Deserialize)]
#[serde(untagged)]
enum Light {
    Named(String),
    Vector([f64; 3]),
}

/// A field given (even as null) is `Some`.
fn some<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Option<String>>, D::Error> {
    Option::<String>::deserialize(d).map(Some)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SchlierenSet {
    #[serde(default)]
    look: Option<String>,
    #[serde(default)]
    sensitivity: Option<f64>,
    #[serde(default)]
    angle: Option<f64>,
    #[serde(default)]
    light: Option<Light>,
    #[serde(default)]
    up: Option<[f64; 3]>,
    #[serde(default, deserialize_with = "some")]
    source: Option<Option<String>>,
    #[serde(default)]
    line_of_sight: Option<bool>,
    #[serde(default)]
    enabled: Option<bool>,
}

pub(crate) fn schlieren_set(input: Value, s: &mut Session) -> Run {
    let i: SchlierenSet = parse(input)?;
    need_fields(s)?;
    let mut image = match &s.display.schlieren {
        Some(x) => x.image.clone(),
        None => s.start_schlieren(),
    };
    if let Some(l) = &i.look {
        image.look = Look::parse(l).ok_or_else(|| {
            Diagnostic::new(
                "SCHL002",
                format!(
                    "no look {l}; the looks are {}",
                    Look::ALL.map(Look::key).join(", ")
                ),
            )
        })?;
    }
    if let Some(k) = i.sensitivity {
        image.sensitivity = finite(k, "sensitivity")?;
    }
    if let Some(a) = i.angle {
        image.angle = finite(a, "angle")?;
    }
    match &i.light {
        Some(Light::Named(n)) if n == "view" => {
            let start = s.start_schlieren();
            image.light = start.light;
            image.up = start.up;
        }
        Some(Light::Named(n)) => {
            let a = schlieren::axis(n).ok_or_else(|| {
                Diagnostic::new(
                    "SCHL002",
                    format!("light {n}: give view, an axis (x, -y, +z) or three numbers"),
                )
            })?;
            image.light = a;
        }
        Some(Light::Vector(v)) => {
            for x in v {
                finite(*x, "light")?;
            }
            image.light = *v;
        }
        None => {}
    }
    if let Some(u) = i.up {
        for x in u {
            finite(x, "up")?;
        }
        image.up = u;
    }
    if let Some(src) = i.source {
        image.source = src;
    }
    if let Some(los) = i.line_of_sight {
        if los
            && let Some(m) = &s.mesh
            && (m.overview.is_some() || m.mesh.cell_count() == 0)
            && let Some(e) = s.sight_problem()
        {
            return Err(refused(e));
        }
        image.line_of_sight = los;
    }
    image
        .check()
        .map_err(|e| Diagnostic::new("SCHL002", format!("the schlieren image: {e}")))?;
    let show = i
        .enabled
        .unwrap_or(s.display.schlieren.is_none() || s.display.schlieren_shown());
    s.set_schlieren(image, show).map_err(refused)?;
    let mut out = display_json(s);
    out["schlieren"] = schlieren_json(s);
    Ok(out)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Empty {}

pub(crate) fn schlieren_clear(input: Value, s: &mut Session) -> Run {
    let _: Empty = parse(input)?;
    if s.display.schlieren.is_none() {
        return Err(Diagnostic::new("SCHL003", "there is no schlieren image"));
    }
    s.clear_schlieren().map_err(refused)?;
    Ok(display_json(s))
}

pub(crate) fn schlieren_set_schema() -> Value {
    let v3 = json!({"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3});
    object(
        json!({
            "look": {"enum": Look::ALL.map(Look::key).to_vec()},
            "sensitivity": {"type": "number", "minimum": MIN_SENSITIVITY, "maximum": MAX_SENSITIVITY},
            "angle": {"type": "number", "minimum": -360, "maximum": 360, "description": "the knife edge's angle in the image (degrees): 0 shows the gradient along the image's right, 90 along its up"},
            "light": {"oneOf": [
                {"type": "string", "description": "view (the view's direction; a 2-D mesh's thin axis) or an axis: x, -y, +z"},
                v3
            ]},
            "up": v3,
            "source": {"type": ["string", "null"], "description": "the field n is made from; null: the density, else the temperature"},
            "line_of_sight": {"type": "boolean", "description": "true: the image along the line of sight through the whole volume, as an optical schlieren system sees it (parallel light along the view, which turns orthographic); false: on the planes shown (slices, walls, a 2-D mesh)"},
            "enabled": {"type": "boolean"},
        }),
        &[],
    )
}

pub(crate) fn schlieren_clear_schema() -> Value {
    object(json!({}), &[])
}
