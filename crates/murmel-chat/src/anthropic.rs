//! The built-in loop over the Claude API (Messages, streamed), with your
//! own API key (the maintainer's cards of 2026-12-09: keys in the
//! system's keychain, the environment's ANTHROPIC_API_KEY first).
//!
//! Shapes from the Claude API reference (Messages, streaming,
//! tool use; API version 2026-10-21). Within one turn the assistant's
//! content blocks, thinking included, go back unchanged with the tool
//! results, as tool use with thinking requires.

use std::collections::BTreeMap;
use std::io::BufRead;
use std::time::Duration;

use base64::Engine as _;
use serde_json::{Value, json};

use crate::brain::{Brain, Link, Message, TurnRequest};
use crate::openai::agent;
use crate::toolset::{self, Wanted};
use crate::web::{self, WebEnd, WebStep};

pub const URL: &str = "https://api.anthropic.com/v1/messages";
pub const VERSION: &str = "2026-10-21";
/// The models offered, the default first.
pub const MODELS: &[&str] = &[
    "claude-sonnet-5-5",
    "claude-opus-5-5",
    "claude-haiku-5-5",
    "claude-fable-5-2",
];

/// Dollars per million tokens: in, out and read from the cache (Claude
/// API pricing, 2026-12; the long-prompt rate of Haiku is not counted).
/// Writing to the cache costs 1.25 times the input price.
pub fn price(model: &str) -> Option<(f64, f64, f64)> {
    match model {
        "claude-sonnet-5-5" => Some((2.0, 10.0, 0.10)),
        "claude-opus-5-5" => Some((4.0, 20.0, 0.20)),
        "claude-haiku-5-5" => Some((0.10, 0.50, 0.01)),
        "claude-fable-5-2" => Some((8.0, 40.0, 0.20)),
        _ => None,
    }
}

/// How often a paused web turn is sent on before it is given up.
const MAX_PAUSES: usize = 10;

/// What one request cost, in dollars.
fn cost(model: &str, a: &Answered) -> f64 {
    let Some((i, o, r)) = price(model) else {
        return 0.0;
    };
    (a.input as f64 * i
        + a.cache_write as f64 * i * 1.25
        + a.cache_read as f64 * r
        + a.output as f64 * o)
        / 1e6
        + a.searches as f64 * web::SEARCH_USD
}

/// The service's own web tools: the basic search, and the page reader,
/// which opens only addresses that you wrote or that a search found
/// (never one from a tool's result).
fn web_tools() -> [Value; 2] {
    [
        json!({"type": "web_search_20250305", "name": "web_search", "max_uses": web::MAX_USES}),
        json!({"type": "web_fetch_20250910", "name": "web_fetch", "max_uses": web::MAX_USES,
            "max_content_tokens": 30_000,
            "url_sources": {"client_tool_results": {"type": "none"}}}),
    ]
}

/// The web step a `server_tool_use` block starts.
fn web_step(b: &Value) -> Option<WebStep> {
    let id = b["id"].as_str()?;
    let s = |k: &str| b["input"][k].as_str().unwrap_or_default();
    match b["name"].as_str()? {
        "web_search" => Some(WebStep::search(id, s("query"))),
        "web_fetch" => Some(WebStep::open(id, s("url"))),
        _ => None,
    }
}

/// How a web step ended, from its result block.
fn web_end(content: &Value) -> WebEnd {
    WebEnd {
        problem: content["error_code"]
            .as_str()
            .unwrap_or_default()
            .replace('_', " "),
        sources: match content {
            Value::Array(pages) => web::sources(pages),
            one => web::sources(&[json!({
                "url": one["url"],
                "title": one["content"]["title"],
            })]),
        },
    }
}

pub struct Messages {
    pub key: String,
    pub model: String,
    /// The endpoint (tests point it at a stand-in).
    pub url: String,
}

/// The conversation as Messages API messages: calls as `tool_use`
/// blocks of the assistant, results as `tool_result` blocks of the user.
pub fn messages(history: &[Message]) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    let mut push = |role: &str, block: Value| match out.last_mut() {
        Some(last) if last["role"] == role => {
            if let Some(a) = last["content"].as_array_mut() {
                a.push(block);
            }
        }
        _ => out.push(json!({"role": role, "content": [block]})),
    };
    for m in history {
        match m {
            Message::User(t) => push("user", json!({"type": "text", "text": t})),
            Message::Assistant(t) if !t.is_empty() => {
                push("assistant", json!({"type": "text", "text": t}));
            }
            Message::Assistant(_) => {}
            Message::Call { id, tool, input } => push(
                "assistant",
                json!({"type": "tool_use", "id": id, "name": crate::relay::wire_name(tool), "input": input}),
            ),
            Message::Result {
                id,
                content,
                is_error,
            } => push(
                "user",
                json!({"type": "tool_result", "tool_use_id": id, "content": content, "is_error": is_error}),
            ),
        }
    }
    out
}

/// One answer, put together from the stream.
#[derive(Default, Debug)]
struct Answered {
    /// The content blocks in order, as they go back to the API.
    blocks: BTreeMap<u64, Value>,
    /// Tool inputs being streamed, by block.
    partial: BTreeMap<u64, String>,
    stop: String,
    /// Web steps under way.
    web: Vec<WebStep>,
    /// Web searches, each with a price of its own.
    searches: u64,
    /// Tokens in, not from or into the cache.
    input: u64,
    cache_write: u64,
    cache_read: u64,
    output: u64,
    error: Option<String>,
}

fn read_event(v: &Value, a: &mut Answered, link: &Link) {
    let i = v["index"].as_u64().unwrap_or(0);
    match v["type"].as_str().unwrap_or_default() {
        "message_start" => {
            let u = &v["message"]["usage"];
            a.input = u["input_tokens"].as_u64().unwrap_or(0);
            a.cache_write = u["cache_creation_input_tokens"].as_u64().unwrap_or(0);
            a.cache_read = u["cache_read_input_tokens"].as_u64().unwrap_or(0);
        }
        "content_block_start" => {
            let b = v["content_block"].clone();
            // a search's or a page read's result comes as one block
            if let Some(id) = b["tool_use_id"].as_str()
                && let Some(n) = a.web.iter().position(|s| s.id == id)
            {
                let s = a.web.remove(n);
                link.web(s.ended(web_end(&b["content"])));
            }
            a.blocks.insert(i, b);
        }
        "content_block_delta" => {
            let d = &v["delta"];
            let Some(b) = a.blocks.get_mut(&i) else {
                return;
            };
            match d["type"].as_str().unwrap_or_default() {
                "text_delta" => {
                    let t = d["text"].as_str().unwrap_or_default();
                    link.say(t);
                    let old = b["text"].as_str().unwrap_or_default().to_string();
                    b["text"] = json!(old + t);
                }
                "thinking_delta" => {
                    let old = b["thinking"].as_str().unwrap_or_default().to_string();
                    b["thinking"] = json!(old + d["thinking"].as_str().unwrap_or_default());
                }
                "citations_delta" => match b["citations"].as_array_mut() {
                    Some(c) => c.push(d["citation"].clone()),
                    None => b["citations"] = json!([d["citation"]]),
                },
                "signature_delta" => b["signature"] = d["signature"].clone(),
                "input_json_delta" => a
                    .partial
                    .entry(i)
                    .or_default()
                    .push_str(d["partial_json"].as_str().unwrap_or_default()),
                _ => {}
            }
        }
        "content_block_stop" => {
            if let (Some(p), Some(b)) = (a.partial.remove(&i), a.blocks.get_mut(&i)) {
                // a tool input streamed early is checked here: one that is
                // not JSON goes back as an error instead of running
                b["input"] = if p.trim().is_empty() {
                    json!({})
                } else {
                    serde_json::from_str(&p).unwrap_or_else(|_| json!({"__invalid": p}))
                };
            }
            let Some(b) = a.blocks.get(&i) else {
                return;
            };
            if b["type"] == "server_tool_use"
                && let Some(s) = web_step(b)
            {
                link.web(s.clone());
                a.web.push(s);
            }
            // the pages a passage rests on, as links behind it
            let mut named: Vec<&str> = Vec::new();
            for c in b["citations"].as_array().into_iter().flatten() {
                if let Some(u) = c["url"].as_str()
                    && web::is_address(u)
                    && !named.contains(&u)
                {
                    named.push(u);
                }
            }
            for u in named {
                link.say(&format!(" ({})", web::link(u)));
            }
        }
        "message_delta" => {
            if let Some(s) = v["delta"]["stop_reason"].as_str() {
                a.stop = s.into();
            }
            // the counts here are the whole request's: with web steps
            // they are more than the first event said
            let u = &v["usage"];
            let n = |k: &str, old: u64| u[k].as_u64().unwrap_or(old);
            a.output = n("output_tokens", a.output);
            a.input = n("input_tokens", a.input);
            a.cache_write = n("cache_creation_input_tokens", a.cache_write);
            a.cache_read = n("cache_read_input_tokens", a.cache_read);
            a.searches = u["server_tool_use"]["web_search_requests"]
                .as_u64()
                .unwrap_or(a.searches);
        }
        "error" => {
            a.error = Some(v["error"]["message"].as_str().unwrap_or("error").into());
        }
        _ => {}
    }
}

impl Messages {
    /// Send a request and put its answer together; `web` are the web steps
    /// an earlier request of the turn left open.
    fn ask(&self, body: &Value, web: Vec<WebStep>, link: &Link) -> Result<Answered, String> {
        let mut resp = agent(Duration::from_secs(15))
            .post(&self.url)
            .header("x-api-key", &self.key)
            .header("anthropic-version", VERSION)
            .send_json(body)
            .map_err(|e| format!("cannot reach the Claude API: {e}"))?;
        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.body_mut().read_to_string().unwrap_or_default();
            let msg = serde_json::from_str::<Value>(&text)
                .ok()
                .and_then(|v| v["error"]["message"].as_str().map(str::to_string))
                .unwrap_or(text);
            return Err(format!("the Claude API answered {status}: {msg}"));
        }
        let reader =
            std::io::BufReader::new(resp.body_mut().with_config().limit(u64::MAX).reader());
        let mut a = Answered {
            web,
            ..Default::default()
        };
        for line in reader.lines() {
            if link.stopped() {
                break;
            }
            let line = line.map_err(|e| format!("the Claude API: {e}"))?;
            if let Some(data) = line.strip_prefix("data:")
                && let Ok(v) = serde_json::from_str::<Value>(data.trim())
            {
                read_event(&v, &mut a, link);
            }
        }
        Ok(a)
    }
}

impl Brain for Messages {
    fn turn(&mut self, req: TurnRequest, link: &Link) -> Result<(), String> {
        let offered = toolset::offered(&req.tools);
        let mut tools: Vec<Value> = offered
            .iter()
            .map(|t| {
                json!({
                    "name": t.name,
                    "description": t.description,
                    "input_schema": t.schema,
                    "eager_input_streaming": true,
                })
            })
            .collect();
        if req.web {
            tools.extend(web_tools());
        }
        // web steps still open when a request ends go on in the next
        let mut open: Vec<WebStep> = Vec::new();
        // the tools and the system prompt are cached together (their
        // marker), the growing conversation by the automatic breakpoint
        let system = json!([{"type": "text", "text": req.system,
            "cache_control": {"type": "ephemeral"}}]);
        let mut msgs = messages(&req.history);
        let mut pauses = 0;
        loop {
            let mut body = json!({
                "model": self.model,
                "max_tokens": 16000,
                "stream": true,
                "system": system,
                "tools": tools,
                "messages": msgs,
                "cache_control": {"type": "ephemeral"},
            });
            if req.system.is_empty()
                && let Some(o) = body.as_object_mut()
            {
                o.remove("system");
            }
            let mut a = self.ask(&body, std::mem::take(&mut open), link)?;
            link.usage(a.input + a.cache_write + a.cache_read, a.output);
            link.cost(cost(&self.model, &a));
            if let Some(e) = a.error {
                return Err(format!("the Claude API: {e}"));
            }
            if a.stop == "refusal" {
                return Err("Claude declined to answer this.".into());
            }
            if a.stop == "max_tokens" {
                link.say("\n\n(the answer was cut short)");
            }
            if link.stopped() || !matches!(a.stop.as_str(), "tool_use" | "pause_turn") {
                return Ok(());
            }
            open = std::mem::take(&mut a.web);
            let paused = a.stop == "pause_turn";
            let blocks: Vec<Value> = a.blocks.into_values().collect();
            let mut results = Vec::new();
            for b in blocks.iter().filter(|b| b["type"] == "tool_use") {
                let id = b["id"].as_str().unwrap_or_default().to_string();
                let input = b["input"].clone();
                if let Some(bad) = input.get("__invalid") {
                    results.push(json!({"type": "tool_result", "tool_use_id": id, "is_error": true,
                        "content": format!("INVALID_JSON: the input was not complete JSON: {bad}")}));
                    continue;
                }
                let name = b["name"].as_str().unwrap_or_default();
                match toolset::wanted(&req.tools, name, input) {
                    Wanted::Answer(v) => results.push(
                        json!({"type": "tool_result", "tool_use_id": id, "content": v.to_string()}),
                    ),
                    Wanted::Call(tool, input) => {
                        let Some(ans) = link.call(&id, &tool, input) else {
                            return Ok(());
                        };
                        let mut content =
                            vec![json!({"type": "text", "text": ans.content.to_string()})];
                        for png in &ans.images {
                            content.push(json!({"type": "image", "source": {
                                "type": "base64",
                                "media_type": "image/png",
                                "data": base64::engine::general_purpose::STANDARD.encode(png),
                            }}));
                        }
                        results.push(json!({"type": "tool_result", "tool_use_id": id,
                            "is_error": ans.is_error, "content": content}));
                    }
                }
            }
            msgs.push(json!({"role": "assistant", "content": blocks}));
            if paused && results.is_empty() {
                // a long web turn paused: sent back unchanged, it goes on
                pauses += 1;
                if pauses > MAX_PAUSES {
                    return Err("the web search did not come to an end".into());
                }
                continue;
            }
            msgs.push(json!({"role": "user", "content": results}));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: calls and their results land in alternating assistant
    /// and user messages, each call before its result. Breaks if blocks of
    /// one side get split, which the API refuses.
    #[test]
    fn history_alternates() {
        let h = vec![
            Message::User("fit".into()),
            Message::Assistant("Sure.".into()),
            Message::Call {
                id: "a".into(),
                tool: "view.fit".into(),
                input: json!({}),
            },
            Message::Result {
                id: "a".into(),
                content: "{}".into(),
                is_error: false,
            },
            Message::Assistant("Done.".into()),
        ];
        let m = messages(&h);
        let roles: Vec<&str> = m.iter().map(|x| x["role"].as_str().unwrap()).collect();
        assert_eq!(roles, ["user", "assistant", "user", "assistant"]);
        assert_eq!(m[1]["content"][1]["name"], "view__fit");
        assert_eq!(m[2]["content"][0]["type"], "tool_result");
    }

    /// Invariant: a streamed answer is put together block by block: text
    /// goes out at once, a thinking block keeps its signature, a tool's
    /// input is parsed at its end, and the stop reason and tokens are
    /// kept.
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
        for e in [
            json!({"type": "message_start", "message": {"usage": {"input_tokens": 30, "cache_read_input_tokens": 10}}}),
            json!({"type": "content_block_start", "index": 0, "content_block": {"type": "thinking", "thinking": ""}}),
            json!({"type": "content_block_delta", "index": 0, "delta": {"type": "thinking_delta", "thinking": "hm"}}),
            json!({"type": "content_block_delta", "index": 0, "delta": {"type": "signature_delta", "signature": "sig"}}),
            json!({"type": "content_block_stop", "index": 0}),
            json!({"type": "content_block_start", "index": 1, "content_block": {"type": "text", "text": ""}}),
            json!({"type": "content_block_delta", "index": 1, "delta": {"type": "text_delta", "text": "Fitting"}}),
            json!({"type": "content_block_start", "index": 2, "content_block": {"type": "tool_use", "id": "t", "name": "view__fit", "input": {}}}),
            json!({"type": "content_block_delta", "index": 2, "delta": {"type": "input_json_delta", "partial_json": "{\"a\":"}}),
            json!({"type": "content_block_delta", "index": 2, "delta": {"type": "input_json_delta", "partial_json": "1}"}}),
            json!({"type": "content_block_stop", "index": 2}),
            json!({"type": "message_delta", "delta": {"stop_reason": "tool_use"}, "usage": {"output_tokens": 12}}),
        ] {
            read_event(&e, &mut a, &link);
        }
        assert_eq!(a.blocks[&0]["signature"], "sig");
        assert_eq!(a.blocks[&1]["text"], "Fitting");
        assert_eq!(a.blocks[&2]["input"]["a"], 1);
        assert_eq!(
            (a.stop.as_str(), a.input, a.cache_read, a.output),
            ("tool_use", 30, 10, 12)
        );
        // Sonnet: 30 in at $2, 10 read at $0.10, 12 out at $10 per million
        let want = (30.0 * 2.0 + 10.0 * 0.10 + 12.0 * 10.0) / 1e6;
        assert!((cost("claude-sonnet-5-5", &a) - want).abs() < 1e-12);
        assert_eq!(rx.try_recv().unwrap(), crate::Event::Text("Fitting".into()));
    }

    /// Invariant: a web search shows as a step with its pages, the
    /// passage's page follows it as a link, the citation and the encrypted
    /// page go back as they came, the last token counts win and the
    /// search costs a cent. Breaks if a source is lost or the replay
    /// differs, which the API refuses.
    #[test]
    fn a_web_search_is_a_step_with_sources() {
        let (tx, rx) = std::sync::mpsc::channel();
        let (_atx, arx) = std::sync::mpsc::channel();
        let link = Link::new(
            tx,
            arx,
            std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
            std::sync::Arc::new(|| {}),
        );
        let mut a = Answered::default();
        let page = json!({"type": "web_search_result", "url": "https://www.a.org/p", "title": "A", "encrypted_content": "E"});
        let cite = json!({"type": "web_search_result_location", "url": "https://www.a.org/p", "encrypted_index": "I"});
        for e in [
            json!({"type": "message_start", "message": {"usage": {"input_tokens": 10}}}),
            json!({"type": "content_block_start", "index": 0, "content_block": {"type": "server_tool_use", "id": "s1", "name": "web_search"}}),
            json!({"type": "content_block_delta", "index": 0, "delta": {"type": "input_json_delta", "partial_json": "{\"query\":\"q\"}"}}),
            json!({"type": "content_block_stop", "index": 0}),
            json!({"type": "content_block_start", "index": 1, "content_block": {"type": "web_search_tool_result", "tool_use_id": "s1", "content": [page]}}),
            json!({"type": "content_block_stop", "index": 1}),
            json!({"type": "content_block_start", "index": 2, "content_block": {"type": "text", "text": ""}}),
            json!({"type": "content_block_delta", "index": 2, "delta": {"type": "text_delta", "text": "So"}}),
            json!({"type": "content_block_delta", "index": 2, "delta": {"type": "citations_delta", "citation": cite}}),
            json!({"type": "content_block_delta", "index": 2, "delta": {"type": "citations_delta", "citation": cite}}),
            json!({"type": "content_block_stop", "index": 2}),
            json!({"type": "message_delta", "delta": {"stop_reason": "end_turn"}, "usage": {"input_tokens": 5000, "output_tokens": 9, "server_tool_use": {"web_search_requests": 1}}}),
        ] {
            read_event(&e, &mut a, &link);
        }
        let got: Vec<crate::Event> = rx.try_iter().collect();
        let step = WebStep::search("s1", "q");
        let end = WebEnd {
            problem: String::new(),
            sources: vec![web::Source {
                title: "A".into(),
                url: "https://www.a.org/p".into(),
            }],
        };
        assert_eq!(
            got,
            vec![
                crate::Event::Web(step.clone()),
                crate::Event::Web(step.ended(end)),
                crate::Event::Text("So".into()),
                crate::Event::Text(" ([a.org](https://www.a.org/p))".into()),
            ]
        );
        assert_eq!(a.blocks[&1]["content"][0]["encrypted_content"], "E");
        assert_eq!(a.blocks[&2]["citations"][0], cite);
        assert_eq!(a.input, 5000);
        let want = (5000.0 * 2.0 + 9.0 * 10.0) / 1e6 + 0.01;
        assert!((cost("claude-sonnet-5-5", &a) - want).abs() < 1e-12);
        let e = web_end(
            &json!({"type": "web_fetch_tool_result_error", "error_code": "url_not_accessible"}),
        );
        assert_eq!(e.problem, "url not accessible");
        assert!(e.sources.is_empty());
    }
}
