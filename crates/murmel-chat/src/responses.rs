//! The built-in loop over OpenAI's Responses API, with your own API key
//! (the maintainer's cards of 2026-12-09: keys in the system's keychain,
//! the environment's OPENAI_API_KEY first).
//!
//! Shapes from OpenAI's API reference ("Responses": create, streaming
//! events, function calling). Earlier turns go as input items; within a
//! turn each round continues the last response (`previous_response_id`)
//! with the tools' outputs, so the model's own reasoning items stay on
//! the server and need not be sent back.

use std::io::BufRead;
use std::time::Duration;

use base64::Engine as _;
use serde_json::{Value, json};

use crate::brain::{Brain, Link, Message, TurnRequest};
use crate::openai::agent;
use crate::toolset::{self, Wanted};
use crate::web::{self, Source, WebEnd, WebStep};

pub const URL: &str = "https://api.openai.com/v1/responses";
/// The models offered, the default first.
pub const MODELS: &[&str] = &["gpt-6.2-sol", "gpt-6.2-astra"];

/// Dollars per million tokens: in, out and cached in (OpenAI pricing,
/// standard tier, 2026-12).
pub fn price(model: &str) -> Option<(f64, f64, f64)> {
    match model {
        "gpt-6.2-sol" | "gpt-6.1-sol" => Some((2.0, 10.0, 0.10)),
        "gpt-6.2-astra" => Some((8.0, 40.0, 0.40)),
        _ => None,
    }
}

pub struct Responses {
    pub key: String,
    pub model: String,
    /// The endpoint (tests point it at a stand-in).
    pub url: String,
    /// Send pictures the tools make.
    pub pictures: bool,
}

/// The earlier conversation as input items.
pub fn input(history: &[Message]) -> Vec<Value> {
    history
        .iter()
        .filter_map(|m| match m {
            Message::User(t) => Some(json!({"role": "user", "content": t})),
            Message::Assistant(t) if !t.is_empty() => {
                Some(json!({"role": "assistant", "content": t}))
            }
            Message::Assistant(_) => None,
            Message::Call { id, tool, input } => Some(json!({
                "type": "function_call",
                "call_id": id,
                "name": crate::relay::wire_name(tool),
                "arguments": input.to_string(),
            })),
            Message::Result { id, content, .. } => Some(json!({
                "type": "function_call_output",
                "call_id": id,
                "output": content,
            })),
        })
        .collect()
}

/// One response, put together from the stream.
#[derive(Default, Debug)]
struct Answered {
    id: String,
    /// The function calls: call id, name, arguments (JSON text).
    calls: Vec<(String, String, String)>,
    input: u64,
    cached: u64,
    output: u64,
    status: String,
    error: Option<String>,
    /// Web searches, each with a price of its own.
    searches: u64,
}

/// A `web_search_call` item as a step that ended.
fn web_step(it: &Value) -> Option<WebStep> {
    let id = it["id"].as_str()?;
    let a = &it["action"];
    let mut end = WebEnd {
        problem: if it["status"] == "failed" {
            "failed".into()
        } else {
            String::new()
        },
        sources: a["sources"]
            .as_array()
            .map(|s| web::sources(s))
            .unwrap_or_default(),
    };
    Some(
        match a["type"].as_str()? {
            "open_page" | "find_in_page" => {
                let url = a["url"].as_str().unwrap_or_default();
                if web::is_address(url) && end.sources.is_empty() {
                    end.sources.push(Source {
                        title: String::new(),
                        url: url.into(),
                    });
                }
                WebStep::open(id, url)
            }
            _ => {
                let q = a["queries"]
                    .as_array()
                    .map(|q| {
                        q.iter()
                            .filter_map(Value::as_str)
                            .collect::<Vec<_>>()
                            .join("; ")
                    })
                    .filter(|q| !q.is_empty());
                WebStep::search(
                    id,
                    &q.unwrap_or_else(|| a["query"].as_str().unwrap_or_default().into()),
                )
            }
        }
        .ended(end),
    )
}

/// The pages a message rests on that its text does not already link.
fn unnamed_pages(it: &Value) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for part in it["content"].as_array().into_iter().flatten() {
        let text = part["text"].as_str().unwrap_or_default();
        for n in part["annotations"].as_array().into_iter().flatten() {
            if n["type"] == "url_citation"
                && let Some(u) = n["url"].as_str()
                && web::is_address(u)
                && !text.contains(u)
                && !out.iter().any(|o| o == u)
            {
                out.push(u.into());
            }
        }
    }
    out
}

fn read_event(v: &Value, a: &mut Answered, link: &Link) {
    match v["type"].as_str().unwrap_or_default() {
        "response.created" => {
            a.id = v["response"]["id"].as_str().unwrap_or_default().into();
        }
        "response.output_text.delta" => link.say(v["delta"].as_str().unwrap_or_default()),
        "response.output_item.done" => {
            let it = &v["item"];
            if it["type"] == "function_call" {
                let id = it["call_id"].as_str().unwrap_or_default().to_string();
                if !a.calls.iter().any(|c| c.0 == id) {
                    a.calls.push((
                        id,
                        it["name"].as_str().unwrap_or_default().into(),
                        it["arguments"].as_str().unwrap_or_default().into(),
                    ));
                }
            } else if it["type"] == "web_search_call" {
                if it["action"]["type"] == "search" {
                    a.searches += 1;
                }
                if let Some(s) = web_step(it) {
                    link.web(s);
                }
            } else if it["type"] == "message" {
                let pages = unnamed_pages(it);
                if !pages.is_empty() {
                    let links: Vec<String> = pages.iter().map(|u| web::link(u)).collect();
                    link.say(&format!(" ({})", links.join(", ")));
                }
            }
        }
        t @ ("response.completed" | "response.incomplete" | "response.failed") => {
            let r = &v["response"];
            if let Some(id) = r["id"].as_str() {
                a.id = id.into();
            }
            let u = &r["usage"];
            let cached = u["input_tokens_details"]["cached_tokens"]
                .as_u64()
                .unwrap_or(0);
            a.input = u["input_tokens"]
                .as_u64()
                .unwrap_or(0)
                .saturating_sub(cached);
            a.cached = cached;
            a.output = u["output_tokens"].as_u64().unwrap_or(0);
            a.status = r["status"].as_str().unwrap_or(&t[9..]).into();
            if t == "response.failed" {
                a.error = Some(
                    r["error"]["message"]
                        .as_str()
                        .unwrap_or("the response failed")
                        .into(),
                );
            }
        }
        "error" => {
            a.error = Some(
                v["message"]
                    .as_str()
                    .or_else(|| v["error"]["message"].as_str())
                    .unwrap_or("error")
                    .into(),
            );
        }
        _ => {}
    }
}

fn cost(model: &str, a: &Answered) -> f64 {
    let Some((i, o, c)) = price(model) else {
        return 0.0;
    };
    (a.input as f64 * i + a.cached as f64 * c + a.output as f64 * o) / 1e6
        + a.searches as f64 * web::SEARCH_USD
}

impl Responses {
    fn ask(&self, body: &Value, link: &Link) -> Result<Answered, String> {
        let mut resp = agent(Duration::from_secs(15))
            .post(&self.url)
            .header("Authorization", &format!("Bearer {}", self.key))
            .send_json(body)
            .map_err(|e| format!("cannot reach the OpenAI API: {e}"))?;
        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.body_mut().read_to_string().unwrap_or_default();
            let msg = serde_json::from_str::<Value>(&text)
                .ok()
                .and_then(|v| v["error"]["message"].as_str().map(str::to_string))
                .unwrap_or(text);
            return Err(format!("the OpenAI API answered {status}: {msg}"));
        }
        let reader =
            std::io::BufReader::new(resp.body_mut().with_config().limit(u64::MAX).reader());
        let mut a = Answered::default();
        for line in reader.lines() {
            if link.stopped() {
                break;
            }
            let line = line.map_err(|e| format!("the OpenAI API: {e}"))?;
            if let Some(data) = line.strip_prefix("data:")
                && let Ok(v) = serde_json::from_str::<Value>(data.trim())
            {
                read_event(&v, &mut a, link);
            }
        }
        Ok(a)
    }
}

impl Brain for Responses {
    fn turn(&mut self, req: TurnRequest, link: &Link) -> Result<(), String> {
        let mut tools: Vec<Value> = toolset::offered(&req.tools)
            .iter()
            .map(|t| {
                json!({
                    "type": "function",
                    "name": t.name,
                    "description": t.description,
                    "parameters": t.schema,
                    "strict": false,
                })
            })
            .collect();
        // the pages a search read are only named when asked for
        let mut include = json!([]);
        if req.web {
            tools.push(json!({"type": "web_search"}));
            include = json!(["web_search_call.action.sources"]);
        }
        let mut body = json!({
            "include": include,
            "model": self.model,
            "instructions": req.system,
            "input": input(&req.history),
            "tools": tools,
            "stream": true,
        });
        loop {
            let a = self.ask(&body, link)?;
            link.usage(a.input + a.cached, a.output);
            link.cost(cost(&self.model, &a));
            if let Some(e) = a.error {
                return Err(format!("the OpenAI API: {e}"));
            }
            if link.stopped() || a.calls.is_empty() {
                if a.status == "incomplete" {
                    link.say("\n\n(the answer was cut short)");
                }
                return Ok(());
            }
            let mut items = Vec::new();
            let mut pictures = Vec::new();
            for (id, name, args) in a.calls {
                let input = if args.trim().is_empty() {
                    json!({})
                } else {
                    match serde_json::from_str::<Value>(&args) {
                        Ok(v) => v,
                        Err(e) => {
                            items.push(json!({"type": "function_call_output", "call_id": id,
                                "output": format!("INVALID_JSON: the arguments were not JSON: {e}")}));
                            continue;
                        }
                    }
                };
                let out = match toolset::wanted(&req.tools, &name, input) {
                    Wanted::Answer(v) => v.to_string(),
                    Wanted::Call(tool, input) => {
                        let Some(ans) = link.call(&id, &tool, input) else {
                            return Ok(());
                        };
                        if self.pictures {
                            pictures.extend(ans.images);
                        }
                        ans.content.to_string()
                    }
                };
                items.push(json!({"type": "function_call_output", "call_id": id, "output": out}));
            }
            if !pictures.is_empty() {
                let mut content =
                    vec![json!({"type": "input_text", "text": "Pictures the tools made:"})];
                for png in &pictures {
                    content.push(json!({"type": "input_image", "image_url": format!(
                        "data:image/png;base64,{}",
                        base64::engine::general_purpose::STANDARD.encode(png)
                    )}));
                }
                items.push(json!({"role": "user", "content": content}));
            }
            body = json!({
                "include": include,
                "model": self.model,
                "instructions": req.system,
                "previous_response_id": a.id,
                "input": items,
                "tools": tools,
                "stream": true,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: earlier calls go back as function_call items with their
    /// arguments as JSON text and wire names, results as
    /// function_call_output with the same call id. Breaks when ids or
    /// names stop matching, which the API refuses.
    #[test]
    fn history_becomes_items() {
        let h = vec![
            Message::User("fit".into()),
            Message::Call {
                id: "c1".into(),
                tool: "view.fit".into(),
                input: json!({"a": 1}),
            },
            Message::Result {
                id: "c1".into(),
                content: "{}".into(),
                is_error: false,
            },
            Message::Assistant("Done.".into()),
        ];
        let i = input(&h);
        assert_eq!(i[1]["name"], "view__fit");
        assert_eq!(i[1]["arguments"], "{\"a\":1}");
        assert_eq!(i[2]["call_id"], "c1");
        assert_eq!(i[3]["role"], "assistant");
    }

    /// Invariant: a streamed response is put together: text goes out at
    /// once, each function call is kept once, and the id, status and
    /// tokens (cached apart) come from the last event.
    #[test]
    fn events_are_put_together() {
        let (tx, rx) = std::sync::mpsc::channel();
        let (_atx, arx) = std::sync::mpsc::channel();
        let link = Link::new(
            tx,
            arx,
            std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
            std::sync::Arc::new(|| {}),
        );
        let mut a = Answered::default();
        let call = json!({"type": "function_call", "call_id": "k", "name": "view__fit", "arguments": "{}"});
        for e in [
            json!({"type": "response.created", "response": {"id": "r1"}}),
            json!({"type": "response.output_text.delta", "delta": "Fit"}),
            json!({"type": "response.output_item.done", "item": call}),
            json!({"type": "response.output_item.done", "item": call}),
            json!({"type": "response.completed", "response": {"id": "r1", "status": "completed",
                "usage": {"input_tokens": 50, "input_tokens_details": {"cached_tokens": 20}, "output_tokens": 7}}}),
        ] {
            read_event(&e, &mut a, &link);
        }
        assert_eq!(a.id, "r1");
        assert_eq!(a.calls.len(), 1);
        assert_eq!((a.input, a.cached, a.output), (30, 20, 7));
        assert_eq!(a.status, "completed");
        assert_eq!(rx.try_recv().unwrap(), crate::Event::Text("Fit".into()));
        let want = (30.0 * 2.0 + 20.0 * 0.10 + 7.0 * 10.0) / 1e6;
        assert!((cost("gpt-6.2-sol", &a) - want).abs() < 1e-12);
        assert!(rx.try_recv().is_err());
        // a search is a step with its pages and a price; a page the text
        // does not link itself is named after it
        for e in [
            json!({"type": "response.output_item.done", "item": {"type": "web_search_call", "id": "w1", "status": "completed",
                "action": {"type": "search", "queries": ["q", "r"], "sources": [{"type": "url", "url": "https://a.org"}]}}}),
            json!({"type": "response.output_item.done", "item": {"type": "message", "content": [{"type": "output_text",
                "text": "See [b](https://b.org).", "annotations": [
                    {"type": "url_citation", "url": "https://b.org", "title": "B"},
                    {"type": "url_citation", "url": "https://c.org/x", "title": "C"}]}]}}),
        ] {
            read_event(&e, &mut a, &link);
        }
        let page = Source {
            title: String::new(),
            url: "https://a.org".into(),
        };
        let step = WebStep::search("w1", "q; r").ended(WebEnd {
            problem: String::new(),
            sources: vec![page],
        });
        assert_eq!(rx.try_recv().unwrap(), crate::Event::Web(step));
        assert_eq!(
            rx.try_recv().unwrap(),
            crate::Event::Text(" ([c.org](https://c.org/x))".into())
        );
        assert!((cost("gpt-6.2-sol", &a) - want - web::SEARCH_USD).abs() < 1e-12);
    }
}
