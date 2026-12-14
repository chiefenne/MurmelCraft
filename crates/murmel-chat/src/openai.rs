//! The built-in loop over the OpenAI Chat Completions API, which Ollama,
//! LM Studio, llama.cpp's server, vLLM and many others also speak (the
//! maintainer's card of 2026-12-09: any local compatible server, Ollama
//! and LM Studio found by themselves). The brain sends the conversation
//! and the tools, streams the answer (server-sent events), and runs each
//! tool call the model asks for through the conversation, until the
//! model answers without one.
//!
//! The request and stream shapes follow OpenAI's API reference, "Chat
//! Completions" (create, streaming, tool calls), which these servers
//! copy.

use std::collections::BTreeMap;
use std::io::BufRead;
use std::time::Duration;

use base64::Engine as _;
use serde_json::{Value, json};

use crate::brain::{Brain, Link, Message, TurnRequest};
use crate::toolset::{self, Wanted};

/// A local server the window looks for.
pub const KNOWN: &[(&str, &str)] = &[
    ("Ollama", "http://127.0.0.1:11434/v1"),
    ("LM Studio", "http://127.0.0.1:1234/v1"),
];

/// An HTTP agent: the system's certificates, a proxy from the
/// environment, a generous read timeout (a local model can think long),
/// and error statuses returned so their message can be shown.
pub fn agent(connect: Duration) -> ureq::Agent {
    let tls = ureq::tls::TlsConfig::builder()
        .root_certs(ureq::tls::RootCerts::PlatformVerifier)
        .build();
    ureq::Agent::config_builder()
        .tls_config(tls)
        .proxy(ureq::Proxy::try_from_env())
        .timeout_connect(Some(connect))
        .timeout_recv_body(Some(Duration::from_secs(600)))
        .http_status_as_error(false)
        .build()
        .into()
}

/// A server found: its name, base URL and models.
#[derive(Clone, Debug, PartialEq)]
pub struct Server {
    pub name: String,
    pub base: String,
    pub models: Vec<String>,
}

/// The models a server at `base` offers (`GET {base}/models`).
pub fn models(base: &str, key: Option<&str>) -> Result<Vec<String>, String> {
    let url = format!("{}/models", base.trim_end_matches('/'));
    let mut req = agent(Duration::from_millis(400)).get(&url);
    if let Some(k) = key {
        req = req.header("Authorization", &format!("Bearer {k}"));
    }
    let mut resp = req.call().map_err(|e| format!("{url}: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("{url}: {}", resp.status()));
    }
    let v: Value = resp
        .body_mut()
        .read_json()
        .map_err(|e| format!("{url}: {e}"))?;
    let mut out: Vec<String> = v["data"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|m| m["id"].as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    out.sort();
    Ok(out)
}

/// The local servers that answer, with their models; `extra` is a
/// server you named (settings).
pub fn local_servers(extra: Option<&str>) -> Vec<Server> {
    let mut list: Vec<(String, String)> = KNOWN
        .iter()
        .map(|(n, b)| ((*n).to_string(), (*b).to_string()))
        .collect();
    if let Some(e) = extra.filter(|e| !e.is_empty() && !KNOWN.iter().any(|(_, b)| b == e)) {
        list.insert(0, ("Your server".into(), e.to_string()));
    }
    list.into_iter()
        .filter_map(|(name, base)| {
            models(&base, None)
                .ok()
                .map(|models| Server { name, base, models })
        })
        .collect()
}

/// The Chat Completions brain.
pub struct ChatCompletions {
    /// The API's base URL, up to `/v1`.
    pub base: String,
    pub model: String,
    pub key: Option<String>,
    /// Send pictures the tools make (vision models only).
    pub pictures: bool,
}

/// The conversation in Chat Completions' messages: tool calls of one
/// answer in one assistant message, each result a `tool` message.
pub fn messages(system: &str, history: &[Message]) -> Vec<Value> {
    let mut out = Vec::new();
    if !system.is_empty() {
        out.push(json!({"role": "system", "content": system}));
    }
    for m in history {
        match m {
            Message::User(t) => out.push(json!({"role": "user", "content": t})),
            Message::Assistant(t) => out.push(json!({"role": "assistant", "content": t})),
            Message::Call { id, tool, input } => {
                let call = json!({
                    "id": id,
                    "type": "function",
                    "function": {"name": crate::relay::wire_name(tool), "arguments": input.to_string()},
                });
                match out.last_mut() {
                    Some(last) if last["role"] == "assistant" => {
                        if let Some(a) = last["tool_calls"].as_array_mut() {
                            a.push(call);
                        } else {
                            last["tool_calls"] = json!([call]);
                        }
                    }
                    _ => out
                        .push(json!({"role": "assistant", "content": null, "tool_calls": [call]})),
                }
            }
            Message::Result {
                id,
                content,
                is_error,
            } => {
                let c = if *is_error {
                    format!("failed: {content}")
                } else {
                    content.clone()
                };
                out.push(json!({"role": "tool", "tool_call_id": id, "content": c}));
            }
        }
    }
    out
}

/// A tool call being streamed in pieces.
#[derive(Default, Debug)]
struct Partial {
    id: String,
    name: String,
    args: String,
}

/// What one streamed answer said.
#[derive(Default, Debug)]
struct Answered {
    text: String,
    calls: Vec<Partial>,
    input: u64,
    output: u64,
}

impl ChatCompletions {
    fn request(&self, msgs: &[Value], tools: &[toolset::Offered]) -> Value {
        json!({
            "model": self.model,
            "messages": msgs,
            "stream": true,
            "stream_options": {"include_usage": true},
            "tools": tools.iter().map(|t| json!({
                "type": "function",
                "function": {"name": t.name, "description": t.description, "parameters": t.schema},
            })).collect::<Vec<_>>(),
        })
    }

    /// Send one request and stream its answer.
    fn ask(&self, body: &Value, link: &Link) -> Result<Answered, String> {
        let url = format!("{}/chat/completions", self.base.trim_end_matches('/'));
        let mut req = agent(Duration::from_secs(10)).post(&url);
        if let Some(k) = &self.key {
            req = req.header("Authorization", &format!("Bearer {k}"));
        }
        let mut resp = req
            .send_json(body)
            .map_err(|e| format!("cannot reach {url}: {e}"))?;
        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.body_mut().read_to_string().unwrap_or_default();
            let msg = serde_json::from_str::<Value>(&text)
                .ok()
                .and_then(|v| {
                    v["error"]["message"]
                        .as_str()
                        .or(v["error"].as_str())
                        .map(str::to_string)
                })
                .unwrap_or(text);
            return Err(format!("{url} answered {status}: {msg}"));
        }
        let reader =
            std::io::BufReader::new(resp.body_mut().with_config().limit(u64::MAX).reader());
        let mut a = Answered::default();
        let mut calls: BTreeMap<u64, Partial> = BTreeMap::new();
        for line in reader.lines() {
            if link.stopped() {
                break;
            }
            let line = line.map_err(|e| format!("{url}: {e}"))?;
            let Some(data) = line.strip_prefix("data:").map(str::trim) else {
                continue;
            };
            if data == "[DONE]" {
                break;
            }
            let Ok(v) = serde_json::from_str::<Value>(data) else {
                continue;
            };
            read_chunk(&v, &mut a, &mut calls, link);
        }
        a.calls = calls.into_values().collect();
        Ok(a)
    }
}

/// Take one streamed chunk: text goes out at once, tool calls are put
/// together, the usage is kept.
fn read_chunk(v: &Value, a: &mut Answered, calls: &mut BTreeMap<u64, Partial>, link: &Link) {
    if let Some(u) = v.get("usage").filter(|u| u.is_object()) {
        a.input = u["prompt_tokens"].as_u64().unwrap_or(0);
        a.output = u["completion_tokens"].as_u64().unwrap_or(0);
    }
    let d = &v["choices"][0]["delta"];
    if let Some(t) = d["content"].as_str() {
        a.text.push_str(t);
        link.say(t);
    }
    if let Some(list) = d["tool_calls"].as_array() {
        for (n, c) in list.iter().enumerate() {
            let i = c["index"].as_u64().unwrap_or(n as u64);
            let p = calls.entry(i).or_default();
            if let Some(id) = c["id"].as_str() {
                p.id = id.into();
            }
            if let Some(name) = c["function"]["name"].as_str() {
                p.name.push_str(name);
            }
            match &c["function"]["arguments"] {
                Value::String(s) => p.args.push_str(s),
                // some servers send the arguments as an object
                Value::Object(_) => p.args = c["function"]["arguments"].to_string(),
                _ => {}
            }
        }
    }
}

impl Brain for ChatCompletions {
    fn turn(&mut self, req: TurnRequest, link: &Link) -> Result<(), String> {
        let offered = toolset::offered(&req.tools);
        let mut msgs = messages(&req.system, &req.history);
        let mut n = 0u64;
        loop {
            let body = self.request(&msgs, &offered);
            let a = self.ask(&body, link)?;
            link.usage(a.input, a.output);
            if link.stopped() || a.calls.is_empty() {
                return Ok(());
            }
            let calls: Vec<Value> = a
                .calls
                .iter()
                .map(|c| {
                    json!({"id": c.id, "type": "function", "function": {"name": c.name, "arguments": c.args}})
                })
                .collect();
            msgs.push(json!({
                "role": "assistant",
                "content": if a.text.is_empty() { Value::Null } else { json!(a.text) },
                "tool_calls": calls,
            }));
            let mut pictures = Vec::new();
            for c in a.calls {
                n += 1;
                let id = if c.id.is_empty() {
                    format!("lc{n}")
                } else {
                    c.id.clone()
                };
                let args: Value = if c.args.trim().is_empty() {
                    json!({})
                } else {
                    serde_json::from_str(&c.args).unwrap_or_else(|_| json!({}))
                };
                let content = match toolset::wanted(&req.tools, &c.name, args) {
                    Wanted::Answer(v) => v.to_string(),
                    Wanted::Call(tool, input) => match link.call(&id, &tool, input) {
                        Some(ans) => {
                            pictures.extend(ans.images);
                            let s = ans.content.to_string();
                            if ans.is_error {
                                format!("failed: {s}")
                            } else {
                                s
                            }
                        }
                        None => return Ok(()),
                    },
                };
                msgs.push(json!({"role": "tool", "tool_call_id": id, "content": content}));
            }
            if self.pictures && !pictures.is_empty() {
                let mut parts =
                    vec![json!({"type": "text", "text": "The pictures the tools made:"})];
                for p in pictures {
                    let b64 = base64::engine::general_purpose::STANDARD.encode(p);
                    parts.push(json!({"type": "image_url", "image_url": {"url": format!("data:image/png;base64,{b64}")}}));
                }
                msgs.push(json!({"role": "user", "content": parts}));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: the conversation goes to Chat Completions with the
    /// calls of one answer in one assistant message (wire names) and each
    /// result as a tool message after it. Breaks if calls and results
    /// come apart, which servers refuse.
    #[test]
    fn history_becomes_messages() {
        let h = vec![
            Message::User("fit".into()),
            Message::Call {
                id: "a".into(),
                tool: "view.fit".into(),
                input: json!({}),
            },
            Message::Call {
                id: "b".into(),
                tool: "view.standard".into(),
                input: json!({"view": "top"}),
            },
            Message::Result {
                id: "a".into(),
                content: "{}".into(),
                is_error: false,
            },
            Message::Result {
                id: "b".into(),
                content: "bad".into(),
                is_error: true,
            },
            Message::Assistant("done".into()),
        ];
        let m = messages("sys", &h);
        assert_eq!(m.len(), 6);
        assert_eq!(m[0]["role"], "system");
        assert_eq!(m[2]["tool_calls"].as_array().unwrap().len(), 2);
        assert_eq!(m[2]["tool_calls"][1]["function"]["name"], "view__standard");
        assert_eq!(m[4]["content"], "failed: bad");
    }

    /// Invariant: streamed pieces of a tool call are put together by
    /// their index, text goes out as it comes, and the usage is kept.
    #[test]
    fn chunks_are_put_together() {
        let (tx, rx) = std::sync::mpsc::channel();
        let (_atx, arx) = std::sync::mpsc::channel();
        let link = Link::new(
            tx,
            arx,
            std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
            std::sync::Arc::new(|| {}),
        );
        let mut a = Answered::default();
        let mut calls = BTreeMap::new();
        for c in [
            json!({"choices": [{"delta": {"content": "Fit"}}]}),
            json!({"choices": [{"delta": {"tool_calls": [{"index": 0, "id": "c1", "function": {"name": "view__", "arguments": "{\"a\""}}]}}]}),
            json!({"choices": [{"delta": {"tool_calls": [{"index": 0, "function": {"name": "fit", "arguments": ":1}"}}]}}]}),
            json!({"choices": [], "usage": {"prompt_tokens": 9, "completion_tokens": 3}}),
        ] {
            read_chunk(&c, &mut a, &mut calls, &link);
        }
        let p = &calls[&0];
        assert_eq!(
            (p.id.as_str(), p.name.as_str(), p.args.as_str()),
            ("c1", "view__fit", "{\"a\":1}")
        );
        assert_eq!((a.input, a.output), (9, 3));
        assert_eq!(rx.try_recv().unwrap(), crate::Event::Text("Fit".into()));
    }
}
