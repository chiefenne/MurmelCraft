//! The `step.*` tools: the open STEP file and how finely its CAD faces are
//! cut into triangles (requirements FS-02 to FS-07, the Flow space step of
//! the Prepare for meshing panel). The reader, the presets and the
//! triangles are KoflCraft's crate `mesh-step`, so the same file at the
//! same resolution gives the same triangles in both programs.

use murmel_engine::Session;
use murmel_mesh::step::{MAX_ANGLE_DEG, MIN_ANGLE_DEG, Preset, Resolution, StepFacts};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::tools::{object, parse};
use crate::{Diagnostic, Run};

/// The input a resolution has in every tool that takes one: a preset by
/// name, or its own values.
#[derive(Clone, Copy, Deserialize)]
#[serde(untagged)]
pub(crate) enum ResolutionIn {
    Preset(Preset),
    Own(Resolution),
}

impl From<ResolutionIn> for Resolution {
    fn from(i: ResolutionIn) -> Self {
        match i {
            ResolutionIn::Preset(p) => p.into(),
            ResolutionIn::Own(r) => r,
        }
    }
}

fn values() -> Value {
    let presets: Vec<&str> = Preset::ALL.iter().map(|p| p.name()).collect();
    json!({
        "preset": {"type": "string", "enum": presets, "description": "the values the others left out take (default normal)"},
        "chord": {"type": "number", "exclusiveMinimum": 0, "description": "the largest distance of a triangle from its CAD face, m, at least a millionth of the model's size (coarse 1/500 of it, normal 1/2000, fine 1/10000)"},
        "angle_deg": {"type": "number", "minimum": MIN_ANGLE_DEG, "maximum": MAX_ANGLE_DEG, "description": "the largest turn over one triangle or edge piece, degrees (coarse and normal 15, fine 5)"},
        "max_edge": {"type": "number", "exclusiveMinimum": 0, "description": "the longest triangle edge, m, at least 1/10000 of the model's size (coarse 1/10 of it, normal 1/20, fine 1/40)"},
    })
}

/// The schema of an input `resolution` of another tool.
pub(crate) fn resolution_schema(description: &str) -> Value {
    let presets: Vec<&str> = Preset::ALL.iter().map(|p| p.name()).collect();
    json!({
        "description": description,
        "anyOf": [
            {"type": "string", "enum": presets},
            {"type": "object", "properties": values(), "additionalProperties": false},
        ],
    })
}

pub(crate) fn facts(s: &Session) -> Option<StepFacts> {
    s.step_model().map(|m| m.facts())
}

// ---- step.status --------------------------------------------------------------

pub(crate) fn step_status(input: Value, s: &mut Session) -> Run {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {}
    let _: In = parse(input)?;
    Ok(json!({
        "step": facts(s),
        "default": s.default_resolution(),
    }))
}

// ---- step.set_resolution ------------------------------------------------------

pub(crate) fn set_resolution_schema() -> Value {
    object(values(), &[])
}

pub(crate) fn step_set_resolution(input: Value, s: &mut Session) -> Run {
    let r: Resolution = parse(input)?;
    let done = s
        .set_step_resolution(r)
        .map_err(|e| Diagnostic::new(e.code, e.message))?;
    s.redraw();
    let mut warnings = Vec::new();
    if let Some(m) = &s.mesh {
        for w in &m.mesh.warnings {
            warnings.push(json!(Diagnostic::new(w.code, w.message.clone())));
        }
    }
    Ok(json!({"change": done, "step": facts(s), "warnings": warnings}))
}
