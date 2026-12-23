//! Claude Code as the chat's assistant (the maintainer's cards of
//! 2026-12-09: agent apps first, Claude Code first of them): it runs on
//! this computer with your own sign-in, so no key is stored here.
//!
//! The brain keeps one `claude -p` running per chat, with stream-json in
//! and out (code.claude.com/docs/en/headless, "Stream responses"):
//!
//! - its built-in tools are off (`--tools`), so it can only use ours and,
//!   with the web switch on, its own WebSearch and WebFetch, whose steps
//!   are read from its output and shown ([`crate::web`]);
//! - its only MCP server is our relay (`--strict-mcp-config`), whose
//!   tools are allowed without Claude Code's own prompt (`--allowedTools
//!   mcp__murmel`, `--permission-mode dontAsk`): every call comes back to
//!   the conversation, which judges, asks and runs it;
//! - it starts in a folder of its own, so no project's hooks or MCP
//!   servers load;
//! - the session id it reports is kept in the chat (`--resume` goes on
//!   with it after Stop or a new start of the window).

use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::Duration;

use serde_json::{Value, json};

use crate::brain::{Brain, Link, Message, ToolSpec, TurnRequest};
use crate::relay::{self, Request};
use crate::web::{self, WebEnd, WebStep};

/// The MCP server's name, so Claude Code's tool names are
/// `mcp__murmel__view__fit`.
pub const SERVER: &str = "murmel";

/// Claude Code's own tools the chat lets it use, with the web switch on.
pub const WEB_TOOLS: &str = "WebSearch,WebFetch";

/// Where `claude` is: `MURMEL_CLAUDE`, the PATH, then where its
/// installers put it (a window started from the Dock or Finder has a
/// short PATH).
pub fn find() -> Option<PathBuf> {
    find_program(
        "MURMEL_CLAUDE",
        "claude",
        &[".local/bin", ".claude/local", ".npm-global/bin", "bin"],
    )
}

/// Why Claude Code cannot be used here, if so.
pub fn problem() -> Option<String> {
    find().is_none().then(|| {
        "Claude Code is not installed (looked for claude in the PATH, ~/.local/bin, \
         /opt/homebrew/bin and /usr/local/bin); install it from claude.com/claude-code \
         and sign in once in a terminal, or set MURMEL_CLAUDE to its path"
            .to_string()
    })
}

/// What an agent app's brain waits for.
pub(crate) enum In {
    /// A line Claude Code wrote.
    Line(String),
    /// Claude Code closed its output (it ended).
    Ended,
    /// The relay asks.
    Relay(Request),
}

/// What an agent app is started with: the web switch, the instructions
/// and the names of the tools.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Started(bool, String, Vec<String>);

impl Started {
    pub(crate) fn of(req: &TurnRequest) -> Self {
        let mut names: Vec<String> = req.tools.iter().map(|t| t.name.clone()).collect();
        names.sort();
        Self(req.web, req.system.clone(), names)
    }
}

/// A running agent app (`claude -p`, `codex app-server`).
pub(crate) struct Proc {
    child: Child,
    pub(crate) stdin: ChildStdin,
    /// What it wrote to stderr, for the note when it ends.
    stderr: std::sync::Arc<std::sync::Mutex<String>>,
}

impl Proc {
    /// The end of what it wrote to stderr.
    pub(crate) fn stderr_tail(&self) -> String {
        self.stderr
            .lock()
            .map(|s| s.trim().to_string())
            .unwrap_or_default()
    }
}

/// Start an agent app `exe` in `cwd` with the chat's relay: `args` gets
/// the relay's port and token. Its output lines, its end and the relay's
/// requests arrive in one inbox.
pub(crate) fn launch(
    exe: &std::path::Path,
    cwd: &std::path::Path,
    name: &str,
    args: impl FnOnce(u16, &str) -> Vec<String>,
) -> Result<(Proc, Receiver<In>), String> {
    let (tx, rx) = mpsc::channel::<In>();
    let (rtx, rrx) = mpsc::channel::<Request>();
    let token = token();
    let listener = relay::Listener::start(token.clone(), rtx)
        .map_err(|e| format!("cannot open the chat's relay: {e}"))?;
    // relay requests join the brain's one inbox
    let fwd = tx.clone();
    std::thread::Builder::new()
        .name("murmel-chat-relay-in".into())
        .spawn(move || {
            for r in rrx {
                if fwd.send(In::Relay(r)).is_err() {
                    return;
                }
            }
        })
        .map_err(|e| e.to_string())?;
    let _ = std::fs::create_dir_all(cwd);
    let mut child = Command::new(exe)
        .args(args(listener.port, &token))
        .current_dir(cwd)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("cannot start {name} ({}): {e}", exe.display()))?;
    let stdin = child.stdin.take().ok_or(format!("{name} has no input"))?;
    let stdout = child.stdout.take().ok_or(format!("{name} has no output"))?;
    let mut err = child
        .stderr
        .take()
        .ok_or(format!("{name} has no error output"))?;
    let stderr = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
    let keep = stderr.clone();
    std::thread::Builder::new()
        .name("murmel-chat-agent-err".into())
        .spawn(move || {
            let mut buf = [0u8; 4096];
            while let Ok(n) = err.read(&mut buf) {
                if n == 0 {
                    break;
                }
                if let Ok(mut s) = keep.lock() {
                    s.push_str(&String::from_utf8_lossy(&buf[..n]));
                    let len = s.len();
                    if len > 8000 {
                        s.drain(..len - 8000);
                    }
                }
            }
        })
        .map_err(|e| e.to_string())?;
    std::thread::Builder::new()
        .name("murmel-chat-agent-out".into())
        .spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { break };
                if tx.send(In::Line(line)).is_err() {
                    return;
                }
            }
            let _ = tx.send(In::Ended);
        })
        .map_err(|e| e.to_string())?;
    Ok((
        Proc {
            child,
            stdin,
            stderr,
        },
        rx,
    ))
}

/// Where a program is: the environment variable `var`, the PATH, then
/// where installers put programs (a window started from the Dock or
/// Finder has a short PATH).
pub(crate) fn find_program(var: &str, name: &str, home_dirs: &[&str]) -> Option<PathBuf> {
    if let Some(p) = std::env::var_os(var) {
        let p = PathBuf::from(p);
        return p.is_file().then_some(p);
    }
    let exe = if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    };
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).collect())
        .unwrap_or_default();
    if let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
        let home = PathBuf::from(home);
        for d in home_dirs {
            dirs.push(home.join(d));
        }
    }
    for d in ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"] {
        dirs.push(PathBuf::from(d));
    }
    dirs.into_iter().map(|d| d.join(&exe)).find(|p| p.is_file())
}

impl Drop for Proc {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The Claude Code brain of one chat.
pub struct ClaudeCode {
    exe: PathBuf,
    /// How Claude Code starts the relay: this program and its arguments
    /// before the port and the token.
    relay: (PathBuf, Vec<String>),
    /// The session to go on with (from the chat, then from Claude Code).
    pub session: String,
    /// The model, if one is chosen (`--model`).
    pub model: Option<String>,
    /// Whether it runs with its web tools (from the turn's request).
    pub web: bool,
    /// What it was started with: an agent app takes the instructions and
    /// lists the tools once, so a change of either starts it anew.
    started: Started,
    /// Web steps under way.
    web_steps: Vec<WebStep>,
    /// The folder Claude Code starts in.
    cwd: PathBuf,
    proc: Option<Proc>,
    /// In a mutex only so the brain is `Sync` (only `turn` reads).
    inbox: Option<std::sync::Mutex<Receiver<In>>>,
    tools: std::sync::Arc<std::sync::Mutex<Vec<ToolSpec>>>,
    /// Numbers the calls, unique in the window's run.
    next: u64,
}

impl ClaudeCode {
    /// A brain that starts `exe` when it first answers. `relay` is the
    /// program that serves the relay (this one, by default).
    pub fn new(exe: PathBuf, session: String) -> Self {
        let me = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("murmelcraft"));
        Self {
            exe,
            relay: (me, vec![relay::ARG.into()]),
            session,
            model: None,
            web: false,
            started: Started::default(),
            web_steps: Vec::new(),
            cwd: std::env::temp_dir().join("murmel-chat-claude"),
            proc: None,
            inbox: None,
            tools: Default::default(),
            next: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs() % 100_000)
                * 1000,
        }
    }

    /// Serve the relay with another program (tests).
    pub fn with_relay(mut self, program: PathBuf, args: Vec<String>) -> Self {
        self.relay = (program, args);
        self
    }

    /// The arguments of `claude` for the relay at `port` with `token`.
    pub fn args(&self, port: u16, token: &str, system: &str) -> Vec<String> {
        let mut relay_args = self.relay.1.clone();
        relay_args.push(port.to_string());
        relay_args.push(token.to_string());
        let config = json!({"mcpServers": {SERVER: {
            "type": "stdio",
            "command": self.relay.0,
            "args": relay_args,
        }}});
        let mut a: Vec<String> = [
            "-p",
            "--input-format",
            "stream-json",
            "--output-format",
            "stream-json",
            "--verbose",
            "--include-partial-messages",
            "--strict-mcp-config",
            "--mcp-config",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        a.push(config.to_string());
        let web = if self.web { WEB_TOOLS } else { "" };
        a.extend(["--tools".into(), web.into()]);
        let mut allowed = format!("mcp__{SERVER}");
        if self.web {
            allowed = format!("{allowed},{WEB_TOOLS}");
        }
        a.extend(["--allowedTools".into(), allowed]);
        a.extend(["--permission-mode".into(), "dontAsk".into()]);
        if !system.is_empty() {
            a.extend(["--append-system-prompt".into(), system.into()]);
        }
        if !self.session.is_empty() {
            a.extend(["--resume".into(), self.session.clone()]);
        }
        if let Some(m) = &self.model {
            a.extend(["--model".into(), m.clone()]);
        }
        a
    }

    fn start(&mut self, system: &str) -> Result<(), String> {
        let exe = self.exe.clone();
        let cwd = self.cwd.clone();
        let (proc, rx) = launch(&exe, &cwd, "Claude Code", |port, token| {
            self.args(port, token, system)
        })?;
        self.proc = Some(proc);
        self.inbox = Some(std::sync::Mutex::new(rx));
        Ok(())
    }

    fn stderr_tail(&self) -> String {
        self.proc
            .as_ref()
            .map(Proc::stderr_tail)
            .unwrap_or_default()
    }

    /// End the process (Stop, or it failed); the session goes on next
    /// time with `--resume`.
    fn halt(&mut self) {
        self.proc = None;
        self.inbox = None;
    }
}

/// A token nobody can guess from outside this process.
pub(crate) fn token() -> String {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    let mut out = String::new();
    for i in 0..4u64 {
        let mut h = RandomState::new().build_hasher();
        h.write_u64(i);
        h.write_u128(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos()),
        );
        out.push_str(&format!("{:016x}", h.finish()));
    }
    out
}

/// The text of what you wrote last.
pub(crate) fn last_user(history: &[Message]) -> Option<&str> {
    history.iter().rev().find_map(|m| match m {
        Message::User(t) => Some(t.as_str()),
        _ => None,
    })
}

/// What a line of Claude Code's stream-json says.
#[derive(Debug, PartialEq)]
pub enum Said {
    Session(String),
    Text(String),
    /// Web steps it started.
    Web(Vec<WebStep>),
    /// Results of its tools: the id, whether it failed, the text.
    Results(Vec<(String, bool, String)>),
    /// The turn's result: whether it failed, its text, tokens in and out.
    Result {
        error: bool,
        text: String,
        input: u64,
        output: u64,
    },
    Other,
}

/// Read one line of stream-json output.
pub fn read_line(line: &str) -> Said {
    let Ok(v) = serde_json::from_str::<Value>(line) else {
        return Said::Other;
    };
    match v["type"].as_str() {
        Some("system") if v["subtype"] == "init" => v["session_id"]
            .as_str()
            .map_or(Said::Other, |s| Said::Session(s.into())),
        Some("stream_event")
            if v["event"]["type"] == "content_block_delta"
                && v["event"]["delta"]["type"] == "text_delta"
                && v["parent_tool_use_id"].is_null() =>
        {
            Said::Text(
                v["event"]["delta"]["text"]
                    .as_str()
                    .unwrap_or_default()
                    .into(),
            )
        }
        Some("assistant") => {
            let started: Vec<WebStep> = v["message"]["content"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|b| b["type"] == "tool_use")
                .filter_map(|b| {
                    let id = b["id"].as_str()?;
                    let i = &b["input"];
                    match b["name"].as_str()? {
                        "WebSearch" => Some(WebStep::search(id, i["query"].as_str()?)),
                        "WebFetch" => Some(WebStep::open(id, i["url"].as_str()?)),
                        _ => None,
                    }
                })
                .collect();
            if started.is_empty() {
                Said::Other
            } else {
                Said::Web(started)
            }
        }
        Some("user") => {
            let ended: Vec<(String, bool, String)> = v["message"]["content"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|b| b["type"] == "tool_result")
                .filter_map(|b| {
                    let text = match &b["content"] {
                        Value::String(s) => s.clone(),
                        Value::Array(a) => a
                            .iter()
                            .filter_map(|p| p["text"].as_str())
                            .collect::<Vec<_>>()
                            .join("\n"),
                        _ => String::new(),
                    };
                    let bad = b["is_error"].as_bool().unwrap_or(false);
                    Some((b["tool_use_id"].as_str()?.to_string(), bad, text))
                })
                .collect();
            if ended.is_empty() {
                Said::Other
            } else {
                Said::Results(ended)
            }
        }
        Some("result") => {
            let u = &v["usage"];
            let n = |k: &str| u[k].as_u64().unwrap_or(0);
            Said::Result {
                error: v["is_error"].as_bool().unwrap_or(false) || v["subtype"] != "success",
                text: v["result"].as_str().unwrap_or_default().into(),
                input: n("input_tokens")
                    + n("cache_creation_input_tokens")
                    + n("cache_read_input_tokens"),
                output: n("output_tokens"),
            }
        }
        _ => Said::Other,
    }
}

/// How a web step ended, from its result's text.
fn web_end(bad: bool, text: &str) -> WebEnd {
    WebEnd {
        problem: if bad {
            let line = text.trim().lines().next().unwrap_or("failed");
            let line = line
                .trim_start_matches("<tool_use_error>")
                .trim_end_matches("</tool_use_error>");
            line.chars().take(160).collect()
        } else {
            String::new()
        },
        sources: web::links_in(text),
    }
}

/// The line that sends `text` to Claude Code.
pub fn user_line(text: &str) -> String {
    json!({
        "type": "user",
        "message": {"role": "user", "content": [{"type": "text", "text": text}]},
        "parent_tool_use_id": null,
    })
    .to_string()
}

impl Brain for ClaudeCode {
    fn turn(&mut self, req: TurnRequest, link: &Link) -> Result<(), String> {
        let text = last_user(&req.history)
            .ok_or("nothing to send")?
            .to_string();
        if let Ok(mut t) = self.tools.lock() {
            t.clone_from(&req.tools);
        }
        let now = Started::of(&req);
        if self.started != now {
            // the session goes on with --resume
            self.halt();
            self.started = now;
            self.web = req.web;
        }
        if self.proc.is_none() {
            self.start(&req.system)?;
        }
        self.web_steps.clear();
        let mut wrote = false;
        let sent = self
            .proc
            .as_mut()
            .map(|p| writeln!(p.stdin, "{}", user_line(&text)).and_then(|()| p.stdin.flush()));
        if !matches!(sent, Some(Ok(()))) {
            let tail = self.stderr_tail();
            self.halt();
            return Err(format!("Claude Code did not take the line. {tail}"));
        }
        loop {
            if link.stopped() {
                self.halt();
                return Ok(());
            }
            let Some(inbox) = &self.inbox else {
                return Err("Claude Code is not running".into());
            };
            let got = match inbox.lock() {
                Ok(rx) => rx.recv_timeout(Duration::from_millis(100)),
                Err(_) => Err(RecvTimeoutError::Disconnected),
            };
            let got = match got {
                Ok(i) => i,
                Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) => In::Ended,
            };
            match got {
                In::Line(l) => match read_line(&l) {
                    Said::Session(s) => {
                        if s != self.session {
                            self.session = s.clone();
                            link.session(&s);
                        }
                    }
                    Said::Text(t) => {
                        wrote |= !t.trim().is_empty();
                        link.say(&t);
                    }
                    Said::Web(steps) => {
                        for s in steps {
                            if !self.web_steps.iter().any(|o| o.id == s.id) {
                                link.web(s.clone());
                                self.web_steps.push(s);
                            }
                        }
                    }
                    Said::Results(ended) => {
                        for (id, bad, text) in ended {
                            if let Some(i) = self.web_steps.iter().position(|s| s.id == id) {
                                let s = self.web_steps.remove(i);
                                link.web(s.ended(web_end(bad, &text)));
                            }
                        }
                    }
                    Said::Result {
                        error,
                        text,
                        input,
                        output,
                    } => {
                        link.usage(input, output);
                        if error {
                            return Err(if text.is_empty() {
                                "Claude Code could not answer".into()
                            } else {
                                format!("Claude Code: {text}")
                            });
                        }
                        // an answer that came whole, not in pieces (a
                        // command of its own, a message about limits)
                        if !wrote {
                            link.say(&text);
                        }
                        return Ok(());
                    }
                    Said::Other => {}
                },
                In::Ended => {
                    let tail = self.stderr_tail();
                    self.halt();
                    return Err(if tail.is_empty() {
                        "Claude Code ended without an answer; is it signed in? Run claude once \
                         in a terminal."
                            .into()
                    } else {
                        format!("Claude Code ended: {tail}")
                    });
                }
                In::Relay(Request::List(reply)) => {
                    let tools = self.tools.lock().map(|t| t.clone()).unwrap_or_default();
                    let _ = reply.send(relay::list_result(&tools));
                }
                In::Relay(Request::Call {
                    name,
                    arguments,
                    reply,
                }) => {
                    self.next += 1;
                    let id = format!("cc{}", self.next);
                    let tool = relay::tool_name(&name);
                    match link.call(&id, &tool, arguments) {
                        Some(a) => {
                            let _ = reply.send(relay::call_result(&a));
                        }
                        None => {
                            let _ = reply.send(relay::refused("stopped by the person"));
                            self.halt();
                            return Ok(());
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: the lines Claude Code writes are read as the session,
    /// the main conversation's text pieces and the result with its
    /// tokens; a subagent's text and other lines are left out. Breaks if
    /// stream-json's shapes drift from what the brain reads.
    #[test]
    fn stream_lines_are_read() {
        assert_eq!(
            read_line(r#"{"type":"system","subtype":"init","session_id":"abc"}"#),
            Said::Session("abc".into())
        );
        assert_eq!(
            read_line(
                r#"{"type":"stream_event","parent_tool_use_id":null,"event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Hi"}}}"#
            ),
            Said::Text("Hi".into())
        );
        assert_eq!(
            read_line(
                r#"{"type":"stream_event","parent_tool_use_id":"t1","event":{"type":"content_block_delta","delta":{"type":"text_delta","text":"x"}}}"#
            ),
            Said::Other
        );
        assert_eq!(
            read_line(
                r#"{"type":"result","subtype":"success","is_error":false,"result":"done","usage":{"input_tokens":10,"cache_read_input_tokens":5,"output_tokens":7}}"#
            ),
            Said::Result {
                error: false,
                text: "done".into(),
                input: 15,
                output: 7
            }
        );
        assert!(matches!(
            read_line(r#"{"type":"result","subtype":"error_during_execution","is_error":true}"#),
            Said::Result { error: true, .. }
        ));
        assert_eq!(read_line("not json"), Said::Other);
        // its own web tools are steps; ours come through the relay
        assert_eq!(
            read_line(
                r#"{"type":"assistant","message":{"content":[{"type":"text","text":"x"},{"type":"tool_use","id":"w1","name":"WebSearch","input":{"query":"q"}},{"type":"tool_use","id":"m","name":"mcp__murmel__view__fit","input":{}},{"type":"tool_use","id":"w2","name":"WebFetch","input":{"url":"https://a.org","prompt":"p"}}]}}"#
            ),
            Said::Web(vec![
                WebStep::search("w1", "q"),
                WebStep::open("w2", "https://a.org")
            ])
        );
        assert_eq!(
            read_line(
                r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"w1","content":"hello"}]}}"#
            ),
            Said::Results(vec![("w1".into(), false, "hello".into())])
        );
        assert_eq!(
            web_end(true, "<tool_use_error>no such host</tool_use_error>").problem,
            "no such host"
        );
    }

    /// Invariant: Claude Code starts with only our relay, no built-in
    /// tools, our tools allowed without its own prompt, and the session
    /// to go on with. Breaks if a flag that keeps its own tools off or
    /// sends calls past the conversation is dropped.
    #[test]
    fn claude_starts_with_only_our_tools() {
        let mut b = ClaudeCode::new(PathBuf::from("claude"), "s-1".into())
            .with_relay(PathBuf::from("/bin/murmel"), vec!["--chat-relay".into()]);
        b.model = Some("sonnet".into());
        let a = b.args(4242, "tok", "be brief");
        let after = |flag: &str| {
            a.iter()
                .position(|x| x == flag)
                .and_then(|i| a.get(i + 1))
                .cloned()
        };
        assert_eq!(after("--tools").as_deref(), Some(""));
        assert_eq!(after("--allowedTools").as_deref(), Some("mcp__murmel"));
        assert_eq!(after("--permission-mode").as_deref(), Some("dontAsk"));
        assert_eq!(after("--resume").as_deref(), Some("s-1"));
        assert_eq!(after("--model").as_deref(), Some("sonnet"));
        assert!(a.contains(&"--strict-mcp-config".to_string()));
        // the web switch adds these two and nothing else
        b.web = true;
        let w = b.args(4242, "tok", "");
        let after_w = |flag: &str| w[w.iter().position(|x| x == flag).unwrap() + 1].clone();
        assert_eq!(after_w("--tools"), "WebSearch,WebFetch");
        assert_eq!(after_w("--allowedTools"), "mcp__murmel,WebSearch,WebFetch");
        let config: Value = serde_json::from_str(&after("--mcp-config").unwrap()).unwrap();
        assert_eq!(
            config["mcpServers"]["murmel"]["args"],
            json!(["--chat-relay", "4242", "tok"])
        );
        let line: Value = serde_json::from_str(&user_line("fit")).unwrap();
        assert_eq!(line["message"]["content"][0]["text"], "fit");
    }
}
