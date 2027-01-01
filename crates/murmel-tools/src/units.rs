//! The units values are shown in, and settings kept from one MurmelCraft
//! to the next (the maintainer's ask and cards of 2027-01-01):
//! `display.set_unit` chooses a unit for now, `settings.set_units` your
//! defaults, `settings.carry_over` answers the question at the first start
//! of another version. Numbers in calls and results stay in the units of
//! the file; only the window and the pictures convert
//! ([`murmel_engine::shown_units`]).

use std::collections::BTreeMap;

use murmel_engine::Session;
use murmel_engine::settings::{self, Settings};
use murmel_engine::shown_units::{Chosen, Quantity, Units, checked};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::tools::{config_dir, object, parse, save_session_settings};
use crate::{Diagnostic, Run, commands};

/// Every quantity: its units, the default now, and the unit chosen for now.
pub(crate) fn units_json(u: &Units) -> Value {
    Quantity::ALL
        .iter()
        .map(|&q| {
            let all: Vec<&str> = q.units().iter().map(|x| x.symbol).collect();
            let v = json!({
                "units": all,
                "default": u.default_of(q).map(|x| x.symbol),
                "now": u.now.get(&q),
            });
            (q.key().to_string(), v)
        })
        .collect::<serde_json::Map<_, _>>()
        .into()
}

fn quantities() -> Vec<&'static str> {
    Quantity::ALL.iter().map(|q| q.key()).collect()
}

fn bad(m: impl Into<String>) -> Diagnostic {
    Diagnostic::new("TOOL002", m)
}

fn known(q: Quantity, unit: String) -> Result<String, Diagnostic> {
    checked(&Chosen::from([(q, unit)]))
        .map_err(bad)
        .map(|mut c| c.remove(&q).unwrap_or_default())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SetUnit {
    quantity: Option<Quantity>,
    field: Option<String>,
    #[serde(default)]
    unit: Option<String>,
}

pub(crate) fn set_unit_schema() -> Value {
    object(
        json!({
            "quantity": {"enum": quantities()},
            "field": {"type": "string", "description": "instead of quantity: the quantity of this field of the result"},
            "unit": {"type": ["string", "null"], "description": "one of the quantity's units (settings.get lists them under units), such as °C, K or °F; null: your default again"},
        }),
        &["unit"],
    )
}

pub(crate) fn display_set_unit(input: Value, s: &mut Session) -> Run {
    let i: SetUnit = parse(input)?;
    let q = match (i.quantity, &i.field) {
        (Some(q), None) => q,
        (None, Some(name)) => {
            let f = s.fields().and_then(|f| f.get(name));
            let f =
                f.ok_or_else(|| Diagnostic::new("FIELD002", format!("no field {name} is open")))?;
            let unit = f.unit.as_deref();
            unit.and_then(|u| Quantity::of(name, u))
                .ok_or_else(|| {
                    bad(match unit {
                        Some(u) => format!("{name} is in {u}, which has no other units"),
                        None => format!("the file states no unit of {name}"),
                    })
                })?
                .0
        }
        _ => return Err(bad("give either quantity or field")),
    };
    match i.unit {
        Some(u) => {
            let u = known(q, u)?;
            s.units.now.insert(q, u);
        }
        None => {
            s.units.now.remove(&q);
        }
    }
    let now = s.units.now.get(&q).cloned();
    Ok(json!({
        "quantity": q,
        "unit": now.or_else(|| s.units.default_of(q).map(|u| u.symbol.to_string())),
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SetUnits {
    #[serde(default)]
    units: BTreeMap<Quantity, Option<String>>,
    #[serde(default)]
    reset: bool,
}

pub(crate) fn set_units_schema() -> Value {
    let each: serde_json::Map<String, Value> = Quantity::ALL
        .iter()
        .map(|q| {
            let all: Vec<Value> = q
                .units()
                .iter()
                .map(|u| json!(u.symbol))
                .chain([Value::Null])
                .collect();
            (q.key().to_string(), json!({ "enum": all }))
        })
        .collect();
    object(
        json!({
            "units": object(Value::Object(each), &[]),
            "reset": {"type": "boolean", "description": "first forget every default of yours"},
        }),
        &[],
    )
}

pub(crate) fn settings_set_units(input: Value, s: &mut Session) -> Run {
    let i: SetUnits = parse(input)?;
    let mut new = s.units.clone();
    if i.reset {
        new = Units::default();
    }
    for (q, u) in i.units {
        // The default shows at once: a unit chosen before makes way.
        new.now.remove(&q);
        match u {
            Some(u) => new.defaults.insert(q, known(q, u)?),
            None => new.defaults.remove(&q),
        };
    }
    // Applied live first; see settings.set_bindings.
    s.units = new;
    let path = save_session_settings(s)?;
    Ok(json!({"units": units_json(&s.units), "files": [path]}))
}

/// Put the settings read from settings.toml into `s`, all of them, so a
/// settings tool writes them back whole: what is wrong in them, one line
/// each. The mouse bindings are a file of their own.
pub fn apply_settings(s: &mut Session, st: Settings) -> Vec<String> {
    let mut problems = Vec::new();
    s.settings_version = st.version;
    s.theme = st.theme;
    s.view_cube = st.view_cube;
    s.spacemouse = st.spacemouse;
    s.agents = st.agents.enabled;
    s.defaults = st.defaults;
    s.formulas = st.formulas;
    s.export_presets = st.export_presets;
    s.keys = st.keys;
    commands::adopt_new_keys(&mut s.keys, &st.keys_defaults);
    s.help = st.help;
    s.tree = st.tree;
    s.busy = st.busy;
    s.page = st.page;
    s.chat.provider = st.chat.provider;
    s.chat.pictures = st.chat.pictures;
    s.chat.web = st.chat.web;
    s.chat.python = st.chat.python;
    s.chat.models = st.chat.models;
    s.chat.local_url = st.chat.local_url;
    s.chat.cost_cap_usd = st.chat.cost_cap_usd;
    s.chat.text_size = st.chat.text_size;
    s.memory_budget = st.memory.budget_gib;
    s.convert_large = st.memory.convert_large;
    s.units = Units::default();
    for (q, u) in st.units {
        match checked(&Chosen::from([(q, u)])) {
            Ok(c) => s.units.defaults.extend(c),
            Err(e) => problems.push(format!("settings.toml [units]: {e}")),
        }
    }
    if let Err(e) = s.set_colors(st.colors) {
        problems.push(format!("settings.toml colors: {e}"));
    }
    problems
}

/// Whether the settings read are those of another MurmelCraft and nobody
/// said yet what becomes of them.
pub fn settings_of_another(s: &Session) -> bool {
    s.config_dir.is_some() && s.settings_version.as_deref() != Some(settings::VERSION)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CarryOver {
    reuse: bool,
}

pub(crate) fn carry_over_schema() -> Value {
    object(
        json!({"reuse": {"type": "boolean", "description": "true: keep the settings; false: start from the built-in ones"}}),
        &["reuse"],
    )
}

pub(crate) fn settings_carry_over(input: Value, s: &mut Session) -> Run {
    let i: CarryOver = parse(input)?;
    let dir = config_dir(s)?;
    let failed = |e: String| Diagnostic::new("SET001", format!("nothing was changed: {e}"));
    let from = s.settings_version.clone();
    // Either way the old files stay beside the new ones.
    let backup = if from.as_deref() == Some(settings::VERSION) && i.reuse {
        Vec::new()
    } else {
        settings::back_up(&dir, from.as_deref()).map_err(failed)?
    };
    let mut files = Vec::new();
    if !i.reuse {
        s.navigation = murmel_engine::Navigation::platform_default(cfg!(target_os = "macos"));
        apply_settings(s, Settings::default());
        files.push(settings::save_navigation(&dir, &s.navigation).map_err(failed)?);
    }
    s.settings_version = Some(settings::VERSION.into());
    files.push(save_session_settings(s)?);
    Ok(json!({
        "reused": i.reuse,
        "from": from,
        "version": settings::VERSION,
        "backup": backup,
        "files": files,
    }))
}
