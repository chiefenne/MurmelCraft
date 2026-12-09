//! The tools a model of the built-in loop is given: the core set at once,
//! and two more to reach the rest (the maintainer's card of 2026-12-09,
//! "core set plus tool search"): `tools_search` finds tools by words and
//! returns their schemas, `tools_call` calls one of them by its id. So a
//! small local model is not handed all 150 tools with every request.

use serde_json::{Value, json};

use crate::brain::ToolSpec;
use crate::relay::{tool_name, wire_name};

pub const SEARCH: &str = "tools_search";
pub const CALL: &str = "tools_call";

/// The most tools a search returns.
pub const FOUND: usize = 12;

/// A tool as a model's request carries it: wire name, description,
/// JSON schema.
#[derive(Clone, Debug, PartialEq)]
pub struct Offered {
    pub name: String,
    pub description: String,
    pub schema: Value,
}

/// The tools to offer: the core ones (all, when none is marked core or
/// there are few) and the two search tools.
pub fn offered(tools: &[ToolSpec]) -> Vec<Offered> {
    let few = tools.len() <= 40;
    let core: Vec<&ToolSpec> = if few || !tools.iter().any(|t| t.core) {
        tools.iter().collect()
    } else {
        tools.iter().filter(|t| t.core).collect()
    };
    let mut out: Vec<Offered> = core
        .iter()
        .map(|t| Offered {
            name: wire_name(&t.name),
            description: t.description.clone(),
            schema: schema(&t.schema),
        })
        .collect();
    if core.len() < tools.len() {
        out.push(Offered {
            name: SEARCH.into(),
            description: format!(
                "Find more tools by words (there are {} in all; you see {} at once). \
                 Returns their ids, what they do and their input schemas; call one with {CALL}.",
                tools.len(),
                core.len()
            ),
            schema: json!({
                "type": "object",
                "properties": {"query": {"type": "string", "description": "Words of what you want to do, such as 'streamlines seed' or 'export movie'"}},
                "required": ["query"],
            }),
        });
        out.push(Offered {
            name: CALL.into(),
            description: "Call a tool that tools_search found, by its id (such as probe.add), with its arguments.".into(),
            schema: json!({
                "type": "object",
                "properties": {
                    "name": {"type": "string"},
                    "arguments": {"type": "object"},
                },
                "required": ["name"],
            }),
        });
    }
    out
}

/// A schema a model service takes: an object.
fn schema(s: &Value) -> Value {
    if s.get("type") == Some(&json!("object")) {
        s.clone()
    } else {
        json!({"type": "object", "properties": {}})
    }
}

/// The tools whose id or description holds the most of `query`'s words.
pub fn search(tools: &[ToolSpec], query: &str) -> Value {
    let words: Vec<String> = query
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.len() > 1)
        .map(str::to_lowercase)
        .collect();
    let mut scored: Vec<(usize, &ToolSpec)> = tools
        .iter()
        .map(|t| {
            let hay = format!("{} {}", t.name, t.description).to_lowercase();
            let id = t.name.to_lowercase();
            let s = words
                .iter()
                .map(|w| {
                    usize::from(hay.contains(w.as_str())) + 2 * usize::from(id.contains(w.as_str()))
                })
                .sum();
            (s, t)
        })
        .filter(|(s, _)| *s > 0)
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.name.cmp(&b.1.name)));
    json!({
        "tools": scored.iter().take(FOUND).map(|(_, t)| json!({
            "id": t.name,
            "description": t.description,
            "input_schema": t.schema,
        })).collect::<Vec<_>>()
    })
}

/// What a model asked for: a tool to call (its id and input), or a
/// search answered here.
pub enum Wanted {
    Call(String, Value),
    Answer(Value),
}

/// Read a model's call of `wire` with `args`.
pub fn wanted(tools: &[ToolSpec], wire: &str, args: Value) -> Wanted {
    match wire {
        SEARCH => Wanted::Answer(search(tools, args["query"].as_str().unwrap_or_default())),
        CALL => {
            let name = args["name"].as_str().unwrap_or_default();
            // a model may give the wire name back
            let id = if name.contains("__") {
                tool_name(name)
            } else {
                name.to_string()
            };
            let input = match args.get("arguments") {
                Some(Value::Object(o)) => Value::Object(o.clone()),
                Some(Value::String(s)) => serde_json::from_str(s).unwrap_or_else(|_| json!({})),
                _ => json!({}),
            };
            Wanted::Call(id, input)
        }
        w => Wanted::Call(tool_name(w), args),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(name: &str, core: bool, d: &str) -> ToolSpec {
        ToolSpec {
            name: name.into(),
            description: d.into(),
            schema: json!({"type": "object"}),
            core,
        }
    }

    /// Invariant: with many tools a model gets the core ones and the two
    /// search tools; a search finds a tool by words of its id or text and
    /// a call by id comes back as that tool. Breaks if all tools are sent
    /// again, or a found tool cannot be called.
    #[test]
    fn core_tools_and_search() {
        let mut tools: Vec<ToolSpec> = (0..60)
            .map(|i| spec(&format!("x.t{i}"), false, "other"))
            .collect();
        tools.push(spec("view.fit", true, "Fit the view"));
        tools.push(spec("stream.set", false, "Streamlines from seeds"));
        let o = offered(&tools);
        let names: Vec<&str> = o.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, ["view__fit", SEARCH, CALL]);
        let found = search(&tools, "streamlines seeds");
        assert_eq!(found["tools"][0]["id"], "stream.set");
        match wanted(
            &tools,
            CALL,
            json!({"name": "stream.set", "arguments": {"count": 3}}),
        ) {
            Wanted::Call(id, input) => {
                assert_eq!(id, "stream.set");
                assert_eq!(input["count"], 3);
            }
            Wanted::Answer(_) => panic!("a call"),
        }
        assert!(
            matches!(wanted(&tools, "view__fit", json!({})), Wanted::Call(id, _) if id == "view.fit")
        );
        // few tools: all at once, no search
        assert_eq!(offered(&tools[58..]).len(), 4);
    }
}
