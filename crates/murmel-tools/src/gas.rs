//! The tools of flames, smoke and fog ([`murmel_engine::gas`], the
//! maintainer's card 7 of 2027-01-01): `gas.set` shows or changes them,
//! `gas.clear` takes one or all away.

use murmel_engine::field::Component;
use murmel_engine::gas::{self, Detail, GAS, Gas, Kind, Part, Start};
use murmel_engine::theme::Rgb;
use murmel_engine::{Item, Session};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::tools::{display_json, field_choice, need_mesh, object, parse};
use crate::{Diagnostic, Run};

/// The gas as results give it.
pub(crate) fn gas_json(s: &Session) -> Value {
    let (Some(g), Some(m)) = (&s.display.gas, &s.mesh) else {
        return Value::Null;
    };
    let mut v = json!({
        "id": GAS,
        "enabled": g.enabled,
        "detail": g.detail,
    });
    for (k, p) in g.parts() {
        let mut o = json!({
            "field": p.field.name,
            "component": p.field.component,
            "from": p.from,
            "to": p.to,
            "power": p.power,
            "enabled": p.enabled,
        });
        let depth = gas::depth(&m.mesh, p.amount);
        if k.shines() {
            o["brightness"] = json!(p.amount);
        } else {
            o["density"] = json!(p.amount);
            o["depth"] = json!(depth);
        }
        match k {
            Kind::Fire => o["temperature"] = json!(p.temperature),
            _ => o["color"] = json!(p.color),
        }
        v[k.key()] = o;
    }
    v
}

/// The defaults for new parts as the gas open now would set them.
pub(crate) fn start_now(s: &Session) -> Option<Start> {
    let g = s.display.gas.as_ref()?;
    let mut b = start(s);
    b.detail = g.detail;
    for (k, p) in g.parts() {
        match k {
            Kind::Fire => (b.fire_brightness, b.fire_power) = (p.amount, p.power),
            Kind::Glow => {
                (b.glow_brightness, b.glow_power, b.glow_color) = (p.amount, p.power, p.color);
            }
            Kind::Smoke => {
                (b.smoke_density, b.smoke_power, b.smoke_color) = (p.amount, p.power, p.color);
            }
            Kind::Fog => (b.fog_density, b.fog_power, b.fog_color) = (p.amount, p.power, p.color),
        }
    }
    Some(b)
}

fn start(s: &Session) -> Start {
    crate::defaults::fresh(s, murmel_engine::defaults::Kind::Gas, Start::default())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GasSet {
    #[serde(default)]
    part: Option<Kind>,
    #[serde(default)]
    field: Option<String>,
    #[serde(default)]
    component: Option<Component>,
    #[serde(default)]
    from: Option<f64>,
    #[serde(default)]
    to: Option<f64>,
    #[serde(default)]
    power: Option<f64>,
    #[serde(default)]
    brightness: Option<f64>,
    #[serde(default)]
    density: Option<f64>,
    #[serde(default)]
    color: Option<Rgb>,
    #[serde(default)]
    temperature: Option<String>,
    #[serde(default)]
    enabled: Option<bool>,
    #[serde(default)]
    detail: Option<Detail>,
}

impl GasSet {
    /// Whether it says anything of one part.
    fn of_a_part(&self) -> bool {
        self.field.is_some()
            || self.component.is_some()
            || [
                self.from,
                self.to,
                self.power,
                self.brightness,
                self.density,
            ]
            .iter()
            .any(Option::is_some)
            || self.color.is_some()
            || self.temperature.is_some()
    }
}

fn refused(why: impl Into<String>) -> Diagnostic {
    Diagnostic::new("GAS002", why)
}

/// Part `k` after `i`, which was `old`.
fn changed(s: &Session, k: Kind, old: Option<&Part>, i: &GasSet) -> Result<Part, Diagnostic> {
    let set = crate::tools::need_fields(s)?;
    let mesh = s.mesh_or_empty();
    let name = match (&i.field, old) {
        (Some(n), _) => n.clone(),
        (None, Some(p)) => p.field.name.clone(),
        (None, None) => gas::find_field(set, k).ok_or_else(|| {
            Diagnostic::new(
                "GAS001",
                format!(
                    "no field of this result is named as the {} is made from: name it with field",
                    k.key()
                ),
            )
        })?,
    };
    let same = old.filter(|p| p.field.name == name);
    let field = field_choice(
        s,
        Some(&name),
        i.component.or(same.map(|p| p.field.component)),
    )?;
    if !gas::usable(set, &name, false) {
        return Err(refused(format!(
            "{name} has values on the boundary only; a gas needs them in the cells or at the nodes"
        )));
    }
    let of = |choice| {
        set.range_of(mesh, choice)
            .ok_or_else(|| Diagnostic::new("FIELD002", format!("{name} has no values")))
    };
    let (from, to) = match same.filter(|p| p.field == field) {
        Some(p) => (p.from, p.to),
        None => {
            let (lo, hi) = of(&field)?;
            gas::range(k, lo, hi)
        }
    };
    let (amount, power, color) = match old {
        Some(p) => (p.amount, p.power, p.color),
        None => start(s).of(k),
    };
    let (given, other, word) = if k.shines() {
        (i.brightness, i.density, "brightness")
    } else {
        (i.density, i.brightness, "density")
    };
    if other.is_some() {
        return Err(Diagnostic::new(
            "TOOL002",
            format!("{} has a {word}", k.key()),
        ));
    }
    if k == Kind::Fire && i.color.is_some() {
        return Err(Diagnostic::new(
            "TOOL002",
            "fire has the colour of its temperature; glow takes a colour of your own",
        ));
    }
    let temperature = match (&i.temperature, k) {
        (None, _) => old.and_then(|p| p.temperature.clone()),
        (Some(_), k) if k != Kind::Fire => {
            return Err(Diagnostic::new(
                "TOOL002",
                "only fire is coloured by a temperature",
            ));
        }
        (Some(t), _) if t.is_empty() => None,
        (Some(t), _) => {
            if !gas::usable(set, t, true) {
                return Err(refused(format!(
                    "{t} is no temperature in the cells or at the nodes of this result"
                )));
            }
            Some(t.clone())
        }
    };
    let p = Part {
        field,
        from: i.from.unwrap_or(from),
        to: i.to.unwrap_or(to),
        // (something else to change shows a hidden one again)
        enabled: i.enabled.unwrap_or(true),
        power: i.power.unwrap_or(power),
        amount: given.unwrap_or(amount),
        color: i.color.unwrap_or(color),
        temperature,
    };
    p.check().map_err(refused)?;
    Ok(p)
}

pub(crate) fn gas_set(input: Value, s: &mut Session) -> Run {
    let i: GasSet = parse(input)?;
    need_mesh(s)?;
    if s.mesh_or_empty().cell_count() == 0 {
        return Err(refused(
            "flames, smoke and fog need a mesh with cells: this one is a surface, or the overview of a large mesh",
        ));
    }
    if i.part.is_none() && (i.of_a_part() || s.display.gas.is_none()) {
        return Err(Diagnostic::new(
            "TOOL002",
            "say which part: fire, glow, smoke or fog",
        ));
    }
    let mut g = match &s.display.gas {
        Some(g) => g.clone(),
        None => Gas::new(start(s).detail),
    };
    if let Some(k) = i.part {
        let p = changed(s, k, g.part(k), &i)?;
        g.enabled |= p.enabled;
        *g.part_mut(k) = Some(p);
    } else {
        g.enabled = i.enabled.unwrap_or(true);
    }
    if let Some(d) = i.detail {
        g.detail = d;
    }
    s.display.gas = Some(g);
    s.redraw();
    Ok(display_json(s))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GasClear {
    #[serde(default)]
    part: Option<Kind>,
}

pub(crate) fn gas_clear(input: Value, s: &mut Session) -> Run {
    let i: GasClear = parse(input)?;
    need_mesh(s)?;
    let none = || Diagnostic::new("GAS003", "there is none to take away");
    let g = s.display.gas.as_mut().ok_or_else(none)?;
    if let Some(k) = i.part {
        g.part_mut(k).take().ok_or_else(none)?;
    }
    if i.part.is_none() || g.parts().next().is_none() {
        s.display.gas = None;
        s.display.selection.retain(|&i| i != Item::Gas);
        s.display.isolated.retain(|&i| i != Item::Gas);
    }
    s.redraw();
    Ok(display_json(s))
}

pub(crate) fn gas_set_schema() -> Value {
    object(
        json!({
            "part": {"enum": Kind::ALL.map(Kind::key).to_vec(), "description": "what to show or change; left out: all of it (enabled, detail)"},
            "field": {"type": "string", "description": "the field it is made from; left out: temperature, heat_release_rate, soot or fog, found by name"},
            "component": {"enum": ["magnitude", "x", "y", "z"]},
            "from": {"type": "number", "description": "the field's value where it is absent"},
            "to": {"type": "number", "description": "the value where it is full; below from it grows the other way"},
            "power": {"type": "number", "minimum": *gas::POWERS.start(), "maximum": *gas::POWERS.end(), "description": "how steeply it grows; above 1 it gathers near to"},
            "brightness": {"type": "number", "exclusiveMinimum": 0, "maximum": gas::MOST, "description": "fire and glow: 1 is the light of a white sheet of paper from a tenth of the model's longest side"},
            "density": {"type": "number", "exclusiveMinimum": 0, "maximum": gas::MOST, "description": "smoke and fog: 1 lets 37 % through a tenth of the model's longest side"},
            "color": {"type": "string", "pattern": "^#[0-9a-fA-F]{6}$", "description": "glow, smoke and fog"},
            "temperature": {"type": "string", "description": "fire: the temperature (K) it is coloured by when field is another; empty: field itself"},
            "enabled": {"type": "boolean"},
            "detail": {"enum": Detail::ALL.map(Detail::key).to_vec()},
        }),
        &[],
    )
}

pub(crate) fn gas_clear_schema() -> Value {
    object(
        json!({"part": {"enum": Kind::ALL.map(Kind::key).to_vec()}}),
        &[],
    )
}
