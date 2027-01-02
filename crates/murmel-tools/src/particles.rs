//! The tools of SPH particles ([`murmel_engine::particles`]):
//! `particles.open`, `particles.set` and `particles.clear`. They need no
//! mesh: an SPH run has none, a run coupled to the finite volume solver
//! shows its particles inside its mesh.

use std::path::PathBuf;

use murmel_engine::Session;
use murmel_engine::defaults::Kind;
use murmel_engine::field::{FieldChoice, RangeMode};
use murmel_engine::particles::{
    Cut, Form, MAX_SCALE, ParticleView, Particles, Section, Show, Slab,
};
use murmel_mesh::{Component, MeshError};
use serde::{Deserialize, Deserializer};
use serde_json::{Value, json};

use crate::tools::{RangeKey, camera_json, object, parse};
use crate::{Diagnostic, Run};

fn read_error(e: MeshError) -> Diagnostic {
    Diagnostic::new(e.code, e.message)
}

fn bad(m: String) -> Diagnostic {
    Diagnostic::new("SPH003", m)
}

fn need(s: &Session) -> Result<&Particles, Diagnostic> {
    s.particles.as_ref().ok_or_else(|| {
        Diagnostic::new(
            "SPH001",
            "no particles are open; open a particle file with particles.open",
        )
    })
}

/// What the results say of the particles (null without any).
pub(crate) fn particles_json(s: &Session) -> Value {
    let Some(p) = &s.particles else {
        return Value::Null;
    };
    let (f, v) = (&p.file, p.view());
    let fields: Vec<Value> = f
        .columns
        .iter()
        .map(|c| json!({"name": c.name, "components": c.components, "unit": c.unit}))
        .collect();
    json!({
        "path": v.path,
        "format": f.attrs.get("format"),
        "time": f.time,
        "step": f.step,
        "count": f.len(),
        "drawn": p.drawn_count(),
        "spacing": f.spacing,
        "spacing_estimated": !f.spacing_given,
        "smoothing_length": f.smoothing_length,
        "bounds": p.bounds().map(|b| json!({"min": b.min, "max": b.max})),
        "fields": fields,
        "enabled": v.enabled,
        "show": v.show.key(),
        "fluid": v.fluid,
        "fluids": f.fluids(),
        "body": v.body,
        "color": v.color,
        "color_range": p.color_range(),
        "scale": v.scale,
        "slab": v.slab,
        "form": v.form.key(),
        "detail": v.detail,
        "thin": v.thin,
        "section": v.section,
        "liquid": p.liquid().map(|l| json!({
            "volume": l.facts.volume,
            "volume_drawn": l.facts.drawn,
            "volume_lost": l.facts.lost,
            "pieces": l.facts.pieces,
            "bubbles": l.facts.bubbles,
            "thin_share": l.facts.thin,
            "vertices": l.vertices,
            "detail": l.detail,
            "fluid": l.fluid,
        })),
        "map": v.map,
        "reverse": v.reverse,
        "range": v.range,
    })
}

fn done(s: &Session) -> Run {
    Ok(json!({"particles": particles_json(s), "camera": camera_json(s)}))
}

/// Read a particle file into the session: the settings of the particles
/// shown stay (the next step of the run looks the same); the first ones
/// are coloured by speed. Without anything to look at before, the view
/// frames them.
pub fn open_particles(s: &mut Session, path: PathBuf) -> Result<(), Diagnostic> {
    let file = murmel_mesh::particles::Particles::read(&path).map_err(read_error)?;
    let view = s.particles.as_ref().map(|p| p.view().clone());
    let first = view.is_none() && s.mesh.is_none();
    let fresh = view.is_none();
    let view = view.unwrap_or_else(|| {
        let mut v = ParticleView::new(path.clone());
        v.color = ParticleView::default_color(&file);
        crate::defaults::fresh(s, Kind::Particles, v)
    });
    let surface = view.form == Form::Surface;
    let again = (fresh && surface).then(|| view.clone());
    let p = match (Particles::new(file, view), again) {
        // A two-dimensional run has no surface: your default does not
        // keep it from opening.
        (Err(_), Some(mut v)) => {
            v.form = Form::Spheres;
            let file = murmel_mesh::particles::Particles::read(&path).map_err(read_error)?;
            Particles::new(file, v)
        }
        (p, _) => p,
    }
    .map_err(read_error)?;
    s.set_particles(Some(p));
    if first {
        s.fit();
    }
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OpenInput {
    path: PathBuf,
}

pub(crate) fn particles_open(input: Value, s: &mut Session) -> Run {
    let i: OpenInput = parse(input)?;
    open_particles(s, i.path)?;
    done(s)
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Axis {
    X,
    Y,
    Z,
}

/// A slab as given: what is left out stays as it was.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SlabInput {
    #[serde(default)]
    axis: Option<Axis>,
    #[serde(default)]
    normal: Option<[f64; 3]>,
    #[serde(default)]
    at: Option<f64>,
    #[serde(default)]
    thickness: Option<f64>,
}

/// A section as given: what is left out stays as it was.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SectionInput {
    #[serde(default)]
    axis: Option<Axis>,
    #[serde(default)]
    normal: Option<[f64; 3]>,
    #[serde(default)]
    at: Option<f64>,
    #[serde(default)]
    cut: Option<Cut>,
}

/// A key given as null is `Some(None)`, one left out `None`.
fn some<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> Result<Option<Option<T>>, D::Error> {
    Option::<T>::deserialize(d).map(Some)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SetInput {
    #[serde(default)]
    enabled: Option<bool>,
    #[serde(default)]
    show: Option<Show>,
    #[serde(default, deserialize_with = "some")]
    fluid: Option<Option<u32>>,
    #[serde(default, deserialize_with = "some")]
    body: Option<Option<u32>>,
    /// A particle field, or `solid`.
    #[serde(default)]
    color: Option<String>,
    #[serde(default)]
    component: Option<Component>,
    #[serde(default)]
    scale: Option<f64>,
    #[serde(default, deserialize_with = "some")]
    slab: Option<Option<SlabInput>>,
    #[serde(default)]
    form: Option<Form>,
    #[serde(default)]
    detail: Option<u32>,
    #[serde(default)]
    thin: Option<bool>,
    #[serde(default, deserialize_with = "some")]
    section: Option<Option<SectionInput>>,
    #[serde(default)]
    map: Option<String>,
    #[serde(default)]
    reverse: Option<bool>,
    #[serde(default)]
    range: Option<RangeKey>,
    #[serde(default)]
    min: Option<f64>,
    #[serde(default)]
    max: Option<f64>,
}

/// The plane asked for by its axis or normal and its place: across x
/// through the middle of the particles unless given or set before
/// (`old`); a plane turned goes through the middle again.
fn plane(
    what: &str,
    (axis, normal, at): (Option<Axis>, Option<[f64; 3]>, Option<f64>),
    old: Option<([f64; 3], f64)>,
    p: &Particles,
) -> Result<([f64; 3], f64), Diagnostic> {
    let normal = match (axis, normal) {
        (Some(_), Some(_)) => return Err(bad(format!("{what}: give axis or normal, not both"))),
        (Some(Axis::X), None) => [1.0, 0.0, 0.0],
        (Some(Axis::Y), None) => [0.0, 1.0, 0.0],
        (Some(Axis::Z), None) => [0.0, 0.0, 1.0],
        (None, Some(n)) => murmel_engine::clip::unit(n)
            .ok_or_else(|| bad(format!("{what}: the normal must be finite and not zero")))?,
        (None, None) => old.map_or([1.0, 0.0, 0.0], |o| o.0),
    };
    let c = p.file.origin;
    let middle = (0..3).map(|k| normal[k] * c[k]).sum();
    let before = old.filter(|o| o.0 == normal).map(|o| o.1);
    Ok((normal, at.or(before).unwrap_or(middle)))
}

/// The section asked for. The side the view looks from (`back` points
/// to the eye) is cut away unless said otherwise.
fn section(i: SectionInput, p: &Particles, back: [f64; 3]) -> Result<Section, Diagnostic> {
    let old = p.view().section;
    let (normal, at) = plane(
        "section",
        (i.axis, i.normal, i.at),
        old.map(|s| (s.normal, s.at)),
        p,
    )?;
    let before = old.filter(|s| s.normal == normal).map(|s| s.cut);
    let toward: f64 = (0..3).map(|k| normal[k] * back[k]).sum();
    let front = if toward >= 0.0 {
        Cut::Above
    } else {
        Cut::Below
    };
    let s = Section {
        normal,
        at,
        cut: i.cut.or(before).unwrap_or(front),
    };
    if !s.valid() {
        return Err(bad(format!("section: at {} is not a finite number", s.at)));
    }
    Ok(s)
}

/// The slab asked for: across x through the middle of the particles, two
/// spacings thick, unless given or set before.
fn slab(i: SlabInput, p: &Particles) -> Result<Slab, Diagnostic> {
    let old = p.view().slab;
    let (normal, at) = plane(
        "slab",
        (i.axis, i.normal, i.at),
        old.map(|s| (s.normal, s.at)),
        p,
    )?;
    let s = Slab {
        normal,
        at,
        thickness: i
            .thickness
            .or(old.map(|s| s.thickness))
            .unwrap_or(2.0 * p.file.spacing),
    };
    if !s.valid() {
        return Err(bad(format!(
            "slab: at {} and thickness {} need finite numbers, the thickness above 0",
            s.at, s.thickness
        )));
    }
    Ok(s)
}

pub(crate) fn particles_set(input: Value, s: &mut Session) -> Run {
    let i: SetInput = parse(input)?;
    let p = need(s)?;
    let f = &p.file;
    let mut v = p.view().clone();
    let (eye, target) = (s.camera.eye(), s.camera.target);
    let back = [eye[0] - target[0], eye[1] - target[1], eye[2] - target[2]];
    if let Some(e) = i.enabled {
        v.enabled = e;
    }
    if let Some(k) = i.show {
        if k != Show::Fluid && f.kind.is_none() {
            return Err(missing(p, "kind"));
        }
        v.show = k;
    }
    if let Some(n) = i.fluid {
        if let Some(n) = n {
            let fluids = f.fluids();
            if f.fluid.is_none() {
                return Err(missing(p, "fluid"));
            }
            if n as usize >= fluids {
                return Err(bad(format!(
                    "fluid {n}: the run has {fluids}, counted from 0"
                )));
            }
        }
        v.fluid = n;
    }
    if let Some(b) = i.body {
        if b.is_some() && f.body.is_none() {
            return Err(missing(p, "body"));
        }
        v.body = b;
    }
    match i.color.as_deref() {
        Some("solid") => v.color = None,
        Some(name) => {
            if f.column(name).is_none() {
                return Err(missing(p, name));
            }
            v.color = Some(FieldChoice {
                name: name.to_string(),
                component: i.component.unwrap_or_default(),
            });
        }
        None => {
            if let (Some(c), Some(choice)) = (i.component, v.color.as_mut()) {
                choice.component = c;
            }
        }
    }
    if let Some(x) = i.scale {
        if !(x.is_finite() && x > 0.0 && x <= MAX_SCALE) {
            return Err(bad(format!(
                "scale {x} is outside 0 (not included) to {MAX_SCALE}"
            )));
        }
        v.scale = x;
    }
    if let Some(x) = i.slab {
        v.slab = x.map(|x| slab(x, p)).transpose()?;
    }
    if let Some(f) = i.form {
        v.form = f;
    }
    if let Some(d) = i.detail {
        if !matches!(d, 1 | 2 | 4) {
            return Err(bad(format!("detail {d} is not 1, 2 or 4")));
        }
        v.detail = d;
    }
    if let Some(t) = i.thin {
        v.thin = t;
    }
    if let Some(x) = i.section {
        v.section = x.map(|x| section(x, p, back)).transpose()?;
    }
    if let Some(m) = i.map {
        if m == "auto" {
            v.map = None;
        } else if murmel_engine::colormap::get(&m).is_some() {
            v.map = Some(m);
        } else {
            return Err(bad(format!(
                "no colour map {m}; there are auto, {}",
                murmel_engine::colormap::ids().join(", ")
            )));
        }
    }
    if let Some(r) = i.reverse {
        v.reverse = r;
    }
    let ends = i.min.is_some() || i.max.is_some();
    match i.range.or(ends.then_some(RangeKey::Fixed)) {
        Some(RangeKey::Field) => v.range = RangeMode::Field,
        Some(RangeKey::Shown) => v.range = RangeMode::Shown,
        Some(RangeKey::Symmetric) => v.range = RangeMode::Symmetric,
        Some(RangeKey::Steps) => {
            return Err(Diagnostic::new(
                "TOOL002",
                "particles have no range over the steps; give field, shown, symmetric or fixed",
            ));
        }
        Some(RangeKey::Fixed) => {
            let now = p.color_range();
            let (Some(min), Some(max)) = (i.min.or(now.map(|r| r.0)), i.max.or(now.map(|r| r.1)))
            else {
                return Err(bad("give min and max of the fixed range".into()));
            };
            if !(min.is_finite() && max.is_finite() && min < max) {
                return Err(bad(format!(
                    "the fixed range {min} to {max} needs finite min < max"
                )));
            }
            v.range = RangeMode::Fixed { min, max };
        }
        None => {}
    }
    if let Some(p) = s.particles.as_mut() {
        p.set(v).map_err(read_error)?;
    }
    s.particles_changed();
    done(s)
}

/// The file has no field `name`: said with those it has.
fn missing(p: &Particles, name: &str) -> Diagnostic {
    let names: Vec<&str> = p.file.columns.iter().map(|c| c.name.as_str()).collect();
    Diagnostic::new(
        "SPH002",
        format!(
            "no particle field {name}; the file has {}",
            if names.is_empty() {
                "none".to_string()
            } else {
                names.join(", ")
            }
        ),
    )
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ClearInput {}

pub(crate) fn particles_clear(input: Value, s: &mut Session) -> Run {
    let ClearInput {} = parse(input)?;
    s.set_particles(None);
    done(s)
}

// ---- schemas ------------------------------------------------------------

pub(crate) fn open_schema() -> Value {
    object(
        json!({"path": {"type": "string", "description": "A particle file: FoehnCraft's sph/particles_<step>.vtkhdf (VTKHDF PolyData)"}}),
        &["path"],
    )
}

pub(crate) fn set_schema() -> Value {
    object(
        json!({
            "enabled": {"type": "boolean"},
            "show": {"enum": Show::ALL.map(Show::key)},
            "fluid": {"oneOf": [{"type": "null"}, {"type": "integer", "minimum": 0}], "description": "Of a run with several fluids the one that shows; null: all of them as spheres, the densest as the liquid"},
            "body": {"oneOf": [{"type": "null"}, {"type": "integer", "minimum": 0}]},
            "color": {"type": "string", "description": "A particle field, or solid"},
            "component": {"enum": ["magnitude", "x", "y", "z"]},
            "scale": {"type": "number", "exclusiveMinimum": 0, "maximum": MAX_SCALE},
            "slab": {"oneOf": [{"type": "null"}, {
                "type": "object",
                "properties": {
                    "axis": {"enum": ["x", "y", "z"]},
                    "normal": {"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3},
                    "at": {"type": "number"},
                    "thickness": {"type": "number", "exclusiveMinimum": 0}
                },
                "additionalProperties": false
            }]},
            "form": {"enum": Form::ALL.map(Form::key), "description": "The fluid as spheres, or as the surface of the liquid it stands for"},
            "detail": {"enum": [1, 2, 4], "description": "Grid cells along the size of the smallest particle for the surface and the section; 1 may tear threads one particle thick"},
            "thin": {"type": "boolean", "description": "Give liquid thinner than two particles a colour of its own"},
            "section": {"oneOf": [{"type": "null"}, {
                "type": "object",
                "description": "A plane through the liquid coloured by the field; cut takes the side above it (where the normal points) or below it away, the side the view looks from when left out",
                "properties": {
                    "axis": {"enum": ["x", "y", "z"]},
                    "normal": {"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3},
                    "at": {"type": "number"},
                    "cut": {"enum": Cut::ALL.map(Cut::key)}
                },
                "additionalProperties": false
            }]},
            "map": {"type": "string"},
            "reverse": {"type": "boolean"},
            "range": {"enum": ["field", "shown", "symmetric", "fixed"]},
            "min": {"type": "number"},
            "max": {"type": "number"}
        }),
        &[],
    )
}

pub(crate) fn clear_schema() -> Value {
    object(json!({}), &[])
}
