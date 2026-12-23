//! The chat's own tools for text files in the project (the maintainer's
//! plan of 2026-12-23, stage 2): write, change, read and list. They belong
//! to the chat, not to an assistant or a program, so every assistant has
//! them in MurmelCraft's window and in Ratsch, and every call is judged
//! like any other ([`crate::policy`]).
//!
//! - New files go only into the project's write folders
//!   ([`WRITE_FOLDERS`]); a bare name goes where files of its sort live
//!   ([`home_of`]).
//! - A file that is replaced or changed keeps its earlier version beside
//!   it, in a folder `earlier`, so nothing is lost and it need not ask.
//! - Hidden files (a name with a dot in front, where keys and settings
//!   live) are neither shown nor read, and a link that leads out of the
//!   folders is not followed.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::conversation::Outcome;
use crate::policy::{Judged, Kind, Roots, ToolInfo, WRITE_FOLDERS, judge as judge_paths, real};

pub const WRITE: &str = "files.write";
pub const EDIT: &str = "files.edit";
pub const READ: &str = "files.read";
pub const LIST: &str = "files.list";

/// The folder beside a file that keeps its earlier versions.
pub const EARLIER: &str = "earlier";

/// The largest text file written or read, in bytes.
pub const MAX_BYTES: usize = 2 << 20;
/// The most characters one read gives back.
pub const MAX_READ_CHARS: usize = 40_000;
/// The most entries one listing gives back.
pub const MAX_ENTRIES: usize = 400;

pub const STARTER: &str = "files.starter";

/// A tested script or case to begin from.
struct Starter {
    name: &'static str,
    what: &'static str,
    packages: &'static [&'static str],
    text: &'static str,
}

impl Starter {
    /// Its first lines: a script's docstring, a case's leading comment.
    fn how(&self) -> String {
        if self.name.ends_with(".py") {
            return self
                .text
                .split("\"\"\"")
                .nth(1)
                .unwrap_or_default()
                .trim()
                .into();
        }
        self.text
            .lines()
            .map_while(|l| l.strip_prefix('#'))
            .map(|l| l.strip_prefix(' ').unwrap_or(l))
            .collect::<Vec<_>>()
            .join("\n")
    }
}

const STARTERS: [Starter; 3] = [
    Starter {
        name: "finned_pipe.py",
        what: "the metal of a pipe with fins, each fin with its own length, thickness and angle, \
               as STEP and STL",
        packages: &["build123d"],
        text: include_str!("../starters/finned_pipe.py"),
    },
    Starter {
        name: "finned_pipe.toml",
        what: "the FoehnCraft case for air across a pipe with fins and water inside, with the \
               KoflCraft calls that make its mesh and solver settings that converge: begin here \
               for a heat exchanger",
        packages: &[],
        text: include_str!("../starters/finned_pipe.toml"),
    },
    Starter {
        name: "fin_efficiency.py",
        what: "each fin's efficiency from a FoehnCraft result with metal and air, printed as a \
               table and written into a copy of the result as 3D fields",
        packages: &["numpy", "h5py"],
        text: include_str!("../starters/fin_efficiency.py"),
    },
];

/// What the assistant is told about these tools.
pub const NOTE: &str = "Text files in the project are yours to handle with files.write, \
files.edit, files.read and files.list: put scripts in scripts/, FoehnCraft case files in \
cases/ and tables or notes in exports/. A file you replace keeps its earlier version. Look at \
what is there before you write over it. files.starter hands out tested scripts and cases to begin from: \
look there first.";

/// What it is told while there is no project folder.
pub const NO_PROJECT: &str = "No project folder is chosen yet, so you can neither read nor \
write files and KoflCraft and FoehnCraft are not available. When a task needs them, ask the \
person to choose a project folder: the first row under Folders and files at the left of the \
chat.";

pub fn is_own(tool: &str) -> bool {
    matches!(tool, WRITE | EDIT | READ | LIST | STARTER)
}

/// The tools as the assistants get them.
pub fn tools() -> Vec<ToolInfo> {
    let object = |props: Value, required: &[&str]| {
        json!({
            "type": "object",
            "properties": props,
            "required": required,
            "additionalProperties": false,
        })
    };
    let tool = |name: &str, description: String, schema: Value, reads: &[&str], writes: &[&str]| {
        ToolInfo {
            name: name.into(),
            description,
            schema,
            reads: reads.iter().map(|s| s.to_string()).collect(),
            writes: writes.iter().map(|s| s.to_string()).collect(),
            core: true,
            ..Default::default()
        }
    };
    vec![
        tool(
            WRITE,
            format!(
                "Write a text file in the project, new or in place of an old one, whose earlier \
                 version is kept. path is relative to the project folder and lies in {}; a bare \
                 name goes to scripts/ (.py), cases/ (.toml) or exports/ (anything else).",
                WRITE_FOLDERS.join("/, ") + "/"
            ),
            object(
                json!({"path": {"type": "string"}, "text": {"type": "string"}}),
                &["path", "text"],
            ),
            &[],
            &["path"],
        ),
        tool(
            EDIT,
            "Change a text file in one of the project's write folders: old_text, which must \
             stand there exactly once (or everywhere with all = true), becomes new_text. The \
             earlier version is kept."
                .into(),
            object(
                json!({
                    "path": {"type": "string"},
                    "old_text": {"type": "string"},
                    "new_text": {"type": "string"},
                    "all": {"type": "boolean"},
                }),
                &["path", "old_text", "new_text"],
            ),
            &[],
            &["path"],
        ),
        tool(
            READ,
            "Read a text file of the project or of a folder the person added: its lines from \
             from_line (1 is the first), at most lines of them. Results and meshes are binary: \
             read those with the programs' own tools."
                .into(),
            object(
                json!({
                    "path": {"type": "string"},
                    "from_line": {"type": "integer", "minimum": 1},
                    "lines": {"type": "integer", "minimum": 1},
                }),
                &["path"],
            ),
            &["path"],
            &[],
        ),
        tool(
            LIST,
            "List a folder of the project (folder left out: the project folder itself) or a \
             folder the person added: its folders and files with their sizes."
                .into(),
            object(json!({"folder": {"type": "string"}}), &[]),
            &["folder"],
            &[],
        ),
        tool(
            STARTER,
            "Tested scripts and cases to begin from. Without a name: what there is. With one: \
             put it into scripts/ (.py, to run with python.run) or cases/ (.toml, for \
             FoehnCraft), where you change it with files.edit; its first lines say how. One \
             already there is left as it is."
                .into(),
            object(
                json!({"name": {"type": "string", "enum": STARTERS.map(|s| s.name)}}),
                &[],
            ),
            &[],
            &["path"],
        ),
    ]
}

/// Where a bare file name goes, by its sort.
pub fn home_of(name: &str) -> &'static str {
    let ext = Path::new(name)
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase());
    match ext.as_deref() {
        Some("py") => "scripts",
        Some("toml") => "cases",
        _ => "exports",
    }
}

/// Judge a call of one of these tools. Replacing a file is no overwrite
/// here, because its earlier version is kept.
pub fn judge(tool: &ToolInfo, input: &Value, roots: &Roots) -> Judged {
    let mut input = input.clone();
    if matches!(tool.name.as_str(), WRITE | EDIT)
        && let Some(p) = input["path"].as_str()
        && Path::new(p).is_relative()
        && Path::new(p).components().count() == 1
    {
        input["path"] = json!(format!("{}/{p}", home_of(p)));
    }
    if tool.name == STARTER {
        let Some(n) = input["name"].as_str() else {
            return Judged {
                kind: Kind::Look,
                why: String::new(),
                input,
                ask_read: Vec::new(),
            };
        };
        input["path"] = json!(format!("{}/{n}", home_of(n)));
    }
    if tool.name == LIST && input.get("folder").is_none() && input.is_object() {
        input["folder"] = json!("");
    }
    let mut j = judge_paths(tool, &input, roots);
    if j.kind == Kind::Overwrite {
        j.kind = Kind::Write;
        j.why = "it replaces a file and keeps its earlier version".into();
        if tool.name == STARTER {
            // the one that is there stays
            j.kind = Kind::Look;
            j.why.clear();
        }
    }
    j
}

/// Run a call already judged and allowed (its paths absolute).
pub fn call(tool: &str, input: &Value, roots: &Roots) -> Outcome {
    let text = |k: &str| input[k].as_str().unwrap_or_default();
    let path = Path::new(text("path"));
    let done = match tool {
        WRITE => write(path, text("text"), roots),
        EDIT => edit(
            path,
            text("old_text"),
            text("new_text"),
            input["all"].as_bool().unwrap_or(false),
            roots,
        ),
        READ => read(
            path,
            input["from_line"].as_u64().unwrap_or(1).max(1) as usize,
            input["lines"].as_u64().map(|n| n as usize),
            roots,
        ),
        LIST => list(Path::new(text("folder")), roots),
        STARTER => starter(input["name"].as_str(), path, roots),
        _ => Err(format!("no tool {tool}")),
    };
    match done {
        Ok((result, summary)) => Outcome {
            ok: true,
            result,
            summary,
            ..Default::default()
        },
        Err(m) => Outcome {
            ok: false,
            result: json!({"error": m}),
            summary: m,
            ..Default::default()
        },
    }
}

type Done = Result<(Value, String), String>;

/// `p` as the person knows it: relative to the project where it can be,
/// with `/` on every system, as the assistant writes it.
pub(crate) fn shown(p: &Path, roots: &Roots) -> String {
    match roots.home.as_deref().and_then(|h| p.strip_prefix(h).ok()) {
        Some(r) => r
            .iter()
            .map(|c| c.to_string_lossy())
            .collect::<Vec<_>>()
            .join("/"),
        None => p.display().to_string(),
    }
}

/// Whether a part of `p` below the folder it is judged by is hidden.
fn hidden(p: &Path, roots: &Roots) -> bool {
    let below = roots
        .home
        .iter()
        .chain(&roots.extra)
        .filter_map(|r| p.strip_prefix(r).ok())
        .min_by_key(|r| r.components().count())
        .unwrap_or(p);
    below
        .components()
        .any(|c| c.as_os_str().to_string_lossy().starts_with('.'))
}

/// Refuse a path whose links lead out of the folders. A write folder may
/// itself be a link of the person's (runs on a bigger disk).
fn stays_inside(p: &Path, roots: &Roots, write: bool) -> Result<(), String> {
    let mut bases = roots.write_dirs();
    if !write {
        bases.extend(roots.home.clone());
        bases.extend(roots.extra.iter().cloned());
    }
    let to = real(p);
    if bases.iter().any(|b| to.starts_with(real(b))) {
        Ok(())
    } else {
        Err(format!(
            "{} is a link that leads out of the project, to {}",
            shown(p, roots),
            to.display()
        ))
    }
}

fn reach(p: &Path, roots: &Roots, write: bool) -> Result<(), String> {
    if hidden(p, roots) {
        return Err(format!(
            "{} is hidden (a name with a dot in front); the chat leaves such files alone",
            shown(p, roots)
        ));
    }
    stays_inside(p, roots, write)
}

/// The text of a file the chat may read; an error for one that is none.
pub(crate) fn text(p: &Path, roots: &Roots) -> Result<String, String> {
    reach(p, roots, false)?;
    text_of(p, roots)
}

/// The text of a file; an error for one that is none.
fn text_of(p: &Path, roots: &Roots) -> Result<String, String> {
    let name = shown(p, roots);
    let meta = std::fs::metadata(p).map_err(|e| format!("{name}: {e}"))?;
    if !meta.is_file() {
        return Err(format!("{name} is no file; list a folder with {LIST}"));
    }
    if meta.len() > MAX_BYTES as u64 {
        return Err(format!(
            "{name} has {} MB, too much for the chat; read it with a script or a program",
            meta.len() / 1_000_000
        ));
    }
    let bytes = std::fs::read(p).map_err(|e| format!("{name}: {e}"))?;
    match String::from_utf8(bytes) {
        Ok(t) if !t.contains('\0') => Ok(t),
        _ => Err(format!(
            "{name} is not text; read it with the tools of the program it belongs to"
        )),
    }
}

/// Keep the file at `p` as the next version in `earlier/` beside it.
fn keep_earlier(p: &Path) -> Result<PathBuf, String> {
    let dir = p.parent().unwrap_or(Path::new(".")).join(EARLIER);
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let stem = p.file_stem().unwrap_or_default().to_string_lossy();
    let ext = p
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    for n in 1..100_000 {
        let to = dir.join(format!("{stem}.{n}{ext}"));
        if !to.exists() {
            std::fs::copy(p, &to).map_err(|e| format!("{}: {e}", to.display()))?;
            return Ok(to);
        }
    }
    Err(format!("{} holds too many versions", dir.display()))
}

fn write(p: &Path, text: &str, roots: &Roots) -> Done {
    reach(p, roots, true)?;
    let name = shown(p, roots);
    if text.len() > MAX_BYTES {
        return Err(format!("{name}: more than 2 MB of text"));
    }
    if p.is_dir() {
        return Err(format!("{name} is a folder"));
    }
    let mut earlier = None;
    if p.exists() {
        if std::fs::read(p).is_ok_and(|old| old == text.as_bytes()) {
            return Ok((
                json!({"path": name, "unchanged": true}),
                format!("{name}, unchanged"),
            ));
        }
        earlier = Some(keep_earlier(p)?);
    }
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    std::fs::write(p, text).map_err(|e| format!("{name}: {e}"))?;
    let lines = text.lines().count();
    let mut result = json!({"path": name, "lines": lines, "bytes": text.len()});
    let mut summary = format!(
        "{name}, {lines} {}",
        if lines == 1 { "line" } else { "lines" }
    );
    if let Some(e) = earlier {
        result["earlier"] = json!(shown(&e, roots));
        summary.push_str(", earlier version kept");
    }
    Ok((result, summary))
}

/// The starters, or one of them put at `p`.
fn starter(name: Option<&str>, p: &Path, roots: &Roots) -> Done {
    let Some(name) = name else {
        let all: Vec<Value> = STARTERS
            .iter()
            .map(|s| json!({"name": s.name, "what": s.what, "packages": s.packages}))
            .collect();
        return Ok((
            json!({"starters": all}),
            format!("{} starters", STARTERS.len()),
        ));
    };
    let s = STARTERS
        .iter()
        .find(|s| s.name == name)
        .ok_or_else(|| format!("no starter {name}"))?;
    let (mut result, summary) = if p.exists() {
        reach(p, roots, true)?;
        let at = shown(p, roots);
        (
            json!({"path": at, "already_there": true}),
            format!("{at} is there already"),
        )
    } else {
        write(p, s.text, roots)?
    };
    result["packages"] = json!(s.packages);
    result["how"] = json!(s.how());
    Ok((result, summary))
}

fn edit(p: &Path, old: &str, new: &str, all: bool, roots: &Roots) -> Done {
    reach(p, roots, true)?;
    let name = shown(p, roots);
    let text = text_of(p, roots)?;
    if old.is_empty() {
        return Err("old_text is empty; write the whole file with files.write".into());
    }
    match text.matches(old).count() {
        0 => Err(format!(
            "old_text does not stand in {name}; read it again, spaces and line ends count"
        )),
        n if n > 1 && !all => Err(format!(
            "old_text stands {n} times in {name}; give more of the text around it, or all = true"
        )),
        _ => write(p, &text.replace(old, new), roots),
    }
}

fn read(p: &Path, from: usize, lines: Option<usize>, roots: &Roots) -> Done {
    reach(p, roots, false)?;
    let name = shown(p, roots);
    let text = text_of(p, roots)?;
    let total = text.lines().count();
    let mut out = String::new();
    let mut next = from;
    for l in text
        .lines()
        .skip(from - 1)
        .take(lines.unwrap_or(usize::MAX))
    {
        if !out.is_empty() && out.len() + l.len() > MAX_READ_CHARS {
            break;
        }
        // one endless line is cut, not refused
        out.extend(l.chars().take(MAX_READ_CHARS));
        out.push('\n');
        next += 1;
    }
    let mut result = json!({"path": name, "lines": total, "from_line": from, "text": out});
    if next <= total {
        result["next_line"] = json!(next);
    }
    let summary = if from == 1 && next > total {
        format!("{name}, {total} lines")
    } else {
        format!("{name}, lines {from} to {} of {total}", next.max(1) - 1)
    };
    Ok((result, summary))
}

fn list(dir: &Path, roots: &Roots) -> Done {
    reach(dir, roots, false)?;
    let mut name = shown(dir, roots);
    if name.is_empty() {
        name = ".".into();
    }
    let mut folders = Vec::new();
    let mut files = Vec::new();
    for e in std::fs::read_dir(dir)
        .map_err(|e| format!("{name}: {e}"))?
        .flatten()
    {
        let n = e.file_name().to_string_lossy().into_owned();
        if n.starts_with('.') {
            continue;
        }
        match std::fs::metadata(e.path()) {
            Ok(m) if m.is_dir() => folders.push(n),
            Ok(m) => files.push((n, m.len())),
            Err(_) => {}
        }
    }
    folders.sort();
    files.sort();
    let (nd, nf) = (folders.len(), files.len());
    folders.truncate(MAX_ENTRIES);
    files.truncate(MAX_ENTRIES);
    let mut result = json!({
        "folder": name,
        "folders": folders,
        "files": files.iter().map(|(n, b)| json!({"name": n, "bytes": b})).collect::<Vec<_>>(),
    });
    if nd > MAX_ENTRIES || nf > MAX_ENTRIES {
        result["cut"] = json!(format!("{nd} folders and {nf} files in all"));
    }
    Ok((result, format!("{name}: {nd} folders, {nf} files")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(name: &str) -> (PathBuf, Roots) {
        let d = std::env::temp_dir().join(format!("murmel-files-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("p")).unwrap();
        let roots = Roots {
            home: Some(d.join("p")),
            ..Default::default()
        };
        (d, roots)
    }

    /// Judge and run a call, as the conversation does.
    fn go(tool: &str, input: Value, roots: &Roots) -> (Kind, Outcome) {
        let info = tools().into_iter().find(|t| t.name == tool).unwrap();
        let j = judge(&info, &input, roots);
        if j.kind == Kind::Outside {
            return (j.kind, Outcome::default());
        }
        (j.kind, call(tool, &j.input, roots))
    }

    /// Invariant: a bare name goes to the folder of its sort, a file that
    /// is replaced or edited keeps each earlier version and so runs
    /// without asking, and what was written reads back. Breaks when a
    /// second write loses the first, or asks as an overwrite does.
    #[test]
    fn files_are_written_and_keep_their_earlier_versions() {
        let (d, r) = project("write");
        let (k, o) = go(
            WRITE,
            json!({"path": "fins.py", "text": "n = 8\nh = 20\n"}),
            &r,
        );
        assert_eq!((k, o.ok), (Kind::Write, true), "{o:?}");
        assert_eq!(o.summary, "scripts/fins.py, 2 lines");
        let (k, o) = go(
            EDIT,
            json!({"path": "scripts/fins.py", "old_text": "n = 8", "new_text": "n = 12"}),
            &r,
        );
        assert_eq!((k, o.ok), (Kind::Write, true), "{o:?}");
        assert_eq!(o.result["earlier"], "scripts/earlier/fins.1.py");
        go(WRITE, json!({"path": "fins.py", "text": "x"}), &r);
        let kept =
            |n: u32| std::fs::read_to_string(d.join(format!("p/scripts/earlier/fins.{n}.py")));
        assert_eq!(kept(1).unwrap(), "n = 8\nh = 20\n");
        assert_eq!(kept(2).unwrap(), "n = 12\nh = 20\n");
        // the same text again makes no version
        let (_, o) = go(WRITE, json!({"path": "fins.py", "text": "x"}), &r);
        assert_eq!(o.result["unchanged"], true);
        assert!(kept(3).is_err());

        go(WRITE, json!({"path": "hx.toml", "text": "a = 1"}), &r);
        assert!(d.join("p/cases/hx.toml").is_file());
        let (_, o) = go(LIST, json!({}), &r);
        assert_eq!(o.result["folders"], json!(["cases", "scripts"]));
        let (_, o) = go(LIST, json!({"folder": "cases"}), &r);
        assert_eq!(o.result["files"][0]["name"], "hx.toml");

        // an edit must be sure of its place
        go(WRITE, json!({"path": "a.txt", "text": "b b"}), &r);
        let e = |all: bool| json!({"path": "exports/a.txt", "old_text": "b", "new_text": "c", "all": all});
        assert!(!go(EDIT, e(false), &r).1.ok);
        assert!(go(EDIT, e(true), &r).1.ok);
        let (_, o) = go(READ, json!({"path": "exports/a.txt"}), &r);
        assert_eq!(o.result["text"], "c c\n");
        assert!(!go(EDIT, e(true), &r).1.ok, "the text is gone");
        let _ = std::fs::remove_dir_all(d);
    }

    /// Invariant: long files come in parts that name where to go on,
    /// binary files are refused with what to use instead.
    #[test]
    fn long_and_binary_files() {
        let (d, r) = project("long");
        let text: String = (1..=5000)
            .map(|i| format!("line {i} {}\n", "x".repeat(20)))
            .collect();
        std::fs::write(d.join("p/log.txt"), &text).unwrap();
        let (k, o) = go(READ, json!({"path": "log.txt"}), &r);
        assert_eq!(k, Kind::Look);
        let next = o.result["next_line"].as_u64().unwrap();
        assert!(o.result["text"].as_str().unwrap().len() <= MAX_READ_CHARS + 40);
        let (_, o) = go(
            READ,
            json!({"path": "log.txt", "from_line": next, "lines": 2}),
            &r,
        );
        assert!(
            o.result["text"]
                .as_str()
                .unwrap()
                .starts_with(&format!("line {next} "))
        );
        assert_eq!(o.result["next_line"], next + 2);
        std::fs::write(d.join("p/m.vtu"), [0u8, 159, 146, 150]).unwrap();
        let (_, o) = go(READ, json!({"path": "m.vtu"}), &r);
        assert!(!o.ok && o.summary.contains("not text"));
        let _ = std::fs::remove_dir_all(d);
    }

    /// Invariant: nothing is written outside the write folders, hidden
    /// files are neither listed nor read, the approval rules cannot be
    /// written, and a link is not a way out, while a write folder that is
    /// itself a link works. Breaks when a check looks at the text of a
    /// path only.
    #[test]
    fn files_stay_in_the_project() {
        let (d, r) = project("fence");
        std::fs::write(d.join("secret.txt"), "s").unwrap();
        std::fs::write(d.join("p/.env"), "KEY=1").unwrap();
        for p in ["../x.py", "/etc/x", "notes/x.txt", "scripts/../../x"] {
            let (k, _) = go(WRITE, json!({"path": p, "text": "x"}), &r);
            assert_eq!(k, Kind::Outside, "{p}");
        }
        assert_eq!(
            go(READ, json!({"path": "../secret.txt"}), &r).0,
            Kind::Outside
        );
        assert!(!go(READ, json!({"path": ".env"}), &r).1.ok);
        assert!(
            !go(WRITE, json!({"path": "scripts/.x/a.py", "text": ""}), &r)
                .1
                .ok
        );
        assert_eq!(go(LIST, json!({}), &r).1.result["files"], json!([]));
        // a bare murmel-agents.toml lands in cases/, not on the rules
        go(
            WRITE,
            json!({"path": crate::policy::RULES_FILE, "text": "x"}),
            &r,
        );
        assert!(!d.join("p").join(crate::policy::RULES_FILE).exists());
        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;
            std::fs::create_dir_all(d.join("p/scripts")).unwrap();
            std::fs::create_dir_all(d.join("big")).unwrap();
            symlink(&d, d.join("p/scripts/out")).unwrap();
            symlink(d.join("secret.txt"), d.join("p/s.txt")).unwrap();
            symlink(d.join("big"), d.join("p/runs")).unwrap();
            let (k, _) = go(WRITE, json!({"path": "scripts/out/x.py", "text": "x"}), &r);
            assert_eq!(k, Kind::Outside);
            assert!(!d.join("x.py").exists());
            assert!(!go(READ, json!({"path": "s.txt"}), &r).1.ok);
            assert!(
                go(WRITE, json!({"path": "runs/n.txt", "text": "x"}), &r)
                    .1
                    .ok
            );
            assert!(d.join("big/n.txt").is_file());
        }
        let _ = std::fs::remove_dir_all(d);
    }

    /// Invariant: a starter lands in scripts/ or cases/ with what it needs
    /// and how to run it, one that is there (you may have changed it)
    /// stays, and an unknown name or a way out writes nothing. Breaks when
    /// a starter overwrites your version.
    #[test]
    fn starters_are_put_beside_yours() {
        let (d, r) = project("starter");
        let (k, o) = go(STARTER, json!({}), &r);
        assert_eq!(k, Kind::Look);
        let all = o.result["starters"].as_array().unwrap().clone();
        assert_eq!(all.len(), STARTERS.len());
        for s in &all {
            let (k, o) = go(STARTER, json!({"name": s["name"]}), &r);
            assert_eq!(k, Kind::Write);
            assert!(o.ok, "{o:?}");
            let how = o.result["how"].as_str().unwrap();
            let name = s["name"].as_str().unwrap();
            let word = if name.ends_with(".py") {
                name
            } else {
                "block.template"
            };
            assert!(how.contains(word), "{how}");
            assert_eq!(o.result["path"], format!("{}/{name}", home_of(name)));
        }
        let mine = d.join("p/scripts/fin_efficiency.py");
        std::fs::write(&mine, "mine").unwrap();
        let (k, o) = go(STARTER, json!({"name": "fin_efficiency.py"}), &r);
        assert_eq!(k, Kind::Look);
        assert_eq!(o.result["already_there"], true);
        assert_eq!(std::fs::read_to_string(&mine).unwrap(), "mine");
        for n in ["nothing.py", "../../x.py"] {
            assert!(!go(STARTER, json!({"name": n}), &r).1.ok, "{n}");
        }
        assert!(!d.join("x.py").exists());
        let _ = std::fs::remove_dir_all(d);
    }
}
