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
use crate::conversation::{Deferred, Outcome};
use crate::policy::{Kind, ToolInfo, real};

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
/// then the PATH and where Kraxn and cargo put them. With `murmel` (the
/// standalone chat window) MurmelCraft's own `murmel` comes first:
/// `MURMEL_CLI`, beside this program, then the same places.
pub fn programs(murmel: bool) -> Vec<Program> {
    let dirs = &[".local/bin", ".cargo/bin", "bin"];
    let mut out = Vec::new();
    if murmel && let Some(exe) = find_murmel(dirs) {
        out.push(Program {
            prefix: "murmel",
            name: "MurmelCraft",
            exe,
        });
    }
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

/// MurmelCraft's command line: `MURMEL_CLI`, the `murmel` beside this
/// program (a release folder or `target/release`), then the PATH.
fn find_murmel(dirs: &[&str]) -> Option<PathBuf> {
    if std::env::var_os("MURMEL_CLI").is_none() {
        let name = if cfg!(windows) {
            "murmel.exe"
        } else {
            "murmel"
        };
        let beside = std::env::current_exe()
            .ok()
            .and_then(|me| me.parent().map(|d| d.join(name)))
            .filter(|p| p.is_file());
        if beside.is_some() {
            return beside;
        }
    }
    find_program("MURMEL_CLI", "murmel", dirs)
}

/// Where an open MurmelCraft window listens for agents (the live bridge,
/// docs/mcp.md): `MURMEL_LIVE_SOCKET`, else `murmelcraft/live.sock` in
/// the per-user temporary folder (macOS) or `XDG_RUNTIME_DIR`. The same
/// rule as `murmel_tools::live::socket_path` (a test there keeps them
/// equal).
pub fn live_socket() -> PathBuf {
    if let Some(p) = std::env::var_os("MURMEL_LIVE_SOCKET") {
        return PathBuf::from(p);
    }
    let dir = if cfg!(target_os = "macos") {
        std::env::var_os("TMPDIR").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from)
    };
    let dir = match dir {
        Some(d) => d.join("murmelcraft"),
        None => {
            let user = std::env::var("USER").unwrap_or_else(|_| "user".into());
            std::env::temp_dir().join(format!("murmelcraft-{user}"))
        }
    };
    dir.join("live.sock")
}

/// Whether a MurmelCraft window answers at [`live_socket`] now.
pub fn window_open() -> bool {
    #[cfg(unix)]
    {
        std::os::unix::net::UnixStream::connect(live_socket()).is_ok()
    }
    #[cfg(not(unix))]
    {
        false
    }
}

/// No limit, as a TOML integer (the largest one).
const NO_LIMIT: i64 = i64::MAX;

/// The policy file the chat first wrote (64 MiB read limit): replaced by
/// today's when it is found unchanged.
const KOFL_POLICY_OLD: &[&str] = &[
    "# KoflCraft's MCP server, as the chat starts it (see docs/chat.md).\n\
     # Its largest file read, in bytes: 64 MiB. Builds over the other\n\
     # limits still ask first. Edit this file to change it; it is written only when missing.\n\
     [limits]\n\
     max_file_bytes = 67108864\n",
];

/// The text of the policy file of KoflCraft's server: no limit on what
/// it reads and takes in (the maintainer, 2026-12-09: a cap on an STL is
/// meaningless for CFD work; KoflCraft's own defaults are 8 MiB per file,
/// 200,000 facets for the patch tools, 20,000 sites). The chat sends the
/// server a file's name, never its bytes, so a large file costs the chat
/// nothing. The size of a build keeps its question (`max_build_cells`,
/// `max_output_bytes`), which the chat shows you.
pub fn kofl_policy_text() -> String {
    format!(
        "# KoflCraft's MCP server, as the chat starts it (see docs/chat.md).\n\
         # No limit on the files it reads (STL, meshes) or on facets, sites and layers:\n\
         # the chat hands it file names, the program reads the files itself.\n\
         # A build over max_build_cells or max_output_bytes (KoflCraft's defaults) still asks first.\n\
         # Edit this file to change it; your edits are kept.\n\
         [limits]\n\
         max_file_bytes = {NO_LIMIT}\n\
         max_patch_facets = {NO_LIMIT}\n\
         max_duct_facets = {NO_LIMIT}\n\
         max_duct_layers = {NO_LIMIT}\n\
         max_sites = {NO_LIMIT}\n"
    )
}

/// Write `kofl-mcp.toml` in `state` when it is missing, or still the
/// file an earlier version wrote (yours is kept); its path.
pub fn write_kofl_policy(state: &Path) -> Result<PathBuf, String> {
    let path = state.join("kofl-mcp.toml");
    let stale = match std::fs::read_to_string(&path) {
        Ok(t) => KOFL_POLICY_OLD.contains(&t.as_str()),
        Err(_) => !path.exists(),
    };
    if stale {
        std::fs::create_dir_all(state).map_err(|e| format!("{}: {e}", state.display()))?;
        std::fs::write(&path, kofl_policy_text())
            .map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(path)
}

/// The arguments of a program's MCP server for the project `home`:
/// MurmelCraft reads and writes in the project (the chat asks before a
/// write outside exports/, meshes/ and runs/) and drives the open window
/// when `live`; KoflCraft writes meshes in `meshes/`, FoehnCraft runs in
/// `runs/`; both read the whole project and run in it. FoehnCraft's
/// action table and journal stay in `state` (outside the project, where
/// no tool can rewrite them).
pub fn server_args(
    prefix: &str,
    home: &Path,
    state: &Path,
    live: bool,
    read: &[PathBuf],
) -> Vec<String> {
    let s = |p: &Path| p.to_string_lossy().to_string();
    // the project, then what you added: read only
    let mut a = vec!["mcp".to_string()];
    if prefix == "murmel" && live {
        a.push("--live".into());
    }
    for r in std::iter::once(home).chain(read.iter().map(PathBuf::as_path)) {
        a.extend(["--read-root".into(), s(r)]);
    }
    match prefix {
        "murmel" => a.extend(["--write-root".into(), s(home)]),
        "kofl" => a.extend([
            "--write-root".into(),
            s(&home.join("meshes")),
            "--policy".into(),
            s(&state.join("kofl-mcp.toml")),
        ]),
        _ => a.extend([
            "--write-root".into(),
            s(&home.join("runs")),
            "--policy".into(),
            s(&state.join("foehn-mcp.toml")),
        ]),
    }
    a
}

/// A running program's MCP server.
pub struct Server {
    pub prefix: String,
    pub name: String,
    /// MurmelCraft only: it drives the open window (else it is headless).
    pub live: bool,
    /// The folders and files beside the project it started with as read
    /// roots.
    pub roots: Vec<PathBuf>,
    /// The project folder: KoflCraft's and FoehnCraft's calls get its
    /// relative paths as absolute ones ([`in_project`]).
    pub home: Option<PathBuf>,
    child: Mutex<Child>,
    stdin: Arc<Mutex<ChildStdin>>,
    /// Requests waiting for their answer, by id.
    waiting: Arc<Mutex<HashMap<u64, Sender<Value>>>>,
    /// Progress messages by progress token.
    progress: Arc<Mutex<HashMap<u64, Arc<Mutex<String>>>>>,
    /// The call last started, when you allowed it (its questions are
    /// answered yes), else 0: a job may run on while others start.
    yours: Arc<AtomicU64>,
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
        let yours = Arc::new(AtomicU64::new(0));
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
            live: false,
            roots: Vec::new(),
            home: None,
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
                                "result": answer_question(&v["params"], yours.load(Ordering::Relaxed) != 0)}),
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
        self.yours
            .store(if yours { id } else { 0 }, Ordering::Relaxed);
        let arguments = match &self.home {
            Some(home) if self.prefix != "murmel" => in_project(arguments, home),
            _ => arguments,
        };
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
        let _ = self
            .yours
            .compare_exchange(id, 0, Ordering::Relaxed, Ordering::Relaxed);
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

/// The tools of the servers, prefixed, for the chat. MurmelCraft's
/// own chat tools are left out (a chat calling chat.send would wait on
/// itself), its kinds and core set are MurmelCraft's.
pub fn tool_infos(servers: &[Arc<Server>]) -> Vec<ToolInfo> {
    servers
        .iter()
        .flat_map(|s| {
            s.tools
                .iter()
                .filter_map(|t| tool_info(&s.prefix, &s.name, t))
        })
        .collect()
}

/// One tool `t` as a program `prefix` (named `program`) listed it, for
/// the chat; none for MurmelCraft's own chat tools.
pub fn tool_info(prefix: &str, program: &str, t: &Value) -> Option<ToolInfo> {
    let name = t["name"].as_str()?;
    let murmel = prefix == "murmel";
    if murmel && name.starts_with("chat.") {
        return None;
    }
    let annotations = &t["annotations"];
    let kind = if murmel && annotations["readOnlyHint"] != true {
        crate::policy::murmel_kind(name).unwrap_or_else(|| kind(name, annotations))
    } else {
        kind(name, annotations)
    };
    Some(ToolInfo {
        name: format!("{prefix}.{name}"),
        description: format!(
            "{program}: {}",
            t["description"].as_str().unwrap_or_default()
        ),
        schema: t["inputSchema"].clone(),
        kind: Some(kind),
        core: murmel && crate::policy::MURMEL_CORE.contains(&name),
        ..Default::default()
    })
}

/// The programs' servers for one project.
#[derive(Default)]
pub struct Hub {
    /// The project they serve.
    pub home: Option<PathBuf>,
    pub servers: Vec<Arc<Server>>,
    /// Why a program did not start, by name.
    pub problems: Vec<String>,
    /// Start MurmelCraft's own server too (the standalone chat window;
    /// MurmelCraft's window runs its tools itself).
    pub murmel: bool,
    /// The folders and files you added, which the servers may read. A
    /// running server keeps the read roots it started with; it starts
    /// again only for a call that names a path it could not read yet
    /// ([`Hub::fresh`]), so a run under way is not ended by a drop.
    pub read: Vec<PathBuf>,
    /// Paths a card let a call read once: the servers may reach them
    /// too; the chat still asks before each such call.
    pub granted: Vec<PathBuf>,
    state: Option<PathBuf>,
}

/// A call's input with its paths relative to the project folder `home`
/// made absolute. The assistants are told that paths are relative to the
/// project (`SYSTEM` of the window and Ratsch), but KoflCraft's server
/// reads a relative path below its first write root (`meshes/`) and
/// FoehnCraft's below its working folder (the programs' own folder), so
/// `manifold.stl` was not found and `case.toml` was outside the read
/// roots. A string counts as such a path when it names something in the
/// project, or holds a `/` and its folder is there (a new output such as
/// `meshes/duct`); words (`auto`), numbers, `key=value` settings and
/// options stay as they are, and so does a bare new name, which the
/// program puts below its write root as before. A new output in a new
/// folder of a write folder (`meshes/fins/pipe.json`) gets its folder:
/// the programs write only into folders that are there.
pub fn in_project(v: Value, home: &Path) -> Value {
    match v {
        Value::String(s) => {
            let rel = Path::new(&s);
            let plain = !s.is_empty()
                && !rel.is_absolute()
                && !s.starts_with('-')
                && !s.contains(['=', '\n']);
            let p = home.join(rel);
            if plain && s.contains('/') {
                make_parent(home, rel);
            }
            let named = p.exists() || (s.contains('/') && p.parent().is_some_and(Path::is_dir));
            if plain && named {
                Value::String(p.to_string_lossy().into_owned())
            } else {
                Value::String(s)
            }
        }
        Value::Array(a) => Value::Array(a.into_iter().map(|x| in_project(x, home)).collect()),
        Value::Object(o) => Value::Object(
            o.into_iter()
                .map(|(k, x)| (k, in_project(x, home)))
                .collect(),
        ),
        other => other,
    }
}

/// Make the folder of the new file `rel` when it lies in a write folder of
/// the project, also by the links on the way.
fn make_parent(home: &Path, rel: &Path) {
    let parts: Option<Vec<&std::ffi::OsStr>> = rel
        .components()
        .map(|c| match c {
            std::path::Component::Normal(n) => Some(n),
            _ => None,
        })
        .collect();
    let Some(up) = home.join(rel).parent().map(Path::to_path_buf) else {
        return;
    };
    if let Some(first) = parts.as_ref().and_then(|p| p.first())
        && crate::policy::WRITE_FOLDERS.iter().any(|f| first == f)
        && real(&up).starts_with(real(&home.join(first)))
    {
        let _ = std::fs::create_dir_all(up);
    }
}

/// The absolute paths named anywhere in a call's input.
fn paths_in(v: &Value, out: &mut Vec<PathBuf>) {
    match v {
        Value::String(s) if Path::new(s).is_absolute() => out.push(PathBuf::from(s)),
        Value::Array(a) => a.iter().for_each(|x| paths_in(x, out)),
        Value::Object(o) => o.values().for_each(|x| paths_in(x, out)),
        _ => {}
    }
}

/// Whether a server that started with the read roots `has` must start
/// again for a call with `input`: the call names a path outside the
/// project and its roots that the roots `wanted` now cover.
pub fn lacks(has: &[PathBuf], home: &Path, wanted: &[PathBuf], input: &Value) -> bool {
    let mut paths = Vec::new();
    paths_in(input, &mut paths);
    paths.iter().any(|p| {
        !p.starts_with(home)
            && !has.iter().any(|r| p.starts_with(r))
            && wanted.iter().any(|r| p.starts_with(r))
    })
}

impl Hub {
    /// Start the programs found for the project `home` that are not
    /// running (all again when the project changed); `state` holds their
    /// own files. MurmelCraft's server starts again when a window opened
    /// or closed since, so it drives the window whenever one is open.
    pub fn ensure(&mut self, home: &Path, state: &Path) {
        if self.home.as_deref() != Some(home) {
            self.servers.clear();
            self.granted.clear();
            self.home = Some(home.to_path_buf());
        }
        self.state = Some(state.to_path_buf());
        let wanted = self.wanted();
        let live = self.murmel && window_open();
        self.servers
            .retain(|s| s.alive() && (s.prefix != "murmel" || s.live == live));
        self.problems.clear();
        let _ = std::fs::create_dir_all(state);
        if let Err(e) = write_kofl_policy(state) {
            self.problems.push(e);
        }
        let found = programs(self.murmel);
        for p in &found {
            if self.servers.iter().any(|s| s.prefix == p.prefix) {
                continue;
            }
            let args = server_args(p.prefix, home, state, live, &wanted);
            for d in ["meshes", "runs"] {
                let _ = std::fs::create_dir_all(home.join(d));
            }
            // In the project folder: FoehnCraft takes a case's relative
            // paths (its output directory) from the folder it runs in, so
            // `runs/duct` of a case was outside its write roots (MCP003)
            // while it ran in `state`; its action table and journal stay
            // in `state` all the same (`--policy`).
            match Server::start(p.prefix, p.name, &p.exe, &args, home) {
                Ok(mut s) => {
                    s.live = p.prefix == "murmel" && live;
                    s.roots.clone_from(&wanted);
                    s.home = Some(home.to_path_buf());
                    self.servers.push(Arc::new(s));
                }
                Err(e) => self.problems.push(e),
            }
        }
        // in the order of the programs: MurmelCraft, KoflCraft, FoehnCraft
        let at = |prefix: &str| found.iter().position(|p| p.prefix == prefix);
        self.servers.sort_by_key(|s| at(&s.prefix));
    }

    /// What the servers may read beside the project: your list and what
    /// a card granted.
    fn wanted(&self) -> Vec<PathBuf> {
        let mut w = self.read.clone();
        for g in &self.granted {
            if !w.iter().any(|r| g.starts_with(r)) {
                w.push(g.clone());
            }
        }
        w
    }

    /// A card let a call read `paths`.
    pub fn grant(&mut self, paths: &[PathBuf]) {
        for p in paths {
            if !self.granted.contains(p) {
                self.granted.push(p.clone());
            }
        }
    }

    /// Before a call of `tool` with `input`: start its program again when
    /// the call names a path the program may read now but could not when
    /// it started (you added a folder since, or allowed the path on a
    /// card). Other programs, and calls that stay in what the program
    /// reads already, leave it running.
    pub fn fresh(&mut self, tool: &str, input: &Value) {
        let (Some(home), Some(state)) = (self.home.clone(), self.state.clone()) else {
            return;
        };
        let Some((prefix, _)) = tool.split_once('.') else {
            return;
        };
        let wanted = self.wanted();
        let stale = self
            .servers
            .iter()
            .any(|s| s.prefix == prefix && lacks(&s.roots, &home, &wanted, input));
        if stale {
            self.servers.retain(|s| s.prefix != prefix);
            self.ensure(&home, &state);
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

    /// Start a program's tool on a thread of its own; none when no
    /// program has it.
    pub fn call_later(&mut self, tool: &str, input: &Value, yours: bool) -> Option<Deferred> {
        self.fresh(tool, input);
        let (server, name) = self.route(tool)?;
        let (tx, rx) = mpsc::channel();
        let progress = Arc::new(Mutex::new(String::new()));
        let cancel = Arc::new(AtomicBool::new(false));
        let (p, c, input) = (progress.clone(), cancel.clone(), input.clone());
        std::thread::Builder::new()
            .name("murmel-hub-call".into())
            .spawn(move || {
                let _ = tx.send(server.call(&name, input, yours, &c, p));
            })
            .ok()?;
        Some(Deferred {
            outcome: rx,
            progress,
            cancel,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: the paths of a KoflCraft or FoehnCraft call that are
    /// relative to the project folder reach the program as absolute
    /// paths in the project, while words, numbers, settings and bare new
    /// names stay as they are. Breaks when `manifold.stl` goes to KoflCraft
    /// as it is (it looked in `meshes/manifold.stl`, IO003) or a case
    /// file to FoehnCraft (outside its read roots), what Ratsch's README
    /// picture found on 2026-12-21; no other test sends a relative path
    /// through the hub.
    #[test]
    fn relative_paths_of_a_call_are_made_absolute_in_the_project() {
        let home = std::env::temp_dir().join(format!("murmel-hub-paths-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join("meshes")).unwrap();
        std::fs::write(home.join("duct.stl"), b"solid").unwrap();
        std::fs::write(home.join("case.toml"), b"").unwrap();
        let at = |p: &str| home.join(p).to_string_lossy().into_owned();
        let input = json!({
            "geometry": "duct.stl",
            "output": "meshes/duct",
            "case": "case.toml",
            "mesher": "auto",
            "name": "duct2",
            "set": ["solver.max_iterations=10"],
            "layers": 3,
            "absolute": "/elsewhere/a.stl",
            "parts": [{"file": "duct.stl"}],
        });
        let out = in_project(input, &home);
        assert_eq!(out["geometry"], json!(at("duct.stl")));
        assert_eq!(out["output"], json!(at("meshes/duct")));
        assert_eq!(out["case"], json!(at("case.toml")));
        assert_eq!(out["parts"][0]["file"], json!(at("duct.stl")));
        assert_eq!(out["mesher"], json!("auto"));
        assert_eq!(out["name"], json!("duct2"));
        assert_eq!(out["set"], json!(["solver.max_iterations=10"]));
        assert_eq!(out["layers"], json!(3));
        assert_eq!(out["absolute"], json!("/elsewhere/a.stl"));
        // a new folder in a write folder is made, no other
        for (p, there) in [
            ("meshes/fins/a/pipe.json", true),
            ("notes/pipe.json", false),
            ("meshes/../far/pipe.json", false),
        ] {
            let out = in_project(json!(p), &home);
            assert_eq!(out == json!(at(p)), there, "{out}");
            assert_eq!(home.join(p).parent().unwrap().is_dir(), there, "{p}");
        }
        #[cfg(unix)]
        {
            let far = home.with_extension("far");
            std::fs::create_dir_all(&far).unwrap();
            std::os::unix::fs::symlink(&far, home.join("meshes/out")).unwrap();
            in_project(json!("meshes/out/new/pipe.json"), &home);
            assert!(!far.join("new").exists(), "a link leads out");
            let _ = std::fs::remove_dir_all(&far);
        }
        let _ = std::fs::remove_dir_all(&home);
    }

    /// Invariant: a running program starts again only for a call that
    /// names a path it could not read when it started and may read now;
    /// calls in the project, in its own roots, or outside everything
    /// leave it running. Breaks when a dropped folder ends a solver run
    /// under way (every change of the list restarted all programs), or
    /// when a program never learns of a folder added after it started.
    #[test]
    fn a_program_starts_again_only_for_a_path_it_lacks() {
        let home = Path::new("/p");
        let has = [PathBuf::from("/cad")];
        let wanted = [PathBuf::from("/cad"), PathBuf::from("/new")];
        let call = |v: Value| lacks(&has, home, &wanted, &v);
        assert!(!call(json!({"path": "/p/meshes/a"})));
        assert!(!call(json!({"path": "/cad/a.stl", "layers": 3})));
        assert!(!call(json!({"path": "relative.stl"})));
        assert!(!call(json!({"path": "/nowhere/a.stl"})));
        assert!(call(json!({"path": "/new/a.stl"})));
        assert!(call(json!({"parts": [{"file": "/new/sub/b.stl"}]})));
    }

    /// Invariant: KoflCraft's policy file is written when missing, the
    /// file an earlier version wrote (64 MiB) is replaced, and a file you
    /// edited is kept. Breaks when an update leaves the old read limit in
    /// place on a machine that ran the chat before, or overwrites yours.
    #[test]
    fn the_old_kofl_policy_file_is_replaced_and_yours_is_kept() {
        let d = std::env::temp_dir().join(format!("murmel-chat-policy-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let path = write_kofl_policy(&d).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), kofl_policy_text());
        std::fs::write(&path, KOFL_POLICY_OLD[0]).unwrap();
        write_kofl_policy(&d).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), kofl_policy_text());
        let mine = "[limits]\nmax_file_bytes = 1000\n";
        std::fs::write(&path, mine).unwrap();
        write_kofl_policy(&d).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), mine);
        let _ = std::fs::remove_dir_all(&d);
    }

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

    /// Invariant: MurmelCraft's tools seen through its server (the
    /// standalone window) keep MurmelCraft's kinds and core set, and its
    /// chat tools are not offered; its server drives the window only when
    /// one is open. Breaks if the standalone chat could call chat.send on
    /// itself or ran settings changes without asking.
    #[test]
    fn murmelcraft_tools_through_its_server() {
        let t = |name: &str, ro: bool| {
            json!({"name": name, "description": "d",
            "inputSchema": {"type": "object"}, "annotations": {"readOnlyHint": ro}})
        };
        assert!(tool_info("murmel", "MurmelCraft", &t("chat.send", false)).is_none());
        let set = tool_info("murmel", "MurmelCraft", &t("settings.set_theme", false)).unwrap();
        assert_eq!(set.kind, Some(Kind::Overwrite));
        assert_eq!(set.name, "murmel.settings.set_theme");
        let fit = tool_info("murmel", "MurmelCraft", &t("view.fit", false)).unwrap();
        assert_eq!(fit.kind, Some(Kind::Write));
        assert!(fit.core);
        let info = tool_info("murmel", "MurmelCraft", &t("mesh.info", true)).unwrap();
        assert_eq!(info.kind, Some(Kind::Look));
        // the same names elsewhere are no MurmelCraft core tools
        assert!(
            !tool_info("kofl", "KoflCraft", &t("mesh.info", true))
                .unwrap()
                .core
        );
        let home = Path::new("/p");
        assert_eq!(
            server_args("murmel", home, Path::new("/s"), true, &[]),
            ["mcp", "--live", "--read-root", "/p", "--write-root", "/p"]
        );
        assert_eq!(
            server_args("murmel", home, Path::new("/s"), false, &[]),
            ["mcp", "--read-root", "/p", "--write-root", "/p"]
        );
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
            server_args("kofl", Path::new("/p"), Path::new("/s"), false, &[])[4],
            "/p/meshes"
        );
        // KoflCraft reads the policy file, which lifts its 8 MiB read
        // limit (an STL for a real case is hundreds of megabytes)
        assert_eq!(
            server_args("kofl", Path::new("/p"), Path::new("/s"), false, &[])[5],
            "--policy"
        );
        assert!(kofl_policy_text().contains("max_file_bytes = 9223372036854775807"));
        // what you added is read only: more read roots, the same write root
        let more = [PathBuf::from("/d"), PathBuf::from("/e")];
        let a = server_args("kofl", Path::new("/p"), Path::new("/s"), false, &more);
        assert_eq!(
            a[..7],
            [
                "mcp",
                "--read-root",
                "/p",
                "--read-root",
                "/d",
                "--read-root",
                "/e"
            ]
        );
        assert_eq!(a[7], "--write-root");
        assert_eq!(a[8], "/p/meshes");
    }
}
