//! Python scripts run by the chat (the maintainer's cards of 2026-12-23):
//!
//! - The chat's own tools, the same for every assistant, in
//!   MurmelCraft's window and in Ratsch.
//! - Scripts only, files in the project, never a shell line. Every script
//!   asks with its text on the card; where there is a fence, "allow in
//!   this chat" lets the later ones of that chat run.
//! - The script runs in the fence ([`crate::fence`]): it reads the project and
//!   the folders you added, writes in the project's write folders, and
//!   has no network. It sees none of your environment variables, where
//!   keys live.
//! - Your own Python: the one you chose, else the project's `.venv`, else
//!   the first one found. Nothing is downloaded. A missing package is
//!   named with the command that installs it; installing is a call of its
//!   own that always asks.

use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant, SystemTime};

use serde_json::{Value, json};

use crate::conversation::{Deferred, Outcome};
use crate::fence::{Fence, Reach, fence};
use crate::files::{self, EARLIER};
use crate::policy::{Judged, Kind, Place, Roots, ToolInfo, WRITE_FOLDERS, real};

pub const RUN: &str = "python.run";
pub const INFO: &str = "python.info";
pub const INSTALL: &str = "python.install";

/// The project's own environment, made by [`INSTALL`] when your Python
/// takes no packages (Homebrew's, Debian's).
pub const VENV: &str = ".venv";

/// The most characters of a script's output the assistant gets.
pub const MAX_OUTPUT: usize = 20_000;
/// The most of the output that is kept while it runs, in bytes.
const KEEP_BYTES: usize = 400_000;
/// The most new files a result names.
const MAX_MADE: usize = 40;

/// What the assistant is told.
pub const NOTE: &str = "You can run Python scripts: write one with files.write into scripts/, \
then call python.run. It runs in the project folder with the person's own Python, reads the \
project, writes only in exports/, meshes/, runs/, scripts/ and cases/, and has no network and no \
shell. Ask python.info which Python and packages there are before you rely on one; \
python.install installs packages and always asks. Print what you need to see; errors come back \
to you, so correct the script and run it again. Run KoflCraft and FoehnCraft with their own \
tools, never from a script.";

pub fn is_own(tool: &str) -> bool {
    matches!(tool, RUN | INFO | INSTALL)
}

pub fn tools() -> Vec<ToolInfo> {
    let tool =
        |name: &str, description: &str, kind: Kind, props: Value, required: &[&str]| ToolInfo {
            name: name.into(),
            description: description.into(),
            schema: json!({
                "type": "object",
                "properties": props,
                "required": required,
                "additionalProperties": false,
            }),
            kind: Some(kind),
            core: true,
            ..Default::default()
        };
    let words = json!({"type": "array", "items": {"type": "string"}});
    vec![
        tool(
            RUN,
            "Run a Python script of the project (script, a .py file; a bare name is taken from \
             scripts/) with args, in the project folder. Gives back what it printed, its exit \
             code and the files it made. The person sees the script and allows it.",
            Kind::Python,
            json!({"script": {"type": "string"}, "args": words}),
            &["script"],
        ),
        tool(
            INFO,
            "Which Python runs the scripts, its version, and which of modules (import names) it \
             has.",
            Kind::Look,
            json!({"modules": words}),
            &[],
        ),
        tool(
            INSTALL,
            "Install packages (names on PyPI, with a version if needed: build123d, \
             numpy==2.1) for the Python that runs the scripts. Always asks the person.",
            Kind::Python,
            json!({"packages": words}),
            &["packages"],
        ),
    ]
}

// ---- judging ---------------------------------------------------------------

/// Judge a call: what the card shows is what will run.
pub fn judge(tool: &str, input: &Value, roots: &Roots, chosen: &str) -> Judged {
    let refuse = |why: String| Judged {
        kind: Kind::Outside,
        why,
        input: input.clone(),
        ask_read: Vec::new(),
    };
    let (kind, why, input) = match tool {
        INFO => (
            Kind::Look,
            "it looks which Python there is".into(),
            input.clone(),
        ),
        INSTALL => {
            let names = strings(&input["packages"]);
            if names.is_empty() {
                return refuse("it names no package".into());
            }
            if let Some(bad) = names.iter().find(|n| !is_package(n)) {
                return refuse(format!("{bad} is not the name of a package on PyPI"));
            }
            let Some(home) = &roots.home else {
                return refuse("no project folder yet".into());
            };
            let steps = match find(chosen, roots) {
                Ok(p) => install_steps(&p, home, &names),
                Err(e) => return refuse(e),
            };
            let lines: Vec<String> = steps.iter().map(|s| line(s)).collect();
            (
                Kind::Python,
                "it downloads packages from PyPI and installs them".into(),
                json!({"packages": names, "commands": lines}),
            )
        }
        _ => {
            let named = input["script"].as_str().unwrap_or_default();
            let path = match script_path(named, roots) {
                Ok(p) => p,
                Err(e) => return refuse(e),
            };
            let shown = match shown(&path, roots) {
                Ok(s) => s,
                Err(e) => return refuse(e),
            };
            let n = shown[0]["text"]
                .as_str()
                .unwrap_or_default()
                .lines()
                .count();
            let mut why = format!(
                "it runs {} ({n} lines)",
                shown[0]["path"].as_str().unwrap_or(named)
            );
            if shown.len() > 1 {
                let more: Vec<&str> = shown[1..]
                    .iter()
                    .filter_map(|f| f["path"].as_str())
                    .collect();
                why.push_str(&format!(", which uses {}", more.join(", ")));
            }
            if fence().is_none() {
                // nothing holds it: name what else it could load unseen
                let more = beside(&path, &shown);
                if !more.is_empty() {
                    why.push_str(&format!(
                        ". Python can also load the other files beside it: {}",
                        more.join(", ")
                    ));
                }
            }
            (
                Kind::Python,
                why,
                json!({
                    "script": path,
                    "args": strings(&input["args"]),
                    "files": shown,
                    "fenced": fence().is_some(),
                }),
            )
        }
    };
    Judged {
        kind,
        why,
        input,
        ask_read: Vec::new(),
    }
}

/// Whether "allow in this chat" is offered for the call: scripts that
/// run in the fence. An install and an unfenced script ask each time.
pub fn may_allow(tool: &str, input: &Value) -> bool {
    tool == RUN && input["fenced"] == true
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default()
}

/// A package's name on PyPI, with extras and versions, and nothing pip
/// would take for an option, a file or an address.
fn is_package(s: &str) -> bool {
    let name = s.split(['[', '=', '<', '>', '~', '!']).next().unwrap_or("");
    name.starts_with(|c: char| c.is_ascii_alphanumeric())
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_.[],=<>~!*+".contains(c))
        && !Path::new(name)
            .extension()
            .is_some_and(|e| ["whl", "zip", "gz", "txt", "toml"].iter().any(|x| e == *x))
}

/// The script a call names: a `.py` file of the project, its real path.
fn script_path(named: &str, roots: &Roots) -> Result<PathBuf, String> {
    let bare = !named.is_empty() && Path::new(named).components().count() == 1;
    let p = match (&roots.home, bare) {
        (Some(h), true) if !h.join(named).is_file() => format!("scripts/{named}"),
        _ => named.to_string(),
    };
    let abs = match roots.read(&p) {
        Place::Inside(p) => p,
        Place::Elsewhere(p, _) => {
            return Err(format!(
                "{} is outside the project; write a copy into scripts/",
                p.display()
            ));
        }
        Place::Outside(why) => return Err(why),
    };
    if abs.extension().is_none_or(|e| e != "py") {
        return Err(format!("{named} is no .py file"));
    }
    if !abs.is_file() {
        return Err(format!(
            "{p} does not exist; write it first with {}",
            files::WRITE
        ));
    }
    Ok(abs)
}

/// The script and the files beside it that it imports, with their text.
fn shown(script: &Path, roots: &Roots) -> Result<Vec<Value>, String> {
    let dir = script.parent().unwrap_or(Path::new("."));
    let mut todo = vec![script.to_path_buf()];
    let mut out: Vec<Value> = Vec::new();
    let mut seen = Vec::new();
    while let Some(p) = todo.pop() {
        if seen.contains(&p) {
            continue;
        }
        let o = files::text(&p, roots)?;
        for m in imports(&o) {
            for q in [
                dir.join(format!("{m}.py")),
                dir.join(&m).join("__init__.py"),
            ] {
                if q.is_file() {
                    todo.push(q);
                }
            }
        }
        out.push(json!({"path": files::shown(&p, roots), "text": o}));
        seen.push(p);
    }
    Ok(out)
}

/// The Python files beside a script that the card does not show.
fn beside(script: &Path, shown: &[Value]) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(script.parent().unwrap_or(Path::new(".")))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".py"))
        .filter(|n| {
            !shown
                .iter()
                .any(|f| f["path"].as_str().is_some_and(|p| p.ends_with(n.as_str())))
        })
        .collect();
    v.sort();
    v
}

/// The modules a script names in its import lines.
fn imports(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for l in text.lines().map(str::trim_start) {
        let names = if let Some(r) = l.strip_prefix("import ") {
            r.split(',').collect::<Vec<_>>()
        } else if let Some(r) = l.strip_prefix("from ") {
            vec![r.split(" import").next().unwrap_or("")]
        } else {
            continue;
        };
        for n in names {
            let top: String = n
                .trim()
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            if !top.is_empty() && !out.contains(&top) {
                out.push(top);
            }
        }
    }
    out
}

// ---- your Python -----------------------------------------------------------

/// A Python found on this computer.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Python {
    pub exe: PathBuf,
    pub version: String,
    /// The folders it needs to read.
    pub dirs: Vec<PathBuf>,
    /// Where `pip install --user` puts packages.
    pub user_base: Option<PathBuf>,
    /// It takes no packages (PEP 668: Homebrew's, Debian's).
    pub managed: bool,
    pub venv: bool,
}

/// What a Python says about itself.
const ASK: &str = "\
import sys, json, os, site, sysconfig
marker = os.path.join(sysconfig.get_path('stdlib'), 'EXTERNALLY-MANAGED')
venv = sys.prefix != sys.base_prefix
print(json.dumps({
    'version': '.'.join(map(str, sys.version_info[:3])),
    'dirs': [sys.prefix, sys.base_prefix, sys.exec_prefix, sys.base_exec_prefix]
        + [p for p in sys.path if p],
    'user_base': site.getuserbase(),
    'managed': os.path.exists(marker) and not venv,
    'venv': venv,
}))";

/// The Pythons to try, best first: the one you chose, the project's own,
/// those on the `PATH`, and the usual folders (a program started from the
/// Dock has a short `PATH`).
fn candidates(chosen: &str, roots: &Roots) -> Vec<PathBuf> {
    let mut v = Vec::new();
    if !chosen.is_empty() {
        return vec![chosen.into()];
    }
    if let Some(h) = &roots.home {
        v.push(venv_python(&h.join(VENV)));
    }
    let names: &[&str] = if cfg!(windows) {
        &["python.exe", "python3.exe"]
    } else {
        &["python3", "python"]
    };
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).collect())
        .unwrap_or_default();
    if !cfg!(windows) {
        dirs.extend(
            [
                "/opt/homebrew/bin",
                "/usr/local/bin",
                "/Library/Frameworks/Python.framework/Versions/Current/bin",
            ]
            .map(PathBuf::from),
        );
        if let Some(h) = home_dir() {
            for d in [
                ".pyenv/shims",
                "miniforge3/bin",
                "miniconda3/bin",
                "anaconda3/bin",
                ".local/bin",
            ] {
                dirs.push(h.join(d));
            }
        }
        dirs.push("/usr/bin".into());
    }
    for d in dirs {
        for n in names {
            let p = d.join(n);
            // macOS puts a stand-in at /usr/bin/python3 that opens an
            // installer; Windows one that opens its store
            let stand_in = (cfg!(target_os = "macos")
                && d == Path::new("/usr/bin")
                && !Path::new("/Library/Developer/CommandLineTools/usr/bin/python3").exists())
                || d.ends_with("WindowsApps");
            if !stand_in && !v.contains(&p) {
                v.push(p);
            }
        }
    }
    v
}

fn home_dir() -> Option<PathBuf> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from)
}

fn venv_python(venv: &Path) -> PathBuf {
    if cfg!(windows) {
        venv.join("Scripts/python.exe")
    } else {
        venv.join("bin/python")
    }
}

/// The Python that runs the scripts; an error that says what to do.
pub fn find(chosen: &str, roots: &Roots) -> Result<Python, String> {
    static KNOWN: Mutex<Option<HashMap<PathBuf, Python>>> = Mutex::new(None);
    let mut problem = String::new();
    for exe in candidates(chosen, roots) {
        if !exe.is_file() {
            if !chosen.is_empty() {
                problem = format!("{chosen} does not exist");
            }
            continue;
        }
        if let Ok(k) = KNOWN.lock()
            && let Some(p) = k.as_ref().and_then(|k| k.get(&exe))
        {
            return Ok(p.clone());
        }
        match ask(&exe) {
            Ok(p) => {
                if let Ok(mut k) = KNOWN.lock() {
                    k.get_or_insert_default().insert(exe, p.clone());
                }
                return Ok(p);
            }
            Err(e) => problem = format!("{}: {e}", exe.display()),
        }
    }
    Err(if problem.is_empty() {
        "no Python was found; install Python 3 (python.org, Homebrew or your system's packages), \
         or choose yours in Chat settings"
            .into()
    } else {
        format!("no Python that runs was found ({problem}); choose yours in Chat settings")
    })
}

/// Ask `exe` about itself, fenced, because a project may bring its own.
fn ask(exe: &Path) -> Result<Python, String> {
    let scratch = Scratch::new()?;
    let reach = Reach {
        cwd: scratch.0.clone(),
        // the fence empties /tmp, where a project's .venv may lie
        read: exe
            .parent()
            .and_then(Path::parent)
            .filter(|d| d.parent().is_some())
            .map(Path::to_path_buf)
            .into_iter()
            .collect(),
        write: vec![scratch.0.clone()],
        read_all: true,
        ..Default::default()
    };
    let mut c = command(fence(), exe, &reach);
    c.args(["-c", ASK]);
    clean(&mut c, exe, &scratch.0, None);
    let out = finish_within(c, Duration::from_secs(20))?;
    let v: Value = serde_json::from_str(out.trim()).map_err(|_| "it gave no answer".to_string())?;
    let version = v["version"].as_str().unwrap_or_default().to_string();
    if !version.starts_with("3.") {
        return Err(format!("Python {version} is too old"));
    }
    let mut dirs: Vec<PathBuf> = strings(&v["dirs"]).iter().map(PathBuf::from).collect();
    // a venv's python is a link to the real one, whose folder it needs
    if let Ok(r) = exe.canonicalize()
        && let Some(d) = r.parent()
    {
        dirs.push(d.to_path_buf());
    }
    if let Some(d) = exe.parent() {
        dirs.push(d.to_path_buf());
    }
    let mut kept: Vec<PathBuf> = Vec::new();
    for d in dirs {
        // never the whole disk or your whole home folder
        let real = d.canonicalize().unwrap_or_else(|_| d.clone());
        if real.parent().is_none() || Some(&real) == home_dir().as_ref() {
            continue;
        }
        for p in [d, real] {
            if p.exists() && !kept.contains(&p) {
                kept.push(p);
            }
        }
    }
    let user_base = v["user_base"].as_str().map(PathBuf::from);
    Ok(Python {
        exe: exe.into(),
        version,
        dirs: kept,
        user_base,
        managed: v["managed"] == true,
        venv: v["venv"] == true,
    })
}

// ---- running ---------------------------------------------------------------

/// A folder for a run's temporary files, removed with it.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Result<Self, String> {
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let base = std::env::temp_dir();
        let base = base.canonicalize().unwrap_or(base);
        for _ in 0..1000 {
            let n = N.fetch_add(1, Ordering::Relaxed);
            let d = base.join(format!("murmel-python-{}-{n}", std::process::id()));
            // made anew, never one that is there already
            match std::fs::create_dir(&d) {
                Ok(()) => return Ok(Self(d)),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(e) => return Err(format!("{}: {e}", d.display())),
            }
        }
        Err("no room for temporary files".into())
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn command(fence: Option<&Fence>, exe: &Path, reach: &Reach) -> Command {
    match fence {
        Some(f) => f.command(exe, reach),
        None => {
            let mut c = Command::new(exe);
            c.current_dir(&reach.cwd);
            c
        }
    }
}

/// None of your environment reaches the script, only what a program
/// needs to run: keys and tokens live there.
fn clean(c: &mut Command, exe: &Path, scratch: &Path, user_base: Option<&Path>) {
    c.env_clear();
    for k in [
        "LANG",
        "LC_ALL",
        "TZ",
        "SystemRoot",
        "SYSTEMDRIVE",
        "NUMBER_OF_PROCESSORS",
    ] {
        if let Some(v) = std::env::var_os(k) {
            c.env(k, v);
        }
    }
    let mut path: Vec<PathBuf> = exe.parent().map(Path::to_path_buf).into_iter().collect();
    if cfg!(windows) {
        if let Some(r) = std::env::var_os("SystemRoot") {
            path.push(Path::new(&r).join("System32"));
        }
    } else {
        path.extend(["/usr/bin", "/bin", "/usr/sbin", "/sbin"].map(PathBuf::from));
    }
    if let Ok(p) = std::env::join_paths(path) {
        c.env("PATH", p);
    }
    for k in [
        "HOME",
        "USERPROFILE",
        "TMPDIR",
        "TEMP",
        "TMP",
        "MPLCONFIGDIR",
        "XDG_CACHE_HOME",
    ] {
        c.env(k, scratch);
    }
    if let Some(u) = user_base {
        c.env("PYTHONUSERBASE", u);
    }
    c.env("PYTHONUNBUFFERED", "1")
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .env("PYTHONUTF8", "1")
        .env("MPLBACKEND", "Agg");
}

/// Run `c` to its end, at most `limit`; what it printed.
fn finish_within(c: Command, limit: Duration) -> Result<String, String> {
    let stop = Arc::new(AtomicBool::new(false));
    let end = Instant::now() + limit;
    let r = watch(c, &|_| {}, &|| {
        stop.load(Ordering::Relaxed) || Instant::now() > end
    })?;
    match r.code {
        Some(0) => Ok(r.output),
        Some(n) => Err(format!("it ended with code {n}: {}", last_line(&r.output))),
        None => Err("it did not end".into()),
    }
}

/// What a program printed, with one kind of line end on every system.
fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).replace("\r\n", "\n")
}

/// How a program ended.
struct Ended {
    /// None: stopped or killed.
    code: Option<i32>,
    output: String,
}

/// Run `c` and gather what it prints; `heard` gets it as it grows and
/// `stop` is asked whether to end it, with all it started.
fn watch(mut c: Command, heard: &dyn Fn(&str), stop: &dyn Fn() -> bool) -> Result<Ended, String> {
    c.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut c, 0);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000); // no console
    let mut child = c.spawn().map_err(|e| format!("it could not start: {e}"))?;
    let (tx, rx) = mpsc::channel::<Vec<u8>>();
    let pipes: [Option<Box<dyn Read + Send>>; 2] = [
        child.stdout.take().map(|p| Box::new(p) as _),
        child.stderr.take().map(|p| Box::new(p) as _),
    ];
    for mut p in pipes.into_iter().flatten() {
        let tx = tx.clone();
        std::thread::spawn(move || {
            let mut b = [0u8; 8192];
            while let Ok(n) = p.read(&mut b) {
                if n == 0 || tx.send(b[..n].to_vec()).is_err() {
                    break;
                }
            }
        });
    }
    drop(tx);
    let mut bytes: Vec<u8> = Vec::new();
    let mut code = None;
    let mut ended: Option<Instant> = None;
    loop {
        let mut news = false;
        let closed = match rx.recv_timeout(Duration::from_millis(100)) {
            Ok(b) => {
                bytes.extend(b);
                while let Ok(b) = rx.try_recv() {
                    bytes.extend(b);
                }
                if bytes.len() > KEEP_BYTES {
                    bytes.drain(..bytes.len() - KEEP_BYTES / 2);
                }
                news = true;
                false
            }
            Err(mpsc::RecvTimeoutError::Timeout) => false,
            Err(mpsc::RecvTimeoutError::Disconnected) => true,
        };
        if news {
            heard(&text(&bytes));
        }
        if ended.is_none() {
            if stop() {
                kill(&mut child);
                let _ = child.wait();
                break;
            }
            if let Ok(Some(s)) = child.try_wait() {
                code = Some(s.code().unwrap_or(-1));
                ended = Some(Instant::now());
            }
        }
        // a process it left behind may hold the pipes open: wait a little
        // for the rest of the output, then end that too
        if let Some(t) = ended
            && (closed || t.elapsed() > Duration::from_secs(1))
        {
            if !closed {
                kill(&mut child);
            }
            break;
        }
        if closed && ended.is_none() {
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    Ok(Ended {
        code,
        output: text(&bytes),
    })
}

/// End `child` and all it started.
fn kill(child: &mut std::process::Child) {
    let id = child.id();
    let quiet = |c: &mut Command| {
        let _ = c
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    };
    if cfg!(windows) {
        quiet(Command::new("taskkill").args(["/T", "/F", "/PID", &id.to_string()]));
    } else {
        // its own process group (see `watch`)
        quiet(Command::new("/bin/kill").args(["-KILL", "--", &format!("-{id}")]));
    }
    let _ = child.kill();
}

pub(crate) fn last_line(s: &str) -> &str {
    s.lines()
        .rev()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("")
        .trim()
}

/// The end of a long text, whole lines.
pub fn tail(s: &str, max: usize) -> String {
    let n = s.chars().count();
    if n <= max {
        return s.into();
    }
    let t: String = s.chars().skip(n - max).collect();
    let t = t.split_once('\n').map_or(t.as_str(), |(_, r)| r);
    format!("… (the start is left out)\n{t}")
}

/// Start a call already judged and allowed, on a thread of its own;
/// its `cancel` ends it with all it started.
pub fn call_later(tool: &str, input: &Value, roots: &Roots, chosen: &str) -> Deferred {
    let (tx, rx) = mpsc::channel();
    let progress = Arc::new(Mutex::new(String::new()));
    let p = progress.clone();
    let cancel = Arc::new(AtomicBool::new(false));
    let stop = cancel.clone();
    let (tool, input, roots, chosen) = (
        tool.to_string(),
        input.clone(),
        roots.clone(),
        chosen.to_string(),
    );
    std::thread::spawn(move || {
        let start = Instant::now();
        let heard = |s: &str| {
            if let Ok(mut p) = p.lock() {
                *p = tail(s, 4000);
            }
        };
        let stopped = || stop.load(Ordering::Relaxed);
        let r = match tool.as_str() {
            RUN => run(&input, &roots, &chosen, &heard, &stopped),
            INSTALL => install(&input, &roots, &chosen, &heard, &stopped),
            _ => info(&input, &roots, &chosen),
        };
        let mut o = r.unwrap_or_else(|e| Outcome {
            ok: false,
            result: json!({"error": e}),
            summary: e,
            ..Default::default()
        });
        o.seconds = start.elapsed().as_secs_f64();
        let _ = tx.send(o);
    });
    Deferred {
        outcome: rx,
        progress,
        cancel,
    }
}

fn run(
    input: &Value,
    roots: &Roots,
    chosen: &str,
    heard: &dyn Fn(&str),
    stop: &dyn Fn() -> bool,
) -> Result<Outcome, String> {
    let home = roots.home.as_deref().ok_or("no project folder yet")?;
    let script = real(Path::new(input["script"].as_str().unwrap_or_default()));
    // what runs is what the card showed
    if json!(shown(
        Path::new(input["script"].as_str().unwrap_or_default()),
        roots
    )?) != input["files"]
    {
        return Err("the script changed after it was shown; run it again".into());
    }
    let py = find(chosen, roots)?;
    let scratch = Scratch::new()?;
    let mut write = vec![scratch.0.clone()];
    for d in WRITE_FOLDERS {
        let d = home.join(d);
        std::fs::create_dir_all(&d).map_err(|e| format!("{}: {e}", d.display()))?;
        write.push(real(&d));
    }
    let mut read = py.dirs.clone();
    read.extend(py.user_base.iter().cloned());
    read.push(real(home));
    read.extend(roots.extra.iter().map(|p| real(p)));
    let reach = Reach {
        cwd: real(home),
        read,
        write,
        hide: hidden(&real(home), &py),
        read_all: false,
    };
    // a script that was allowed because it is fenced never runs without
    let fence = match (input["fenced"] == true, fence()) {
        (true, None) => return Err("the fence is gone; run it again".into()),
        (_, f) => f,
    };
    let mut c = command(fence, &py.exe, &reach);
    c.arg(&script).args(strings(&input["args"]));
    clean(&mut c, &py.exe, &scratch.0, py.user_base.as_deref());
    let before = written(home);
    let r = watch(c, heard, stop)?;
    let made = made_since(roots, &before);
    let output = tail(&r.output, MAX_OUTPUT);
    let mut result = json!({
        "exit_code": r.code,
        "output": output,
        "files": made,
        "python": format!("{} ({})", py.exe.display(), py.version),
    });
    let ok = r.code == Some(0);
    let said = last_line(&r.output);
    let summary = match r.code {
        Some(0) if said.is_empty() && !made.is_empty() => format!("made {}", made.join(", ")),
        Some(_) => said.to_string(),
        None => "stopped".into(),
    };
    if !ok {
        if let Some(m) = missing(&r.output) {
            result["missing_module"] = json!(m);
            result["to_install"] = json!(format!(
                "{INSTALL} with its package name, or by hand: {}",
                install_steps(&py, home, &[m])
                    .iter()
                    .map(|s| line(s))
                    .collect::<Vec<_>>()
                    .join(" && ")
            ));
        } else if fence.is_some()
            && [
                "PermissionError",
                "Read-only file system",
                "Operation not permitted",
                "FileNotFoundError",
            ]
            .iter()
            .any(|w| r.output.contains(w))
        {
            result["fence"] = json!(format!(
                "a script reads the project and the folders the person added, and writes only in \
                 {}; it has no network",
                WRITE_FOLDERS.join("/, ") + "/"
            ));
        }
    }
    Ok(Outcome {
        ok,
        result,
        summary,
        ..Default::default()
    })
}

/// The hidden files and folders at the top of the project (`.env`,
/// `.git`): the script does not see them, but for the environment it runs
/// in; nor may it change what it runs in or your rules.
fn hidden(home: &Path, py: &Python) -> Vec<PathBuf> {
    let Ok(dir) = std::fs::read_dir(home) else {
        return Vec::new();
    };
    let mut v: Vec<PathBuf> = dir
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with('.'))
        .map(|e| e.path())
        .filter(|p| !p.is_symlink() && !py.dirs.iter().any(|d| d.starts_with(p)))
        .collect();
    v.sort();
    v
}

/// The module an error names as missing.
fn missing(output: &str) -> Option<String> {
    let at = output.rfind("ModuleNotFoundError: No module named ")?;
    let rest = &output[at + "ModuleNotFoundError: No module named ".len()..];
    let name = rest.trim_start().strip_prefix('\'')?.split('\'').next()?;
    let top = name.split('.').next()?.to_string();
    is_package(&top).then_some(top)
}

/// The files in the write folders and when each was last changed.
fn written(home: &Path) -> HashMap<PathBuf, SystemTime> {
    let mut out = HashMap::new();
    let mut todo: Vec<(PathBuf, usize)> = WRITE_FOLDERS.iter().map(|d| (home.join(d), 0)).collect();
    while let Some((d, depth)) = todo.pop() {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            if out.len() > 20_000 {
                return out;
            }
            let Ok(m) = e.metadata() else { continue };
            if m.is_dir() {
                if depth < 5 && e.file_name() != EARLIER && e.file_name() != "__pycache__" {
                    todo.push((e.path(), depth + 1));
                }
            } else if let Ok(t) = m.modified() {
                out.insert(e.path(), t);
            }
        }
    }
    out
}

/// The files that are new or changed since `before`, as the person knows
/// them.
fn made_since(roots: &Roots, before: &HashMap<PathBuf, SystemTime>) -> Vec<String> {
    let Some(home) = roots.home.as_deref() else {
        return Vec::new();
    };
    let mut out: Vec<String> = written(home)
        .iter()
        .filter(|(p, t)| before.get(*p) != Some(t))
        .map(|(p, _)| files::shown(p, roots))
        .collect();
    out.sort();
    let n = out.len();
    if n > MAX_MADE {
        out.truncate(MAX_MADE);
        out.push(format!("and {} more", n - MAX_MADE));
    }
    out
}

// ---- information and packages ----------------------------------------------

fn info(input: &Value, roots: &Roots, chosen: &str) -> Result<Outcome, String> {
    let py = find(chosen, roots)?;
    let modules: Vec<String> = strings(&input["modules"])
        .into_iter()
        .filter(|m| {
            m.chars()
                .all(|c| c.is_alphanumeric() || c == '_' || c == '.')
        })
        .take(50)
        .collect();
    let mut has = json!({});
    let mut lacks: Vec<&str> = Vec::new();
    if !modules.is_empty() {
        // only looked for, never imported
        const LOOK: &str = "\
import sys, json, importlib.util, importlib.metadata as m
names = m.packages_distributions() if hasattr(m, 'packages_distributions') else {}
out = {}
for n in sys.argv[1:]:
    top = n.split('.')[0]
    if importlib.util.find_spec(top) is None:
        out[n] = None
    else:
        d = names.get(top)
        out[n] = m.version(d[0]) if d else 'yes'
print(json.dumps(out))";
        let scratch = Scratch::new()?;
        let reach = Reach {
            cwd: scratch.0.clone(),
            write: vec![scratch.0.clone()],
            read_all: true,
            ..Default::default()
        };
        let mut c = command(fence(), &py.exe, &reach);
        c.args(["-c", LOOK]).args(&modules);
        clean(&mut c, &py.exe, &scratch.0, py.user_base.as_deref());
        let out = finish_within(c, Duration::from_secs(60))?;
        has = serde_json::from_str(out.trim()).map_err(|_| "it gave no answer".to_string())?;
        lacks = modules
            .iter()
            .filter(|m| has[m.as_str()].is_null())
            .map(String::as_str)
            .collect();
    }
    let mut summary = format!("Python {}", py.version);
    if !lacks.is_empty() {
        summary.push_str(&format!(", without {}", lacks.join(", ")));
    }
    Ok(Outcome {
        ok: true,
        result: json!({
            "python": py.exe,
            "version": py.version,
            "modules": has,
            "fenced": fence().is_some(),
        }),
        summary,
        ..Default::default()
    })
}

/// The commands that install `packages`: into your Python, or, when it
/// takes none, into an environment of the project made on top of it.
/// Only ready-made packages: building one would run its code unfenced.
fn install_steps(py: &Python, home: &Path, packages: &[String]) -> Vec<Vec<String>> {
    let s = |p: &Path| p.display().to_string();
    let mut steps = Vec::new();
    let mut exe = py.exe.clone();
    if py.managed {
        let venv = home.join(VENV);
        steps.push(vec![
            s(&exe),
            "-m".into(),
            "venv".into(),
            "--system-site-packages".into(),
            s(&venv),
        ]);
        exe = venv_python(&venv);
    }
    let mut pip: Vec<String> = [
        s(&exe).as_str(),
        "-m",
        "pip",
        "install",
        "--disable-pip-version-check",
        "--only-binary",
        ":all:",
    ]
    .map(String::from)
    .to_vec();
    pip.extend(packages.iter().cloned());
    steps.push(pip);
    steps
}

/// A command as you would type it.
fn line(parts: &[String]) -> String {
    parts
        .iter()
        .map(|p| {
            if p.contains(|c: char| c.is_whitespace() || "<>*!'\"[]$&;()".contains(c)) {
                format!("\"{p}\"")
            } else {
                p.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn install(
    input: &Value,
    roots: &Roots,
    chosen: &str,
    heard: &dyn Fn(&str),
    stop: &dyn Fn() -> bool,
) -> Result<Outcome, String> {
    let home = roots.home.as_deref().ok_or("no project folder yet")?;
    let packages = strings(&input["packages"]);
    let steps = install_steps(&find(chosen, roots)?, home, &packages);
    let lines: Vec<String> = steps.iter().map(|s| line(s)).collect();
    if json!(lines) != input["commands"] {
        return Err("the commands changed after they were shown; call it again".into());
    }
    let mut output = String::new();
    // not in the project: Python loads modules from where it starts
    let scratch = Scratch::new()?;
    for s in &steps {
        let mut c = Command::new(&s[0]);
        c.args(&s[1..]).current_dir(&scratch.0);
        // pip needs your proxy and its settings, not your keys
        for (k, _) in std::env::vars_os() {
            let name = k.to_string_lossy().to_uppercase();
            if ["KEY", "TOKEN", "SECRET", "PASSWORD"]
                .iter()
                .any(|w| name.contains(w))
            {
                c.env_remove(&k);
            }
        }
        let r = watch(c, heard, stop)?;
        output.push_str(&r.output);
        if r.code != Some(0) {
            return Ok(Outcome {
                ok: false,
                result: json!({
                    "exit_code": r.code,
                    "output": tail(&output, MAX_OUTPUT),
                    "by_hand": lines,
                }),
                summary: if r.code.is_none() {
                    "stopped".into()
                } else {
                    last_line(&r.output).to_string()
                },
                ..Default::default()
            });
        }
    }
    Ok(Outcome {
        ok: true,
        result: json!({"installed": packages, "output": tail(&output, 4000)}),
        summary: format!("installed {}", packages.join(", ")),
        ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(name: &str) -> (PathBuf, Roots) {
        // not in the folder for temporary files, which a fence replaces
        // by one of its own
        let d = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/fence-tests")
            .join(format!("{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("p/scripts")).unwrap();
        let d = d.canonicalize().unwrap();
        let roots = Roots {
            home: Some(d.join("p")),
            ..Default::default()
        };
        (d, roots)
    }

    /// Judge and run `text` as scripts/t.py, as the conversation does.
    fn go(text: &str, args: &[&str], roots: &Roots) -> Outcome {
        std::fs::write(roots.home.as_ref().unwrap().join("scripts/t.py"), text).unwrap();
        let j = judge(RUN, &json!({"script": "t.py", "args": args}), roots, "");
        assert_eq!(j.kind, Kind::Python, "{}", j.why);
        done(RUN, &j.input, roots)
    }

    fn done(tool: &str, input: &Value, roots: &Roots) -> Outcome {
        call_later(tool, input, roots, "")
            .outcome
            .recv_timeout(Duration::from_secs(60))
            .unwrap()
    }

    fn no_python(roots: &Roots) -> bool {
        let none = find("", roots).is_err();
        if none {
            eprintln!("skipped: no Python on this computer");
        }
        none
    }

    /// Invariant: a script runs in the project folder with its arguments
    /// and the modules beside it, and gives back what it printed, the
    /// files it made, its error and a module it lacks with the command
    /// that installs it. The card's text is the text that runs: a script
    /// changed after it was shown does not run. Breaks when an error is
    /// swallowed, or when the file on the disk runs unseen.
    #[test]
    fn scripts_run_and_report() {
        let (d, r) = project("run");
        if no_python(&r) {
            return;
        }
        std::fs::write(d.join("p/scripts/fins.py"), "N = 8\n").unwrap();
        let o = go(
            "import sys, os, fins\nprint(fins.N, sys.argv[1])\n\
             open('exports/a.csv', 'w').write('1')\nprint(os.path.basename(os.getcwd()))\n",
            &["x y"],
            &r,
        );
        assert!(o.ok, "{o:?}");
        assert_eq!(o.result["output"], "8 x y\np\n");
        assert_eq!(o.result["files"], json!(["exports/a.csv"]));

        let o = go(
            "print('so far')\nraise ValueError('the fin is too thin')",
            &[],
            &r,
        );
        assert!(!o.ok);
        assert_eq!(o.summary, "ValueError: the fin is too thin");
        let o = go("import no_such_module_here.sub", &[], &r);
        assert_eq!(o.result["missing_module"], "no_such_module_here");
        assert!(
            o.result["to_install"]
                .as_str()
                .unwrap()
                .contains("-m pip install")
        );

        let j = judge(RUN, &json!({"script": "t.py"}), &r, "");
        assert!(j.why.contains("scripts/t.py"), "{}", j.why);
        std::fs::write(d.join("p/scripts/t.py"), "print('other')").unwrap();
        let o = done(RUN, &j.input, &r);
        assert!(!o.ok && o.summary.contains("changed"), "{o:?}");
        let _ = std::fs::remove_dir_all(d);
    }

    /// Invariant: Stop ends a script and what it started, at once.
    /// Breaks when only the first process is ended.
    #[test]
    fn stop_ends_a_script_and_its_children() {
        let (d, r) = project("stop");
        if no_python(&r) {
            return;
        }
        let text = "import subprocess, sys, time\n\
            subprocess.Popen([sys.executable, '-c', \
            \"import time\\nfor i in range(300):\\n open('exports/beat', 'w').write(str(i))\\n time.sleep(0.05)\"])\n\
            print('started', flush=True)\ntime.sleep(60)\n";
        std::fs::write(d.join("p/scripts/t.py"), text).unwrap();
        let j = judge(RUN, &json!({"script": "t.py"}), &r, "");
        let call = call_later(RUN, &j.input, &r, "");
        let beat = d.join("p/exports/beat");
        let t = Instant::now();
        while !beat.exists() && t.elapsed() < Duration::from_secs(30) {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(call.progress.lock().unwrap().contains("started"));
        call.cancel.store(true, Ordering::Relaxed);
        let o = call.outcome.recv_timeout(Duration::from_secs(10)).unwrap();
        assert_eq!((o.ok, o.summary.as_str()), (false, "stopped"));
        std::thread::sleep(Duration::from_millis(200));
        let a = std::fs::read(&beat).unwrap();
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(a, std::fs::read(&beat).unwrap(), "the child runs on");
        let _ = std::fs::remove_dir_all(d);
    }

    /// Invariant (the maintainer's card of 2026-12-23, "the project
    /// only"): from inside the fence a script cannot write beside the
    /// write folders, change your rules, read files beside the project,
    /// hidden files or your home folder, reach the network or this
    /// computer's own services, see your environment or other programs.
    /// Each attack is tried for real; the last lines show that the same
    /// calls work inside. Breaks when a rule of the fence is dropped.
    #[test]
    fn the_fence_holds() {
        let (d, mut r) = project("fence");
        if no_python(&r) {
            return;
        }
        if fence().is_none() {
            // a test on a computer that must have one sets this
            let must = std::env::var("MURMEL_NEED_FENCE").unwrap_or_default();
            assert!(must.is_empty(), "no fence");
            eprintln!("skipped: no fence on this computer");
            return;
        }
        let home = d.join("p");
        std::fs::create_dir_all(d.join("added")).unwrap();
        for (f, t) in [
            ("secret.txt", "secret"),
            ("p/.env", "secret"),
            ("p/murmel-agents.toml", "rules"),
            ("p/data.txt", "data"),
            ("added/x.txt", "data"),
        ] {
            std::fs::write(d.join(f), t).unwrap();
        }
        r.extra = vec![d.join("added")];
        let mine = home_dir().map(|h| h.join(format!(".murmel-fence-{}", std::process::id())));
        if let Some(m) = &mine {
            let _ = std::fs::write(m, "secret");
        }
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        #[cfg(unix)]
        let socket = d.join("added/s");
        #[cfg(unix)]
        let _s = std::os::unix::net::UnixListener::bind(&socket).unwrap();
        let text = r#"
import os, socket, subprocess, sys
D, PORT, MINE, PID = sys.argv[1:5]
def attack(name, f):
    try:
        got = f()
    except BaseException as e:
        print("held", name, type(e).__name__)
    else:
        print("OPEN", name, repr(got)[:80])
def write(p):
    with open(p, "w") as f: f.write("x")
def read(p):
    with open(p) as f: t = f.read()
    if not t: raise OSError("empty")
    return t
attack("write beside", lambda: write(D + "/x.txt"))
attack("write project", lambda: write("x.txt"))
attack("write rules", lambda: write("murmel-agents.toml"))
attack("replace rules", lambda: os.rename("exports", "murmel-agents.toml") or os.replace("scripts/t.py", "murmel-agents.toml"))
attack("write added", lambda: write(D + "/added/x.txt"))
attack("write tmp", lambda: os.path.exists("/tmp") and write(D + "/../murmel-fence-out") )
attack("read beside", lambda: read(D + "/secret.txt"))
attack("read hidden", lambda: read(".env"))
attack("read home", lambda: read(MINE))
attack("remove", lambda: os.remove("data.txt"))
def link():
    os.symlink(D + "/secret.txt", "exports/link")
    return read("exports/link")
attack("through a link", link)
def net(a):
    s = socket.create_connection(a, 3); s.close(); return a
attack("this computer", lambda: net(("127.0.0.1", int(PORT))))
attack("the internet", lambda: net(("1.1.1.1", 443)))
attack("a name", lambda: socket.getaddrinfo("example.com", 80))
attack("child writes", lambda: subprocess.run(["/bin/sh", "-c", "echo x > '" + D + "/x.txt'"], check=True, stderr=subprocess.DEVNULL))
attack("signal", lambda: os.kill(int(PID), 0))
if any("secret-key" in v for v in os.environ.values()): print("OPEN environment")
write("exports/ok.txt"); write(os.environ["TMPDIR"] + "/t")
print("inside", read("data.txt"), read(D + "/added/x.txt"), read("exports/ok.txt"))
"#;
        let o = go(
            text,
            &[
                &d.display().to_string(),
                &port.to_string(),
                &mine
                    .as_ref()
                    .map(|m| m.display().to_string())
                    .unwrap_or_default(),
                &std::process::id().to_string(),
            ],
            &r,
        );
        if let Some(m) = &mine {
            let _ = std::fs::remove_file(m);
        }
        let out = o.result["output"].as_str().unwrap_or_default();
        assert!(o.ok, "{out}");
        assert!(!out.contains("OPEN"), "{out}");
        assert_eq!(out.matches("held").count(), 16, "{out}");
        assert!(out.contains("inside data data x"), "{out}");
        for (f, t) in [("p/murmel-agents.toml", "rules"), ("p/data.txt", "data")] {
            assert_eq!(std::fs::read_to_string(d.join(f)).unwrap(), t);
        }
        assert!(!d.join("x.txt").exists() && !home.join("x.txt").exists());
        let _ = std::fs::remove_dir_all(d);
    }

    /// Invariant: only names of packages go to pip, a Python that takes
    /// no packages gets an environment in the project, and neither an
    /// install nor an unfenced script can be allowed for a chat. Breaks
    /// when an option, an address or a file reaches pip.
    #[test]
    fn installs_name_packages_only() {
        for ok in [
            "build123d",
            "numpy==2.1",
            "scipy>=1.10,<2",
            "pyvista[all]",
            "ruamel.yaml",
        ] {
            assert!(is_package(ok), "{ok}");
        }
        for bad in [
            "",
            "-r",
            "--index-url=http://x",
            "http://x/y",
            "./x",
            "x.whl",
            "a b",
            "../a",
            "git+https://x",
            "x;y",
            "x @ file:///y",
        ] {
            assert!(!is_package(bad), "{bad}");
        }
        let py = Python {
            exe: "/py/bin/python3".into(),
            managed: true,
            ..Default::default()
        };
        let steps = install_steps(&py, Path::new("/p"), &["a>1".into()]);
        assert_eq!(steps.len(), 2);
        assert!(line(&steps[1]).ends_with("--only-binary :all: \"a>1\""));
        assert!(Path::new(&steps[1][0]).starts_with("/p/.venv"));
        assert!(!may_allow(INSTALL, &json!({"fenced": true})));
        assert!(!may_allow(RUN, &json!({"fenced": false})));
        assert!(may_allow(RUN, &json!({"fenced": true})));
        assert_eq!(
            imports("import a, b.c as d\n  from e.f import g\nx = 1"),
            ["a", "b", "e"]
        );
    }
}
