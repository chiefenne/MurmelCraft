//! OpenAI Codex as the chat's assistant (the maintainer's cards of
//! 2026-12-09: agent apps, Codex last of the four): it runs on this
//! computer with your own ChatGPT sign-in, so no key is stored here.
//!
//! The brain keeps one `codex app-server` running per chat and speaks
//! its JSON-RPC over stdin and stdout (developers.openai.com/codex,
//! "Codex App Server"): `initialize`, then `thread/start` (or
//! `thread/resume` with the thread kept in the chat), then a
//! `turn/start` per line; the answer streams as `item/agentMessage/delta`
//! and ends with `turn/completed`. Codex starts with `-c` overrides so
//! that only our tools reach anything:
//!
//! - its shell, image viewer and apps are off, and its web search is on
//!   only with the web switch ([`crate::web`]);
//! - its only MCP server is our relay: the servers of your own
//!   `~/.codex/config.toml` are switched off for this run, and every
//!   call comes back to the conversation, which judges, asks and runs it;
//! - its own sandbox is read-only and it never asks itself; a request
//!   for approval of a command or a file change that still came is
//!   declined;
//! - it starts in a folder of its own.

use std::io::Write;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

use serde_json::{Value, json};

use crate::brain::{Brain, Link, ToolSpec, TurnRequest};
use crate::claude_code::{In, Proc, Started, find_program, last_user, launch};
use crate::relay::{self, Request};
use crate::web::{WebEnd, WebStep};

/// The MCP server's name in Codex.
pub const SERVER: &str = "murmel";

/// Where `codex` is: `MURMEL_CODEX`, the PATH, then where its installers
/// put it.
pub fn find() -> Option<PathBuf> {
    find_program(
        "MURMEL_CODEX",
        "codex",
        &[".local/bin", ".npm-global/bin", ".codex/bin", "bin"],
    )
}

/// Why Codex cannot be used here, if so.
pub fn problem() -> Option<String> {
    find().is_none().then(|| {
        "Codex is not installed (looked for codex in the PATH, ~/.local/bin, \
         /opt/homebrew/bin and /usr/local/bin); install it (npm install -g @openai/codex \
         or brew install codex), run codex once in a terminal to sign in with ChatGPT, or set \
         MURMEL_CODEX to its path"
            .to_string()
    })
}

/// A TOML value as `-c` takes it.
fn toml_str(s: &str) -> String {
    toml::Value::String(s.into()).to_string()
}

/// A key of a TOML path: bare when it can be, else quoted.
fn toml_key(k: &str) -> String {
    if !k.is_empty()
        && k.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        k.to_string()
    } else {
        toml_str(k)
    }
}

/// The MCP servers of your own Codex configuration (`$CODEX_HOME` or
/// `~/.codex`), switched off while Codex works for the chat.
pub fn own_servers() -> Vec<String> {
    let home = std::env::var_os("CODEX_HOME")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME")
                .or_else(|| std::env::var_os("USERPROFILE"))
                .map(|h| PathBuf::from(h).join(".codex"))
        });
    let Some(text) = home.and_then(|h| std::fs::read_to_string(h.join("config.toml")).ok()) else {
        return Vec::new();
    };
    let Ok(v) = text.parse::<toml::Table>() else {
        return Vec::new();
    };
    v.get("mcp_servers")
        .and_then(|m| m.as_table())
        .map(|m| m.keys().filter(|k| *k != SERVER).cloned().collect())
        .unwrap_or_default()
}

/// The Codex brain of one chat.
pub struct Codex {
    exe: PathBuf,
    /// How Codex starts the relay: this program and its arguments
    /// before the port and the token.
    relay: (PathBuf, Vec<String>),
    /// The thread to go on with (from the chat, then from Codex).
    pub session: String,
    /// The model, if one is chosen; none: Codex's own default.
    pub model: Option<String>,
    /// Whether it runs with its web search (from the turn's request).
    pub web: bool,
    /// What it was started with; a change starts it anew.
    started: Started,
    /// Servers of your own configuration to switch off.
    pub own_servers: Vec<String>,
    cwd: PathBuf,
    proc: Option<Proc>,
    /// In a mutex only so the brain is `Sync` (only `turn` reads).
    inbox: Option<std::sync::Mutex<Receiver<In>>>,
    tools: Vec<ToolSpec>,
    /// The id of the next request.
    next_id: u64,
    /// Numbers the calls, unique in the window's run.
    next_call: u64,
    /// Lines read while waiting for an answer, handled after it.
    later: Vec<String>,
}

impl Codex {
    pub fn new(exe: PathBuf, session: String) -> Self {
        let me = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("murmelcraft"));
        Self {
            exe,
            relay: (me, vec![relay::ARG.into()]),
            session,
            model: None,
            web: false,
            started: Started::default(),
            own_servers: own_servers(),
            cwd: std::env::temp_dir().join("murmel-chat-codex"),
            proc: None,
            inbox: None,
            tools: Vec::new(),
            next_id: 1,
            next_call: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs() % 100_000)
                * 1000,
            later: Vec::new(),
        }
    }

    /// Serve the relay with another program (tests).
    pub fn with_relay(mut self, program: PathBuf, args: Vec<String>) -> Self {
        self.relay = (program, args);
        self
    }

    /// The arguments of `codex` for the relay at `port` with `token`.
    pub fn args(&self, port: u16, token: &str, system: &str) -> Vec<String> {
        let mut relay_args: Vec<toml::Value> = self
            .relay
            .1
            .iter()
            .map(|a| toml::Value::String(a.clone()))
            .collect();
        relay_args.push(toml::Value::String(port.to_string()));
        relay_args.push(toml::Value::String(token.to_string()));
        let mut c = vec![
            "features.shell_tool=false".to_string(),
            "features.view_image=false".into(),
            "features.apps=false".into(),
            format!(
                "web_search=\"{}\"",
                if self.web { "live" } else { "disabled" }
            ),
            "approval_policy=\"never\"".into(),
            "sandbox_mode=\"read-only\"".into(),
            format!(
                "mcp_servers.{SERVER}.command={}",
                toml_str(&self.relay.0.to_string_lossy())
            ),
            format!(
                "mcp_servers.{SERVER}.args={}",
                toml::Value::Array(relay_args)
            ),
            format!("mcp_servers.{SERVER}.required=true"),
            format!("mcp_servers.{SERVER}.tool_timeout_sec=86400.0"),
        ];
        for s in &self.own_servers {
            c.push(format!("mcp_servers.{}.enabled=false", toml_key(s)));
        }
        if !system.is_empty() {
            c.push(format!("developer_instructions={}", toml_str(system)));
        }
        if let Some(m) = &self.model {
            c.push(format!("model={}", toml_str(m)));
        }
        let mut a = vec!["app-server".to_string()];
        for o in c {
            a.push("-c".into());
            a.push(o);
        }
        a
    }

    fn send(&mut self, v: &Value) -> Result<(), String> {
        let p = self.proc.as_mut().ok_or("Codex is not running")?;
        writeln!(p.stdin, "{v}")
            .and_then(|()| p.stdin.flush())
            .map_err(|e| format!("Codex did not take the request: {e}"))
    }

    /// Send a request and wait for its answer; notifications that come
    /// first are kept for later, and the relay is served meanwhile.
    fn request(&mut self, method: &str, params: Value, link: &Link) -> Result<Value, String> {
        let id = self.next_id;
        self.next_id += 1;
        self.send(&json!({"id": id, "method": method, "params": params}))?;
        loop {
            if link.stopped() {
                return Err("stopped".into());
            }
            match self.next_in()? {
                Some(In::Line(l)) => {
                    let v: Value = serde_json::from_str(&l).unwrap_or(Value::Null);
                    if v["id"].as_u64() == Some(id) && v.get("method").is_none() {
                        if let Some(e) = v.get("error") {
                            return Err(e["message"].as_str().unwrap_or("error").to_string());
                        }
                        return Ok(v["result"].clone());
                    }
                    self.later.push(l);
                }
                Some(In::Ended) => return Err(self.ended()),
                Some(In::Relay(r)) => {
                    if !self.serve(r, link) {
                        return Err("stopped".into());
                    }
                }
                None => {}
            }
        }
    }

    fn next_in(&mut self) -> Result<Option<In>, String> {
        let Some(inbox) = &self.inbox else {
            return Err("Codex is not running".into());
        };
        let got = match inbox.lock() {
            Ok(rx) => rx.recv_timeout(Duration::from_millis(100)),
            Err(_) => Err(RecvTimeoutError::Disconnected),
        };
        Ok(match got {
            Ok(i) => Some(i),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => Some(In::Ended),
        })
    }

    /// Answer the relay; false when the person stopped.
    fn serve(&mut self, r: Request, link: &Link) -> bool {
        match r {
            Request::List(reply) => {
                let _ = reply.send(relay::list_result(&self.tools));
                true
            }
            Request::Call {
                name,
                arguments,
                reply,
            } => {
                self.next_call += 1;
                let id = format!("cx{}", self.next_call);
                match link.call(&id, &relay::tool_name(&name), arguments) {
                    Some(a) => {
                        let _ = reply.send(relay::call_result(&a));
                        true
                    }
                    None => {
                        let _ = reply.send(relay::refused("stopped by the person"));
                        false
                    }
                }
            }
        }
    }

    fn ended(&mut self) -> String {
        let tail = self
            .proc
            .as_ref()
            .map(Proc::stderr_tail)
            .unwrap_or_default();
        self.halt();
        if tail.is_empty() {
            "Codex ended without an answer; is it signed in? Run codex once in a terminal.".into()
        } else {
            format!("Codex ended: {tail}")
        }
    }

    /// End the process (Stop, or it failed); the thread goes on next
    /// time with `thread/resume`.
    fn halt(&mut self) {
        self.proc = None;
        self.inbox = None;
        self.later.clear();
    }

    fn start(&mut self, system: &str, link: &Link) -> Result<(), String> {
        let exe = self.exe.clone();
        let cwd = self.cwd.clone();
        let (proc, rx) = launch(&exe, &cwd, "Codex", |port, token| {
            self.args(port, token, system)
        })?;
        self.proc = Some(proc);
        self.inbox = Some(std::sync::Mutex::new(rx));
        self.request(
            "initialize",
            json!({"clientInfo": {
                "name": "murmelcraft",
                "title": "MurmelCraft",
                "version": env!("CARGO_PKG_VERSION"),
            }}),
            link,
        )?;
        self.send(&json!({"method": "initialized", "params": {}}))?;
        let cwd = self.cwd.to_string_lossy().to_string();
        let thread = if self.session.is_empty() {
            None
        } else {
            let sid = self.session.clone();
            self.request("thread/resume", json!({"threadId": sid}), link)
                .ok()
        };
        let thread = match thread {
            Some(t) => t,
            None => self.request(
                "thread/start",
                json!({
                    "cwd": cwd,
                    "approvalPolicy": "never",
                    "sandbox": "read-only",
                    "serviceName": "MurmelCraft",
                }),
                link,
            )?,
        };
        if let Some(id) = thread["thread"]["id"].as_str()
            && id != self.session
        {
            self.session = id.to_string();
            link.session(id);
        }
        Ok(())
    }
}

/// What a line of Codex's output says.
#[derive(Debug, PartialEq)]
pub enum Said {
    Text(String),
    /// A message that is complete: its whole text.
    Whole(String),
    /// A web search or a page read, started or ended.
    Web(WebStep),
    /// Tokens of a request (in, out).
    Usage(u64, u64),
    /// The turn ended: its status and the error's message, if any.
    Done(String, Option<String>),
    /// An error; whether Codex tries again by itself.
    Error(String, bool),
    /// Codex asks the client; the request's id and method.
    Asks(Value, String),
    Other,
}

/// Read one line of Codex's JSON-RPC output.
pub fn read_line(line: &str) -> Said {
    let Ok(v) = serde_json::from_str::<Value>(line) else {
        return Said::Other;
    };
    let Some(method) = v["method"].as_str() else {
        return Said::Other;
    };
    let p = &v["params"];
    if let Some(id) = v.get("id") {
        return Said::Asks(id.clone(), method.to_string());
    }
    match method {
        "item/started" | "item/completed" => {
            let i = &p["item"];
            let done = method == "item/completed";
            match i["type"].as_str() {
                Some("webSearch") => web_step(i, done).map_or(Said::Other, Said::Web),
                Some("agentMessage") if done => {
                    Said::Whole(i["text"].as_str().unwrap_or_default().into())
                }
                _ => Said::Other,
            }
        }
        "item/agentMessage/delta" => Said::Text(p["delta"].as_str().unwrap_or_default().into()),
        "thread/tokenUsage/updated" => {
            let u = &p["tokenUsage"]["last"];
            let n = |k: &str| u[k].as_u64().unwrap_or(0);
            Said::Usage(n("inputTokens"), n("outputTokens"))
        }
        "turn/completed" => Said::Done(
            p["turn"]["status"].as_str().unwrap_or("completed").into(),
            p["turn"]["error"]["message"].as_str().map(str::to_string),
        ),
        "error" => Said::Error(
            p["error"]["message"].as_str().unwrap_or("error").into(),
            p["willRetry"].as_bool().unwrap_or(false),
        ),
        _ => Said::Other,
    }
}

/// Codex's `webSearch` item as a step. Codex names what it asked, not the
/// pages it got.
fn web_step(i: &Value, done: bool) -> Option<WebStep> {
    let id = i["id"].as_str()?;
    let a = &i["action"];
    let s = match a["type"].as_str() {
        Some("openPage" | "findInPage") => WebStep::open(id, a["url"].as_str()?),
        _ => {
            let q = i["query"]
                .as_str()
                .filter(|q| !q.is_empty())
                .or_else(|| a["query"].as_str())
                .or_else(|| a["queries"][0].as_str())
                .unwrap_or_default();
            // the item starts before Codex has written its question
            if q.is_empty() && !done {
                return None;
            }
            WebStep::search(id, q)
        }
    };
    Some(if done { s.ended(WebEnd::default()) } else { s })
}

/// The answer to a request of Codex: commands, file changes and forms
/// are declined (only MurmelCraft's tools act), anything else is not
/// supported.
pub fn decline(id: &Value, method: &str) -> Value {
    match method {
        "item/commandExecution/requestApproval" | "item/fileChange/requestApproval" => {
            json!({"id": id, "result": {"decision": "decline"}})
        }
        "mcpServer/elicitation/request" => {
            json!({"id": id, "result": {"action": "decline", "content": null}})
        }
        _ => {
            json!({"id": id, "error": {"code": -32601, "message": format!("MurmelCraft does not answer {method}")}})
        }
    }
}

impl Brain for Codex {
    fn turn(&mut self, req: TurnRequest, link: &Link) -> Result<(), String> {
        let text = last_user(&req.history)
            .ok_or("nothing to send")?
            .to_string();
        self.tools.clone_from(&req.tools);
        let now = Started::of(&req);
        if self.started != now {
            // the thread is resumed
            self.halt();
            self.started = now;
            self.web = req.web;
        }
        if self.proc.is_none()
            && let Err(e) = self.start(&req.system, link)
        {
            self.halt();
            return if link.stopped() { Ok(()) } else { Err(e) };
        }
        let sid = self.session.clone();
        match self.request(
            "turn/start",
            json!({"threadId": sid, "input": [{"type": "text", "text": text}]}),
            link,
        ) {
            Ok(_) => {}
            Err(_) if link.stopped() => {
                self.halt();
                return Ok(());
            }
            Err(e) => {
                self.halt();
                return Err(format!("Codex: {e}"));
            }
        }
        let (mut input, mut output) = (0, 0);
        let mut problem: Option<String> = None;
        // whether pieces of the message under way arrived
        let mut wrote = false;
        loop {
            if link.stopped() {
                self.halt();
                return Ok(());
            }
            let got = if self.later.is_empty() {
                self.next_in()?
            } else {
                Some(In::Line(self.later.remove(0)))
            };
            match got {
                Some(In::Line(l)) => match read_line(&l) {
                    Said::Text(t) => {
                        wrote |= !t.is_empty();
                        link.say(&t);
                    }
                    Said::Whole(t) => {
                        // a message that came whole, not in pieces
                        if !wrote {
                            link.say(&t);
                        }
                        wrote = false;
                    }
                    Said::Web(s) => link.web(s),
                    Said::Usage(i, o) => {
                        input += i;
                        output += o;
                    }
                    Said::Error(m, retry) => {
                        if !retry {
                            problem = Some(m);
                        }
                    }
                    Said::Asks(id, method) => {
                        let answer = decline(&id, &method);
                        self.send(&answer)?;
                    }
                    Said::Done(status, error) => {
                        link.usage(input, output);
                        return match status.as_str() {
                            "failed" => Err(format!(
                                "Codex: {}",
                                error
                                    .or(problem)
                                    .unwrap_or_else(|| "the turn failed".into())
                            )),
                            _ => Ok(()),
                        };
                    }
                    Said::Other => {}
                },
                Some(In::Ended) => return Err(self.ended()),
                Some(In::Relay(r)) => {
                    if !self.serve(r, link) {
                        self.halt();
                        return Ok(());
                    }
                }
                None => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: Codex starts as an app server with its shell, image
    /// viewer, apps and web search off, a read-only sandbox, no asking of
    /// its own, our relay as an MCP server, your own servers off and our
    /// instructions. Breaks if an override that keeps Codex's own tools
    /// away from the person's files is dropped.
    #[test]
    fn codex_starts_with_only_our_tools() {
        let mut b = Codex::new(PathBuf::from("codex"), String::new())
            .with_relay(PathBuf::from("/bin/murmel"), vec!["--chat-relay".into()]);
        b.own_servers = vec!["murmelcraft".into(), "my.docs".into()];
        b.model = Some("gpt-6.2-sol".into());
        let a = b.args(4242, "tok", "be \"brief\"");
        assert_eq!(a[0], "app-server");
        let c: Vec<&str> = a
            .iter()
            .skip(1)
            .collect::<Vec<_>>()
            .chunks(2)
            .map(|p| {
                assert_eq!(p[0], "-c");
                p[1].as_str()
            })
            .collect();
        for want in [
            "features.shell_tool=false",
            "features.view_image=false",
            "features.apps=false",
            "web_search=\"disabled\"",
            "approval_policy=\"never\"",
            "sandbox_mode=\"read-only\"",
            "mcp_servers.murmel.command=\"/bin/murmel\"",
            "mcp_servers.murmel.args=[\"--chat-relay\", \"4242\", \"tok\"]",
            "mcp_servers.murmelcraft.enabled=false",
            "mcp_servers.\"my.docs\".enabled=false",
            "developer_instructions='be \"brief\"'",
            "model=\"gpt-6.2-sol\"",
        ] {
            assert!(c.contains(&want), "{want} not in {c:?}");
        }
        b.web = true;
        assert!(
            b.args(4242, "tok", "")
                .contains(&"web_search=\"live\"".to_string())
        );
        // each override is a TOML value Codex can read
        for o in &c {
            let (_, v) = o.split_once('=').unwrap();
            assert!(format!("x = {v}").parse::<toml::Table>().is_ok(), "{o}");
        }
    }

    /// Invariant: Codex's lines are read as text pieces, token counts,
    /// the turn's end with its status, errors and requests; requests for
    /// commands, file changes and forms are declined. Breaks if the
    /// app server's shapes drift from what the brain reads.
    #[test]
    fn app_server_lines_are_read() {
        assert_eq!(
            read_line(r#"{"method":"item/agentMessage/delta","params":{"delta":"Hi"}}"#),
            Said::Text("Hi".into())
        );
        assert_eq!(
            read_line(
                r#"{"method":"item/completed","params":{"item":{"type":"agentMessage","id":"m","text":"Hi there"}}}"#
            ),
            Said::Whole("Hi there".into())
        );
        assert_eq!(
            read_line(
                r#"{"method":"item/started","params":{"item":{"type":"webSearch","id":"w","query":"","action":null}}}"#
            ),
            Said::Other
        );
        assert_eq!(
            read_line(
                r#"{"method":"item/completed","params":{"item":{"type":"webSearch","id":"w","query":"fluidic oscillator","action":{"type":"search","query":"fluidic oscillator"}}}}"#
            ),
            Said::Web(WebStep::search("w", "fluidic oscillator").ended(WebEnd::default()))
        );
        assert_eq!(
            read_line(
                r#"{"method":"item/completed","params":{"item":{"type":"webSearch","id":"w","query":"","action":{"type":"openPage","url":"https://a.org"}}}}"#
            ),
            Said::Web(WebStep::open("w", "https://a.org").ended(WebEnd::default()))
        );
        assert_eq!(
            read_line(
                r#"{"method":"thread/tokenUsage/updated","params":{"tokenUsage":{"last":{"inputTokens":9,"outputTokens":4}}}}"#
            ),
            Said::Usage(9, 4)
        );
        assert_eq!(
            read_line(
                r#"{"method":"turn/completed","params":{"turn":{"status":"failed","error":{"message":"x"}}}}"#
            ),
            Said::Done("failed".into(), Some("x".into()))
        );
        assert_eq!(
            read_line(
                r#"{"method":"error","params":{"error":{"message":"busy"},"willRetry":true}}"#
            ),
            Said::Error("busy".into(), true)
        );
        let Said::Asks(id, m) =
            read_line(r#"{"id":7,"method":"item/commandExecution/requestApproval","params":{}}"#)
        else {
            panic!("not a request");
        };
        assert_eq!(decline(&id, &m)["result"]["decision"], "decline");
        assert_eq!(
            decline(&json!(8), "mcpServer/elicitation/request")["result"]["action"],
            "decline"
        );
        assert!(decline(&json!(9), "item/tool/call").get("error").is_some());
        assert_eq!(read_line("{}"), Said::Other);
    }
}
