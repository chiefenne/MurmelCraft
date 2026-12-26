//! The tools of surface values ([`murmel_engine::surface_values`], plan
//! "Geometries, transparency and surface values", stage 3):
//! `surface.set` and `surface.clear`. A surface values result paints the
//! field shown on boundary patches (all of them unless named), apart
//! from the geometry's eye and look.

use murmel_engine::surface_values::MAX_SURFACES;
use murmel_engine::{ColorBy, Item, Session};
use murmel_mesh::Component;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::tools::{display_json, field_choice, need_fields, object, parse};
use crate::{Diagnostic, Run};

/// Surface values `k` as the result lists them.
pub(crate) fn surface_json(s: &Session, k: usize) -> Value {
    let Some((sv, m)) = s.display.surfaces.get(k).zip(s.mesh.as_ref()) else {
        return Value::Null;
    };
    let faces = (0..m.mesh.boundary.len())
        .filter(|&b| {
            m.mesh
                .boundary_patch
                .get(b)
                .is_some_and(|&p| sv.keeps(&m.mesh, p))
        })
        .count();
    json!({
        "id": format!("surface:{}", k + 1),
        "patches": if sv.patches.is_empty() { json!("all") } else { json!(sv.patches) },
        "enabled": sv.enabled,
        "faces": faces,
        "opacity": s.display.opacity_of(Item::Surface(k as u32)),
    })
}

/// The surface values `n` names (counted from 1), else the current one.
fn index(s: &Session, n: Option<usize>) -> Result<Option<usize>, Diagnostic> {
    match n {
        Some(n) if n >= 1 && n <= s.display.surfaces.len() => Ok(Some(n - 1)),
        Some(n) => Err(Diagnostic::new(
            "SURF001",
            format!(
                "no surface values {n}; there are {} (surface:1 is the first)",
                s.display.surfaces.len()
            ),
        )),
        None => Ok(s.display.current_surface()),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SurfaceSet {
    #[serde(default)]
    surface: Option<usize>,
    #[serde(default)]
    new: bool,
    #[serde(default)]
    patches: Option<Vec<String>>,
    #[serde(default)]
    enabled: Option<bool>,
    #[serde(default)]
    field: Option<String>,
    #[serde(default)]
    component: Option<Component>,
}

pub(crate) fn surface_set(input: Value, s: &mut Session) -> Run {
    let i: SurfaceSet = parse(input)?;
    need_fields(s)?;
    if i.new && i.surface.is_some() {
        return Err(Diagnostic::new(
            "TOOL002",
            "give either new or surface, not both",
        ));
    }
    let at = if i.new { None } else { index(s, i.surface)? };
    if at.is_none() && s.display.surfaces.len() >= MAX_SURFACES {
        return Err(Diagnostic::new(
            "SURF002",
            format!("{MAX_SURFACES} surface values are the most"),
        ));
    }
    if let (Some(names), Some(m)) = (&i.patches, &s.mesh)
        && let Some(n) = names
            .iter()
            .find(|n| !m.mesh.patches.iter().any(|p| p.name == **n))
    {
        let have: Vec<&str> = m.mesh.patches.iter().map(|p| p.name.as_str()).collect();
        return Err(Diagnostic::new(
            "PATCH002",
            format!("no patch {n}; the mesh has {}", have.join(", ")),
        ));
    }
    // The values are the field shown: the one named, else the one shown,
    // else the file's first.
    if i.field.is_some() || i.component.is_some() || s.display.color_by != ColorBy::Field {
        let name = i
            .field
            .clone()
            .or_else(|| s.display.field.as_ref().map(|f| f.name.clone()));
        let choice = field_choice(s, name.as_deref(), i.component)?;
        crate::defaults::adopt_style(s, &choice.name);
        s.display.field = Some(choice);
        if s.display.color_by != ColorBy::Field {
            s.display.color_before = Some(s.display.color_by);
            s.display.color_by = ColorBy::Field;
        }
    }
    let mut sv = at
        .map(|k| s.display.surfaces[k].clone())
        .unwrap_or_default();
    if let Some(p) = i.patches {
        let mut seen = Vec::new();
        for n in p {
            if !seen.contains(&n) {
                seen.push(n);
            }
        }
        sv.patches = seen;
    }
    if let Some(on) = i.enabled {
        sv.enabled = on;
    }
    let k = match at {
        Some(k) => {
            s.display.surfaces[k] = sv;
            k
        }
        None => {
            s.display
                .selection
                .retain(|i| !matches!(i, Item::Surface(_)));
            s.display.surfaces.push(sv);
            s.display.surfaces.len() - 1
        }
    };
    s.redraw();
    let mut out = display_json(s);
    out["surface"] = surface_json(s, k);
    Ok(out)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SurfaceClear {
    #[serde(default)]
    surface: Option<usize>,
    #[serde(default)]
    all: bool,
}

pub(crate) fn surface_clear(input: Value, s: &mut Session) -> Run {
    let i: SurfaceClear = parse(input)?;
    crate::tools::need_mesh(s)?;
    if i.all {
        while !s.display.surfaces.is_empty() {
            s.display.remove_surface(s.display.surfaces.len() - 1);
        }
    } else {
        match index(s, i.surface)? {
            Some(k) => {
                s.display.remove_surface(k);
            }
            None => {
                return Err(Diagnostic::new("SURF001", "no surface values to remove"));
            }
        }
    }
    s.redraw();
    Ok(display_json(s))
}

pub(crate) fn surface_set_schema() -> Value {
    object(
        json!({
            "surface": {"type": "integer", "minimum": 1},
            "new": {"type": "boolean"},
            "patches": {"type": "array", "items": {"type": "string"}},
            "enabled": {"type": "boolean"},
            "field": {"type": "string"},
            "component": {"enum": ["magnitude", "x", "y", "z"]},
        }),
        &[],
    )
}

pub(crate) fn surface_clear_schema() -> Value {
    object(
        json!({
            "surface": {"type": "integer", "minimum": 1},
            "all": {"type": "boolean"},
        }),
        &[],
    )
}
