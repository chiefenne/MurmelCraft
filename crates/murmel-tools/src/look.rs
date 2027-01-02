//! The render settings' tools ([`murmel_engine::look`], the
//! maintainer's cards of 2026-12-21): `render.set` (the light, its
//! exposure, whether it follows the view), `render.material` (the
//! material of every surface, or an item's own) and `render.status`.

use std::path::PathBuf;
use std::sync::Arc;

use murmel_engine::Session;
use murmel_engine::display::Item;
use murmel_engine::look::{Environment, Look, Material, MaterialChange, Preset, UpAxis};
use murmel_engine::session::MAX_MATERIALS;
use murmel_engine::sky::Sky;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::tools::{object, parse};
use crate::{Diagnostic, Run};

fn bad(message: impl Into<String>) -> Diagnostic {
    Diagnostic::new("LOOK001", message)
}

pub(crate) fn material_json(m: &Material) -> Value {
    json!({
        "preset": m.preset().map(Preset::key),
        "color": m.color.map_or(json!("item"), |c| json!(c.hex())),
        "metallic": m.metallic,
        "roughness": m.roughness,
        "clearcoat": m.clearcoat,
        "clearcoat_roughness": m.clearcoat_roughness,
        "opacity": m.opacity,
        "refraction": m.refraction,
        "tint_depth": m.tint_depth,
    })
}

/// What the result says of the render settings.
pub(crate) fn status_json(s: &Session) -> Value {
    let l = &s.look;
    let mut items: serde_json::Map<String, Value> = s
        .display
        .materials
        .iter()
        .map(|(i, mat)| (i.id(s.mesh_or_empty()), material_json(mat)))
        .collect();
    if let Some(p) = &s.porous_material {
        items.insert("porous".into(), material_json(p));
    }
    if let Some(m) = s.particles.as_ref().and_then(|p| p.view().material) {
        items.insert("particles".into(), material_json(&m));
    }
    json!({
        "environment": l.environment.key(),
        "exposure": l.exposure,
        "sky": s.sky.as_ref().map(|k| {
            json!({
                "path": k.path,
                "width": k.size[0],
                "height": k.size[1],
                "sun": k.sun.is_some(),
                "elevation": k.elevation,
            })
        }),
        "sky_behind": l.sky_behind,
        "follow_view": l.follow_view,
        "physical": l.physical(),
        "smooth": l.smooth,
        "crease_deg": l.crease_deg,
        "up": l.up.key(),
        "floor": {
            "shown": l.floor.shown,
            "height": l.floor.height,
            "material": material_json(&l.floor.material),
        },
        "shadows": {
            "sun": l.shadows.sun,
            "azimuth": l.shadows.azimuth,
            "elevation": l.shadows.elevation,
            "ground": l.shadows.ground,
            "occlusion": l.shadows.occlusion,
        },
        "material": material_json(&l.material),
        "items": items,
        "presets": Preset::ALL.map(Preset::key),
        "environments": Environment::ALL.map(Environment::key),
    })
}

pub(crate) fn empty_schema() -> Value {
    object(json!({}), &[])
}

pub(crate) fn set_schema() -> Value {
    object(
        json!({
            "environment": {"enum": Environment::ALL.map(Environment::key)},
            "exposure": {
                "type": "number",
                "minimum": murmel_engine::look::MIN_EXPOSURE,
                "maximum": murmel_engine::look::MAX_EXPOSURE
            },
            "sky": {"type": "string"},
            "sky_behind": {"type": "boolean"},
            "follow_view": {"type": "boolean"},
            "sun": {"type": "boolean"},
            "azimuth": {"type": "number", "minimum": -180.0, "maximum": 180.0},
            "elevation": {
                "type": "number",
                "minimum": murmel_engine::look::MIN_ELEVATION,
                "maximum": 90.0
            },
            "ground": {"type": "boolean"},
            "occlusion": {"type": "number", "minimum": 0.0, "maximum": 1.0},
            "smooth": {"type": "boolean"},
            "crease_deg": {"type": "number", "minimum": 0.0, "maximum": 180.0},
            "up": {"enum": UpAxis::ALL.map(UpAxis::key)},
            "floor": {"type": "boolean"},
            "floor_height": {
                "type": "number",
                "minimum": -murmel_engine::look::MAX_FLOOR_HEIGHT,
                "maximum": murmel_engine::look::MAX_FLOOR_HEIGHT
            }
        }),
        &[],
    )
}

pub(crate) fn material_schema() -> Value {
    let unit = json!({"type": "number", "minimum": 0.0, "maximum": 1.0});
    object(
        json!({
            "item": {"type": "string"},
            "preset": {"enum": Preset::ALL.map(Preset::key)},
            "color": {"type": "string"},
            "metallic": unit,
            "roughness": unit,
            "clearcoat": unit,
            "clearcoat_roughness": unit,
            "opacity": {
                "type": "number",
                "minimum": murmel_engine::look::MIN_OPACITY,
                "maximum": 1.0
            },
            "refraction": {
                "type": "number",
                "minimum": 0.0,
                "maximum": murmel_engine::look::MAX_REFRACTION
            },
            "tint_depth": {
                "type": "number",
                "minimum": 0.0,
                "maximum": murmel_engine::look::MAX_TINT_DEPTH
            },
            "reset": {"type": "boolean"}
        }),
        &[],
    )
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SetInput {
    #[serde(default)]
    environment: Option<String>,
    #[serde(default)]
    exposure: Option<f32>,
    #[serde(default)]
    sky: Option<PathBuf>,
    #[serde(default)]
    sky_behind: Option<bool>,
    #[serde(default)]
    follow_view: Option<bool>,
    #[serde(default)]
    sun: Option<bool>,
    #[serde(default)]
    azimuth: Option<f32>,
    #[serde(default)]
    elevation: Option<f32>,
    #[serde(default)]
    ground: Option<bool>,
    #[serde(default)]
    occlusion: Option<f32>,
    #[serde(default)]
    smooth: Option<bool>,
    #[serde(default)]
    crease_deg: Option<f32>,
    #[serde(default)]
    up: Option<String>,
    #[serde(default)]
    floor: Option<bool>,
    #[serde(default)]
    floor_height: Option<f32>,
}

pub(crate) fn render_set(input: Value, s: &mut Session) -> Run {
    let i: SetInput = parse(input)?;
    let mut l: Look = s.look;
    if i.sky.is_some() {
        // it lies round the model, so it does not turn with the view
        l.environment = Environment::Sky;
        l.follow_view = false;
    }
    if let Some(b) = i.sky_behind {
        l.sky_behind = b;
    }
    if let Some(e) = &i.environment {
        l.environment = Environment::from_key(e).ok_or_else(|| {
            bad(format!(
                "no environment {e}; there are {}",
                Environment::ALL.map(Environment::key).join(", ")
            ))
        })?;
    }
    if let Some(x) = i.exposure {
        let (lo, hi) = (
            murmel_engine::look::MIN_EXPOSURE,
            murmel_engine::look::MAX_EXPOSURE,
        );
        if !(lo..=hi).contains(&x) {
            return Err(bad(format!("exposure {x} is outside {lo} to {hi} stops")));
        }
        l.exposure = x;
    }
    if let Some(f) = i.follow_view {
        l.follow_view = f;
    }
    if let Some(b) = i.smooth {
        l.smooth = b;
    }
    if let Some(x) = i.crease_deg {
        if !(0.0..=180.0).contains(&x) {
            return Err(bad(format!("crease_deg {x} is outside 0 to 180")));
        }
        l.crease_deg = x;
    }
    if let Some(u) = &i.up {
        l.up = UpAxis::from_key(u).ok_or_else(|| {
            bad(format!(
                "no up direction {u}; there are {}",
                UpAxis::ALL.map(UpAxis::key).join(", ")
            ))
        })?;
    }
    if let Some(b) = i.floor {
        l.floor.shown = b;
    }
    if let Some(x) = i.floor_height {
        let most = murmel_engine::look::MAX_FLOOR_HEIGHT;
        if !(-most..=most).contains(&x) {
            return Err(bad(format!(
                "floor_height {x} is outside -{most} to {most}"
            )));
        }
        l.floor.height = x;
    }
    let sh = &mut l.shadows;
    let range = |what: &str, x: f32, lo: f32, hi: f32| {
        if (lo..=hi).contains(&x) {
            Ok(x)
        } else {
            Err(bad(format!("{what} {x} is outside {lo} to {hi}")))
        }
    };
    if let Some(x) = i.azimuth {
        sh.azimuth = range("azimuth", x, -180.0, 180.0)?;
    }
    if let Some(x) = i.elevation {
        sh.elevation = range("elevation", x, murmel_engine::look::MIN_ELEVATION, 90.0)?;
    }
    if let Some(x) = i.occlusion {
        sh.occlusion = range("occlusion", x, 0.0, 1.0)?;
    }
    if let Some(b) = i.sun {
        sh.sun = b;
    }
    if let Some(b) = i.ground {
        sh.ground = b;
    }
    if let Some(p) = &i.sky {
        let sky = Sky::read(p).map_err(|e| Diagnostic::new(e.code, e.message))?;
        s.sky = Some(Arc::new(sky));
    } else if l.environment == Environment::Sky && s.sky.is_none() {
        return Err(bad("no sky of your own is open; give its file with sky"));
    }
    s.look = l;
    Ok(status_json(s))
}

/// What `render.material` changes: every surface's material, the
/// porous structure's, the SPH liquid's or an item's.
enum Target {
    All,
    Porous,
    Particles,
    Floor,
    Item(Item),
}

fn target(s: &Session, id: Option<&str>) -> Result<Target, Diagnostic> {
    match id {
        None | Some("all") => Ok(Target::All),
        Some("porous") => Ok(Target::Porous),
        Some("particles") if s.particles.is_some() => Ok(Target::Particles),
        Some("floor") => Ok(Target::Floor),
        Some(id) => {
            let it = crate::tools::item(s, id)?;
            match it {
                Item::Mesh
                | Item::MeshSurface
                | Item::Geometry(_)
                | Item::Slice(_)
                | Item::Iso(_)
                | Item::Stream(_)
                | Item::Surface(_)
                | Item::Datum(_)
                | Item::Liquid
                | Item::Arrows
                | Item::Parcels
                | Item::Devices => Ok(Target::Item(it)),
                _ => Err(bad(format!(
                    "{id} takes no material of its own: the mesh (geometry:case), its surface (geometry:surface), the added geometries and the results with faces (slices, iso-surfaces, streamlines, surface values, datum surfaces, the liquid, arrows, parcels, devices) do, and all, porous, floor and, with SPH particles open, particles"
                ))),
            }
        }
    }
}

pub(crate) fn render_material(input: Value, s: &mut Session) -> Run {
    let c: MaterialChange = parse(input)?;
    let t = target(s, c.item.as_deref())?;
    let now = match &t {
        Target::All => s.look.material,
        Target::Porous => s.porous_material.unwrap_or(s.look.material),
        Target::Floor => s.look.floor.material,
        Target::Particles => s
            .particles
            .as_ref()
            .and_then(|p| p.view().material)
            .unwrap_or(s.look.material),
        Target::Item(i) => s
            .display
            .materials
            .get(i)
            .copied()
            .unwrap_or(s.look.material),
    };
    let m = if c.reset {
        match &t {
            Target::All | Target::Floor => Material::default(),
            _ => s.look.material,
        }
    } else {
        c.apply(now).map_err(bad)?
    };
    match t {
        Target::All => s.look.material = m,
        Target::Porous => s.porous_material = (!c.reset).then_some(m),
        Target::Floor => s.look.floor.material = m,
        Target::Particles => {
            if let Some(p) = &mut s.particles {
                p.set_material((!c.reset).then_some(m));
            }
        }
        Target::Item(i) => {
            if c.reset {
                s.display.materials.remove(&i);
            } else {
                let full = !s.display.materials.contains_key(&i)
                    && s.display.materials.len() + 1 >= MAX_MATERIALS;
                if full {
                    return Err(Diagnostic::new(
                        "LOOK002",
                        format!(
                            "{} items have materials of their own already, the most a picture draws; reset one first",
                            MAX_MATERIALS - 1
                        ),
                    ));
                }
                s.display.materials.insert(i, m);
            }
        }
    }
    Ok(status_json(s))
}

pub(crate) fn render_status(_input: Value, s: &mut Session) -> Run {
    Ok(status_json(s))
}
