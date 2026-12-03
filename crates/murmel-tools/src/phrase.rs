//! Typed commands for the palette (the maintainer's card of 2026-12-01,
//! "Short commands plus a form"): `slice z 0.3`, `threshold 70`,
//! `view top`, `hide outlet`, `open ~/case/foehncraft.vtkhdf`. The first
//! word (or two) names a tool by a short verb of [`VERBS`] or by its id
//! (`slice.set`); the words after it are its input, read against the
//! tool's own input schema:
//!
//! - `name=value` (or `name:value`) sets that field; a unique start of
//!   the name does too (`off=0.3` is `offset`).
//! - A word that is a choice of one field (`z` of `axis`, `top` of
//!   `view`, `wire` for `wireframe`) sets that field.
//! - Any other word fills the verb's next field in order that takes it
//!   (`0.3` the `offset` after the `axis`), or else the only field left
//!   of its type.
//! - `1,0,0` is a vector, `"a b"` keeps its space, `none` clears a field
//!   that takes null.
//!
//! Fields left out keep the tool's own defaults; a required one still
//! missing is named, so the palette can open the form for it. Names of
//! patches and zones become item ids (`outlet` is `patch:outlet`).

use murmel_engine::Session;
use serde_json::{Map, Value, json};

use crate::search::fold;

/// A short verb: the words that name it, the tool, a fixed input it
/// starts from, and the fields the following words fill in order. A
/// field ending in `...` takes all the words left (a list, or a text
/// joined with spaces).
pub struct Verb {
    pub words: &'static str,
    pub tool: &'static str,
    pub preset: fn() -> Value,
    pub order: &'static [&'static str],
}

fn none() -> Value {
    json!({})
}

macro_rules! verb {
    ($w:expr, $t:expr, [$($o:expr),*]) => {
        Verb { words: $w, tool: $t, preset: none, order: &[$($o),*] }
    };
    ($w:expr, $t:expr, $p:expr, [$($o:expr),*]) => {
        Verb { words: $w, tool: $t, preset: $p, order: &[$($o),*] }
    };
}

/// The short verbs, two-word ones first. A test checks that each names a
/// tool and only fields of its schema.
pub const VERBS: &[Verb] = &[
    verb!("save view", "views.save", ["name..."]),
    verb!("go to", "views.go", ["name..."]),
    verb!(
        "show all",
        "display.visibility",
        || json!({"action": "show_all"}),
        []
    ),
    verb!("clip clear", "clip.clear", ["plane"]),
    verb!("clear clip", "clip.clear", ["plane"]),
    verb!("slice clear", "slice.clear", ["slice"]),
    verb!("clear slices", "slice.clear", || json!({"all": true}), []),
    verb!("iso clear", "iso.clear", ["iso"]),
    verb!("open", "mesh.open", ["path...", "mode"]),
    verb!("import", "mesh.open", ["path...", "mode"]),
    verb!("close", "mesh.close", []),
    verb!("load", "session.load", ["path..."]),
    verb!("save", "session.save", ["path..."]),
    verb!("info", "mesh.info", []),
    verb!("view", "view.standard", ["view"]),
    verb!("fit", "view.fit", ["item"]),
    verb!("zoom", "view.zoom", ["factor"]),
    verb!("orbit", "view.orbit", ["yaw_deg", "pitch_deg"]),
    verb!("pan", "view.pan", ["dx_px", "dy_px"]),
    verb!("rotate", "view.rotate", ["axis", "deg"]),
    verb!("roll", "view.rotate", || json!({"axis": "z"}), ["deg"]),
    verb!("go", "views.go", ["name..."]),
    verb!("render", "display.render_mode", ["mode"]),
    verb!("colour", "display.color_by", ["by", "field", "component"]),
    verb!("color", "display.color_by", ["by", "field", "component"]),
    verb!("threshold", "display.threshold", ["value", "metric"]),
    verb!("explode", "display.explode", ["factor"]),
    verb!("opacity", "display.opacity", ["item", "opacity"]),
    verb!("look", "display.mesh_look", ["look"]),
    verb!(
        "hide",
        "display.visibility",
        || json!({"action": "hide"}),
        ["items..."]
    ),
    verb!(
        "show",
        "display.visibility",
        || json!({"action": "show"}),
        ["items..."]
    ),
    verb!(
        "isolate",
        "display.visibility",
        || json!({"action": "isolate"}),
        ["items..."]
    ),
    verb!("select", "select.item", ["item"]),
    verb!("clip", "clip.set", ["axis", "offset"]),
    verb!("slice", "slice.set", ["axis", "offset"]),
    verb!("iso", "iso.set", ["value", "field"]),
    verb!("arrows", "arrows.set", ["field", "scale"]),
    verb!("streamlines", "stream.set", ["seed", "count"]),
    verb!("quality", "inspect.quality", ["metric", "above"]),
    verb!("derive", "field.derive", ["quantity"]),
    verb!("calculate", "field.calculate", ["name", "formula..."]),
    verb!("calc", "field.calculate", ["name", "formula..."]),
    verb!("style", "field.style", ["map", "mode"]),
    verb!("step", "series.go", ["step"]),
    verb!("play", "series.play", || json!({"playing": true}), ["rate"]),
    verb!("pause", "series.play", || json!({"playing": false}), []),
    verb!("export", "export.image", ["path..."]),
    verb!("pdf", "export.pdf", ["path..."]),
    verb!("movie", "export.movie", ["motion", "path..."]),
    verb!("screenshot", "view.screenshot", ["path..."]),
    verb!("undo", "journal.undo", []),
    verb!("redo", "journal.redo", []),
    verb!("theme", "settings.set_theme", ["theme"]),
    verb!("cube", "settings.set_view_cube", ["placement"]),
];

/// A typed command read: the tool, its input, the required fields still
/// missing, and the words that named it (`slice`, `slice.set`).
#[derive(Clone, Debug, PartialEq)]
pub struct Typed {
    pub tool: &'static str,
    pub input: Value,
    pub missing: Vec<String>,
    pub head: String,
}

/// Why a typed text is no command.
#[derive(Clone, Debug, PartialEq)]
pub enum Problem {
    /// The first words name no verb and no tool.
    NoTool,
    /// A word fits no field (`slice z banana`).
    Word(String),
    /// `name=value` names no field of the tool.
    Field(String),
    /// A value the field cannot take (`zoom=big`).
    Value { field: String, word: String },
}

/// Split a typed text into words: spaces part them, except inside quotes
/// or a bracket that starts a word or a value (`"my case"`,
/// `normal=(1, 0, 0)`); a bracket inside a word stays (`mag(U)`).
pub fn split(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote = None;
    let mut group = false;
    for c in text.chars() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), c) => cur.push(c),
            (None, '"' | '\'') if !group => quote = Some(c),
            (None, '(' | '[') if !group && (cur.is_empty() || cur.ends_with('=')) => group = true,
            (None, ')' | ']') if group => group = false,
            (None, c) if c.is_whitespace() && group => {}
            (None, c) if c.is_whitespace() => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            (None, c) => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// The verb or tool the first words of `words` name, and how many words
/// that took. Two-word verbs go first; a verb of five or more letters
/// also takes one letter wrong (`slcie`).
fn head(words: &[String]) -> Option<(&'static str, Value, &'static [&'static str], usize)> {
    let folded: Vec<String> = words.iter().map(|w| fold(w).replace(' ', "")).collect();
    for v in VERBS {
        let vw: Vec<&str> = v.words.split(' ').collect();
        if folded.len() >= vw.len() && vw.iter().zip(&folded).all(|(a, b)| a == b) {
            return Some((v.tool, (v.preset)(), v.order, vw.len()));
        }
    }
    let first = words.first()?;
    if let Some(t) = crate::find(first) {
        return Some((t.id, json!({}), &[], 1));
    }
    let f = folded.first()?;
    if f.chars().count() >= 5 {
        for v in VERBS.iter().filter(|v| !v.words.contains(' ')) {
            if crate::search::word_score(f, v.words) >= 0.6 && v.words.len() >= 5 {
                return Some((v.tool, (v.preset)(), v.order, 1));
            }
        }
    }
    None
}

/// The enum choices a field takes (also inside `oneOf`).
pub fn choices(schema: &Value) -> Vec<String> {
    let mut v: Vec<String> = schema["enum"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    if let Some(alts) = schema["oneOf"].as_array() {
        for a in alts {
            v.extend(choices(a));
        }
    }
    v
}

/// The choice `word` names: the choice itself (`-` and `_` alike, case
/// ignored) or the only one it starts (three letters at least).
fn choice(schema: &Value, word: &str) -> Option<String> {
    let w = fold(word).replace(' ', "_");
    let all = choices(schema);
    let norm = |c: &str| c.to_lowercase().replace('-', "_");
    if let Some(c) = all.iter().find(|c| norm(c) == w) {
        return Some(c.clone());
    }
    if w.len() < 3 {
        return None;
    }
    let starts: Vec<&String> = all.iter().filter(|c| norm(c).starts_with(&w)).collect();
    (starts.len() == 1).then(|| starts[0].clone())
}

/// Whether a field takes null.
fn nullable(schema: &Value) -> bool {
    let t = &schema["type"];
    t == "null"
        || t.as_array().is_some_and(|a| a.iter().any(|x| x == "null"))
        || schema["oneOf"]
            .as_array()
            .is_some_and(|a| a.iter().any(|x| x["type"] == "null"))
}

/// The plain types a field takes (`number`, `string`, ...), `oneOf` and
/// type lists opened.
fn types(schema: &Value) -> Vec<String> {
    let mut v = Vec::new();
    match &schema["type"] {
        Value::String(s) => v.push(s.clone()),
        Value::Array(a) => v.extend(a.iter().filter_map(|x| x.as_str().map(str::to_string))),
        _ => {}
    }
    if let Some(alts) = schema["oneOf"].as_array() {
        for a in alts {
            v.extend(types(a));
        }
    }
    v
}

/// The array schema among a field's alternatives.
fn array_schema(schema: &Value) -> Option<&Value> {
    if schema["type"] == "array" {
        return Some(schema);
    }
    schema["oneOf"]
        .as_array()?
        .iter()
        .find(|a| a["type"] == "array")
}

fn number(word: &str) -> Option<f64> {
    let w = word
        .trim_end_matches('°')
        .trim_end_matches("deg")
        .trim_end_matches('%');
    w.parse::<f64>().ok().filter(|x| x.is_finite())
}

/// `word` as a value of a field with `schema`, if it can be one; a choice
/// counts only when `choices_too`.
fn value(schema: &Value, word: &str, choices_too: bool) -> Option<Value> {
    if choices_too && let Some(c) = choice(schema, word) {
        return Some(json!(c));
    }
    if nullable(schema) && matches!(fold(word).as_str(), "none" | "null" | "off") {
        return Some(Value::Null);
    }
    let ts = types(schema);
    if ts.iter().any(|t| t == "integer")
        && let Ok(i) = word.parse::<i64>()
    {
        return Some(json!(i));
    }
    if ts.iter().any(|t| t == "number")
        && let Some(x) = number(word)
    {
        return Some(json!(x));
    }
    if ts.iter().any(|t| t == "boolean") {
        match fold(word).as_str() {
            "true" | "on" | "yes" | "1" => return Some(json!(true)),
            "false" | "off" | "no" | "0" => return Some(json!(false)),
            _ => {}
        }
    }
    if let Some(a) = array_schema(schema) {
        let items = &a["items"];
        let parts: Vec<&str> = word
            .split(',')
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .collect();
        let n = a["minItems"].as_u64().unwrap_or(0) as usize;
        if items["type"] == "number" || items["type"] == "integer" {
            let xs: Option<Vec<f64>> = parts.iter().map(|p| number(p)).collect();
            if let Some(xs) = xs
                && !xs.is_empty()
                && (n == 0 || xs.len() == n)
            {
                return Some(json!(xs));
            }
        } else if items["type"] == "string" || items.get("enum").is_some() {
            return Some(json!(parts));
        }
    }
    if ts.iter().any(|t| t == "string") {
        return Some(json!(word));
    }
    None
}

/// A bare patch or zone name as its item id, for the fields that take
/// items; an id (`patch:walls`, `mesh`) stays.
fn item(session: Option<&Session>, word: &str) -> String {
    if word.contains(':') || word == "mesh" {
        return word.to_string();
    }
    let Some(m) = session.and_then(|s| s.mesh.as_ref()) else {
        return word.to_string();
    };
    let lower = word.to_lowercase();
    if let Some(p) = m
        .mesh
        .patches
        .iter()
        .find(|p| p.name.to_lowercase() == lower)
    {
        return format!("patch:{}", p.name);
    }
    if let Some(z) = m.mesh.zones.iter().find(|z| z.to_lowercase() == lower) {
        return format!("zone:{z}");
    }
    word.to_string()
}

/// The items of an `item` or `items` value as ids (`outlet` is
/// `patch:outlet`).
pub fn items(session: Option<&Session>, v: Value) -> Value {
    match v {
        Value::String(x) => json!(item(session, &x)),
        Value::Array(a) => json!(
            a.iter()
                .filter_map(Value::as_str)
                .map(|x| item(session, x))
                .collect::<Vec<_>>()
        ),
        v => v,
    }
}

/// A text typed for a field as its value (a choice too), as the form
/// reads it.
pub fn value_of(schema: &Value, text: &str) -> Option<Value> {
    let t = text.trim();
    if let Some(a) = array_schema(schema)
        && (a["items"]["type"] == "string" || a["items"].get("enum").is_some())
    {
        return Some(json!(
            t.split(',')
                .map(str::trim)
                .filter(|p| !p.is_empty())
                .collect::<Vec<_>>()
        ));
    }
    value(schema, t, true)
}

/// Whether a field takes a list.
pub fn is_list(schema: &Value) -> bool {
    array_schema(schema).is_some()
}

/// The hint a form shows in an empty field: what kind of value it takes.
pub fn hint(schema: &Value) -> String {
    if let Some(a) = array_schema(schema) {
        let n = a["minItems"].as_u64().unwrap_or(0);
        return match (a["items"]["type"].as_str(), n) {
            (Some("number" | "integer"), 3) => "x, y, z".into(),
            (Some("number" | "integer"), 2) => "a, b".into(),
            _ => "a, b, …".into(),
        };
    }
    let ts = types(schema);
    let mut h = if ts.iter().any(|t| t == "integer") {
        "1".to_string()
    } else if ts.iter().any(|t| t == "number") {
        "0.0".to_string()
    } else if ts.iter().any(|t| t == "boolean") {
        "on / off".to_string()
    } else if ts.iter().any(|t| t == "object") {
        "{ … }".to_string()
    } else {
        String::new()
    };
    if nullable(schema) {
        h.push_str(if h.is_empty() { "none" } else { " / none" });
    }
    h
}

fn takes_items(field: &str) -> bool {
    matches!(field, "item" | "items")
}

/// Read `text` as a typed command. `session` turns patch and zone names
/// into item ids; `None` leaves them as typed.
pub fn parse(text: &str, session: Option<&Session>) -> Result<Typed, Problem> {
    let words = split(text);
    let (tool, preset, order, used) = head(&words).ok_or(Problem::NoTool)?;
    let schema = crate::find(tool)
        .map(|t| t.input_schema())
        .unwrap_or_default();
    let props = schema["properties"]
        .as_object()
        .cloned()
        .unwrap_or_default();
    let required: Vec<String> = schema["required"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    // A tool named by its id fills its required fields in order.
    let order: Vec<String> = if order.is_empty() && used == 1 && words[0].contains('.') {
        required.clone()
    } else {
        order.iter().map(|s| s.to_string()).collect()
    };
    let mut input: Map<String, Value> = preset.as_object().cloned().unwrap_or_default();
    let rest: Vec<String> = words[used..].to_vec();
    let mut loose: Vec<String> = Vec::new();
    // name=value first.
    for w in &rest {
        let Some((k, v)) = w.split_once('=').or_else(|| {
            w.split_once(':')
                .filter(|(k, _)| props.contains_key(*k) && !takes_items(k))
        }) else {
            loose.push(w.clone());
            continue;
        };
        if k.is_empty() {
            loose.push(w.clone());
            continue;
        }
        let key = if props.contains_key(k) {
            k.to_string()
        } else {
            let starts: Vec<&String> = props.keys().filter(|p| p.starts_with(k)).collect();
            match starts.as_slice() {
                [one] => (*one).clone(),
                _ => return Err(Problem::Field(k.to_string())),
            }
        };
        let s = &props[&key];
        let mut val = value(s, v, true).ok_or_else(|| Problem::Value {
            field: key.clone(),
            word: v.to_string(),
        })?;
        if takes_items(&key) {
            val = items(session, val);
        }
        input.insert(key, val);
    }
    // Then the loose words, in order.
    let mut i = 0;
    while i < loose.len() {
        let w = &loose[i];
        let free = |k: &str, input: &Map<String, Value>| !input.contains_key(k);
        // A choice of exactly one free field (the verb's own order first).
        let mut by_choice: Vec<String> = order
            .iter()
            .map(|o| o.trim_end_matches("...").to_string())
            .chain(props.keys().cloned())
            .filter(|k| free(k, &input) && props.get(k).is_some_and(|s| choice(s, w).is_some()))
            .collect();
        by_choice.dedup();
        if let Some(k) = by_choice.first().cloned() {
            let c = choice(&props[&k], w).unwrap_or_default();
            input.insert(k, json!(c));
            i += 1;
            continue;
        }
        // The verb's next free field that takes the word.
        let next = order.iter().find(|o| {
            let k = o.trim_end_matches("...");
            free(k, &input) && props.get(k).is_some_and(|s| value(s, w, false).is_some())
        });
        if let Some(o) = next {
            let k = o.trim_end_matches("...").to_string();
            let s = &props[&k];
            if o.ends_with("...") {
                let all = &loose[i..];
                let val = if array_schema(s).is_some() {
                    json!(
                        all.iter()
                            .map(|x| if takes_items(&k) {
                                item(session, x)
                            } else {
                                x.clone()
                            })
                            .collect::<Vec<_>>()
                    )
                } else {
                    json!(all.join(" "))
                };
                input.insert(k, val);
                break;
            }
            let mut val = value(s, w, false).unwrap_or(Value::Null);
            if takes_items(&k)
                && let Value::String(x) = &val
            {
                val = json!(item(session, x));
            }
            input.insert(k, val);
            i += 1;
            continue;
        }
        // The only free field of the word's type (numbers only: a word
        // would fit any text field).
        if number(w).is_some() {
            let fits: Vec<&String> = props
                .iter()
                .filter(|(k, s)| {
                    free(k, &input)
                        && types(s).iter().any(|t| t == "number" || t == "integer")
                        && value(s, w, false).is_some()
                })
                .map(|(k, _)| k)
                .collect();
            if let [one] = fits.as_slice() {
                let k = (*one).clone();
                let val = value(&props[&k], w, false).unwrap_or(Value::Null);
                input.insert(k, val);
                i += 1;
                continue;
            }
        }
        return Err(Problem::Word(w.clone()));
    }
    let missing = required
        .iter()
        .filter(|r| !input.contains_key(*r))
        .cloned()
        .collect();
    Ok(Typed {
        tool,
        input: Value::Object(input),
        missing,
        head: words[..used].join(" "),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(text: &str) -> (&'static str, Value) {
        let t = parse(text, None).unwrap_or_else(|e| panic!("{text}: {e:?}"));
        assert!(t.missing.is_empty(), "{text}: missing {:?}", t.missing);
        (t.tool, t.input)
    }

    /// Invariant: the examples of the plan read as their tool calls:
    /// choices by name, numbers into the verb's next field, vectors,
    /// quoted paths, `name=value`, a tool by its id, a typo in a long
    /// verb. Breaks if the palette's typed commands stopped meaning what
    /// the Help page says they mean.
    #[test]
    fn reads_the_examples() {
        assert_eq!(
            ok("slice z 0.3"),
            ("slice.set", json!({"axis": "z", "offset": 0.3}))
        );
        assert_eq!(
            ok("slice 0.3 z"),
            ("slice.set", json!({"axis": "z", "offset": 0.3}))
        );
        assert_eq!(
            ok("slcie z 0.3"),
            ("slice.set", json!({"axis": "z", "offset": 0.3}))
        );
        assert_eq!(
            ok("threshold 70"),
            ("display.threshold", json!({"value": 70.0}))
        );
        assert_eq!(
            ok("threshold 0.9 skewness"),
            (
                "display.threshold",
                json!({"value": 0.9, "metric": "skewness"})
            )
        );
        assert_eq!(
            ok("threshold none"),
            ("display.threshold", json!({"value": null}))
        );
        assert_eq!(ok("view top"), ("view.standard", json!({"view": "top"})));
        assert_eq!(
            ok("render wire"),
            ("display.render_mode", json!({"mode": "wireframe"}))
        );
        assert_eq!(
            ok("open \"~/my case/foehncraft.vtkhdf\""),
            ("mesh.open", json!({"path": "~/my case/foehncraft.vtkhdf"}))
        );
        assert_eq!(
            ok("open ~/a b.vtu"),
            ("mesh.open", json!({"path": "~/a b.vtu"}))
        );
        assert_eq!(
            ok("clip normal=(1, 0, 0) off=0.2"),
            (
                "clip.set",
                json!({"normal": [1.0, 0.0, 0.0], "offset": 0.2})
            )
        );
        assert_eq!(
            ok("hide patch:outlet walls"),
            (
                "display.visibility",
                json!({"action": "hide", "items": ["patch:outlet", "walls"]})
            )
        );
        assert_eq!(
            ok("show all"),
            ("display.visibility", json!({"action": "show_all"}))
        );
        assert_eq!(ok("zoom 2"), ("view.zoom", json!({"factor": 2.0})));
        assert_eq!(
            ok("rotate y 90°"),
            ("view.rotate", json!({"axis": "y", "deg": 90.0}))
        );
        assert_eq!(
            ok("colour field p"),
            ("display.color_by", json!({"by": "field", "field": "p"}))
        );
        assert_eq!(
            ok("calc speed mag(U) * 2"),
            (
                "field.calculate",
                json!({"name": "speed", "formula": "mag(U) * 2"})
            )
        );
        assert_eq!(
            ok("slice.set axis=y count=3"),
            ("slice.set", json!({"axis": "y", "count": 3}))
        );
        assert_eq!(
            ok("view.standard back"),
            ("view.standard", json!({"view": "back"}))
        );
        assert_eq!(ok("undo"), ("journal.undo", json!({})));
    }

    /// Invariant: what cannot be read says why, and a required field left
    /// out is named, not guessed. Breaks if a typo ran a wrong call.
    #[test]
    fn says_what_is_wrong() {
        assert_eq!(parse("frobnicate 3", None), Err(Problem::NoTool));
        assert_eq!(
            parse("slice z banana", None),
            Err(Problem::Word("banana".into()))
        );
        assert_eq!(
            parse("slice colour=3", None),
            Err(Problem::Field("colour".into()))
        );
        assert_eq!(
            parse("zoom factor=big", None),
            Err(Problem::Value {
                field: "factor".into(),
                word: "big".into()
            })
        );
        let t = parse("open", None).unwrap();
        assert_eq!((t.tool, t.missing), ("mesh.open", vec!["path".to_string()]));
        // Two letters are no typo of a verb.
        assert_eq!(parse("zo 2", None), Err(Problem::NoTool));
    }

    /// Invariant: every verb names a registered tool, its fixed input and
    /// its fields are fields of that tool's schema, and no two verbs take
    /// the same words. Breaks when a tool is renamed or loses a field the
    /// palette still fills.
    #[test]
    fn verbs_name_real_fields() {
        let mut seen = std::collections::HashSet::new();
        for v in VERBS {
            assert!(seen.insert(v.words), "{} twice", v.words);
            let t =
                crate::find(v.tool).unwrap_or_else(|| panic!("{}: no tool {}", v.words, v.tool));
            let s = t.input_schema();
            let props = s["properties"].as_object().unwrap();
            for o in v.order {
                let k = o.trim_end_matches("...");
                assert!(props.contains_key(k), "{}: {} has no {k}", v.words, v.tool);
            }
            for k in (v.preset)().as_object().unwrap().keys() {
                assert!(props.contains_key(k), "{}: {} has no {k}", v.words, v.tool);
            }
        }
    }
}
