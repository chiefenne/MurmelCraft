//! The SpaceMouse tools: `view.move6` (one step of the puck, the same call
//! the window makes each frame the cap is moved), `spacemouse.status`,
//! `spacemouse.reconnect` and `settings.set_spacemouse`. The buttons are keys of the command table
//! (`SpaceMouse1`, …), set with `settings.set_keys`.

use std::collections::BTreeMap;

use murmel_engine::Session;
use murmel_engine::keys::spacemouse_button;
use murmel_engine::spacemouse::{
    self, AXES, Axis, DEAD_ZONE_MAX, Mode, Pivot, SPEED_MAX, SPEED_MIN, SpaceMouse,
};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::tools::{camera_json, finite, object, parse, save_session_settings};
use crate::{Diagnostic, Run};

/// The longest step `view.move6` takes, in seconds.
pub const MAX_STEP_S: f64 = 0.1;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Move6 {
    axes: [f64; 6],
    #[serde(default = "frame")]
    dt_s: f64,
    #[serde(default)]
    pivot: Option<[f64; 3]>,
    #[serde(default)]
    cursor_ndc: Option<[f64; 2]>,
}

fn frame() -> f64 {
    1.0 / 60.0
}

pub(crate) fn move6_schema() -> Value {
    object(
        json!({
            "axes": {"type": "array", "items": {"type": "number", "minimum": -1, "maximum": 1}, "minItems": 6, "maxItems": 6},
            "dt_s": {"type": "number", "exclusiveMinimum": 0, "maximum": MAX_STEP_S},
            "pivot": {"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3},
            "cursor_ndc": {"type": "array", "items": {"type": "number", "minimum": -1, "maximum": 1}, "minItems": 2, "maxItems": 2}
        }),
        &["axes"],
    )
}

pub(crate) fn view_move6(input: Value, s: &mut Session) -> Run {
    let i: Move6 = parse(input)?;
    let mut axes = [0.0; 6];
    for (out, (v, name)) in axes.iter_mut().zip(i.axes.iter().zip(AXES)) {
        let v = finite(*v, name)?;
        if !(-1.0..=1.0).contains(&v) {
            return Err(Diagnostic::new(
                "TOOL002",
                format!("axes: {name} must be -1 to 1"),
            ));
        }
        *out = v;
    }
    let dt = finite(i.dt_s, "dt_s")?;
    if dt <= 0.0 || dt > MAX_STEP_S {
        return Err(Diagnostic::new(
            "TOOL002",
            format!("dt_s must be above 0 and at most {MAX_STEP_S}"),
        ));
    }
    let pivot = match i.pivot {
        Some(p) => {
            for v in p {
                finite(v, "pivot")?;
            }
            p
        }
        None => s.camera.target,
    };
    let cursor = match i.cursor_ndc {
        Some(c) => {
            for v in c {
                let v = finite(v, "cursor_ndc")?;
                if !(-1.0..=1.0).contains(&v) {
                    return Err(Diagnostic::new(
                        "TOOL002",
                        "cursor_ndc must be -1 to 1".to_string(),
                    ));
                }
            }
            Some(c)
        }
        None => None,
    };
    let aspect = s.aspect();
    let settings = s.spacemouse.clone();
    let moved = spacemouse::apply(&mut s.camera, axes, dt, &settings, pivot, cursor, aspect);
    let mut out = camera_json(s);
    out["moved"] = json!(moved);
    Ok(out)
}

/// The buttons bound now: button number to the commands whose keys name
/// it (with any modifiers).
fn buttons(s: &Session) -> Vec<Value> {
    let mut by: BTreeMap<u32, Vec<Value>> = BTreeMap::new();
    for c in crate::commands::with_keys(&s.keys) {
        for k in &c.keys {
            let last = k.rsplit('+').next().unwrap_or("");
            if let Some(n) = spacemouse_button(last) {
                by.entry(n)
                    .or_default()
                    .push(json!({"keys": k, "command": c.id}));
            }
        }
    }
    by.into_iter()
        .map(|(n, cmds)| json!({"button": n, "commands": cmds}))
        .collect()
}

pub(crate) fn spacemouse_status(_: Value, s: &mut Session) -> Run {
    let device = s
        .spacemouse_device
        .as_ref()
        .map(|(source, name)| json!({"source": source, "name": name}));
    Ok(json!({
        "device": device,
        "settings": s.spacemouse,
        "buttons": buttons(s),
        "link": s.spacemouse_link,
    }))
}

/// Ask the window to connect to the SpaceMouse again, as switching it off
/// and on in its settings does: the driver's client is unregistered and
/// registered anew (the direct read restarts). The window takes the
/// request on its next frame; the CLI has no device, so nothing follows
/// there.
pub(crate) fn spacemouse_reconnect(_: Value, s: &mut Session) -> Run {
    if !s.spacemouse.enabled {
        return Ok(json!({
            "requested": false,
            "reason": "the SpaceMouse is off: settings.set_spacemouse with enabled true switches it on",
        }));
    }
    s.spacemouse_reconnect = true;
    Ok(json!({"requested": true}))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AxisInput {
    enabled: Option<bool>,
    invert: Option<bool>,
    speed: Option<f64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SetSpaceMouse {
    enabled: Option<bool>,
    mode: Option<Mode>,
    pivot: Option<Pivot>,
    speed: Option<f64>,
    pan_speed: Option<f64>,
    zoom_speed: Option<f64>,
    turn_speed: Option<f64>,
    dead_zone: Option<f64>,
    dominant: Option<bool>,
    #[serde(default)]
    axes: BTreeMap<String, AxisInput>,
    #[serde(default)]
    reset: bool,
}

pub(crate) fn set_schema() -> Value {
    let speed = json!({"type": "number", "minimum": SPEED_MIN, "maximum": SPEED_MAX});
    let axis = json!({"type": "object", "properties": {"enabled": {"type": "boolean"}, "invert": {"type": "boolean"}, "speed": speed.clone()}, "additionalProperties": false});
    let mut axes = serde_json::Map::new();
    for a in AXES {
        axes.insert(a.into(), axis.clone());
    }
    object(
        json!({
            "enabled": {"type": "boolean"},
            "mode": {"enum": ["object", "camera"]},
            "pivot": {"enum": ["cursor", "centre"]},
            "speed": speed,
            "pan_speed": speed,
            "zoom_speed": speed,
            "turn_speed": speed,
            "dead_zone": {"type": "number", "minimum": 0, "maximum": DEAD_ZONE_MAX},
            "dominant": {"type": "boolean"},
            "axes": {"type": "object", "properties": axes, "additionalProperties": false},
            "reset": {"type": "boolean"}
        }),
        &[],
    )
}

pub(crate) fn settings_set_spacemouse(input: Value, s: &mut Session) -> Run {
    let i: SetSpaceMouse = parse(input)?;
    let mut m = if i.reset {
        SpaceMouse::default()
    } else {
        s.spacemouse.clone()
    };
    if let Some(v) = i.enabled {
        m.enabled = v;
    }
    if let Some(v) = i.mode {
        m.mode = v;
    }
    if let Some(v) = i.pivot {
        m.pivot = v;
    }
    for (slot, v, name) in [
        (&mut m.speed, i.speed, "speed"),
        (&mut m.pan_speed, i.pan_speed, "pan_speed"),
        (&mut m.zoom_speed, i.zoom_speed, "zoom_speed"),
        (&mut m.turn_speed, i.turn_speed, "turn_speed"),
        (&mut m.dead_zone, i.dead_zone, "dead_zone"),
    ] {
        if let Some(v) = v {
            *slot = finite(v, name)?;
        }
    }
    if let Some(v) = i.dominant {
        m.dominant = v;
    }
    for (name, a) in i.axes {
        let slot: &mut Axis = m.axis_mut(&name).ok_or_else(|| {
            Diagnostic::new(
                "TOOL002",
                format!("axes: {name:?} is none of tx, ty, tz, rx, ry, rz"),
            )
        })?;
        if let Some(v) = a.enabled {
            slot.enabled = v;
        }
        if let Some(v) = a.invert {
            slot.invert = v;
        }
        if let Some(v) = a.speed {
            slot.speed = finite(v, "speed")?;
        }
    }
    m.check().map_err(|e| Diagnostic::new("TOOL002", e))?;
    // Applied live first; see settings.set_bindings.
    s.spacemouse = m;
    let path = save_session_settings(s)?;
    Ok(json!({"spacemouse": s.spacemouse, "files": [path]}))
}
