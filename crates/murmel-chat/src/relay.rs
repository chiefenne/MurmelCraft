//! The relay between an agent app and the chat: a tiny MCP server on
//! stdio that the agent app (Claude Code) starts as its only server, and
//! that hands every `tools/list` and `tools/call` to the brain over a
//! private connection on this computer (127.0.0.1, a random port and a
//! one-time token). So the agent's calls come back to the conversation,
//! which judges, asks and runs them like any other brain's, and draws
//! them as rows.
//!
//! The relay is the same program with `--chat-relay PORT TOKEN`
//! (`murmelcraft`, `murmel`, the standalone chat window), so nothing else
//! needs installing.
//!
//! MCP over stdio: one JSON-RPC 2.0 message per line
//! (modelcontextprotocol.io, "Transports", 2025-06-18).

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::Sender;
use std::time::Duration;

use base64::Engine as _;
use serde_json::{Value, json};

use crate::brain::{ToolAnswer, ToolSpec};

/// The argument that starts the relay.
pub const ARG: &str = "--chat-relay";

/// Tool names as model services allow them (letters, digits, `_` and
/// `-`): `view.fit` is `view__fit`. Our ids have no `__`, so the way
/// back is sure.
pub fn wire_name(tool: &str) -> String {
    tool.replace('.', "__")
}

/// The tool id of a wire name.
pub fn tool_name(wire: &str) -> String {
    wire.replace("__", ".")
}

/// A request of the relay to the brain.
#[derive(Debug)]
pub enum Request {
    /// The tools, as MCP lists them.
    List(Sender<Value>),
    /// Call a tool (its wire name) with these arguments.
    Call {
        name: String,
        arguments: Value,
        reply: Sender<Value>,
    },
}

/// The brain's end: a listener on a random local port whose requests go
/// to `to`. The token keeps other programs out.
pub struct Listener {
    pub port: u16,
    pub token: String,
}

impl Listener {
    /// Listen; each request arrives on `to` with a channel for its answer.
    pub fn start(token: String, to: Sender<Request>) -> std::io::Result<Self> {
        let l = TcpListener::bind(("127.0.0.1", 0))?;
        let port = l.local_addr()?.port();
        let want = token.clone();
        std::thread::Builder::new()
            .name("murmel-chat-relay".into())
            .spawn(move || {
                for stream in l.incoming().flatten() {
                    let to = to.clone();
                    let want = want.clone();
                    let _ = std::thread::Builder::new()
                        .name("murmel-chat-relay-conn".into())
                        .spawn(move || serve_conn(stream, &want, &to));
                }
            })?;
        Ok(Self { port, token })
    }
}

/// One connection of a relay: the token, then a request and its answer
/// per line.
fn serve_conn(stream: TcpStream, want: &str, to: &Sender<Request>) {
    let Ok(mut out) = stream.try_clone() else {
        return;
    };
    let mut lines = BufReader::new(stream).lines();
    match lines.next() {
        Some(Ok(t)) if t.trim() == want => {}
        _ => return,
    }
    for line in lines {
        let Ok(line) = line else { return };
        let Ok(req) = serde_json::from_str::<Value>(&line) else {
            return;
        };
        let (tx, rx) = std::sync::mpsc::channel();
        let r = match req["op"].as_str() {
            Some("list") => Request::List(tx),
            Some("call") => Request::Call {
                name: req["name"].as_str().unwrap_or_default().to_string(),
                arguments: req["arguments"].clone(),
                reply: tx,
            },
            _ => return,
        };
        if to.send(r).is_err() {
            return;
        }
        // the brain answers when the call has run, which may take long
        // (a question to you)
        let answer = rx.recv().unwrap_or_else(
            |_| json!({"content": [{"type": "text", "text": "the chat ended"}], "isError": true}),
        );
        if writeln!(out, "{answer}").is_err() {
            return;
        }
    }
}

/// The MCP tool list of `tools`.
pub fn list_result(tools: &[ToolSpec]) -> Value {
    json!({
        "tools": tools.iter().map(|t| json!({
            "name": wire_name(&t.name),
            "description": t.description,
            "inputSchema": if t.schema.is_object() { t.schema.clone() } else { json!({"type": "object"}) },
        })).collect::<Vec<_>>()
    })
}

/// The MCP result of a tool's answer: its JSON as text, and its pictures.
pub fn call_result(a: &ToolAnswer) -> Value {
    let mut content = vec![json!({"type": "text", "text": a.content.to_string()})];
    for png in &a.images {
        content.push(json!({
            "type": "image",
            "mimeType": "image/png",
            "data": base64::engine::general_purpose::STANDARD.encode(png),
        }));
    }
    json!({"content": content, "isError": a.is_error})
}

/// A call refused before it ran, as an MCP result.
pub fn refused(why: &str) -> Value {
    json!({"content": [{"type": "text", "text": why}], "isError": true})
}

/// Run the relay: MCP on stdin and stdout, the brain at `port`. Returns
/// when the agent app closes stdin or the brain goes away.
pub fn serve_stdio(port: u16, token: &str) -> Result<(), String> {
    let conn = TcpStream::connect(("127.0.0.1", port))
        .map_err(|e| format!("cannot reach the chat at port {port}: {e}"))?;
    let _ = conn.set_read_timeout(None::<Duration>);
    let mut to_brain = conn.try_clone().map_err(|e| e.to_string())?;
    let mut from_brain = BufReader::new(conn);
    writeln!(to_brain, "{token}").map_err(|e| e.to_string())?;
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    let mut ask = |op: Value| -> Result<Value, String> {
        writeln!(to_brain, "{op}").map_err(|e| e.to_string())?;
        let mut line = String::new();
        from_brain.read_line(&mut line).map_err(|e| e.to_string())?;
        if line.is_empty() {
            return Err("the chat ended".into());
        }
        serde_json::from_str(&line).map_err(|e| e.to_string())
    };
    for line in stdin.lock().lines() {
        let line = line.map_err(|e| e.to_string())?;
        let Ok(msg) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let Some(id) = msg.get("id").cloned() else {
            continue; // a notification
        };
        let result = match msg["method"].as_str().unwrap_or_default() {
            "initialize" => Ok(json!({
                "protocolVersion": msg["params"]["protocolVersion"].as_str().unwrap_or("2025-06-18"),
                "capabilities": {"tools": {}},
                "serverInfo": {"name": "murmelcraft-chat", "version": env!("CARGO_PKG_VERSION")},
            })),
            "ping" => Ok(json!({})),
            "tools/list" => ask(json!({"op": "list"})),
            "tools/call" => ask(json!({
                "op": "call",
                "name": msg["params"]["name"],
                "arguments": msg["params"].get("arguments").cloned().unwrap_or(json!({})),
            })),
            m => {
                let err = json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": format!("no method {m}")}});
                writeln!(stdout, "{err}").map_err(|e| e.to_string())?;
                stdout.flush().map_err(|e| e.to_string())?;
                continue;
            }
        };
        let reply = match result {
            Ok(r) => json!({"jsonrpc": "2.0", "id": id, "result": r}),
            Err(m) => {
                let r =
                    json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": m}});
                writeln!(stdout, "{r}").map_err(|e| e.to_string())?;
                stdout.flush().map_err(|e| e.to_string())?;
                return Err(m);
            }
        };
        writeln!(stdout, "{reply}").map_err(|e| e.to_string())?;
        stdout.flush().map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// If the program was started as a relay (`ARG PORT TOKEN`), run it and
/// return its exit code; else `None`. Call first thing in `main`.
pub fn run_if_asked() -> Option<i32> {
    let args: Vec<String> = std::env::args().collect();
    let at = args.iter().position(|a| a == ARG)?;
    let port = args.get(at + 1).and_then(|p| p.parse().ok());
    let token = args.get(at + 2);
    Some(match (port, token) {
        (Some(port), Some(token)) => match serve_stdio(port, token) {
            Ok(()) => 0,
            Err(m) => {
                eprintln!("chat relay: {m}");
                1
            }
        },
        _ => {
            eprintln!("usage: {ARG} PORT TOKEN");
            2
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: every tool id goes to a wire name model services take
    /// and back unchanged. Breaks if an id gets `__` or another sign.
    #[test]
    fn names_go_and_come_back() {
        for id in [
            "view.fit",
            "view.set_camera",
            "settings.set_chat",
            "kofl.mesh.build",
        ] {
            let w = wire_name(id);
            assert!(
                w.chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
            );
            assert_eq!(tool_name(&w), id);
        }
    }

    /// Invariant: a connection without the token gets nothing, and a
    /// request with it reaches the brain and its answer comes back.
    #[test]
    fn the_listener_wants_its_token() {
        let (tx, rx) = std::sync::mpsc::channel();
        let l = Listener::start("secret".into(), tx).unwrap();
        let mut bad = TcpStream::connect(("127.0.0.1", l.port)).unwrap();
        writeln!(bad, "guess").unwrap();
        // The listener may have hung up on the wrong token already, which
        // fails this write; either way the request must not arrive.
        let _ = writeln!(bad, "{}", json!({"op": "list"}));
        let mut good = TcpStream::connect(("127.0.0.1", l.port)).unwrap();
        writeln!(good, "secret").unwrap();
        writeln!(
            good,
            "{}",
            json!({"op": "call", "name": "view__fit", "arguments": {}})
        )
        .unwrap();
        match rx.recv_timeout(Duration::from_secs(5)).unwrap() {
            Request::Call { name, reply, .. } => {
                assert_eq!(name, "view__fit");
                reply
                    .send(json!({"content": [], "isError": false}))
                    .unwrap();
            }
            other => panic!("{other:?}"),
        }
        let mut line = String::new();
        BufReader::new(good).read_line(&mut line).unwrap();
        assert!(line.contains("isError"));
        // the bad connection's request never arrived
        assert!(rx.recv_timeout(Duration::from_millis(200)).is_err());
    }
}
