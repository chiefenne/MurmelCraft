//! The look of an exported picture (`export.image`, `export.movie`, the
//! clipboard copy with the export look): its size, background, overlays
//! and print resolution, one model for the window, the CLI and agents.
//!
//! Decided by the maintainer on cards (2026-12-13, thread "Build richer
//! image export options"): four backgrounds (the theme's viewport
//! gradient, transparent, a solid colour, your own two-colour gradient
//! with an angle); every value can be your default (`[defaults.export]`,
//! [`crate::defaults`]); named presets such as "Paper 300 dpi" live in
//! settings.toml (`[export_presets.<name>]`). A picture's look is laid
//! together from the built-in values, then your defaults, then a preset,
//! then what the call itself says ([`layered`]).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::theme::{Rgb, Theme, Tokens};

/// Smallest and largest export scale (pixels per point of the window).
pub const SCALE: (f64, f64) = (0.25, 8.0);
/// The print resolutions a picture can store, dots per inch.
pub const DPI: (f64, f64) = (1.0, 10_000.0);
/// The widths of edge lines in exported pictures, pixels.
pub const LINE_WIDTH: (f64, f64) = (1.0, 32.0);
/// The longest name of a preset, characters.
pub const MAX_PRESET_NAME: usize = 64;
/// The most presets settings.toml keeps.
pub const MAX_PRESETS: usize = 64;

/// What is behind the mesh in an exported picture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Background {
    /// The theme's viewport gradient, as in the window.
    #[default]
    Theme,
    /// Nothing: alpha 0 where no face or line is.
    Transparent,
    /// One colour of your choice (`color`).
    Solid,
    /// Your own gradient from `top` to `bottom`, turned by `angle`.
    Gradient,
}

impl Background {
    pub const ALL: [Background; 4] = [
        Background::Theme,
        Background::Transparent,
        Background::Solid,
        Background::Gradient,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Background::Theme => "theme",
            Background::Transparent => "transparent",
            Background::Solid => "solid",
            Background::Gradient => "gradient",
        }
    }
}

fn yes() -> bool {
    true
}

fn is_zero(a: &f64) -> bool {
    *a == 0.0
}

/// The look of an exported picture. Every field is optional in JSON; a
/// value left out is the built-in one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExportLook {
    /// Pixels; without it the viewport's width times the scale (or the
    /// height's aspect).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
    /// Pixels per point of the window: the size without width and
    /// height, and the size of lines, legend and text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale: Option<f64>,
    #[serde(default)]
    pub background: Background,
    /// The solid background (default: the `[export] solid` token, white).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<Rgb>,
    /// The gradient's first and last colour (default: the theme's
    /// viewport gradient).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top: Option<Rgb>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bottom: Option<Rgb>,
    /// The gradient's direction in degrees, clockwise from top to bottom
    /// (90: left to right).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub angle: f64,
    /// The theme of the picture (default: the window's).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme: Option<Theme>,
    /// The colour legend (top left).
    #[serde(default = "yes")]
    pub legend: bool,
    /// The axis triad (bottom left).
    #[serde(default = "yes")]
    pub axes: bool,
    /// The time and step of the open series (bottom right).
    #[serde(default)]
    pub time: bool,
    /// The resolution stored in the file, for print.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dpi: Option<f64>,
    /// Edge width in pixels (default: the scale).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line_width: Option<f64>,
}

impl Default for ExportLook {
    fn default() -> Self {
        Self {
            width: None,
            height: None,
            scale: None,
            background: Background::Theme,
            color: None,
            top: None,
            bottom: None,
            angle: 0.0,
            theme: None,
            legend: true,
            axes: true,
            time: false,
            dpi: None,
            line_width: None,
        }
    }
}

/// The names of the values of a look, as defaults and presets keep them.
pub const KEYS: [&str; 14] = [
    "width",
    "height",
    "scale",
    "background",
    "color",
    "top",
    "bottom",
    "angle",
    "theme",
    "legend",
    "axes",
    "time",
    "dpi",
    "line_width",
];

/// A background as the renderer takes it: linear colours from top to
/// bottom and the angle, or nothing (transparent).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Backdrop {
    pub top: [f32; 3],
    pub bottom: [f32; 3],
    /// Degrees, clockwise from top to bottom.
    pub angle: f32,
}

impl ExportLook {
    /// Whether the picture leaves the background out.
    pub fn transparent(&self) -> bool {
        self.background == Background::Transparent
    }

    /// The values out of range, as one message; `Ok` when all fit.
    pub fn check(&self) -> Result<(), String> {
        let within = |name: &str, v: Option<f64>, (lo, hi): (f64, f64)| match v {
            Some(x) if !(lo..=hi).contains(&x) || !x.is_finite() => {
                Err(format!("{name} {x} is outside {lo} to {hi}"))
            }
            _ => Ok(()),
        };
        within("scale", self.scale, SCALE)?;
        within("dpi", self.dpi, DPI)?;
        within("line width", self.line_width, LINE_WIDTH)?;
        within("angle", Some(self.angle), (-360.0, 360.0))?;
        Ok(())
    }

    /// The background the renderer draws, for a picture in the theme
    /// `dark`; `None` when transparent.
    pub fn backdrop(&self, tokens: &Tokens, dark: bool) -> Option<Backdrop> {
        let p = tokens.palette(dark);
        let (top, bottom, angle) = match self.background {
            Background::Transparent => return None,
            Background::Theme => (p.viewport_top, p.viewport_bottom, 0.0),
            Background::Solid => {
                let c = self.color.unwrap_or(tokens.export.solid);
                (c, c, 0.0)
            }
            Background::Gradient => (
                self.top.unwrap_or(p.viewport_top),
                self.bottom.unwrap_or(p.viewport_bottom),
                self.angle as f32,
            ),
        };
        Some(Backdrop {
            top: top.linear(),
            bottom: bottom.linear(),
            angle,
        })
    }
}

/// The look laid together from `layers`, lowest first (your defaults,
/// a preset, the call's own values): a value of a later layer replaces
/// the one below it. Keys that are no values of a look are refused.
pub fn layered(layers: &[&Map<String, Value>]) -> Result<ExportLook, String> {
    let mut all = Map::new();
    for l in layers {
        for (k, v) in l.iter() {
            all.insert(k.clone(), v.clone());
        }
    }
    let look: ExportLook = serde_json::from_value(Value::Object(all)).map_err(|e| e.to_string())?;
    look.check()?;
    Ok(look)
}

/// The values of `look` that differ from the built-in ones, by name.
pub fn values(look: &ExportLook) -> Map<String, Value> {
    let builtin = serde_json::to_value(ExportLook::default()).unwrap_or(Value::Null);
    let mut out = Map::new();
    if let Value::Object(o) = serde_json::to_value(look).unwrap_or(Value::Null) {
        for (k, v) in o {
            if builtin.get(&k) != Some(&v) {
                out.insert(k, v);
            }
        }
    }
    out
}

/// Your named looks (`[export_presets.<name>]` in settings.toml), each
/// the values it sets.
pub type Presets = BTreeMap<String, Map<String, Value>>;

/// Whether `name` can name a preset: 1 to [`MAX_PRESET_NAME`]
/// characters, not only spaces, no line breaks.
pub fn check_preset_name(name: &str) -> Result<(), String> {
    let n = name.chars().count();
    if name.trim().is_empty() || n > MAX_PRESET_NAME || name.chars().any(char::is_control) {
        return Err(format!(
            "a preset's name has 1 to {MAX_PRESET_NAME} characters and no line breaks"
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use serde_json::json;

    fn obj(v: Value) -> Map<String, Value> {
        match v {
            Value::Object(o) => o,
            _ => Map::new(),
        }
    }

    /// Invariant: a later layer wins key by key (defaults < preset <
    /// call), keys a look does not have are refused, and values out of
    /// range are refused with their name. Breaks if the layers were
    /// merged the wrong way round (a default would beat the call) or a
    /// typo in a preset passed silently; the export tool's tests only
    /// see the final picture.
    #[test]
    fn layers_lay_over_each_other() {
        let defaults = obj(json!({"background": "solid", "color": "#112233", "legend": false}));
        let preset = obj(json!({"color": "#445566", "dpi": 300}));
        let call = obj(json!({"legend": true}));
        let l = layered(&[&defaults, &preset, &call]).unwrap();
        assert_eq!(l.background, Background::Solid);
        assert_eq!(l.color, Rgb::parse("#445566"));
        assert_eq!(l.dpi, Some(300.0));
        assert!(l.legend);
        assert!(
            layered(&[&obj(json!({"colour": "#000000"}))])
                .unwrap_err()
                .contains("colour")
        );
        assert!(
            layered(&[&obj(json!({"scale": 9}))])
                .unwrap_err()
                .contains("scale")
        );
        assert_eq!(layered(&[]).unwrap(), ExportLook::default());
    }

    /// Invariant: the four backgrounds give the renderer what the card
    /// says: theme = the theme's viewport gradient, transparent = none,
    /// solid = one colour (white unless picked), gradient = your colours
    /// (the theme's where you picked none) with your angle; `values`
    /// keeps only what differs from the built-in look. Breaks if a mode
    /// fell back to the theme or the solid default left the token.
    #[test]
    fn backgrounds() {
        let t = Tokens::builtin().unwrap();
        let p = t.palette(true);
        let theme = ExportLook::default().backdrop(&t, true).unwrap();
        assert_eq!(theme.top, p.viewport_top.linear());
        assert_eq!(theme.bottom, p.viewport_bottom.linear());
        let clear = ExportLook {
            background: Background::Transparent,
            ..ExportLook::default()
        };
        assert!(clear.backdrop(&t, true).is_none());
        assert!(clear.transparent());
        let solid = ExportLook {
            background: Background::Solid,
            ..ExportLook::default()
        }
        .backdrop(&t, true)
        .unwrap();
        assert_eq!(solid.top, [1.0; 3]);
        assert_eq!(solid.bottom, [1.0; 3]);
        let red = Rgb([255, 0, 0]);
        let grad = ExportLook {
            background: Background::Gradient,
            top: Some(red),
            angle: 90.0,
            ..ExportLook::default()
        };
        let g = grad.backdrop(&t, false).unwrap();
        assert_eq!(g.top, red.linear());
        assert_eq!(g.bottom, t.palette(false).viewport_bottom.linear());
        assert_eq!(g.angle, 90.0);
        let v = values(&grad);
        assert_eq!(v.len(), 3, "{v:?}");
        assert_eq!(v["background"], json!("gradient"));
        assert!(values(&ExportLook::default()).is_empty());
        for k in v.keys() {
            assert!(KEYS.contains(&k.as_str()));
        }
    }

    /// Invariant: every value of a look has its name in [`KEYS`] (the
    /// names defaults and presets can keep), so a new field cannot be
    /// left out of "Save as default". Breaks when a field is added to
    /// ExportLook without its key.
    #[test]
    fn keys_name_every_value() {
        let full = ExportLook {
            width: Some(1),
            height: Some(1),
            scale: Some(1.0),
            color: Some(Rgb([0; 3])),
            top: Some(Rgb([0; 3])),
            bottom: Some(Rgb([0; 3])),
            angle: 1.0,
            theme: Some(Theme::Light),
            dpi: Some(1.0),
            line_width: Some(1.0),
            ..ExportLook::default()
        };
        let v = serde_json::to_value(&full).unwrap();
        let names: Vec<&str> = v.as_object().unwrap().keys().map(String::as_str).collect();
        let mut want = KEYS.to_vec();
        want.sort_unstable();
        let mut got = names.clone();
        got.sort_unstable();
        assert_eq!(got, want);
    }

    /// Invariant: preset names are 1 to 64 characters without line
    /// breaks and not blank. Breaks if a blank or multi-line name could
    /// be written as a TOML table key the window cannot show.
    #[test]
    fn preset_names() {
        assert!(check_preset_name("Paper 300 dpi").is_ok());
        assert!(check_preset_name("  ").is_err());
        assert!(check_preset_name("a\nb").is_err());
        assert!(check_preset_name(&"x".repeat(65)).is_err());
    }
}
