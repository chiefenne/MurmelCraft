//! KoflCraft and FoehnCraft in the chat (the maintainer's card of
//! 2026-12-09: MurmelCraft is the hub). MurmelCraft starts their MCP
//! servers (`kofl mcp`, `foehn mcp`) as its own children, confined to the
//! project folder, lists their tools under a prefix (`kofl.mesh.build`,
//! `foehn.run.start`) and calls them for the chat, so every call of every
//! program is judged, shown and stopped in one place.
//!
//! The client side of MCP (2025-11-25: `initialize`, `tools/list`,
//! `tools/call` with a progress token, `notifications/cancelled`) over
//! stdio, one JSON message per line. A child's own question (MCP
//! elicitation, e.g. FoehnCraft's action table) is answered for you: yes
//! when you allowed the call on its card (or its kind for good), no
//! otherwise, so a program never does more than you allowed here.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use base64::Engine as _;
use serde_json::{Value, json};

use crate::claude_code::find_program;
use crate::conversation::Outcome;
use crate::policy::{Kind, ToolInfo};

/// A program the hub can start.
#[derive(Clone, Debug, PartialEq)]
pub struct Program {
    /// The prefix of its tools (`kofl`, `foehn`).
    pub prefix: &'static str,
    /// Its name for people.
    pub name: &'static str,
    pub exe: PathBuf,
}

/// The programs found on this computer: `MURMEL_KOFL` / `MURMEL_FOEHN`,
/// then the PATH and where Kraxn and cargo put them.
pub fn programs() -> Vec<Program> {
    let dirs = &[".local/bin", ".cargo/bin", "bin"];
    let mut out = Vec::new();
    if let Some(exe) = find_program("MURMEL_KOFL", "kofl", dirs) {
        out.push(Program {
            prefix: "kofl",
            name: "KoflCraft",
            exe,
        });
    }
    if let Some(exe) = find_program("MURMEL_FOEHN", "foehn", dirs) {
        out.push(Program {
            prefix: "foehn",
            name: "FoehnCraft",
            exe,
        });
    }
    out
}

/// The arguments of a program's MCP server for the project `home`:
/// KoflCraft writes meshes in `meshes/`, FoehnCraft runs in `runs/`;
/// both read the whole project. FoehnCraft's action table and journal
/// stay in `state` (outside the project, where no tool can rewrite them).
pub fn server_args(prefix: &str, home: &Path, state: &Path) -> Vec<String> {
    let s = |p: &Path| p.to_string_lossy().to_string();
    match prefix {
        "kofl" => vec![
            "mcp".into(),
            "--read-root".into(),
            s(home),
            "--write-root".into(),
            s(&home.join("meshes")),
        ],
        _ => vec![
            "mcp".into(),
            "--read-root".into(),
            s(home),
            "--write-root".into(),
            s(&home.join("runs")),
            "--policy".into(),
            s(&state.join("foehn-mcp.toml")),
        ],
    }
}

/// A running program's MCP server.
pub struct Server {
    pub prefix: String,
    pub name: String,
    child: Mutex<Child>,
    stdin: Arc<Mutex<ChildStdin>>,
    /// Requests waiting for their answer, by id.
    waiting: Arc<Mutex<HashMap<u64, Sender<Value>>>>,
    /// Progress messages by progress token.
    progress: Arc<Mutex<HashMap<u64, Arc<Mutex<String>>>>>,
    /// Whether the call under way was allowed by you (its questions are
    /// answered yes).
    yours: Arc<AtomicBool>,
    next: AtomicU64,
    /// The tools, as the server listed them.
    pub tools: Vec<Value>,
    /// What it wrote to stderr, for a note when it ends.
    stderr: Arc<Mutex<String>>,
}

impl Drop for Server {
    fn drop(&mut self) {
        if let Ok(mut c) = self.child.lock() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

/// The answer to a server's question (elicitation): its form filled in
/// as yes (`allow-once`, `approve: true`) when the call is yours, else
/// declined.
pub fn answer_question(params: &Value, yours: bool) -> Value {
    if !yours {
        return json!({"action": "decline"});
    }
    let schema = &params["requestedSchema"];
    let mut content = serde_json::Map::new();
    if let Some(props) = schema["properties"].as_object() {
        for (k, p) in props {
            let v = if p["type"] == "boolean" {
                json!(true)
            } else if let Some(e) = p["enum"].as_array() {
                let names: Vec<&str> = e.iter().filter_map(Value::as_str).collect();
                let pick = names
                    .iter()
                    .find(|n| n.contains("allow") && n.contains("once"))
                    .or_else(|| names.iter().find(|n| n.contains("once")))
                    .or(names.first())
                    .copied()
                    .unwrap_or_default();
                json!(pick)
            } else {
                continue;
            };
            content.insert(k.clone(), v);
        }
    }
    json!({"action": "accept", "content": content})
}

impl Server {
    /// Start `exe` with `args` in `cwd` and shake hands; the tools it
    /// lists.
    pub fn start(
        prefix: &str,
        name: &str,
        exe: &Path,
        args: &[String],
        cwd: &Path,
    ) -> Result<Self, String> {
        let _ = std::fs::create_dir_all(cwd);
        let mut child = Command::new(exe)
            .args(args)
            .current_dir(cwd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("cannot start {name} ({}): {e}", exe.display()))?;
        let stdin = child.stdin.take().ok_or(format!("{name} has no input"))?;
        let stdout = child.stdout.take().ok_or(format!("{name} has no output"))?;
        let stderr_pipe = child.stderr.take();
        let waiting: Arc<Mutex<HashMap<u64, Sender<Value>>>> = Default::default();
        let progress: Arc<Mutex<HashMap<u64, Arc<Mutex<String>>>>> = Default::default();
        let yours = Arc::new(AtomicBool::new(false));
        let stderr = Arc::new(Mutex::new(String::new()));
        if let Some(mut err) = stderr_pipe {
            let keep = stderr.clone();
            std::thread::Builder::new()
                .name("murmel-hub-err".into())
                .spawn(move || {
                    use std::io::Read;
                    let mut buf = [0u8; 4096];
                    while let Ok(n) = err.read(&mut buf) {
                        if n == 0 {
                            break;
                        }
                        if let Ok(mut s) = keep.lock() {
                            s.push_str(&String::from_utf8_lossy(&buf[..n]));
                            let len = s.len();
                            if len > 4000 {
                                s.drain(..len - 4000);
                            }
                        }
                    }
                })
                .map_err(|e| e.to_string())?;
        }
        let stdin = Arc::new(Mutex::new(stdin));
        let mut server = Self {
            prefix: prefix.into(),
            name: name.into(),
            child: Mutex::new(child),
            stdin: stdin.clone(),
            waiting: waiting.clone(),
            progress: progress.clone(),
            yours: yours.clone(),
            next: AtomicU64::new(1),
            tools: Vec::new(),
            stderr,
        };
        // the reader: answers to their requests, the server's questions
        // (answered here) and progress
        std::thread::Builder::new()
            .name("murmel-hub-out".into())
            .spawn(move || {
                for line in BufReader::new(stdout).lines() {
                    let Ok(line) = line else { break };
                    let Ok(v) = serde_json::from_str::<Value>(&line) else {
                        continue;
                    };
                    let method = v["method"].as_str().unwrap_or_default().to_string();
                    if method.is_empty() {
                        if let Some(id) = v["id"].as_u64()
                            && let Some(tx) = waiting.lock().ok().and_then(|mut w| w.remove(&id))
                        {
                            let _ = tx.send(v);
                        }
                    } else if v.get("id").is_some() {
                        let answer = match method.as_str() {
                            "elicitation/create" => json!({"jsonrpc": "2.0", "id": v["id"],
                                "result": answer_question(&v["params"], yours.load(Ordering::Relaxed))}),
                            "ping" => json!({"jsonrpc": "2.0", "id": v["id"], "result": {}}),
                            "roots/list" => json!({"jsonrpc": "2.0", "id": v["id"], "result": {"roots": []}}),
                            _ => json!({"jsonrpc": "2.0", "id": v["id"],
                                "error": {"code": -32601, "message": format!("MurmelCraft does not answer {method}")}}),
                        };
                        if let Ok(mut w) = stdin.lock()
                            && writeln!(w, "{answer}").and_then(|()| w.flush()).is_err()
                        {
                            return;
                        }
                    } else if method == "notifications/progress" {
                        let p = &v["params"];
                        if let Some(t) = p["progressToken"].as_u64()
                            && let Some(slot) = progress.lock().ok().and_then(|m| m.get(&t).cloned())
                            && let Ok(mut s) = slot.lock()
                        {
                            *s = progress_text(p);
                        }
                    }
                }
                // the server ended: everyone waiting hears it
                if let Ok(mut w) = waiting.lock() {
                    w.clear();
                }
            })
            .map_err(|e| e.to_string())?;
        let init = server.request(
            "initialize",
            json!({
                "protocolVersion": "2025-11-25",
                "capabilities": {"elicitation": {}},
                "clientInfo": {"name": "murmelcraft", "version": env!("CARGO_PKG_VERSION")},
            }),
            Duration::from_secs(20),
        )?;
        let _ = init;
        server.send(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}))?;
        let list = server.request("tools/list", json!({}), Duration::from_secs(20))?;
        let tools = list["tools"].as_array().cloned().unwrap_or_default();
        server.tools = tools;
        Ok(server)
    }

    fn send(&self, v: &Value) -> Result<(), String> {
        let mut w = self
            .stdin
            .lock()
            .map_err(|_| format!("{}: the line is broken", self.name))?;
        writeln!(w, "{v}")
            .and_then(|()| w.flush())
            .map_err(|e| format!("{} does not answer: {e}", self.name))
    }

    fn ended(&self) -> String {
        let tail = self
            .stderr
            .lock()
            .map(|s| s.trim().to_string())
            .unwrap_or_default();
        if tail.is_empty() {
            format!("{} ended", self.name)
        } else {
            format!("{} ended: {tail}", self.name)
        }
    }

    fn request(&self, method: &str, params: Value, wait: Duration) -> Result<Value, String> {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = mpsc::channel();
        if let Ok(mut w) = self.waiting.lock() {
            w.insert(id, tx);
        }
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}))?;
        let v = rx.recv_timeout(wait).map_err(|e| match e {
            mpsc::RecvTimeoutError::Timeout => format!("{} did not answer {method}", self.name),
            mpsc::RecvTimeoutError::Disconnected => self.ended(),
        })?;
        if let Some(e) = v.get("error") {
            return Err(format!(
                "{}: {}",
                self.name,
                e["message"].as_str().unwrap_or("error")
            ));
        }
        Ok(v["result"].clone())
    }

    /// Call a tool (its name without the prefix) and wait for it;
    /// `cancel` stops the wait and tells the server; `progress` gets its
    /// progress messages; `yours`: you allowed it.
    pub fn call(
        &self,
        tool: &str,
        arguments: Value,
        yours: bool,
        cancel: &AtomicBool,
        progress: Arc<Mutex<String>>,
    ) -> Outcome {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = mpsc::channel();
        if let Ok(mut w) = self.waiting.lock() {
            w.insert(id, tx);
        }
        if let Ok(mut p) = self.progress.lock() {
            p.insert(id, progress);
        }
        self.yours.store(yours, Ordering::Relaxed);
        let fail = |m: String| Outcome {
            ok: false,
            result: json!({"error": m}),
            summary: m,
            ..Default::default()
        };
        let sent = self.send(&json!({"jsonrpc": "2.0", "id": id, "method": "tools/call",
            "params": {"name": tool, "arguments": arguments, "_meta": {"progressToken": id}}}));
        let out = match sent {
            Err(m) => fail(m),
            Ok(()) => loop {
                if cancel.load(Ordering::Relaxed) {
                    let _ = self.send(
                        &json!({"jsonrpc": "2.0", "method": "notifications/cancelled",
                        "params": {"requestId": id, "reason": "stopped by the person"}}),
                    );
                    if let Ok(mut w) = self.waiting.lock() {
                        w.remove(&id);
                    }
                    break fail("stopped by the person".into());
                }
                match rx.recv_timeout(Duration::from_millis(100)) {
                    Ok(v) => break outcome(&v),
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                    Err(mpsc::RecvTimeoutError::Disconnected) => break fail(self.ended()),
                }
            },
        };
        self.yours.store(false, Ordering::Relaxed);
        if let Ok(mut p) = self.progress.lock() {
            p.remove(&id);
        }
        out
    }

    /// Whether the process still runs.
    pub fn alive(&self) -> bool {
        self.child
            .lock()
            .map(|mut c| matches!(c.try_wait(), Ok(None)))
            .unwrap_or(false)
    }
}

/// One line of a progress notification.
fn progress_text(p: &Value) -> String {
    let msg = p["message"].as_str().unwrap_or_default();
    match (p["progress"].as_f64(), p["total"].as_f64()) {
        (Some(n), Some(t)) if t > 0.0 => {
            let pct = (100.0 * n / t).round();
            if msg.is_empty() {
                format!("{pct}%")
            } else {
                format!("{pct}% {msg}")
            }
        }
        _ => msg.to_string(),
    }
}

/// The outcome of a `tools/call` answer: the structured result, else the
/// text (as JSON when it is), the pictures, and a short summary.
pub fn outcome(v: &Value) -> Outcome {
    if let Some(e) = v.get("error") {
        let m = e["message"].as_str().unwrap_or("error").to_string();
        return Outcome {
            ok: false,
            result: json!({"error": m}),
            summary: m,
            ..Default::default()
        };
    }
    let r = &v["result"];
    let mut text = String::new();
    let mut images = Vec::new();
    for c in r["content"].as_array().into_iter().flatten() {
        match c["type"].as_str() {
            Some("text") => text.push_str(c["text"].as_str().unwrap_or_default()),
            Some("image") => {
                if let Some(png) = c["data"]
                    .as_str()
                    .and_then(|d| base64::engine::general_purpose::STANDARD.decode(d).ok())
                {
                    images.push(png);
                }
            }
            _ => {}
        }
    }
    let result = if r["structuredContent"].is_object() {
        r["structuredContent"].clone()
    } else {
        serde_json::from_str(&text).unwrap_or_else(|_| json!(text))
    };
    let ok = !r["isError"].as_bool().unwrap_or(false) && result["ok"] != false;
    let first = |v: &Value| {
        v["diagnostics"][0]["message"]
            .as_str()
            .or_else(|| v["error"].as_str())
            .map(str::to_string)
    };
    let summary = if ok {
        "done".to_string()
    } else {
        first(&result).unwrap_or_else(|| {
            text.lines()
                .next()
                .unwrap_or("failed")
                .chars()
                .take(120)
                .collect()
        })
    };
    Outcome {
        ok,
        result,
        summary,
        images,
        ..Default::default()
    }
}

/// The kind of a program's tool: read-only ones look, builds and runs
/// are long jobs, others write (the program keeps them in its folder).
pub fn kind(name: &str, annotations: &Value) -> Kind {
    if annotations["readOnlyHint"] == true {
        return Kind::Look;
    }
    let long = [
        "build", "generate", "run", "start", "solve", "post", "derive", "sweep", "replay",
    ];
    if name.split(['.', '_']).any(|w| long.contains(&w)) {
        Kind::Long
    } else {
        Kind::Write
    }
}

/// The tools of the servers, prefixed, for the chat.
pub fn tool_infos(servers: &[Arc<Server>]) -> Vec<ToolInfo> {
    let mut out = Vec::new();
    for s in servers {
        for t in &s.tools {
            let Some(name) = t["name"].as_str() else {
                continue;
            };
            out.push(ToolInfo {
                name: format!("{}.{name}", s.prefix),
                description: format!(
                    "{}: {}",
                    s.name,
                    t["description"].as_str().unwrap_or_default()
                ),
                schema: t["inputSchema"].clone(),
                kind: Some(kind(name, &t["annotations"])),
                ..Default::default()
            });
        }
    }
    out
}

/// The programs' servers for one project.
#[derive(Default)]
pub struct Hub {
    /// The project they serve.
    pub home: Option<PathBuf>,
    pub servers: Vec<Arc<Server>>,
    /// Why a program did not start, by name.
    pub problems: Vec<String>,
    /// Set to stop the calls under way.
    pub cancel: Arc<AtomicBool>,
}

impl Hub {
    /// Start the programs found for the project `home` (again when the
    /// project changed or one ended); `state` holds their own files.
    pub fn ensure(&mut self, home: &Path, state: &Path) {
        let same = self.home.as_deref() == Some(home);
        if same && self.servers.iter().all(|s| s.alive()) {
            return;
        }
        self.servers.clear();
        self.problems.clear();
        self.home = Some(home.to_path_buf());
        let _ = std::fs::create_dir_all(state);
        for p in programs() {
            let args = server_args(p.prefix, home, state);
            for d in ["meshes", "runs"] {
                let _ = std::fs::create_dir_all(home.join(d));
            }
            match Server::start(p.prefix, p.name, &p.exe, &args, state) {
                Ok(s) => self.servers.push(Arc::new(s)),
                Err(e) => self.problems.push(e),
            }
        }
    }

    /// The server of a prefixed tool and the tool's own name.
    pub fn route(&self, tool: &str) -> Option<(Arc<Server>, String)> {
        let (prefix, rest) = tool.split_once('.')?;
        self.servers
            .iter()
            .find(|s| s.prefix == prefix)
            .map(|s| (s.clone(), rest.to_string()))
    }

    /// Stop every call under way; new calls run again.
    pub fn stop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
        self.cancel = Arc::new(AtomicBool::new(false));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: a program's question is answered yes only for a call
    /// you allowed, with its form filled in the way each program asks
    /// (KoflCraft's approve flag, FoehnCraft's allow-once), and declined
    /// otherwise. Breaks if a program could do more than you allowed.
    #[test]
    fn questions_follow_your_answer() {
        let kofl = json!({"requestedSchema": {"properties": {"approve": {"type": "boolean"}}}});
        let foehn = json!({"requestedSchema": {"properties": {"answer": {"type": "string",
            "enum": ["allow-always", "allow-once", "refuse-once"]}}}});
        assert_eq!(answer_question(&kofl, true)["content"]["approve"], true);
        assert_eq!(
            answer_question(&foehn, true)["content"]["answer"],
            "allow-once"
        );
        assert_eq!(answer_question(&foehn, false)["action"], "decline");
    }

    /// Invariant: tools are named with their program's prefix, read-only
    /// ones look and builds and runs are long jobs; results are read from
    /// the structured content or the text, and a failed envelope fails.
    #[test]
    fn tools_and_results_are_read() {
        assert_eq!(kind("mesh.build", &json!({})), Kind::Long);
        assert_eq!(kind("run.start", &json!({})), Kind::Long);
        assert_eq!(kind("mesh.generate", &json!({})), Kind::Long);
        assert_eq!(
            kind("mesh.inspect", &json!({"readOnlyHint": true})),
            Kind::Look
        );
        assert_eq!(kind("case.write", &json!({})), Kind::Write);
        let ok = outcome(
            &json!({"result": {"content": [{"type": "text", "text": "{\"ok\":true,\"cells\":5}"}]}}),
        );
        assert!(ok.ok);
        assert_eq!(ok.result["cells"], 5);
        let bad = outcome(
            &json!({"result": {"isError": true, "structuredContent": {"ok": false,
            "diagnostics": [{"message": "no case"}]}, "content": []}}),
        );
        assert!(!bad.ok);
        assert_eq!(bad.summary, "no case");
        assert_eq!(
            progress_text(&json!({"progress": 1, "total": 4, "message": "meshing"})),
            "25% meshing"
        );
        assert_eq!(
            server_args("kofl", Path::new("/p"), Path::new("/s"))[4],
            "/p/meshes"
        );
    }
}
