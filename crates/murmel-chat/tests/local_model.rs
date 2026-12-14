//! The Chat Completions brain against a stand-in for a local server
//! (Ollama, LM Studio) on this machine: the model asks for a tool, the
//! conversation runs it, the result goes back and the model answers.

#![allow(clippy::unwrap_used)]

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

use murmel_chat::openai::{ChatCompletions, models};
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

/// A server answering /v1/models and, on /v1/chat/completions, first a
/// tool call then a text; it keeps the request bodies.
fn serve(bodies: Arc<Mutex<Vec<Value>>>) -> u16 {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            let mut r = BufReader::new(s.try_clone().unwrap());
            let mut first = String::new();
            r.read_line(&mut first).unwrap();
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
            }
            let mut body = vec![0; len];
            r.read_exact(&mut body).unwrap();
            let mut s = s;
            if first.contains("/models") {
                let b = json!({"data": [{"id": "qwen3"}, {"id": "llama3.2"}]}).to_string();
                write!(s, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{b}", b.len()).unwrap();
                continue;
            }
            let v: Value = serde_json::from_slice(&body).unwrap();
            let n = {
                let mut b = bodies.lock().unwrap();
                b.push(v);
                b.len()
            };
            let chunks: Vec<Value> = if n == 1 {
                vec![
                    json!({"choices": [{"delta": {"tool_calls": [{"index": 0, "id": "t1", "function": {"name": "view__fit", "arguments": "{}"}}]}}]}),
                    json!({"choices": [{"delta": {}, "finish_reason": "tool_calls"}]}),
                    json!({"choices": [], "usage": {"prompt_tokens": 50, "completion_tokens": 5}}),
                ]
            } else {
                vec![
                    json!({"choices": [{"delta": {"content": "The view "}}]}),
                    json!({"choices": [{"delta": {"content": "is fitted."}, "finish_reason": "stop"}]}),
                    json!({"choices": [], "usage": {"prompt_tokens": 70, "completion_tokens": 6}}),
                ]
            };
            let mut sse = String::new();
            for c in chunks {
                sse.push_str(&format!("data: {c}\n\n"));
            }
            sse.push_str("data: [DONE]\n\n");
            write!(s, "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{sse}", sse.len()).unwrap();
        }
    });
    port
}

/// Invariant: a local model's tool call runs through the conversation
/// (one finished row), its result goes back in a `tool` message, the
/// streamed answer and the tokens of both requests land in the chat, and
/// the server's models are listed. Breaks if the request, the stream
/// reading or the loop after a tool call break.
#[test]
fn a_local_model_calls_a_tool_and_answers() {
    let bodies = Arc::new(Mutex::new(Vec::new()));
    let port = serve(bodies.clone());
    let base = format!("http://127.0.0.1:{port}/v1");
    assert_eq!(models(&base, None).unwrap(), ["llama3.2", "qwen3"]);
    let brain = ChatCompletions {
        base,
        model: "qwen3".into(),
        key: None,
        pictures: false,
    };
    let mut conv = Conversation::default();
    let mut host = Host { ran: Vec::new() };
    conv.send("fit the view", "local", Box::new(brain), &mut host)
        .unwrap();
    assert_eq!(host.ran, ["view.fit"]);
    let chat = conv.chat().unwrap();
    assert!(chat.entries.iter().any(|e| matches!(
        e,
        Entry::Call { tool, state: CallState::Finished, .. } if tool == "view.fit"
    )));
    assert!(chat.entries.iter().any(|e| matches!(
        e,
        Entry::Assistant { text } if text == "The view is fitted."
    )));
    assert_eq!((chat.tokens_in, chat.tokens_out), (120, 11));
    let b = bodies.lock().unwrap();
    assert_eq!(b[0]["model"], "qwen3");
    assert_eq!(b[0]["tools"][0]["function"]["name"], "view__fit");
    let second = b[1]["messages"].as_array().unwrap();
    let tool_msg = second.iter().find(|m| m["role"] == "tool").unwrap();
    assert_eq!(tool_msg["tool_call_id"], "t1");
    assert!(tool_msg["content"].as_str().unwrap().contains("fitted"));
}
