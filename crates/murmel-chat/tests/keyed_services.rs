//! The brains of the services that take an API key, against stand-ins
//! for the Claude API (Messages) and OpenAI's Responses API: the model
//! asks for a tool, the conversation runs it, the result goes back, the
//! model answers, and tokens and dollars land in the chat.

#![allow(clippy::unwrap_used)]

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

use murmel_chat::anthropic::Messages;
use murmel_chat::responses::Responses;
use murmel_chat::{CallState, Conversation, Entry, Outcome, Roots, ToolHost, ToolInfo};
use serde_json::{Value, json};

struct Host {
    ran: Vec<String>,
}

impl ToolHost for Host {
    fn tools(&self) -> Vec<ToolInfo> {
        vec![ToolInfo {
            name: "view.fit".into(),
            description: "Fit the view".into(),
            schema: json!({"type": "object"}),
            ..Default::default()
        }]
    }
    fn roots(&self) -> Roots {
        Roots::default()
    }
    fn call(&mut self, tool: &str, _input: Value) -> Outcome {
        self.ran.push(tool.into());
        Outcome {
            ok: true,
            result: json!({"fitted": true}),
            summary: "done".into(),
            images: Vec::new(),
            step: None,
            seconds: 0.0,
        }
    }
}

/// What the stand-in saw of a request: its header lines and body.
type Seen = Arc<Mutex<Vec<(String, Value)>>>;

/// A server that answers request n with the events of `events(n)` as
/// server-sent events.
fn serve(seen: Seen, events: fn(usize) -> Vec<Value>) -> u16 {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            let mut r = BufReader::new(s.try_clone().unwrap());
            let mut heads = String::new();
            let mut len = 0;
            loop {
                let mut h = String::new();
                r.read_line(&mut h).unwrap();
                if h.trim().is_empty() {
                    break;
                }
                if let Some(v) = h.to_lowercase().strip_prefix("content-length:") {
                    len = v.trim().parse().unwrap();
                }
                heads.push_str(&h.to_lowercase());
            }
            let mut body = vec![0; len];
            r.read_exact(&mut body).unwrap();
            let n = {
                let mut b = seen.lock().unwrap();
                b.push((heads, serde_json::from_slice(&body).unwrap()));
                b.len()
            };
            let mut sse = String::new();
            for e in events(n) {
                sse.push_str(&format!(
                    "event: {}\ndata: {e}\n\n",
                    e["type"].as_str().unwrap()
                ));
            }
            let mut s = s;
            write!(s, "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{sse}", sse.len()).unwrap();
        }
    });
    port
}

fn messages_events(n: usize) -> Vec<Value> {
    let start = |input: u64| json!({"type": "message_start", "message": {"usage": {"input_tokens": input}}});
    if n == 1 {
        vec![
            start(1_000_000),
            json!({"type": "content_block_start", "index": 0, "content_block": {"type": "thinking", "thinking": ""}}),
            json!({"type": "content_block_delta", "index": 0, "delta": {"type": "thinking_delta", "thinking": "fit"}}),
            json!({"type": "content_block_delta", "index": 0, "delta": {"type": "signature_delta", "signature": "S"}}),
            json!({"type": "content_block_stop", "index": 0}),
            json!({"type": "content_block_start", "index": 1, "content_block": {"type": "tool_use", "id": "tu1", "name": "view__fit", "input": {}}}),
            json!({"type": "content_block_delta", "index": 1, "delta": {"type": "input_json_delta", "partial_json": "{}"}}),
            json!({"type": "content_block_stop", "index": 1}),
            json!({"type": "message_delta", "delta": {"stop_reason": "tool_use"}, "usage": {"output_tokens": 0}}),
            json!({"type": "message_stop"}),
        ]
    } else {
        vec![
            start(100),
            json!({"type": "content_block_start", "index": 0, "content_block": {"type": "text", "text": ""}}),
            json!({"type": "content_block_delta", "index": 0, "delta": {"type": "text_delta", "text": "Fitted."}}),
            json!({"type": "content_block_stop", "index": 0}),
            json!({"type": "message_delta", "delta": {"stop_reason": "end_turn"}, "usage": {"output_tokens": 5}}),
            json!({"type": "message_stop"}),
        ]
    }
}

/// Invariant: the Claude API brain sends the key and version headers,
/// runs the tool the model asks for, sends the thinking block back
/// unchanged with the result, and the chat gets the answer, the tokens
/// and the dollars (Sonnet: a million tokens in at $2). Breaks if the
/// loop after a tool call, the thinking replay or the cost go wrong.
#[test]
fn the_claude_api_calls_a_tool_and_answers() {
    let seen: Seen = Arc::new(Mutex::new(Vec::new()));
    let port = serve(seen.clone(), messages_events);
    let brain = Messages {
        key: "sk-ant-test".into(),
        model: "claude-sonnet-5-5".into(),
        url: format!("http://127.0.0.1:{port}/v1/messages"),
    };
    let mut conv = Conversation::default();
    let mut host = Host { ran: Vec::new() };
    conv.send("fit the view", "anthropic", Box::new(brain), &mut host)
        .unwrap();
    assert_eq!(host.ran, ["view.fit"]);
    let chat = conv.chat().unwrap();
    assert!(chat.entries.iter().any(|e| matches!(
        e,
        Entry::Call { tool, state: CallState::Finished, .. } if tool == "view.fit"
    )));
    assert!(
        chat.entries
            .iter()
            .any(|e| matches!(e, Entry::Assistant { text } if text == "Fitted."))
    );
    assert_eq!((chat.tokens_in, chat.tokens_out), (1_000_100, 5));
    let want = 2.0 + (100.0 * 2.0 + 5.0 * 10.0) / 1e6;
    assert!((chat.cost_usd - want).abs() < 1e-9, "{}", chat.cost_usd);
    let s = seen.lock().unwrap();
    assert!(s[0].0.contains("x-api-key: sk-ant-test"));
    assert!(s[0].0.contains("anthropic-version: "));
    assert_eq!(s[0].1["tools"][0]["name"], "view__fit");
    assert_eq!(s[0].1["tools"][0]["eager_input_streaming"], true);
    let tools = s[0].1["tools"].as_array().unwrap();
    assert!(tools.iter().any(|t| t["type"] == "web_search_20250305"));
    // the page reader takes no address from a tool's result
    let fetch = tools.iter().find(|t| t["name"] == "web_fetch").unwrap();
    assert_eq!(fetch["url_sources"]["client_tool_results"]["type"], "none");
    let second = s[1].1["messages"].as_array().unwrap();
    assert_eq!(second[1]["content"][0]["signature"], "S");
    assert_eq!(second[2]["content"][0]["tool_use_id"], "tu1");
}

fn responses_events(n: usize) -> Vec<Value> {
    let done = |id: &str, input: u64, output: u64| {
        json!({"type": "response.completed", "response": {"id": id, "status": "completed",
            "usage": {"input_tokens": input, "input_tokens_details": {"cached_tokens": 0}, "output_tokens": output}}})
    };
    if n == 1 {
        vec![
            json!({"type": "response.created", "response": {"id": "resp_1"}}),
            json!({"type": "response.output_item.done", "item": {"type": "function_call", "call_id": "fc1", "name": "view__fit", "arguments": "{}"}}),
            done("resp_1", 40, 3),
        ]
    } else {
        vec![
            json!({"type": "response.created", "response": {"id": "resp_2"}}),
            json!({"type": "response.output_text.delta", "delta": "Fitted."}),
            done("resp_2", 60, 4),
        ]
    }
}

/// Invariant: the OpenAI brain sends the key as a bearer token, runs the
/// tool the model asks for, continues the response with the tool's
/// output under the same call id, and the chat gets the answer and the
/// tokens. Breaks if the continuation or the stream reading break.
#[test]
fn the_openai_api_calls_a_tool_and_answers() {
    let seen: Seen = Arc::new(Mutex::new(Vec::new()));
    let port = serve(seen.clone(), responses_events);
    let brain = Responses {
        key: "sk-test".into(),
        model: "gpt-6.2-sol".into(),
        url: format!("http://127.0.0.1:{port}/v1/responses"),
        pictures: true,
    };
    let mut conv = Conversation::default();
    let mut host = Host { ran: Vec::new() };
    conv.send("fit the view", "openai", Box::new(brain), &mut host)
        .unwrap();
    assert_eq!(host.ran, ["view.fit"]);
    let chat = conv.chat().unwrap();
    assert!(
        chat.entries
            .iter()
            .any(|e| matches!(e, Entry::Assistant { text } if text == "Fitted."))
    );
    assert_eq!((chat.tokens_in, chat.tokens_out), (100, 7));
    assert!(chat.cost_usd > 0.0);
    let s = seen.lock().unwrap();
    assert!(s[0].0.contains("authorization: bearer sk-test"));
    assert_eq!(s[0].1["tools"][0]["name"], "view__fit");
    assert_eq!(s[1].1["previous_response_id"], "resp_1");
    for r in s.iter() {
        assert_eq!(r.1["tools"][1]["type"], "web_search");
        assert_eq!(r.1["include"][0], "web_search_call.action.sources");
    }
    assert_eq!(s[1].1["input"][0]["type"], "function_call_output");
    assert_eq!(s[1].1["input"][0]["call_id"], "fc1");
}

fn paused_events(n: usize) -> Vec<Value> {
    let start = json!({"type": "message_start", "message": {"usage": {"input_tokens": 10}}});
    let end = |why: &str| json!({"type": "message_delta", "delta": {"stop_reason": why}, "usage": {"output_tokens": 1}});
    if n == 1 {
        vec![
            start,
            json!({"type": "content_block_start", "index": 0, "content_block": {"type": "server_tool_use", "id": "s1", "name": "web_search", "input": {}}}),
            json!({"type": "content_block_delta", "index": 0, "delta": {"type": "input_json_delta", "partial_json": "{\"query\":\"q\"}"}}),
            json!({"type": "content_block_stop", "index": 0}),
            end("pause_turn"),
        ]
    } else {
        vec![
            start,
            json!({"type": "content_block_start", "index": 0, "content_block": {"type": "web_search_tool_result", "tool_use_id": "s1", "content": [{"type": "web_search_result", "url": "https://a.org", "title": "A"}]}}),
            json!({"type": "content_block_stop", "index": 0}),
            json!({"type": "content_block_start", "index": 1, "content_block": {"type": "text", "text": ""}}),
            json!({"type": "content_block_delta", "index": 1, "delta": {"type": "text_delta", "text": "Found."}}),
            json!({"type": "content_block_stop", "index": 1}),
            end("end_turn"),
        ]
    }
}

/// Invariant: a web search the Claude API pauses goes on: the paused
/// answer is sent back unchanged and the search's step ends with the
/// pages of the next request. Breaks when a long search ends the turn
/// without an answer. With the switch off no web tool is offered.
#[test]
fn a_paused_web_search_goes_on() {
    for web in [true, false] {
        let seen: Seen = Arc::new(Mutex::new(Vec::new()));
        let port = serve(seen.clone(), paused_events);
        let brain = Messages {
            key: "sk-ant-test".into(),
            model: "claude-sonnet-5-5".into(),
            url: format!("http://127.0.0.1:{port}/v1/messages"),
        };
        let mut conv = Conversation::default();
        conv.web = web;
        let mut host = Host { ran: Vec::new() };
        conv.send("search", "anthropic", Box::new(brain), &mut host)
            .unwrap();
        let s = seen.lock().unwrap();
        assert_eq!(s.len(), 2);
        assert_eq!(
            s[0].1["tools"].as_array().unwrap().len(),
            if web { 3 } else { 1 }
        );
        assert_eq!(s[1].1["messages"][1]["content"][0]["input"]["query"], "q");
        let chat = conv.chat().unwrap();
        let steps = chat.entries.iter().filter(|e| {
            matches!(e, Entry::Call { tool, state: CallState::Finished, result, .. }
                if tool == "web.search" && result["pages"][0]["title"] == "A")
        });
        assert_eq!(steps.count(), 1);
        assert!(matches!(chat.entries.last(), Some(Entry::Assistant { text }) if text == "Found."));
    }
}
